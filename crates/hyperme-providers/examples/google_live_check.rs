//! The live check of specs/97-google-connectors (slice 1 and AC-14), run by hand on the owner's
//! Mac with the owner's own Google account:
//!
//! ```text
//! cargo run -p hyperme-providers --example google_live_check
//! ```
//!
//! It reads the user's OAuth client from the Keychain (service `ai.hyperme.connector`, key
//! `google-client`, in its own item or in the app's shared item `HyperMe keys`), signs in through the system browser with the read scopes only, lists each
//! Google MCP server's tools on `/mcp/v1` and `/mcp/v1self`, runs the preset's two pulls, and
//! removes its sign-in. It prints names, argument names, shapes (keys), counts, yes/no and timings only:
//! never a token, an event, a mail, an address or any other content.
//!
//! Removing the sign-in deletes only the check's own Keychain entry (`google:livecheck`) and
//! does not revoke it at Google: Google's revoke ends the whole grant for the user and OAuth
//! client, not one token, so with the owner's own client and account it would also sign out his
//! installed HyperMe. `REVOKE=1` revokes as well.
//!
//! `SCHEMAS=1` also prints the input and output schemas of `list_events`, `search_threads`,
//! `get_thread` and `create_draft`. `LIST_ONLY=1` stops after the tool lists and removes its sign-in,
//! reading no mail and no event (specs/381-mail-triage, slice 1).
//!
//! `PROBE=1` prints the key names, never a value, of `search_threads` in each of Gmail's views
//! and of `list_events`. With `APP_ACCOUNT=` (or `APP_ACCOUNT=google:<label>`) it reuses the
//! installed app's own grant read-only instead of signing in: one Keychain read, nothing written
//! or deleted, no browser, never a revoke; it refuses every other mode.
//!
//! `VIEW_URL=1` (specs/381-mail-triage, slice 3) lists the mail pull once, reads its first thread
//! with `get_thread`, and prints only the outline of each `viewUrl` (addresses and ids masked)
//! and the names of any profile or send-as tools: nothing of the mail itself.
//!
//! Approvals (specs/166-gmail-approvals, slice 1, AC-15), with `KEEP=1` between runs:
//!
//! - `APPROVE=ask` runs the mail pull's list call on Gmail's `/mcp/v1` (or `URL=...`) and, when
//!   Google asks, shows its question and choices in the terminal (never its message) and sends
//!   the number typed (`SERVER=calendar` for the calendar pull on the preset's endpoint);
//! - `APPROVE=unattended` runs the same call answering nothing, then the calendar pull on the
//!   preset's endpoint, as the scheduler would.
//!
//! Calendar writes (specs/232-calendar, slice B1, R-32), with `KEEP=1` between runs:
//!
//! - `CALENDAR_WRITE=owned` (or `events`) signs in with the calendar read scopes and
//!   `calendar.events.owned` (or `calendar.events`), never the full `calendar` scope, without
//!   the sign-in's "Testing" revoke; prints the scopes Google granted (from `tokeninfo`) and the
//!   schemas of `create_event`, `get_event` and `delete_event` on `/mcp/v1self` and `/mcp/v1`;
//! - `EVENT_ARGS='{...}'` with it also calls `create_event` on `/mcp/v1self` with those
//!   arguments, prints the answer's shape, whether it has an id and a link (the link's host and
//!   path only), the start and end as sent back, and reads the event again with `get_event`;
//!   `EVENT_ARGS` may name no guests (`attendees`, `attendeeEmails`) and its
//!   `notificationLevel` is always `NONE`: a check never sends an invitation;
//! - `DESCRIBE=1` with it also prints Google's description and full input schema of
//!   `create_event` (Google's text, no user data);
//! - `DELETE_EVENT=<id>` with it calls `delete_event` on `/mcp/v1`, answering Google's approval
//!   in the terminal.

use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

use hyperme_core::approval::{Approval, ApprovalAsk, ApprovalFuture, Approver, Unattended};
use hyperme_core::config::Connectors;
use hyperme_core::connector_settings as cs;
use hyperme_core::connectors::{MemoryRequestLog, RequestLog};
use hyperme_core::schedule::Zone;
use hyperme_core::secrets::{SecretError, SecretStore};
use hyperme_core::sync::{self, MemoryEvents, MemoryMail, ToolCaller};
use hyperme_providers::mcp::{AccountAuth, McpCaller, RemoteServer};
use hyperme_providers::oauth::{DEFAULT_LISTEN_TIMEOUT, OAuthClient, SystemBrowser};
use hyperme_providers::setup;
use serde_json::Value;
use time::{UtcDateTime, UtcOffset};

const SERVICE: &str = "ai.hyperme.connector";
/// The calendar write scopes slice B1 may ask, narrowest first; the full `calendar` scope never.
const WRITE_SCOPES: [(&str, &str); 2] = [
    (
        "owned",
        "https://www.googleapis.com/auth/calendar.events.owned",
    ),
    ("events", "https://www.googleapis.com/auth/calendar.events"),
];
const ACCOUNT: &str = "google:livecheck";

/// The macOS Keychain through the `security` tool; values never reach the output.
#[derive(Debug)]
struct Keychain;

/// `APP_ACCOUNT=<key>` (for example `google:personal`): the check's account reads the installed
/// app's own grant from the shared item, read-only. Nothing is written to or deleted from the
/// Keychain: a refreshed token stays in this process, and the grant is never revoked, so the
/// installed app stays signed in. Without a value, the key names (never values) are listed.
fn app_account() -> Option<String> {
    std::env::var("APP_ACCOUNT").ok()
}

static IN_MEMORY: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The shared item, read from the Keychain once per run, so macOS asks at most once.
static SHARED: std::sync::OnceLock<Option<Value>> = std::sync::OnceLock::new();

fn shared_item() -> Result<Option<Value>, SecretError> {
    if let Some(cached) = SHARED.get() {
        return Ok(cached.clone());
    }
    let read = read_shared_item()?;
    let _ = SHARED.set(read.clone());
    Ok(read)
}

