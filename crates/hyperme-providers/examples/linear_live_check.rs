//! The read-only live check of specs/382-linear (slice 7), run by hand on the owner's Mac with
//! the owner's own Linear account:
//!
//! ```text
//! cargo run -p hyperme-providers --example linear_live_check
//! ```
//!
//! The owner chose no test issue (3 and 4 December 2026), so this check creates, changes and
//! closes nothing: it signs in with the `read` scope only (the write switch off, R-9), and every
//! call goes through an allowlist of the preset's read tools. `save_issue` is never called.
//!
//! In one run it does, through the app's own code paths:
//!
//! 1. "Sign in with Linear" (`setup::sign_in_discovered`): discovery, one registration, the
//!    consent page in the browser, the exchange; then the account's servers from the Keychain
//!    (`setup::account_auth`, the path the app takes after a restart).
//! 2. `tools/list`: counts, read hints of the tools the preset uses, `save_issue`'s output schema.
//! 3. `list_teams`: its answer's keys, its cursor and paging, and Settings' team list
//!    (`connector_settings::destination_choices`).
//! 4. The ticket planner (`ticket::plan_with`): Linear named, Linear last
//!    used, and with `GITHUB=1` GitHub named and GitHub last used. No card, nothing sent.
//! 5. The similar-issues search (`similar::search`, `RemoteServer::call_tool_cached`) for a title
//!    copied in memory from an issue the team already has; and the `OR` test (R-30): whether
//!    Linear's `query` treats `OR` as an operator.
//! 6. The mirror pull (`sync::pull_issues`) into a store that keeps nothing, then the values the
//!    mirror relies on: `statusType` names, `get_user("me").id` against `assigneeId`, and
//!    `get_issue` with the preset's check fields on an assigned and an unassigned issue.
//! 7. With `GITHUB=1`: GitHub's similar search and mirror pull, read only, with the token of the
//!    `gh` command line kept in memory (the installed app has no GitHub account).
//!    `GITHUB_ONLY=1` runs the planner rows (an invented title, no network) and GitHub's checks
//!    three times, with no Linear sign-in.
//!    Both: four searches on one kept client, then (`PAUSE_MINUTES=5`) one more after that
//!    pause; and a probe by hand of how the server holds a session: whether `initialize` returns
//!    an `mcp-session-id`, and how a GET for the event stream is answered (#476).
//! 8. Disconnect (`setup::disconnect_discovered`): revokes this sign-in's own token at Linear and
//!    deletes this check's own Keychain items, then checks they are gone.
//!
//! It prints yes/no, numbers, key names, Linear's state type names and timings only: never a
//! token, a team, a user, an issue key, a title or any other workspace content. Titles and words
//! used for the searches stay in memory.
//!
//! Keychain: the check keeps its items under its own service, [`SERVICE`], never the app's
//! `ai.hyperme.connector`. The app keeps all of that service's entries in one shared item
//! (`HyperMe keys`, hyperme-platform's keychain.rs) that a second process writing it could
//! overwrite; a separate service means this check never reads or writes it.

use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use hyperme_core::commands::similar;
use hyperme_core::commands::ticket;
use hyperme_core::config::Config;
use hyperme_core::connector_settings as cs;
use hyperme_core::connectors::{AccountData, MemoryRequestLog};
use hyperme_core::registry::{Connector, Registry, Transport};
use hyperme_core::schedule::Zone;
use hyperme_core::secrets::{SecretError, SecretStore};
use hyperme_core::sync::{self, ToolCaller};
use hyperme_providers::mcp::{AccountAuth, McpCaller, RemoteServer};
use hyperme_providers::oauth::discovery::client_item;
use hyperme_providers::oauth::{DEFAULT_LISTEN_TIMEOUT, SystemBrowser};
use hyperme_providers::setup;
use serde_json::{Value, json};
use time::{UtcDateTime, UtcOffset};

/// This check's own Keychain service: never the app's (`ai.hyperme.connector`).
const SERVICE: &str = "ai.hyperme.livecheck";
const LABEL: &str = "livecheck";
const ACCOUNT: &str = "linear:livecheck";
const GITHUB_ACCOUNT: &str = "github:livecheck";
/// The project's own public repository, for GitHub's similar search.
const GITHUB_REPO: &str = "AndresHG/hyperme";

const DEFAULT_CONFIG: &str = include_str!("../../hyperme-core/src/config/default-config.toml");

/// The macOS Keychain through the `security` tool, under [`SERVICE`] only, one item per
/// account; values never reach the output.
#[derive(Debug)]
struct Keychain;

impl SecretStore for Keychain {
    fn get(&self, account: &str) -> Result<Option<String>, SecretError> {
        let out = Command::new("security")
            .args(["find-generic-password", "-s", SERVICE, "-a", account, "-w"])
            .output()
            .map_err(|e| SecretError(e.to_string()))?;
        Ok(out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_owned()))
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

/// Secrets in memory only, for GitHub's borrowed token; nothing is ever written.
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
    fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
        Err(SecretError(
            "this check never stores a GitHub token".to_owned(),
        ))
    }
    fn delete(&self, _: &str) -> Result<(), SecretError> {
        Ok(())
    }
}

