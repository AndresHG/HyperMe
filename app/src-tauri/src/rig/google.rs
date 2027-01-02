//! Spec 975, slice 3 (R-11 to R-15): a scenario's `[google]`. The stand-in Google connector
//! (`crates/hyperme-standin`) is started on fresh loopback ports before the connector layer
//! starts; the accounts are added to the scenario's first `config.toml` as the app's own setup
//! adds them; an invented client and each signed-in account's refresh token go into the
//! in-memory keychain; and the one function that builds the app's registry
//! (`connectors::app_registry`) moves the Google preset's five addresses, and nothing else, to
//! the stand-in. A scenario whose stand-in cannot start is refused: no run goes on with Google's
//! real addresses.
//!
//! ```toml
//! [google]
//! seed = "/abs/path/rig/google/two-threads.toml"   # invented; in the repository
//! [[google.accounts]]
//! label = "rig"
//! features = ["gmail", "gmail.drafts", "calendar"]
//! signed_in = true                                 # tokens in the in-memory keychain at start
//! seed = "/abs/path/other.toml"                    # its own mail; left out, the seed above
//! [[google.scripts]]
//! tool = "create_draft"
//! approval = 1
//! [[google.scripts]]                             # spec 1049 AC-7: one account's pulls wait
//! tool = "list_events"                           # for an OK the app never gives, so its
//! approval = 1                                   # server "Needs your OK"; the other account's
//! account = "work"                               # list_events are answered as usual
//! [[google.scripts]]
//! sign_in = "grant_only"
//! scopes = ["https://www.googleapis.com/auth/gmail.readonly"]
//! ```

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use hyperme_core::config::Connectors;
use hyperme_core::connector_setup;
use hyperme_core::registry::{Auth, Registry, Transport};
use hyperme_core::secrets::SecretStore;
use hyperme_standin::google::Seed;
use hyperme_standin::{Account, Failure, Script, StandIn};
use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

/// The preset the stand-in plays.
pub const GOOGLE: &str = "google";
/// The record's file in the scenario's data folder (R-5, R-15).
pub const RECORD: &str = "google-calls.jsonl";
/// The invented OAuth client put in the in-memory keychain (R-13).
pub const CLIENT_ID: &str = "standin-client.apps.example.com";
const CLIENT_SECRET: &str = "standin-client-secret";

/// A scenario's `[google]` (spec 975, 7.2).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Google {
    /// The seed's TOML file: an absolute path, as the scenario's folders are.
    pub seed: PathBuf,
    pub accounts: Vec<GoogleAccount>,
    #[serde(default)]
    pub scripts: Vec<GoogleScript>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoogleAccount {
    pub label: String,
    /// The setup sheet's switches: `gmail`, `gmail.drafts`, `calendar`.
    pub features: Vec<String>,
    /// Starts signed in: its refresh token is in the keychain at start.
    #[serde(default = "yes")]
    pub signed_in: bool,
    /// Its own seed, an absolute path too; left out, the scenario's (spec 922 AC-21).
    #[serde(default)]
    pub seed: Option<PathBuf>,
}

fn yes() -> bool {
    true
}

/// One script (R-8, R-9): on a tool, a delay, a failure or an approval; or `grant_only` on the
/// sign-in.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoogleScript {
    #[serde(default)]
    pub tool: Option<String>,
    #[serde(default)]
    pub delay_ms: Option<u64>,
    /// The next N calls fail, with `fail_with` (`http_503`, the default, or `tool_error`).
    #[serde(default)]
    pub fail: Option<usize>,
    #[serde(default)]
    pub fail_with: Option<String>,
    /// Gmail's approval form on the next N calls.
    #[serde(default)]
    pub approval: Option<usize>,
    /// Spec 1049 AC-7: the approval asks only this account's calls (its label).
    #[serde(default)]
    pub account: Option<String>,
    /// `grant_only`: a sign-in is granted only `scopes`.
    #[serde(default)]
    pub sign_in: Option<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
}

