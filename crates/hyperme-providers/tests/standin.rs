//! Slices 1 and 2 of specs/975-rig-mail-standin: the stand-in Google connector on Linux, driven by the
//! app's own MCP client and core's sync code. Each test cites the `AC-n` it proves. No network
//! beyond loopback, no key, invented mail only.

mod no_tasks;

use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::agent::mail::query;
use hyperme_core::approval::{Approval, ApprovalAsk, ApprovalFuture, Approver};
use hyperme_core::config::Connectors;
use hyperme_core::connector_settings as cs;
use hyperme_core::connector_setup as core_setup;
use hyperme_core::connectors::MemoryRequestLog;
use hyperme_core::registry::{Connector, Registry, send_like};
use hyperme_core::schedule::Zone;
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::sync::{self, EventStore, MailStore, MemoryEvents, MemoryMail, ToolCaller};
use hyperme_providers::mcp::{AccountAuth, ConnectorError, McpCaller, RemoteServer};
use hyperme_providers::oauth::{Browser, DEFAULT_LISTEN_TIMEOUT};
use hyperme_providers::setup::{self, ClientCredentials};
use hyperme_standin::google::{Attendee, Event, Message, Seed, Thread};
use hyperme_standin::{Account, Failure, Script, StandIn};
use no_tasks::NoTasks;
use serde_json::{Value, json};
use time::{Date, Duration as Span, Month, OffsetDateTime, Time, UtcDateTime, UtcOffset};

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

/// Spec 922 AC-14, AC-16 and AC-19, the stand-in's part: the app's own search gets the events of
/// its days that hold every word wherever Google looks for them, in the order it asked for, one
/// page after another; with more pages than it reads it knows the list is partial. The guests,
/// the description and the place do come from the server, so a test that finds none of them in a
/// model's request proves that the app left them out.
#[tokio::test]
async fn list_events_searches_orders_and_pages_as_the_app_asks() {
    let event = |id: &str, summary: &str, day: Date| Event {
        id: id.to_owned(),
        summary: summary.to_owned(),
        start: format!("{day}T13:00:00Z"),
        end: format!("{day}T14:00:00Z"),
        status: "confirmed".to_owned(),
        ..Event::default()
    };
    let today = now().date();
    let mut events = vec![
        event("too-old", "Lunch with Ana Ruiz", today - Span::days(90)),
        event("by-title", "Lunch with Ana Ruiz", today - Span::days(20)),
        Event {
            attendees: vec![Attendee {
                email: "ana.ruiz@example.com".to_owned(),
                name: Some("Ana Ruiz".to_owned()),
            }],
            description: Some("Bring the drawings".to_owned()),
            location: Some("Room 4".to_owned()),
            ..event("by-guest", "Design review", today - Span::days(9))
        },
        event("one-word", "Ana's birthday", today - Span::days(5)),
        event("to-come", "Ruiz, Ana: planning", today + Span::days(3)),
    ];
    events
        .extend((1..=12).map(|n| event(&format!("run-{n}"), "Morning run", today - Span::days(n))));
    let seed = Seed {
        events,
        events_a_page: Some(1),
        ..Seed::default()
    };
    let standin = StandIn::google(vec![account("rig", TOKEN, seed)], None).await;
    let preset = preset();
    let caller = caller(&standin, &preset);
    let pull = preset
        .pulls
        .iter()
        .find(|p| p.tool == "list_events")
        .unwrap();
    let search = async |words: &str, days: i64| {
        let from = today - Span::days(60);
        let to = OffsetDateTime::from(now()) + Span::days(days);
        sync::search_events(
            &caller,
            "google:rig",
            pull,
            Some(words),
            (from, to),
            now(),
            &Utc,
        )
        .await
        .unwrap()
    };

    let found = search("ana ruiz", 7).await;
    assert!(found.whole);
    assert_eq!(found.events.len(), 3, "{found:?}");
    let titles: Vec<&str> = found
        .events
        .iter()
        .map(|f| f.event.title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "Ruiz, Ana: planning",
            "Design review",
            "Lunch with Ana Ruiz"
        ]
    );
    // One page an event, each after the first asked by the token of the one before it.
    assert_eq!(recorded_tools(&standin).len(), 3);
    // Up to now, what is to come is not there.
    assert_eq!(search("ana ruiz", 0).await.events.len(), 2);

    let partial = search("run", 0).await;
    assert!(!partial.whole);
    assert_eq!(partial.events.len(), 10, "{partial:?}");

    // The guest is in the answer itself.
    let calendar = server("calendar", &standin.calendar_url(), TOKEN);
    let raw = calendar
        .call_tool(
            "list_events",
            args(json!({"fullText": "drawings"})),
            &["list_events".to_owned()],
        )
        .await
        .unwrap();
    let raw = &raw.content[0].as_text().unwrap().text;
    for held in ["ana.ruiz@example.com", "Bring the drawings", "Room 4"] {
        assert!(raw.contains(held), "{held} is not in {raw}");
    }
}

