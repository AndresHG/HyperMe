//! Sync with connector servers: pulling events and mail through MCP, reviewing a server's tools,
//! and the alerts shown when a pull fails or needs the user's OK.

use super::*;

/// The "Job failed" alert for a job (R-36, docs/UX.md "Alerts"): what could not be reached,
/// and Fix opening that account's page in Settings → Connectors, or the connector's when it
/// has several accounts.
pub fn failed_alert(
    job: &str,
    registry: &hyperme_core::registry::Registry,
    connectors: &hyperme_core::config::Connectors,
) -> crate::pill::AlertView {
    use hyperme_core::connector_settings::link_for;
    let found = job.strip_prefix("sync:").and_then(|id| {
        registry.connectors().iter().find_map(|c| {
            c.servers
                .iter()
                .find(|s| format!("{}-{}", c.id, s.id) == id)
                .map(|s| (c, s))
        })
    });
    let Some((connector, server)) = found else {
        return crate::pill::AlertView {
            title: "Job failed".to_owned(),
            detail: format!("{job} failed twice today"),
            action: "Fix".to_owned(),
            link: None,
            copy: None,
            later: None,
        };
    };
    let what = server
        .label
        .as_deref()
        .and_then(|l| l.split(':').next())
        .unwrap_or(&server.id)
        .to_lowercase();
    let accounts: Vec<String> = connectors
        .accounts
        .iter()
        .filter(|a| a.connector == connector.id && a.enabled)
        .map(|a| a.id())
        .collect();
    let link = match accounts.as_slice() {
        [one] => link_for(one),
        _ => link_for(&connector.id),
    };
    crate::pill::AlertView {
        title: "Job failed".to_owned(),
        detail: format!("Couldn't reach your {} {what} twice today", connector.name),
        action: "Fix".to_owned(),
        link: Some(link),
        copy: None,
        later: None,
    }
}

/// The local day of `now` on this Mac.
fn local_day(now: UtcDateTime) -> time::Date {
    now.to_offset(hyperme_core::schedule::Zone::offset_at(&AppClock, now))
        .date()
}

/// The account servers whose pulls the user is running now (Review, the setup check).
static CHECKING: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashSet<(String, String)>>,
> = std::sync::LazyLock::new(Default::default);

/// Marks one account's server as being checked, until dropped.
pub(super) struct Checking((String, String));

impl Checking {
    pub(super) fn start(account: &str, server: &str) -> Self {
        let key = (account.to_owned(), server.to_owned());
        CHECKING
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(key.clone());
        Checking(key)
    }

    pub(super) fn running(account: &str, server: &str) -> bool {
        CHECKING
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .contains(&(account.to_owned(), server.to_owned()))
    }
}

impl Drop for Checking {
    fn drop(&mut self) {
        CHECKING
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.0);
    }
}

/// The sign-ins of discovered accounts (Linear), shared by every client of the account, so
/// the access token a pull or a ticket got stays in memory for the next call (spec 382 R-32:
/// the similar-issues search uses only that token, never a refresh). Each is kept with the
/// registered client it was built from: a new registration (a new sign-in) builds a new one.
static SHARED_AUTH: std::sync::LazyLock<std::sync::Mutex<SharedAuths>> =
    std::sync::LazyLock::new(Default::default);

/// Each account's shared sign-in, with the registered client (the keychain item) it was built
/// from.
type SharedAuths =
    std::collections::HashMap<String, (Option<String>, Arc<hyperme_providers::mcp::AccountAuth>)>;

/// The account's shared sign-in (see [`SHARED_AUTH`]).
fn shared_auth(
    connector: &hyperme_core::registry::Connector,
    keychain: Arc<dyn hyperme_core::secrets::SecretStore + Send + Sync>,
    account: &str,
) -> Result<Arc<hyperme_providers::mcp::AccountAuth>, String> {
    let client = keychain
        .get(&format!("{account}#client"))
        .map_err(|e| e.to_string())?;
    if let Some((kept, auth)) = SHARED_AUTH
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(account)
        && *kept == client
    {
        return Ok(auth.clone());
    }
    // Built outside the lock, so a Keychain read never holds every other account's calls.
    let auth = Arc::new(
        hyperme_providers::setup::account_auth(connector, keychain, account)
            .map_err(|e| e.to_string())?,
    );
    SHARED_AUTH
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(account.to_owned(), (client, auth.clone()));
    Ok(auth)
}