/// Where the stand-in answers for one run: the five addresses the preset's are moved to (R-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addresses {
    pub gmail: String,
    pub calendar: String,
    pub auth: String,
    pub token: String,
    pub revoke: String,
}

/// The running stand-in of this process, and its addresses (R-15: fresh at each start).
static RUNNING: Mutex<Option<(StandIn, Addresses)>> = Mutex::new(None);

/// This run's addresses, once [`start`] ran.
pub fn addresses() -> Option<Addresses> {
    #[cfg(test)]
    if let Some(forced) = forced::get() {
        return Some(forced);
    }
    RUNNING
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
        .map(|(_, a)| a.clone())
}

/// The seed's file of `account`.
fn seed_of<'a>(google: &'a Google, account: &'a GoogleAccount) -> &'a Path {
    account.seed.as_deref().unwrap_or(&google.seed)
}

/// Reads a seed file: invented data in the repository (R-19).
pub fn seed(file: &Path) -> Result<Seed, String> {
    if !file.is_absolute() {
        return Err(format!(
            "google.seed must be an absolute path: {}",
            file.display()
        ));
    }
    let text = std::fs::read_to_string(file)
        .map_err(|e| format!("cannot read the seed {}: {e}", file.display()))?;
    toml::from_str(&text).map_err(|e| format!("the seed {}: {e}", file.display()))
}

/// Issue #1072: `seed` with every date moved by the same whole number of days, so that its newest
/// inbox message falls in the day before `now`. The seed's file keeps fixed dates for the record;
/// the run sees them as recent, inside the mail cache's 14 days and the 7 days of the answer
/// window on any day it runs. Whole days keep each time of day and the spacing between dates.
pub fn dated_to(mut seed: Seed, now: OffsetDateTime) -> Result<Seed, String> {
    const DAY_MS: i64 = 86_400_000;
    let newest = seed
        .threads
        .iter()
        .filter(|t| !t.trashed)
        .flat_map(|t| &t.messages)
        .filter(|m| m.labels.iter().any(|l| l == "INBOX"))
        .filter_map(|m| m.internal_date)
        .max();
    let Some(newest) = newest else {
        return Ok(seed);
    };
    let now_ms = i64::try_from(now.unix_timestamp_nanos() / 1_000_000)
        .map_err(|_| format!("the clock is out of range: {now}"))?;
    let days = (now_ms - newest).div_euclid(DAY_MS);
    for message in seed.threads.iter_mut().flat_map(|t| &mut t.messages) {
        if let Some(at) = &mut message.internal_date {
            *at += days * DAY_MS;
        }
    }
    let moved = |text: &str| {
        // An all-day event's bare date moves by the same days, and stays one (issue #1378).
        if let Ok(day) = OffsetDateTime::parse(&format!("{text}T00:00:00Z"), &Rfc3339) {
            return Ok((day + time::Duration::days(days)).date().to_string());
        }
        let at = OffsetDateTime::parse(text, &Rfc3339)
            .map_err(|e| format!("the seed's event time {text}: {e}"))?;
        (at + time::Duration::days(days))
            .format(&Rfc3339)
            .map_err(|e| format!("the seed's event time {text}: {e}"))
    };
    for event in &mut seed.events {
        event.start = moved(&event.start)?;
        event.end = moved(&event.end)?;
    }
    Ok(seed)
}