/// Spec 922 AC-14a, AC-19 and AC-20, the stand-in's part: the agent's search of mail gets the
/// threads that hold its words, from whom and since when it says, a word in quotes as it is
/// written; one page of them, with what follows and what was held back; and an opened mail its
/// attachments.
#[tokio::test]
async fn mail_is_searched_as_the_agent_asks() {
    let today = OffsetDateTime::now_utc();
    let thread = |id: &str, sender: &str, body: Option<&str>, days: i64| Thread {
        id: id.to_owned(),
        messages: vec![Message {
            subject: Some("The delivery".to_owned()),
            sender: Some(sender.to_owned()),
            body: body.map(str::to_owned),
            internal_date: Some((today - Span::days(days)).unix_timestamp() * 1_000),
            attachments: vec!["plan.pdf".to_owned()],
            ..Message::default()
        }],
        trashed: false,
    };
    let lucia = "Lucía Prado <lucia@example.test>";
    let seed = Seed {
        threads: vec![
            thread("new", lucia, Some("INV-12345 comes or goes"), 2),
            thread("old", lucia, Some("INV-12345"), 40),
            thread("other", "sam@example.test", None, 2),
        ],
        ..Seed::default()
    };
    let search = async |seed: &Seed, words: &str, from: &str, days: Option<u16>| {
        let standin = StandIn::google(vec![account("rig", TOKEN, seed.clone())], None).await;
        let preset = preset();
        let caller = caller(&standin, &preset);
        let pull = preset.pulls.iter().find(|p| p.into == "mail").unwrap();
        let query = query(pull.look.as_ref().unwrap(), words, from, days).unwrap();
        let found = sync::look_for_mail(&caller, "google:rig", pull, &query, now()).await;
        let found = found.unwrap();
        let ids: Vec<String> = found.mails.iter().map(|f| f.mail.id.clone()).collect();
        (ids, found.whole, found.held_back)
    };
    let ids = async |words: &str, from: &str, days| search(&seed, words, from, days).await.0;
    assert_eq!(ids("delivery", "", None).await, ["new", "other", "old"]);
    assert_eq!(ids("delivery", "Lucía Prado", None).await, ["new", "old"]);
    assert_eq!(ids("inv-12345", "", Some(31)).await, ["new"]);
    assert_eq!(ids("comes OR nothing", "", None).await, [""; 0]);
    assert_eq!(ids("in:trash", "", None).await, [""; 0]);
    // A word is a whole one.
    assert_eq!(ids("deliver", "", None).await, [""; 0]);

    let paged = Seed {
        threads_a_page: Some(2),
        mails_held_back: 3,
        ..seed.clone()
    };
    let (ids, whole, held_back) = search(&paged, "delivery", "", None).await;
    assert_eq!((ids.len(), whole, held_back), (2, false, true));
    let empty = Seed {
        threads_a_page: Some(0),
        ..seed.clone()
    };
    let (ids, whole, held_back) = search(&empty, "delivery", "", None).await;
    assert_eq!((ids.len(), whole, held_back), (0, false, false));

    let standin = StandIn::google(vec![account("rig", TOKEN, seed)], None).await;
    let preset = preset();
    let pull = preset.pulls.iter().find(|p| p.into == "mail").unwrap();
    let read = sync::read_messages(&caller(&standin, &preset), pull, "other").await;
    let read = read.unwrap();
    assert_eq!(read[0].0.body, "");
    assert_eq!(read[0].1, ["plan.pdf"]);

    // The names apart from the addresses, as Google's reference has them.
    let seed = Seed {
        names_apart: true,
        threads: vec![thread("new", lucia, None, 2)],
        ..Seed::default()
    };
    let standin = StandIn::google(vec![account("rig", TOKEN, seed)], None).await;
    let caller = caller(&standin, &preset);
    let as_sent = sync::read_thread(&caller, pull, "new").await.unwrap();
    assert_eq!(as_sent[0].sender, "lucia@example.test");
    let read = sync::read_messages(&caller, pull, "new").await.unwrap();
    assert_eq!(read[0].0.sender, lucia);
    let found = sync::look_for_mail(&caller, "google:rig", pull, "delivery", now()).await;
    let sender = found.unwrap().mails.remove(0).mail.sender;
    assert_eq!(sender.name.as_deref(), Some("Lucía Prado"));
}

