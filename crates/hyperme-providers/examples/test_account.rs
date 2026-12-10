//! The test-account fixtures (T-3, pull request 1, of docs/plans/2026-12-10-test-system.md;
//! issue #856): puts a known set of invented mails and events into the project's **test** Google
//! account, and takes them out again, so hands-on steps and live checks have something to work
//! on without anyone sending mail by hand.
//!
//! ```text
//! cargo run -p hyperme-providers --example test_account -- sign-in <client.json>
//! cargo run -p hyperme-providers --example test_account -- seed [--dry-run]
//! cargo run -p hyperme-providers --example test_account -- clean [--dry-run]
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
//!
//! Scopes: `gmail.modify` (insert, labels, list, trash; it "does not allow immediate, permanent
//! deletion", [scopes](https://developers.google.com/workspace/gmail/api/auth/scopes)) and
//! `calendar.events`. No call sends mail: the tool has no code for any send endpoint.
//!
//! Output is counts and yes or no only: never an id, a subject, a sender or a token.

#[path = "support/keychain.rs"]
mod keychain;

use std::fmt;
use std::sync::Mutex;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE;
use hyperme_core::secrets::{SecretError, SecretStore};
use hyperme_providers::oauth::{
    Browser, DEFAULT_LISTEN_TIMEOUT, OAuthClient, OAuthConfig, OAuthError, SystemBrowser,
};
use keychain::Keychain;
use reqwest::{Method, Url};
use serde_json::{Map, Value, json};
use time::{Date, Duration, UtcDateTime};

/// This tool's own Keychain service; the only one it opens.
const SERVICE: &str = "ai.hyperme.test-seeder";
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
}

impl Endpoints {
    fn google() -> Self {
        Endpoints {
            auth_url: "https://accounts.google.com/o/oauth2/v2/auth".to_owned(),
            token_url: "https://oauth2.googleapis.com/token".to_owned(),
            gmail: "https://gmail.googleapis.com/gmail/v1/users/me".to_owned(),
            calendar: "https://www.googleapis.com/calendar/v3/calendars/primary/events".to_owned(),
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

/// What the tool prints: fixed labels with a number or a yes or no.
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
}

#[derive(Debug, PartialEq, Eq)]
enum Cmd {
    SignIn { client_file: String },
    Seed { dry_run: bool },
    Clean { dry_run: bool },
}

const USAGE: &str =
    "usage: test_account sign-in <client.json> | seed [--dry-run] | clean [--dry-run]";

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
        _ => Err(USAGE),
    }
}

/// The Keychain service a subcommand may open: this tool's own, for each of them.
fn service_for(cmd: &Cmd) -> &'static str {
    match cmd {
        Cmd::SignIn { .. } | Cmd::Seed { .. } | Cmd::Clean { .. } => SERVICE,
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

/// The two addresses the tool is run with.
struct Env {
    test_account: Option<String>,
    owner_accounts: Option<String>,
}

impl Env {
    fn from_process() -> Self {
        Env {
            test_account: std::env::var("HYPERME_TEST_ACCOUNT").ok(),
            owner_accounts: std::env::var("HYPERME_OWNER_ACCOUNTS").ok(),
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
        Cmd::SignIn { .. } => {}
    }
    Ok(out)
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
#[path = "../tests/fake_oauth/mod.rs"]
mod fake_oauth;

#[cfg(test)]
#[path = "../tests/fake_google/mod.rs"]
mod fake_google;

#[cfg(test)]
mod tests {
    //! Every test runs against the fake OAuth server and the fake Google server on loopback;
    //! no network, no key. Each names the criterion of issue #856 it proves.

    use super::fake_google::FakeGoogle;
    use super::fake_oauth::FakeOAuth;
    use super::*;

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
            .set_granted(super::fake_oauth::Granted::These(SCOPES[0].to_owned()));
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

    /// A fake `security` program: records each call's arguments up to `-a` (so no value is
    /// written down) in `<itself>.log`, finds no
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
        std::fs::write(
            &program,
            "#!/bin/sh\nfor a; do [ \"$a\" = -a ] && break; printf '%s ' \"$a\"; done >> \"$0.log\"\n\
             echo >> \"$0.log\"\n\
             case \"$1\" in find-generic-password) exit 44;; esac\nexit 0\n",
        )
        .unwrap();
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
