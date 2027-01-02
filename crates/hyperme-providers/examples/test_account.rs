//! The test-account fixtures (T-3, pull request 1, of docs/plans/2026-12-10-test-system.md;
//! issue #856): puts a known set of invented mails and events into the project's **test** Google
//! account, and takes them out again, so hands-on steps and live checks have something to work
//! on without anyone sending mail by hand.
//!
//! ```text
//! cargo run -p hyperme-providers --example test_account -- sign-in <client.json>
//! cargo run -p hyperme-providers --example test_account -- seed [--dry-run]
//! cargo run -p hyperme-providers --example test_account -- clean [--dry-run]
//! cargo run -p hyperme-providers --example test_account -- check google:<label> [--record <dir>]
//! ```
//!
//! Every subcommand needs `HYPERME_TEST_ACCOUNT` (the test account's address) and
//! `HYPERME_OWNER_ACCOUNTS` (a comma-separated list of the owner's own addresses), and refuses
//! when either is unset or empty, when the test account is in the owner list, and when the
//! signed-in account is not the test account; the account is checked before any write.
//!
//! - `sign-in <client.json>` takes the Desktop OAuth client file of the seeder's own Google Cloud
//!   project, opens Google's consent page in the browser for the test account, checks the
//!   account, and only then keeps the client and the refresh token in this tool's own Keychain
//!   service, [`SERVICE`]. It never reads or writes the app's services (`ai.hyperme.connector`,
//!   `ai.hyperme.connector.dev`), the app's preset or its scope check.
//! - `seed` adds each mail of `tests/fixtures/test-account.json` with Gmail's
//!   `users.messages.insert`, which places a message in this one mailbox and "does not send a
//!   message" ([reference](https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages/insert)),
//!   unread, in the inbox and the Primary tab, with the label [`MARK`]; and each event with
//!   Calendar's `events.insert` on the test account's own calendar, no attendees,
//!   `sendUpdates=none`, with the private extended property [`MARK`]. It refuses while marked
//!   items are already there (run `clean` first), so the set stays known.
//! - `clean` moves to the trash only mail that carries the label (Gmail empties the trash after
//!   30 days) and deletes only events that carry the property, reading each item's own mark
//!   again before it acts. It never deletes mail for good and never revokes a grant.
//! - `--dry-run` checks the account and prints what would be done; it writes nothing.
//! - `check google:<label>` (T-3 pull request 2, issue #884) runs the app's own connector path
//!   on the test account with the dev copy's grant: the Google preset, `setup::account_auth`,
//!   one `RemoteServer` per server and an `McpCaller` allowed one tool at a time, as the app
//!   builds them. It runs the mail pull (`sync::pull_mail`, not mirrored into tasks; it must
//!   list the seeded mail, so run `seed` first), the agent's two reads of mail
//!   (`sync::look_for_mail` over all the mail and `sync::read_messages`), each with the time it
//!   took, and the calendar pull (`sync::fetch_range`),
//!   makes a draft with `create_draft` (the app's own arguments, to the test account itself)
//!   and an event with `create_event` (no guests, `notificationLevel: NONE`), finds the draft by
//!   its exact title with the seeder's grant (Google's mail search leaves drafts out, so that search
//!   must only answer in its usual form) and the event through the calendar pull and the agent's search
//!   by words (`sync::search_events`, in both orders), and compares every
//!   answer's shape with `tests/fixtures/live-shapes/`. The app never deletes, so the draft and
//!   the event are removed with **the seeder's own grant** (`gmail.modify`, `calendar.events`),
//!   only after the seeder's account check and after it reads the item again: its subject or
//!   summary must be exactly [`check_title`]. When an item it made could not be found again or
//!   removed, it says "an item may be left in the test account" and fails. Exit codes: 0
//!   passed, 1 a step failed, 2 usage, 3 not run (refused before the first step). The dev
//!   copy's grant is read from its Keychain
//!   service, [`DEV_SERVICE`], through a read-only store: a refreshed token stays in memory,
//!   nothing is written to or deleted from that service, and the installed app's service is
//!   never opened. Both accounts are checked before the first MCP call. GitHub and Linear are
//!   listed and reported "not set up" until their test accounts exist. `--record <dir>`
//!   writes the live shapes and their differences there, for a pull request.
//!
//! Scopes: `gmail.modify` (insert, labels, list, trash; it "does not allow immediate, permanent
//! deletion", [scopes](https://developers.google.com/workspace/gmail/api/auth/scopes)) and
//! `calendar.events`. No call sends mail: the tool has no code for any send endpoint.
//!
//! Output is counts, yes or no, and the key names and types of an answer that differs: never an id, a
//! subject, a sender or a token.

#[path = "support/shapes.rs"]
mod shapes;

#[path = "support/keychain.rs"]
mod keychain;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE;
use hyperme_core::registry::{Auth, Connector, Pull, Registry, Transport};
use hyperme_core::schedule::Zone;
use hyperme_core::secrets::{SecretError, SecretStore};
use hyperme_core::sync::{self, MailStore, MemoryMail, SyncError, ToolCaller};
use hyperme_core::tasks::{
    Finish, NewTask, RevertStep, Task, TaskError, TaskId, TaskStore, TaskUpdate,
};
use hyperme_providers::mcp::{AccountAuth, McpCaller, RemoteServer};
use hyperme_providers::oauth::{
    Browser, DEFAULT_LISTEN_TIMEOUT, OAuthClient, OAuthConfig, OAuthError, SystemBrowser,
};
use keychain::Keychain;
use reqwest::{Method, Url};
use serde_json::{Map, Value, json};
use time::{Date, Duration, UtcDateTime, UtcOffset};

/// This tool's own Keychain service; the only one it opens.
const SERVICE: &str = "ai.hyperme.test-seeder";
/// The dev copy's connector service, read-only and by `check` only. Never the installed app's
/// `ai.hyperme.connector`.
const DEV_SERVICE: &str = "ai.hyperme.connector.dev";
/// The one item that holds all of a connector service's keys (hyperme-platform's keychain.rs).
const SHARED_ITEM: &str = "HyperMe keys";
const TOKEN_ITEM: &str = "google:test-seeder";
const CLIENT_ITEM: &str = "google-client";
/// The label on every mail and the private extended property on every event this tool makes.
const MARK: &str = "hyperme-test";
const MARK_VALUE: &str = "1";
const SCOPES: [&str; 2] = [
    "https://www.googleapis.com/auth/gmail.modify",
    "https://www.googleapis.com/auth/calendar.events",
];
const FIXTURES: &str = include_str!("../tests/fixtures/test-account.json");
/// A sign-in to another account is refused and nothing is kept, but Google has recorded the
/// grant on that account; it is never revoked from here (the mail theme's rule).
const WRONG_ACCOUNT_AT_SIGN_IN: &str = "the signed-in account is not HYPERME_TEST_ACCOUNT; \
     nothing was kept. Remove \"HyperMe test seeder\" from that account at \
     myaccount.google.com/permissions";
/// No list is read past this many pages.
const MAX_PAGES: usize = 100;

/// Where the tool talks to: Google's, or a test's fakes.
struct Endpoints {
    auth_url: String,
    token_url: String,
    /// Gmail's `users/me`.
    gmail: String,
    /// Calendar's `calendars/primary/events`.
    calendar: String,
    /// For `check`, the dev copy's OAuth endpoints (auth, token); `None` keeps the preset's.
    dev_oauth: Option<(String, String)>,
    /// For `check`, MCP server addresses by server id; a server not named keeps the preset's.
    mcp: Vec<(String, String)>,
}

impl Endpoints {
    fn google() -> Self {
        Endpoints {
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".to_owned(),
            token_url: "https://oauth2.googleapis.com/token".to_owned(),
            gmail: "https://gmail.googleapis.com/gmail/v1/users/me".to_owned(),
            calendar: "https://www.googleapis.com/calendar/v3/calendars/primary/events".to_owned(),
            dev_oauth: None,
            mcp: Vec::new(),
        }
    }
}

/// Why the tool stopped. Fixed words and numbers only, so no content can reach the output.
#[derive(Debug, PartialEq, Eq)]
enum Failure {
    Refused(&'static str),
    Fixtures(&'static str, usize),
    Http(&'static str, u16),
    Network(&'static str),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Refused(why) => write!(f, "refused: {why}"),
            Failure::Fixtures(why, n) => write!(f, "fixture file, item {n}: {why}"),
            Failure::Http(step, status) => write!(f, "{step}: Google answered {status}"),
            Failure::Network(step) => write!(f, "{step}: no answer from Google"),
        }
    }
}

impl From<SecretError> for Failure {
    fn from(_: SecretError) -> Self {
        Failure::Refused("the keychain could not be read or written")
    }
}

fn oauth_failure(error: OAuthError) -> Failure {
    match error {
        OAuthError::NotSignedIn => Failure::Refused("not signed in: run sign-in first"),
        OAuthError::SignInAgain => {
            Failure::Refused("Google refused the sign-in: run sign-in again")
        }
        OAuthError::Timeout => Failure::Refused("the browser did not come back in time"),
        _ => Failure::Network("sign-in"),
    }
}

/// What the tool prints: fixed labels with a number or a yes or no, and the key names and types of
/// `check`'s differences.
#[derive(Debug, Default)]
struct Out(Vec<String>);

impl Out {
    fn count(&mut self, what: &'static str, n: usize) {
        self.0.push(format!("{what}: {n}"));
    }

    fn yes_no(&mut self, what: &'static str, value: bool) {
        self.0
            .push(format!("{what}: {}", if value { "yes" } else { "no" }));
    }

    fn line(&mut self, what: &'static str) {
        self.0.push(what.to_owned());
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Cmd {
    SignIn {
        client_file: String,
    },
    Seed {
        dry_run: bool,
    },
    Clean {
        dry_run: bool,
    },
    Check {
        account: String,
        record: Option<String>,
    },
}

/// `check`'s exit code when it stopped before its first step (a refused account, no grant),
/// apart from 1, a check that ran and failed.
const NOT_RUN: i32 = 3;

const USAGE: &str = "usage: test_account sign-in <client.json> | seed [--dry-run] | \
     clean [--dry-run] | check google:<label> [--record <dir>]";

fn parse_args(args: &[String]) -> Result<Cmd, &'static str> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["sign-in", file] => Ok(Cmd::SignIn {
            client_file: (*file).to_owned(),
        }),
        ["seed"] => Ok(Cmd::Seed { dry_run: false }),
        ["seed", "--dry-run"] => Ok(Cmd::Seed { dry_run: true }),
        ["clean"] => Ok(Cmd::Clean { dry_run: false }),
        ["clean", "--dry-run"] => Ok(Cmd::Clean { dry_run: true }),
        ["check", account] if account.starts_with("google:") => Ok(Cmd::Check {
            account: (*account).to_owned(),
            record: None,
        }),
        ["check", account, "--record", dir] if account.starts_with("google:") => Ok(Cmd::Check {
            account: (*account).to_owned(),
            record: Some((*dir).to_owned()),
        }),
        _ => Err(USAGE),
    }
}

/// The Keychain service a subcommand may open: this tool's own, for each of them.
fn service_for(cmd: &Cmd) -> &'static str {
    match cmd {
        Cmd::SignIn { .. } | Cmd::Seed { .. } | Cmd::Clean { .. } | Cmd::Check { .. } => SERVICE,
    }
}

/// Opens the Keychain under `service`, which must be this tool's own: the app's services
/// (`ai.hyperme.connector`, `ai.hyperme.connector.dev`) and any other are refused.
fn open_store(service: &'static str, program: &'static str) -> Result<Keychain, Failure> {
    if service != SERVICE {
        return Err(Failure::Refused("not this tool's keychain service"));
    }
    Ok(Keychain::new(service, program))
}

/// The Keychain store a subcommand gets: the one place a store is built, called only from
/// [`cli`], so a test can hold each subcommand to this tool's own service.
fn store_for(cmd: &Cmd, program: &'static str) -> Result<Keychain, Failure> {
    open_store(service_for(cmd), program)
}

/// The dev copy's connector keys, for `check` only, read-only: its service is
/// [`DEV_SERVICE`], called only from [`cli`].
fn dev_store_for(cmd: &Cmd, program: &'static str) -> Option<DevStore> {
    matches!(cmd, Cmd::Check { .. }).then(|| DevStore {
        keychain: Keychain::new(DEV_SERVICE, program),
        keys: OnceLock::new(),
        kept: Mutex::default(),
    })
}

/// The dev copy's connector keys as a [`SecretStore`] that never writes: reads come from the
/// service's shared item (or an older item of the key's own), and a write or delete, such as
/// a rotated refresh token, stays in this process.
struct DevStore {
    keychain: Keychain,
    keys: OnceLock<Map<String, Value>>,
    kept: Mutex<BTreeMap<String, Option<String>>>,
}

impl DevStore {
    fn shared(&self) -> Result<&Map<String, Value>, SecretError> {
        if let Some(keys) = self.keys.get() {
            return Ok(keys);
        }
        let keys = match self.keychain.get(SHARED_ITEM)? {
            Some(raw) => serde_json::from_str(&raw)
                .map_err(|_| SecretError("the dev copy's keys are not readable".to_owned()))?,
            None => Map::new(),
        };
        Ok(self.keys.get_or_init(|| keys))
    }
}

impl SecretStore for DevStore {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        if let Some(kept) = self
            .kept
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(account)
        {
            return Ok(kept.clone());
        }
        if let Some(value) = self.shared()?.get(account).and_then(Value::as_str) {
            return Ok(Some(value.to_owned()));
        }
        self.keychain.get(account)
    }

    fn set(&self, account: &str, value: &str) -> Result<(), SecretError> {
        let mut kept = self.kept.lock().unwrap_or_else(|p| p.into_inner());
        kept.insert(account.to_owned(), Some(value.to_owned()));
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        let mut kept = self.kept.lock().unwrap_or_else(|p| p.into_inner());
        kept.insert(account.to_owned(), None);
        Ok(())
    }
}

/// The two addresses the tool is run with.
struct Env {
    test_account: Option<String>,
    owner_accounts: Option<String>,
    /// The GitHub and Linear test accounts, for `check`'s list; unset until they exist.
    github_account: Option<String>,
    linear_account: Option<String>,
}

impl Env {
    fn from_process() -> Self {
        Env {
            test_account: std::env::var("HYPERME_TEST_ACCOUNT").ok(),
            owner_accounts: std::env::var("HYPERME_OWNER_ACCOUNTS").ok(),
            github_account: std::env::var("HYPERME_TEST_GITHUB_ACCOUNT").ok(),
            linear_account: std::env::var("HYPERME_TEST_LINEAR_ACCOUNT").ok(),
        }
    }
}

fn norm(address: &str) -> String {
    address.trim().to_lowercase()
}

/// The one account the tool may act on.
#[derive(Debug)]
struct Guard {
    test_account: String,
}