/// Spec 922 AC-18, the stand-in's part: a hold keeps only the calls whose arguments hold its text,
/// until the test lets go; the calendar's other reads are answered at once.
#[tokio::test]
async fn a_search_is_held_until_it_is_let_go() {
    let standin = standin().await;
    standin.add_script(Script::Hold {
        tool: "list_events".to_owned(),
        holding: "fullText".to_owned(),
    });
    let calendar = server("calendar", &standin.calendar_url(), TOKEN);
    let allow = ["list_events".to_owned()];
    calendar
        .call_tool("list_events", args(json!({"pageSize": 1})), &allow)
        .await
        .unwrap();
    let search = calendar.call_tool("list_events", args(json!({"fullText": "review"})), &allow);
    let mut search = std::pin::pin!(search);
    assert!(
        tokio::time::timeout(Duration::from_millis(500), &mut search)
            .await
            .is_err()
    );
    standin.release();
    search.await.unwrap();
    assert_eq!(
        lines_of(&standin, "list_events"),
        [(200, false), (200, true)]
    );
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

/// An approver that answers from a list and keeps what it was asked.
#[derive(Default)]
struct Answers {
    answers: Mutex<VecDeque<Approval>>,
    asked: Mutex<Vec<ApprovalAsk>>,
}

impl Answers {
    fn new(choices: &[&str]) -> Self {
        Answers {
            answers: Mutex::new(
                choices
                    .iter()
                    .map(|c| Approval::Choice((*c).to_owned()))
                    .collect(),
            ),
            asked: Mutex::default(),
        }
    }
}

impl Approver for Answers {
    fn answer(&self, ask: ApprovalAsk) -> ApprovalFuture<'_> {
        self.asked.lock().unwrap().push(ask);
        let answer = self
            .answers
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Approval::NoAnswer);
        Box::pin(std::future::ready(answer))
    }
}

/// The record's lines for `tool`: (HTTP status, scripted).
fn lines_of(standin: &StandIn, tool: &str) -> Vec<(u64, bool)> {
    standin
        .record()
        .iter()
        .filter(|l| l["tool"] == tool)
        .map(|l| {
            (
                l["status"].as_u64().unwrap(),
                l["scripted"].as_bool().unwrap(),
            )
        })
        .collect()
}