/// The check keeps no rows, so there is nothing to delete for the account.
struct NoData;

impl AccountData for NoData {
    fn delete_account(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

/// A fixed UTC+1 offset, not the Mac's zone: neither pull's arguments name a date, so the zone
/// changes nothing here.
struct Local;

impl Zone for Local {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap_or(UtcOffset::UTC)
    }
}

/// A task store that keeps nothing and counts the mirrors the pull would write.
#[derive(Default)]
struct CountingTasks(Mutex<usize>);

impl hyperme_core::tasks::TaskStore for CountingTasks {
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
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) += 1;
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

/// The keys of a JSON value's shape, never its values.
fn shape(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let keys: Vec<String> = map.keys().cloned().collect();
            format!("{{{}}}", keys.join(", "))
        }
        Value::Array(list) => format!("[{}]", list.first().map_or("-".to_owned(), shape)),
        Value::String(_) => "string".to_owned(),
        Value::Number(_) => "number".to_owned(),
        Value::Bool(_) => "bool".to_owned(),
        Value::Null => "null".to_owned(),
    }
}

/// A JSON schema's outline: property names and types, nested; schemas hold no user data.
fn schema_outline(schema: &Value) -> String {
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
    schema
        .get("type")
        .map(|t| t.to_string().replace('"', ""))
        .unwrap_or_default()
}

/// The tools the check may call: the read tools the preset names, and only those.
fn read_allowlist(linear: &Connector) -> Vec<String> {
    linear
        .tools
        .read
        .iter()
        .filter(|tool| !linear.tools.ask.contains(tool))
        .cloned()
        .collect()
}

/// The 0.3 config this check plans with: the Linear account (and GitHub's with `github`),
/// `team` as Linear's default destination. Features name the write switch so the planner sees
/// a tracker; the sign-in itself asks `read` only.
fn config(team: &str, github: bool) -> Config {
    let mut extra = format!(
        "[[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"{LABEL}\"\n\
         features = [\"linear\", \"linear.write\"]\ndefault_destination = \"{team}\"\n\
         destinations = [{{ id = \"{team}\", name = \"Check\" }}]\n"
    );
    if github {
        extra.push_str(&format!(
            "[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"{LABEL}\"\n\
             default_repo = \"{GITHUB_REPO}\"\n"
        ));
    }
    Config::parse(
        &format!("{DEFAULT_CONFIG}\n{extra}"),
        std::path::Path::new("config.toml"),
    )
    .expect("the check's config parses")
}

fn registry(config: &Config) -> Registry {
    cs::registry(None, &config.connectors).expect("built-in presets")
}

