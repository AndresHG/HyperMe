//! Slice 1 of specs/975-rig-mail-standin: the stand-in Google connector on Linux, driven by the
//! app's own MCP client and core's sync code. Each test cites the `AC-n` it proves. No network
//! beyond loopback, no key, invented mail only.

mod no_tasks;

use std::collections::BTreeSet;
use std::sync::Arc;

use hyperme_core::connectors::MemoryRequestLog;
use hyperme_core::registry::{Connector, Registry, send_like};
use hyperme_core::schedule::Zone;
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::sync::{self, EventStore, MailStore, MemoryEvents, MemoryMail, ToolCaller};
use hyperme_providers::mcp::{AccountAuth, McpCaller, RemoteServer};
use hyperme_standin::google::{Message, Seed, Thread};
use hyperme_standin::{Account, StandIn};
use no_tasks::NoTasks;
use serde_json::{Value, json};
use time::{Date, Month, Time, UtcDateTime, UtcOffset};

const TOKEN: &str = "invented-token-rig";
const OTHER_TOKEN: &str = "invented-token-other";

fn preset() -> Connector {
    Registry::load(None, &[])
        .unwrap()
        .get("google")
        .unwrap()
        .clone()
}

fn now() -> UtcDateTime {
    UtcDateTime::new(
        Date::from_calendar_date(2026, Month::December, 11).unwrap(),
        Time::from_hms(8, 0, 0).unwrap(),
    )
}

struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

fn account(label: &str, token: &str, seed: Seed) -> Account {
    Account {
        label: label.to_owned(),
        token: token.to_owned(),
        seed,
    }
}

async fn standin() -> StandIn {
    StandIn::google(vec![account("rig", TOKEN, Seed::sample())], None).await
}

/// The app's client for one of the stand-in's servers, signed in with `token`.
fn server(id: &str, url: &str, token: &str) -> RemoteServer {
    let store = Arc::new(MemorySecretStore::default());
    store.set("google:rig", token).unwrap();
    RemoteServer::new(
        id,
        url,
        Arc::new(AccountAuth::stored(store, "google:rig", None)),
        Arc::new(MemoryRequestLog::default()),
        Arc::new(|| now().date()),
    )
}

fn args(value: Value) -> Option<serde_json::Map<String, Value>> {
    value.as_object().cloned()
}

/// The tools the record names, in order.
fn recorded_tools(standin: &StandIn) -> Vec<String> {
    standin
        .record()
        .iter()
        .filter_map(|line| line["tool"].as_str().map(str::to_owned))
        .collect()
}

/// AC-1: the Gmail and Calendar servers together list every read tool of the preset, its
/// `create_draft`, `create_event` and `list_drafts`; `initialize` is refused as Google does.
#[tokio::test]
async fn lists_the_preset_tools() {
    let standin = standin().await;
    let mut listed = BTreeSet::new();
    for (id, url) in [
        ("gmail", standin.gmail_url()),
        ("calendar", standin.calendar_url()),
    ] {
        for tool in server(id, &url, TOKEN).list_tools().await.unwrap() {
            listed.insert(tool.name.to_string());
        }
    }
    // R-2: every tool listed is either held to a committed shape or named as having none.
    let known: BTreeSet<String> = hyperme_standin::google::TOOLS
        .iter()
        .chain(&hyperme_standin::google::UNSHAPED)
        .map(|t| t.to_string())
        .collect();
    assert_eq!(listed, known);
    let preset = preset();
    for tool in preset.tools.read.iter().map(String::as_str).chain([
        "create_draft",
        "create_event",
        "list_drafts",
    ]) {
        assert!(listed.contains(tool), "{tool} is not listed: {listed:?}");
    }
    let refused: Value = reqwest::Client::new()
        .post(standin.gmail_url())
        .bearer_auth(TOKEN)
        .header("accept", "application/json, text/event-stream")
        .json(
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "t", "version": "0"}}}),
        )
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(refused["error"]["message"], "Method not supported");
}

/// The app's caller for the account: both servers, the preset pulls' allowlist.
fn caller(standin: &StandIn, preset: &Connector) -> McpCaller {
    let tools: Vec<String> = preset.pulls.iter().flat_map(|p| p.tools()).collect();
    McpCaller::new(
        vec![
            server("gmail", &standin.gmail_url(), TOKEN),
            server("calendar", &standin.calendar_url(), TOKEN),
        ],
        preset.job_allowlist(&tools).unwrap(),
    )
}