/// Forgets an account's shared sign-in, so the next call builds it from the Keychain anew:
/// after a sign-in (which may keep the same registered client but brings a new token, or
/// another workspace) and after a disconnect (review of PR 437). Its kept search clients go
/// with it (#476).
pub fn forget_auth(account: &str) {
    SHARED_AUTH
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .remove(account);
    SEARCH_CLIENTS.forget_account(account);
}

/// The clients of the similar-issues search beside a ticket's card (spec 382 R-27), GitHub's
/// and Linear's, kept per account, connector, server and address, so each search after the
/// first reuses its open MCP session (#476: GitHub's search with a new session each time missed
/// R-29's 1.5 s cut-off in every run of PR 473's live check). A failed or skipped search drops
/// its client; one unused for [`SEARCH_IDLE`] is dropped, ending its session.
static SEARCH_CLIENTS: std::sync::LazyLock<Arc<hyperme_providers::mcp::KeptServers>> =
    std::sync::LazyLock::new(|| Arc::new(hyperme_providers::mcp::KeptServers::new(SEARCH_IDLE)));

/// How long a search client stays kept without a search (review of PR 492): no session or
/// event stream stays open for the app's lifetime.
const SEARCH_IDLE: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// One account's client for one remote server, with its keychain sign-in and request counter;
/// `None` for a server that is not remote.
pub(crate) fn remote_server(
    connector: &hyperme_core::registry::Connector,
    server: &hyperme_core::registry::Server,
    account: &str,
    store: &Arc<SqliteTaskStore>,
) -> Result<Option<hyperme_providers::mcp::RemoteServer>, String> {
    use hyperme_providers::mcp::RemoteServer;
    let hyperme_core::registry::Transport::Http(url) = &server.transport else {
        return Ok(None);
    };
    let keychain: Arc<dyn hyperme_core::secrets::SecretStore + Send + Sync> =
        Arc::new(crate::connectors::connector_keychain());
    // OAuth (Google) refreshes; a device-flow or pasted token (GitHub) is used as it is (#339).
    let auth = match &connector.auth {
        hyperme_core::registry::Auth::Discovered { .. } => {
            shared_auth(connector, keychain, account)?
        }
        _ => Arc::new(
            hyperme_providers::setup::account_auth(connector, keychain, account)
                .map_err(|e| e.to_string())?,
        ),
    };
    Ok(Some(
        RemoteServer::new(
            &server.id,
            url,
            auth,
            store.clone(),
            Arc::new(|| local_day(AppClock.now())),
        )
        .with_units(server.units.clone()),
    ))
}

/// The client a ticket's one write goes through (spec 27, slice 7): the plan's account on the
/// plan's server of its connector.
pub fn ticket_server(
    app: &tauri::AppHandle,
    plan: &hyperme_core::commands::ticket::TicketPlan,
) -> Result<hyperme_providers::mcp::RemoteServer, String> {
    account_server(app, &plan.connector, &plan.server, plan.preview.account())
}

/// The client of `account` on `connector`'s `server`: a ticket's write, or the similar-issues
/// search beside its card (spec 382 R-27).
pub fn account_server(
    app: &tauri::AppHandle,
    connector: &str,
    server: &str,
    account: &str,
) -> Result<hyperme_providers::mcp::RemoteServer, String> {
    let store = shared_store(app)
        .ok_or("the task store could not open, so the request cannot be counted")?;
    let config = config(app)?;
    let registry = registry(app, &config)?;
    let found = registry
        .get(connector)
        .ok_or_else(|| format!("no connector {connector}"))?;
    let remote = found
        .server(server)
        .ok_or_else(|| format!("no server {server}"))?;
    remote_server(found, remote, account, &store)?
        .ok_or_else(|| format!("{server} is not a remote server"))
}

/// The kept client of `account` on `connector`'s `server` for the similar-issues search
/// (#476, see [`SEARCH_CLIENTS`]), with its key; built as [`account_server`] builds one the first
/// time. It may read the Keychain: call it off the async threads.
pub fn search_server(
    app: &tauri::AppHandle,
    connector: &str,
    server: &str,
    account: &str,
) -> Result<
    (
        hyperme_providers::mcp::KeptKey,
        Arc<hyperme_providers::mcp::RemoteServer>,
    ),
    String,