fn yes(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// Median of timings in ms.
fn median(mut ms: Vec<u128>) -> u128 {
    ms.sort_unstable();
    ms.get(ms.len() / 2).copied().unwrap_or(0)
}

/// How many issues `list_issues` finds for `query` across the workspace (up to 250), or `None`
/// on a failure.
async fn hits(caller: &McpCaller, query: &str) -> Option<usize> {
    let answer = caller
        .call(
            "linear",
            "list_issues",
            json!({ "query": query, "limit": 250, "fields": ["id"] }),
        )
        .await
        .ok()?;
    answer["issues"].as_array().map(Vec::len)
}

/// Words of `title` fit for a search: letters only, five or more, lower case.
fn words(title: &str) -> Vec<String> {
    title
        .split(|c: char| !c.is_alphabetic())
        .filter(|w| w.chars().count() >= 5)
        .map(str::to_lowercase)
        .collect()
}

/// Two words for the `OR` test: each in some titles, never both in one title, from titles
/// already in memory. `None` when the titles hold no such pair.
fn or_pair(titles: &[String]) -> Option<(String, String)> {
    let per_title: Vec<Vec<String>> = titles.iter().map(|t| words(t)).collect();
    for (i, a_words) in per_title.iter().enumerate() {
        for a in a_words {
            for b_words in per_title.iter().skip(i + 1) {
                for b in b_words {
                    let together = per_title.iter().any(|w| w.contains(a) && w.contains(b));
                    if a != b && !together {
                        return Some((a.clone(), b.clone()));
                    }
                }
            }
        }
    }
    None
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let github = std::env::var("GITHUB").is_ok_and(|v| v == "1");
    // GITHUB_ONLY=1: GitHub's read-only checks alone, with no Linear sign-in.
    if std::env::var("GITHUB_ONLY").is_ok_and(|v| v == "1") {
        let cfg = config("ABC", true);
        let reg = registry(&cfg);
        // The planner needs no network: an invented title.
        for (tracker, last, said) in [
            (Some("Linear"), None, "create a ticket for this in Linear"),
            (Some("GitHub"), None, "create a ticket for this in GitHub"),
            (None, Some(ACCOUNT), "create a ticket for this"),
            (None, Some(GITHUB_ACCOUNT), "create a ticket for this"),
            (None, None, "create a ticket for this"),
            (
                Some("GitHub"),
                Some(ACCOUNT),
                "create a ticket for this in GitHub",
            ),
        ] {
            let mut args = json!({ "title": "Fix the login page" });
            if let Some(t) = tracker {
                args["tracker"] = json!(t);
            }
            match ticket::plan_with(&args, &reg, &cfg.connectors, last, Some(said)) {
                Ok(p) => println!(
                    "planner: named {tracker:?}, last used {:?}: goes to {}, flag {:?}",
                    last.map(|l| l.split(':').next().unwrap_or("-")),
                    p.connector,
                    p.flag
                ),
                Err(e) => println!("planner: refused: {e}"),
            }
        }
        for _ in 0..3 {
            github_checks(&cfg).await;
        }
        return;
    }
    let store: Arc<Keychain> = Arc::new(Keychain);
    if store.get(ACCOUNT).ok().flatten().is_some()
        || store.get(&client_item(ACCOUNT)).ok().flatten().is_some()
    {
        println!("a sign-in from an earlier run is still in {SERVICE}; remove it first");
        return;
    }

    // 1. Sign in, read only.
    let base = registry(&config("NONE", false));
    let linear = base.get("linear").expect("linear preset").clone();
    let started = Instant::now();
    let signed = match setup::sign_in_discovered(
        &linear,
        &SystemBrowser,
        &*store,
        LABEL,
        &["linear".to_owned()],
        DEFAULT_LISTEN_TIMEOUT,
    )
    .await
    {
        Ok(signed) => signed,
        Err(error) => {
            println!(
                "sign-in: failed after {} ms: {error}",
                started.elapsed().as_millis()
            );
            finish(&linear, &store).await;
            return;
        }
    };
    println!(
        "sign-in: yes, {} ms (includes the owner's click), registered a client: {}",
        started.elapsed().as_millis(),
        yes(signed.registered)
    );
    println!("scopes granted: {:?}", signed.signed.granted);
    println!(
        "keychain items (own service): refresh token {}, client {}",
        yes(store.get(ACCOUNT).ok().flatten().is_some()),
        yes(store.get(&client_item(ACCOUNT)).ok().flatten().is_some())
    );
    let auth = match setup::account_auth(&linear, store.clone(), ACCOUNT) {
        Ok(auth) => Arc::new(auth.with_token(signed.signed.access)),
        Err(error) => {
            println!("account_auth from the keychain: failed: {error}");
            finish(&linear, &store).await;
            return;
        }
    };
    println!("account_auth from the keychain (restart path): yes");
    let Some(Transport::Http(url)) = linear.servers.first().map(|s| &s.transport) else {
        println!("the preset has no remote server");
        finish(&linear, &store).await;
        return;
    };
    let log = Arc::new(MemoryRequestLog::default());
    let remote = || {
        RemoteServer::new(
            "linear",
            url,
            auth.clone(),
            log.clone(),
            Arc::new(|| UtcDateTime::now().date()),
        )
    };
    let allow = read_allowlist(&linear);
    let caller = McpCaller::new(vec![remote()], allow.clone());

    // 2. Tools.
    match remote().list_tools().await {
        Ok(tools) => {
            let read = |t: &rmcp::model::Tool| {
                t.annotations
                    .as_ref()
                    .and_then(|a| a.read_only_hint)
                    .unwrap_or(false)
            };
            println!(
                "\ntools/list: {} tools, {} read-only",
                tools.len(),
                tools.iter().filter(|t| read(t)).count()
            );
            let used: Vec<String> = linear
                .pulls
                .iter()
                .flat_map(|p| p.tools())
                .chain(allow.iter().cloned())
                .collect();
            let not_read: Vec<&str> = used
                .iter()
                .filter(|name| !tools.iter().any(|t| t.name == name.as_str() && read(t)))
                .map(String::as_str)
                .collect();
            println!(
                "every tool the check and the mirror call is read-only: {} {not_read:?}",
                yes(not_read.is_empty())
            );
            for name in ["save_issue", "list_teams"] {
                if let Some(tool) = tools.iter().find(|t| t.name == name) {
                    println!(
                        "{name}: input {}; output schema: {}",
                        schema_outline(&Value::Object((*tool.input_schema).clone())),
                        tool.output_schema
                            .as_ref()
                            .map(|s| schema_outline(&Value::Object((**s).clone())))
                            .unwrap_or_else(|| "none".to_owned())
                    );
                }
            }
        }
        Err(e) => println!("tools/list: failed: {e}"),
    }

    // 3. Teams.
    let t = Instant::now();
    let teams = match caller.call("linear", "list_teams", json!({})).await {
        Ok(answer) => answer,
        Err(e) => {
            println!("list_teams: failed: {e}");
            finish(&linear, &store).await;
            return;
        }
    };
    println!(
        "\nlist_teams: {} ms, shape {}, item {}",
        t.elapsed().as_millis(),
        shape(&teams),
        shape(&teams["teams"])
    );
    println!(
        "list_teams answer has `cursor`: {}, `hasNextPage`: {}",
        yes(teams.get("cursor").is_some()),
        teams["hasNextPage"]
    );
    let first_teams = teams["teams"].as_array().cloned().unwrap_or_default();
    println!("more than one team: {}", yes(first_teams.len() > 1));
    match caller
        .call("linear", "list_teams", json!({ "limit": 1 }))
        .await
    {
        Ok(page) => {
            println!(
                "list_teams limit 1: {} item(s), `cursor` present: {}, hasNextPage {}",
                page["teams"].as_array().map_or(0, Vec::len),
                yes(page["cursor"].as_str().is_some_and(|c| !c.is_empty())),
                page["hasNextPage"]
            );
            if let Some(next) = page["cursor"].as_str().filter(|c| !c.is_empty()) {
                match caller
                    .call(
                        "linear",
                        "list_teams",
                        json!({ "limit": 1, "cursor": next }),
                    )
                    .await
                {
                    Ok(second) => println!(
                        "list_teams page 2 with cursor: accepted, {} item(s), a different team: {}",
                        second["teams"].as_array().map_or(0, Vec::len),
                        yes(second["teams"][0]["id"] != page["teams"][0]["id"])
                    ),
                    Err(e) => println!("list_teams page 2 with cursor: refused: {e}"),
                }
            }
        }
        Err(e) => println!("list_teams limit 1: refused: {e}"),
    }
    let t = Instant::now();
    match cs::destination_choices(&caller, &linear).await {
        Ok(choices) => println!(
            "Settings' team list (destination_choices): ok, {} ms, same count as list_teams: {}, more: {}",
            t.elapsed().as_millis(),
            yes(choices.teams.len() == first_teams.len()),
            choices.more
        ),
        Err(e) => println!("Settings' team list: failed: {e}"),
    }

    // A team with open issues, and their titles, in memory only.
    let mut picked: Option<(String, Vec<Value>)> = None;
    for team in &first_teams {
        let Some(key) = team["key"].as_str() else {
            continue;
        };
        if let Ok(answer) = caller
            .call(
                "linear",
                "list_issues",
                json!({ "team": key, "limit": 50, "state": "unstarted",
                        "fields": ["id", "uuid", "title", "statusType", "assigneeId"] }),
            )
            .await
            && let Some(issues) = answer["issues"].as_array()
            && !issues.is_empty()
        {
            picked = Some((key.to_owned(), issues.clone()));
            break;
        }
    }
    let Some((team, team_issues)) = picked else {
        println!("no team with an open (unstarted) issue: the search and OR checks are skipped");
        mirror(&caller, &linear).await;
        if github {
            github_checks(&config("NONE", true)).await;
        }
        finish(&linear, &store).await;
        return;
    };

    // 4. The planner.
    let cfg = config(&team, github);
    let reg = registry(&cfg);
    let title = team_issues[0]["title"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let args = json!({ "title": title });
    let named = ticket::plan_with(
        &json!({ "title": title, "tracker": "Linear" }),
        &reg,
        &cfg.connectors,
        None,
        Some("create a ticket for this in Linear"),
    );
    println!(
        "\nplanner, \"in Linear\": {}",
        match &named {
            Ok(p) => format!(
                "account is the check's: {}, tool {}, no id: {}, flag {:?}",
                yes(p.account == ACCOUNT),
                p.tool,
                yes(p.arguments.get("id").is_none()),
                p.flag
            ),
            Err(e) => format!("refused: {e}"),
        }
    );
    if github {
        for (who, words_said) in [
            (Some(ACCOUNT), "create a ticket for this"),
            (Some(GITHUB_ACCOUNT), "create a ticket for this"),
            (Some(ACCOUNT), "create a ticket for this in GitHub"),
        ] {
            let args = if words_said.contains("GitHub") {
                json!({ "title": title, "tracker": "GitHub" })
            } else {
                args.clone()
            };
            match ticket::plan_with(&args, &reg, &cfg.connectors, who, Some(words_said)) {
                Ok(p) => println!(
                    "planner, last used {}, words name GitHub {}: goes to {}, flag {:?}",
                    who.unwrap_or("-").split(':').next().unwrap_or("-"),
                    yes(words_said.contains("GitHub")),
                    p.connector,
                    p.flag
                ),
                Err(e) => println!("planner: refused: {e}"),
            }
        }
    }

    // 5. Similar issues, and the OR test.
    if let Ok(plan) = &named {
        match similar::search(plan, &reg) {
            None => println!("similar search: not made (access or empty title)"),
            Some(search) => {
                println!(
                    "similar search: made, arguments {}",
                    shape(&search.arguments)
                );
                let mut times = Vec::new();
                let mut listed = 0;
                let mut self_listed = false;
                for _ in 0..5 {
                    let Value::Object(arguments) = search.arguments.clone() else {
                        break;
                    };
                    let t = Instant::now();
                    let answer = remote()
                        .call_tool_cached(
                            &search.tool,
                            Some(arguments),
                            std::slice::from_ref(&search.tool),
                        )
                        .await;
                    times.push(t.elapsed().as_millis());
                    match answer {
                        Ok(Some(result)) => {
                            let value = serde_json::to_value(&result).unwrap_or_default();
                            let issues = search.issues(&value);
                            listed = issues.len();
                            self_listed = issues.iter().any(|i| {
                                Some(i.identifier.as_str()) == team_issues[0]["id"].as_str()
                            });
                        }
                        Ok(None) => println!("similar search: skipped (no fresh token)"),
                        Err(e) => println!("similar search: failed: {e}"),
                    }
                }
                let within = times
                    .iter()
                    .filter(|ms| **ms < similar::CUT_OFF.as_millis())
                    .count();
                println!(
                    "similar search x{}: median {} ms, min {} ms, max {} ms, within 1.5 s: {within}/{}",
                    times.len(),
                    median(times.clone()),
                    times.iter().min().unwrap_or(&0),
                    times.iter().max().unwrap_or(&0),
                    times.len()
                );
                println!(
                    "card list: {listed} issue(s) (at most 3), the issue the title came from is listed: {}",
                    yes(self_listed)
                );
                if let Value::Object(arguments) = search.arguments.clone() {
                    kept_timings("Linear", &remote(), &search.tool, &arguments).await;
                }
            }
        }
    }
    let titles: Vec<String> = team_issues
        .iter()
        .filter_map(|i| i["title"].as_str().map(str::to_owned))
        .collect();
    match or_pair(&titles) {
        None => println!("\nOR test: skipped, no two words that never share a title"),
        Some((a, b)) => {
            let (na, nb) = (hits(&caller, &a).await, hits(&caller, &b).await);
            let n_or = hits(&caller, &format!("{a} OR {b}")).await;
            let n_and = hits(&caller, &format!("{a} {b}")).await;
            let n_lower_or = hits(&caller, &format!("{a} or {b}")).await;
            println!(
                "\nOR test (two title words never in one title): A {na:?}, B {nb:?}, \"A OR B\" {n_or:?}, \"A or B\" {n_lower_or:?}, \"A B\" {n_and:?}"
            );
            if let (Some(na), Some(nb), Some(n_or)) = (na, nb, n_or) {
                println!(
                    "\"A OR B\" finds at least what A and B find alone (an operator): {}",
                    yes(n_or >= na.max(nb) && n_or > 0)
                );
            }
        }
    }

    if let Some(token) = auth.cached() {
        session_probe("Linear", url, token.secret()).await;
    }

    // 6. The mirror.
    mirror(&caller, &linear).await;
    let unassigned = team_issues
        .iter()
        .find(|i| i.get("assigneeId").is_none_or(Value::is_null));
    println!(
        "unassigned issue in the team list: {}, its `assigneeId` key present: {}",
        yes(unassigned.is_some()),
        unassigned.map_or("-", |i| yes(i.get("assigneeId").is_some()))
    );
    if let Some(issue) = unassigned
        && let Some(uuid) = issue["uuid"].as_str()
    {
        let pull = &linear.pulls[0];
        let mut args: serde_json::Map<String, Value> =
            pull.check_args.clone().into_iter().collect();
        args.insert(pull.check_id.clone().unwrap_or("id".into()), json!(uuid));
        match caller
            .call("linear", "get_issue", Value::Object(args))
            .await
        {
            Ok(a) => println!(
                "get_issue (check fields) on it: shape {}, `assigneeId` present: {}, null: {}",
                shape(&a),
                yes(a.get("assigneeId").is_some()),
                yes(a.get("assigneeId").is_some_and(Value::is_null))
            ),
            Err(e) => println!("get_issue on it: failed: {e}"),
        }
    }

    // 7. GitHub.
    if github {
        github_checks(&cfg).await;
    }

    // 8. Disconnect.
    finish(&linear, &store).await;
}

/// The mirror pull through the app's own code, into a store that keeps nothing, and the values
/// it relies on.
/// #476: four searches on one kept client (the first opens the session, the rest reuse it),
/// then, with `PAUSE_MINUTES` set, one more after that pause, as a search after a quiet spell.
/// Read only; timings only.
async fn kept_timings(
    label: &str,
    kept: &RemoteServer,
    tool: &str,
    arguments: &serde_json::Map<String, Value>,
) {
    let search = async |run: &str| {
        let t = Instant::now();
        let answered = kept
            .call_tool_cached(tool, Some(arguments.clone()), &[tool.to_owned()])
            .await;
        println!(
            "{label} similar search on a kept client, {run}: {} ms, answered {}",
            t.elapsed().as_millis(),
            yes(matches!(answered, Ok(Some(_))))
        );
    };
    search("cold").await;
    for _ in 0..3 {
        search("warm").await;
    }
    let pause = std::env::var("PAUSE_MINUTES")
        .ok()
        .and_then(|m| m.parse::<u64>().ok())
        .unwrap_or(0);
    if pause > 0 {
        println!("{label}: pausing {pause} min before one more search on the same client");
        tokio::time::sleep(std::time::Duration::from_secs(pause * 60)).await;
        search(&format!("after {pause} min")).await;
    }
}

/// #476: how the server holds a session, by hand over HTTP: whether `initialize` answers with
/// an `mcp-session-id` header, and how a GET for the event stream on that session is answered.
/// Statuses and yes/no only: never the session id, the token or any body. The session is ended
/// with DELETE.
async fn session_probe(label: &str, url: &str, token: &str) {
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .unwrap_or_default();
    let post = |body: Value, session: Option<&str>| {
        let mut request = http
            .post(url)
            .bearer_auth(token)
            .header("accept", "application/json, text/event-stream")
            .json(&body);
        if let Some(session) = session {
            request = request.header("mcp-session-id", session);
        }
        request.send()
    };
    let init = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "HyperMe", "version": env!("CARGO_PKG_VERSION") }
        }
    });
    let answer = match post(init, None).await {
        Ok(answer) => answer,
        Err(e) => {
            println!(
                "{label} session probe: initialize failed: {}",
                e.without_url()
            );
            return;
        }
    };
    let session = answer
        .headers()
        .get("mcp-session-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    println!(
        "{label} session probe: initialize {}, mcp-session-id returned: {}",
        answer.status().as_u16(),
        yes(session.is_some())
    );
    let Some(session) = session else {
        return;
    };
    let initialized = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    if let Ok(answer) = post(initialized, Some(&session)).await {
        println!(
            "{label} session probe: notifications/initialized {}",
            answer.status().as_u16()
        );
    }
    let stream = http
        .get(url)
        .bearer_auth(token)
        .header("accept", "text/event-stream")
        .header("mcp-session-id", &session)
        .send()
        .await;
    match stream {
        Ok(answer) => println!(
            "{label} session probe: GET event stream {}, an event stream: {}",
            answer.status().as_u16(),
            yes(answer
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|t| t.starts_with("text/event-stream")))
        ),
        Err(e) => println!(
            "{label} session probe: GET event stream failed: {}",
            e.without_url()
        ),
    }
    match http
        .delete(url)
        .bearer_auth(token)
        .header("mcp-session-id", &session)
        .send()
        .await
    {
        Ok(answer) => println!("{label} session probe: DELETE {}", answer.status().as_u16()),
        Err(e) => println!("{label} session probe: DELETE failed: {}", e.without_url()),
    }
}

