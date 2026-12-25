//! Settings → Connectors as pure logic (specs/97-google-connectors, slice 5; docs/UX.md): the
//! list rows, the Setup check rows, the account page's tool switches, the Add connector sheet,
//! the `hyperme://settings/...` links, and writing the `[connectors]` part of the config. The
//! page only draws what this returns; nothing here touches the network or the keychain.

use std::path::Path;

use serde::{Deserialize, Serialize};
use time::UtcDateTime;

use crate::config::{Config, ConfigError, Connectors};
use crate::registry::{
    Connector, CustomAuth, CustomServer, Registry, RegistryError, ToolAccess, ToolLists,
};
use crate::sync::{account_syncs_off, stopped_state};

/// A connected account in the config: which connector, and the label the user picked
/// ("personal", "work"). Its refresh token is the keychain item `<connector>:<label>`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
// Strict, unlike the rest of config.toml (#327): a connector save rewrites the whole
// [connectors] block from these structs, so a key they do not know would be lost.
#[serde(deny_unknown_fields)]
pub struct AccountEntry {
    pub connector: String,
    pub label: String,
    /// Off keeps the account and its sign-in but stops using it (R-3).
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// The setup sheet's switches that were on at sign-in (`calendar`, `gmail.drafts`).
    /// Empty means the connector's defaults.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
    /// A tracker account: where "create a ticket" goes when no repository is said
    /// (`owner/name`; spec 27 slice 7, D-3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_repo: Option<String>,
    /// Other repositories a ticket may go to, picked by saying their name ("in mobile app").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repos: Vec<String>,
    /// A tracker account whose destinations are not repositories (Linear: a team): the id of
    /// the destination a ticket goes to when none is said (spec 382 R-15, D-3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_destination: Option<String>,
    /// The destinations a ticket may go to, each with the name the tracker gives it and the
    /// name the user says, when that differs ("the mobile team").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub destinations: Vec<DestinationEntry>,
    /// The scopes the provider granted at the last sign-in, from its token answer; none for an
    /// account signed in before they were recorded (spec 232 R-33).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub granted_scopes: Option<Vec<String>>,
    /// Events said with no account named go to this one (spec 232 R-26, "Default for events").
    #[serde(default, skip_serializing_if = "is_false")]
    pub default_events: bool,
}

/// A place a ticket may go that is not a repository (spec 382, design.md "Accounts and
/// destinations"): Linear's team, by the key Linear accepts as `team`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(deny_unknown_fields)]
pub struct DestinationEntry {
    /// What the tool takes, such as the team key `MOB`.
    pub id: String,
    /// The tracker's name for it, such as `Mobile` (from `list_teams` at setup).
    pub name: String,
    /// The user's spoken name, when it differs ("website").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
}

/// A destination the account can see, as the tracker lists it (Settings' team list).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DestinationChoice {
    pub id: String,
    pub name: String,
}

/// The longest destination id, name or spoken name kept.
const MAX_DESTINATION: usize = 80;

/// The most pages of a destination list read for Settings.
pub const MAX_DESTINATION_PAGES: usize = 10;

/// The destinations an account can see, and whether the list was cut short (more pages than
/// the bound, or more with no cursor to ask for them).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DestinationChoices {
    pub teams: Vec<DestinationChoice>,
    pub more: bool,
}

/// `text` cut to the longest name kept, on a character boundary.
fn cut(text: &str) -> String {
    text.chars().take(MAX_DESTINATION).collect()
}

impl DestinationEntry {
    fn check(&self) -> Result<(), String> {
        let id_ok = !self.id.is_empty()
            && self.id.len() <= MAX_DESTINATION
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !id_ok {
            return Err(format!("{:?} is not a team key", self.id));
        }
        let text_ok = |text: &str| {
            !text.trim().is_empty()
                && text.chars().count() <= MAX_DESTINATION
                && !text.chars().any(char::is_control)
        };
        if !text_ok(&self.name) {
            return Err(format!("team {} has no usable name", self.id));
        }
        if let Some(said) = &self.said
            && !text_ok(said)
        {
            return Err(format!("{said:?} is not a name you can say"));
        }
        Ok(())
    }
}