> {
    let config = config(app)?;
    let registry = registry(app, &config)?;
    let url = match registry
        .get(connector)
        .and_then(|c| c.server(server))
        .map(|s| &s.transport)
    {
        Some(hyperme_core::registry::Transport::Http(url)) => url.clone(),
        _ => return Err(format!("{server} is not a remote server")),
    };
    let key = hyperme_providers::mcp::KeptKey {
        account: account.to_owned(),
        connector: connector.to_owned(),
        server: server.to_owned(),
        url,
    };
    let client = SEARCH_CLIENTS.client(&key, || account_server(app, connector, server, account))?;
    Ok((key, client))
}

/// Opens the kept search client of the account a ticket said in `words` most likely goes to,
/// ahead of its search (#476; owner, 4 December 2026): called when the router is sure of a
/// ticket, so the session opens while the ticket is planned. No words are sent. The config,
/// history and Keychain reads happen off the async threads. Nothing waits for it; a client that
/// cannot open is dropped, as after a failed search, and one never searched is dropped after
/// [`SEARCH_IDLE`].
pub fn warm_search(app: &tauri::AppHandle, words: String) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let built = tokio::task::spawn_blocking(move || {
            let config = config(&app).ok()?;
            let registry = registry(&app, &config).ok()?;
            let target = crate::voice_commands::warm_target(&registry, &config, &words, || {
                crate::runtime::with_history(&app, |h| {
                    h.last_ticket_account(hyperme_core::commands::ticket::CREATE_TICKET)
                })
                .ok()
                .flatten()
            })?;
            let (key, client) =
                search_server(&app, &target.connector, &target.server, &target.account).ok()?;
            let token = client.cached_token();
            Some((key, client, token))
        })
        .await;
        if let Ok(Some((key, client, token))) = built {
            let _ = SEARCH_CLIENTS.warm(&key, &client, token).await;
        }
    });
}

/// The similar-issues search on a kept client (see [`SEARCH_CLIENTS`]): its answer as JSON, or
/// `None` when it was skipped.
pub async fn search_with(
    key: &hyperme_providers::mcp::KeptKey,
    client: &Arc<hyperme_providers::mcp::RemoteServer>,
    tool: &str,
    arguments: serde_json::Map<String, serde_json::Value>,
) -> Result<Option<serde_json::Value>, String> {
    let answer = SEARCH_CLIENTS
        .call_tool_cached(key, client, tool, Some(arguments))
        .await
        .map_err(|e| e.to_string())?;
    answer
        .map(|result| serde_json::to_value(&result).map_err(|e| e.to_string()))
        .transpose()
}

/// What one server's pulls did for one account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerPull {
    /// How they ended together (specs/166, R-16a).
    pub end: hyperme_core::health::PullEnd,
    /// Failures for the job-failed alert: never a state that waits for the user (R-16b).
    pub failures: Vec<String>,
    /// Events or threads kept.
    pub items: usize,
    /// The local days Google refused as withheld, when a calendar pull answered (issue #615);
    /// none when no calendar pull ran or it failed.
    pub withheld: Option<Vec<time::Date>>,
}