/// Spec 1049 AC-7: each seed event marked `later_today` placed later on the run's own local day
/// (`offset` the local offset at `now`), so a seed whose dates [`dated_to`] moved to the past
/// still has an event to come, with a meeting link the panel's Join opens. It starts an hour after
/// `now`, or halfway to local midnight when that is sooner, and keeps its length, cut to end a
/// minute before midnight. The other events are left as they are.
pub fn later_today(
    mut seed: Seed,
    now: OffsetDateTime,
    offset: time::UtcOffset,
) -> Result<Seed, String> {
    let local = now.to_offset(offset);
    let midnight = local
        .date()
        .next_day()
        .ok_or("the clock is out of range")?
        .midnight()
        .assume_offset(offset);
    // Whole seconds, as Google writes its times.
    let start = (local + (time::Duration::HOUR).min((midnight - local) / 2))
        .replace_nanosecond(0)
        .map_err(|e| e.to_string())?;
    for event in seed.events.iter_mut().filter(|e| e.later_today) {
        let at = |text: &str| {
            OffsetDateTime::parse(text, &Rfc3339)
                .map_err(|e| format!("the seed's event time {text}: {e}"))
        };
        let length = at(&event.end)? - at(&event.start)?;
        let end = (start + length).min(midnight - time::Duration::MINUTE);
        let text = |at: OffsetDateTime| {
            at.format(&Rfc3339)
                .map_err(|e| format!("the event time {at}: {e}"))
        };
        event.start = text(start)?;
        event.end = text(end)?;
    }
    Ok(seed)
}

/// Spec 1049 AC-8: a new reply on `thread`, dated now, in every scenario account's seed that
/// holds it, as mail that came while the app runs; the app sees it at its next pull. Returns how
/// many seeds took it (none without a stand-in).
pub fn add_reply(thread: &str) -> usize {
    let running = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    let at_ms = i64::try_from(OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000)
        .unwrap_or_default();
    running
        .as_ref()
        .map_or(0, |(standin, _)| standin.add_reply(thread, at_ms))
}

/// Spec 1291 AC-27: the event `id` moved to `start` (seconds since 1970), half an hour long,
/// in every scenario account's seed that holds it; the app sees it at its next sync. Returns how
/// many seeds took it (none without a stand-in, or for a time out of range).
pub fn move_event(id: &str, start: i64) -> usize {
    let text = |at: i64| {
        let at = OffsetDateTime::from_unix_timestamp(at).ok()?;
        at.format(&Rfc3339).ok()
    };
    let (Some(from), Some(to)) = (text(start), text(start.saturating_add(1800))) else {
        return 0;
    };
    let running = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    running
        .as_ref()
        .map_or(0, |(standin, _)| standin.move_event(id, &from, &to))
}

/// Spec 922 AC-18: the calendar's searches (the reads with words; a sync has none) wait for
/// [`release_searches`]. False without a stand-in.
pub fn hold_searches() -> bool {
    let running = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    running.as_ref().is_some_and(|(standin, _)| {
        standin.add_script(Script::Hold {
            tool: "list_events".to_owned(),
            holding: "fullText".to_owned(),
        });
        true
    })
}

/// Lets go of what [`hold_searches`] holds.
pub fn release_searches() {
    let running = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((standin, _)) = running.as_ref() {
        standin.release();
    }
}

/// The bearer token the stand-in knows the account `label` by; the keychain holds only its
/// refresh token ([`StandIn::refresh_token`]), which refreshes to this one.
fn access_token(label: &str) -> String {
    format!("standin-access-{label}")
}

/// Starts the stand-in for `google` on fresh ports, its record in `data_dir` (appended to after a
/// start line on a restart), with the scenario's scripts; keeps it and its addresses for
/// [`addresses`]. An error refuses the scenario (R-11).
pub fn start(google: &Google, data_dir: &Path) -> Result<Addresses, String> {
    use hyperme_core::schedule::Zone;
    let now = OffsetDateTime::now_utc();
    let offset = hyperme_platform::presence::MacClock.offset_at(now.to_utc());
    let accounts = google
        .accounts
        .iter()
        .map(|a| {
            let seed = seed(seed_of(google, a))?;
            Ok(Account {
                label: a.label.clone(),
                token: access_token(&a.label),
                seed: later_today(dated_to(seed, now)?, now, offset)?,
            })
        })
        .collect::<Result<_, String>>()?;
    let record = data_dir.join(RECORD);
    let standin = tauri::async_runtime::block_on(StandIn::try_google(accounts, Some(record)))
        .map_err(|e| format!("the stand-in Google connector cannot start: {e}"))?;
    for script in &google.scripts {
        apply(&standin, script)?;
    }
    let oauth = standin
        .oauth()
        .ok_or("the stand-in has no OAuth end points")?;
    let addresses = Addresses {
        gmail: standin.gmail_url(),
        calendar: standin.calendar_url(),
        auth: oauth.auth_url(),
        token: oauth.token_url(),
        revoke: oauth.revoke_url(),
    };
    *RUNNING.lock().unwrap_or_else(|p| p.into_inner()) = Some((standin, addresses.clone()));
    Ok(addresses)
}

