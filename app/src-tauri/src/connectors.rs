//! Settings → Connectors (specs/97-google-connectors, slice 5): the commands behind the page.
//! The rows, links and switches come from `hyperme_core::connector_settings`; this file reads
//! the config and the keychain, and saves the `[connectors]` part of the config. Tokens are
//! never sent to the page: only whether one is there.

use std::path::PathBuf;
use std::sync::Arc;

use hyperme_core::config::{Config, Connectors};
use hyperme_core::connector_settings::{
    self as cs, AccountHealth, Choice, CustomForm, Row, ToolRow,
};
use hyperme_core::connector_setup as setup_core;
use hyperme_core::registry::{Auth, Registry, ToolAccess};
use hyperme_core::secrets::{SecretError, SecretStore};
use hyperme_core::sync::{ToolSync, account_syncs_off};
use hyperme_platform::keychain::KeychainStore;
use hyperme_providers::setup::{self, ClientCredentials, SetupError};
use serde::Serialize;
use tauri::AppHandle;
use time::UtcDateTime;

/// The keychain service of the installed app's connector tokens (design.md, "Signing in").
const KEYCHAIN_SERVICE: &str = "ai.hyperme.connector";

/// The keychain service of a test copy's connector tokens. The Keychain keeps every entry of a
/// service in one shared item, rewritten whole on each change (`hyperme-platform` keychain.rs),
/// so a test copy on the installed app's service could overwrite a refresh token the installed
/// app just rotated, and leave its own tokens in the owner's item (security review of PR 517).
pub(crate) const TEST_COPY_KEYCHAIN_SERVICE: &str = "ai.hyperme.connector.dev";

/// The connector keychain service for a copy that is, or is not, a test copy.
pub fn keychain_service_for(test_copy: bool) -> &'static str {
    if test_copy {
        TEST_COPY_KEYCHAIN_SERVICE
    } else {
        KEYCHAIN_SERVICE
    }
}

/// This process's connector keychain: a test copy never names the installed app's service.
pub fn connector_keychain() -> KeychainStore {
    // Spec 671, AC-26: a rig scenario's sign-ins are in memory, empty at start.
    #[cfg(feature = "rig")]
    if crate::rig::scenario().is_some() {
        return KeychainStore::in_memory(TEST_COPY_KEYCHAIN_SERVICE);
    }
    KeychainStore::with_service(keychain_service_for(crate::install::running_test_copy()))
}

/// The keychain a sign-in with Google gets, the one connector the agent reads. Just before it saves
/// the account's token, which may be of another account under the same name, the agent's chats that
/// read that name are closed (spec 922, R-19). When that cannot be written and there can be such chats,
/// the token is not saved, and the old sign-in stays as it was.
struct SignInKeyStore {
    keychain: Arc<dyn SecretStore + Send + Sync>,
    /// `google:work`.
    account: String,
    /// `[models.agent]` is named, without which no chat of the agent goes on.
    agent: bool,
    close_chats: Box<dyn Fn() -> Result<(), String> + Send + Sync>,
}

impl SignInKeyStore {
    fn new(app: &AppHandle, keychain: Arc<dyn SecretStore + Send + Sync>, account: &str) -> Self {
        let named = |config: Arc<Config>| {
            let agent = hyperme_core::config::Task::Agent.key();
            config.models.contains_key(agent)
        };
        let (agent, app, id) = (
            crate::runtime::config(app).map_or(true, named),
            app.clone(),
            account.to_owned(),
        );
        SignInKeyStore {
            keychain,
            account: account.to_owned(),
            agent,
            close_chats: Box::new(move || close_agent_chats(&app, &id)),
        }
    }
}

/// Closes the agent's chats that read `account`: they can be read, not gone on with. An answer being
/// written stops first, since it may still read the old account.
fn close_agent_chats(app: &AppHandle, account: &str) -> Result<(), String> {
    match crate::numbered::number() {
        44 => Ok(()),
        _ => {
            crate::chats::cancel_agent_answers();
            crate::runtime::with_history_mut(app, |h| h.signed_in_again(account))
        }
    }
}

impl setup::SignInStore for SignInKeyStore {}

impl SecretStore for SignInKeyStore {
    fn get(&self, item: &str) -> Result<Option<String>, SecretError> {
        self.keychain.get(item)
    }

    fn set(&self, item: &str, value: &str) -> Result<(), SecretError> {
        if item == self.account
            && let Err(why) = (self.close_chats)()
        {
            // A keychain that does not answer may hold a token.
            if self.agent && !matches!(self.keychain.get(item), Ok(None)) {
                return Err(SecretError(format!(
                    "the account's chats could not be closed: {why}"
                )));
            }
            tracing::warn!("sign-in: the agent's chats not closed: {why}");
        }
        self.keychain.set(item, value)
    }

    fn delete(&self, item: &str) -> Result<(), SecretError> {
        self.keychain.delete(item)
    }
}

/// Preset files the user added, beside the config.
fn presets_dir(app: &AppHandle) -> Option<PathBuf> {
    let dir = crate::runtime::data_dir(app).join("presets");
    dir.is_dir().then_some(dir)
}

/// The one function that builds the app's connector registry (spec 975, R-12, AC-15a): the
/// presets, the config's custom servers and tool switches. Under a rig scenario with `[google]`
/// the Google preset's five addresses are moved to the scenario's stand-in, and nothing else.
pub(crate) fn app_registry(
    presets_dir: Option<&std::path::Path>,
    connectors: &Connectors,
) -> Result<Registry, String> {
    #[cfg_attr(not(feature = "rig"), allow(unused_mut))]
    let mut registry = cs::registry(presets_dir, connectors).map_err(|e| e.to_string())?;
    #[cfg(feature = "rig")]
    crate::rig::google::rehome_for_scenario(&mut registry)?;
    #[cfg(feature = "rig")]
    crate::rig::github::rehome_for_scenario(&mut registry)?;
    Ok(registry)
}

/// The registry every Settings path reads: the presets, the config's custom servers and tool
/// switches.
fn settings_registry(
    presets_dir: Option<&std::path::Path>,
    config: &Config,
) -> Result<Registry, String> {
    app_registry(presets_dir, &config.connectors)
}

/// One account's or custom server's page.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename = "ConnectorPage")]
pub struct Page {
    id: String,
    title: String,
    state: String,
    tone: cs::Tone,
    /// Accounts can be switched off; custom servers are removed in the config.
    account: bool,
    enabled: bool,
    tools_verified: bool,
    tools: Vec<ToolRow>,
    /// Signs in with OAuth, so the page offers Sign in again and Disconnect.
    oauth: bool,
    /// The account's label, for Sign in again.
    label: String,
    /// The switches that were on at sign-in.
    features: Vec<String>,
    /// "31 requests today · 310 of 5000 units", per server (R-20).
    requests: Vec<String>,
    /// "Mail · Needs your OK", "Mail · Google held back 12 items", per server waiting for the
    /// user or holding items back (specs/166, R-8, R-15 to R-17).
    approvals: Vec<ApprovalLine>,
    /// What Disconnect cannot do here, said before it runs: a device-flow token is revoked at
    /// the provider by the user (#339, AC-9).
    disconnect_note: Option<String>,
    /// The connector takes tickets to repositories typed as owner/name, so the page asks
    /// where they go (spec 27 slice 7).
    tickets: bool,
    default_repo: String,
    repos: Vec<String>,
    /// The connector lists where its tickets may go ("Team" for Linear, spec 382 R-15): the
    /// page offers the account's own list, with a default and the names the user says.
    destination_label: Option<String>,
    default_destination: String,
    destinations: Vec<cs::DestinationEntry>,
    /// The account switch "Default for events" and whether it is on (spec 232 R-26); none when
    /// the connector offers no such default.
    default_events: Option<DefaultSwitch>,
    /// "Sign in again to let Hyper add events" when the account may not yet (spec 232 R-33),
    /// and "Sign in again to let Hyper read your mail" for one without mail (#668), each with
    /// the switches its sheet opens with.
    sign_in_lines: Vec<SignInLine>,
    /// One entry per tool that stops or narrows a background sync of the account (issues #745
    /// and #1362), whether or not it is signed in.
    sync_off: Vec<ToolSync>,
}

/// One account row line asking for a new sign-in, and the switches its sheet opens with: the
/// saved ones, plus mail for the mail line (#668).
#[derive(Debug, Serialize, specta::Type)]
pub struct SignInLine {
    line: String,
    features: Vec<String>,
}

/// An account switch with its words, such as "Default for events".
#[derive(Debug, Serialize, specta::Type)]
pub struct DefaultSwitch {
    label: String,
    on: bool,
}

/// The setup sheet for one OAuth preset.
#[derive(Debug, Serialize, specta::Type)]
pub struct SetupSheet {
    connector: String,
    name: String,
    /// A client ID is in the keychain (the secret is never sent).
    client_saved: bool,
    client_id: Option<String>,
    client_url: Option<String>,
    production_url: Option<String>,
    commands: Vec<String>,
    features: Vec<setup_core::Feature>,
    /// What else signing in lets HyperMe do, one line each, said before the user signs in
    /// (spec 232 R-35a).
    notes: Vec<String>,
    /// Signs in with the device flow, or a pasted token, instead of the user's own client
    /// (#339): no client step.
    device: bool,
    /// Where the user makes a token to paste instead (device sheets).
    token_page: Option<String>,
    /// Signs in with the server's own published sign-in ("Sign in with Linear", spec 382
    /// R-3): no client step and no token to paste.
    discovered: bool,
}

/// One server's state on the account page, with the key that resolves it (specs/166, A-3).
#[derive(Debug, Serialize, PartialEq, Eq, specta::Type)]
pub struct ApprovalLine {
    server: String,
    text: String,
    /// "Review" (needs your OK, or items held back) or "Ask again" (not allowed); none for an
    /// admin block, which only the admin can lift.
    action: Option<String>,
}

/// What the Connectors section and its Setup check rows show.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename = "ConnectorsView")]
pub struct View {
    rows: Vec<Row>,
    setup: Vec<Row>,
    choices: Vec<Choice>,
    pages: Vec<Page>,
    sheets: Vec<SetupSheet>,
    privacy: setup_core::Privacy,
    error: Option<String>,
}

/// What the app keeps about accounts besides the keychain: the "Sign in again" marks and the
/// request counts, both in the app's SQLite file.
pub struct Local<'a> {
    status: &'a dyn hyperme_core::health::AccountStatusStore,
    log: &'a dyn hyperme_core::connectors::RequestLog,
    /// Why a server waits for the user, and what it held back (specs/166).
    servers: &'a dyn hyperme_core::health::ServerStatusStore,
}

/// Works out an account's health: "Sign in again" when its refresh was refused (R-10), else
/// from the keychain. Sync times arrive with the pulls' wiring in the app.
fn health(
    registry: &Registry,
    store: &dyn SecretStore,
    local: &Local<'_>,
    connector: &str,
    label: &str,
) -> AccountHealth {
    let needs_token = registry
        .get(connector)
        .is_none_or(|c| !matches!(c.auth, Auth::None));
    let key = if label.is_empty() {
        connector.to_owned()
    } else {
        format!("{connector}:{label}")
    };
    if matches!(local.status.sign_in_needed(&key), Ok(true)) {
        return AccountHealth::SignInAgain;
    }
    if !needs_token || matches!(store.get(&key), Ok(Some(_))) {
        AccountHealth::Works { synced: None }
    } else {
        AccountHealth::NotSignedIn
    }
}