/// Runs every pull of `server` for `account` through `caller`, keeping what they bring (G-5).
/// A refused sign-in marks the account (spec 97, R-10).
pub async fn pull_server<C: hyperme_core::sync::ToolCaller>(
    caller: &C,
    store: &Arc<SqliteTaskStore>,
    connector: &hyperme_core::registry::Connector,
    server: &hyperme_core::registry::Server,
    account: &str,
    now: UtcDateTime,
) -> ServerPull {
    use hyperme_core::health::{AccountStatusStore, PullEnd};
    let mut pulled = ServerPull {
        end: PullEnd::Done { held_back: 0 },
        failures: Vec::new(),
        items: 0,
        withheld: None,
    };
    // Issue #745: only what the user's tool switches allow, whatever the job row lists.
    for pull in &sync::allowed_pulls(connector, &server.id) {
        let result = match pull.into.as_str() {
            "events" => {
                sync::pull_events(caller, &**store, &**store, account, pull, now, &AppClock)
                    .await
                    .map(|report| {
                        pulled.withheld = Some(report.withheld);
                        (report.events, 0)
                    })
            }
            "mail" => sync::pull_mail(caller, &**store, &**store, account, pull, now, &AppClock)
                .await
                .map(|report| {
                    let held = u32::try_from(report.held_back).unwrap_or(u32::MAX);
                    (report.threads, held)
                }),
            // GitHub's open issues assigned to the account (spec 92 slice 11), and Linear's
            // in a "to do" or "in progress" state (spec 382 slice 6).
            "issues" => sync::pull_issues(caller, &**store, account, pull, now, &AppClock)
                .await
                .map(|report| (report.issues, 0)),
            _ => Ok((0, 0)),
        };
        if let Err(sync::SyncError::SignInAgain) = &result {
            let _ = store.mark_sign_in_needed(account, now);
            pulled
                .failures
                .push(format!("{account} needs a new sign-in"));
        } else if let Err(
            e @ (sync::SyncError::Failed(_)
            | sync::SyncError::ScopeMissing(_)
            | sync::SyncError::Withheld),
        ) = &result
        {
            pulled.failures.push(format!("{account}: {e}"));
        }
        // "Needs your OK" and the like wait for the user (specs/166): never a failure for the
        // job-failed alert (R-16b); the account page shows the state.
        pulled.end = pulled.end.and(match result {
            Ok((items, held_back)) => {
                pulled.items += items;
                PullEnd::Done { held_back }
            }
            Err(sync::SyncError::NeedsUser(state)) => PullEnd::NeedsUser(state),
            Err(_) => PullEnd::Failed,
        });
    }
    pulled
}

/// The connector and server Review checks, from the registry this version reads. A server
/// with no pull has nothing to check.
pub(super) fn review_target<'a>(
    registry: &'a hyperme_core::registry::Registry,
    connector: &str,
    server_id: &str,
) -> Result<
    (
        &'a hyperme_core::registry::Connector,
        &'a hyperme_core::registry::Server,
    ),
    String,
> {
    let connector = registry
        .get(connector)
        .ok_or_else(|| format!("no connector {connector}"))?;
    let server = connector
        .server(server_id)
        .ok_or_else(|| format!("no server {server_id}"))?;
    if !connector.pulls.iter().any(|p| p.server == server.id) {
        return Err(format!("{server_id} is not read in this version"));
    }
    Ok((connector, server))
}

/// The connector and server sync job `id` (`<connector>-<server>`) reads, from the registry
/// this version reads; none when the connector or its pull went away.
pub(super) fn sync_target<'a>(
    registry: &'a hyperme_core::registry::Registry,
    id: &str,
) -> Option<(
    &'a hyperme_core::registry::Connector,
    &'a hyperme_core::registry::Server,
)> {
    registry.connectors().iter().find_map(|c| {
        c.servers
            .iter()
            .find(|s| format!("{}-{}", c.id, s.id) == id)
            .filter(|s| c.pulls.iter().any(|p| p.server == s.id))
            .map(|s| (c, s))
    })
}

/// Runs one account's server pulls now with `approver` answering what the server asks: the
/// setup sheet's check, and Review or Ask again on the account page (specs/166, R-8, R-14,
/// A-3). It runs whatever the server's state, and records how it ended; returns the check line.
pub async fn review(
    app: &tauri::AppHandle,
    account: &str,
    server_id: &str,
    approver: Arc<dyn hyperme_core::approval::Approver>,
) -> Result<String, String> {
    use hyperme_core::health::after_review;
    use hyperme_providers::mcp::McpCaller;
    // The pull into tasks runs only while daily tasks run (AC-7).
    let store = tasks_on(app)?.store.clone();
    let config = config(app)?;
    let registry = registry(app, &config)?;
    let entry = config
        .connectors
        .accounts
        .iter()
        .find(|a| a.id() == account)
        .ok_or_else(|| format!("no account {account}"))?;
    let (connector, server) = review_target(&registry, &entry.connector, server_id)?;
    // Issue #745 (review of PR 805): every pull of the server is stopped by a tool not set to
    // Read, so nothing is called and the server's state is left as it was.
    if let Some(line) = not_checked(connector, server) {
        return Ok(line);
    }
    let Some(remote) = remote_server(connector, server, account, &store)? else {
        return Err(format!("{server_id} is not a remote server"));
    };
    let caller =
        McpCaller::new(vec![remote], review_allowlist(connector, server)).with_approver(approver);
    let now = AppClock.now();
    // While the user answers, the scheduler leaves this server alone, so it cannot raise
    // "Needs your OK" over the card or overwrite the outcome (specs/166, R-14).
    let _checking = Checking::start(account, &server.id);
    let pulled = pull_server(&caller, &store, connector, server, account, now).await;
    crate::calendar::note_withheld(account, pulled.withheld.as_deref());
    // A Review never raises the alert: the user is already looking.
    after_review(&*store, account, &server.id, pulled.end, local_day(now))?;
    // Its "Needs your OK" may have ended or begun: the mark follows (spec 391, slice 5).
    crate::waiting_mark::refresh(app);
    // It may have brought meetings: their alerts are planned (spec 1291).
    plan_nudges(app);
    // Spec 1049 AC-8: a pull that changed only the mail cache (a new reply on a thread Not now
    // hid) changes no task, so an open native panel reads To do again here.
    crate::quick_panel::mac::todo_changed(app);
    Ok(check_line(connector, server, &pulled))
}