/// AC-8: a delay on `get_thread` holds its answer at least 2,000 ms and no other tool's (on the
/// real clock: a paused clock fires the client's own timeouts while loopback IO is in flight); `fail = 2` on `list_events` gives two 503s and then a normal answer; an approval
/// script asks with Google's four-choice form, completes on `ALLOW_ONCE` and ends as an error on
/// `DENY_ONCE`. Every scripted answer is marked in the record, and no other.
#[tokio::test]
async fn scripts_change_only_their_tool() {
    let standin = standin().await;
    standin.add_script(Script::Delay {
        tool: "get_thread".to_owned(),
        delay: Duration::from_millis(2000),
    });
    standin.add_script(Script::Fail {
        tool: "list_events".to_owned(),
        count: 2,
        how: Failure::Http503,
    });
    standin.add_script(Script::Approval {
        tool: "create_draft".to_owned(),
        count: 2,
    });
    let gmail = server("gmail", &standin.gmail_url(), TOKEN);
    let calendar = server("calendar", &standin.calendar_url(), TOKEN);
    let allow: Vec<String> = [
        "get_thread",
        "search_threads",
        "list_events",
        "create_draft",
    ]
    .map(str::to_owned)
    .to_vec();

    let start = tokio::time::Instant::now();
    gmail
        .call_tool("search_threads", args(json!({"query": "in:inbox"})), &allow)
        .await
        .unwrap();
    assert!(start.elapsed() < Duration::from_millis(2000));
    let start = tokio::time::Instant::now();
    gmail
        .call_tool("get_thread", args(json!({"threadId": "thread-t1"})), &allow)
        .await
        .unwrap();
    assert!(start.elapsed() >= Duration::from_millis(2000));

    let mut tries = 0;
    while calendar
        .call_tool("list_events", None, &allow)
        .await
        .is_err()
    {
        tries += 1;
        assert!(tries < 5, "list_events never answered");
    }
    assert_eq!(
        lines_of(&standin, "list_events"),
        [(503, true), (503, true), (200, false)]
    );

    let draft = args(
        json!({"to": ["sam.rivera@example.com"], "subject": "Re: Slides",
                            "body": "Sent before Friday.", "threadId": "thread-t2"}),
    );
    let allowing = Answers::new(&["ALLOW_ONCE"]);
    gmail
        .call_tool_with("create_draft", draft.clone(), &allow, &allowing)
        .await
        .unwrap();
    let asked = allowing.asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].title, "Allow HyperMe to use create_draft?");
    let choices: Vec<&str> = asked[0].choices.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(
        choices,
        [
            "ALLOW_ONCE",
            "ALLOW_OWNER_ALWAYS",
            "ALLOW_TOOL_ALWAYS",
            "DENY_ONCE"
        ]
    );
    let denying = Answers::new(&["DENY_ONCE"]);
    let denied = gmail
        .call_tool_with("create_draft", draft, &allow, &denying)
        .await;
    assert!(
        matches!(denied, Err(ConnectorError::Denied(_))),
        "{denied:?}"
    );
    assert_eq!(
        lines_of(&standin, "create_draft"),
        [(200, true), (200, true), (200, true), (200, true)]
    );
    assert_eq!(lines_of(&standin, "search_threads"), [(200, false)]);
    assert_eq!(lines_of(&standin, "get_thread"), [(200, true)]);

    // R-8's other failure: one tool error, then the normal answer.
    standin.add_script(Script::Fail {
        tool: "list_drafts".to_owned(),
        count: 1,
        how: Failure::ToolError,
    });
    let allow = ["list_drafts".to_owned()];
    let failed = gmail.call_tool("list_drafts", None, &allow).await;
    assert!(
        failed.as_ref().map_or(true, |r| r.is_error == Some(true)),
        "{failed:?}"
    );
    let normal = gmail.call_tool("list_drafts", None, &allow).await.unwrap();
    assert_ne!(normal.is_error, Some(true));
    assert_eq!(
        lines_of(&standin, "list_drafts"),
        [(200, true), (200, false)]
    );
}