impl Guard {
    fn new(env: &Env) -> Result<Self, Failure> {
        let test_account = env.test_account.as_deref().map(norm).unwrap_or_default();
        if test_account.is_empty() {
            return Err(Failure::Refused("HYPERME_TEST_ACCOUNT is not set"));
        }
        let owners: Vec<String> = env
            .owner_accounts
            .as_deref()
            .unwrap_or_default()
            .split(',')
            .map(norm)
            .filter(|a| !a.is_empty())
            .collect();
        if owners.is_empty() {
            return Err(Failure::Refused(
                "HYPERME_OWNER_ACCOUNTS is not set or empty",
            ));
        }
        if owners.contains(&test_account) {
            return Err(Failure::Refused(
                "HYPERME_TEST_ACCOUNT is one of HYPERME_OWNER_ACCOUNTS",
            ));
        }
        Ok(Guard { test_account })
    }

    /// The signed-in address must be the test account.
    fn admit(&self, signed_in: &str) -> Result<(), Failure> {
        if norm(signed_in) != self.test_account {
            return Err(Failure::Refused(
                "the signed-in account is not HYPERME_TEST_ACCOUNT",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MailFixture {
    from_name: String,
    from_address: String,
    subject: String,
    body: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EventFixture {
    summary: String,
    /// Days from today (UTC).
    day: i64,
    hour: u8,
    minute: u8,
    minutes: i64,
}

#[derive(Debug, PartialEq, Eq)]
struct Fixtures {
    mails: Vec<MailFixture>,
    events: Vec<EventFixture>,
}

const MAIL_KEYS: [&str; 6] = [
    "id",
    "from_name",
    "from_address",
    "subject",
    "body",
    "used_by",
];
const EVENT_KEYS: [&str; 6] = ["id", "summary", "day", "time_utc", "minutes", "used_by"];

fn only_keys(item: &Map<String, Value>, allowed: &[&str], n: usize) -> Result<(), Failure> {
    match item.keys().any(|k| !allowed.contains(&k.as_str())) {
        true => Err(Failure::Fixtures("a key the seeder does not know", n)),
        false => Ok(()),
    }
}

/// A header value: printable ASCII, no line break, not empty.
fn header_text(item: &Map<String, Value>, key: &str, n: usize) -> Result<String, Failure> {
    let value = item.get(key).and_then(Value::as_str).unwrap_or_default();
    if value.is_empty() || !value.chars().all(|c| c.is_ascii() && !c.is_ascii_control()) {
        return Err(Failure::Fixtures("an empty or unsafe text", n));
    }
    Ok(value.to_owned())
}

/// A sender's display name: letters, digits, spaces and `.'-` only, so it cannot add an
/// address of its own to the `From` header.
fn display_name(item: &Map<String, Value>, n: usize) -> Result<String, Failure> {
    let name = header_text(item, "from_name", n)?;
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || " .'-".contains(c))
    {
        return Err(Failure::Fixtures("a sender name with an address in it", n));
    }
    Ok(name)
}

fn parse_fixtures(json: &str) -> Result<Fixtures, Failure> {
    let root: Value = serde_json::from_str(json).map_err(|_| Failure::Fixtures("not JSON", 0))?;
    let list = |key: &str| -> Vec<Map<String, Value>> {
        root.get(key)
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|v| v.as_object().cloned()).collect())
            .unwrap_or_default()
    };
    let mut mails = Vec::new();
    for (i, item) in list("mails").iter().enumerate() {
        let n = i + 1;
        only_keys(item, &MAIL_KEYS, n)?;
        let from_address = header_text(item, "from_address", n)?;
        let local = from_address
            .strip_suffix("@example.com")
            .unwrap_or_default();
        if local.is_empty() || !local.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') {
            return Err(Failure::Fixtures("a sender outside example.com", n));
        }
        mails.push(MailFixture {
            from_name: display_name(item, n)?,
            from_address,
            subject: header_text(item, "subject", n)?,
            body: header_text(item, "body", n)?,
        });
    }
    let mut events = Vec::new();
    for (i, item) in list("events").iter().enumerate() {
        let n = i + 1;
        only_keys(item, &EVENT_KEYS, n)?;
        let day = item.get("day").and_then(Value::as_i64).unwrap_or(-1);
        let minutes = item.get("minutes").and_then(Value::as_i64).unwrap_or(0);
        let time = item
            .get("time_utc")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let (hour, minute) = time
            .split_once(':')
            .and_then(|(h, m)| Some((h.parse::<u8>().ok()?, m.parse::<u8>().ok()?)))
            .filter(|(h, m)| *h < 24 && *m < 60)
            .ok_or(Failure::Fixtures("a time that is not HH:MM", n))?;
        if !(0..=14).contains(&day) || !(1..=480).contains(&minutes) {
            return Err(Failure::Fixtures("a day or length out of range", n));
        }
        events.push(EventFixture {
            summary: header_text(item, "summary", n)?,
            day,
            hour,
            minute,
            minutes,
        });
    }
    Ok(Fixtures { mails, events })
}

/// RFC 2822 date of `now`, as a mail's `Date` header.
fn mail_date(now: UtcDateTime) -> String {
    let day = now.weekday().to_string();
    let month = now.month().to_string();
    format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} +0000",
        &day[..3],
        now.day(),
        &month[..3],
        now.year(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

/// The RFC 2822 message of one fixture, to `to`.
fn raw_mail(mail: &MailFixture, to: &str, now: UtcDateTime, n: usize) -> String {
    format!(
        "From: {} <{}>\r\nTo: {to}\r\nSubject: {}\r\nDate: {}\r\n\
         Message-ID: <fixture-{n}-{}@hyperme-test.example.com>\r\nX-HyperMe-Test: {MARK_VALUE}\r\n\
         MIME-Version: 1.0\r\nContent-Type: text/plain; charset=UTF-8\r\n\r\n{}\r\n",
        mail.from_name,
        mail.from_address,
        mail.subject,
        mail_date(now),
        now.unix_timestamp(),
        mail.body
    )
}

fn rfc3339(date: Date, hour: u8, minute: u8) -> String {
    format!(
        "{:04}-{:02}-{:02}T{hour:02}:{minute:02}:00Z",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

/// The `events.insert` body of one fixture: no attendees, marked.
fn event_body(event: &EventFixture, today: Date) -> Value {
    let date = today.saturating_add(Duration::days(event.day));
    let start = i64::from(event.hour) * 60 + i64::from(event.minute);
    let end = start + event.minutes;
    let end_date = date.saturating_add(Duration::days(end / (24 * 60)));
    let end_minute = end % (24 * 60);
    json!({
        "summary": event.summary,
        "description": "An invented event of HyperMe's test fixtures.",
        "start": { "dateTime": rfc3339(date, event.hour, event.minute) },
        "end": { "dateTime": rfc3339(end_date, (end_minute / 60) as u8, (end_minute % 60) as u8) },
        "extendedProperties": { "private": { MARK: MARK_VALUE } },
    })
}

/// An id Google gave, used in a path: letters, digits, `_` and `-` only.
fn safe_id(id: &str) -> Option<&str> {
    (!id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
    .then_some(id)
}

/// The REST calls the tool makes, and no others.
struct Google<'a> {
    http: reqwest::Client,
    endpoints: &'a Endpoints,
    token: String,
    /// Set when a list reached [`MAX_PAGES`] and the rest was not read.
    cut_short: std::cell::Cell<bool>,
}

impl Google<'_> {
    fn url(base: &str, path: &str, query: &[(&str, &str)]) -> Result<Url, Failure> {
        let mut url = Url::parse(&format!("{base}{path}"))
            .map_err(|_| Failure::Refused("an endpoint is not a URL"))?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }

    async fn call(
        &self,
        method: Method,
        url: Url,
        body: Option<&Value>,
        step: &'static str,
    ) -> Result<Value, Failure> {
        let mut request = self.http.request(method, url).bearer_auth(&self.token);
        if let Some(body) = body {
            request = request
                .header("content-type", "application/json")
                .body(body.to_string());
        }
        let response = request.send().await.map_err(|_| Failure::Network(step))?;
        let status = response.status();
        if !status.is_success() {
            return Err(Failure::Http(step, status.as_u16()));
        }
        let bytes = response.bytes().await.map_err(|_| Failure::Network(step))?;
        Ok(serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    async fn profile(&self) -> Result<String, Failure> {
        let url = Self::url(&self.endpoints.gmail, "/profile", &[])?;
        let answer = self.call(Method::GET, url, None, "profile").await?;
        Ok(answer["emailAddress"]
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }

    async fn mark_label(&self) -> Result<Option<String>, Failure> {
        let url = Self::url(&self.endpoints.gmail, "/labels", &[])?;
        let answer = self.call(Method::GET, url, None, "list labels").await?;
        Ok(answer["labels"].as_array().and_then(|labels| {
            labels
                .iter()
                .find(|l| {
                    l["name"]
                        .as_str()
                        .is_some_and(|n| n.eq_ignore_ascii_case(MARK))
                })
                .and_then(|l| l["id"].as_str().map(str::to_owned))
        }))
    }

    async fn create_mark_label(&self) -> Result<String, Failure> {
        let url = Self::url(&self.endpoints.gmail, "/labels", &[])?;
        let body = json!({
            "name": MARK,
            "labelListVisibility": "labelShow",
            "messageListVisibility": "show",
        });
        let answer = self
            .call(Method::POST, url, Some(&body), "create label")
            .await?;
        answer["id"]
            .as_str()
            .map(str::to_owned)
            .ok_or(Failure::Http("create label", 200))
    }

    async fn insert_mail(&self, raw: &str, label: &str) -> Result<(), Failure> {
        let url = Self::url(&self.endpoints.gmail, "/messages", &[])?;
        let body = json!({
            "raw": URL_SAFE.encode(raw),
            "labelIds": ["INBOX", "UNREAD", "CATEGORY_PERSONAL", label],
        });
        self.call(Method::POST, url, Some(&body), "insert mail")
            .await
            .map(|_| ())
    }

    /// Ids of the messages Gmail lists under the label, outside the trash and spam.
    async fn listed_with_label(&self, label: &str) -> Result<Vec<String>, Failure> {
        let mut ids = Vec::new();
        let mut token = String::new();
        for page in 1..=MAX_PAGES {
            let mut query = vec![("labelIds", label), ("includeSpamTrash", "false")];
            if !token.is_empty() {
                query.push(("pageToken", &token));
            }
            let url = Self::url(&self.endpoints.gmail, "/messages", &query)?;
            let answer = self.call(Method::GET, url, None, "list mail").await?;
            ids.extend(
                answer["messages"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|m| m["id"].as_str().and_then(safe_id).map(str::to_owned)),
            );
            match answer["nextPageToken"].as_str() {
                Some(next) if !next.is_empty() => {
                    if page == MAX_PAGES {
                        self.cut_short.set(true);
                    }
                    token = next.to_owned();
                }
                _ => break,
            }
        }
        Ok(ids)
    }

    /// Whether the message itself carries the label, read again from the message.
    async fn carries_label(&self, id: &str, label: &str) -> Result<bool, Failure> {
        let url = Self::url(
            &self.endpoints.gmail,
            &format!("/messages/{id}"),
            &[("format", "minimal")],
        )?;
        let answer = self
            .call(Method::GET, url, None, "read mail labels")
            .await?;
        Ok(answer["labelIds"]
            .as_array()
            .is_some_and(|labels| labels.iter().any(|l| l == label)))
    }

    async fn trash(&self, id: &str) -> Result<(), Failure> {
        let url = Self::url(&self.endpoints.gmail, &format!("/messages/{id}/trash"), &[])?;
        self.call(Method::POST, url, None, "move mail to trash")
            .await
            .map(|_| ())
    }

    async fn insert_event(&self, body: &Value) -> Result<(), Failure> {
        let url = Self::url(&self.endpoints.calendar, "", &[("sendUpdates", "none")])?;
        self.call(Method::POST, url, Some(body), "insert event")
            .await
            .map(|_| ())
    }

    /// The events Calendar lists under the mark, each with whether it carries the mark itself.
    async fn listed_events(&self) -> Result<Vec<(String, bool)>, Failure> {
        let filter = format!("{MARK}={MARK_VALUE}");
        let mut events = Vec::new();
        let mut token = String::new();
        for page in 1..=MAX_PAGES {
            let mut query = vec![("privateExtendedProperty", filter.as_str())];
            if !token.is_empty() {
                query.push(("pageToken", &token));
            }
            let url = Self::url(&self.endpoints.calendar, "", &query)?;
            let answer = self.call(Method::GET, url, None, "list events").await?;
            for item in answer["items"].as_array().into_iter().flatten() {
                if let Some(id) = item["id"].as_str().and_then(safe_id) {
                    let marked = item["extendedProperties"]["private"][MARK] == MARK_VALUE;
                    events.push((id.to_owned(), marked));
                }
            }
            match answer["nextPageToken"].as_str() {
                Some(next) if !next.is_empty() => {
                    if page == MAX_PAGES {
                        self.cut_short.set(true);
                    }
                    token = next.to_owned();
                }
                _ => break,
            }
        }
        Ok(events)
    }

    /// The subject of the draft `id`, for `check`'s mark test.
    async fn draft_subject(&self, id: &str) -> Result<String, Failure> {
        let url = Self::url(
            &self.endpoints.gmail,
            &format!("/drafts/{id}"),
            &[("format", "metadata"), ("metadataHeaders", "Subject")],
        )?;
        let answer = self.call(Method::GET, url, None, "read draft").await?;
        let headers = answer["message"]["payload"]["headers"].as_array().cloned();
        Ok(headers
            .unwrap_or_default()
            .iter()
            .find(|h| {
                h["name"]
                    .as_str()
                    .is_some_and(|n| n.eq_ignore_ascii_case("subject"))
            })
            .and_then(|h| h["value"].as_str())
            .unwrap_or_default()
            .to_owned())
    }

    /// Deletes the draft `id`: a draft `check` made, never a message.
    async fn delete_draft(&self, id: &str) -> Result<(), Failure> {
        let url = Self::url(&self.endpoints.gmail, &format!("/drafts/{id}"), &[])?;
        self.call(Method::DELETE, url, None, "delete draft")
            .await
            .map(|_| ())
    }

    /// The summary of the event `id`, for `check`'s mark test.
    async fn event_summary(&self, id: &str) -> Result<String, Failure> {
        let url = Self::url(&self.endpoints.calendar, &format!("/{id}"), &[])?;
        let answer = self.call(Method::GET, url, None, "read event").await?;
        Ok(answer["summary"].as_str().unwrap_or_default().to_owned())
    }

    async fn delete_event(&self, id: &str) -> Result<(), Failure> {
        let url = Self::url(
            &self.endpoints.calendar,
            &format!("/{id}"),
            &[("sendUpdates", "none")],
        )?;
        self.call(Method::DELETE, url, None, "delete event")
            .await
            .map(|_| ())
    }

    /// Marked mails and marked events now in the account.
    async fn marked(&self) -> Result<(usize, usize), Failure> {
        let mut mails = 0;
        if let Some(label) = self.mark_label().await? {
            for id in self.listed_with_label(&label).await? {
                if self.carries_label(&id, &label).await? {
                    mails += 1;
                }
            }
        }
        let events = self.listed_events().await?.iter().filter(|e| e.1).count();
        Ok((mails, events))
    }
}

/// Secrets in memory, for a sign-in not yet checked; nothing reaches the Keychain from here.
#[derive(Debug, Default)]
struct Memory(Mutex<Vec<(String, String)>>);

impl SecretStore for Memory {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        let items = self.0.lock().unwrap_or_else(|p| p.into_inner());
        Ok(items
            .iter()
            .find(|(a, _)| a == account)
            .map(|(_, v)| v.clone()))
    }

    fn set(&self, account: &str, value: &str) -> Result<(), SecretError> {
        let mut items = self.0.lock().unwrap_or_else(|p| p.into_inner());
        items.retain(|(a, _)| a != account);
        items.push((account.to_owned(), value.to_owned()));
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        let mut items = self.0.lock().unwrap_or_else(|p| p.into_inner());
        items.retain(|(a, _)| a != account);
        Ok(())
    }
}

/// A Desktop OAuth client file's id and secret (`installed.client_id`, `installed.client_secret`).
fn client_from_file(json: &str) -> Result<(String, String), Failure> {
    let root: Value = serde_json::from_str(json).unwrap_or_default();
    let installed = &root["installed"];
    match (
        installed["client_id"].as_str(),
        installed["client_secret"].as_str(),
    ) {
        (Some(id), Some(secret)) if !id.is_empty() && !secret.is_empty() => {
            Ok((id.to_owned(), secret.to_owned()))
        }
        _ => Err(Failure::Refused(
            "the client file is not a Desktop OAuth client",
        )),
    }
}

fn oauth_client(endpoints: &Endpoints, id: &str, secret: &str, hint: &str) -> OAuthClient {
    OAuthClient::new(OAuthConfig {
        auth_url: endpoints.auth_url.clone(),
        token_url: endpoints.token_url.clone(),
        // Never revoked: a revoke at Google ends the whole grant (the mail theme's rule).
        revoke_url: None,
        client_id: id.to_owned(),
        client_secret: Some(secret.to_owned()),
        extra_auth_params: vec![
            ("access_type".to_owned(), "offline".to_owned()),
            ("prompt".to_owned(), "consent".to_owned()),
            ("login_hint".to_owned(), hint.to_owned()),
        ],
    })
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .unwrap_or_default()
}

/// Runs one subcommand. `client_file` is the client file's text, for `sign-in`.
async fn run(
    cmd: &Cmd,
    env: &Env,
    store: &(dyn SecretStore + Sync),
    browser: &(dyn Browser + Sync),
    endpoints: &Endpoints,
    client_file: Option<&str>,
) -> Result<Out, Failure> {
    let guard = Guard::new(env)?;
    let mut out = Out::default();
    if let Cmd::SignIn { .. } = cmd {
        let (id, secret) = client_from_file(client_file.unwrap_or_default())?;
        let oauth = oauth_client(endpoints, &id, &secret, &guard.test_account);
        let unchecked = Memory::default();
        let signed = oauth
            .sign_in_detailed(
                browser,
                &unchecked,
                TOKEN_ITEM,
                &SCOPES,
                DEFAULT_LISTEN_TIMEOUT,
            )
            .await
            .map_err(oauth_failure)?;
        if !SCOPES.iter().all(|s| signed.granted.iter().any(|g| g == s)) {
            return Err(Failure::Refused(
                "Google did not grant both permissions: run sign-in again and tick both",
            ));
        }
        let google = Google {
            http: http(),
            endpoints,
            token: signed.access.secret().to_owned(),
            cut_short: Default::default(),
        };
        guard
            .admit(&google.profile().await?)
            .map_err(|_| Failure::Refused(WRONG_ACCOUNT_AT_SIGN_IN))?;
        let refresh = unchecked.get(TOKEN_ITEM)?.unwrap_or_default();
        let client = json!({ "client_id": id, "client_secret": secret });
        store.set(CLIENT_ITEM, &client.to_string())?;
        store.set(TOKEN_ITEM, &refresh)?;
        out.yes_no("signed in as the test account", true);
        return Ok(out);
    }

    let google = seeder_google(store, endpoints, &guard).await?;
    out.yes_no("signed in as the test account", true);

    match *cmd {
        Cmd::Seed { dry_run } => {
            let fixtures = parse_fixtures(FIXTURES)?;
            let (mails, events) = google.marked().await?;
            out.count("marked mails already there", mails);
            out.count("marked events already there", events);
            out.yes_no("a list stopped at the page limit", google.cut_short.get());
            if dry_run {
                out.count("mails that would be added", fixtures.mails.len());
                out.count("events that would be added", fixtures.events.len());
                out.yes_no(
                    "a real seed would refuse: run clean first",
                    mails + events > 0,
                );
                return Ok(out);
            }
            if mails + events > 0 {
                return Err(Failure::Refused(
                    "marked test items are already there: run clean first",
                ));
            }
            let label = match google.mark_label().await? {
                Some(label) => label,
                None => google.create_mark_label().await?,
            };
            let now = UtcDateTime::now();
            for (i, mail) in fixtures.mails.iter().enumerate() {
                let raw = raw_mail(mail, &guard.test_account, now, i + 1);
                google.insert_mail(&raw, &label).await?;
            }
            out.count("mails added", fixtures.mails.len());
            for event in &fixtures.events {
                google.insert_event(&event_body(event, now.date())).await?;
            }
            out.count("events added", fixtures.events.len());
        }
        Cmd::Clean { dry_run } => {
            let (mut binned, mut deleted, mut left) = (0, 0, 0);
            if let Some(label) = google.mark_label().await? {
                for id in google.listed_with_label(&label).await? {
                    if !google.carries_label(&id, &label).await? {
                        left += 1;
                    } else {
                        if !dry_run {
                            google.trash(&id).await?;
                        }
                        binned += 1;
                    }
                }
            }
            for (id, marked) in google.listed_events().await? {
                if !marked {
                    left += 1;
                } else {
                    if !dry_run {
                        google.delete_event(&id).await?;
                    }
                    deleted += 1;
                }
            }
            if dry_run {
                out.count("mails that would move to the trash", binned);
                out.count("events that would be deleted", deleted);
            } else {
                out.count("mails moved to the trash", binned);
                out.count("events deleted", deleted);
            }
            out.count("unmarked items listed and left alone", left);
            out.yes_no("a list stopped at the page limit", google.cut_short.get());
        }
        Cmd::SignIn { .. } | Cmd::Check { .. } => {}
    }
    Ok(out)
}

/// The seeder's own grant, refreshed from its Keychain service and admitted: the signed-in
/// account must be the test account before anything else happens.
async fn seeder_google<'a>(
    store: &(dyn SecretStore + Sync),
    endpoints: &'a Endpoints,
    guard: &Guard,
) -> Result<Google<'a>, Failure> {
    let client: Value = store
        .get(CLIENT_ITEM)?
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .ok_or(Failure::Refused("not signed in: run sign-in first"))?;
    let oauth = oauth_client(
        endpoints,
        client["client_id"].as_str().unwrap_or_default(),
        client["client_secret"].as_str().unwrap_or_default(),
        &guard.test_account,
    );
    let access = oauth
        .refresh(store, TOKEN_ITEM)
        .await
        .map_err(oauth_failure)?;
    let google = Google {
        http: http(),
        endpoints,
        token: access.secret().to_owned(),
        cut_short: Default::default(),
    };
    guard.admit(&google.profile().await?)?;
    Ok(google)
}

/// The exact subject of `check`'s draft: the seeder removes it only when its title is exactly this.
fn check_title() -> String {
    format!("{MARK}: {CHECK_WORDS}")
}

/// The exact summary of `check`'s event, by the same rule: with a name to look for without its accent.
fn event_title() -> String {
    format!("{} Lucía", check_title())
}

/// The words of [`event_title`] the calendar is searched for.
const CHECK_WORDS: &str = "connector check";

/// The calendar in UTC, for the check's own pulls.
struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

/// The mail pull runs with `mirror` off, so no task is ever asked for; each call fails.
struct NoTasks;

fn no_task<T>() -> Result<T, TaskError> {
    Err(TaskError::NotFound(0))
}

impl TaskStore for NoTasks {
    async fn add(&self, _: NewTask) -> Result<TaskId, TaskError> {
        no_task()
    }
    async fn update(&self, _: TaskId, _: TaskUpdate) -> Result<(), TaskError> {
        no_task()
    }
    async fn finish(&self, _: TaskId, _: Finish, _: i64) -> Result<(), TaskError> {
        no_task()
    }
    async fn reopen(&self, _: TaskId) -> Result<(), TaskError> {
        no_task()
    }
    async fn reopen_arrived(&self, _: TaskId, _: i64, _: i64, _: Date) -> Result<bool, TaskError> {
        no_task()
    }
    async fn finish_from_source(&self, _: TaskId, _: Finish, _: i64) -> Result<(), TaskError> {
        no_task()
    }
    async fn reopen_source_closed(&self, _: TaskId) -> Result<bool, TaskError> {
        no_task()
    }
    async fn open(&self) -> Result<Vec<Task>, TaskError> {
        no_task()
    }
    async fn task(&self, _: TaskId) -> Result<Option<Task>, TaskError> {
        no_task()
    }
    async fn finished_since(&self, _: i64) -> Result<Vec<Task>, TaskError> {
        no_task()
    }
    async fn remove(&self, _: TaskId) -> Result<(), TaskError> {
        no_task()
    }
    async fn upsert_mirror(&self, _: NewTask, _: Option<i64>) -> Result<TaskId, TaskError> {
        no_task()
    }
    async fn block(&self, _: TaskId, _: TaskId) -> Result<(), TaskError> {
        no_task()
    }
    async fn unblock(&self, _: TaskId, _: TaskId) -> Result<(), TaskError> {
        no_task()
    }
    async fn revert(&self, _: Vec<RevertStep>, _: bool) -> Result<usize, TaskError> {
        no_task()
    }
    async fn roll_over(&self, _: Date) -> Result<Vec<TaskId>, TaskError> {
        no_task()
    }
    async fn snapshot(&self, _: Date, _: i64, _: i64) -> Result<Vec<Task>, TaskError> {
        no_task()
    }
}

/// An `McpCaller` that keeps the shape of every answer, by tool.
struct Recorded<'a> {
    caller: McpCaller,
    shapes: &'a Mutex<BTreeMap<String, Vec<Value>>>,
}

impl ToolCaller for Recorded<'_> {
    async fn call(&self, server: &str, tool: &str, args: Value) -> Result<Value, SyncError> {
        let answer = self.caller.call(server, tool, args).await?;
        let mut shapes = self.shapes.lock().unwrap_or_else(|p| p.into_inner());
        shapes
            .entry(tool.to_owned())
            .or_default()
            .push(shapes::shape(&answer));
        Ok(answer)
    }
}

/// The committed shapes, by tool (T-3 AC-8).
const LIVE_SHAPES: [(&str, &str); 4] = [
    (
        "search_threads",
        include_str!("../tests/fixtures/live-shapes/search_threads.json"),
    ),
    (
        "list_events",
        include_str!("../tests/fixtures/live-shapes/list_events.json"),
    ),
    (
        "create_draft",
        include_str!("../tests/fixtures/live-shapes/create_draft.json"),
    ),
    (
        "create_event",
        include_str!("../tests/fixtures/live-shapes/create_event.json"),
    ),
];

/// The app's Google preset, with a test's addresses when `endpoints` names them.
fn google_connector(endpoints: &Endpoints) -> Result<Connector, Failure> {
    let registry =
        Registry::load(None, &[]).map_err(|_| Failure::Refused("the app's presets do not load"))?;
    let mut google = registry
        .connectors()
        .iter()
        .find(|c| c.id == "google")
        .cloned()
        .ok_or(Failure::Refused("the app has no Google preset"))?;
    if let (Some((auth, token)), Auth::OAuth(oauth)) = (&endpoints.dev_oauth, &mut google.auth) {
        oauth.auth_url = auth.clone();
        oauth.token_url = token.clone();
    }
    for server in &mut google.servers {
        if let Some((_, url)) = endpoints.mcp.iter().find(|(id, _)| *id == server.id) {
            server.transport = Transport::Http(url.clone());
        }
    }
    Ok(google)
}

/// A caller for the account's `server`, allowed `tool` only, as the app builds one.
fn caller_for(
    connector: &Connector,
    server: &str,
    tool: &str,
    auth: &Arc<AccountAuth>,
) -> Result<McpCaller, Failure> {
    let Some(Transport::Http(url)) = connector.server(server).map(|s| &s.transport) else {
        return Err(Failure::Refused("the Google preset has no such server"));
    };
    let remote = RemoteServer::new(
        server,
        url,
        auth.clone(),
        Arc::new(hyperme_core::connectors::MemoryRequestLog::default()),
        Arc::new(|| UtcDateTime::now().date()),
    );
    Ok(McpCaller::new(vec![remote], vec![tool.to_owned()]))
}

fn pull_into<'a>(connector: &'a Connector, into: &str) -> Result<&'a Pull, Failure> {
    connector
        .pulls
        .iter()
        .find(|p| p.into == into)
        .ok_or(Failure::Refused("the Google preset has no such pull"))
}