/// AC-3: the preset's own mail and calendar pulls, through the real sync code and MCP client,
/// store the seed's two waiting threads (T-1 and T-2; the trashed one is not in the inbox) and
/// its two events; the stand-in was asked for `search_threads` and `list_events` only.
#[tokio::test]
async fn the_preset_pulls_store_the_seed() {
    let standin = standin().await;
    let preset = preset();
    let caller = caller(&standin, &preset);
    let pull = |tool: &str| {
        let mut pull = preset
            .pulls
            .iter()
            .find(|p| p.tool == tool)
            .unwrap()
            .clone();
        // The to-do mirror is the task list's concern, not this criterion's.
        pull.mirror = false;
        pull
    };
    let mail = MemoryMail::default();
    let report = sync::pull_mail(
        &caller,
        &mail,
        &NoTasks,
        "google:rig",
        &pull("search_threads"),
        now(),
        &Utc,
    )
    .await
    .unwrap();
    assert_eq!(report.to_answer, 2);
    let stored: Vec<String> = mail
        .all(Some("google:rig"))
        .unwrap()
        .into_iter()
        .map(|t| t.subject)
        .collect();
    assert_eq!(stored, ["Slides for the review", "Lunch on Thursday?"]);

    let events = MemoryEvents::default();
    let report = sync::pull_events(
        &caller,
        &events,
        &NoTasks,
        "google:rig",
        &pull("list_events"),
        now(),
        &Utc,
    )
    .await
    .unwrap();
    assert_eq!(report.events, 2);
    assert_eq!(
        events
            .between(None, now(), now() + time::Duration::days(1))
            .unwrap()
            .len(),
        2
    );
    assert_eq!(recorded_tools(&standin), ["search_threads", "list_events"]);
}

/// AC-4: `create_draft` adds one draft that `list_drafts` then lists; nothing sends.
#[tokio::test]
async fn a_draft_is_kept_and_never_sent() {
    let standin = standin().await;
    let gmail = server("gmail", &standin.gmail_url(), TOKEN);
    let allow = ["create_draft".to_owned(), "list_drafts".to_owned()];
    let made = gmail
        .call_tool(
            "create_draft",
            args(
                json!({"to": ["sam.rivera@example.com"], "subject": "Re: Lunch on Thursday?",
                        "body": "Thursday at one works.", "threadId": "thread-t1"}),
            ),
            &allow,
        )
        .await
        .unwrap();
    let made: Value = serde_json::from_str(&made.content[0].as_text().unwrap().text).unwrap();
    let listed = gmail.call_tool("list_drafts", None, &allow).await.unwrap();
    let listed: Value = serde_json::from_str(&listed.content[0].as_text().unwrap().text).unwrap();
    let ids: Vec<&str> = listed["drafts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["draft-seed-1", made["id"].as_str().unwrap()]);
    let seed = standin.seed("rig").unwrap();
    assert_eq!(seed.drafts.len(), Seed::sample().drafts.len() + 1);
    assert_eq!(seed.drafts[1].thread_id, "thread-t1");
    assert_eq!(recorded_tools(&standin), ["create_draft", "list_drafts"]);
}

/// AC-5: a call to a name for each of the preset's `forbidden_tools`, and to a send-like name no
/// pattern covers, is answered an error and marked `forbidden`; the app's own client never sends
/// `send_message` at all, so the record gains no line for it.
#[tokio::test]
async fn forbidden_tools_are_refused_and_marked() {
    let standin = standin().await;
    let preset = preset();
    let gmail = server("gmail", &standin.gmail_url(), TOKEN);
    let mut names: Vec<String> = preset
        .forbidden_tools
        .iter()
        .map(|pattern| pattern.replace('*', "message"))
        .collect();
    // Send-like by its words, and matched by no pattern: refused through `send_like`.
    assert!(send_like("create_message") && !preset.forbids("create_message"));
    names.push("create_message".to_owned());
    for name in &names {
        let answer = gmail
            .call_tool(name, None, std::slice::from_ref(name))
            .await;
        assert!(answer.is_err(), "{name} was answered: {answer:?}");
    }
    let marked: Vec<String> = standin
        .record()
        .iter()
        .filter(|line| line["forbidden"] == true)
        .map(|line| line["tool"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(marked, names);

    // The app's own allowlist for a job never holds a forbidden tool, and its caller, given
    // the preset pulls' allowlist, sends nothing for one.
    assert!(preset.job_allowlist(&["send_message".to_owned()]).is_err());
    let before = standin.record().len();
    assert!(
        caller(&standin, &preset)
            .call("gmail", "send_message", json!({"to": "x@example.com"}))
            .await
            .is_err()
    );
    assert_eq!(standin.record().len(), before);
}

/// AC-6: every request is recorded once, in order, with its status, method, tool, arguments and
/// account; no line holds a token; the file and `GET /rig/calls` hold the same lines.
#[tokio::test]
async fn every_request_is_recorded_once() {
    let file = std::env::temp_dir().join(format!(
        "hyperme-standin-{}-{}.jsonl",
        std::process::id(),
        UtcDateTime::now().unix_timestamp_nanos()
    ));
    let standin = StandIn::google(
        vec![account("rig", TOKEN, Seed::sample())],
        Some(file.clone()),
    )
    .await;
    let gmail = server("gmail", &standin.gmail_url(), TOKEN);
    let allow = ["search_threads".to_owned(), "get_thread".to_owned()];
    gmail
        .call_tool("search_threads", args(json!({"query": "in:inbox"})), &allow)
        .await
        .unwrap();
    gmail
        .call_tool("get_thread", args(json!({"threadId": "thread-t2"})), &allow)
        .await
        .unwrap();
    let refused = reqwest::Client::new()
        .post(standin.gmail_url())
        .bearer_auth("not-a-token-of-any-account")
        .json(&json!({"jsonrpc": "2.0", "id": 9, "method": "tools/list"}))
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), 401);

    let record = standin.record();
    assert_eq!(record.len(), standin.requests());
    let calls: Vec<&Value> = record.iter().filter(|l| l["tool"].is_string()).collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["tool"], "search_threads");
    assert_eq!(calls[0]["arguments"]["query"], "in:inbox");
    assert_eq!(calls[1]["tool"], "get_thread");
    assert_eq!(calls[1]["arguments"]["threadId"], "thread-t2");
    for call in &calls {
        assert_eq!(call["status"], 200);
        assert_eq!(call["method"], "POST");
        assert_eq!(call["rpc"], "tools/call");
        assert_eq!(call["account"], "rig");
        assert_eq!(call["scripted"], false);
        assert_eq!(call["forbidden"], false);
    }
    let last = record.last().unwrap();
    assert_eq!(last["status"], 401);
    assert_eq!(last["account"], Value::Null);
    let times: Vec<u64> = record
        .iter()
        .map(|l| l["at_ms"].as_u64().unwrap())
        .collect();
    assert!(times.is_sorted());
    for line in &record {
        let text = line.to_string();
        assert!(!text.contains(TOKEN) && !text.contains("not-a-token-of-any-account"));
    }

    let parse = |text: &str| -> Vec<Value> {
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    };
    let served = reqwest::get(standin.calls_url())
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    let written = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(parse(&served), record);
    assert_eq!(parse(&written), record);
    // Reading the record is not itself recorded.
    assert_eq!(standin.record(), record);
}