fn yes() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// Lowercase letters, digits, `-` and `_`, starting with a letter.
fn is_slug(text: &str) -> bool {
    text.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

impl AccountEntry {
    /// `google:personal`: the keychain account and the link id.
    pub fn id(&self) -> String {
        format!("{}:{}", self.connector, self.label)
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        if !is_slug(&self.connector) {
            return Err(format!(
                "connector {:?} is not a connector id",
                self.connector
            ));
        }
        if !is_slug(&self.label) {
            return Err(format!(
                "label {:?} must be lowercase letters, digits, - or _, starting with a letter",
                self.label
            ));
        }
        for repo in self.default_repo.iter().chain(&self.repos) {
            crate::commands::ticket::check_repo(repo)?;
        }
        for destination in &self.destinations {
            destination.check()?;
        }
        if let Some(default) = &self.default_destination
            && !self.destinations.iter().any(|d| &d.id == default)
        {
            return Err(format!(
                "default_destination {default:?} is not among the account's destinations"
            ));
        }
        Ok(())
    }
}

/// How an account is doing, from the keychain and the last sync; the app works it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountHealth {
    /// No refresh token in the keychain.
    NotSignedIn,
    /// The refresh token was refused (R-10).
    SignInAgain,
    Works {
        synced: Option<UtcDateTime>,
    },
}

/// The colour of a state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Tone {
    Ok,
    Warn,
    Bad,
    Off,
}

/// One row of the list page or of Setup check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[cfg_attr(feature = "specta", serde(rename = "ConnectorRow"))]
pub struct Row {
    /// `google:personal` for an account, the connector id otherwise.
    pub id: String,
    pub connector: String,
    pub title: String,
    pub state: String,
    pub tone: Tone,
    pub link: String,
}

/// The registry with the config's custom servers and the user's tool switches.
pub fn registry(
    presets_dir: Option<&Path>,
    connectors: &Connectors,
) -> Result<Registry, RegistryError> {
    Ok(Registry::load(presets_dir, &connectors.custom)?.with_user_tools(&connectors.tools))
}

/// "synced 3 min ago", or "not synced yet".
pub fn sync_age(now: UtcDateTime, synced: Option<UtcDateTime>) -> String {
    let Some(synced) = synced else {
        return "not synced yet".to_owned();
    };
    let minutes = (now - synced).whole_minutes().max(0);
    match minutes {
        0 => "synced just now".to_owned(),
        1..=59 => format!("synced {minutes} min ago"),
        60..=1439 => format!("synced {} h ago", minutes / 60),
        _ => format!("synced {} days ago", minutes / 1440),
    }
}

fn account_state(entry: &AccountEntry, health: AccountHealth, now: UtcDateTime) -> (String, Tone) {
    if !entry.enabled {
        return ("Off".to_owned(), Tone::Off);
    }
    match health {
        AccountHealth::NotSignedIn => ("Not signed in".to_owned(), Tone::Warn),
        AccountHealth::SignInAgain => ("Sign in again".to_owned(), Tone::Bad),
        AccountHealth::Works { synced } => (format!("Works · {}", sync_age(now, synced)), Tone::Ok),
    }
}

/// An account's row, and what Setup check says of it above.
struct AccountRow {
    row: Row,
    enabled: bool,
    /// It has to be signed in. A sync the user's own switch stops is not counted.
    needs_you: bool,
    sync_stopped: bool,
}

fn is_custom(connectors: &Connectors, id: &str) -> bool {
    connectors.custom.iter().any(|server| server.id == id)
}