/// How many drafts each of `labels`' seeds holds now in the running stand-in, for the rig's
/// `GET /rig/drafts` (spec 975 AC-28, AC-29): a saved draft is one more.
pub fn drafts(labels: &[&str]) -> serde_json::Value {
    let running = RUNNING.lock().unwrap_or_else(|p| p.into_inner());
    match running.as_ref() {
        Some((standin, _)) => drafts_of(standin, labels),
        None => serde_json::json!({}),
    }
}

/// [`drafts`] of one stand-in.
fn drafts_of(standin: &StandIn, labels: &[&str]) -> serde_json::Value {
    let counts = labels
        .iter()
        .filter_map(|label| {
            let seed = standin.seed(label)?;
            Some(((*label).to_owned(), seed.drafts.len().into()))
        })
        .collect();
    serde_json::Value::Object(counts)
}

fn apply(standin: &StandIn, script: &GoogleScript) -> Result<(), String> {
    let wrong = || {
        format!("a google script that is none of delay_ms, fail, approval or sign_in: {script:?}")
    };
    if script.sign_in.as_deref() == Some("grant_only") {
        let scopes: Vec<&str> = script.scopes.iter().map(String::as_str).collect();
        standin.grant_only(&scopes);
        return Ok(());
    }
    let tool = script.tool.clone().ok_or_else(wrong)?;
    if let Some(ms) = script.delay_ms {
        standin.add_script(Script::Delay {
            tool,
            delay: Duration::from_millis(ms),
        });
    } else if let Some(count) = script.fail {
        let how = match script.fail_with.as_deref() {
            None | Some("http_503") => Failure::Http503,
            Some("tool_error") => Failure::ToolError,
            Some(other) => return Err(format!("fail_with is http_503 or tool_error, not {other}")),
        };
        standin.add_script(Script::Fail { tool, count, how });
    } else if let Some(count) = script.approval {
        standin.add_script(match script.account.clone() {
            Some(account) => Script::ApprovalFor {
                tool,
                account,
                count,
            },
            None => Script::Approval { tool, count },
        });
    } else {
        return Err(wrong());
    }
    Ok(())
}

/// The scenario's first `config.toml` with its Google accounts added, as the setup sheet adds
/// them: the features asked, with the implied ones, and the scopes those need as granted (R-11).
pub fn with_accounts(text: &str, google: &Google) -> Result<String, String> {
    let registry = Registry::load(None, &[]).map_err(|e| e.to_string())?;
    let preset = registry.get(GOOGLE).ok_or("no Google preset is built in")?;
    let config = hyperme_core::config::Config::parse(text, Path::new("config.toml"))
        .map_err(|e| e.to_string())?;
    let mut connectors: Connectors = config.connectors.clone();
    for account in &google.accounts {
        let features = connector_setup::sign_in_features(preset, &account.features);
        let granted = connector_setup::consent_scopes(preset, &features)?;
        connector_setup::add_account(
            &mut connectors,
            GOOGLE,
            &account.label,
            &features,
            Some(&granted),
        )?;
    }
    hyperme_core::connector_settings::write_connectors(text, &connectors).map_err(|e| e.to_string())
}