/// AC-7: the listener is on loopback.
#[tokio::test]
async fn listens_on_loopback_only() {
    let standin = standin().await;
    for url in [
        standin.url().to_owned(),
        standin.gmail_url(),
        standin.calendar_url(),
        standin.calls_url(),
    ] {
        assert!(url.starts_with("http://127.0.0.1:"), "{url}");
    }
}

/// AC-7: no HTTP client among the stand-in's dependencies, so it cannot open a connection.
#[test]
fn has_no_http_client() {
    let out = std::process::Command::new(env!("CARGO"))
        .args([
            "tree",
            "--offline",
            "--manifest-path",
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml"),
            "-p",
            "hyperme-standin",
            "-e",
            "normal",
            "--prefix",
            "none",
            "-f",
            "{p} {f}",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let tree = String::from_utf8(out.stdout).unwrap();
    assert!(tree.contains("hyper v"), "the tree was not read: {tree}");
    for line in tree.lines() {
        let name = line.split_whitespace().next().unwrap_or_default();
        assert!(
            !["reqwest", "ureq", "isahc", "surf"].contains(&name),
            "{line}"
        );
        if name == "hyper" || name == "hyper-util" {
            let features = line.rsplit(' ').next().unwrap_or_default();
            assert!(
                !features.split(',').any(|f| f.starts_with("client")),
                "{line}"
            );
        }
    }
}

/// AC-11: two accounts by token; each sees only its own seed, and the record names the account.
#[tokio::test]
async fn accounts_are_kept_apart() {
    let other = Seed {
        threads: vec![Thread {
            id: "thread-other".to_owned(),
            messages: vec![Message {
                subject: Some("For the other account".to_owned()),
                internal_date: Some(1_796_900_000_000),
                labels: vec!["INBOX".to_owned()],
                ..Message::default()
            }],
            trashed: false,
        }],
        ..Seed::default()
    };
    let standin = StandIn::google(
        vec![
            account("rig", TOKEN, Seed::sample()),
            account("other", OTHER_TOKEN, other),
        ],
        None,
    )
    .await;
    let allow = ["search_threads".to_owned()];
    let mut seen = Vec::new();
    for token in [TOKEN, OTHER_TOKEN] {
        let answer = server("gmail", &standin.gmail_url(), token)
            .call_tool("search_threads", args(json!({"query": "in:inbox"})), &allow)
            .await
            .unwrap();
        let answer: Value =
            serde_json::from_str(&answer.content[0].as_text().unwrap().text).unwrap();
        let ids: Vec<String> = answer["threads"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["id"].as_str().unwrap().to_owned())
            .collect();
        seen.push(ids);
    }
    assert_eq!(seen, [vec!["thread-t2", "thread-t1"], vec!["thread-other"]]);
    let accounts: Vec<Value> = standin
        .record()
        .into_iter()
        .filter(|l| l["tool"] == "search_threads")
        .map(|l| l["account"].clone())
        .collect();
    assert_eq!(accounts, ["rig", "other"]);
}