fn read_shared_item() -> Result<Option<Value>, SecretError> {
    let out = Command::new("security")
        .args([
            "find-generic-password",
            "-s",
            SERVICE,
            "-a",
            "HyperMe keys",
            "-w",
        ])
        .output()
        .map_err(|e| SecretError(e.to_string()))?;
    if !out.status.success() {
        return Ok(None);
    }
    serde_json::from_slice(&out.stdout)
        .map(Some)
        .map_err(|_| SecretError("the shared keychain item is not readable".into()))
}

impl SecretStore for Keychain {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        if let (true, Some(app)) = (account == ACCOUNT, app_account()) {
            if let Some(token) = IN_MEMORY.lock().unwrap_or_else(|p| p.into_inner()).clone() {
                return Ok(Some(token));
            }
            let keys = shared_item()?.unwrap_or(Value::Null);
            if app.is_empty() {
                let names: Vec<&String> = keys
                    .as_object()
                    .map(|m| m.keys().filter(|k| k.starts_with("google:")).collect())
                    .unwrap_or_default();
                println!("app Google accounts in the shared item: {}", names.len());
                // One Google account: use it, so the Keychain is asked only once.
                return Ok(match names.as_slice() {
                    [only] => keys[only.as_str()].as_str().map(str::to_owned),
                    _ => None,
                });
            }
            if !app.starts_with("google:") {
                return Ok(None);
            }
            return Ok(keys[app.as_str()].as_str().map(str::to_owned));
        }
        let out = Command::new("security")
            .args(["find-generic-password", "-s", SERVICE, "-a", account, "-w"])
            .output()
            .map_err(|e| SecretError(e.to_string()))?;
        if out.status.success() {
            return Ok(Some(
                String::from_utf8_lossy(&out.stdout).trim_end().to_owned(),
            ));
        }
        // The app keeps all of a service's keys in one item (hyperme-platform's keychain.rs);
        // macOS may ask once before this tool may read it.
        let Some(keys) = shared_item()? else {
            return Ok(None);
        };
        Ok(keys[account].as_str().map(str::to_owned))
    }

    fn set(&self, account: &str, value: &str) -> Result<(), SecretError> {
        // With APP_ACCOUNT nothing is ever written to the Keychain.
        if app_account().is_some() {
            if account == ACCOUNT {
                *IN_MEMORY.lock().unwrap_or_else(|p| p.into_inner()) = Some(value.to_owned());
            }
            return Ok(());
        }
        let status = Command::new("security")
            .args([
                "add-generic-password",
                "-U",
                "-s",
                SERVICE,
                "-a",
                account,
                "-w",
                value,
            ])
            .output()
            .map_err(|e| SecretError(e.to_string()))?
            .status;
        status
            .success()
            .then_some(())
            .ok_or_else(|| SecretError("could not save to the keychain".to_owned()))
    }

    fn delete(&self, account: &str) -> Result<(), SecretError> {
        // With APP_ACCOUNT nothing is ever deleted from the Keychain.
        if app_account().is_some() {
            if account == ACCOUNT {
                *IN_MEMORY.lock().unwrap_or_else(|p| p.into_inner()) = None;
            }
            return Ok(());
        }
        let _ = Command::new("security")
            .args(["delete-generic-password", "-s", SERVICE, "-a", account])
            .output();
        Ok(())
    }
}

/// The Mac's zone for the pull window; Madrid in winter.
struct Local;

impl Zone for Local {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        // Madrid in November; the check only needs the right day.
        UtcOffset::from_hms(1, 0, 0).unwrap_or(UtcOffset::UTC)
    }
}

/// A JSON schema's outline: property names, types and enums, nested; schemas hold no user data.
fn schema_outline(schema: &Value) -> String {
    let kind = schema.get("type").and_then(Value::as_str).unwrap_or("");
    let enums = schema
        .get("enum")
        .and_then(Value::as_array)
        .map(|e| {
            format!(
                " enum{:?}",
                e.iter().filter_map(Value::as_str).collect::<Vec<_>>()
            )
        })
        .unwrap_or_default();
    if let Some(props) = schema.get("properties").and_then(Value::as_object) {
        let inner: Vec<String> = props
            .iter()
            .map(|(k, v)| format!("{k}: {}", schema_outline(v)))
            .collect();
        return format!("{{{}}}", inner.join(", "));
    }
    if let Some(items) = schema.get("items") {
        return format!("[{}]", schema_outline(items));
    }
    if let Some(r) = schema.get("$ref").and_then(Value::as_str) {
        return format!("ref {r}");
    }
    format!("{kind}{enums}")
}

/// Key names only, at every depth (the first item of each list, with the list's length), never
/// a value: what the probe prints of an answer that may hold mail.
fn keys_deep(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let keys: Vec<String> = map
                .iter()
                .map(|(k, v)| match v {
                    Value::Object(_) | Value::Array(_) => format!("{k}: {}", keys_deep(v)),
                    _ => k.clone(),
                })
                .collect();
            format!("{{{}}}", keys.join(", "))
        }
        Value::Array(list) => format!(
            "[{} items; first: {}]",
            list.len(),
            list.first().map_or("-".to_owned(), keys_deep)
        ),
        _ => "value".to_owned(),
    }
}

/// The keys of a JSON value's shape, never its values.
fn shape(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let keys: Vec<String> = map.keys().cloned().collect();
            format!("{{{}}}", keys.join(", "))
        }
        Value::Array(list) => format!(
            "[{} items; first: {}]",
            list.len(),
            list.first().map_or("-".to_owned(), shape)
        ),
        Value::String(_) => "string".to_owned(),
        Value::Number(_) => "number".to_owned(),
        Value::Bool(_) => "bool".to_owned(),
        Value::Null => "null".to_owned(),
    }
}

/// Asks in the terminal: prints the question and the choices, never the message (it may hold
/// mail details), and reads a number. Remembers the values offered and the one picked.
#[derive(Default)]
struct TerminalApprover {
    seen: std::sync::Mutex<Vec<(Vec<String>, Option<String>)>>,
}