async fn mirror(caller: &McpCaller, linear: &Connector) {
    let Some(pull) = linear.pulls.first() else {
        println!("\nmirror: the preset has no pull");
        return;
    };
    let mirror_caller = caller;
    let tasks = CountingTasks::default();
    let t = Instant::now();
    match sync::pull_issues(
        mirror_caller,
        &tasks,
        ACCOUNT,
        pull,
        UtcDateTime::now(),
        &Local,
    )
    .await
    {
        Ok(report) => println!(
            "\nmirror pull (sync::pull_issues): ok, {} ms, issues {}, mirrors written {}, skipped {}, any assigned open issue: {}",
            t.elapsed().as_millis(),
            report.issues,
            *tasks.0.lock().unwrap_or_else(|p| p.into_inner()),
            report.skipped,
            yes(report.issues > 0)
        ),
        Err(e) => println!("\nmirror pull: failed: {e}"),
    }
    let me = caller
        .call("linear", "get_user", json!({ "query": "me" }))
        .await
        .ok()
        .and_then(|u| u["id"].as_str().map(str::to_owned));
    println!("get_user(\"me\") has an id: {}", yes(me.is_some()));
    let mut states = std::collections::BTreeSet::new();
    let mut all_mine = true;
    let mut one: Option<String> = None;
    for state in ["unstarted", "started"] {
        if let Ok(answer) = caller
            .call(
                "linear",
                "list_issues",
                json!({ "assignee": "me", "state": state, "limit": 100,
                        "fields": ["uuid", "statusType", "assigneeId"] }),
            )
            .await
        {
            for issue in answer["issues"].as_array().into_iter().flatten() {
                if let Some(s) = issue["statusType"].as_str() {
                    states.insert(s.to_owned());
                }
                all_mine &= issue["assigneeId"].as_str() == me.as_deref();
                if one.is_none() {
                    one = issue["uuid"].as_str().map(str::to_owned);
                }
            }
        }
    }
    println!(
        "statusType values in the pull: {states:?}; every assigneeId equals get_user(\"me\").id: {}",
        yes(all_mine && me.is_some())
    );
    for state in ["completed", "canceled", "backlog", "triage"] {
        let accepted = caller
            .call(
                "linear",
                "list_issues",
                json!({ "assignee": "me", "state": state, "limit": 1, "fields": ["statusType"] }),
            )
            .await;
        println!(
            "list_issues state {state:?}: {}",
            match accepted {
                Ok(a) => format!(
                    "accepted, answers statusType {:?}",
                    a["issues"][0]["statusType"]
                        .as_str()
                        .unwrap_or("(none listed)")
                ),
                Err(_) => "refused".to_owned(),
            }
        );
    }
    if let Some(uuid) = one {
        let mut args: serde_json::Map<String, Value> =
            pull.check_args.clone().into_iter().collect();
        args.insert(pull.check_id.clone().unwrap_or("id".into()), json!(uuid));
        match caller
            .call("linear", "get_issue", Value::Object(args))
            .await
        {
            Ok(a) => println!(
                "get_issue (check fields) on an assigned issue: shape {}",
                shape(&a)
            ),
            Err(e) => println!("get_issue on an assigned issue: failed: {e}"),
        }
    }
}