/// The milliseconds since `asked`.
fn since(asked: std::time::Instant) -> usize {
    usize::try_from(asked.elapsed().as_millis()).unwrap_or(usize::MAX)
}

/// `check` (T-3 PR 2): see the module's notes. The answer is the output and whether every
/// step passed.
async fn run_check(
    account: &str,
    record: Option<&str>,
    env: &Env,
    store: &(dyn SecretStore + Sync),
    dev_store: Arc<DevStore>,
    endpoints: &Endpoints,
) -> Result<(Out, bool), Failure> {
    let guard = Guard::new(env)?;
    let mut out = Out::default();
    let seeder = seeder_google(store, endpoints, &guard).await?;
    out.yes_no("seeder signed in as the test account", true);

    let connector = google_connector(endpoints)?;
    let auth = Arc::new(
        hyperme_providers::setup::account_auth(&connector, dev_store, account)
            .map_err(|_| Failure::Refused("the dev copy has no Google client saved"))?,
    );
    let token = auth
        .token()
        .await
        .map_err(|_| Failure::Refused("the dev copy is not signed in to the test account"))?;
    let dev = Google {
        http: http(),
        endpoints,
        token: token.secret().to_owned(),
        cut_short: Default::default(),
    };
    guard
        .admit(&dev.profile().await?)
        .map_err(|_| Failure::Refused("the dev copy's account is not HYPERME_TEST_ACCOUNT"))?;
    out.yes_no("dev copy signed in as the test account", true);

    let shapes = Mutex::new(BTreeMap::new());
    let recorded = |server: &str, tool: &str| -> Result<Recorded<'_>, Failure> {
        Ok(Recorded {
            caller: caller_for(&connector, server, tool, &auth)?,
            shapes: &shapes,
        })
    };
    // Every preset lookup and caller is made before the first step, so a check that started
    // ends with its steps' result (exit 1), never "not run" (exit 3).
    let mut mail = pull_into(&connector, "mail")?.clone();
    mail.mirror = false;
    let events = pull_into(&connector, "events")?;
    let mail_search = recorded(&mail.server, &mail.tool)?;
    // Opened with no shape recorded: `get_thread` has none committed.
    let body_tool = mail.body_tool.as_deref().unwrap_or_default();
    let mail_reader = caller_for(&connector, &mail.server, body_tool, &auth)?;
    let calendar = recorded(&events.server, &events.tool)?;
    let drafts = recorded(&mail.server, "create_draft")?;
    let new_events = recorded(&events.server, "create_event")?;
    let first = parse_fixtures(FIXTURES)?.mails.into_iter().next();
    let subject = first.map(|mail| mail.subject).unwrap_or_default();
    let now = UtcDateTime::now();
    let tomorrow = now.date().next_day().unwrap_or(now.date());
    // The end of a range is left out of it, so tomorrow alone ends here.
    let after = tomorrow.next_day().unwrap_or(tomorrow);
    let mut passed = true;
    // Something the check made may still be in the test account: said, and the run fails.
    let mut left = false;
    let mut step = |out: &mut Out, what: &'static str, ok: bool| {
        out.yes_no(what, ok);
        passed &= ok;
    };

    let kept = MemoryMail::default();
    let pulled = sync::pull_mail(&mail_search, &kept, &NoTasks, account, &mail, now, &Utc).await;
    // The test account holds the seeded mail (inserted with today's date), so a real pull
    // lists threads; an empty or shapeless answer fails.
    step(
        &mut out,
        "mail pull lists the seeded mail",
        pulled.is_ok_and(|report| report.threads > 0),
    );
    // Google's reference says that `sender` is an address alone: said here, and no step. Nothing
    // is said when no mail was recent enough to be kept: that is no "no".
    let kept = kept.all(Some(account)).unwrap_or_default();
    if !kept.is_empty() {
        let named = kept.iter().any(|mail| mail.sender.name.is_some());
        out.yes_no("the sender of a mail holds a name", named);
    }

    // The agent's two reads (spec 922, R-14, R-16), over the seeded mail: the words of the first one's
    // subject, one of them between our quotes for its question mark, and a period.
    let look = mail.look.as_ref();
    let query =
        look.and_then(|look| hyperme_core::agent::mail::query(look, &subject, "", Some(31)));
    let query = query.unwrap_or_default();
    let asked = std::time::Instant::now();
    let found = sync::look_for_mail(&mail_search, account, &mail, &query, now).await;
    out.count("agent's mail search, milliseconds", since(asked));
    let seeded = |found: &sync::FoundMail| found.mail.subject == subject;
    let found = found.unwrap_or_default().mails;
    let ours = found.into_iter().find(seeded);
    step(
        &mut out,
        "agent's mail search finds the seeded mail",
        ours.is_some(),
    );
    if let Some(first) = ours {
        let asked = std::time::Instant::now();
        let read = sync::read_messages(&mail_reader, &mail, &first.mail.id).await;
        out.count("agent's opening of a mail, milliseconds", since(asked));
        let named = first.mail.sender.name.is_some();
        out.yes_no("agent gets the sender's name", named);
        let has_text = read.is_ok_and(|read| read.iter().any(|(m, _)| !m.body.trim().is_empty()));
        step(&mut out, "agent opens a mail and gets its text", has_text);
    }

    let listed = sync::fetch_range(&calendar, account, events, tomorrow, after, now, &Utc).await;
    step(&mut out, "calendar pull", listed.is_ok());

    let fields = hyperme_core::mail::draft::ReplyFields {
        to: vec![guard.test_account.clone()],
        subject: check_title(),
        reply_to_message_id: None,
        reply_to_differs: None,
    };
    let body = "Invented text from the HyperMe connector check. Nothing to do.";
    let answer = drafts
        .call(
            &mail.server,
            "create_draft",
            hyperme_core::mail::draft::arguments(&fields, body),
        )
        .await;
    let draft = made_id(&answer, &mut left);
    step(&mut out, "draft made", draft.is_some());
    if let (Some(id), Ok(answer)) = (draft.as_deref(), &answer) {
        let thread = answer["threadId"].as_str().unwrap_or_default();
        step(&mut out, "draft has its thread", !thread.is_empty());
        // Google's search_threads page (read 1 January 2027) says that drafts are always left out: the
        // search must be taken and answer in its usual form, and whether it lists the draft is said.
        let query = format!("in:draft subject:\"{}\"", check_title());
        let found = sync::look_for_mail(&mail_search, account, &mail, &query, now).await;
        step(
            &mut out,
            "mail search for drafts answers in its usual form",
            found.is_ok(),
        );
        let listed = found.is_ok_and(|found| found.mails.iter().any(|f| f.mail.id == thread));
        out.yes_no("mail search lists the draft", listed);
        let marked = seeder
            .draft_subject(id)
            .await
            .is_ok_and(|subject| subject == check_title());
        step(
            &mut out,
            "draft found with its exact title (seeder's grant)",
            marked,
        );
        let removed = marked && seeder.delete_draft(id).await.is_ok();
        if marked {
            step(&mut out, "draft removed (seeder's grant)", removed);
        }
        left |= !removed;
    }

    // Midday in the calendar's own zone, as the app's event plan (commands/event.rs) sends a
    // time with no offset; midday stays inside tomorrow's UTC day for zones within 12 hours.
    let start = format!("{tomorrow}T12:00:00");
    let end = format!("{tomorrow}T12:15:00");
    let arguments = json!({
        "calendarId": "primary",
        "summary": event_title(),
        "startTime": start,
        "endTime": end,
        "notificationLevel": "NONE",
    });
    let answer = new_events
        .call(&events.server, "create_event", arguments)
        .await;
    let made = made_id(&answer, &mut left);
    step(&mut out, "event made", made.is_some());
    if let Some(id) = made.as_deref() {
        let found = sync::fetch_range(&calendar, account, events, tomorrow, after, now, &Utc)
            .await
            .is_ok_and(|list| list.iter().any(|e| e.id == id));
        step(&mut out, "event found by the calendar pull", found);
        // The agent's search (spec 922, R-16): words, and each order the app asks for, the newest
        // first over a past that ends tomorrow and the soonest first over tomorrow alone.
        let end = after.midnight().assume_utc();
        let two_years_back = tomorrow - Duration::days(730);
        // An event the pull does not list is not looked for by words.
        let mut found = found;
        for from in [two_years_back, tomorrow] {
            // Google's index of words may come after the event itself: asked again a few times.
            for wait in [0, 2, 4, 8] {
                if !found {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                let range = (from, end);
                let words = Some(CHECK_WORDS);
                let listed =
                    sync::search_events(&calendar, account, events, words, range, now, &Utc)
                        .await
                        .is_ok_and(|list| list.events.iter().any(|f| f.event.id == id));
                if listed {
                    break;
                }
                found = wait < 8;
            }
        }
        // No failure when it does not: a fact of Google's search, for how the agent spells a name.
        let words = Some("lucia");
        let plain = sync::search_events(
            &calendar,
            account,
            events,
            words,
            (tomorrow, end),
            now,
            &Utc,
        )
        .await
        .is_ok_and(|list| list.events.iter().any(|f| f.event.id == id));
        step(&mut out, "event found by its words, in both orders", found);
        out.yes_no("event with \"Lucía\" found by \"lucia\"", plain);
        let marked = seeder
            .event_summary(id)
            .await
            .is_ok_and(|summary| summary == event_title());
        step(
            &mut out,
            "event found with its exact title (seeder's grant)",
            marked,
        );
        let removed = marked && seeder.delete_event(id).await.is_ok();
        if marked {
            step(&mut out, "event removed (seeder's grant)", removed);
        }
        left |= !removed;
    }
    if left {
        out.line("an item may be left in the test account");
        passed = false;
    }

    let live = shapes.into_inner().unwrap_or_else(|p| p.into_inner());
    let mut differences = Vec::new();
    for (tool, committed) in LIVE_SHAPES {
        let committed: Value = serde_json::from_str(committed).unwrap_or(Value::Null);
        // Each answer on its own, so that none hides a key that another lacks.
        for shape in live.get(tool).into_iter().flatten() {
            for found in shapes::differences(&committed, shape) {
                let found = format!("{tool}: {found}");
                if !differences.contains(&found) {
                    differences.push(found);
                }
            }
        }
    }
    let answers = live.values().map(Vec::len).sum();
    out.count("answers compared with the committed shapes", answers);
    out.count("shape differences", differences.len());
    // Said here too, so that one run settles each: key names and types, never a value.
    let said = differences.iter().map(|one| format!("difference: {one}"));
    out.0.extend(said);
    passed &= differences.is_empty();
    if let Some(dir) = record {
        let written = record_shapes(dir, &live, &differences);
        out.yes_no("shapes written for a pull request", written.is_ok());
    }

    for (name, account) in [
        ("github", &env.github_account),
        ("linear", &env.linear_account),
    ] {
        let set_up = account.as_deref().is_some_and(|a| !a.trim().is_empty());
        out.line(match (name, set_up) {
            ("github", false) => "github: not set up",
            ("github", true) => "github: set up, no check yet",
            (_, false) => "linear: not set up",
            (_, true) => "linear: set up, no check yet",
        });
    }
    Ok((out, passed))
}