fn account_rows(
    connector: &Connector,
    connectors: &Connectors,
    health: &dyn Fn(&str, &str) -> AccountHealth,
    now: UtcDateTime,
) -> Vec<AccountRow> {
    connectors
        .accounts
        .iter()
        .filter(|entry| entry.connector == connector.id)
        .map(|entry| {
            let health = health(&entry.connector, &entry.label);
            let (mut state, mut tone) = account_state(entry, health, now);
            let works = entry.enabled && matches!(health, AccountHealth::Works { .. });
            // Issue #1362: never "Works" over a sync that a tool stops.
            let stopped = works
                .then(|| stopped_state(&account_syncs_off(connector, entry)))
                .flatten();
            let sync_stopped = stopped.is_some();
            if let Some(stopped) = stopped {
                (state, tone) = (stopped, Tone::Warn);
            }
            // A tracker with a team list says where tickets go (spec 382 design, Settings 3).
            if works
                && let Some(team) = entry
                    .destinations
                    .iter()
                    .find(|d| Some(&d.id) == entry.default_destination.as_ref())
            {
                state.push_str(&format!(" · tickets to {}", team.name));
            }
            AccountRow {
                row: Row {
                    id: entry.id(),
                    connector: connector.id.clone(),
                    title: format!("{} · {}", connector.name, entry.label),
                    state,
                    tone,
                    link: link_for(&entry.id()),
                },
                enabled: entry.enabled,
                needs_you: entry.enabled && !works,
                sync_stopped,
            }
        })
        .collect()
}

fn custom_row(
    connector: &Connector,
    health: &dyn Fn(&str, &str) -> AccountHealth,
    now: UtcDateTime,
) -> Row {
    let entry = AccountEntry {
        connector: connector.id.clone(),
        label: String::new(),
        enabled: true,
        features: Vec::new(),
        default_repo: None,
        repos: Vec::new(),
        default_destination: None,
        destinations: Vec::new(),
        granted_scopes: None,
        default_events: false,
    };
    let (state, tone) = account_state(&entry, health(&connector.id, ""), now);
    Row {
        id: connector.id.clone(),
        connector: connector.id.clone(),
        title: connector.name.clone(),
        state,
        tone,
        link: link_for(&connector.id),
    }
}

/// The list page (R-3): one row per account of each connector, then one per custom server.
/// A preset with no account is not listed; Add connector offers it.
pub fn list_rows(
    registry: &Registry,
    connectors: &Connectors,
    health: &dyn Fn(&str, &str) -> AccountHealth,
    now: UtcDateTime,
) -> Vec<Row> {
    let mut rows = Vec::new();
    for connector in registry.connectors() {
        if is_custom(connectors, &connector.id) {
            rows.push(custom_row(connector, health, now));
        } else {
            let accounts = account_rows(connector, connectors, health, now);
            rows.extend(accounts.into_iter().map(|a| a.row));
        }
    }
    rows
}

/// Setup check (R-6, AC-13): a row per connector in use, then a row per account, each linking
/// to its place in Connectors.
pub fn setup_rows(
    registry: &Registry,
    connectors: &Connectors,
    health: &dyn Fn(&str, &str) -> AccountHealth,
    now: UtcDateTime,
) -> Vec<Row> {
    let mut rows = Vec::new();
    for connector in registry.connectors() {
        if is_custom(connectors, &connector.id) {
            rows.push(custom_row(connector, health, now));
            continue;
        }
        let accounts = account_rows(connector, connectors, health, now);
        if accounts.is_empty() {
            continue;
        }
        let needs = accounts.iter().filter(|a| a.needs_you).count();
        let total = accounts.len();
        let plural = |n| if n == 1 { "account" } else { "accounts" };
        let (state, tone) = match needs {
            // "Works" would contradict the account's own row below.
            0 if accounts.iter().any(|a| a.sync_stopped) => {
                let on = accounts.iter().filter(|a| a.enabled).count();
                (format!("{on} {} signed in", plural(on)), Tone::Ok)
            }
            0 if total == 1 => ("1 account works".to_owned(), Tone::Ok),
            0 => (format!("All {total} accounts work"), Tone::Ok),
            n => (
                format!("{n} of {total} {} needs you", plural(total)),
                Tone::Bad,
            ),
        };
        rows.push(Row {
            id: connector.id.clone(),
            connector: connector.id.clone(),
            title: connector.name.clone(),
            state,
            tone,
            link: link_for(&connector.id),
        });
        rows.extend(accounts.into_iter().map(|a| a.row));
    }
    rows
}