/// The tools Review may call on one server: its pulls' read tools, as the sync job's
/// allowlist holds them (spec 382 R-21).
pub(super) fn review_allowlist(
    connector: &hyperme_core::registry::Connector,
    server: &hyperme_core::registry::Server,
) -> Vec<String> {
    let mut tools: Vec<String> = Vec::new();
    // Issue #745: a tool switched Off is never called, by a Review either.
    for pull in hyperme_core::sync::allowed_pulls(connector, &server.id) {
        for tool in pull.tools() {
            if !tools.contains(&tool) {
                tools.push(tool);
            }
        }
    }
    tools
}

/// The line a check or Review shows for a server whose every pull a tool not set to Read stops
/// (issue #745): "Mail · not checked: search_threads is Off". `None` when some pull runs.
pub(super) fn not_checked(
    connector: &hyperme_core::registry::Connector,
    server: &hyperme_core::registry::Server,
) -> Option<String> {
    if !sync::allowed_pulls(connector, &server.id).is_empty() {
        return None;
    }
    let off = connector
        .pulls
        .iter()
        .filter(|p| p.server == server.id)
        .find_map(|p| sync::pull_off(connector, p))?;
    let what = server
        .label
        .as_deref()
        .and_then(|l| l.split(':').next())
        .unwrap_or(&server.id);
    let (tool, access) = &off.tools[0];
    let how = match access {
        hyperme_core::registry::ToolAccess::Off => "Off",
        _ => "set to Ask before",
    };
    Some(format!("{what} · not checked: {tool} is {how}"))
}

/// The line a check or Review shows for one server (specs/166, AC-13).
pub fn check_line(
    connector: &hyperme_core::registry::Connector,
    server: &hyperme_core::registry::Server,
    pulled: &ServerPull,
) -> String {
    use hyperme_core::health::{PullEnd, ServerState};
    let what = server
        .label
        .as_deref()
        .and_then(|l| l.split(':').next())
        .unwrap_or(&server.id)
        .to_owned();
    let noun = match connector
        .pulls
        .iter()
        .find(|p| p.server == server.id)
        .map(|p| p.into.as_str())
    {
        Some("mail") => "threads",
        Some("events") => "events",
        _ => "items",
    };
    let lower = what.to_lowercase();
    match pulled.end {
        PullEnd::Done { .. } => format!("{what} · works, {} {noun}", pulled.items),
        PullEnd::NeedsUser(ServerState::NeedsOk) => {
            format!("{what} · not approved yet: {lower} pulls wait for your OK")
        }
        PullEnd::NeedsUser(ServerState::NotAllowed) => {
            format!("{what} · not allowed: {lower} pulls are skipped")
        }
        PullEnd::NeedsUser(ServerState::Blocked) => format!("{what} · blocked by your admin"),
        PullEnd::Failed => format!(
            "{what} · {}",
            pulled
                .failures
                .first()
                .map_or("could not be reached", String::as_str)
        ),
    }
}