/// The id of what a create call made, when the seeder can use it. An answer without a usable
/// id means something was made that the check cannot find again, so `left` is set; a failed
/// call made nothing.
fn made_id(answer: &Result<Value, SyncError>, left: &mut bool) -> Option<String> {
    let answer = answer.as_ref().ok()?;
    let id = answer["id"].as_str().filter(|id| safe_id(id).is_some());
    *left |= id.is_none();
    id.map(str::to_owned)
}

/// Writes each tool's live shape, all its answers as one, as `<tool>.json` and the differences as
/// `differences.txt` in `dir`: key names and types only.
fn record_shapes(
    dir: &str,
    live: &BTreeMap<String, Vec<Value>>,
    differences: &[String],
) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (tool, shapes) in live {
        let shape = shapes::merged(shapes.iter().cloned());
        let text = serde_json::to_string_pretty(&shape).unwrap_or_default();
        std::fs::write(format!("{dir}/{tool}.json"), text + "\n")?;
    }
    std::fs::write(format!("{dir}/differences.txt"), differences.join("\n"))
}

/// Everything `main` does but print: parses the arguments, reads the client file for
/// `sign-in`, picks the Keychain store from the subcommand and runs it. Tests drive it with a
/// fake `security` program, so no line outside tested code picks the store. An error is the
/// exit code and fixed words.
async fn cli(
    args: &[String],
    env: &Env,
    browser: &(dyn Browser + Sync),
    endpoints: &Endpoints,
    security: &'static str,
) -> Result<Out, (i32, String)> {
    let cmd = parse_args(args).map_err(|usage| (2, usage.to_owned()))?;
    let client_file = match &cmd {
        Cmd::SignIn { client_file } => Some(
            std::fs::read_to_string(client_file)
                .map_err(|_| (2, "refused: the client file cannot be read".to_owned()))?,
        ),
        _ => None,
    };
    let store = store_for(&cmd, security).map_err(|f| (1, f.to_string()))?;
    if let (Cmd::Check { account, record }, Some(dev)) = (&cmd, dev_store_for(&cmd, security)) {
        let (out, passed) = run_check(
            account,
            record.as_deref(),
            env,
            &store,
            Arc::new(dev),
            endpoints,
        )
        .await
        .map_err(|f| (NOT_RUN, f.to_string()))?;
        if passed {
            return Ok(out);
        }
        let mut words = out.0;
        words.push("the connector check failed".to_owned());
        return Err((1, words.join("\n")));
    }
    run(
        &cmd,
        env,
        &store,
        browser,
        endpoints,
        client_file.as_deref(),
    )
    .await
    .map_err(|f| (1, f.to_string()))
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = Env::from_process();
    match cli(
        &args,
        &env,
        &SystemBrowser,
        &Endpoints::google(),
        "security",
    )
    .await
    {
        Ok(out) => out.0.iter().for_each(|line| println!("{line}")),
        Err((code, words)) => {
            eprintln!("{words}");
            std::process::exit(code);
        }
    }
}

#[cfg(test)]
#[path = "../tests/fake_google/mod.rs"]
mod fake_google;

#[cfg(test)]
mod tests {
    //! Every test runs against the fake OAuth server and the fake Google server on loopback;
    //! no network, no key. Each names the criterion of issue #856 it proves.

    use super::fake_google::FakeGoogle;
    use super::*;
    use hyperme_standin::oauth::FakeOAuth;

    /// Invented addresses: the test account, the owner's, and another account.
    const TEST: &str = "fixtures-test@example.org";
    const OWNER: &str = "owner@example.net";
    const OTHER: &str = "planted-person@example.org";
    const CLIENT: &str =
        r#"{"installed":{"client_id":"seeder-client","client_secret":"seeder-secret"}}"#;

    /// Clicks "Allow" on the fake consent page.
    struct AllowingBrowser;

    impl Browser for AllowingBrowser {
        fn open(&self, url: &str) -> Result<(), String> {
            let url = url.to_owned();
            tokio::spawn(async move {
                let _ = reqwest::get(url).await;
            });
            Ok(())
        }
    }

    struct Rig {
        oauth: FakeOAuth,
        google: FakeGoogle,
        store: Memory,
        endpoints: Endpoints,
    }

    impl Rig {
        async fn new(signed_in_as: &str) -> Rig {
            let oauth = FakeOAuth::start().await;
            oauth.require_client("seeder-client");
            let google = FakeGoogle::start(oauth.clone(), signed_in_as).await;
            let endpoints = Endpoints {
                auth_url: oauth.auth_url(),
                token_url: oauth.token_url(),
                gmail: google.gmail_url(),
                calendar: google.calendar_url(),
                dev_oauth: None,
                mcp: Vec::new(),
            };
            Rig {
                oauth,
                google,
                store: Memory::default(),
                endpoints,
            }
        }

        async fn run_with(&self, cmd: Cmd, env: &Env) -> Result<Out, Failure> {
            let client = matches!(cmd, Cmd::SignIn { .. }).then_some(CLIENT);
            run(
                &cmd,
                env,
                &self.store,
                &AllowingBrowser,
                &self.endpoints,
                client,
            )
            .await
        }

        async fn run(&self, cmd: Cmd) -> Result<Out, Failure> {
            self.run_with(cmd, &env(Some(TEST), Some(OWNER))).await
        }

        async fn signed_in(self) -> Rig {
            let sign_in = Cmd::SignIn {
                client_file: "client.json".to_owned(),
            };
            self.run(sign_in).await.expect("sign-in");
            self
        }