/// GitHub, read only, with the `gh` command line's token kept in memory: the planner was
/// checked above; here its similar search and its mirror pull.
async fn github_checks(cfg: &Config) {
    let out = Command::new("gh").args(["auth", "token"]).output();
    let Some(token) = out
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .filter(|t| !t.is_empty())
    else {
        println!("\nGitHub: no gh token, skipped");
        return;
    };
    let reg = registry(cfg);
    let Some(gh) = reg.get("github").cloned() else {
        println!("\nGitHub: no preset");
        return;
    };
    let memory = Arc::new(Memory::default());
    memory
        .0
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .push((GITHUB_ACCOUNT.to_owned(), token.clone()));
    let auth = Arc::new(AccountAuth::stored(memory, GITHUB_ACCOUNT, None));
    let Some(server) = gh.servers.first() else {
        return;
    };
    let Transport::Http(url) = &server.transport else {
        return;
    };
    let remote = || {
        RemoteServer::new(
            &server.id,
            url,
            auth.clone(),
            Arc::new(MemoryRequestLog::default()),
            Arc::new(|| UtcDateTime::now().date()),
        )
    };
    let reads: Vec<String> = gh
        .pulls
        .iter()
        .flat_map(|p| p.tools())
        .chain(
            gh.actions
                .iter()
                .filter_map(|a| a.similar.as_ref().map(|s| s.tool.clone())),
        )
        .collect();
    let caller = McpCaller::new(vec![remote()], reads.clone());
    println!("\nGitHub allowlist (read tools only): {reads:?}");

    // A title in memory from one of the repository's open issues.
    let title = caller
        .call(
            &server.id,
            "search_issues",
            json!({ "query": format!("repo:{GITHUB_REPO} is:issue is:open"), "perPage": 1 }),
        )
        .await
        .ok()
        .and_then(|a| a["items"][0]["title"].as_str().map(str::to_owned));
    let Some(title) = title else {
        println!("GitHub: no open issue to borrow a title from");
        return;
    };
    match ticket::plan_with(
        &json!({ "title": title, "tracker": "GitHub" }),
        &reg,
        &cfg.connectors,
        None,
        Some("create a ticket for this in GitHub"),
    ) {
        Ok(plan) if plan.connector != "github" => {
            println!("GitHub planner: went to {}, not GitHub", plan.connector)
        }
        Ok(plan) => match similar::search(&plan, &reg) {
            Some(search) => {
                let Value::Object(arguments) = search.arguments.clone() else {
                    return;
                };
                let t = Instant::now();
                match remote()
                    .call_tool_cached(
                        &search.tool,
                        Some(arguments),
                        std::slice::from_ref(&search.tool),
                    )
                    .await
                {
                    Ok(Some(result)) => {
                        let value = serde_json::to_value(&result).unwrap_or_default();
                        if value["isError"] == Value::Bool(true) {
                            let words = similar::title_words(&title);
                            let text = value["content"][0]["text"].as_str().unwrap_or("");
                            let masked = words
                                .split_whitespace()
                                .fold(text.to_owned(), |t, w| t.replace(w, "<word>"));
                            println!(
                                "GitHub similar search error (title words masked): {}",
                                masked.chars().take(300).collect::<String>()
                            );
                        }
                        let body = value["content"][0]["text"]
                            .as_str()
                            .and_then(|t| serde_json::from_str::<Value>(t).ok())
                            .unwrap_or_default();
                        println!(
                            "GitHub similar search: ok, {} ms, {} issue(s) listed, isError {}, \
                             structured {}, text body {}, items {}, first item {}",
                            t.elapsed().as_millis(),
                            search.issues(&value).len(),
                            value["isError"],
                            yes(value["structuredContent"].is_object()),
                            shape(&body),
                            body["items"].as_array().map_or(0, Vec::len),
                            shape(&body["items"][0])
                        );
                    }
                    Ok(None) => println!("GitHub similar search: skipped (no token)"),
                    Err(e) => println!("GitHub similar search: failed: {e}"),
                }
            }
            None => println!("GitHub similar search: not made"),
        },
        Err(e) => println!("GitHub planner: refused: {e}"),
    }
    // #476: a kept client, as the app keeps one now; then how the server holds a session.
    if let Ok(plan) = ticket::plan_with(
        &json!({ "title": title, "tracker": "GitHub" }),
        &reg,
        &cfg.connectors,
        None,
        Some("create a ticket for this in GitHub"),
    ) && let Some(search) = similar::search(&plan, &reg)
        && let Value::Object(arguments) = search.arguments.clone()
    {
        kept_timings("GitHub", &remote(), &search.tool, &arguments).await;
    }
    session_probe("GitHub", url, &token).await;
    if let Some(pull) = gh.pulls.first() {
        // The raw answer's keys, to read a skipped item: never its values.
        if let Ok(answer) = caller
            .call(
                &server.id,
                &pull.tool,
                Value::Object(pull.args.clone().into_iter().collect()),
            )
            .await
        {
            let items = answer[pull.list.as_str()]
                .as_array()
                .cloned()
                .unwrap_or_default();
            println!(
                "GitHub pull answer: shape {}, items {}, each item has id and title: {}, first item {}",
                shape(&answer),
                items.len(),
                yes(items
                    .iter()
                    .all(|i| i.get("id").is_some() && i.get("title").is_some())),
                items.first().map_or("-".to_owned(), shape)
            );
        }
        let tasks = CountingTasks::default();
        let t = Instant::now();
        match sync::pull_issues(
            &caller,
            &tasks,
            GITHUB_ACCOUNT,
            pull,
            UtcDateTime::now(),
            &Local,
        )
        .await
        {
            Ok(report) => println!(
                "GitHub mirror pull: ok, {} ms, issues {}, mirrors written {}, skipped {}",
                t.elapsed().as_millis(),
                report.issues,
                *tasks.0.lock().unwrap_or_else(|p| p.into_inner()),
                report.skipped
            ),
            Err(e) => println!("GitHub mirror pull: failed: {e}"),
        }
    }
}