/// AC-9: after an approval's round trip on `create_draft`, the seed holds exactly one new draft
/// and `list_drafts` lists it. (The round trip itself is held by `approvals.rs`.)
#[tokio::test]
async fn an_approved_draft_is_kept_once() {
    let standin = standin().await;
    standin.add_script(Script::Approval {
        tool: "create_draft".to_owned(),
        count: 1,
    });
    let gmail = server("gmail", &standin.gmail_url(), TOKEN);
    let allow = ["create_draft".to_owned(), "list_drafts".to_owned()];
    let draft = args(
        json!({"to": ["sam.rivera@example.com"], "subject": "Re: Lunch",
                            "body": "Thursday at one works.", "threadId": "thread-t1"}),
    );
    // A call that leaves the form unanswered makes nothing, and the next call is asked again.
    let silent = Answers::new(&[]);
    let unanswered = gmail
        .call_tool_with("create_draft", draft.clone(), &allow, &silent)
        .await;
    assert!(unanswered.is_err(), "{unanswered:?}");
    assert_eq!(standin.seed("rig").unwrap().drafts, Seed::sample().drafts);
    let allowing = Answers::new(&["ALLOW_ONCE"]);
    gmail
        .call_tool_with("create_draft", draft, &allow, &allowing)
        .await
        .unwrap();
    assert_eq!(silent.asked.lock().unwrap().len(), 1);
    assert_eq!(allowing.asked.lock().unwrap().len(), 1);
    // Spec 975 AC-28: the record shows the round trip, the form's `requestState` sent again
    // with `ALLOW_ONCE`; a first call carries neither.
    let calls: Vec<Value> = standin
        .record()
        .into_iter()
        .filter(|l| l["tool"] == "create_draft")
        .collect();
    assert_eq!(calls.len(), 3, "asked (unanswered), asked, allowed");
    for asked in &calls[..2] {
        assert_eq!(asked["request_state"], Value::Null);
        assert_eq!(asked["choice"], Value::Null);
    }
    assert!(calls[2]["request_state"].is_string(), "{:?}", calls[2]);
    assert_eq!(calls[2]["choice"], "ALLOW_ONCE");
    let seed = standin.seed("rig").unwrap();
    let new: Vec<_> = seed
        .drafts
        .iter()
        .filter(|d| !Seed::sample().drafts.contains(d))
        .collect();
    assert_eq!(new.len(), 1);
    assert_eq!(new[0].thread_id, "thread-t1");
    let listed = gmail.call_tool("list_drafts", None, &allow).await.unwrap();
    let listed: Value = serde_json::from_str(&listed.content[0].as_text().unwrap().text).unwrap();
    assert!(
        listed["drafts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["id"] == new[0].id.as_str())
    );
}

/// Follows the consent address as a person who presses Allow: the stand-in's sign-in page
/// answers at once with the redirect to the app's own loopback address.
#[derive(Debug)]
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

const READONLY: &str = "https://www.googleapis.com/auth/gmail.readonly";
const COMPOSE: &str = "https://www.googleapis.com/auth/gmail.compose";

/// The shipped Google preset with its five addresses moved to the stand-in, under the id
/// `standingoogle` (a presets folder may not replace `google`).
fn rehomed(standin: &StandIn, name: &str) -> Connector {
    rehomed_registry(standin, name)
        .get("standingoogle")
        .unwrap()
        .clone()
}

/// The registry holding [`rehomed`]'s connector, for checks that take a registry.
fn rehomed_registry(standin: &StandIn, name: &str) -> Registry {
    let oauth = standin.oauth().unwrap();
    let text = include_str!("../../hyperme-core/presets/google.toml")
        .replace(
            "https://accounts.google.com/o/oauth2/v2/auth",
            &oauth.auth_url(),
        )
        .replace("https://oauth2.googleapis.com/token", &oauth.token_url())
        .replace("https://oauth2.googleapis.com/revoke", &oauth.revoke_url())
        .replace(
            "https://calendarmcp.googleapis.com/mcp/v1self",
            &standin.calendar_url(),
        )
        .replace(
            "https://gmailmcp.googleapis.com/mcp/v1",
            &standin.gmail_url(),
        )
        .replace("\nid = \"google\"\n", "\nid = \"standingoogle\"\n");
    // One folder per run: the file holds this stand-in's ports, so a second run of the same
    // test binary must never read it.
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("standin")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("standingoogle.toml"), text).unwrap();
    cs::registry(Some(&dir), &Connectors::default()).unwrap()
}