/// The "Needs your OK" alert (specs/166, R-8, docs/UX.md "Alerts"): which account's server
/// waits for an approval, and Review opening that account's page in Settings → Connectors.
pub fn needs_ok_alert(
    connector: &hyperme_core::registry::Connector,
    server: &hyperme_core::registry::Server,
    label: &str,
    account: &str,
) -> crate::pill::AlertView {
    let what = server
        .label
        .as_deref()
        .and_then(|l| l.split(':').next())
        .unwrap_or(&server.id)
        .to_lowercase();
    crate::pill::AlertView {
        title: "Needs your OK".to_owned(),
        detail: format!(
            "{} {what} wants your OK before HyperMe reads it for {label}",
            connector.name
        ),
        action: "Review".to_owned(),
        link: Some(hyperme_core::connector_settings::link_for(account)),
        copy: None,
        later: None,
    }
}

/// The accounts a pull of `connector`'s `server` reads: enabled, with the server switched on,
/// and signed in. One marked "Sign in again" is skipped (specs/97, R-10). One with no sign-in in
/// the Keychain (a Linear account saved while 0.3 was off, #675 AC-3a) is marked so Settings
/// says "Sign in again", and skipped: the job neither fails nor raises an alert for it, and the
/// accounts after it are still pulled. One whose Keychain item cannot be read (locked after
/// sleep, a denied prompt) is skipped for this run only and never marked (review of PR 696).
pub(super) fn signed_in_accounts<'a>(
    connectors: &'a hyperme_core::config::Connectors,
    connector: &hyperme_core::registry::Connector,
    server: &str,
    keychain: &dyn hyperme_core::secrets::SecretStore,
    status: &dyn hyperme_core::health::AccountStatusStore,
    now: UtcDateTime,
) -> Vec<&'a hyperme_core::connector_settings::AccountEntry> {
    let needs_token = !matches!(connector.auth, hyperme_core::registry::Auth::None);
    connectors
        .accounts
        .iter()
        .filter(|a| {
            a.enabled
                && a.connector == connector.id
                && hyperme_core::connector_setup::features_on(connector, a)
                    .iter()
                    .any(|f| f == server)
        })
        .filter(|a| {
            let account = a.id();
            if status.sign_in_needed(&account).unwrap_or(false) {
                return false;
            }
            if !needs_token {
                return true;
            }
            match keychain.get(&account) {
                Ok(Some(_)) => true,
                Ok(None) => {
                    if let Err(e) = status.mark_sign_in_needed(&account, now) {
                        tracing::warn!("account state: {e}");
                    }
                    false
                }
                // A locked Keychain (after sleep) or a denied prompt is no lost sign-in: skip
                // this run only, unmarked. Neither the secret nor the account is logged.
                Err(_) => {
                    tracing::warn!("a sync skipped an account: the Keychain could not be read");
                    false
                }
            }
        })
        .collect()
}

/// Which sync jobs fill which part of the morning card, from the connectors connected now, and
/// whether a mail pull is off because a tool is switched Off (issue #745, AC-3).
pub(super) fn feeds_of(
    registry: &hyperme_core::registry::Registry,
    connectors: &hyperme_core::config::Connectors,
) -> Feeds {
    let mut feeds = Feeds {
        mail_off: sync::syncs_off(registry, connectors)
            .iter()
            .any(|off| off.whole && off.into == "mail"),
        ..Feeds::default()
    };
    for job in sync::sync_jobs(registry, connectors) {
        let JobKind::Sync(id) = &job.kind else {
            continue;
        };
        for c in registry.connectors() {
            for pull in &c.pulls {
                if format!("{}-{}", c.id, pull.server) != *id {
                    continue;
                }
                let list = match pull.into.as_str() {
                    "events" => &mut feeds.events,
                    "mail" => {
                        if pull.mirror && !feeds.mail_mirrors.contains(&pull.server) {
                            feeds.mail_mirrors.push(pull.server.clone());
                        }
                        if feeds.mail_link.is_none() {
                            feeds.mail_link = pull.link.clone();
                            feeds.mail_done = pull.done_label.clone();
                        }
                        &mut feeds.mail
                    }
                    _ => continue,
                };
                if !list.contains(&job.name) {
                    list.push(job.name.clone());
                }
            }
        }
    }
    feeds
}