        fn mark_label_id(&self) -> String {
            self.google
                .labels()
                .into_iter()
                .find(|(_, name)| name == MARK)
                .map(|(id, _)| id)
                .expect("the mark label")
        }
    }

    fn env(test: Option<&str>, owners: Option<&str>) -> Env {
        Env {
            test_account: test.map(str::to_owned),
            owner_accounts: owners.map(str::to_owned),
            github_account: None,
            linear_account: None,
        }
    }

    fn mails_json(mail: &str) -> String {
        format!(r#"{{"mails":[{mail}],"events":[]}}"#)
    }

    fn events_json(event: &str) -> String {
        format!(r#"{{"mails":[],"events":[{event}]}}"#)
    }

    const MAIL: &str = r#"{"from_name":"Ana Test","from_address":"ana.test@example.com","subject":"A question?","body":"Is this a question?"}"#;
    const EVENT: &str = r#"{"summary":"A meeting","day":0,"time_utc":"10:00","minutes":30}"#;

    #[test]
    fn ac1_bundled_fixtures_are_invented_and_cover_the_steps() {
        let fixtures = parse_fixtures(FIXTURES).expect("the bundled fixtures parse");
        assert!(
            fixtures
                .mails
                .iter()
                .all(|m| m.from_address.ends_with("@example.com"))
        );
        let subjects: Vec<&str> = fixtures.mails.iter().map(|m| m.subject.as_str()).collect();
        // T-1 and T-2 of docs/results/0-3-1-hands-on-steps.md (M-11, M-12).
        assert!(subjects.contains(&"Lunch on Thursday?"));
        assert!(subjects.contains(&"Slides for the review"));
        assert!(!fixtures.events.is_empty());
        assert!(parse_fixtures(&mails_json(MAIL)).is_ok());
        assert!(parse_fixtures(&events_json(EVENT)).is_ok());
    }

    #[test]
    fn ac1_fixtures_refuse_a_sender_outside_example_com() {
        for address in ["ana@gmail.com", "ana@example.com.evil.test", "@example.com"] {
            let mail = MAIL.replace("ana.test@example.com", address);
            assert_eq!(
                parse_fixtures(&mails_json(&mail)),
                Err(Failure::Fixtures("a sender outside example.com", 1)),
                "{address}"
            );
        }
    }

    #[test]
    fn ac1_fixtures_refuse_a_sender_name_with_an_address_in_it() {
        for name in [
            "Ana <someone@gmail.com>, x",
            "\\\"Ana\\\" x",
            "Ana; x",
            "Ana@x",
        ] {
            let mail = MAIL.replace("Ana Test", name);
            assert_eq!(
                parse_fixtures(&mails_json(&mail)),
                Err(Failure::Fixtures("a sender name with an address in it", 1)),
                "{name}"
            );
        }
        let mail = MAIL.replace("Ana Test", "Ana O'Neil-Smith Jr.");
        assert!(parse_fixtures(&mails_json(&mail)).is_ok());
    }

    #[test]
    fn ac1_fixtures_refuse_unknown_keys_such_as_recipients_or_guests() {
        let mail = MAIL.replace(r#""body""#, r#""to":"someone@example.com","body""#);
        assert!(parse_fixtures(&mails_json(&mail)).is_err());
        let event = EVENT.replace(
            r#""minutes""#,
            r#""attendees":[{"email":"a@example.com"}],"minutes""#,
        );
        assert_eq!(
            parse_fixtures(&events_json(&event)),
            Err(Failure::Fixtures("a key the seeder does not know", 1))
        );
    }

    #[test]
    fn ac1_fixtures_refuse_header_line_breaks() {
        let mail = MAIL.replace("A question?", r"Hi\r\nBcc: someone@example.com");
        assert_eq!(
            parse_fixtures(&mails_json(&mail)),
            Err(Failure::Fixtures("an empty or unsafe text", 1))
        );
    }

    #[test]
    fn ac1_fixtures_refuse_bad_times_and_ranges() {
        let bad_time = EVENT.replace("10:00", "25:00");
        assert_eq!(
            parse_fixtures(&events_json(&bad_time)),
            Err(Failure::Fixtures("a time that is not HH:MM", 1))
        );
        for (from, to) in [
            (r#""day":0"#, r#""day":30"#),
            (r#""minutes":30"#, r#""minutes":0"#),
        ] {
            let event = EVENT.replace(from, to);
            assert_eq!(
                parse_fixtures(&events_json(&event)),
                Err(Failure::Fixtures("a day or length out of range", 1)),
                "{to}"
            );
        }
    }

    #[tokio::test]
    async fn ac1_seed_adds_marked_unread_inbox_mail_and_guestless_events() {
        let rig = Rig::new(TEST).await.signed_in().await;
        let consent = &rig.oauth.authorize_queries()[0];
        assert_eq!(
            consent["scope"],
            "https://www.googleapis.com/auth/gmail.modify \
             https://www.googleapis.com/auth/calendar.events"
        );
        assert_eq!(consent["login_hint"], TEST);

        rig.run(Cmd::Seed { dry_run: false }).await.expect("seed");

        let label = rig.mark_label_id();
        let messages = rig.google.messages();
        assert_eq!(messages.len(), 3);
        for m in &messages {
            for wanted in ["INBOX", "UNREAD", "CATEGORY_PERSONAL", label.as_str()] {
                assert!(m.label_ids.iter().any(|l| l == wanted), "{wanted}");
            }
            assert!(m.raw.contains(&format!("\r\nTo: {TEST}\r\n")));
            assert!(m.raw.contains("@example.com>\r\n"));
        }
        assert!(
            messages[0]
                .raw
                .starts_with("From: Sam Rivera <sam.rivera@example.com>\r\n")
        );
        assert!(
            messages[0]
                .raw
                .contains("\r\nSubject: Lunch on Thursday?\r\n")
        );
        let events = rig.google.events();
        assert_eq!(events.len(), 2);
        for e in &events {
            assert_eq!(e.send_updates.as_deref(), Some("none"));
            assert!(e.body.get("attendees").is_none());
            assert_eq!(e.body["extendedProperties"]["private"][MARK], MARK_VALUE);
        }
        let start = events[0].body["start"]["dateTime"].as_str().unwrap();
        assert!(start.ends_with("T15:00:00Z"), "{start}");
        rig.google.assert_clean();
        assert!(rig.oauth.revoked().is_empty());
    }

    #[tokio::test]
    async fn ac1_seed_refuses_while_marked_items_are_there() {
        let rig = Rig::new(TEST).await.signed_in().await;
        rig.run(Cmd::Seed { dry_run: false }).await.expect("seed");
        assert_eq!(
            rig.run(Cmd::Seed { dry_run: false }).await.unwrap_err(),
            Failure::Refused("marked test items are already there: run clean first")
        );
        assert_eq!(rig.google.messages().len(), 3);
        assert_eq!(rig.google.events().len(), 2);
        let out = rig
            .run(Cmd::Seed { dry_run: true })
            .await
            .expect("dry seed");
        assert!(
            out.0
                .contains(&"a real seed would refuse: run clean first: yes".to_owned())
        );
    }

    #[tokio::test]
    async fn ac1_unmarked_items_do_not_count_as_already_seeded() {
        let rig = Rig::new(TEST).await.signed_in().await;
        rig.google.add_label(MARK);
        add_unmarked(&rig);
        // A server that lists everything, whatever the filter: each mark is read again.
        rig.google.set_ignore_filters(true);
        let out = rig
            .run(Cmd::Seed { dry_run: true })
            .await
            .expect("dry seed");
        assert!(out.0.contains(&"marked mails already there: 0".to_owned()));
        assert!(out.0.contains(&"marked events already there: 0".to_owned()));
        rig.run(Cmd::Seed { dry_run: false }).await.expect("seed");
        assert_eq!(rig.google.messages().len(), 5);
    }

    #[tokio::test]
    async fn ac1_seed_reuses_the_mark_label_whatever_its_capitals() {
        let rig = Rig::new(TEST).await.signed_in().await;
        let existing = rig.google.add_label("HyperMe-Test");
        rig.run(Cmd::Seed { dry_run: false }).await.expect("seed");
        assert_eq!(rig.google.labels().len(), 1);
        assert!(
            rig.google
                .messages()
                .iter()
                .all(|m| m.label_ids.contains(&existing))
        );
    }

    #[tokio::test]
    async fn ac3_a_list_cut_at_the_page_limit_is_reported() {
        let rig = Rig::new(TEST).await.signed_in().await;
        let label = rig.google.add_label(MARK);
        let out = rig
            .run(Cmd::Clean { dry_run: true })
            .await
            .expect("dry clean");
        assert!(
            out.0
                .contains(&"a list stopped at the page limit: no".to_owned())
        );
        // The fake answers two per page: one more than MAX_PAGES pages hold.
        for _ in 0..(2 * MAX_PAGES + 1) {
            rig.google
                .add_message(&["INBOX", label.as_str()], "Subject: x");
        }
        let out = rig
            .run(Cmd::Clean { dry_run: true })
            .await
            .expect("dry clean");
        assert!(
            out.0
                .contains(&"a list stopped at the page limit: yes".to_owned())
        );
        let wanted = format!("mails that would move to the trash: {}", 2 * MAX_PAGES);
        assert!(out.0.contains(&wanted), "{:?}", out.0);

        // The same for events, in an account with no marked mail.
        let rig = Rig::new(TEST).await.signed_in().await;
        for _ in 0..(2 * MAX_PAGES + 1) {
            rig.google.add_event(json!({
                "summary": "x",
                "extendedProperties": { "private": { MARK: MARK_VALUE } },
            }));
        }
        let out = rig
            .run(Cmd::Clean { dry_run: true })
            .await
            .expect("dry clean");
        assert!(
            out.0
                .contains(&"a list stopped at the page limit: yes".to_owned())
        );
    }

    #[tokio::test]
    async fn ac2_sign_in_as_another_account_keeps_nothing_and_writes_nothing() {
        let rig = Rig::new(OTHER).await;
        let sign_in = Cmd::SignIn {
            client_file: "client.json".to_owned(),
        };
        assert_eq!(
            rig.run(sign_in).await.unwrap_err(),
            Failure::Refused(WRONG_ACCOUNT_AT_SIGN_IN)
        );
        assert!(WRONG_ACCOUNT_AT_SIGN_IN.contains("myaccount.google.com/permissions"));
        assert_eq!(rig.store.get(TOKEN_ITEM).unwrap(), None);
        assert_eq!(rig.store.get(CLIENT_ITEM).unwrap(), None);
        assert!(rig.google.writes().is_empty());
    }

    #[tokio::test]
    async fn ac1_sign_in_without_both_permissions_keeps_nothing() {
        let rig = Rig::new(TEST).await;
        rig.oauth
            .set_granted(hyperme_standin::oauth::Granted::These(SCOPES[0].to_owned()));
        let sign_in = Cmd::SignIn {
            client_file: "client.json".to_owned(),
        };
        assert_eq!(
            rig.run(sign_in).await.unwrap_err(),
            Failure::Refused(
                "Google did not grant both permissions: run sign-in again and tick both"
            )
        );
        assert_eq!(rig.store.get(TOKEN_ITEM).unwrap(), None);
        assert!(rig.google.requests().is_empty());
    }

    #[tokio::test]
    async fn ac2_seed_and_clean_as_another_account_are_refused_before_any_write() {
        let rig = Rig::new(TEST).await.signed_in().await;
        rig.google.set_email(OTHER);
        for cmd in [Cmd::Seed { dry_run: false }, Cmd::Clean { dry_run: false }] {
            assert_eq!(
                rig.run(cmd).await.unwrap_err(),
                Failure::Refused("the signed-in account is not HYPERME_TEST_ACCOUNT")
            );
        }
        let requests = rig.google.requests();
        assert!(
            requests
                .iter()
                .all(|r| r.starts_with("GET /gmail/v1/users/me/profile"))
        );
        assert!(rig.google.writes().is_empty());
    }

    #[tokio::test]
    async fn ac2_unset_or_empty_addresses_are_refused_before_any_call() {
        let rig = Rig::new(TEST).await.signed_in().await;
        let calls_before = (
            rig.google.requests().len(),
            rig.oauth.token_requests().len(),
        );
        let cases = [
            (None, Some(OWNER), "HYPERME_TEST_ACCOUNT is not set"),
            (Some(" "), Some(OWNER), "HYPERME_TEST_ACCOUNT is not set"),
            (
                Some(TEST),
                None,
                "HYPERME_OWNER_ACCOUNTS is not set or empty",
            ),
            (
                Some(TEST),
                Some(""),
                "HYPERME_OWNER_ACCOUNTS is not set or empty",
            ),
            (
                Some(TEST),
                Some(" , "),
                "HYPERME_OWNER_ACCOUNTS is not set or empty",
            ),
            (
                Some(TEST),
                Some("owner@example.net, Fixtures-Test@Example.org"),
                "HYPERME_TEST_ACCOUNT is one of HYPERME_OWNER_ACCOUNTS",
            ),
        ];
        for (test, owners, why) in cases {
            for cmd in [
                Cmd::Seed { dry_run: true },
                Cmd::Clean { dry_run: false },
                Cmd::SignIn {
                    client_file: "client.json".to_owned(),
                },
            ] {
                let got = rig.run_with(cmd, &env(test, owners)).await;
                assert_eq!(
                    got.unwrap_err(),
                    Failure::Refused(why),
                    "{test:?} {owners:?}"
                );
            }
        }
        let calls_after = (
            rig.google.requests().len(),
            rig.oauth.token_requests().len(),
        );
        assert_eq!(calls_before, calls_after);
        assert_eq!(rig.oauth.authorize_queries().len(), 1);
    }

    /// Adds mail and an event the seeder did not make; returns the two message ids.
    fn add_unmarked(rig: &Rig) -> (String, String) {
        let user_label = rig.google.add_label("Receipts");
        let plain = rig
            .google
            .add_message(&["INBOX", "UNREAD"], "Subject: PLANTED-SUBJECT");
        let labelled = rig
            .google
            .add_message(&["INBOX", user_label.as_str()], "Subject: PLANTED-OTHER");
        rig.google.add_event(json!({
            "summary": "PLANTED-EVENT",
            "extendedProperties": { "private": { MARK: "0" } },
        }));
        (plain, labelled)
    }

    #[tokio::test]
    async fn ac3_clean_bins_only_marked_mail_and_deletes_only_marked_events() {
        let rig = Rig::new(TEST).await.signed_in().await;
        let (plain, labelled) = add_unmarked(&rig);
        rig.run(Cmd::Seed { dry_run: false }).await.expect("seed");
        let seeded: Vec<String> = rig
            .google
            .messages()
            .into_iter()
            .filter(|m| m.id != plain && m.id != labelled)
            .map(|m| m.id)
            .collect();

        rig.run(Cmd::Clean { dry_run: false }).await.expect("clean");

        let mut trashed = rig.google.trashed();
        trashed.sort();
        assert_eq!(trashed, seeded);
        for m in rig.google.messages() {
            let in_trash = m.label_ids.iter().any(|l| l == "TRASH");
            assert_eq!(in_trash, seeded.contains(&m.id), "{}", m.id);
        }
        let events = rig.google.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].body["summary"], "PLANTED-EVENT");
        assert_eq!(rig.google.deleted_events().len(), 2);
        rig.google.assert_clean();
        assert!(rig.oauth.revoked().is_empty());
    }

    #[tokio::test]
    async fn ac3_clean_reads_each_items_own_mark_before_it_acts() {
        let rig = Rig::new(TEST).await.signed_in().await;
        add_unmarked(&rig);
        rig.run(Cmd::Seed { dry_run: false }).await.expect("seed");
        // A server that changed and now lists everything, whatever the filter.
        rig.google.set_ignore_filters(true);

        let out = rig.run(Cmd::Clean { dry_run: false }).await.expect("clean");

        assert_eq!(rig.google.trashed().len(), 3);
        assert_eq!(rig.google.deleted_events().len(), 2);
        assert!(
            out.0
                .contains(&"unmarked items listed and left alone: 3".to_owned()),
            "{:?}",
            out.0
        );
        rig.google.assert_clean();
    }

    #[tokio::test]
    async fn ac4_output_is_counts_and_yes_no_only() {
        let rig = Rig::new(TEST).await;
        let sign_in = Cmd::SignIn {
            client_file: "client.json".to_owned(),
        };
        let mut printed = Vec::new();
        printed.extend(rig.run(sign_in).await.expect("sign-in").0);
        add_unmarked(&rig);
        for cmd in [
            Cmd::Seed { dry_run: true },
            Cmd::Seed { dry_run: false },
            Cmd::Clean { dry_run: true },
            Cmd::Clean { dry_run: false },
        ] {
            printed.extend(rig.run(cmd).await.expect("run").0);
        }
        rig.google.set_email(OTHER);
        printed.push(
            rig.run(Cmd::Clean { dry_run: false })
                .await
                .unwrap_err()
                .to_string(),
        );

        let mut planted = vec![
            TEST.to_owned(),
            OTHER.to_owned(),
            OWNER.to_owned(),
            "PLANTED".to_owned(),
            "example.com".to_owned(),
            "Lunch".to_owned(),
            "Rivera".to_owned(),
            "Design review".to_owned(),
            "seeder-client".to_owned(),
            "seeder-secret".to_owned(),
            "fake-access".to_owned(),
            "fake-refresh".to_owned(),
            "Label_".to_owned(),
        ];
        planted.extend(rig.google.messages().into_iter().map(|m| m.id));
        planted.extend(rig.google.deleted_events());
        for line in &printed {
            for word in &planted {
                assert!(!line.contains(word.as_str()), "{line:?} names {word:?}");
            }
            let value = line.rsplit(": ").next().unwrap_or_default();
            let number = value.parse::<usize>().is_ok();
            assert!(
                number || value == "yes" || value == "no" || line.starts_with("refused: "),
                "{line:?}"
            );
        }
        assert!(printed.contains(&"mails added: 3".to_owned()));
    }

    #[test]
    fn ac5_each_subcommand_opens_only_the_seeders_own_service() {
        for cmd in [
            Cmd::SignIn {
                client_file: "client.json".to_owned(),
            },
            Cmd::Seed { dry_run: false },
            Cmd::Clean { dry_run: true },
        ] {
            assert_eq!(service_for(&cmd), "ai.hyperme.test-seeder", "{cmd:?}");
            assert_eq!(
                store_for(&cmd, "true").unwrap().service(),
                "ai.hyperme.test-seeder",
                "{cmd:?}"
            );
        }
        for app in [
            "ai.hyperme.connector",
            "ai.hyperme.connector.dev",
            "HyperMe",
        ] {
            assert_eq!(
                open_store(app, "true").unwrap_err(),
                Failure::Refused("not this tool's keychain service"),
                "{app}"
            );
        }
    }

    /// Removes a test's own temporary folder, also when an assertion fails.
    struct Cleanup(std::path::PathBuf);

    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The fake `security`: logs each call's arguments up to `-w` (so no value is written
    /// down), answers a find from `items/<service>__<account>` beside it, else "no item"
    /// (44), and accepts any other call.
    const FAKE_SECURITY: &str = r#"#!/bin/sh
s=; a=; prev=
for x; do
  [ "$x" = -w ] && break
  case "$prev" in -s) s=$x ;; -a) a=$x ;; esac
  prev=$x
  printf '%s ' "$x" >> "$0.log"
done
echo >> "$0.log"
case "$1" in
  find-generic-password)
    f="$(dirname "$0")/items/${s}__${a}"
    [ -f "$f" ] && { cat "$f"; exit 0; }
    exit 44 ;;
esac
exit 0
"#;