/// Disconnect: revoke this sign-in's token at Linear, delete this check's own items, and check.
async fn finish(linear: &Connector, store: &Arc<Keychain>) {
    let had = store.get(ACCOUNT).ok().flatten().is_some()
        || store.get(&client_item(ACCOUNT)).ok().flatten().is_some();
    if !had {
        println!("\nnothing to remove");
        return;
    }
    let t = Instant::now();
    let revoked = setup::disconnect_discovered(linear, &**store, &NoData, ACCOUNT).await;
    println!(
        "\ndisconnect: revoked at Linear: {}, {} ms",
        match &revoked {
            Ok(()) => "yes".to_owned(),
            Err(e) => format!("no ({e})"),
        },
        t.elapsed().as_millis()
    );
    println!(
        "own keychain items left: refresh token {}, client {}",
        yes(store.get(ACCOUNT).ok().flatten().is_some()),
        yes(store.get(&client_item(ACCOUNT)).ok().flatten().is_some())
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The check never touches the app's Keychain service or its shared item.
    #[test]
    fn the_check_keeps_its_own_keychain_service() {
        assert_ne!(SERVICE, "ai.hyperme.connector");
        assert_ne!(SERVICE, "HyperMe");
        assert!(ACCOUNT.starts_with("linear:"));
    }

    /// Only the preset's read tools are allowed: never save_issue, save_comment or another write.
    #[test]
    fn the_allowlist_holds_read_tools_only() {
        let linear = registry(&config("ABC", false))
            .get("linear")
            .expect("linear preset")
            .clone();
        let allow = read_allowlist(&linear);
        assert!(allow.contains(&"list_issues".to_owned()));
        assert!(allow.contains(&"list_teams".to_owned()));
        for write in ["save_issue", "save_comment", "merge_diff", "delete_comment"] {
            assert!(!allow.contains(&write.to_owned()), "{write}");
        }
        for pull in &linear.pulls {
            for tool in pull.tools() {
                assert!(allow.contains(&tool), "{tool}");
            }
        }
    }

    /// The OR test's words never share a title and come from different titles.
    #[test]
    fn the_or_pair_never_shares_a_title() {
        let titles = vec![
            "Fix the widget layout".to_owned(),
            "Widget colours in dark mode".to_owned(),
            "Speed up startup".to_owned(),
        ];
        let (a, b) = or_pair(&titles).expect("a pair");
        assert!(!titles.iter().any(|t| {
            let w = words(t);
            w.contains(&a) && w.contains(&b)
        }));
    }
}