impl Approver for TerminalApprover {
    fn answer(&self, ask: ApprovalAsk) -> ApprovalFuture<'_> {
        println!("\n{} asks: {}", ask.tool, ask.title);
        for (i, choice) in ask.choices.iter().enumerate() {
            println!("  {}. {} ({})", i + 1, choice.label, choice.value);
        }
        println!("Type a number and Enter (anything else answers nothing):");
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        let picked = line
            .trim()
            .parse::<usize>()
            .ok()
            .and_then(|n| ask.choices.get(n.wrapping_sub(1)))
            .map(|c| c.value.clone());
        let values = ask.choices.iter().map(|c| c.value.clone()).collect();
        self.seen.lock().unwrap().push((values, picked.clone()));
        Box::pin(std::future::ready(
            picked.map_or(Approval::NoAnswer, Approval::Choice),
        ))
    }
}

/// A tool's answer as JSON: its structured content, or its first text block, as McpCaller
/// reads it.
fn answer_json(result: &rmcp::model::CallToolResult) -> Value {
    result.structured_content.clone().unwrap_or_else(|| {
        result
            .content
            .iter()
            .find_map(|block| block.as_text().map(|t| t.text.clone()))
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null)
    })
}

/// The approval runs of AC-15: counts, choice values and timings only.
async fn approvals(
    mode: &str,
    google: &hyperme_core::registry::Connector,
    auth: Arc<AccountAuth>,
    log: Arc<MemoryRequestLog>,
) {
    // SERVER=calendar asks on the calendar pull instead of the mail pull.
    let id = std::env::var("SERVER").unwrap_or_else(|_| "gmail".to_owned());
    let gmail = google.server(&id).expect("server in the preset");
    let hyperme_core::registry::Transport::Http(preset_url) = &gmail.transport else {
        return;
    };
    // Gmail on /mcp/v1 (A-2); other servers on the preset's endpoint.
    let url = std::env::var("URL").unwrap_or_else(|_| {
        if id == "gmail" {
            preset_url.trim_end_matches("self").to_owned()
        } else {
            preset_url.clone()
        }
    });
    let pull = google
        .pulls
        .iter()
        .find(|p| p.server == id)
        .expect("pull for the server");
    let args = sync::expand_args(&pull.args, UtcDateTime::now(), &Local);
    let arguments = args.as_object().cloned();
    let remote = RemoteServer::new(
        &id,
        &url,
        auth.clone(),
        log.clone(),
        Arc::new(|| UtcDateTime::now().date()),
    );
    let terminal = TerminalApprover::default();
    let approver: &dyn Approver = if mode == "ask" {
        &terminal
    } else {
        &Unattended
    };
    let t = Instant::now();
    let result = remote
        .call_tool_with(
            &pull.tool,
            arguments,
            std::slice::from_ref(&pull.tool),
            approver,
        )
        .await;
    let ms = t.elapsed().as_millis();
    for (values, picked) in terminal.seen.lock().unwrap().iter() {
        println!("choices offered: {values:?}; picked: {picked:?}");
    }
    match result {
        Ok(result) => {
            let answer = answer_json(&result);
            let threads = answer
                .get("threads")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            let omitted = answer
                .get("omittedContent")
                .map(shape)
                .unwrap_or_else(|| "none".to_owned());
            // Requests sent, so a silent retry (R-2a) shows: 1 means no `input_required`.
            let requests = log
                .usage(ACCOUNT, UtcDateTime::now().date(), &id)
                .map_or(0, |u| u.calls);
            println!(
                "{mode} {url} {}: ok, {ms} ms, is_error {:?}, {threads} threads, omitted: {omitted}, requests so far: {requests}",
                pull.tool, result.is_error
            );
        }
        Err(e) => println!("{mode} {url} {}: {e} ({ms} ms)", pull.tool),
    }
    if mode != "unattended" {
        return;
    }
    let calendar = google.server("calendar").expect("calendar server");
    let hyperme_core::registry::Transport::Http(calendar_url) = &calendar.transport else {
        return;
    };
    let remote = RemoteServer::new(
        "calendar",
        calendar_url,
        auth,
        log,
        Arc::new(|| UtcDateTime::now().date()),
    );
    let pull = google
        .pulls
        .iter()
        .find(|p| p.server == "calendar")
        .expect("calendar pull");
    let args = sync::expand_args(&pull.args, UtcDateTime::now(), &Local);
    let t = Instant::now();
    match remote
        .call_tool_with(
            &pull.tool,
            args.as_object().cloned(),
            std::slice::from_ref(&pull.tool),
            &Unattended,
        )
        .await
    {
        Ok(result) => {
            let events = answer_json(&result)
                .get("events")
                .and_then(Value::as_array)
                .map_or(0, Vec::len);
            println!(
                "unattended {calendar_url} {}: ok, {} ms, {events} events",
                pull.tool,
                t.elapsed().as_millis()
            );
        }
        Err(e) => println!("unattended {calendar_url} {}: {e}", pull.tool),
    }
}