    /// A fake `security` program (see [`FAKE_SECURITY`]) in its own new folder under the
    /// system's temporary folder; logs to `<itself>.log`. Finds no
    /// item and saves any. Lives in its own new folder under the system's temporary folder.
    #[cfg(unix)]
    fn fake_security(name: &str) -> std::path::PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "hyperme-seeder-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join("security");
        std::fs::write(&program, FAKE_SECURITY).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        program
    }

    /// AC-5 through `cli`, the function `main` is one call into: each subcommand reaches the
    /// Keychain only under `ai.hyperme.test-seeder`. Seed and clean (and their dry runs) ask
    /// for the client item and stop at "not signed in" before any network call; sign-in saves
    /// its two items there after the fake Google admits the account.
    #[cfg(unix)]
    #[tokio::test]
    async fn ac5_every_subcommand_through_cli_uses_only_the_seeders_keychain_service() {
        let rig = Rig::new(TEST).await;
        let program = fake_security("cli");
        let dir = program.parent().unwrap().to_owned();
        let _cleanup = Cleanup(dir.clone());
        let client = dir.join("client.json");
        std::fs::write(&client, CLIENT).unwrap();
        let program: &'static str =
            Box::leak(program.to_str().unwrap().to_owned().into_boxed_str());
        let log = format!("{program}.log");
        let runs: [&[&str]; 5] = [
            &["seed"],
            &["seed", "--dry-run"],
            &["clean"],
            &["clean", "--dry-run"],
            &["sign-in", client.to_str().unwrap()],
        ];
        for args in runs {
            let _ = std::fs::remove_file(&log);
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
            let result = cli(
                &args,
                &env(Some(TEST), Some(OWNER)),
                &AllowingBrowser,
                &rig.endpoints,
                program,
            )
            .await;
            let calls = std::fs::read_to_string(&log).unwrap_or_default();
            assert!(!calls.is_empty(), "{args:?}: no Keychain call");
            for call in calls.lines() {
                let service = call.split(' ').skip_while(|a| *a != "-s").nth(1);
                assert_eq!(service, Some("ai.hyperme.test-seeder"), "{args:?}: {call}");
            }
            if args[0] == "sign-in" {
                assert!(result.is_ok(), "{args:?}: {result:?}");
                assert_eq!(calls.lines().count(), 2, "{args:?}");
            } else {
                assert_eq!(
                    result.unwrap_err(),
                    (1, "refused: not signed in: run sign-in first".to_owned()),
                    "{args:?}"
                );
                assert!(rig.google.requests().is_empty(), "{args:?}");
            }
        }
        rig.google.assert_clean();
    }

    /// `gmail.modify` covers sending in Google's own words, so the scopes are pinned: never
    /// the send or full mail scope, and none of the app preset's mail or calendar-read scopes
    /// (`calendar.events` is the app's optional add-events scope too, by the plan's choice).
    #[test]
    fn ac7_the_seeder_asks_for_no_send_or_full_mail_scope_nor_the_apps_mail_scopes() {
        assert_eq!(
            SCOPES,
            [
                "https://www.googleapis.com/auth/gmail.modify",
                "https://www.googleapis.com/auth/calendar.events",
            ]
        );
        let registry = hyperme_core::registry::Registry::load(None, &[]).expect("presets");
        let google = registry
            .connectors()
            .iter()
            .find(|c| c.id == "google")
            .expect("the google preset");
        let mut refused: Vec<String> = vec![
            "https://www.googleapis.com/auth/gmail.send".to_owned(),
            "https://mail.google.com/".to_owned(),
        ];
        for id in ["gmail", "calendar"] {
            let server = google.server(id).expect(id);
            refused.extend(server.scopes.iter().cloned());
            if id == "gmail" {
                refused.extend(server.optional_scopes.values().flatten().cloned());
            }
        }
        assert!(refused.contains(&"https://www.googleapis.com/auth/gmail.readonly".to_owned()));
        for scope in SCOPES {
            assert!(!refused.iter().any(|r| r == scope), "{scope}");
        }
    }

    /// The dev copy's account key in its shared item, as the app names one.
    const DEV_ACCOUNT: &str = "google:test";

    /// What the mail search answers on a seeded account: a mail as `seed` makes it, its subject with no
    /// mark in it, dated now since old mail is not kept.
    fn seeded_threads() -> Value {
        let mut threads = hyperme_standin::google::search_threads();
        let mail = &mut threads["threads"][1]["messages"][0];
        let now_ms = UtcDateTime::now().unix_timestamp() * 1_000;
        mail["internalDate"] = json!(now_ms.to_string());
        mail["subject"] = json!("Lunch on Thursday?");
        threads
    }

    /// The connector check's world: the seeder signed in (its own fake OAuth server), the dev
    /// copy's grant on a second fake OAuth server, and Google's Gmail and Calendar MCP servers
    /// as fakes that accept only the dev grant's tokens. The fake MCP answers are the shared
    /// ones of `hyperme_standin::google`, with the draft and event the check makes.
    struct CheckRig {
        rig: Rig,
        dev: FakeOAuth,
        gmail: hyperme_standin::FakeMcp,
        calendar: hyperme_standin::FakeMcp,
        endpoints: Endpoints,
        /// The dev copy's shared Keychain item, as JSON.
        dev_keys: Value,
    }

    impl CheckRig {
        async fn new() -> CheckRig {
            use hyperme_standin::{FakeMcp, google};
            let rig = Rig::new(TEST).await.signed_in().await;
            let dev = FakeOAuth::start().await;
            dev.set_token_prefix("dev");
            dev.require_client("dev-client");
            rig.google.also_accept(dev.clone());
            let accept = {
                let dev = dev.clone();
                Arc::new(move |t: &str| dev.issued_access_tokens().iter().any(|i| i == t))
            };
            let gmail = FakeMcp::start_stateless(accept.clone()).await;
            let calendar = FakeMcp::start_stateless(accept).await;
            gmail.answer_tool("search_threads", &seeded_threads().to_string());
            gmail.answer_tool(
                "create_draft",
                &google::create_draft("draft-check-1").to_string(),
            );
            gmail.answer_tool(
                "get_thread",
                &json!({"messages": [{"plaintextBody": "Invented text."}]}).to_string(),
            );
            let title = check_title();
            let event = event_title();
            calendar.set_answer(&google::list_events(&[("event-check-1", &event)]).to_string());
            calendar.answer_tool(
                "create_event",
                &google::create_event("event-check-1", &event).to_string(),
            );
            rig.google.add_draft("draft-check-1", &title);
            rig.google
                .add_event_with_id("event-check-1", json!({ "summary": event }));
            let endpoints = Endpoints {
                auth_url: rig.oauth.auth_url(),
                token_url: rig.oauth.token_url(),
                gmail: rig.google.gmail_url(),
                calendar: rig.google.calendar_url(),
                dev_oauth: Some((dev.auth_url(), dev.token_url())),
                mcp: vec![
                    ("gmail".to_owned(), gmail.url().to_owned()),
                    ("calendar".to_owned(), calendar.url().to_owned()),
                ],
            };
            // The dev copy's own sign-in, as the app makes it, gives the refresh token.
            let signing = Memory::default();
            let oauth = OAuthClient::new(OAuthConfig {
                auth_url: dev.auth_url(),
                token_url: dev.token_url(),
                revoke_url: None,
                client_id: "dev-client".to_owned(),
                client_secret: Some("dev-secret".to_owned()),
                extra_auth_params: Vec::new(),
            });
            oauth
                .sign_in(
                    &AllowingBrowser,
                    &signing,
                    DEV_ACCOUNT,
                    &["gmail"],
                    DEFAULT_LISTEN_TIMEOUT,
                )
                .await
                .expect("the dev copy's sign-in");
            let dev_keys = json!({
                "google-client": json!({"client_id": "dev-client", "client_secret": "dev-secret"})
                    .to_string(),
                DEV_ACCOUNT: signing.get(DEV_ACCOUNT).unwrap().unwrap(),
            });
            CheckRig {
                rig,
                dev,
                gmail,
                calendar,
                endpoints,
                dev_keys,
            }
        }

        /// The dev store with the shared item already read; its Keychain program finds nothing.
        fn dev_store(&self) -> Arc<DevStore> {
            let keys = OnceLock::new();
            let _ = keys.set(self.dev_keys.as_object().unwrap().clone());
            Arc::new(DevStore {
                keychain: Keychain::new(DEV_SERVICE, "false"),
                keys,
                kept: Mutex::default(),
            })
        }

        async fn check_with(
            &self,
            env: &Env,
            record: Option<&str>,
        ) -> Result<(Out, bool), Failure> {
            run_check(
                DEV_ACCOUNT,
                record,
                env,
                &self.rig.store,
                self.dev_store(),
                &self.endpoints,
            )
            .await
        }

        async fn check(&self) -> Result<(Out, bool), Failure> {
            self.check_with(&env(Some(TEST), Some(OWNER)), None).await
        }
    }

    fn bearer_of(rig: &CheckRig, request_start: &str) -> Vec<String> {
        rig.rig
            .google
            .requests_with_bearer()
            .into_iter()
            .filter(|(r, _)| r.starts_with(request_start))
            .map(|(_, b)| b)
            .collect()
    }

    /// AC-7, AC-11 (issue #884): `check` runs the app's path with the dev copy's grant (the mail
    /// pull with the preset's arguments, the calendar pull, a draft to the test account itself,
    /// a guestless event found again by the calendar pull), and removes the draft and the event
    /// with the seeder's own grant only. GitHub and Linear are listed "not set up".
    #[tokio::test]
    async fn ac7_check_runs_the_apps_path_and_removes_only_with_the_seeders_grant() {
        let rig = CheckRig::new().await;
        let (out, passed) = rig.check().await.expect("check");
        assert!(passed, "{:?}", out.0);
        for line in [
            "seeder signed in as the test account: yes",
            "dev copy signed in as the test account: yes",
            "mail pull lists the seeded mail: yes",
            "the sender of a mail holds a name: yes",
            "agent's mail search finds the seeded mail: yes",
            "agent gets the sender's name: yes",
            "agent opens a mail and gets its text: yes",
            "calendar pull: yes",
            "draft made: yes",
            "draft has its thread: yes",
            "mail search for drafts answers in its usual form: yes",
            "draft found with its exact title (seeder's grant): yes",
            "draft removed (seeder's grant): yes",
            "event made: yes",
            "event found by the calendar pull: yes",
            "event found by its words, in both orders: yes",
            "event with \"Lucía\" found by \"lucia\": yes",
            "event found with its exact title (seeder's grant): yes",
            "event removed (seeder's grant): yes",
            "answers compared with the committed shapes: 10",
            "shape differences: 0",
            "github: not set up",
            "linear: not set up",
        ] {
            assert!(out.0.contains(&line.to_owned()), "{line}: {:?}", out.0);
        }
        let printed = out.0.join("\n");
        for planted in [
            "draft-check-1",
            "event-check-1",
            TEST,
            "dev-secret",
            "dev-access",
            "Rivera",
            "Lunch",
            MARK,
        ] {
            assert!(!printed.contains(planted), "AC-4: {planted}");
        }
        assert_eq!(
            rig.gmail.calls(),
            [
                "search_threads",
                "search_threads",
                "get_thread",
                "create_draft",
                "search_threads"
            ]
        );
        // Spec 922 R-16: the agent's search is over all the mail, a word with a mark of its own between our quotes.
        let agents = &rig.gmail.arguments()[1];
        assert_eq!(agents["query"], "lunch on \"thursday?\" newer_than:31d");
        assert_eq!(agents["pageSize"], 25);
        let search = &rig.gmail.arguments()[4];
        assert_eq!(
            search["query"],
            format!("in:draft subject:\"{}\"", check_title())
        );
        assert_eq!(
            rig.calendar.calls(),
            [
                "list_events",
                "create_event",
                "list_events",
                "list_events",
                "list_events",
                "list_events"
            ]
        );
        // Spec 922 R-16: the agent's searches carry the words and an order; the pulls neither.
        let asked: Vec<(Value, Value)> = rig
            .calendar
            .arguments()
            .iter()
            .map(|args| (args["fullText"].clone(), args["orderBy"].clone()))
            .collect();
        assert_eq!(asked[2], (Value::Null, Value::Null));
        assert_eq!(asked[3], (json!(CHECK_WORDS), json!("startTimeDesc")));
        assert_eq!(asked[4], (json!(CHECK_WORDS), json!("startTime")));
        assert_eq!(asked[5].0, "lucia");
        assert!(rig.calendar.arguments()[1]["summary"] == event_title());
        // Google takes only a range that starts before it ends, and the event's midday is in each.
        let noon = rig.calendar.arguments()[1]["startTime"].clone();
        let asked = rig.calendar.arguments().into_iter().enumerate();
        for (_, range) in asked.filter(|(at, _)| *at != 1) {
            let time = |key: &str| range[key].as_str().unwrap().to_owned();
            let noon = noon.as_str().unwrap().to_owned();
            assert!(
                time("startTime") < noon && noon < time("endTime"),
                "{range}"
            );
        }
        let connector = google_connector(&rig.endpoints).unwrap();
        let mail = pull_into(&connector, "mail").unwrap();
        let pulled = &rig.gmail.arguments()[0];
        for (key, value) in &mail.args {
            assert_eq!(&pulled[key], value, "{key}");
        }
        assert_eq!(search["view"], mail.args["view"]);
        let draft = &rig.gmail.arguments()[3];
        assert_eq!(draft["to"], json!([TEST]));
        assert_eq!(draft["subject"], check_title());
        assert!(draft.get("cc").is_none() && draft.get("bcc").is_none());
        let event = &rig.calendar.arguments()[1];
        assert_eq!(event["notificationLevel"], "NONE");
        assert!(event.get("attendees").is_none() && event.get("attendeeEmails").is_none());

        assert_eq!(rig.rig.google.deleted_drafts(), ["draft-check-1"]);
        assert_eq!(rig.rig.google.deleted_events(), ["event-check-1"]);
        let seeder = rig.rig.oauth.issued_access_tokens();
        for bearer in [
            bearer_of(&rig, "DELETE"),
            bearer_of(&rig, "GET /gmail/v1/users/me/drafts"),
        ]
        .concat()
        {
            assert!(seeder.contains(&bearer), "{bearer}");
        }
        assert_eq!(bearer_of(&rig, "DELETE").len(), 2);
        let dev = rig.dev.issued_access_tokens();
        for header in [rig.gmail.auth_headers(), rig.calendar.auth_headers()].concat() {
            let token = header.trim_start_matches("Bearer ").to_owned();
            assert!(dev.contains(&token), "{header}");
        }
        assert!(rig.rig.oauth.revoked().is_empty() && rig.dev.revoked().is_empty());
        rig.rig.google.assert_clean();
    }

    /// AC-2 (issue #884): a dev grant on another account is refused after the profile read and
    /// before any MCP call or write.
    #[tokio::test]
    async fn ac2_check_refuses_a_dev_grant_on_another_account_before_any_mcp_call() {
        let rig = CheckRig::new().await;
        rig.rig.google.set_also_email(OTHER);
        assert_eq!(
            rig.check().await.unwrap_err(),
            Failure::Refused("the dev copy's account is not HYPERME_TEST_ACCOUNT")
        );
        assert!(rig.gmail.calls().is_empty() && rig.calendar.calls().is_empty());
        assert!(rig.rig.google.writes().is_empty());
        rig.rig.google.set_also_email(TEST);
        rig.rig.google.set_email(OTHER);
        assert!(rig.check().await.is_err());
        assert!(rig.gmail.calls().is_empty() && rig.calendar.calls().is_empty());
    }

    /// AC-7 (issue #884): only an item titled exactly as the check's own is removed: a seeded
    /// item (the shared `hyperme-test` prefix) and an unmarked one are left alone.
    #[tokio::test]
    async fn ac7_check_removes_nothing_without_the_mark() {
        let rig = CheckRig::new().await;
        let google = &rig.rig.google;
        // The ids the fakes answer now point at the user's own draft and event.
        google.add_draft("draft-user", &format!("{MARK}: invented seeded item"));
        let seeded = format!("{MARK}: invented seeded event");
        google.add_event_with_id("event-user", json!({ "summary": seeded }));
        rig.gmail.answer_tool(
            "create_draft",
            &hyperme_standin::google::create_draft("draft-user").to_string(),
        );
        rig.calendar.answer_tool(
            "create_event",
            &hyperme_standin::google::create_event("event-user", &seeded).to_string(),
        );
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed);
        assert!(
            out.0
                .contains(&"draft found with its exact title (seeder's grant): no".to_owned())
        );
        assert!(
            out.0
                .contains(&"event found with its exact title (seeder's grant): no".to_owned())
        );
        assert!(
            out.0
                .contains(&"event found by the calendar pull: no".to_owned())
        );
        assert!(left_said(&out));
        assert!(google.deleted_drafts().is_empty() && google.deleted_events().is_empty());
        google.assert_clean();
    }

    fn left_said(out: &Out) -> bool {
        out.0
            .contains(&"an item may be left in the test account".to_owned())
    }

    /// AC-7 (issue #884): the title must match exactly: one in other letter case, or inside a
    /// longer title, is not the check's own, for the draft and for the event.
    #[tokio::test]
    async fn ac7_a_title_in_other_case_or_inside_another_is_not_removed() {
        let upper = check_title().to_uppercase();
        let inside = format!("Re: {}", check_title());
        for (draft, event) in [(&upper, &inside), (&inside, &upper)] {
            let rig = CheckRig::new().await;
            let google = &rig.rig.google;
            google.add_draft("draft-other", draft);
            google.add_event_with_id("event-other", json!({ "summary": event }));
            rig.gmail.answer_tool(
                "create_draft",
                &hyperme_standin::google::create_draft("draft-other").to_string(),
            );
            rig.calendar.answer_tool(
                "create_event",
                &hyperme_standin::google::create_event("event-other", event).to_string(),
            );
            let (out, passed) = rig.check().await.expect("check");
            assert!(!passed && left_said(&out), "{:?}", out.0);
            assert!(google.deleted_drafts().is_empty(), "{draft}");
            assert!(google.deleted_events().is_empty(), "{event}");
        }
    }

    /// AC-7 (issue #884): a draft alone, or an event alone, that is not removed is enough
    /// for the output to say an item may be left.
    #[tokio::test]
    async fn ac7_one_item_left_alone_is_said() {
        let seeded = format!("{MARK}: invented seeded item");
        let rig = CheckRig::new().await;
        rig.rig.google.add_draft("draft-other", &seeded);
        rig.gmail.answer_tool(
            "create_draft",
            &hyperme_standin::google::create_draft("draft-other").to_string(),
        );
        let (out, _) = rig.check().await.expect("check");
        assert!(
            out.0
                .contains(&"event removed (seeder's grant): yes".to_owned())
        );
        assert!(left_said(&out), "draft alone: {:?}", out.0);

        let rig = CheckRig::new().await;
        rig.rig
            .google
            .add_event_with_id("event-other", json!({ "summary": seeded }));
        rig.calendar.answer_tool(
            "create_event",
            &hyperme_standin::google::create_event("event-other", &seeded).to_string(),
        );
        let (out, _) = rig.check().await.expect("check");
        assert!(
            out.0
                .contains(&"draft removed (seeder's grant): yes".to_owned())
        );
        assert!(left_said(&out), "event alone: {:?}", out.0);
    }

    /// AC-7 (issue #884, D14): a `create_draft` answer with an empty `threadId` fails the check.
    #[tokio::test]
    async fn ac7_a_draft_with_an_empty_thread_id_fails_the_check() {
        let rig = CheckRig::new().await;
        let mut answer = hyperme_standin::google::create_draft("draft-check-1");
        answer["threadId"] = json!("");
        rig.gmail.answer_tool("create_draft", &answer.to_string());
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed);
        assert!(
            out.0.contains(&"draft has its thread: no".to_owned()),
            "{:?}",
            out.0
        );
        assert!(
            out.0
                .contains(&"draft removed (seeder's grant): yes".to_owned())
        );
    }

    /// AC-7 (issue #884): an empty mail pull fails: the test account always holds the seeded mail.
    #[tokio::test]
    async fn ac7_an_empty_pull_fails_the_check() {
        let rig = CheckRig::new().await;
        rig.gmail.answer_tool("search_threads", "{}");
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed);
        assert!(
            out.0
                .contains(&"mail pull lists the seeded mail: no".to_owned()),
            "{:?}",
            out.0
        );
    }

    /// AC-7 (issue #884): Google's mail search leaves drafts out, so a draft it does not list is said
    /// and fails nothing; an answer in another form does fail.
    #[tokio::test]
    async fn ac7_a_draft_the_mail_search_leaves_out_fails_nothing() {
        let rig = CheckRig::new().await;
        let mut inbox = seeded_threads();
        let threads = inbox["threads"].as_array_mut().unwrap();
        threads.retain(|t| t["id"] != "thread-fake-2");
        rig.gmail.answer_tool("search_threads", &inbox.to_string());
        let (out, passed) = rig.check().await.expect("check");
        assert!(passed, "{:?}", out.0);
        assert!(
            out.0
                .contains(&"mail search lists the draft: no".to_owned())
        );

        let rig = CheckRig::new().await;
        rig.gmail
            .answer_tool("search_threads", r#"{"threads": "none"}"#);
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed);
        assert!(
            out.0
                .contains(&"mail search for drafts answers in its usual form: no".to_owned()),
            "{:?}",
            out.0
        );
    }

    /// AC-7 (issue #884): a mail pull or a calendar pull that fails is reported "no".
    #[tokio::test]
    async fn ac7_a_failed_pull_fails_the_check() {
        let rig = CheckRig::new().await;
        rig.gmail.fail_next(1000);
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed);
        assert!(
            out.0
                .contains(&"mail pull lists the seeded mail: no".to_owned()),
            "{:?}",
            out.0
        );
        assert!(out.0.contains(&"calendar pull: yes".to_owned()));

        let rig = CheckRig::new().await;
        rig.calendar.fail_next(1000);
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed);
        assert!(
            out.0.contains(&"calendar pull: no".to_owned()),
            "{:?}",
            out.0
        );
        assert!(
            out.0
                .contains(&"mail pull lists the seeded mail: yes".to_owned())
        );
    }

    /// AC-7 (issue #884): a removal that fails is reported "no", and the output says an item
    /// may be left in the test account.
    #[tokio::test]
    async fn ac7_a_failed_removal_says_an_item_may_be_left() {
        let rig = CheckRig::new().await;
        rig.rig.google.fail_deletes();
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed && left_said(&out), "{:?}", out.0);
        assert!(
            out.0
                .contains(&"draft removed (seeder's grant): no".to_owned())
        );
        assert!(
            out.0
                .contains(&"event removed (seeder's grant): no".to_owned())
        );
    }

    /// AC-5, AC-2 (issue #884): the check refuses to run while HYPERME_OWNER_ACCOUNTS is unset
    /// or empty, and through `cli` a check that did not run exits 3, not 1.
    #[cfg(unix)]
    #[tokio::test]
    async fn ac5_without_owner_accounts_the_check_does_not_run_and_exits_3() {
        let rig = CheckRig::new().await;
        for owners in [None, Some(""), Some(" , ")] {
            assert_eq!(
                rig.check_with(&env(Some(TEST), owners), None)
                    .await
                    .unwrap_err(),
                Failure::Refused("HYPERME_OWNER_ACCOUNTS is not set or empty"),
                "{owners:?}"
            );
        }
        assert!(rig.gmail.calls().is_empty() && rig.calendar.calls().is_empty());
        let program = fake_security("not-run");
        let _cleanup = Cleanup(program.parent().unwrap().to_owned());
        let program: &'static str =
            Box::leak(program.to_str().unwrap().to_owned().into_boxed_str());
        let args: Vec<String> = ["check", DEV_ACCOUNT]
            .iter()
            .map(|a| (*a).to_owned())
            .collect();
        let (code, _) = cli(
            &args,
            &env(Some(TEST), None),
            &AllowingBrowser,
            &rig.endpoints,
            program,
        )
        .await
        .unwrap_err();
        assert_eq!(code, NOT_RUN);
        assert_ne!(NOT_RUN, 1);
    }

    /// AC-7 (issue #884): an id the seeder would not put in a path, or an answer with no id,
    /// counts as nothing made that can be found again: the check fails, says an item may be
    /// left, and nothing is read or removed.
    #[tokio::test]
    async fn ac7_an_unusable_id_fails_the_check_and_removes_nothing() {
        let rig = CheckRig::new().await;
        rig.gmail.answer_tool(
            "create_draft",
            &hyperme_standin::google::create_draft("../messages/x").to_string(),
        );
        let mut no_id = hyperme_standin::google::create_event("x", &check_title());
        no_id.as_object_mut().unwrap().remove("id");
        rig.calendar.answer_tool("create_event", &no_id.to_string());
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed);
        assert!(out.0.contains(&"draft made: no".to_owned()), "{:?}", out.0);
        assert!(out.0.contains(&"event made: no".to_owned()));
        assert!(left_said(&out));
        assert!(rig.rig.google.deleted_drafts().is_empty());
        assert!(bearer_of(&rig, "GET /gmail/v1/users/me/drafts").is_empty());
    }

    /// AC-5 (issue #884): a dev copy with no saved grant for the account stops the check with
    /// words about the dev copy, before any MCP call.
    #[tokio::test]
    async fn ac5_check_without_the_dev_grant_names_the_dev_copy() {
        let mut rig = CheckRig::new().await;
        rig.dev_keys.as_object_mut().unwrap().remove(DEV_ACCOUNT);
        assert_eq!(
            rig.check().await.unwrap_err(),
            Failure::Refused("the dev copy is not signed in to the test account")
        );
        assert!(rig.gmail.calls().is_empty() && rig.calendar.calls().is_empty());
    }

    /// AC-7 (issue #884): when Google asks for an approval, the check answers nothing itself;
    /// the step fails and the draft is not made.
    #[tokio::test]
    async fn ac7_check_never_answers_googles_approval_itself() {
        let rig = CheckRig::new().await;
        rig.gmail.add_script(hyperme_standin::Script::Approval {
            tool: "create_draft".to_owned(),
            count: 1,
        });
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed);
        assert!(out.0.contains(&"draft made: no".to_owned()));
        assert_eq!(
            rig.gmail
                .calls()
                .iter()
                .filter(|c| *c == "create_draft")
                .count(),
            1
        );
        assert!(rig.rig.google.deleted_drafts().is_empty());
    }

    /// AC-8 (issue #884): a key the committed shape lacks fails the check, and `--record`
    /// writes the live shapes and the difference as key names, never a value.
    #[tokio::test]
    async fn ac8_a_changed_shape_fails_the_check_and_is_recorded_without_values() {
        let rig = CheckRig::new().await;
        let mut answer = seeded_threads();
        answer["newKey"] = json!("planted-value-xyz");
        rig.gmail.answer_tool("search_threads", &answer.to_string());
        let dir = std::env::temp_dir().join(format!("hyperme-shapes-{}", std::process::id()));
        let _cleanup = Cleanup(dir.clone());
        let (out, passed) = rig
            .check_with(&env(Some(TEST), Some(OWNER)), dir.to_str())
            .await
            .expect("check");
        assert!(!passed);
        assert!(
            out.0.contains(&"shape differences: 1".to_owned()),
            "{:?}",
            out.0
        );
        assert!(
            out.0
                .contains(&"shapes written for a pull request: yes".to_owned())
        );
        let differences = std::fs::read_to_string(dir.join("differences.txt")).unwrap();
        assert_eq!(
            differences,
            "search_threads: newKey: string, not in the committed shape"
        );
        assert!(out.0.contains(&format!("difference: {differences}")));
        assert!(!out.0.join("\n").contains("planted-value-xyz"));
        let written = std::fs::read_to_string(dir.join("search_threads.json")).unwrap();
        assert!(written.contains("newKey") && !written.contains("planted-value-xyz"));
    }

    /// AC-4, AC-8 (issue #884): an object keyed by data is a difference, and its keys are neither
    /// printed nor written down.
    #[tokio::test]
    async fn ac8_a_key_that_is_data_is_never_said() {
        let rig = CheckRig::new().await;
        let mut answer = seeded_threads();
        answer["people"] = json!({"planted@example.com": {"19planted7": true}});
        answer["19planted8"] = json!(1);
        rig.gmail.answer_tool("search_threads", &answer.to_string());
        let dir = std::env::temp_dir().join(format!("hyperme-keys-{}", std::process::id()));
        let _cleanup = Cleanup(dir.clone());
        let (out, passed) = rig
            .check_with(&env(Some(TEST), Some(OWNER)), dir.to_str())
            .await
            .expect("check");
        assert!(!passed);
        assert!(
            out.0.contains(&"shape differences: 2".to_owned()),
            "{:?}",
            out.0
        );
        let mut said = out.0.join("\n");
        for file in ["differences.txt", "search_threads.json"] {
            said += &std::fs::read_to_string(dir.join(file)).unwrap();
        }
        assert!(
            said.contains("people") && !said.contains("planted"),
            "{said}"
        );
    }

    /// AC-8 (issue #884): keys that Google's page lists for a mail search pass, and the body it says
    /// a search never sends is a difference.
    #[tokio::test]
    async fn ac8_googles_documented_keys_pass_and_a_body_in_a_search_does_not() {
        let mut answer = seeded_threads();
        answer["threads"][1]["viewUrl"] = json!("https://mail.example/thread");
        answer["threads"][1]["messageCount"] = json!(1);
        let message = &mut answer["threads"][1]["messages"][0];
        message["id"] = json!("message-fake-3");
        message["date"] = json!("2026-12-11T09:00:00Z");
        message["toRecipients"] = json!(["fixtures-test@example.org"]);
        message["addressDisplayNames"] =
            json!([{"emailAddress": "sam.rivera@example.com", "displayName": "Sam Rivera"}]);
        let rig = CheckRig::new().await;
        rig.gmail.answer_tool("search_threads", &answer.to_string());
        let (out, passed) = rig.check().await.expect("check");
        assert!(passed, "{:?}", out.0);

        answer["threads"][1]["messages"][0]["plaintextBody"] = json!("Invented text.");
        let rig = CheckRig::new().await;
        rig.gmail.answer_tool("search_threads", &answer.to_string());
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed);
        assert!(
            out.0.contains(&"shape differences: 1".to_owned()),
            "{:?}",
            out.0
        );
    }

    /// AC-8 (issue #884): every answer of a tool is compared and recorded, not its last one alone: a new
    /// key that only the first calendar pull has fails the check.
    #[tokio::test]
    async fn ac8_a_new_key_in_the_first_answer_alone_fails_the_check() {
        let rig = CheckRig::new().await;
        let mut first = hyperme_standin::google::list_events(&[]);
        first["newKey"] = json!("planted-value-xyz");
        let text = json!({"type": "text", "text": first.to_string()});
        rig.calendar
            .script(vec![json!({"resultType": "complete", "content": [text]})]);
        let dir = std::env::temp_dir().join(format!("hyperme-first-{}", std::process::id()));
        let _cleanup = Cleanup(dir.clone());
        let (out, passed) = rig
            .check_with(&env(Some(TEST), Some(OWNER)), dir.to_str())
            .await
            .expect("check");
        assert!(!passed);
        assert!(
            out.0.contains(&"shape differences: 1".to_owned()),
            "{:?}",
            out.0
        );
        let written = std::fs::read_to_string(dir.join("list_events.json")).unwrap();
        assert!(written.contains("newKey") && !written.contains("planted-value-xyz"));
    }

    /// AC-8 (issue #884): a key the committed shape requires is missing from one answer: a difference.
    #[tokio::test]
    async fn ac8_a_missing_required_key_fails_the_check() {
        let rig = CheckRig::new().await;
        let mut answer = hyperme_standin::google::create_draft("draft-check-1");
        answer.as_object_mut().unwrap().remove("viewUrl");
        rig.gmail.answer_tool("create_draft", &answer.to_string());
        let (out, passed) = rig.check().await.expect("check");
        assert!(!passed);
        assert!(
            out.0.contains(&"shape differences: 1".to_owned()),
            "{:?}",
            out.0
        );
    }

    /// AC-11 (issue #884): a GitHub or Linear entry is never reported as passed: "not set up"
    /// without an account, "set up, no check yet" with one.
    #[tokio::test]
    async fn ac11_github_and_linear_are_never_reported_passed() {
        let rig = CheckRig::new().await;
        let mut with = env(Some(TEST), Some(OWNER));
        with.github_account = Some("invented-github".to_owned());
        with.linear_account = Some("  ".to_owned());
        let (out, _) = rig.check_with(&with, None).await.expect("check");
        assert!(out.0.contains(&"github: set up, no check yet".to_owned()));
        assert!(out.0.contains(&"linear: not set up".to_owned()));
        assert!(
            !out.0
                .iter()
                .any(|l| l.starts_with("github: yes") || l.starts_with("linear: yes"))
        );
    }

    /// AC-5 (issue #884): the dev store keeps a rotated or removed token in memory and never
    /// writes or deletes in its Keychain service.
    #[cfg(unix)]
    #[test]
    fn ac5_the_dev_store_never_writes_or_deletes_its_service() {
        let program = fake_security("dev-store");
        let dir = program.parent().unwrap().to_owned();
        let _cleanup = Cleanup(dir.clone());
        let program: &'static str =
            Box::leak(program.to_str().unwrap().to_owned().into_boxed_str());
        let store = dev_store_for(
            &Cmd::Check {
                account: DEV_ACCOUNT.to_owned(),
                record: None,
            },
            program,
        )
        .expect("a store for check");
        assert!(dev_store_for(&Cmd::Seed { dry_run: false }, program).is_none());
        store.set(DEV_ACCOUNT, "rotated").unwrap();
        assert_eq!(store.get(DEV_ACCOUNT).unwrap().as_deref(), Some("rotated"));
        store.delete(DEV_ACCOUNT).unwrap();
        assert_eq!(store.get(DEV_ACCOUNT).unwrap(), None);
        assert_eq!(store.get("google-client").unwrap(), None);
        let calls = std::fs::read_to_string(format!("{program}.log")).unwrap();
        assert!(!calls.is_empty());
        for call in calls.lines() {
            assert!(
                call.starts_with("find-generic-password -s ai.hyperme.connector.dev "),
                "{call}"
            );
        }
    }

    /// AC-5 (issue #884) through `cli`, the function `main` is one call into: `check` reads the
    /// dev copy's grant from `ai.hyperme.connector.dev` only by finds, never writes or deletes
    /// there even when Google rotates the refresh token, and never opens the installed app's
    /// `ai.hyperme.connector`; its other calls are under the seeder's own service.
    #[cfg(unix)]
    #[tokio::test]
    async fn ac5_check_through_cli_only_reads_the_dev_service() {
        let rig = CheckRig::new().await;
        rig.dev.rotate_refresh_tokens();
        let program = fake_security("check");
        let dir = program.parent().unwrap().to_owned();
        let _cleanup = Cleanup(dir.clone());
        let items = dir.join("items");
        std::fs::create_dir_all(&items).unwrap();
        let seeder = |account: &str| rig.rig.store.get(account).unwrap().unwrap();
        for (service, account, value) in [
            (SERVICE, CLIENT_ITEM, seeder(CLIENT_ITEM)),
            (SERVICE, TOKEN_ITEM, seeder(TOKEN_ITEM)),
            (DEV_SERVICE, SHARED_ITEM, rig.dev_keys.to_string()),
        ] {
            std::fs::write(items.join(format!("{service}__{account}")), value).unwrap();
        }
        let program: &'static str =
            Box::leak(program.to_str().unwrap().to_owned().into_boxed_str());
        let args: Vec<String> = ["check", DEV_ACCOUNT]
            .iter()
            .map(|a| (*a).to_owned())
            .collect();
        let out = cli(
            &args,
            &env(Some(TEST), Some(OWNER)),
            &AllowingBrowser,
            &rig.endpoints,
            program,
        )
        .await
        .expect("check through cli");
        assert!(
            out.0
                .contains(&"draft removed (seeder's grant): yes".to_owned())
        );
        let calls = std::fs::read_to_string(format!("{program}.log")).unwrap();
        let mut dev_finds = 0;
        for call in calls.lines() {
            let service = call.split(' ').skip_while(|a| *a != "-s").nth(1);
            match service {
                Some("ai.hyperme.connector.dev") => {
                    assert!(call.starts_with("find-generic-password "), "{call}");
                    dev_finds += 1;
                }
                Some("ai.hyperme.test-seeder") => {}
                other => panic!("{other:?}: {call}"),
            }
        }
        assert!(dev_finds >= 1);
        assert!(
            rig.dev.issued_refresh_tokens().len() >= 2,
            "a refresh rotated the token"
        );

        // A second run finds the draft already removed: the check fails, with exit code 1.
        let (code, words) = cli(
            &args,
            &env(Some(TEST), Some(OWNER)),
            &AllowingBrowser,
            &rig.endpoints,
            program,
        )
        .await
        .unwrap_err();
        assert_eq!(code, 1);
        assert!(words.ends_with("the connector check failed"), "{words}");
        assert!(
            words.contains("draft found with its exact title (seeder's grant): no"),
            "{words}"
        );
    }

    /// The guard the other tests rely on: the fake fails a test on a send, a permanent delete
    /// or a route the seeder has no business calling.
    #[tokio::test]
    async fn ac7_the_fake_flags_sends_and_permanent_deletes() {
        let rig = Rig::new(TEST).await;
        let http = reqwest::Client::new();
        let gmail = rig.google.gmail_url();
        for (method, url) in [
            (Method::POST, format!("{gmail}/messages/send")),
            (Method::POST, format!("{gmail}/drafts/send")),
            (Method::DELETE, format!("{gmail}/messages/msg0001")),
            (Method::POST, format!("{gmail}/messages/batchDelete")),
            (Method::POST, format!("{gmail}/messages/import")),
        ] {
            let _ = http.request(method, url).send().await;
        }
        assert_eq!(rig.google.forbidden().len(), 5);
    }

    #[tokio::test]
    async fn ac8_dry_runs_check_the_account_and_write_nothing() {
        let rig = Rig::new(TEST).await.signed_in().await;
        let out = rig
            .run(Cmd::Seed { dry_run: true })
            .await
            .expect("dry seed");
        assert!(rig.google.writes().is_empty());
        assert!(
            out.0
                .contains(&"signed in as the test account: yes".to_owned())
        );
        assert!(out.0.contains(&"mails that would be added: 3".to_owned()));
        assert!(out.0.contains(&"events that would be added: 2".to_owned()));
        assert!(
            out.0
                .contains(&"a real seed would refuse: run clean first: no".to_owned())
        );

        rig.run(Cmd::Seed { dry_run: false }).await.expect("seed");
        let writes = rig.google.writes().len();
        let out = rig
            .run(Cmd::Clean { dry_run: true })
            .await
            .expect("dry clean");
        assert_eq!(rig.google.writes().len(), writes);
        assert!(
            out.0
                .contains(&"mails that would move to the trash: 3".to_owned())
        );
        assert!(
            out.0
                .contains(&"events that would be deleted: 2".to_owned())
        );
        assert!(rig.google.trashed().is_empty());
    }

    #[test]
    fn subcommands_parse_and_anything_else_is_refused() {
        let args = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            parse_args(&args(&["seed", "--dry-run"])),
            Ok(Cmd::Seed { dry_run: true })
        );
        assert_eq!(
            parse_args(&args(&["clean"])),
            Ok(Cmd::Clean { dry_run: false })
        );
        for wrong in [
            &["seed", "--force"][..],
            &["send"],
            &[],
            &["clean", "--all"],
        ] {
            assert_eq!(parse_args(&args(wrong)), Err(USAGE), "{wrong:?}");
        }
    }
}