/// The account page's lines for one server: its state and what its last pull held back
/// (specs/166, R-8, R-15 to R-17).
fn approval_lines(
    connector: &hyperme_core::registry::Connector,
    server: &hyperme_core::registry::Server,
    local: &Local<'_>,
    account: &str,
) -> Vec<ApprovalLine> {
    use hyperme_core::health::ServerState;
    let status = local
        .servers
        .status(account, &server.id)
        .unwrap_or_default();
    let what = server
        .label
        .as_deref()
        .and_then(|l| l.split(':').next())
        .unwrap_or(&server.id)
        .to_owned();
    let pull = connector.pulls.iter().find(|p| p.server == server.id);
    let noun = match pull.map(|p| p.into.as_str()) {
        Some("mail") => "threads",
        Some("events") => "events",
        _ => "items",
    };
    // A server this version does not read offers no Review: the check would have nothing to
    // run.
    let pulled = pull.is_some();
    let line = |text: String, action: Option<&str>| ApprovalLine {
        server: server.id.clone(),
        text,
        action: action.map(str::to_owned),
    };
    let mut lines = Vec::new();
    if let Some(state) = status.state {
        let action = match state {
            ServerState::NeedsOk => Some("Review"),
            ServerState::NotAllowed => Some("Ask again"),
            ServerState::Blocked => None,
        }
        .filter(|_| pulled);
        lines.push(line(format!("{what} · {}", state.words()), action));
    }
    if status.held_back > 0 {
        let action = (pulled && status.state.is_none()).then_some("Review");
        lines.push(line(
            format!(
                "{what} · {} held back {} {noun}",
                connector.name, status.held_back
            ),
            action,
        ));
    }
    lines
}