/// #990 AC-1, AC-2, AC-3: a sign-in with Drafts on, through the stand-in's OAuth end points.
/// With `grant_only` read-only (Drafts left unticked on the consent page), the account may read
/// mail but not draft (`may_draft` answers no, so a Draft stops before it reads or sends
/// anything) and its page shows the drafts line; with both scopes granted, it may draft and
/// shows no line.
#[tokio::test]
async fn issue990_a_sign_in_without_compose_reads_drafts_as_off() {
    let standin = standin().await;
    let registry = rehomed_registry(&standin, "drafts-grant");
    let google = registry.get("standingoogle").unwrap().clone();
    let store = MemorySecretStore::default();
    setup::save_client(
        &store,
        "standingoogle",
        &ClientCredentials {
            client_id: "invented-client-id".to_owned(),
            client_secret: Some("invented-client-secret".to_owned()),
        },
    )
    .unwrap();
    let client = setup::oauth_client(&google, &store).unwrap();
    let features =
        core_setup::sign_in_features(&google, &["gmail".to_owned(), "gmail.drafts".to_owned()]);
    for (label, grant_only) in [("readonly", Some(READONLY)), ("all", None)] {
        match grant_only {
            Some(scope) => standin.grant_only(&[scope]),
            None => standin.grant_only(&[READONLY, COMPOSE]),
        }
        let signed = setup::sign_in_account(
            &client,
            &google,
            &AllowingBrowser,
            &store,
            label,
            &features,
            DEFAULT_LISTEN_TIMEOUT,
        )
        .await
        .unwrap();
        let mut connectors = Connectors::default();
        core_setup::add_account(
            &mut connectors,
            "standingoogle",
            label,
            &features,
            Some(&signed.granted),
        )
        .unwrap();
        let account = &connectors.accounts[0];
        let may_draft =
            hyperme_core::mail::draft::may_draft(&registry, &connectors.accounts, &account.id());
        let lines = core_setup::missing(&google, account);
        assert!(core_setup::may_use(&google, account, "gmail"), "{label}");
        if grant_only.is_some() {
            assert!(!may_draft, "{label}");
            assert_eq!(
                lines,
                [(
                    "gmail.drafts".to_owned(),
                    "Sign in again to let Hyper save drafts".to_owned()
                )]
            );
        } else {
            assert!(may_draft, "{label}");
            assert!(lines.is_empty(), "{lines:?}");
        }
    }
}

/// AC-10: the app's own sign-in, through the stand-in's OAuth end points, asks for
/// `gmail.readonly` and `gmail.compose`; by default both are granted and saved as
/// `granted_scopes`; with `grant_only` read-only, only that scope is saved. The record holds the
/// sign-in's requests by path, never a code or a token. (Whether Drafts then read as off is the
/// app's rule, not the stand-in's: `issue990_a_sign_in_without_compose_reads_drafts_as_off`.)
#[tokio::test]
async fn a_sign_in_grants_what_the_script_says() {
    let standin = standin().await;
    let google = rehomed(&standin, "grants");
    let store = MemorySecretStore::default();
    setup::save_client(
        &store,
        "standingoogle",
        &ClientCredentials {
            client_id: "invented-client-id".to_owned(),
            client_secret: Some("invented-client-secret".to_owned()),
        },
    )
    .unwrap();
    let client = setup::oauth_client(&google, &store).unwrap();
    let features =
        core_setup::sign_in_features(&google, &["gmail".to_owned(), "gmail.drafts".to_owned()]);
    for (label, grant_only) in [("all", None), ("readonly", Some(READONLY))] {
        if let Some(scope) = grant_only {
            standin.grant_only(&[scope]);
        }
        let signed = setup::sign_in_account(
            &client,
            &google,
            &AllowingBrowser,
            &store,
            label,
            &features,
            DEFAULT_LISTEN_TIMEOUT,
        )
        .await
        .unwrap();
        let consent = standin.oauth().unwrap().authorize_queries().pop().unwrap();
        let asked: Vec<&str> = consent["scope"].split(' ').collect();
        assert!(
            asked.contains(&READONLY) && asked.contains(&COMPOSE),
            "{asked:?}"
        );
        let mut connectors = Connectors::default();
        core_setup::add_account(
            &mut connectors,
            "standingoogle",
            label,
            &features,
            Some(&signed.granted),
        )
        .unwrap();
        let account = &connectors.accounts[0];
        let saved = account.granted_scopes.clone().unwrap();
        match grant_only {
            None => {
                assert!(saved.contains(&READONLY.to_owned()) && saved.contains(&COMPOSE.to_owned()))
            }
            Some(scope) => assert_eq!(saved, [scope]),
        }
    }

    let paths: Vec<String> = standin
        .record()
        .iter()
        .filter_map(|l| l["path"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(paths, ["/authorize", "/token", "/authorize", "/token"]);
    let text = serde_json::to_string(&standin.record()).unwrap();
    for secret in ["code", "fake-access", "fake-refresh", "invented-client"] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
}