/// What each start of a scenario with `[google]` does, before the connector layer starts: the
/// stand-in on fresh ports, and the in-memory keychain filled (R-13, R-15). A restart runs it
/// again; the config, written at the first start only, is kept.
pub fn begin(google: &Google, data_dir: &Path) -> Result<(), String> {
    start(google, data_dir)?;
    seal(
        google,
        &hyperme_platform::keychain::KeychainStore::in_memory(
            crate::connectors::TEST_COPY_KEYCHAIN_SERVICE,
        ),
    )
}

/// Puts the invented client and each signed-in account's refresh token into `store`, the
/// scenario's in-memory keychain (R-13).
pub fn seal(google: &Google, store: &dyn SecretStore) -> Result<(), String> {
    hyperme_providers::setup::save_client(
        store,
        GOOGLE,
        &hyperme_providers::setup::ClientCredentials {
            client_id: CLIENT_ID.to_owned(),
            client_secret: Some(CLIENT_SECRET.to_owned()),
        },
    )
    .map_err(|e| e.to_string())?;
    for account in google.accounts.iter().filter(|a| a.signed_in) {
        store
            .set(
                &format!("{GOOGLE}:{}", account.label),
                &StandIn::refresh_token(&account.label),
            )
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Moves the Google preset's five addresses to `to`, and nothing else (R-12).
pub fn rehome(registry: &mut Registry, to: &Addresses) -> Result<(), String> {
    let google = registry.get_mut(GOOGLE).ok_or("no Google preset loaded")?;
    let Auth::OAuth(endpoints) = &mut google.auth else {
        return Err("the Google preset is not OAuth".to_owned());
    };
    endpoints.auth_url = to.auth.clone();
    endpoints.token_url = to.token.clone();
    endpoints.revoke_url = Some(to.revoke.clone());
    for server in &mut google.servers {
        server.transport = Transport::Http(match server.id.as_str() {
            "gmail" => to.gmail.clone(),
            "calendar" => to.calendar.clone(),
            other => {
                return Err(format!(
                    "the Google preset has a server the stand-in does not play: {other}"
                ));
            }
        });
    }
    Ok(())
}

/// Under a scenario with `[google]`, moves the loaded registry's Google preset to this run's
/// stand-in; without its addresses, refuses, so no registry is built with Google's real ones
/// (R-11, R-12). Elsewhere it changes nothing.
pub fn rehome_for_scenario(registry: &mut Registry) -> Result<(), String> {
    let google = super::scenario().is_some_and(|s| s.google.is_some());
    rehome_if(registry, google, addresses())
}

/// [`rehome_for_scenario`] with what it reads given: under `[google]` with no addresses, an
/// error; without `[google]`, nothing.
fn rehome_if(registry: &mut Registry, google: bool, to: Option<Addresses>) -> Result<(), String> {
    if !google {
        return Ok(());
    }
    let to = to.ok_or(
        "the stand-in Google connector is not running, so the registry is not built: \
         under a rig scenario Google's real addresses are never used",
    )?;
    rehome(registry, &to)
}

#[cfg(test)]
pub(super) mod tests;

/// For tests: this thread's addresses, as [`super::forced`] does for the scenario.
#[cfg(test)]
pub mod forced {
    use super::Addresses;
    use std::cell::RefCell;

    thread_local! {
        static FORCED: RefCell<Option<Addresses>> = const { RefCell::new(None) };
    }

    pub(super) fn get() -> Option<Addresses> {
        FORCED.with(|f| f.borrow().clone())
    }

    /// Until the guard drops, [`super::addresses`] on this thread answers `to`.
    #[must_use]
    pub fn addresses(to: Addresses) -> Guard {
        FORCED.with(|f| *f.borrow_mut() = Some(to));
        Guard
    }

    pub struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            FORCED.with(|f| *f.borrow_mut() = None);
        }
    }
}