/// Where a `hyperme://settings/<section>[/<item>]` link goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub section: String,
    pub item: Option<String>,
}

impl Link {
    /// From the Settings page's hash, `connectors/google:work`.
    pub fn from_hash(hash: &str) -> Option<Link> {
        let hash = hash.strip_prefix('#').unwrap_or(hash);
        let (section, item) = match hash.split_once('/') {
            Some((section, item)) => (section, Some(item)),
            None => (hash, None),
        };
        let section_ok =
            !section.is_empty() && section.chars().all(|c| c.is_ascii_lowercase() || c == '-');
        let item_ok = item.is_none_or(|item| {
            !item.is_empty()
                && item.chars().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | ':')
                })
        });
        (section_ok && item_ok).then(|| Link {
            section: section.to_owned(),
            item: item.map(str::to_owned),
        })
    }

    /// The Settings page's hash for this link.
    pub fn hash(&self) -> String {
        match &self.item {
            Some(item) => format!("{}/{item}", self.section),
            None => self.section.clone(),
        }
    }
}

/// The link to a connector or account row (UX rule 5, R-6).
pub fn link_for(id: &str) -> String {
    format!("hyperme://settings/connectors/{id}")
}

/// Reads a `hyperme://settings/...` link; anything else is `None`.
pub fn parse_link(url: &str) -> Option<Link> {
    Link::from_hash(url.strip_prefix("hyperme://settings/")?)
}

/// One tool on the account page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ToolRow {
    pub name: String,
    pub access: ToolAccess,
    pub default: ToolAccess,
    /// The user set this tool's switch.
    pub changed: bool,
    /// Read is offered: false for a custom server's tool that sends or posts, which always
    /// shows its preview (#380).
    pub read_allowed: bool,
}

