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
//! disconnects. It prints names, argument names, shapes (keys), counts, yes/no and timings only:
//! never a token, an event, a mail, an address or any other content.
//!
//! `SCHEMAS=1` also prints the input and output schemas of `list_events`, `search_threads`,
//! `get_thread` and `create_draft`. `LIST_ONLY=1` stops after the tool lists and disconnects,
//! reading no mail and no event (specs/381-mail-triage, slice 1). It then deletes only its own
//! Keychain entry (`google:livecheck`) and does not revoke: Google's revoke ends the whole grant
//! for the user and OAuth client, which signs out the installed app when both share them.
//! `REVOKE=1` revokes as well.
//!
//! Approvals (specs/166-gmail-approvals, slice 1, AC-15), with `KEEP=1` between runs:
//!
//! - `APPROVE=ask` runs the mail pull's list call on Gmail's `/mcp/v1` (or `URL=...`) and, when
//!   Google asks, shows its question and choices in the terminal (never its message) and sends
//!   the number typed (`SERVER=calendar` for the calendar pull on the preset's endpoint);
//! - `APPROVE=unattended` runs the same call answering nothing, then the calendar pull on the
//!   preset's endpoint, as the scheduler would.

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
use hyperme_providers::oauth::{DEFAULT_LISTEN_TIMEOUT, SystemBrowser};
use hyperme_providers::setup;
use serde_json::Value;
use time::{UtcDateTime, UtcOffset};

const SERVICE: &str = "ai.hyperme.connector";
const ACCOUNT: &str = "google:livecheck";

/// The macOS Keychain through the `security` tool; values never reach the output.
#[derive(Debug)]
struct Keychain;

impl SecretStore for Keychain {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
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
        let keys: Value = serde_json::from_slice(&out.stdout)
            .map_err(|_| SecretError("the shared keychain item is not readable".into()))?;
        Ok(keys[account].as_str().map(str::to_owned))
    }

    fn set(&self, account: &str, value: &str) -> Result<(), SecretError> {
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

#[tokio::main]
async fn main() {
    let registry = cs::registry(None, &Connectors::default()).expect("built-in presets");
    let google = registry.get("google").expect("google preset").clone();
    let store = Arc::new(Keychain);
    let oauth = Arc::new(setup::oauth_client(&google, &*store).expect("client in the keychain"));
    println!("client in keychain: yes");

    let features = vec!["calendar".to_owned(), "gmail".to_owned()];
    // KEEP=1 keeps the sign-in for another run; a kept sign-in is reused instead of a new one.
    let keep = std::env::var("KEEP").is_ok_and(|v| v == "1");
    let kept = store.get(ACCOUNT).ok().flatten().is_some();
    let started = Instant::now();
    let signed = if kept {
        println!("reusing the kept sign-in");
        oauth.refresh(&*store, ACCOUNT).await.map_err(Into::into)
    } else {
        setup::sign_in_account(
            &oauth,
            &google,
            &SystemBrowser,
            &*store,
            "livecheck",
            &features,
            DEFAULT_LISTEN_TIMEOUT,
        )
        .await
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
            let mail = MemoryMail::default();
            match setup::disconnect(&oauth, &*store, &mail, ACCOUNT).await {
                Ok(()) => println!("\ndisconnect (revoke + keychain): yes"),
                Err(e) => println!("\ndisconnect: {e}"),
            }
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
        } else if std::env::var("REVOKE").is_ok_and(|v| v == "1") {
            match setup::disconnect(&oauth, &*store, &MemoryMail::default(), ACCOUNT).await {
                Ok(()) => println!("\ndisconnect (revoke + keychain): yes"),
                Err(e) => println!("\ndisconnect: {e}"),
            }
        } else {
            // Google's revoke ends the whole grant for this user and OAuth client, so with the
            // owner's own client it would also sign out the installed app: delete only the
            // local test entry (REVOKE=1 revokes).
            match store.delete(ACCOUNT) {
                Ok(()) => println!("\ntest sign-in removed from the keychain (not revoked)"),
                Err(e) => println!("\nremoving the test sign-in: {e}"),
            }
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
                    "probe search_threads view={view}: shape {} omitted {} estimate-present {}",
                    shape(&a),
                    a.get("omittedContent")
                        .map(|o| o.to_string())
                        .unwrap_or_default(),
                    a.get("resultCountEstimate").is_some()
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
    let t = Instant::now();
    match setup::disconnect(&oauth, &*store, &mail, ACCOUNT).await {
        Ok(()) => println!(
            "\ndisconnect (revoke + keychain): yes, {} ms",
            t.elapsed().as_millis()
        ),
        Err(e) => println!("\ndisconnect: {e}"),
    }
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
    async fn open(&self) -> Result<Vec<hyperme_core::tasks::Task>, hyperme_core::tasks::TaskError> {
        Ok(Vec::new())
    }
    async fn task(
        &self,
        _: i64,
    ) -> Result<Option<hyperme_core::tasks::Task>, hyperme_core::tasks::TaskError> {
        Ok(None)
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
    ) -> Result<Vec<hyperme_core::tasks::Task>, hyperme_core::tasks::TaskError> {
        Ok(Vec::new())
    }
}