/// The pulls through each account's remote MCP servers, with the job's allowlist (G-5, R-22).
pub(super) struct McpSyncer {
    pub(super) app: tauri::AppHandle,
    pub(super) store: Arc<SqliteTaskStore>,
}

impl Syncer for McpSyncer {
    async fn sync(&self, id: &str, allowlist: &[String], now: UtcDateTime) -> Result<(), String> {
        use hyperme_core::health::{ServerStatusStore, after_pull, pull_runs};
        use hyperme_providers::mcp::McpCaller;

        let config = config(&self.app)?;
        let registry = registry(&self.app, &config)?;
        let Some((connector, server)) = sync_target(&registry, id) else {
            return Ok(()); // Nothing to read now; the next rebuild drops the job.
        };
        // Issue #745: every pull of the server has a tool switched Off; nothing is read.
        let pulls = sync::allowed_pulls(connector, &server.id);
        if pulls.is_empty() {
            return Ok(());
        }
        // And the client refuses any tool the allowed pulls do not call, whatever the job row
        // lists.
        let allowlist: Vec<String> = allowlist
            .iter()
            .filter(|tool| pulls.iter().any(|pull| pull.tools().contains(tool)))
            .cloned()
            .collect();
        let today = local_day(now);
        let mut failures = Vec::new();
        let keychain = crate::connectors::connector_keychain();
        for entry in signed_in_accounts(
            &config.connectors,
            connector,
            &server.id,
            &keychain,
            &*self.store,
            now,
        ) {
            let account = entry.id();
            if Checking::running(&account, &server.id) {
                continue; // The user is answering its approval card now (specs/166).
            }
            // "Not allowed" and "Blocked" wait for the user; "Needs your OK" is tried once a
            // day (specs/166, R-8, R-15, R-16).
            let status = self.store.status(&account, &server.id).unwrap_or_default();
            if !pull_runs(&status, today) {
                continue;
            }
            let Some(remote) = remote_server(connector, server, &account, &self.store)? else {
                return Ok(());
            };
            let caller = McpCaller::new(vec![remote], allowlist.to_vec());
            let pulled = pull_server(&caller, &self.store, connector, server, &account, now).await;
            crate::calendar::note_withheld(&account, pulled.withheld.as_deref());
            failures.extend(pulled.failures);
            match after_pull(&*self.store, &account, &server.id, pulled.end, today) {
                Ok(true) => crate::runtime::rise_on_its_own(
                    &self.app,
                    crate::pill::Card::Alert(needs_ok_alert(
                        connector,
                        server,
                        &entry.label,
                        &account,
                    )),
                    crate::pill::OwnCard::alert(&format!("needs-ok:{account}:{}", server.id)),
                ),
                Ok(false) => {}
                Err(e) => tracing::warn!("server state: {e}"),
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures.join("; "))
        }
    }

    fn feeds(&self) -> Feeds {
        let Ok(config) = config(&self.app) else {
            return Feeds::default();
        };
        let Ok(registry) = registry(&self.app, &config) else {
            return Feeds::default();
        };
        feeds_of(&registry, &config.connectors)
    }
}

#[cfg(test)]
mod shared_auth_tests {
    use super::*;
    use hyperme_core::secrets::{MemorySecretStore, SecretStore};

    /// Review of PR 437: an account's shared sign-in is reused until it is forgotten (a sign-in
    /// or a disconnect) or its registered client changes; then a new one is built, which holds
    /// no token of the old one.
    #[test]
    fn a_shared_sign_in_is_rebuilt_after_a_new_sign_in() {
        let registry = hyperme_core::registry::Registry::load(None, &[]).unwrap();
        let github = registry.get("github").unwrap();
        let store = Arc::new(MemorySecretStore::default());
        let keychain: Arc<dyn hyperme_core::secrets::SecretStore + Send + Sync> = store.clone();
        let account = "github:shared-auth-test";
        store.set(&format!("{account}#client"), "client-1").unwrap();
        let first = shared_auth(github, keychain.clone(), account).unwrap();
        let again = shared_auth(github, keychain.clone(), account).unwrap();
        assert!(Arc::ptr_eq(&first, &again));

        forget_auth(account);
        let signed_in = shared_auth(github, keychain.clone(), account).unwrap();
        assert!(!Arc::ptr_eq(&first, &signed_in));
        assert!(
            signed_in.cached().is_none(),
            "nothing of the old token is kept"
        );

        store.set(&format!("{account}#client"), "client-2").unwrap();
        let registered = shared_auth(github, keychain, account).unwrap();
        assert!(!Arc::ptr_eq(&signed_in, &registered));
        forget_auth(account);
    }
}