/// The tools a connector names (its lists without patterns, then the user's), with their
/// access. The full list from the server's `tools/list` joins it once an account is connected.
pub fn tool_rows(connector: &Connector) -> Vec<ToolRow> {
    let mut names: Vec<&String> = Vec::new();
    let lists = [&connector.tools, &connector.user_tools];
    for lists in lists {
        for name in lists.read.iter().chain(&lists.ask).chain(&lists.off) {
            if !name.contains('*') && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
        .into_iter()
        .map(|name| ToolRow {
            name: name.clone(),
            access: connector.access(name),
            default: connector.default_access(name),
            changed: connector.user_access(name).is_some(),
            read_allowed: connector.read_allowed(name),
        })
        .collect()
}

/// Sets the user's switch for `tool` on `connector` (R-5).
pub fn set_tool(
    connectors: &mut Connectors,
    connector: &str,
    tool: &str,
    access: ToolAccess,
) -> Result<(), String> {
    let known = registry(None, connectors).map_err(|e| e.to_string())?;
    let Some(found) = known.get(connector) else {
        return Err(format!("{connector} is not a connector"));
    };
    let valid_tool = !tool.is_empty()
        && tool
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
    if !valid_tool {
        return Err(format!("{tool:?} is not a tool name"));
    }
    if access == ToolAccess::Read && !found.read_allowed(tool) {
        return Err(format!(
            "{tool} sends or posts, so it asks before every call and cannot be set to read"
        ));
    }
    let lists = connectors.tools.entry(connector.to_owned()).or_default();
    for list in [&mut lists.read, &mut lists.ask, &mut lists.off] {
        list.retain(|name| name != tool);
    }
    match access {
        ToolAccess::Read => lists.read.push(tool.to_owned()),
        ToolAccess::Ask => lists.ask.push(tool.to_owned()),
        ToolAccess::Off => lists.off.push(tool.to_owned()),
    }
    Ok(())
}

/// Marks `account` (`google:work`) as the default for events, or clears it (spec 232 R-26).
/// At most one account holds it, so marking one clears the others.
pub fn set_default_events(
    connectors: &mut Connectors,
    account: &str,
    on: bool,
) -> Result<(), String> {
    if !connectors.accounts.iter().any(|a| a.id() == account) {
        return Err(format!("{account} is not a connected account"));
    }
    for entry in &mut connectors.accounts {
        if entry.id() == account {
            entry.default_events = on;
        } else if on {
            entry.default_events = false;
        }
    }
    Ok(())
}

/// Turns an account (`google:personal`) on or off without disconnecting it (R-3).
pub fn set_enabled(
    connectors: &mut Connectors,
    account: &str,
    enabled: bool,
) -> Result<(), String> {
    let entry = connectors
        .accounts
        .iter_mut()
        .find(|entry| entry.id() == account)
        .ok_or_else(|| format!("{account} is not a connected account"))?;
    entry.enabled = enabled;
    Ok(())
}

/// One choice in the Add connector sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[cfg_attr(feature = "specta", serde(rename = "ConnectorChoice"))]
pub struct Choice {
    pub id: String,
    pub name: String,
    /// Can be added from the sheet now.
    pub ready: bool,
    pub note: String,
}

/// The Add connector sheet: the presets, then "Custom MCP server".
pub fn add_choices(registry: &Registry, connectors: &Connectors) -> Vec<Choice> {
    use crate::registry::Auth;
    let mut choices: Vec<Choice> = registry
        .connectors()
        .iter()
        .filter(|connector| !is_custom(connectors, &connector.id))
        .map(|connector| {
            let (ready, note) = match connector.auth {
                Auth::OAuth(_) => (true, "Your own OAuth client, then sign in"),
                Auth::Device(_) => (true, "Sign in in your browser, or paste a token"),
                // "Sign in with Linear": the server publishes its sign-in (spec 382 R-3).
                Auth::Discovered { .. } => (true, "Sign in in your browser"),
                _ => (false, "Added in config.toml for now"),
            };
            Choice {
                id: connector.id.clone(),
                name: connector.name.clone(),
                ready,
                note: note.to_owned(),
            }
        })
        .collect();
    choices.push(Choice {
        id: "custom".to_owned(),
        name: "Custom MCP server".to_owned(),
        ready: true,
        note: "By URL, with a bearer token or none".to_owned(),
    });
    choices
}

/// The Custom MCP server form.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CustomForm {
    pub name: String,
    pub url: String,
    pub command: String,
    /// `none` or `bearer`.
    pub auth: String,
}

/// An id from a name: "Team wiki" becomes `team-wiki`, kept unique.
fn new_id(name: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let mut base = String::new();
    for c in name.trim().to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            base.push(c);
        } else if !base.is_empty() && !base.ends_with('-') {
            base.push('-');
        }
    }
    let mut base = base.trim_end_matches('-').to_owned();
    if !base.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
        base.insert_str(0, "mcp-");
    }
    let base = base.trim_end_matches('-').to_owned();
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| !taken(id))
        .unwrap_or(base)
}