/// Ends a run that kept no sign-in. Google's revoke ends the whole grant for the user and OAuth
/// client, not one token, so with the owner's own client and account it would also sign out his
/// installed HyperMe. By default only the local test entry (`google:livecheck`) is deleted;
/// `REVOKE=1` revokes as well.
/// A link with what could name a person or a mail masked: a value with `@` becomes `<address>`,
/// `id` itself `<thread id>`, any other run of 12 or more letters and digits `<id>`. Host, path
/// words, `/u/<n>/` and query names stay, which is what the check needs (spec 381 slice 3).
fn link_outline(link: &str, id: &str) -> String {
    let link = if id.is_empty() {
        link.to_owned()
    } else {
        link.replace(id, "<thread id>")
    };
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        let decoded = word.replace("%40", "@");
        if decoded.contains('@') {
            out.push_str("<address>");
        } else if word.len() >= 12 && word.chars().all(|c| c.is_ascii_alphanumeric()) {
            out.push_str("<id>");
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in link.chars() {
        if "/?#&=".contains(c) {
            flush(&mut word, &mut out);
            out.push(c);
        } else {
            word.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// `VIEW_URL=1` (spec 381 slice 3): lists one thread id of the mail pull, reads that thread
/// with `get_thread` and prints only the outline of its `viewUrl` ([`link_outline`]), and the
/// names of the Gmail tools that may report the account's address. Nothing of the mail is
/// printed: no subject, sender, body or address.
async fn view_url(
    google: &hyperme_core::registry::Connector,
    auth: Arc<AccountAuth>,
    log: Arc<MemoryRequestLog>,
) {
    let gmail = google.server("gmail").expect("gmail in the preset");
    let hyperme_core::registry::Transport::Http(preset_url) = &gmail.transport else {
        return;
    };
    let url = preset_url.trim_end_matches("self").to_owned();
    let pull = google
        .pulls
        .iter()
        .find(|p| p.server == "gmail")
        .expect("mail pull");
    let remote = RemoteServer::new(
        "gmail",
        &url,
        auth,
        log,
        Arc::new(|| UtcDateTime::now().date()),
    );
    match remote.list_tools().await {
        Ok(tools) => {
            let names: Vec<String> = tools
                .iter()
                .map(|t| t.name.to_string())
                .filter(|n| n.contains("profile") || n.contains("send_as") || n.contains("alias"))
                .collect();
            println!("profile or send-as tools: {names:?}");
        }
        Err(e) => println!("tools/list failed: {e}"),
    }
    let terminal = TerminalApprover::default();
    let args = sync::expand_args(&pull.args, UtcDateTime::now(), &Local);
    let listed = remote
        .call_tool_with(
            &pull.tool,
            args.as_object().cloned(),
            std::slice::from_ref(&pull.tool),
            &terminal,
        )
        .await;
    let answer = match listed {
        Ok(result) => answer_json(&result),
        Err(e) => {
            println!("{}: {e}", pull.tool);
            return;
        }
    };
    let Some(id) = answer
        .get("threads")
        .and_then(Value::as_array)
        .and_then(|t| t.first())
        .and_then(|t| t.get("id"))
        .and_then(Value::as_str)
        .map(str::to_owned)
    else {
        println!("{}: no thread listed; nothing read", pull.tool);
        return;
    };
    if let Some(link) = answer["threads"][0].get("viewUrl").and_then(Value::as_str) {
        println!("search_threads viewUrl: {}", link_outline(link, &id));
    } else {
        println!("search_threads viewUrl: none");
    }
    let tool = pull.body_tool.as_deref().unwrap_or("get_thread");
    let mut args = serde_json::Map::new();
    args.insert(
        pull.body_arg
            .clone()
            .unwrap_or_else(|| "threadId".to_owned()),
        Value::String(id.clone()),
    );
    let read = remote
        .call_tool_with(tool, Some(args), &[tool.to_owned()], &terminal)
        .await;
    match read {
        Ok(result) => {
            let answer = answer_json(&result);
            match answer.get("viewUrl").and_then(Value::as_str) {
                Some(link) => println!("{tool} viewUrl: {}", link_outline(link, &id)),
                None => println!("{tool} viewUrl: none; answer keys {}", shape(&answer)),
            }
        }
        Err(e) => println!("{tool}: {e}"),
    }
    // The click check: Gmail's own address bar shows another kind of id, so the API's id is
    // printed for the person running the check to paste. An id, never content; do not record it.
    println!("\nthread id for the click check (do not record): {id}");
    println!("  A: https://mail.google.com/mail/?authuser=<this account's address>#all/{id}");
    println!("  B: https://mail.google.com/mail/u/<n>/#all/{id}");
}

async fn finish(oauth: &OAuthClient, store: &Keychain, mail: &MemoryMail) {
    if std::env::var("REVOKE").is_ok_and(|v| v == "1") {
        match setup::disconnect(oauth, store, mail, ACCOUNT).await {
            Ok(()) => println!("\ndisconnect (revoke + keychain): yes"),
            Err(e) => println!("\ndisconnect: {e}"),
        }
    } else {
        match store.delete(ACCOUNT) {
            Ok(()) => println!("\ntest sign-in removed from the keychain (not revoked)"),
            Err(e) => println!("\nremoving the test sign-in: {e}"),
        }
    }
}

/// The scopes Google granted the access token, from its `tokeninfo` endpoint (a POST, so the
/// token is not in a URL). Scope names only.
async fn granted_scopes(token: &str) -> String {
    let answer = reqwest::Client::new()
        .post("https://oauth2.googleapis.com/tokeninfo")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(format!("access_token={token}"))
        .send()
        .await;
    match answer {
        Ok(response) => match response.json::<Value>().await {
            Ok(info) => info
                .get("scope")
                .and_then(Value::as_str)
                .unwrap_or("(no scope in the answer)")
                .to_owned(),
            Err(e) => format!("(unreadable: {e})"),
        },
        Err(e) => format!("(tokeninfo failed: {e})"),
    }
}

/// An event's start or end as sent back: the keys, the `timeZone` and the `dateTime`, which for
/// the test event is a time chosen by the check, not content.
fn when(event: &Value, key: &str) -> String {
    let Some(at) = event.get(key) else {
        return format!("{key}: none");
    };
    format!(
        "{key}: shape {}, dateTime {:?}, date {:?}, timeZone {:?}",
        shape(at),
        at.get("dateTime").and_then(Value::as_str),
        at.get("date").and_then(Value::as_str),
        at.get("timeZone").and_then(Value::as_str)
    )
}

/// What an event answer says, without its content: the shape, id and link present, the link's
/// host and path (its `eid` query names the calendar's owner), start, end and the zone.
fn describe_event(label: &str, answer: &Value) {
    // Some tools wrap the event; take it out when they do.
    let event = answer.get("event").unwrap_or(answer);
    println!("{label}: answer shape {}", shape(answer));
    if !std::ptr::eq(event, answer) {
        println!("{label}: event shape {}", shape(event));
    }
    println!(
        "{label}: id present {}, id length {}",
        event.get("id").is_some(),
        event.get("id").and_then(Value::as_str).map_or(0, str::len)
    );
    let link = event.get("htmlLink").and_then(Value::as_str);
    let link_outline = link.map(|l| {
        let (base, query) = l.split_once('?').unwrap_or((l, ""));
        let keys: Vec<&str> = query
            .split('&')
            .filter_map(|kv| kv.split('=').next())
            .filter(|k| !k.is_empty())
            .collect();
        format!("{base} query keys {keys:?}")
    });
    println!("{label}: htmlLink {link_outline:?}");
    println!("{label}: {}", when(event, "start"));
    println!("{label}: {}", when(event, "end"));
    for key in [
        "timeZone",
        "status",
        "eventType",
        "attendees",
        "organizer",
        "creator",
    ] {
        if let Some(v) = event.get(key) {
            let shown = if key == "timeZone" || key == "status" || key == "eventType" {
                v.to_string()
            } else {
                shape(v)
            };
            println!("{label}: {key} {shown}");
        }
    }
}

/// The test event's arguments from `EVENT_ARGS`: a JSON object with no guests (`attendees`,
/// `attendeeEmails`), and `notificationLevel` `NONE`, set when missing and refused otherwise, so
/// the check can never send an invitation from the owner's calendar.
fn test_event_args(raw: &str) -> Result<Value, String> {
    let mut args: Value = serde_json::from_str(raw).map_err(|e| format!("not JSON: {e}"))?;
    let map = args.as_object_mut().ok_or("not a JSON object")?;
    for guests in ["attendees", "attendeeEmails"] {
        if map.contains_key(guests) {
            return Err(format!(
                "{guests} is not allowed: the test event has no guests"
            ));
        }
    }
    match map.get("notificationLevel") {
        None => {
            map.insert("notificationLevel".into(), Value::String("NONE".into()));
        }
        Some(Value::String(level)) if level == "NONE" => {}
        Some(_) => return Err("notificationLevel must be NONE".to_owned()),
    }
    Ok(args)
}

/// Slice B1 of specs/232-calendar: the calendar write scope, `create_event`'s schema and answer,
/// and the time zone. See the module comment.
async fn calendar_write(
    which: &str,
    google: &hyperme_core::registry::Connector,
    store: Arc<Keychain>,
    oauth: Arc<OAuthClient>,
    keep: bool,
) {
    let Some((_, write_scope)) = WRITE_SCOPES.iter().find(|(name, _)| *name == which) else {
        println!("CALENDAR_WRITE must be owned or events; the full calendar scope is never asked");
        return;
    };
    let mut scopes =
        hyperme_core::connector_setup::consent_scopes(google, &["calendar".to_owned()])
            .expect("calendar scopes");
    scopes.push((*write_scope).to_owned());
    let kept = store.get(ACCOUNT).ok().flatten().is_some();
    if kept {
        println!("reusing kept sign-in; scopes as granted below");
    } else {
        println!("scopes asked: {scopes:?}");
    }
    let started = Instant::now();
    let token = if kept {
        println!("reusing the kept sign-in");
        oauth
            .refresh(&*store, ACCOUNT)
            .await
            .map_err(|e| e.to_string())
    } else {
        let asked: Vec<&str> = scopes.iter().map(String::as_str).collect();
        // Straight to the OAuth sign-in: setup::sign_in_account revokes a client in "Testing",
        // and a revoke would end the owner's own grant.
        oauth
            .sign_in_detailed(
                &SystemBrowser,
                &*store,
                ACCOUNT,
                &asked,
                DEFAULT_LISTEN_TIMEOUT,
            )
            .await
            .map(|signed| signed.access)
            .map_err(|e| e.to_string())
    };
    let token = match token {
        Ok(token) => token,
        Err(e) => {
            println!(
                "sign-in: failed after {} ms: {e}",
                started.elapsed().as_millis()
            );
            return;
        }
    };
    println!("sign-in: yes, {} ms", started.elapsed().as_millis());
    println!("scopes granted: {}", granted_scopes(token.secret()).await);

    let auth = Arc::new(AccountAuth::new(oauth.clone(), store.clone(), ACCOUNT).with_token(token));
    let log = Arc::new(MemoryRequestLog::default());
    let calendar = google.server("calendar").expect("calendar server");
    let hyperme_core::registry::Transport::Http(self_url) = &calendar.transport else {
        return;
    };
    let full_url = self_url.trim_end_matches("self").to_owned();
    let remote = |url: &str| {
        RemoteServer::new(
            "calendar",
            url,
            auth.clone(),
            log.clone(),
            Arc::new(|| UtcDateTime::now().date()),
        )
    };
    for url in [self_url.as_str(), full_url.as_str()] {
        match remote(url).list_tools().await {
            Ok(tools) => {
                let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
                println!("\n{url}: tools {names:?}");
                for tool in &tools {
                    if !["create_event", "get_event", "delete_event"].contains(&tool.name.as_ref())
                    {
                        continue;
                    }
                    let schema = Value::Object((*tool.input_schema).clone());
                    println!("  {}: input {}", tool.name, schema_outline(&schema));
                    println!(
                        "    required {}",
                        schema.get("required").unwrap_or(&Value::Null)
                    );
                    if let Some(defs) = schema.get("$defs").and_then(Value::as_object) {
                        for (name, def) in defs {
                            println!("    input $defs.{name}: {}", schema_outline(def));
                        }
                    }
                    if let Some(out) = &tool.output_schema {
                        let out = Value::Object((**out).clone());
                        println!("    output {}", schema_outline(&out));
                    }
                    if let Some(a) = &tool.annotations {
                        println!(
                            "    read_only={:?} destructive={:?} idempotent={:?}",
                            a.read_only_hint, a.destructive_hint, a.idempotent_hint
                        );
                    }
                }
            }
            Err(e) => println!("\n{url}: tools/list failed: {e}"),
        }
    }

    // Google's tool descriptions, for the zone rules; they are Google's text, not user data.
    if std::env::var("DESCRIBE").is_ok_and(|v| v == "1")
        && let Ok(tools) = remote(self_url).list_tools().await
    {
        for tool in tools.iter().filter(|t| t.name == "create_event") {
            println!("\ncreate_event description: {:?}", tool.description);
            let schema = Value::Object((*tool.input_schema).clone());
            println!("create_event input schema: {schema:#}");
        }
    }

    if let Ok(raw) = std::env::var("EVENT_ARGS") {
        let args = match test_event_args(&raw) {
            Ok(args) => args,
            Err(why) => {
                println!("EVENT_ARGS refused: {why}");
                return;
            }
        };
        let t = Instant::now();
        let allow = ["create_event".to_owned(), "get_event".to_owned()];
        match remote(self_url)
            .call_tool_with(
                "create_event",
                args.as_object().cloned(),
                &allow,
                &Unattended,
            )
            .await
        {
            Ok(result) => {
                println!(
                    "\ncreate_event: {} ms, is_error {:?}",
                    t.elapsed().as_millis(),
                    result.is_error
                );
                let answer = answer_json(&result);
                if result.is_error == Some(true) || answer.is_null() {
                    // An error's text says why (a scope, a field); it holds no event content.
                    for block in &result.content {
                        if let Some(text) = block.as_text() {
                            println!("create_event text: {}", text.text);
                        }
                    }
                }
                describe_event("create_event", &answer);
                let event = answer.get("event").unwrap_or(&answer);
                if let Some(id) = event.get("id").and_then(Value::as_str) {
                    // Printed for the delete run only; never recorded.
                    println!("event id (for DELETE_EVENT, do not record): {id}");
                    let mut get = serde_json::Map::new();
                    get.insert("eventId".into(), Value::String(id.to_owned()));
                    if let Some(cal) = args.get("calendarId") {
                        get.insert("calendarId".into(), cal.clone());
                    }
                    match remote(self_url)
                        .call_tool_with("get_event", Some(get), &allow, &Unattended)
                        .await
                    {
                        Ok(result) => describe_event("get_event", &answer_json(&result)),
                        Err(e) => println!("get_event: {e}"),
                    }
                }
            }
            Err(e) => println!(
                "\ncreate_event: failed after {} ms: {e}",
                t.elapsed().as_millis()
            ),
        }
    }

    if let Ok(id) = std::env::var("DELETE_EVENT") {
        let mut args = serde_json::Map::new();
        args.insert("eventId".into(), Value::String(id));
        let allow = ["delete_event".to_owned()];
        let terminal = TerminalApprover::default();
        match remote(&full_url)
            .call_tool_with("delete_event", Some(args), &allow, &terminal)
            .await
        {
            Ok(result) => {
                println!("\ndelete_event: is_error {:?}", result.is_error);
                for block in &result.content {
                    if let Some(text) = block.as_text() {
                        println!("delete_event text: {}", text.text);
                    }
                }
            }
            Err(e) => println!("\ndelete_event: {e}"),
        }
    }

    if keep {
        println!("\nsign-in kept for the next run (KEEP=1)");
    } else {
        // Never a revoke here (R-32 check): only the local test entry goes.
        match store.delete(ACCOUNT) {
            Ok(()) => println!("\ntest sign-in removed from the keychain (not revoked)"),
            Err(e) => println!("\nremoving the test sign-in: {e}"),
        }
    }
}

#[tokio::main]
async fn main() {
    let registry = cs::registry(None, &Connectors::default()).expect("built-in presets");
    let google = registry.get("google").expect("google preset").clone();
    // APP_ACCOUNT runs only the key-name probe: every other mode may change state at Google
    // (APPROVE, REVOKE, CALENDAR_WRITE) or print more than key names (VIEW_URL, SCHEMAS).
    if app_account().is_some() {
        const OTHER_MODES: [&str; 11] = [
            "REVOKE",
            "CALENDAR_WRITE",
            "APPROVE",
            "VIEW_URL",
            "LIST_ONLY",
            "KEEP",
            "SCHEMAS",
            "EVENT_ARGS",
            "DELETE_EVENT",
            "DESCRIBE",
            "SERVER",
        ];
        let other = OTHER_MODES.iter().any(|v| std::env::var(v).is_ok());
        let app = app_account().unwrap_or_default();
        if std::env::var("PROBE").as_deref() != Ok("1")
            || other
            || !(app.is_empty() || app.starts_with("google:"))
        {
            println!("APP_ACCOUNT runs only with PROBE=1, alone, for a google: account");
            return;
        }
    }
    let store = Arc::new(Keychain);
    let oauth = Arc::new(setup::oauth_client(&google, &*store).expect("client in the keychain"));
    println!("client in keychain: yes");

    if let Ok(which) = std::env::var("CALENDAR_WRITE") {
        let keep = std::env::var("KEEP").is_ok_and(|v| v == "1");
        calendar_write(&which, &google, store, oauth, keep).await;
        return;
    }

    let features = vec!["calendar".to_owned(), "gmail".to_owned()];
    // KEEP=1 keeps the sign-in for another run; a kept sign-in is reused instead of a new one.
    let keep = std::env::var("KEEP").is_ok_and(|v| v == "1");
    let kept = store.get(ACCOUNT).ok().flatten().is_some();
    let started = Instant::now();
    if app_account().is_some() && !kept {
        println!("APP_ACCOUNT: no such app grant; no sign-in started");
        return;
    }
    let signed = if kept {
        println!("reusing the kept sign-in");
        oauth.refresh(&*store, ACCOUNT).await.map_err(Into::into)
    } else {
        // Straight to the OAuth sign-in: setup::sign_in_account revokes a client in "Testing",
        // and a revoke would end the owner's own grant.
        let scopes =
            hyperme_core::connector_setup::consent_scopes(&google, &features).expect("read scopes");
        let asked: Vec<&str> = scopes.iter().map(String::as_str).collect();
        oauth
            .sign_in_detailed(
                &SystemBrowser,
                &*store,
                ACCOUNT,
                &asked,
                DEFAULT_LISTEN_TIMEOUT,
            )
            .await
            .map(|signed| signed.access)
            .map_err(setup::SetupError::from)
    };
    let token = match signed {
        Ok(token) => token,
        Err(error) => {
            println!(
                "sign-in: failed after {} ms: {error}",
                started.elapsed().as_millis()
            );
            return;
        }
    };
    if kept {
        println!(
            "kept sign-in refreshed: yes, {} ms",
            started.elapsed().as_millis()
        );
    } else {
        println!(
            "sign-in over loopback: yes, {} ms (includes the user's clicks)",
            started.elapsed().as_millis()
        );
    }
    println!(
        "refresh token stored: {}",
        store.get(ACCOUNT).ok().flatten().is_some()
    );
    let t = Instant::now();
    match oauth.refresh(&*store, ACCOUNT).await {
        Ok(_) => println!("refresh works: yes, {} ms", t.elapsed().as_millis()),
        Err(e) => println!("refresh works: no: {e}"),
    }

    let auth = Arc::new(AccountAuth::new(oauth.clone(), store.clone(), ACCOUNT).with_token(token));
    let log = Arc::new(MemoryRequestLog::default());
    if let Ok(mode) = std::env::var("APPROVE") {
        approvals(&mode, &google, auth, log).await;
        if keep {
            println!("\nsign-in kept for the next run (KEEP=1)");
        } else {
            finish(&oauth, &store, &MemoryMail::default()).await;
        }
        return;
    }
    if std::env::var("VIEW_URL").is_ok_and(|v| v == "1") {
        view_url(&google, auth, log).await;
        if keep {
            println!("\nsign-in kept for the next run (KEEP=1)");
        } else {
            finish(&oauth, &store, &MemoryMail::default()).await;
        }
        return;
    }
    for server in &google.servers {
        let hyperme_core::registry::Transport::Http(url) = &server.transport else {
            continue;
        };
        let full = url.trim_end_matches("self").to_owned();
        for endpoint in [full.clone(), format!("{full}self")] {
            let remote = RemoteServer::new(
                &server.id,
                &endpoint,
                auth.clone(),
                log.clone(),
                Arc::new(|| UtcDateTime::now().date()),
            );
            let t = Instant::now();
            match remote.list_tools().await {
                Ok(tools) => {
                    println!(
                        "\n{endpoint}: tools/list ok, {} tools, {} ms",
                        tools.len(),
                        t.elapsed().as_millis()
                    );
                    for tool in tools {
                        let schema = &tool.input_schema;
                        let props: Vec<String> = schema
                            .get("properties")
                            .and_then(Value::as_object)
                            .map(|p| p.keys().cloned().collect())
                            .unwrap_or_default();
                        let required: Vec<String> = schema
                            .get("required")
                            .and_then(Value::as_array)
                            .map(|r| {
                                r.iter()
                                    .filter_map(|v| v.as_str().map(str::to_owned))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let annotations = tool
                            .annotations
                            .as_ref()
                            .map(|a| {
                                format!(
                                    "read_only={:?} destructive={:?}",
                                    a.read_only_hint, a.destructive_hint
                                )
                            })
                            .unwrap_or_default();
                        if std::env::var("SCHEMAS").is_ok_and(|v| v == "1")
                            && [
                                "list_events",
                                "search_threads",
                                "get_thread",
                                "create_draft",
                            ]
                            .contains(&tool.name.as_ref())
                        {
                            println!(
                                "    input schema: {}",
                                schema_outline(&Value::Object((**schema).clone()))
                            );
                            if let Some(out) = &tool.output_schema {
                                println!(
                                    "    output schema: {}",
                                    schema_outline(&Value::Object((**out).clone()))
                                );
                            }
                            if let Some(defs) = tool
                                .output_schema
                                .as_ref()
                                .and_then(|o| o.get("$defs"))
                                .and_then(Value::as_object)
                            {
                                for name in [
                                    "Event",
                                    "EventDateTime",
                                    "Thread",
                                    "Message",
                                    "OmittedContentSummary",
                                ] {
                                    if let Some(def) = defs.get(name) {
                                        println!("    $defs.{name}: {}", schema_outline(def));
                                    }
                                }
                            }
                        }
                        println!(
                            "  - {} args: [{}] required: [{}] output_schema: {} {annotations}",
                            tool.name,
                            props.join(", "),
                            required.join(", "),
                            tool.output_schema.is_some()
                        );
                    }
                }
                Err(e) => println!(
                    "\n{endpoint}: tools/list failed after {} ms: {e}",
                    t.elapsed().as_millis()
                ),
            }
        }
    }

    // LIST_ONLY=1 stops after the tool lists: no pull, no mail or event read (spec 381, slice 1).
    if std::env::var("LIST_ONLY").is_ok_and(|v| v == "1") {
        if keep {
            println!("\nsign-in kept for the next run (KEEP=1)");
        } else {
            finish(&oauth, &store, &MemoryMail::default()).await;
        }
        return;
    }

    // The preset's pulls, on /mcp/v1self, shapes and counts only.
    let mut servers = Vec::new();
    for server in &google.servers {
        if let hyperme_core::registry::Transport::Http(url) = &server.transport {
            servers.push(RemoteServer::new(
                &server.id,
                url,
                auth.clone(),
                log.clone(),
                Arc::new(|| UtcDateTime::now().date()),
            ));
        }
    }
    let allow: Vec<String> = google.pulls.iter().map(|p| p.tool.clone()).collect();
    let caller = McpCaller::new(servers, allow);
    if std::env::var("PROBE").is_ok_and(|v| v == "1") {
        for view in [
            "THREAD_VIEW_METADATA_ONLY",
            "THREAD_VIEW_MINIMAL",
            "THREAD_VIEW_SUMMARY",
        ] {
            let args = serde_json::json!({ "query": "in:inbox newer_than:7d", "view": view, "pageSize": 5 });
            match caller.call("gmail", "search_threads", args).await {
                Ok(a) => println!(
                    "probe search_threads view={view}: keys {} omitted-keys {}",
                    keys_deep(&a),
                    a.get("omittedContent").map(keys_deep).unwrap_or_default(),
                ),
                Err(e) => println!("probe view={view}: {e}"),
            }
        }
        let args = serde_json::json!({ "startTime": "2026-11-27T00:00:00+01:00", "endTime": "2026-12-05T00:00:00+01:00", "pageSize": 5 });
        match caller.call("calendar", "list_events", args).await {
            Ok(a) => println!("probe list_events: shape {}", shape(&a)),
            Err(e) => println!("probe list_events: {e}"),
        }
        return;
    }
    for pull in &google.pulls {
        let args = sync::expand_args(&pull.args, UtcDateTime::now(), &Local);
        let t = Instant::now();
        match caller.call(&pull.server, &pull.tool, args).await {
            Ok(answer) => println!(
                "\npull {}.{}: ok, {} ms, answer shape: {}",
                pull.server,
                pull.tool,
                t.elapsed().as_millis(),
                shape(&answer)
            ),
            Err(e) => println!("\npull {}.{}: failed: {e}", pull.server, pull.tool),
        }
    }
    let now = UtcDateTime::now();
    let events = MemoryEvents::default();
    let mail = MemoryMail::default();
    let tasks = NoTasks;
    for pull in &google.pulls {
        let t = Instant::now();
        let outcome = if pull.into == "events" {
            sync::pull_events(&caller, &events, &tasks, ACCOUNT, pull, now, &Local)
                .await
                .map(|r| format!("{} events mapped, {} skipped", r.events, r.skipped))
        } else {
            sync::pull_mail(&caller, &mail, &tasks, ACCOUNT, pull, now, &Local)
                .await
                .map(|r| {
                    format!(
                        "{} threads mapped, {} skipped, {} to answer",
                        r.threads, r.skipped, r.to_answer
                    )
                })
        };
        match outcome {
            Ok(summary) => println!(
                "mapping {}: {summary}, {} ms",
                pull.into,
                t.elapsed().as_millis()
            ),
            Err(e) => println!("mapping {}: failed: {e}", pull.into),
        }
    }

    if keep {
        println!("\nsign-in kept for the next run (KEEP=1)");
        return;
    }
    finish(&oauth, &store, &mail).await;
    println!(
        "refresh token left in keychain: {}",
        store.get(ACCOUNT).ok().flatten().is_some()
    );
}

/// Mirrored tasks are not part of this check.
struct NoTasks;

impl hyperme_core::tasks::TaskStore for NoTasks {
    async fn add(
        &self,
        _: hyperme_core::tasks::NewTask,
    ) -> Result<i64, hyperme_core::tasks::TaskError> {
        Ok(0)
    }
    async fn update(
        &self,
        _: i64,
        _: hyperme_core::tasks::TaskUpdate,
    ) -> Result<(), hyperme_core::tasks::TaskError> {
        Ok(())
    }
    async fn finish(
        &self,
        _: i64,
        _: hyperme_core::tasks::Finish,
        _: i64,
    ) -> Result<(), hyperme_core::tasks::TaskError> {
        Ok(())
    }
    async fn reopen(&self, _: i64) -> Result<(), hyperme_core::tasks::TaskError> {
        Ok(())
    }
    async fn finish_from_source(
        &self,
        _: i64,
        _: hyperme_core::tasks::Finish,
        _: i64,
    ) -> Result<(), hyperme_core::tasks::TaskError> {
        Ok(())
    }
    async fn reopen_source_closed(&self, _: i64) -> Result<bool, hyperme_core::tasks::TaskError> {
        Ok(false)
    }
    async fn reopen_arrived(
        &self,
        _: i64,
        _: i64,
        _: i64,
        _: time::Date,
    ) -> Result<bool, hyperme_core::tasks::TaskError> {
        Ok(false)
    }
    async fn open(&self) -> Result<Vec<hyperme_core::tasks::Task>, hyperme_core::tasks::TaskError> {
        Ok(Vec::new())
    }
    async fn task(
        &self,
        _: i64,
    ) -> Result<Option<hyperme_core::tasks::Task>, hyperme_core::tasks::TaskError> {
        Ok(None)
    }
    async fn finished_since(
        &self,
        _: i64,
    ) -> Result<Vec<hyperme_core::tasks::Task>, hyperme_core::tasks::TaskError> {
        Ok(Vec::new())
    }
    async fn remove(&self, _: i64) -> Result<(), hyperme_core::tasks::TaskError> {
        Ok(())
    }
    async fn upsert_mirror(
        &self,
        _: hyperme_core::tasks::NewTask,
        _: Option<i64>,
    ) -> Result<i64, hyperme_core::tasks::TaskError> {
        Ok(0)
    }
    async fn block(&self, _: i64, _: i64) -> Result<(), hyperme_core::tasks::TaskError> {
        Ok(())
    }
    async fn unblock(&self, _: i64, _: i64) -> Result<(), hyperme_core::tasks::TaskError> {
        Ok(())
    }
    async fn revert(
        &self,
        _: Vec<hyperme_core::tasks::RevertStep>,
        _: bool,
    ) -> Result<usize, hyperme_core::tasks::TaskError> {
        Ok(0)
    }
    async fn roll_over(&self, _: time::Date) -> Result<Vec<i64>, hyperme_core::tasks::TaskError> {
        Ok(Vec::new())
    }
    async fn snapshot(
        &self,
        _: time::Date,
        _: i64,
        _: i64,
    ) -> Result<Vec<hyperme_core::tasks::Task>, hyperme_core::tasks::TaskError> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::test_event_args;

    #[test]
    fn test_event_args_refuse_guests() {
        for raw in [
            r#"{"summary":"t","attendees":[{"email":"a@example.com"}]}"#,
            r#"{"summary":"t","attendeeEmails":["a@example.com"]}"#,
        ] {
            assert!(test_event_args(raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn test_event_args_force_no_notifications() {
        let args = test_event_args(r#"{"summary":"t"}"#).unwrap();
        assert_eq!(args["notificationLevel"], "NONE");
        assert!(test_event_args(r#"{"summary":"t","notificationLevel":"NONE"}"#).is_ok());
        for level in [r#""ALL""#, r#""EXTERNAL_ONLY""#, "null", "1"] {
            let raw = format!(r#"{{"summary":"t","notificationLevel":{level}}}"#);
            assert!(test_event_args(&raw).is_err(), "{raw}");
        }
    }

    #[test]
    fn test_event_args_refuse_non_objects() {
        assert!(test_event_args("[]").is_err());
        assert!(test_event_args("not json").is_err());
    }
}