#[cfg(test)]
mod signed_in_tests {
    use super::*;
    use hyperme_core::health::{AccountStatusStore, MemoryAccountStatus};
    use hyperme_core::secrets::{MemorySecretStore, SecretStore};

    /// #675 AC-3a (review of PR 696): a Linear account saved with no sign-in in the Keychain is
    /// marked "Sign in again" and left out of the pull, with nothing to fail or alert on; the
    /// account after it is still pulled, and the next run skips the marked one without asking
    /// the Keychain again.
    #[test]
    fn an_account_with_no_sign_in_is_marked_and_the_next_is_pulled() {
        let connectors = hyperme_core::config::Config::parse(
            &format!(
                "{}\n[[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"old\"\n\
                 [[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"new\"\n",
                hyperme_core::config::DEFAULT_CONFIG
            ),
            std::path::Path::new("c.toml"),
        )
        .unwrap()
        .connectors;
        let registry = hyperme_core::connector_settings::registry(None, &connectors).unwrap();
        let linear = registry.get("linear").unwrap();
        let keychain = MemorySecretStore::default();
        keychain.set("linear:new", "fake-linear-refresh").unwrap();
        let status = MemoryAccountStatus::default();
        let now = UtcDateTime::now();

        for _ in 0..2 {
            let pulled: Vec<String> =
                signed_in_accounts(&connectors, linear, "linear", &keychain, &status, now)
                    .iter()
                    .map(|a| a.id())
                    .collect();
            assert_eq!(pulled, ["linear:new"]);
        }
        assert!(status.sign_in_needed("linear:old").unwrap());
        assert!(!status.sign_in_needed("linear:new").unwrap());
    }

    /// A Keychain that refuses one account's read: locked, or its prompt denied.
    struct Refusing {
        refused: &'static str,
        inner: MemorySecretStore,
    }

    impl SecretStore for Refusing {
        fn get(&self, key: &str) -> Result<Option<String>, hyperme_core::secrets::SecretError> {
            if key == self.refused {
                return Err(hyperme_core::secrets::SecretError("locked".to_owned()));
            }
            self.inner.get(key)
        }
        fn set(&self, key: &str, value: &str) -> Result<(), hyperme_core::secrets::SecretError> {
            self.inner.set(key, value)
        }
        fn delete(&self, key: &str) -> Result<(), hyperme_core::secrets::SecretError> {
            self.inner.delete(key)
        }
    }

    /// Review of PR 696: a Keychain read that fails is no lost sign-in. The account is skipped
    /// for this run and not marked "Sign in again"; the account after it is still pulled, and
    /// once the Keychain reads again the account is pulled too.
    #[test]
    fn an_unreadable_keychain_skips_the_account_without_marking_it() {
        let connectors = hyperme_core::config::Config::parse(
            &format!(
                "{}\n[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
                 [[connectors.accounts]]\nconnector = \"github\"\nlabel = \"home\"\n",
                hyperme_core::config::DEFAULT_CONFIG
            ),
            std::path::Path::new("c.toml"),
        )
        .unwrap()
        .connectors;
        let registry = hyperme_core::connector_settings::registry(None, &connectors).unwrap();
        let github = registry.get("github").unwrap();
        let keychain = Refusing {
            refused: "github:work",
            inner: MemorySecretStore::default(),
        };
        keychain.set("github:work", "fake-gh-token").unwrap();
        keychain.set("github:home", "fake-gh-token").unwrap();
        let status = MemoryAccountStatus::default();
        let now = UtcDateTime::now();
        let pulled = |keychain: &dyn SecretStore| -> Vec<String> {
            signed_in_accounts(&connectors, github, "issues", keychain, &status, now)
                .iter()
                .map(|a| a.id())
                .collect()
        };

        assert_eq!(pulled(&keychain), ["github:home"]);
        assert!(!status.sign_in_needed("github:work").unwrap());
        assert_eq!(pulled(&keychain.inner), ["github:work", "github:home"]);
    }
}