/// Adds a custom server from the sheet (R-4) and returns its id. A server started by a command
/// is refused for now: the client speaks streamable HTTP only.
pub fn add_custom(
    connectors: &mut Connectors,
    registry: &Registry,
    form: &CustomForm,
) -> Result<String, String> {
    if !form.command.trim().is_empty() {
        return Err(
            "Servers started by a command are not supported yet; add one by URL".to_owned(),
        );
    }
    let auth = match form.auth.as_str() {
        "none" => CustomAuth::None,
        "bearer" => CustomAuth::Bearer,
        other => return Err(format!("{other:?} sign-in is set in config.toml for now")),
    };
    let taken =
        |id: &str| registry.id_taken(id) || connectors.custom.iter().any(|server| server.id == id);
    let id = new_id(&form.name, &taken);
    let server = CustomServer {
        id: id.clone(),
        name: form.name.trim().to_owned(),
        url: Some(form.url.trim().to_owned()),
        command: None,
        args: Vec::new(),
        auth,
        auth_url: None,
        token_url: None,
        revoke_url: None,
        client_id: None,
        scopes: Vec::new(),
        extra_auth_params: Default::default(),
        tools: ToolLists::default(),
    };
    server.check()?;
    connectors.custom.push(server);
    Ok(id)
}

/// Replaces the `[connectors]` part of the config text with `connectors`, keeping every other
/// line as it was, and checks the result loads.
pub fn write_connectors(text: &str, connectors: &Connectors) -> Result<String, ConfigError> {
    let mut kept = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('[') {
            let name = trimmed
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or_default()
                .trim();
            inside = name == "connectors" || name.starts_with("connectors.");
        }
        if !inside {
            kept.push(line);
        }
    }
    let mut out = kept.join("\n").trim_end().to_owned();
    out.push('\n');
    if *connectors != Connectors::default() {
        #[derive(Serialize)]
        struct File<'a> {
            connectors: &'a Connectors,
        }
        let table = toml::to_string(&File { connectors }).map_err(|e| ConfigError::Parse {
            path: "config.toml".into(),
            message: e.to_string(),
        })?;
        out.push('\n');
        out.push_str(&table);
    }
    Config::parse(&out, Path::new("config.toml"))?;
    Ok(out)
}

/// Saves a tracker account's repositories from Settings (spec 27 slice 7, D-3): the default
/// for tickets, and others picked by saying their name. Blank entries are dropped; each must
/// be `owner/name`.
pub fn set_repos(
    connectors: &mut Connectors,
    account: &str,
    default_repo: &str,
    repos: &[String],
) -> Result<(), String> {
    let entry = connectors
        .accounts
        .iter_mut()
        .find(|a| a.id() == account)
        .ok_or_else(|| format!("{account} is not a connected account"))?;
    let default_repo = Some(default_repo.trim().to_owned()).filter(|r| !r.is_empty());
    let mut others: Vec<String> = Vec::new();
    for repo in repos.iter().map(|r| r.trim()).filter(|r| !r.is_empty()) {
        if Some(repo) != default_repo.as_deref() && !others.iter().any(|o| o == repo) {
            others.push(repo.to_owned());
        }
    }
    for repo in default_repo.iter().chain(&others) {
        crate::commands::ticket::check_repo(repo)?;
    }
    entry.default_repo = default_repo;
    entry.repos = others;
    Ok(())
}