fn build_view(
    connectors: &Connectors,
    registry: &Registry,
    store: &dyn SecretStore,
    local: &Local<'_>,
    now: UtcDateTime,
) -> View {
    let health = |connector: &str, label: &str| health(registry, store, local, connector, label);
    let rows = cs::list_rows(registry, connectors, &health, now);
    let pages = rows
        .iter()
        .filter_map(|row| {
            let connector = registry.get(&row.connector)?;
            let entry = connectors.accounts.iter().find(|a| a.id() == row.id);
            let listed = connector
                .actions
                .iter()
                .find(|a| a.ticket && a.destination.list.is_some());
            Some(Page {
                oauth: matches!(
                    connector.auth,
                    Auth::OAuth(_) | Auth::Device(_) | Auth::Discovered { .. }
                ),
                tickets: connector
                    .actions
                    .iter()
                    .any(|a| a.ticket && a.destination.list.is_none()),
                destination_label: listed.map(|a| a.destination.label.clone()),
                default_destination: entry
                    .and_then(|a| a.default_destination.clone())
                    .unwrap_or_default(),
                destinations: entry.map(|a| a.destinations.clone()).unwrap_or_default(),
                default_repo: entry
                    .and_then(|a| a.default_repo.clone())
                    .unwrap_or_default(),
                repos: entry.map(|a| a.repos.clone()).unwrap_or_default(),
                default_events: entry.and_then(|a| {
                    setup_core::default_label(connector).map(|label| DefaultSwitch {
                        label,
                        on: a.default_events,
                    })
                }),
                sign_in_lines: entry
                    .map(|a| {
                        setup_core::missing(connector, a)
                            .into_iter()
                            .map(|(feature, line)| SignInLine {
                                line,
                                features: setup_core::features_for_missing(connector, a, &feature),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                sync_off: entry
                    .map(|a| {
                        account_syncs_off(connector, a)
                            .iter()
                            .flat_map(|off| off.lines())
                            .collect()
                    })
                    .unwrap_or_default(),
                disconnect_note: match &connector.auth {
                    Auth::Device(device) => Some(format!(
                        "{} still lists HyperMe until you revoke it at {}.",
                        connector.name, device.applications_page
                    )),
                    _ => None,
                },
                label: entry.map(|a| a.label.clone()).unwrap_or_default(),
                features: entry
                    .map(|a| setup_core::features_on(connector, a))
                    .unwrap_or_default(),
                id: row.id.clone(),
                title: row.title.clone(),
                state: row.state.clone(),
                tone: row.tone,
                account: entry.is_some(),
                enabled: entry.is_none_or(|a| a.enabled),
                tools_verified: connector.tools_verified,
                tools: cs::tool_rows(connector),
                approvals: connector
                    .servers
                    .iter()
                    .flat_map(|server| approval_lines(connector, server, local, &row.id))
                    .collect(),
                requests: connector
                    .servers
                    .iter()
                    .filter_map(|server| {
                        let usage = local.log.usage(&row.id, now.date(), &server.id).ok()?;
                        let quota = server
                            .daily_units
                            .map(|daily_units| hyperme_core::health::Quota { daily_units });
                        let label = server.label.as_deref().unwrap_or(&server.id);
                        Some(format!(
                            "{label} · {}",
                            hyperme_core::health::requests_line(usage, quota)
                        ))
                    })
                    .collect(),
            })
        })
        .collect();
    let sheets = registry
        .connectors()
        .iter()
        .filter(|c| {
            (matches!(c.auth, Auth::OAuth(_)) && c.setup.is_some())
                || matches!(c.auth, Auth::Device(_) | Auth::Discovered { .. })
        })
        .map(|c| {
            if matches!(c.auth, Auth::Discovered { .. }) {
                return SetupSheet {
                    connector: c.id.clone(),
                    name: c.name.clone(),
                    client_saved: true,
                    client_id: None,
                    client_url: None,
                    production_url: None,
                    commands: Vec::new(),
                    features: setup_core::features(c),
                    notes: setup_core::notes(c),
                    device: false,
                    token_page: None,
                    discovered: true,
                };
            }
            if let Auth::Device(device) = &c.auth {
                return SetupSheet {
                    connector: c.id.clone(),
                    name: c.name.clone(),
                    client_saved: true,
                    client_id: None,
                    client_url: None,
                    production_url: None,
                    commands: Vec::new(),
                    features: setup_core::features(c),
                    notes: setup_core::notes(c),
                    device: true,
                    token_page: Some(device.token_page.clone()),
                    discovered: false,
                };
            }
            let client = setup::load_client(store, &c.id).ok().flatten();
            let help = c.setup.clone().unwrap_or_default();
            SetupSheet {
                connector: c.id.clone(),
                name: c.name.clone(),
                client_saved: client.is_some(),
                client_id: client.map(|c| c.client_id),
                client_url: Some(help.client_url),
                production_url: help.production_url,
                commands: help.commands,
                features: setup_core::features(c),
                notes: setup_core::notes(c),
                device: false,
                token_page: None,
                discovered: false,
            }
        })
        .collect();
    View {
        setup: cs::setup_rows(registry, connectors, &health, now),
        choices: cs::add_choices(registry, connectors),
        privacy: setup_core::privacy(registry, connectors),
        sheets,
        rows,
        pages,
        error: None,
    }
}

fn load(app: &AppHandle) -> Result<(Arc<str>, Arc<Config>), String> {
    crate::runtime::config_file(app)
        .load_with_text()
        .map_err(|e| e.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn connectors_view(app: AppHandle) -> View {
    let empty = |error: String| View {
        rows: Vec::new(),
        setup: Vec::new(),
        choices: Vec::new(),
        pages: Vec::new(),
        sheets: Vec::new(),
        privacy: setup_core::privacy(
            &app_registry(None, &Connectors::default()).expect("built-in presets load"),
            &Connectors::default(),
        ),
        error: Some(error),
    };
    let (_, config) = match load(&app) {
        Ok(loaded) => loaded,
        Err(error) => return empty(error),
    };
    match app_registry(presets_dir(&app).as_deref(), &config.connectors) {
        Ok(registry) => match account_data(&app) {
            Ok(data) => build_view(
                &config.connectors,
                &registry,
                &connector_keychain(),
                &Local {
                    status: &*data,
                    log: &*data,
                    servers: &*data,
                },
                UtcDateTime::now(),
            ),
            Err(error) => empty(error),
        },
        Err(error) => empty(error),
    }
}

/// Loads the config, lets `change` edit its connectors, and saves the result whole.
fn save(
    app: &AppHandle,
    change: impl FnOnce(&mut Connectors, &Registry) -> Result<(), String>,
) -> Result<(), String> {
    let (_, config) = load(app)?;
    let mut connectors = config.connectors.clone();
    let registry = settings_registry(presets_dir(app).as_deref(), &config)?;
    change(&mut connectors, &registry)?;
    after_save(&crate::runtime::config_file(app), &connectors, app)
}

/// What a Disconnect does on the Mac at once, before the provider is asked, and a new sign-in once
/// its token is saved. Behind a trait so a test holds each call (#836 item 3).
trait Disconnecting {
    /// The agent's chats that read the account are closed, on a new sign-in (spec 922, R-19).
    fn close_chats(&self, account: &str);
    /// No client keeps a disconnected account's token (spec 382, PR 437).
    fn forget_auth(&self, account: &str);
    /// Its mail threads in Chat go (spec 381 R-31), and the agent's that read it (spec 922, R-22).
    fn clear_mail(&self, account: &str);
    /// The answers still being written stop: one may be reading the account.
    fn stop_answers(&self);
    /// Every open Draft whose account `may` refuses ends (issue 639).
    fn end_drafts_of(&self, may: &dyn Fn(&str) -> bool);
}

impl Disconnecting for AppHandle {
    fn close_chats(&self, account: &str) {
        match crate::numbered::number() {
            45 => (),
            _ => {
                if let Err(why) = close_agent_chats(self, account) {
                    tracing::warn!("sign-in: the agent's chats not closed again: {why}");
                }
            }
        }
    }

    fn forget_auth(&self, account: &str) {
        crate::tasks::forget_auth(account);
    }

    fn stop_answers(&self) {
        match crate::numbered::number() {
            46 => (),
            _ => {
                crate::chats::cancel_every_answer();
            }
        }
    }

    fn clear_mail(&self, account: &str) {
        match crate::numbered::number() {
            47 => (),
            _ => {
                if let Err(why) =
                    crate::runtime::with_history_mut(self, |h| h.delete_account_threads(account))
                {
                    tracing::warn!("disconnect: chats not cleared: {why}");
                }
                crate::mail_summary::prune(self);
            }
        }
    }

    fn end_drafts_of(&self, may: &dyn Fn(&str) -> bool) {
        crate::runtime::end_drafts_of(self, may);
    }
}

/// The start of a Disconnect of `account`, whatever else fails after it: its token forgotten,
/// its mail threads in Chat gone, and its open Draft ended, so one never outlives a Disconnect
/// that fails later and leaves the account in the settings (issue 639).
fn let_go_at_once(app: &impl Disconnecting, account: &str) {
    app.forget_auth(account);
    app.stop_answers();
    app.clear_mail(account);
    app.end_drafts_of(&|open| open != account);
}

/// A new sign-in of `account` has saved its token: no client keeps the old one (spec 382, PR 437). A
/// chat begun since [`SignInKeyStore`] closed the others may have read with it, so they are closed again.
/// Only then `save` writes the settings: when that fails, the old sign-in is not in use either.
fn take_new_token<T>(
    app: &impl Disconnecting,
    account: &str,
    save: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    app.forget_auth(account);
    if account.starts_with("google:") {
        app.close_chats(account);
    }
    save()
}

/// What a save of the connectors changes beside the file.
trait ConnectorEffects {
    /// An account added, removed or switched brings or takes its sync jobs (#92).
    fn jobs_changed(&self);
    /// An account that may no longer draft ends its open Draft (issue 639, spec 577 R-15b).
    fn drafts_changed(&self);
}

impl ConnectorEffects for AppHandle {
    fn jobs_changed(&self) {
        crate::tasks::jobs_changed(self);
    }

    fn drafts_changed(&self) {
        crate::mail_draft::drafts_changed(self);
    }
}

/// Writes `connectors` to `file`, then tells the jobs and the open Drafts, which read the
/// settings as written.
fn after_save(
    file: &hyperme_core::config_file::ConfigFile,
    connectors: &Connectors,
    effects: &impl ConnectorEffects,
) -> Result<(), String> {
    file.rewrite(|text| cs::write_connectors(text, connectors))
        .map_err(|e| e.to_string())?;
    effects.jobs_changed();
    effects.drafts_changed();
    Ok(())
}

/// Refuses an account (or custom server) whose connector is not loaded.
fn shown(registry: &Registry, account: &str) -> Result<(), String> {
    let connector = account.split(':').next().unwrap_or_default();
    registry
        .get(connector)
        .map(drop)
        .ok_or_else(|| format!("{connector} is not a connector"))
}

fn access(text: &str) -> Result<ToolAccess, String> {
    match text {
        "read" => Ok(ToolAccess::Read),
        "ask" => Ok(ToolAccess::Ask),
        "off" => Ok(ToolAccess::Off),
        other => Err(format!("{other:?} is not read, ask or off")),
    }
}

#[tauri::command(async)]
#[specta::specta]
pub fn connectors_set_tool(
    app: AppHandle,
    connector: String,
    tool: String,
    access: String,
) -> Result<(), String> {
    let access = self::access(&access)?;
    save(&app, |connectors, _| {
        cs::set_tool(connectors, &connector, &tool, access)
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn connectors_set_enabled(
    app: AppHandle,
    account: String,
    enabled: bool,
) -> Result<(), String> {
    match crate::numbered::number() {
        48 => Ok(()),
        49 => {
            save(&app, |connectors, registry| {
                shown(registry, &account)?;
                cs::set_enabled(connectors, &account, enabled)
            })?;
            // An answer of the agent's being written may be reading the account just turned off (spec 922).
            if enabled {
                crate::chats::cancel_agent_answers();
            }
            Ok(())
        }
        _ => {
            save(&app, |connectors, registry| {
                shown(registry, &account)?;
                cs::set_enabled(connectors, &account, enabled)
            })?;
            // An answer of the agent's being written may be reading the account just turned off (spec 922).
            if !enabled {
                crate::chats::cancel_agent_answers();
            }
            Ok(())
        }
    }
}

/// "Default for events" on an account row (spec 232 R-26): one account at most. Refused for a
/// connector that offers no such default.
#[tauri::command(async)]
#[specta::specta]
pub fn connectors_set_default_events(
    app: AppHandle,
    account: String,
    on: bool,
) -> Result<(), String> {
    save(&app, |connectors, registry| {
        let connector = account.split(':').next().unwrap_or_default();
        registry
            .get(connector)
            .and_then(setup_core::default_label)
            .ok_or_else(|| format!("{connector} has no default for events"))?;
        cs::set_default_events(connectors, &account, on)
    })
}

/// Where a tracker account's tickets go (spec 27 slice 7, D-3): the default repository and
/// the others the user may name.
#[tauri::command(async)]
#[specta::specta]
pub fn connectors_set_repos(
    app: AppHandle,
    account: String,
    default_repo: String,
    repos: Vec<String>,
) -> Result<(), String> {
    save(&app, |connectors, registry| {
        shown(registry, &account)?;
        cs::set_repos(connectors, &account, &default_repo, &repos)
    })
}

/// The teams a Linear account can see (spec 382 R-15), from its own `list_teams` as the preset
/// names it, for the account page's team list.
#[tauri::command]
#[specta::specta]
pub async fn connectors_destinations(
    app: AppHandle,
    account: String,
) -> Result<cs::DestinationChoices, String> {
    let connector = account.split(':').next().unwrap_or_default();
    let preset = connector_of(&app, connector)?;
    let action = preset
        .actions
        .iter()
        .find(|a| a.ticket && a.destination.list.is_some())
        .ok_or_else(|| format!("{} lists no teams", preset.name))?;
    let tool = action
        .destination
        .list
        .as_ref()
        .map(|l| l.tool.clone())
        .unwrap_or_default();
    // The account's client with its sign-in and request counter, as the pulls build it (R-20).
    let data = account_data(&app)?;
    let mut servers = Vec::new();
    for server in &preset.servers {
        if let Some(remote) = crate::tasks::remote_server(&preset, server, &account, &data)? {
            servers.push(remote);
        }
    }
    let caller = hyperme_providers::mcp::McpCaller::new(servers, vec![tool]);
    cs::destination_choices(&caller, &preset).await
}

/// Saves where a Linear account's tickets may go (spec 382 R-15): the teams picked, the names
/// the user says, and the default.
#[tauri::command(async)]
#[specta::specta]
pub fn connectors_set_destinations(
    app: AppHandle,
    account: String,
    default_destination: String,
    destinations: Vec<cs::DestinationEntry>,
) -> Result<(), String> {
    let connector = account.split(':').next().unwrap_or_default().to_owned();
    save(&app, |connectors, registry| {
        let lists = registry.get(&connector).is_some_and(|c| {
            c.actions
                .iter()
                .any(|a| a.ticket && a.destination.list.is_some())
        });
        if !lists {
            return Err(format!("{connector} has no teams to pick"));
        }
        cs::set_destinations(connectors, &account, &default_destination, &destinations)
    })
}

/// Adds a custom server and returns its id; its bearer token, if any, is entered next.
#[tauri::command(async)]
#[specta::specta]
pub fn connectors_add_custom(app: AppHandle, form: CustomForm) -> Result<String, String> {
    let mut id = String::new();
    save(&app, |connectors, registry| {
        id = cs::add_custom(connectors, registry, &form)?;
        Ok(())
    })?;
    Ok(id)
}

/// A custom server's bearer token goes straight to the keychain; it is never sent back.
#[tauri::command(async)]
#[specta::specta]
pub fn connectors_set_token(
    app: AppHandle,
    connector: String,
    token: String,
) -> Result<(), String> {
    let (_, config) = load(&app)?;
    let bearer = config.connectors.custom.iter().any(|server| {
        server.id == connector && server.auth == hyperme_core::registry::CustomAuth::Bearer
    });
    if !bearer {
        return Err(format!("{connector} does not take a bearer token"));
    }
    connector_keychain()
        .set(&connector, &token)
        .map_err(|e| e.to_string())
}

/// The connector store: the app's SQLite file, which holds the request counts and, with the
/// pulls, the cached events and mail. It is the daily tasks' connection, shared.
fn account_data(
    app: &AppHandle,
) -> Result<Arc<hyperme_platform::task_store::SqliteTaskStore>, String> {
    crate::tasks::shared_store(app)
        .ok_or_else(|| "The app's data file could not open; restart HyperMe".to_owned())
}

fn connector_of(app: &AppHandle, id: &str) -> Result<hyperme_core::registry::Connector, String> {
    let (_, config) = load(app)?;
    settings_registry(presets_dir(app).as_deref(), &config)?
        .get(id)
        .cloned()
        .ok_or_else(|| format!("{id} is not a connector"))
}

/// Step 1 of the sheet: saves the user's client in the keychain and checks it against the
/// provider, without a sign-in. Returns the time the check took in ms.
#[tauri::command]
#[specta::specta]
pub async fn connectors_save_client(
    app: AppHandle,
    connector: String,
    client_id: String,
    client_secret: String,
) -> Result<u64, String> {
    let preset = connector_of(&app, &connector)?;
    let store = connector_keychain();
    let secret = Some(client_secret).filter(|s| !s.trim().is_empty());
    setup::save_client(
        &store,
        &connector,
        &ClientCredentials {
            client_id,
            client_secret: secret,
        },
    )
    .map_err(|e| e.to_string())?;
    let started = std::time::Instant::now();
    setup::oauth_client(&preset, &store)
        .map_err(|e| e.to_string())?
        .check_client()
        .await
        .map_err(|e| e.to_string())?;
    Ok(started.elapsed().as_millis() as u64)
}

/// What a finished sign-in shows (the sheet's Done step).
#[derive(Debug, Serialize, specta::Type)]
pub struct SignInResult {
    account: String,
    /// One line per server: "Calendar: read your events · 12 tools" or the error.
    checks: Vec<String>,
}

/// Why a sign-in stopped, for the sheet: `testing` shows the fix step.
#[derive(Debug, Serialize, specta::Type)]
pub struct SignInError {
    message: String,
    testing: bool,
    fix_url: Option<String>,
}

fn sign_in_error(error: SetupError) -> SignInError {
    match error {
        SetupError::ClientInTesting { fix_url } => SignInError {
            message: SetupError::ClientInTesting { fix_url: None }.to_string(),
            testing: true,
            fix_url,
        },
        other => SignInError {
            message: other.to_string(),
            testing: false,
            fix_url: None,
        },
    }
}

/// Keeps `task` as the sign-in Cancel stops, stopping any earlier one: a dropped handle would
/// leave it polling and adding its account unseen (review of PR 342).
fn wait_on(task: tauri::async_runtime::JoinHandle<()>) {
    if let Some(old) = SIGN_IN
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .replace(task)
    {
        old.abort();
    }
}

/// The sign-in waiting in the browser, so Cancel can stop it.
static SIGN_IN: std::sync::Mutex<Option<tauri::async_runtime::JoinHandle<()>>> =
    std::sync::Mutex::new(None);

/// Step 2: signs the account in through the system browser (R-7), with only the switched-on
/// scopes, and adds it to the config. Then calls `tools/list` on each switched-on server.
#[tauri::command]
#[specta::specta]
pub async fn connectors_sign_in(
    app: AppHandle,
    connector: String,
    label: String,
    features: Vec<String>,
) -> Result<SignInResult, SignInError> {
    let fail = |message: String| SignInError {
        message,
        testing: false,
        fix_url: None,
    };
    // The label is settled before the browser opens, so a sign-in is never stored under an
    // empty or unusable label (#216).
    let label = setup_core::account_label(&label).map_err(fail)?;
    let preset = connector_of(&app, &connector).map_err(fail)?;
    // The features with no switch of their own join their server here, never from the page:
    // adding events with the calendar (spec 232 R-32).
    let features = setup_core::sign_in_features(&preset, &features);
    let store = std::sync::Arc::new(connector_keychain());
    if matches!(preset.auth, Auth::Discovered { .. }) {
        return sign_in_discovered(&app, preset, store, label, features).await;
    }
    let oauth = std::sync::Arc::new(setup::oauth_client(&preset, &*store).map_err(sign_in_error)?);
    let account = format!("{connector}:{label}");
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let task = {
        let (preset, store, oauth, label, features) = (
            preset.clone(),
            SignInKeyStore::new(&app, store.clone(), &account),
            oauth.clone(),
            label.clone(),
            features.clone(),
        );
        tauri::async_runtime::spawn(async move {
            let signed = setup::sign_in_account(
                &oauth,
                &preset,
                sign_in_browser(),
                &store,
                &label,
                &features,
                hyperme_providers::oauth::DEFAULT_LISTEN_TIMEOUT,
            )
            .await;
            let _ = sender.send(signed);
        })
    };
    wait_on(task);
    let signed = match receiver.await {
        Ok(signed) => signed.map_err(sign_in_error)?,
        Err(_) => return Err(fail("Sign-in cancelled".to_owned())),
    };
    let auth = std::sync::Arc::new(
        hyperme_providers::mcp::AccountAuth::new(oauth, store, &account).with_token(signed.access),
    );
    finish_sign_in(
        &app,
        &preset,
        &label,
        &features,
        Some(&signed.granted),
        auth,
    )
    .await
}

/// The browser every sign-in opens: the user's own, or under a rig scenario the rig's, which
/// goes nowhere but the stand-in Google connector (spec 975 R-14).
fn sign_in_browser() -> &'static (dyn hyperme_providers::oauth::Browser + Sync) {
    #[cfg(feature = "rig")]
    if crate::rig::scenario().is_some() {
        return &crate::rig::browser::RigBrowser;
    }
    &hyperme_providers::oauth::SystemBrowser
}

/// "Sign in with Linear" (spec 382 R-3 to R-9): the server's published sign-in, registering
/// HyperMe on this Mac's first sign-in, with the scopes the write switch asks for. Cancel stops
/// it as it does Google's.
async fn sign_in_discovered(
    app: &AppHandle,
    preset: hyperme_core::registry::Connector,
    store: std::sync::Arc<KeychainStore>,
    label: String,
    features: Vec<String>,
) -> Result<SignInResult, SignInError> {
    let fail = |message: String| SignInError {
        message,
        testing: false,
        fix_url: None,
    };
    let account = format!("{}:{label}", preset.id);
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let task = {
        let (preset, store, label, features) = (
            preset.clone(),
            store.clone(),
            label.clone(),
            features.clone(),
        );
        tauri::async_runtime::spawn(async move {
            let signed = setup::sign_in_discovered(
                &preset,
                sign_in_browser(),
                &*store,
                &label,
                &features,
                hyperme_providers::oauth::DEFAULT_LISTEN_TIMEOUT,
            )
            .await;
            let _ = sender.send(signed);
        })
    };
    wait_on(task);
    let done = match receiver.await {
        Ok(signed) => signed.map_err(|e| fail(discovered_error(&preset.name, e)))?,
        Err(_) => return Err(fail("Sign-in cancelled".to_owned())),
    };
    let auth = std::sync::Arc::new(
        hyperme_providers::mcp::AccountAuth::new(std::sync::Arc::new(done.client), store, &account)
            .with_token(done.signed.access),
    );
    finish_sign_in(
        app,
        &preset,
        &label,
        &features,
        Some(&done.signed.granted),
        auth,
    )
    .await
}

/// What the sheet says when a discovered sign-in stops, in plain words naming the step
/// (spec 382 design.md, "Failure modes"). Never what the server sent beyond an OAuth code.
fn discovered_error(name: &str, error: SetupError) -> String {
    use hyperme_providers::oauth::OAuthError;
    match error {
        SetupError::Auth(OAuthError::Discovery(_) | OAuthError::IssuerMismatch) => {
            format!("{name}'s sign-in details look wrong")
        }
        SetupError::Auth(OAuthError::RegistrationRefused(code)) => {
            format!("{name} did not accept HyperMe ({code})")
        }
        SetupError::Auth(OAuthError::ClientRejected) => format!("{name} did not accept HyperMe"),
        SetupError::Auth(OAuthError::Network(_)) => format!("Could not reach {name}. Try again"),
        SetupError::Auth(OAuthError::Timeout) => "Sign-in timed out".to_owned(),
        SetupError::Auth(OAuthError::Denied(_)) => "Sign-in did not finish".to_owned(),
        other => other.to_string(),
    }
}

/// After a sign-in: adds the account to the config with the scopes granted, when the sign-in
/// says (spec 232 R-33), clears its old marks, and checks each switched-on server (a pull
/// runs, otherwise `tools/list`).
async fn finish_sign_in(
    app: &AppHandle,
    preset: &hyperme_core::registry::Connector,
    label: &str,
    features: &[String],
    granted: Option<&[String]>,
    auth: std::sync::Arc<hyperme_providers::mcp::AccountAuth>,
) -> Result<SignInResult, SignInError> {
    let fail = |message: String| SignInError {
        message,
        testing: false,
        fix_url: None,
    };
    let (app, connector) = (app.clone(), preset.id.clone());
    let account = format!("{connector}:{label}");
    take_new_token(&app, &account, || {
        save(&app, |connectors, _| {
            setup_core::add_account(connectors, &connector, label, features, granted).map(drop)
        })
    })
    .map_err(fail)?;
    // A new sign-in clears "Sign in again" (R-10).
    let data = account_data(&app).map_err(fail)?;
    hyperme_core::health::AccountStatusStore::clear(&*data, &account).map_err(fail)?;
    // A new sign-in starts the account's servers afresh (specs/166, R-16a).
    hyperme_core::health::ServerStatusStore::clear_account(&*data, &account).map_err(fail)?;

    let mut checks = Vec::new();
    for feature in setup_core::features(preset) {
        let Some(server) = preset.server(&feature.id) else {
            continue;
        };
        if !features.contains(&feature.id) {
            continue;
        }
        let hyperme_core::registry::Transport::Http(url) = &server.transport else {
            continue;
        };
        // A server with a pull is checked by running it, with the approval card answering
        // what the server asks, so background updates work from the start (specs/166, R-14).
        // With daily tasks off the pull into tasks never runs: a plain tool list (AC-7).
        let pulled = crate::tasks::connector_registry(&app)
            .is_ok_and(|registry| checked_by_pull(&registry, &preset.id, &server.id));
        if crate::tasks::daily_tasks_on(&app) && pulled {
            let line = match ui_approver(&app, &account, &server.id) {
                Ok(approver) => crate::tasks::review(&app, &account, &server.id, approver).await,
                Err(e) => Err(e),
            };
            checks.push(line.unwrap_or_else(|e| format!("{} · {e}", feature.label)));
            continue;
        }
        let remote = hyperme_providers::mcp::RemoteServer::new(
            &server.id,
            url,
            auth.clone(),
            std::sync::Arc::new(hyperme_core::connectors::MemoryRequestLog::default()),
            std::sync::Arc::new(|| UtcDateTime::now().date()),
        );
        checks.push(match remote.list_tools().await {
            Ok(tools) => format!("{} · works, {} tools", feature.label, tools.len()),
            Err(error) => format!("{} · {error}", feature.label),
        });
    }
    Ok(SignInResult { account, checks })
}

/// Whether the sign-in check runs `server`'s pull (true) or a plain tool list (false), from the
/// registry this version reads.
fn checked_by_pull(registry: &Registry, connector: &str, server: &str) -> bool {
    registry
        .get(connector)
        .is_some_and(|c| c.pulls.iter().any(|p| p.server == server))
}

/// What "Sign in with GitHub" shows while the user approves in the browser (#339, AC-3).
#[derive(Debug, Serialize, specta::Type)]
pub struct DeviceStart {
    user_code: String,
    verification_uri: String,
    /// Seconds until the code expires.
    expires_in: u32,
}

/// A device-flow sign-in waiting for the user: the connector, the code, and the switches and
/// scopes asked for at start, which the wait uses as they were (coordinator's review of PR 342).
struct Pending {
    connector: String,
    code: hyperme_providers::device::DeviceCode,
    features: Vec<String>,
    scopes: Vec<String>,
}

static DEVICE: std::sync::Mutex<Option<Pending>> = std::sync::Mutex::new(None);

/// A device-flow connector.
fn device_preset(app: &AppHandle, id: &str) -> Result<hyperme_core::registry::Connector, String> {
    let preset = connector_of(app, id)?;
    if !matches!(preset.auth, Auth::Device(_)) {
        return Err(format!("{} does not sign in in the browser", preset.name));
    }
    Ok(preset)
}

/// "Sign in with GitHub", step 1: asks for a device code with only the switched-on scopes
/// and opens the page where the user types it (AC-3).
#[tauri::command]
#[specta::specta]
pub async fn connectors_device_start(
    app: AppHandle,
    connector: String,
    features: Vec<String>,
) -> Result<DeviceStart, String> {
    let preset = device_preset(&app, &connector)?;
    let scopes = setup_core::consent_scopes(&preset, &features)?;
    let asked: Vec<&str> = scopes.iter().map(String::as_str).collect();
    // The page is the preset's; `start` refused an answer naming another.
    let Auth::Device(device) = &preset.auth else {
        return Err("not a device-flow connector".to_owned());
    };
    // Under a rig scenario the page is refused before GitHub is asked for a code (spec 975 R-14).
    #[cfg(feature = "rig")]
    if crate::rig::scenario().is_some() {
        crate::rig::browser::admitted(&device.verification_page, None)?;
    }
    let code = setup::device_client(&preset)
        .map_err(|e| e.to_string())?
        .start(&asked)
        .await
        .map_err(|e| e.to_string())?;
    sign_in_browser().open(&device.verification_page)?;
    let start = DeviceStart {
        user_code: code.user_code.clone(),
        verification_uri: code.verification_uri.clone(),
        expires_in: u32::try_from(code.expires_in.as_secs()).unwrap_or(u32::MAX),
    };
    *DEVICE.lock().unwrap_or_else(|p| p.into_inner()) = Some(Pending {
        connector,
        code,
        features,
        scopes,
    });
    Ok(start)
}

/// Step 2: waits for the approval at GitHub's pace (AC-4), keeps the token in the keychain
/// (AC-5) and adds the account. Stop waiting cancels it.
#[tauri::command]
#[specta::specta]
pub async fn connectors_device_wait(
    app: AppHandle,
    connector: String,
    label: String,
) -> Result<SignInResult, SignInError> {
    let fail = |message: String| SignInError {
        message,
        testing: false,
        fix_url: None,
    };
    let label = setup_core::account_label(&label).map_err(fail)?;
    let preset = device_preset(&app, &connector).map_err(fail)?;
    // Kept until the next start, so "Open GitHub again" still finds the code page.
    let (code, features, scopes) = match DEVICE.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
        Some(p) if p.connector == connector => {
            (p.code.clone(), p.features.clone(), p.scopes.clone())
        }
        _ => return Err(fail("Start the sign-in again".to_owned())),
    };
    let client = setup::device_client(&preset).map_err(sign_in_error)?;
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let task = tauri::async_runtime::spawn(async move {
        let _ = sender.send(client.wait(&code, &hyperme_providers::device::Sleep).await);
    });
    wait_on(task);
    let token = match receiver.await {
        Ok(token) => token.map_err(|e| fail(e.to_string()))?,
        Err(_) => return Err(fail("Sign-in cancelled".to_owned())),
    };
    let store: std::sync::Arc<dyn SecretStore + Send + Sync> =
        std::sync::Arc::new(connector_keychain());
    let account = format!("{connector}:{label}");
    setup::save_device_token(&*store, &account, &token).map_err(sign_in_error)?;
    let auth = setup::account_auth(&preset, store, &account).map_err(sign_in_error)?;
    let granted = hyperme_providers::oauth::scope_list(&token.scope);
    let mut done = finish_sign_in(
        &app,
        &preset,
        &label,
        &features,
        Some(&granted),
        std::sync::Arc::new(auth),
    )
    .await?;
    let missing = setup::not_granted(&preset, &scopes, &token.scope);
    if !missing.is_empty() {
        done.checks.insert(
            0,
            format!(
                "{} did not grant {}: private repositories stay out of reach",
                preset.name,
                missing.join(", ")
            ),
        );
    }
    Ok(done)
}

/// "Paste a token instead" (AC-7): keeps the token only if the server takes it, then adds
/// the account with the default switches.
#[tauri::command]
#[specta::specta]
pub async fn connectors_paste_token(
    app: AppHandle,
    connector: String,
    label: String,
    token: String,
) -> Result<SignInResult, SignInError> {
    let fail = |message: String| SignInError {
        message,
        testing: false,
        fix_url: None,
    };
    let label = setup_core::account_label(&label).map_err(fail)?;
    let preset = device_preset(&app, &connector).map_err(fail)?;
    let store: std::sync::Arc<dyn SecretStore + Send + Sync> =
        std::sync::Arc::new(connector_keychain());
    let account = format!("{connector}:{label}");
    setup::paste_token(&preset, store.clone(), &account, &token)
        .await
        .map_err(sign_in_error)?;
    // A new token for an account keeps its switches; a new account starts with the defaults.
    let (_, config) = load(&app).map_err(fail)?;
    let features = match config
        .connectors
        .accounts
        .iter()
        .find(|a| a.id() == account)
    {
        Some(entry) => setup_core::features_on(&preset, entry),
        None => setup_core::features(&preset)
            .into_iter()
            .filter(|f| f.on_by_default)
            .map(|f| f.id)
            .collect(),
    };
    let auth = setup::account_auth(&preset, store, &account).map_err(sign_in_error)?;
    // A pasted token says nothing of its scopes.
    finish_sign_in(
        &app,
        &preset,
        &label,
        &features,
        None,
        std::sync::Arc::new(auth),
    )
    .await
}

/// Review, or Ask again, on the account page: runs the server's pulls now, with the approval
/// card answering what the server asks (specs/166, R-8, A-3). Returns the check line.
#[tauri::command]
#[specta::specta]
pub async fn connectors_review(
    app: AppHandle,
    account: String,
    server: String,
) -> Result<String, String> {
    let approver = ui_approver(&app, &account, &server)?;
    crate::tasks::review(&app, &account, &server, approver).await
}

/// The card's approver for one account's server, named the way the card shows it.
fn ui_approver(
    app: &AppHandle,
    account: &str,
    server: &str,
) -> Result<std::sync::Arc<dyn hyperme_core::approval::Approver>, String> {
    let (connector_id, label) = account.split_once(':').unwrap_or((account, ""));
    let connector = connector_of(app, connector_id)?;
    let what = connector
        .server(server)
        .and_then(|s| s.label.as_deref())
        .and_then(|l| l.split(':').next())
        .unwrap_or(server)
        .to_owned();
    Ok(std::sync::Arc::new(crate::approvals::UiApprover {
        app: app.clone(),
        who: format!("{} · {label}", connector.name),
        what,
        read: true,
    }))
}

/// Cancel in the "Finish in your browser" step: stops waiting and closes the listener.
#[tauri::command]
#[specta::specta]
pub fn connectors_cancel_sign_in() {
    if let Some(task) = SIGN_IN.lock().unwrap_or_else(|p| p.into_inner()).take() {
        task.abort();
    }
}

/// Disconnect (R-12): revokes the token at the provider, removes it from the keychain,
/// deletes what HyperMe kept from the account and removes it from the config. When the
/// provider cannot be reached the account is still removed here, and the error says so.
#[tauri::command]
#[specta::specta]
pub async fn connectors_disconnect(app: AppHandle, account: String) -> Result<(), String> {
    let connector = account.split(':').next().unwrap_or_default().to_owned();
    let_go_at_once(&app, &account);
    let preset = connector_of(&app, &connector)?;
    let store = connector_keychain();
    let data = account_data(&app)?;
    if matches!(preset.auth, Auth::Discovered { .. }) {
        // Revoked at the endpoint the metadata gave; the items and data go either way (R-10).
        let revoked = setup::disconnect_discovered(&preset, &store, &*data, &account).await;
        save(&app, |connectors, _| {
            setup_core::remove_account(connectors, &account)
        })?;
        return revoked.map_err(|error| {
            use hyperme_providers::oauth::OAuthError;
            match error {
                SetupError::Auth(
                    OAuthError::NotRevoked | OAuthError::Network(_) | OAuthError::Provider { .. },
                ) => format!(
                    "Removed from HyperMe, but {} could not take access back: it may still be \
                     listed in {}'s settings",
                    preset.name, preset.name
                ),
                other => format!("Removed from HyperMe's settings, but {other}"),
            }
        });
    }
    if matches!(preset.auth, Auth::Device(_)) {
        // No client secret, so nothing to revoke with: the page said where the user does.
        setup::forget_device(&preset, &store, &*data, &account).map_err(|e| e.to_string())?;
        return save(&app, |connectors, _| {
            setup_core::remove_account(connectors, &account)
        });
    }
    let revoked = match setup::oauth_client(&preset, &store) {
        Ok(oauth) => setup::disconnect(&oauth, &store, &*data, &account).await,
        Err(_) => {
            // No client any more: nothing to revoke with, so forget the token and the data.
            let _ = store.delete(&account);
            hyperme_core::connectors::AccountData::delete_account(&*data, &account)
                .map_err(SetupError::Data)
        }
    };
    save(&app, |connectors, _| {
        setup_core::remove_account(connectors, &account)
    })?;
    revoked.map_err(|e| {
        format!("Removed from HyperMe, but {e}; check your Google account's connected apps")
    })
}

/// Opens a page the setup sheet links to (the client setup or the production setting).
#[tauri::command]
#[specta::specta]
pub fn connectors_open_url(app: AppHandle, connector: String, which: String) -> Result<(), String> {
    let preset = connector_of(&app, &connector)?;
    let url = match (&preset.auth, which.as_str()) {
        // A device-flow connector's pages (#339): where a token is made, and where access is
        // taken back, and the code page again.
        (Auth::Device(device), "token") => Some(device.token_page.clone()),
        (Auth::Device(device), "applications") => Some(device.applications_page.clone()),
        (Auth::Device(device), "device") => Some(device.verification_page.clone()),
        _ => {
            let help = preset.setup.ok_or("no setup help for this connector")?;
            match which.as_str() {
                "client" => Some(help.client_url),
                "production" => help.production_url,
                _ => None,
            }
        }
    }
    .ok_or_else(|| format!("{which} is not a setup page"))?;
    hyperme_core::tools::command(hyperme_core::tools::Tool::Open)
        .arg(url)
        .status()
        .map(drop)
        .map_err(|e| e.to_string())
}

/// Where a `hyperme://` link goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// A Home target such as `today` (`hyperme://home/today`, the nudge cards' link).
    Home(String),
    /// A Settings section and row, as a hash (`hyperme://settings/connectors/google:work`).
    Settings(String),
}

/// Reads a `hyperme://settings/...` or `hyperme://home/<target>` link; anything else is `None`.
pub fn link_target(url: &str) -> Option<LinkTarget> {
    let url = url.strip_suffix('/').unwrap_or(url);
    if let Some(target) = url.strip_prefix("hyperme://home/") {
        let ok = !target.is_empty()
            && target
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        return ok.then(|| LinkTarget::Home(target.to_owned()));
    }
    cs::parse_link(url).map(|link| LinkTarget::Settings(link.hash()))
}

/// Opens a `hyperme://` link: an expired account's alert, a Setup check row (UX rule 5, R-6),
/// or a link from outside the app through the URL scheme (#140). Anything else is refused.
pub fn open_link(app: &AppHandle, url: &str) -> Result<(), String> {
    match link_target(url).ok_or_else(|| format!("{url} is not a HyperMe link"))? {
        LinkTarget::Home(target) => crate::home::open(app, &target),
        LinkTarget::Settings(hash) => crate::settings::open(app, &hash),
    }
    Ok(())
}

/// `hyperme://` links from outside the app that arrived before setup ran (#140). macOS may hand
/// over a launch link before `applicationDidFinishLaunching`, and Tauri runs setup only then
/// (`RunEvent::Ready`), so those links wait and open once setup is done.
#[derive(Debug, Default)]
pub struct PendingLinks {
    ready: bool,
    waiting: Vec<String>,
}

impl PendingLinks {
    /// Links macOS handed over: the ones to open now, none before setup. A test copy, the dev
    /// app included, opens none (#835 AC-5): a sign-in coming back or a notification's link is
    /// the installed app's, even when Launch Services handed it to a test copy. The app's own
    /// links (a Setup row, an expired account's alert) do not come this way and still open.
    pub fn opened(&mut self, urls: Vec<String>) -> Vec<String> {
        if crate::install::running_test_copy() {
            if !urls.is_empty() {
                tracing::info!("a test copy does not open hyperme:// links from outside");
            }
            return Vec::new();
        }
        if self.ready {
            return urls;
        }
        self.waiting.extend(urls);
        Vec::new()
    }

    /// Setup is done: the links that waited, in order.
    pub fn ready(&mut self) -> Vec<String> {
        self.ready = true;
        std::mem::take(&mut self.waiting)
    }
}

#[tauri::command]
#[specta::specta]
pub fn connectors_open_link(app: AppHandle, url: String) -> Result<(), String> {
    open_link(&app, &url)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Records each effect and whether the saved settings let the personal account draft when
    /// it ran.
    struct Effects<'a> {
        file: &'a hyperme_core::config_file::ConfigFile,
        seen: std::sync::Mutex<Vec<(&'static str, bool)>>,
    }

    impl Effects<'_> {
        fn may_draft(&self) -> bool {
            let config = self.file.load().unwrap();
            let registry = cs::registry(None, &config.connectors).unwrap();
            hyperme_core::mail::draft::may_draft(
                &registry,
                &config.connectors.accounts,
                "google:personal",
            )
        }
    }

    impl ConnectorEffects for Effects<'_> {
        fn jobs_changed(&self) {
            let may = self.may_draft();
            self.seen.lock().unwrap().push(("jobs", may));
        }

        fn drafts_changed(&self) {
            let may = self.may_draft();
            self.seen.lock().unwrap().push(("drafts", may));
        }
    }

    /// What a Disconnect did at once, in order, and which accounts its Drafts' check let stay.
    #[derive(Default)]
    struct LetGo(std::sync::Mutex<Vec<String>>);

    impl Disconnecting for LetGo {
        fn forget_auth(&self, account: &str) {
            self.0.lock().unwrap().push(format!("forget {account}"));
        }
        fn close_chats(&self, account: &str) {
            self.0.lock().unwrap().push(format!("close {account}"));
        }
        fn stop_answers(&self) {
            self.0.lock().unwrap().push("answers stop".to_owned());
        }
        fn clear_mail(&self, account: &str) {
            self.0.lock().unwrap().push(format!("clear {account}"));
        }
        fn end_drafts_of(&self, may: &dyn Fn(&str) -> bool) {
            let stay: Vec<&str> = ["google:personal", "google:work"]
                .into_iter()
                .filter(|account| may(account))
                .collect();
            self.0
                .lock()
                .unwrap()
                .push(format!("drafts stay: {}", stay.join(", ")));
        }
    }

    /// T-11 AC-3 (#836 item 3, issue 639): a Disconnect ends the open Draft of that account at
    /// once, after its token and its mail threads go, and leaves another account's Draft.
    #[test]
    fn t11_ac3_a_disconnect_ends_that_accounts_draft_at_once() {
        let app = LetGo::default();
        let_go_at_once(&app, "google:personal");
        assert_eq!(
            *app.0.lock().unwrap(),
            [
                "forget google:personal",
                "answers stop",
                "clear google:personal",
                "drafts stay: google:work"
            ]
        );
    }

    /// Issue 639 AC-4 (spec 577 R-15b): every save of Settings → Connectors ends the Drafts
    /// that may no longer be, after the file holds the new switches.
    #[test]
    fn issue639_ac4_a_connector_save_ends_drafts_that_may_no_longer_be() {
        let dir = std::env::temp_dir().join(format!("hyperme-issue639-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = hyperme_core::config_file::ConfigFile::new(dir.join("config.toml"));
        let mut connectors = file.load().unwrap().connectors.clone();
        connectors.accounts = vec![cs::AccountEntry {
            connector: "google".to_owned(),
            label: "personal".to_owned(),
            enabled: true,
            features: vec!["gmail".to_owned(), "gmail.drafts".to_owned()],
            default_repo: None,
            repos: Vec::new(),
            default_destination: None,
            destinations: Vec::new(),
            granted_scopes: None,
            default_events: false,
        }];
        let effects = Effects {
            file: &file,
            seen: Default::default(),
        };
        after_save(&file, &connectors, &effects).unwrap();
        connectors.accounts[0].features = vec!["gmail".to_owned()];
        after_save(&file, &connectors, &effects).unwrap();
        let seen = effects.seen.lock().unwrap().clone();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            seen,
            [
                ("jobs", true),
                ("drafts", true),
                ("jobs", false),
                ("drafts", false)
            ],
            "each save, as written, reaches the open Drafts"
        );
    }

    /// The installed or release app keeps `ai.hyperme.connector` exactly, so an install from
    /// master still finds the owner's connector secrets; a test copy uses `.dev`. Both follow
    /// the one test-copy rule that picks the data folder, so the two can never disagree.
    #[test]
    fn the_keychain_service_follows_the_data_folders_rule() {
        use crate::install::{data_folder_name, is_test_copy};
        use std::path::Path;
        for installed in [
            "/Applications/HyperMe.app/Contents/MacOS/hyperme",
            "/Users/me/Applications/HyperMe.app/Contents/MacOS/hyperme",
            "/private/var/folders/x1/abc/T/AppTranslocation/1234/d/HyperMe.app/Contents/MacOS/hyperme",
        ] {
            let test_copy = is_test_copy(Path::new(installed));
            assert_eq!(
                keychain_service_for(test_copy),
                "ai.hyperme.connector",
                "{installed}"
            );
            assert_eq!(data_folder_name(test_copy), "HyperMe", "{installed}");
        }
        for copy in [
            "/Users/me/Github/hyperme/target/debug/hyperme",
            "/Users/me/Github/hyperme/target/release/bundle/HyperMe.app/Contents/MacOS/hyperme",
            "/private/tmp/claude-501/x/scratchpad/perfapp/HyperMe.app/Contents/MacOS/hyperme",
        ] {
            let test_copy = is_test_copy(Path::new(copy));
            assert_eq!(
                keychain_service_for(test_copy),
                "ai.hyperme.connector.dev",
                "{copy}"
            );
            assert_eq!(data_folder_name(test_copy), "HyperMe Dev", "{copy}");
        }
    }

    /// #788 AC-6: this process's connector keychain follows its test-copy verdict.
    #[test]
    fn the_connector_keychain_follows_the_test_copy_verdict() {
        {
            let _forced = crate::install::forced::test_copy(true);
            assert_eq!(connector_keychain().service(), "ai.hyperme.connector.dev");
        }
        {
            // #841 AC-5: the dev app's tokens stay out of the installed app's service.
            let _forced = crate::install::forced::kind(crate::install::Kind::DevApp);
            assert_eq!(connector_keychain().service(), "ai.hyperme.connector.dev");
        }
        let _forced = crate::install::forced::test_copy(false);
        assert_eq!(connector_keychain().service(), "ai.hyperme.connector");
    }

    /// Security review of PR 517: a test copy never names the installed app's connector
    /// keychain service, so it cannot rewrite the owner's shared item; the installed app keeps
    /// its service. Every connector keychain in the app goes through `connector_keychain`.
    #[test]
    fn a_test_copy_never_uses_the_installed_apps_keychain_service() {
        assert_eq!(keychain_service_for(false), "ai.hyperme.connector");
        assert_eq!(keychain_service_for(true), "ai.hyperme.connector.dev");
        assert_ne!(keychain_service_for(true), KEYCHAIN_SERVICE);
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![src];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                // Built here, so this test's own text never matches.
                let call = ["with_service(", "KEYCHAIN_SERVICE)"].concat();
                let qualified = ["with_service(crate::connectors::", "KEYCHAIN_SERVICE)"].concat();
                let named = text.matches(&call).count() + text.matches(&qualified).count();
                assert_eq!(
                    named,
                    0,
                    "{} names the installed app's service",
                    path.display()
                );
            }
        }
    }

    /// #140: a link from outside the app (a notification, a browser, `open hyperme://...`)
    /// goes to the same place as inside it: settings links to their Settings row, home links to
    /// their Home target.
    #[test]
    fn outside_links_go_to_settings_or_home() {
        assert_eq!(
            link_target("hyperme://settings/connectors/google:work"),
            Some(LinkTarget::Settings("connectors/google:work".into()))
        );
        assert_eq!(
            link_target(crate::tasks::TODAY_LINK),
            Some(LinkTarget::Home("today".into()))
        );
        // A trailing slash, as some apps add to a URL, changes nothing.
        assert_eq!(
            link_target("hyperme://home/today/"),
            Some(LinkTarget::Home("today".into()))
        );
    }

    /// #140: macOS may hand over a launch link before Tauri has run setup (tao sends
    /// `application:openURLs:` as it comes, and setup runs on `Ready`). Links wait until then,
    /// in order, and open at once afterwards.
    #[test]
    fn links_before_setup_wait_for_it() {
        // The installed app (#835: a test copy opens none).
        let _forced = crate::install::forced::test_copy(false);
        let mut links = PendingLinks::default();
        assert!(links.opened(vec!["hyperme://home/today".into()]).is_empty());
        assert!(
            links
                .opened(vec!["hyperme://settings/general".into()])
                .is_empty()
        );
        assert_eq!(
            links.ready(),
            ["hyperme://home/today", "hyperme://settings/general"]
        );
        assert!(links.ready().is_empty(), "each link opens once");
        assert_eq!(
            links.opened(vec!["hyperme://home/history".into()]),
            ["hyperme://home/history"]
        );
    }

    /// #835 AC-5, the costly case: a `hyperme://` link from outside that reaches a test copy, the
    /// dev app included, is never opened, before setup or after.
    #[test]
    fn a_test_copy_opens_no_link_from_outside() {
        use crate::install::{Kind, forced};
        for kind in [Kind::DevApp, Kind::TestCopy] {
            let _forced = forced::kind(kind);
            let mut links = PendingLinks::default();
            assert!(links.opened(vec!["hyperme://home/today".into()]).is_empty());
            assert!(links.ready().is_empty(), "{kind:?}: nothing waited");
            assert!(
                links
                    .opened(vec!["hyperme://settings/general".into()])
                    .is_empty(),
                "{kind:?}"
            );
        }
    }

    /// #140: anything else is refused, so a web page cannot steer HyperMe with a made-up link.
    #[test]
    fn other_links_are_refused() {
        for url in [
            "https://example.com",
            "hyperme://",
            "hyperme://home/",
            "hyperme://home/to day",
            "hyperme://elsewhere/today",
            "hyperme://settings/",
        ] {
            assert_eq!(link_target(url), None, "{url}");
        }
    }
    use hyperme_core::config::DEFAULT_CONFIG;
    use hyperme_core::secrets::MemorySecretStore;

    fn local() -> Local<'static> {
        static STATUS: std::sync::LazyLock<hyperme_core::health::MemoryAccountStatus> =
            std::sync::LazyLock::new(Default::default);
        static LOG: std::sync::LazyLock<hyperme_core::connectors::MemoryRequestLog> =
            std::sync::LazyLock::new(Default::default);
        static SERVERS: std::sync::LazyLock<hyperme_core::health::MemoryServerStatus> =
            std::sync::LazyLock::new(Default::default);
        Local {
            status: &*STATUS,
            log: &*LOG,
            servers: &*SERVERS,
        }
    }

    fn connectors(extra: &str) -> Connectors {
        Config::parse(
            &format!("{DEFAULT_CONFIG}\n{extra}"),
            std::path::Path::new("c.toml"),
        )
        .unwrap()
        .connectors
    }

    /// AC-13, R-9: an account without a token shows "Not signed in" and links to its row; with
    /// its token in the keychain it works. The view never holds the token.
    #[test]
    fn the_view_reads_tokens_only_to_say_they_are_there() {
        let connectors =
            connectors("[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\n");
        let registry = cs::registry(None, &connectors).unwrap();
        let store = MemorySecretStore::default();
        let now = UtcDateTime::now();

        let view = build_view(&connectors, &registry, &store, &local(), now);
        assert_eq!(view.rows[0].state, "Not signed in");
        assert_eq!(
            view.setup[1].link,
            "hyperme://settings/connectors/google:personal"
        );

        store.set("google:personal", "fake-refresh-token").unwrap();
        let view = build_view(&connectors, &registry, &store, &local(), now);
        assert_eq!(view.rows[0].state, "Works · not synced yet");
        assert_eq!(view.pages[0].id, "google:personal");
        assert!(view.pages[0].account);
        assert!(view.pages[0].tools_verified);
        let shown = serde_json::to_string(&view).unwrap();
        assert!(!shown.contains("fake-refresh-token"), "{shown}");
    }

    /// R-4: a custom server with no sign-in works without a token; one with a bearer token
    /// needs it.
    #[test]
    fn custom_servers_need_a_token_only_with_bearer() {
        let connectors = connectors(
            "[[connectors.custom]]\nid = \"open\"\nname = \"Open\"\nurl = \"https://o.example/mcp\"\nauth = \"none\"\n\n[[connectors.custom]]\nid = \"wiki\"\nname = \"Wiki\"\nurl = \"https://w.example/mcp\"\nauth = \"bearer\"\n",
        );
        let registry = cs::registry(None, &connectors).unwrap();
        let view = build_view(
            &connectors,
            &registry,
            &MemorySecretStore::default(),
            &local(),
            UtcDateTime::now(),
        );
        let states: Vec<&str> = view.rows.iter().map(|r| r.state.as_str()).collect();
        assert_eq!(states, ["Works · not synced yet", "Not signed in"]);
        assert!(!view.pages[0].account);
    }

    /// #339 AC-2, AC-9: the GitHub sheet is a device sheet with no client step; a GitHub
    /// account's page says Disconnect cannot revoke at GitHub.
    #[test]
    fn the_github_sheet_is_a_device_sheet() {
        let connectors =
            connectors("[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n");
        let registry = cs::registry(None, &connectors).unwrap();
        let store = MemorySecretStore::default();
        let now = UtcDateTime::now();
        store.set("github:work", "fake-gh-token").unwrap();
        let on = build_view(&connectors, &registry, &store, &local(), now);
        assert!(on.choices.iter().any(|c| c.id == "github"));
        let sheet = on.sheets.iter().find(|x| x.connector == "github").unwrap();
        assert!(sheet.device && sheet.client_saved);
        assert!(
            sheet
                .token_page
                .as_deref()
                .unwrap()
                .starts_with("https://github.com/")
        );
        let page = on.pages.iter().find(|p| p.id == "github:work").unwrap();
        assert_eq!(page.state, "Works · not synced yet");
        assert!(page.oauth);
        assert!(
            page.disconnect_note
                .as_deref()
                .unwrap()
                .contains("https://github.com/settings/applications")
        );
        let shown = serde_json::to_string(&on).unwrap();
        assert!(!shown.contains("fake-gh-token"), "{shown}");
    }

    /// G-1, R-24: the Google sheet says whether a client is saved (never the secret), the
    /// account page offers Sign in again and Disconnect, and Privacy lists the account.
    #[test]
    fn the_view_has_the_setup_sheet_and_privacy() {
        let connectors = connectors(
            "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"work\"\nfeatures = [\"calendar\"]\n",
        );
        let registry = cs::registry(None, &connectors).unwrap();
        let store = MemorySecretStore::default();
        let view = build_view(&connectors, &registry, &store, &local(), UtcDateTime::now());
        assert!(!view.sheets[0].client_saved);

        setup::save_client(
            &store,
            "google",
            &ClientCredentials {
                client_id: "fake-id.apps.example".to_owned(),
                client_secret: Some("fake-client-secret".to_owned()),
            },
        )
        .unwrap();
        let view = build_view(&connectors, &registry, &store, &local(), UtcDateTime::now());
        let sheet = &view.sheets[0];
        assert!(sheet.client_saved);
        assert_eq!(sheet.client_id.as_deref(), Some("fake-id.apps.example"));
        let offered: Vec<&str> = sheet.features.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(offered, ["calendar", "gmail", "gmail.drafts"]);
        assert!(view.pages[0].oauth);
        assert_eq!(view.pages[0].label, "work");
        assert_eq!(view.pages[0].features, ["calendar"]);
        assert_eq!(
            view.privacy.accounts[0].reads,
            ["Calendar: read your events"]
        );
        // specs/166 AC-17, R-21: one line per account about approvals.
        assert_eq!(
            view.privacy.accounts[0].approvals,
            "Google may ask for your OK before HyperMe reads some of it. Google keeps your \
             choice, not HyperMe."
        );
        let shown = serde_json::to_string(&view).unwrap();
        assert!(!shown.contains("fake-client-secret"), "{shown}");
    }

    /// R-10a: a client in Testing reaches the sheet as its own case, with the fix's page.
    #[test]
    fn a_client_in_testing_shows_the_fix() {
        let error = sign_in_error(SetupError::ClientInTesting {
            fix_url: Some("https://example.test/audience".to_owned()),
        });
        assert!(error.testing);
        assert_eq!(
            error.fix_url.as_deref(),
            Some("https://example.test/audience")
        );
        assert!(!sign_in_error(SetupError::NoClient).testing);
    }

    #[test]
    fn access_names_come_from_the_page() {
        assert_eq!(access("read").unwrap(), ToolAccess::Read);
        assert_eq!(access("ask").unwrap(), ToolAccess::Ask);
        assert_eq!(access("off").unwrap(), ToolAccess::Off);
        assert!(access("on").is_err());
    }

    /// specs/166 AC-3, AC-5, AC-9, AC-14 (page part): each server's state and held-back count
    /// show on the account page.
    #[test]
    fn server_states_show_on_the_page() {
        use hyperme_core::health::{
            MemoryAccountStatus, MemoryServerStatus, PullEnd, ServerState, after_pull,
        };
        let connectors =
            connectors("[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"work\"\n");
        let registry = cs::registry(None, &connectors).unwrap();
        let store = MemorySecretStore::default();
        store.set("google:work", "fake-refresh-token").unwrap();
        let (status, log, servers) = (
            MemoryAccountStatus::default(),
            hyperme_core::connectors::MemoryRequestLog::default(),
            MemoryServerStatus::default(),
        );
        let now = UtcDateTime::now();
        let gmail = PullEnd::NeedsUser(ServerState::NeedsOk);
        after_pull(&servers, "google:work", "gmail", gmail, now.date()).unwrap();
        let calendar = PullEnd::Done { held_back: 12 };
        after_pull(&servers, "google:work", "calendar", calendar, now.date()).unwrap();
        let local = Local {
            status: &status,
            log: &log,
            servers: &servers,
        };
        let view = build_view(&connectors, &registry, &store, &local, now);
        let lines: Vec<(&str, Option<&str>)> = view.pages[0]
            .approvals
            .iter()
            .map(|l| (l.text.as_str(), l.action.as_deref()))
            .collect();
        assert_eq!(
            lines,
            [
                ("Calendar · Google held back 12 events", Some("Review")),
                ("Mail · Needs your OK", Some("Review"))
            ]
        );
        // A-3: "Not allowed" offers Ask again; an admin block offers nothing.
        let deny = PullEnd::NeedsUser(ServerState::NotAllowed);
        after_pull(&servers, "google:work", "gmail", deny, now.date()).unwrap();
        let block = PullEnd::NeedsUser(ServerState::Blocked);
        after_pull(&servers, "google:work", "calendar", block, now.date()).unwrap();
        let view = build_view(&connectors, &registry, &store, &local, now);
        let lines: Vec<(&str, Option<&str>)> = view.pages[0]
            .approvals
            .iter()
            .map(|l| (l.text.as_str(), l.action.as_deref()))
            .collect();
        assert_eq!(
            lines,
            [
                ("Calendar · Blocked by your admin", None),
                // The count from the last pull that worked stays; Review is offered by the state.
                ("Calendar · Google held back 12 events", None),
                ("Mail · Not allowed", Some("Ask again"))
            ]
        );
    }

    /// 0.3 AC-3, #675 AC-3: the Google sign-in checks Mail and Calendar by running their pulls.
    #[test]
    fn the_sign_in_check_runs_the_mail_and_calendar_pulls() {
        let connectors =
            connectors("[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"work\"\n");
        let registry = cs::registry(None, &connectors).unwrap();
        assert!(checked_by_pull(&registry, "google", "gmail"));
        assert!(checked_by_pull(&registry, "google", "calendar"));
    }

    /// R-10, R-20: an account whose refresh was refused shows "Sign in again"; its page shows
    /// the day's requests against each server's quota.
    #[test]
    fn sign_in_again_and_requests_show_on_the_page() {
        use hyperme_core::connectors::{MemoryRequestLog, RequestLog};
        use hyperme_core::health::{AccountStatusStore, MemoryAccountStatus};

        let connectors =
            connectors("[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"work\"\n");
        let registry = cs::registry(None, &connectors).unwrap();
        let store = MemorySecretStore::default();
        store.set("google:work", "fake-refresh-token").unwrap();
        let status = MemoryAccountStatus::default();
        let log = MemoryRequestLog::default();
        let now = UtcDateTime::now();
        log.record("google:work", now.date(), "gmail", 10).unwrap();
        status.mark_sign_in_needed("google:work", now).unwrap();
        let servers = hyperme_core::health::MemoryServerStatus::default();
        let local = Local {
            status: &status,
            log: &log,
            servers: &servers,
        };
        let view = build_view(&connectors, &registry, &store, &local, now);
        assert_eq!(view.rows[0].state, "Sign in again");
        assert_eq!(view.rows[0].tone, cs::Tone::Bad);
        assert!(
            view.pages[0]
                .requests
                .contains(&"Mail: read your inbox · 1 request today · 10 of 5000 units".to_owned())
        );
    }

    /// A config with a Linear account (teams picked) and a GitHub one.
    fn linear_config() -> Config {
        Config::parse(
            &format!(
                "{DEFAULT_CONFIG}\n[[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"test\"\n\
                 default_destination = \"MOB\"\n\
                 destinations = [{{ id = \"MOB\", name = \"Mobile\" }}, {{ id = \"WEB\", name = \"Web\", said = \"website\" }}]\n\n\
                 [[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\ndefault_repo = \"octo/app\"\n"
            ),
            std::path::Path::new("c.toml"),
        )
        .unwrap()
    }

    /// Spec 382 AC-6 (sheet half), AC-10 (settings half), #675 AC-6: Linear shows in Settings
    /// for everyone. The sheet is "Sign in with Linear" (no client step) with the write switch,
    /// and the page offers the account's teams with its default and spoken names.
    #[test]
    fn linear_shows_in_settings() {
        let store = MemorySecretStore::default();
        store.set("linear:test", "fake-linear-refresh").unwrap();
        store.set("github:work", "fake-gh-token").unwrap();
        let config = linear_config();
        let registry = settings_registry(None, &config).unwrap();
        let view = build_view(
            &config.connectors,
            &registry,
            &store,
            &local(),
            UtcDateTime::now(),
        );
        assert!(view.choices.iter().any(|c| c.id == "linear"));
        assert!(view.rows.iter().any(|r| r.id == "linear:test"));
        let sheet = view
            .sheets
            .iter()
            .find(|x| x.connector == "linear")
            .unwrap();
        assert!(sheet.discovered && sheet.client_saved && !sheet.device);
        assert!(
            sheet
                .features
                .iter()
                .any(|f| f.id == "linear.write" && f.on_by_default)
        );
        let page = view.pages.iter().find(|p| p.id == "linear:test").unwrap();
        assert!(page.oauth && page.account && !page.tickets);
        assert_eq!(page.destination_label.as_deref(), Some("Team"));
        assert_eq!(page.default_destination, "MOB");
        assert_eq!(page.destinations[1].said.as_deref(), Some("website"));
        assert_eq!(page.state, "Works · not synced yet · tickets to Mobile");
        let github = view.pages.iter().find(|p| p.id == "github:work").unwrap();
        assert!(github.tickets && github.destination_label.is_none());
        let shown = serde_json::to_string(&view).unwrap();
        assert!(!shown.contains("fake-linear-refresh"), "{shown}");
    }

    /// #675 AC-3a: a Linear account saved before 0.3 was the default, with nothing in the
    /// Keychain, shows "Not signed in", and its pull cannot build a client, so it sends nothing.
    #[test]
    fn a_linear_account_with_no_token_is_signed_out_and_pulls_nothing() {
        let store = Arc::new(MemorySecretStore::default());
        let config = linear_config();
        let registry = settings_registry(None, &config).unwrap();
        let view = build_view(
            &config.connectors,
            &registry,
            &*store,
            &local(),
            UtcDateTime::now(),
        );
        let row = view.rows.iter().find(|r| r.id == "linear:test").unwrap();
        assert_eq!(row.state, "Not signed in");
        let linear = registry.get("linear").unwrap();
        assert!(matches!(
            hyperme_providers::setup::account_auth(linear, store, "linear:test"),
            Err(SetupError::Auth(
                hyperme_providers::oauth::OAuthError::NotSignedIn
            ))
        ));
    }

    /// Spec 382 slices 4 and 6: the Linear sign-in check runs its mirror pull, as Google's does.
    #[test]
    fn the_linear_sign_in_check_runs_its_pull() {
        let registry = settings_registry(None, &linear_config()).unwrap();
        assert!(checked_by_pull(&registry, "linear", "linear"));
    }

    /// Spec 382 design, "Failure modes": the sheet names the step that failed in plain words,
    /// with nothing the server sent but an OAuth code.
    #[test]
    fn a_failed_linear_sign_in_names_the_step() {
        use hyperme_providers::oauth::OAuthError;
        let said = |error: OAuthError| discovered_error("Linear", SetupError::Auth(error));
        assert_eq!(
            said(OAuthError::Discovery(
                "an endpoint is off the issuer's host".into()
            )),
            "Linear's sign-in details look wrong"
        );
        assert_eq!(
            said(OAuthError::IssuerMismatch),
            "Linear's sign-in details look wrong"
        );
        assert_eq!(
            said(OAuthError::RegistrationRefused(
                "invalid_redirect_uri".into()
            )),
            "Linear did not accept HyperMe (invalid_redirect_uri)"
        );
        assert_eq!(
            said(OAuthError::Network("refused".into())),
            "Could not reach Linear. Try again"
        );
        assert_eq!(said(OAuthError::Timeout), "Sign-in timed out");
        assert_eq!(
            said(OAuthError::Denied("access_denied".into())),
            "Sign-in did not finish"
        );
    }

    /// Spec 232 AC-17, AC-19, R-26, R-33, R-35a: the Google sheet's calendar line and note say
    /// Hyper may add events, each account row offers "Default for events", and an older account
    /// shows the sign-in line.
    /// Issue #745, AC-2 and AC-5: a tool switched Off through the Settings save path gives the
    /// account's page one line naming the sync it stops and the tool, only on an account that
    /// has that server on; none while every tool is on.
    #[test]
    fn issue745_the_page_names_the_sync_a_tool_stops() {
        let base = connectors(
            "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"work\"\n\
             [[connectors.accounts]]\nconnector = \"google\"\nlabel = \"desk\"\n\
             features = [\"calendar\"]\n",
        );
        let store = MemorySecretStore::default();
        let lines = |off: &[&str], account: &str| -> Vec<String> {
            let mut connectors = base.clone();
            for tool in off {
                cs::set_tool(&mut connectors, "google", tool, ToolAccess::Off).unwrap();
            }
            let registry = cs::registry(None, &connectors).unwrap();
            let view = build_view(&connectors, &registry, &store, &local(), UtcDateTime::now());
            let page = view.pages.iter().find(|p| p.id == account).unwrap();
            page.sync_off
                .iter()
                .map(|off| format!("{}: {}", off.tool, off.line))
                .collect()
        };
        assert!(lines(&[], "google:work").is_empty());
        assert_eq!(
            lines(&["search_threads"], "google:work"),
            ["search_threads: Mail is not updating while this is Off."]
        );
        assert!(
            lines(&["search_threads"], "google:desk").is_empty(),
            "desk has no mail"
        );
        assert_eq!(
            lines(&["get_thread"], "google:work"),
            ["get_thread: On a busy inbox, archived mail may stay in HyperMe while this is Off."]
        );
        assert_eq!(
            lines(&["list_events"], "google:desk"),
            ["list_events: Calendar is not updating while this is Off."]
        );
    }

    #[test]
    fn google_rows_and_sheet_offer_events_and_mail() {
        let connectors = connectors(
            "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"work\"\n\
             features = [\"calendar\", \"calendar.events_write\"]\n\
             granted_scopes = [\"https://www.googleapis.com/auth/calendar.events\"]\n\
             default_events = true\n\
             [[connectors.accounts]]\nconnector = \"google\"\nlabel = \"home\"\n\
             [[connectors.accounts]]\nconnector = \"google\"\nlabel = \"desk\"\n\
             features = [\"calendar\"]\n",
        );
        let lines = |page: &Page| -> Vec<String> {
            page.sign_in_lines.iter().map(|l| l.line.clone()).collect()
        };
        let store = MemorySecretStore::default();
        let registry = cs::registry(None, &connectors).unwrap();
        let view = build_view(&connectors, &registry, &store, &local(), UtcDateTime::now());
        let sheet = view
            .sheets
            .iter()
            .find(|x| x.connector == "google")
            .unwrap();
        let calendar = sheet.features.iter().find(|f| f.id == "calendar").unwrap();
        let page = |id: &str| view.pages.iter().find(|p| p.id == id).unwrap();
        let (work, home) = (page("google:work"), page("google:home"));
        assert!(calendar.label.ends_with("and add the ones you confirm"));
        assert!(sheet.notes[0].contains("never invites anyone"));
        let switch = work.default_events.as_ref().unwrap();
        assert_eq!(
            (switch.label.as_str(), switch.on),
            ("Default for events", true)
        );
        assert!(!home.default_events.as_ref().unwrap().on);
        // #668 AC-1, AC-4: "work" was connected without mail, so its row offers mail and the
        // line's sheet opens with mail ticked; Sign in again keeps its switches.
        assert_eq!(lines(work), ["Sign in again to let Hyper read your mail"]);
        assert_eq!(work.features, ["calendar", "calendar.events_write"]);
        assert_eq!(
            work.sign_in_lines[0].features,
            ["calendar", "calendar.events_write", "gmail"]
        );
        assert_eq!(lines(home), ["Sign in again to let Hyper add events"]);
        // Review of PR 685: each line has its own switches; only the mail line ticks mail, so
        // "desk"'s add-events line opens with its saved switches alone.
        let desk = page("google:desk");
        assert_eq!(
            lines(desk),
            [
                "Sign in again to let Hyper add events",
                "Sign in again to let Hyper read your mail"
            ]
        );
        assert_eq!(desk.sign_in_lines[0].features, ["calendar"]);
        assert_eq!(desk.sign_in_lines[1].features, ["calendar", "gmail"]);
        // Only the account that may add events gets the note (review of PR 450).
        let notes: Vec<usize> = view
            .privacy
            .accounts
            .iter()
            .map(|a| a.notes.len())
            .collect();
        assert_eq!(notes, [1, 0, 0]);
    }

    /// Spec 922, R-19: the chats that read an account are closed before its new token is saved, and a
    /// write that fails leaves the old token, so the new account is never live under the old chats.
    /// Only the account's own token closes them.
    #[test]
    fn a_failed_write_keeps_the_old_sign_in() {
        let new = (Some("new"), true);
        for (written, agent, before, (token, saved)) in [
            (false, true, Some("old"), (Some("old"), false)),
            // The account has no old sign-in, or no model is named for the agent: signing in goes on.
            (false, true, None, new),
            (false, false, Some("old"), new),
            (true, true, Some("old"), new),
        ] {
            let keychain = Arc::new(MemorySecretStore::default());
            if let Some(before) = before {
                keychain.set("google:work", before).unwrap();
            }
            let closed = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let count = closed.clone();
            let store = SignInKeyStore {
                keychain: keychain.clone(),
                account: "google:work".to_owned(),
                agent,
                close_chats: Box::new(move || {
                    count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    written.then_some(()).ok_or_else(|| "disk full".to_owned())
                }),
            };
            store.set("google#client", "a client").unwrap();
            assert_eq!(closed.load(std::sync::atomic::Ordering::SeqCst), 0);
            assert_eq!(store.set("google:work", "new").is_ok(), saved);
            assert_eq!(closed.load(std::sync::atomic::Ordering::SeqCst), 1);
            assert_eq!(keychain.get("google:work").unwrap().as_deref(), token);
        }
    }

    /// R-10a: a sign-in that is taken back is read from the keychain, to be revoked, and removed from it.
    #[test]
    fn a_sign_in_taken_back_leaves_the_keychain() {
        let keychain = Arc::new(MemorySecretStore::default());
        let store = SignInKeyStore {
            keychain: keychain.clone(),
            account: "google:work".to_owned(),
            agent: true,
            close_chats: Box::new(|| Ok(())),
        };
        store.set("google:work", "new").unwrap();
        assert_eq!(store.get("google:work").unwrap().as_deref(), Some("new"));
        store.delete("google:work").unwrap();
        assert_eq!(keychain.get("google:work").unwrap(), None);
    }

    /// Spec 922, R-19: a chat begun while the token was being saved may have read the old account, so
    /// its chats are closed again once no client keeps the old token, whether or not the settings can
    /// be saved then. Google's alone: the agent reads no other.
    #[test]
    fn a_saved_token_closes_the_chats_again() {
        let app = LetGo::default();
        let settings = |saved: Result<(), String>| {
            app.0.lock().unwrap().push("settings".to_owned());
            saved
        };
        let failed = take_new_token(&app, "google:work", || {
            settings(Err("disk full".to_owned()))
        });
        assert!(failed.is_err());
        take_new_token(&app, "linear:work", || settings(Ok(()))).unwrap();
        assert_eq!(
            *app.0.lock().unwrap(),
            [
                "forget google:work",
                "close google:work",
                "settings",
                "forget linear:work",
                "settings"
            ]
        );
    }
}