/// Saves a tracker account's destinations from Settings (spec 382 R-15): the teams a ticket
/// may go to, each with the name the user says, and the default. A spoken name that only
/// repeats the team's name is not kept; the default must be one of the teams, none given takes
/// the first, and no teams clears it.
pub fn set_destinations(
    connectors: &mut Connectors,
    account: &str,
    default: &str,
    destinations: &[DestinationEntry],
) -> Result<(), String> {
    let entry = connectors
        .accounts
        .iter_mut()
        .find(|a| a.id() == account)
        .ok_or_else(|| format!("{account} is not a connected account"))?;
    use crate::dictionary::key;
    let mut kept: Vec<DestinationEntry> = Vec::new();
    for destination in destinations {
        let name = cut(destination.name.trim());
        let said = destination
            .said
            .as_deref()
            .map(str::trim)
            .filter(|said| !said.is_empty() && key(said) != key(&name))
            .map(str::to_owned);
        let destination = DestinationEntry {
            id: destination.id.trim().to_owned(),
            name,
            said,
        };
        destination.check()?;
        if !kept.iter().any(|k| k.id == destination.id) {
            kept.push(destination);
        }
    }
    // A spoken name fits one team only, compared as routing compares (R-17): never another
    // team's name, never another team's spoken name.
    for (i, team) in kept.iter().enumerate() {
        let Some(said) = &team.said else { continue };
        let clash = kept.iter().enumerate().any(|(j, other)| {
            j != i
                && (key(&other.name) == key(said)
                    || other.said.as_deref().is_some_and(|o| key(o) == key(said)))
        });
        if clash {
            return Err(format!(
                "\"{said}\" would fit two teams; give {} another name",
                team.name
            ));
        }
    }
    // An account with teams always has a default (R-15): none given takes the first.
    let default = Some(default.trim().to_owned())
        .filter(|d| !d.is_empty())
        .or_else(|| kept.first().map(|d| d.id.clone()));
    if let Some(id) = &default
        && !kept.iter().any(|d| &d.id == id)
    {
        return Err(format!("{id} is not one of the teams picked"));
    }
    entry.default_destination = default;
    entry.destinations = kept;
    Ok(())
}

/// The destinations the account can see, from the tracker's own list tool named in the preset
/// (Linear's `list_teams`, spec 382 R-15), read with the user's tool switch: a switched-off
/// tool is not called.
pub async fn destination_choices(
    caller: &impl crate::sync::ToolCaller,
    connector: &Connector,
) -> Result<DestinationChoices, String> {
    let action = connector
        .actions
        .iter()
        .find(|a| a.ticket && a.destination.list.is_some())
        .ok_or_else(|| format!("{} lists no teams", connector.name))?;
    let Some(list) = &action.destination.list else {
        return Err(format!("{} lists no teams", connector.name));
    };
    if connector.access(&list.tool) == ToolAccess::Off {
        return Err(format!(
            "{} is off in this account's tools; switch it on to list teams",
            list.tool
        ));
    }
    let server = action
        .server
        .clone()
        .or_else(|| connector.servers.first().map(|s| s.id.clone()))
        .ok_or_else(|| format!("{} has no server", connector.name))?;
    let mut choices = DestinationChoices {
        teams: Vec::new(),
        more: false,
    };
    let mut args = serde_json::Map::new();
    for page in 1..=MAX_DESTINATION_PAGES {
        let answer = caller
            .call(&server, &list.tool, serde_json::Value::Object(args.clone()))
            .await
            .map_err(|e| e.to_string())?;
        let items = answer[list.list.as_str()]
            .as_array()
            .ok_or_else(|| format!("{} answered with no {}", list.tool, list.list))?;
        for item in items {
            let text = |key: &str| item[key].as_str().map(str::trim).filter(|t| !t.is_empty());
            let (Some(id), Some(name)) = (text(&list.id), text(&list.name)) else {
                continue;
            };
            if !choices.teams.iter().any(|t| t.id == id) {
                choices.teams.push(DestinationChoice {
                    id: id.to_owned(),
                    // A long name is cut, so it never stops the list or the save.
                    name: cut(name),
                });
            }
        }
        let Some(cursor) = &list.cursor else { break };
        if crate::sync::more_follows(cursor, &answer) != Some(true) {
            break;
        }
        match answer[cursor.next.as_str()]
            .as_str()
            .filter(|c| !c.is_empty())
        {
            Some(next) if page < MAX_DESTINATION_PAGES => {
                args.insert(
                    cursor.arg.clone(),
                    serde_json::Value::String(next.to_owned()),
                );
            }
            // More teams than the bound, or more with no cursor to ask for them.
            _ => {
                choices.more = true;
                break;
            }
        }
    }
    Ok(choices)
}
