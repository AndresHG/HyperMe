//! Spec 92 slice 11: GitHub mirrors. Open issues assigned to the account become tasks; an issue
//! closed at GitHub resolves its task and what it blocks (R-12, AC-6); ticking a mirrored issue
//! done offers to close it at GitHub, behind ↵ (owner's decision D-5 of 29 November 2026).
//! The tool is a fake with synthetic issues; no network.

#[path = "common/tasks.rs"]
mod tasks_store;

use std::path::Path;
use std::sync::Mutex;

use hyperme_core::config::{Config, Connectors};
use hyperme_core::connector_settings as cs;
use hyperme_core::registry::{Pull, Registry};
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{self, SyncError, ToolCaller};
use hyperme_core::tasks::{NewTask, Source, Status, Task, TaskStore};
use serde_json::{Value, json};
use tasks_store::MemoryTaskStore;
use time::{Date, Month, Time, UtcDateTime, UtcOffset};

struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

fn now() -> UtcDateTime {
    UtcDateTime::new(
        Date::from_calendar_date(2026, Month::November, 29).unwrap(),
        Time::from_hms(9, 0, 0).unwrap(),
    )
}

/// Answers the search with the issues it holds, in the live answer's shape (29 November 2026):
/// `{total_count, incomplete_results, items: [{number, title, state, html_url}]}`.
#[derive(Default)]
struct FakeIssues {
    items: Mutex<Vec<Value>>,
    total: Mutex<Option<usize>>,
    calls: Mutex<Vec<(String, Value)>>,
    /// Answers with an object that has no list, as a changed or broken answer would.
    broken: Mutex<bool>,
}

impl FakeIssues {
    fn set(&self, items: Vec<Value>) {
        *self.items.lock().unwrap() = items;
    }
}

impl ToolCaller for FakeIssues {
    async fn call(&self, _server: &str, tool: &str, args: Value) -> Result<Value, SyncError> {
        self.calls
            .lock()
            .unwrap()
            .push((tool.to_owned(), args.clone()));
        if *self.broken.lock().unwrap() {
            return Ok(json!({ "message": "something changed" }));
        }
        let items = self.items.lock().unwrap().clone();
        let total = self.total.lock().unwrap().unwrap_or(items.len());
        // GitHub pages its search: `perPage` items (30 when not said) of page `page`.
        let per = args["perPage"].as_u64().unwrap_or(30) as usize;
        let page = args["page"].as_u64().unwrap_or(1) as usize;
        let shown: Vec<Value> = items.into_iter().skip((page - 1) * per).take(per).collect();
        Ok(json!({ "total_count": total, "incomplete_results": false, "items": shown }))
    }
}

fn issue(repo: &str, number: u64, title: &str) -> Value {
    json!({
        "number": number,
        "title": title,
        "state": "open",
        "html_url": format!("https://github.com/{repo}/issues/{number}"),
    })
}

fn connectors() -> Connectors {
    Config::parse(
        &format!(
            "{}\n[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n",
            include_str!("../src/config/default-config.toml")
        ),
        Path::new("config.toml"),
    )
    .unwrap()
    .connectors
}

fn registry() -> Registry {
    cs::registry(None, &connectors()).unwrap()
}

fn pull() -> Pull {
    registry().get("github").unwrap().pulls[0].clone()
}

async fn mirrors(store: &MemoryTaskStore) -> Vec<Task> {
    store
        .open()
        .await
        .unwrap()
        .into_iter()
        .filter(|t| matches!(t.source, Source::Mirror { .. }))
        .collect()
}

/// D-6: the GitHub preset pulls the open issues assigned to the account, with a read tool,
/// into tasks.
#[test]
fn the_preset_pulls_open_issues_assigned_to_me() {
    let pull = pull();
    assert_eq!(pull.tool, "search_issues");
    assert_eq!(pull.into, "issues");
    assert!(pull.mirror);
    let query = &pull.args["query"];
    for part in ["is:open", "is:issue", "assignee:@me"] {
        assert!(query.contains(part), "{query}");
    }
    let jobs = sync::sync_jobs(&registry(), &connectors());
    let job = jobs
        .iter()
        .find(|j| j.name == "sync:github-issues")
        .unwrap();
    assert_eq!(job.allowlist, ["search_issues"]);
}

/// Slice 11: each open issue becomes one task with a link back, and a second sync adds no
/// duplicate.
#[tokio::test]
async fn open_issues_become_tasks_once() {
    let fake = FakeIssues::default();
    fake.set(vec![
        issue("AndresHG/HyperMe", 350, "Crash on wake"),
        issue("acme/app", 7, "Dark mode"),
    ]);
    let store = MemoryTaskStore::default();
    let report = sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    assert_eq!(report.issues, 2);
    sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    let tasks = mirrors(&store).await;
    assert_eq!(tasks.len(), 2);
    let crash = tasks.iter().find(|t| t.title == "Crash on wake").unwrap();
    assert_eq!(crash.notes.as_deref(), Some("AndresHG/HyperMe#350"));
    let Source::Mirror {
        account,
        reference,
        url,
        ..
    } = &crash.source
    else {
        panic!("{:?}", crash.source);
    };
    assert_eq!(account.as_deref(), Some("github:work"));
    assert_eq!(reference, "https://github.com/AndresHG/HyperMe/issues/350");
    assert_eq!(url.as_deref(), Some(reference.as_str()));
}

/// R-12, AC-6: an issue no longer open at GitHub resolves its task, so a local task it blocked
/// is no longer waiting.
#[tokio::test]
async fn an_issue_closed_at_github_resolves_its_task_and_what_it_blocks() {
    let fake = FakeIssues::default();
    fake.set(vec![
        issue("AndresHG/HyperMe", 350, "Crash on wake"),
        issue("acme/app", 7, "Dark mode"),
    ]);
    let store = MemoryTaskStore::default();
    sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    let crash = mirrors(&store)
        .await
        .into_iter()
        .find(|t| t.title == "Crash on wake")
        .unwrap();
    let release = store
        .add(NewTask {
            title: "Ship 0.2".to_owned(),
            notes: None,
            day: None,
            due: None,
            source: Source::HyperMe,
            blocked_by: vec![crash.id],
            created_at: 0,
            arrived_day: now().date(),
            check_date: false,
        })
        .await
        .unwrap();

    fake.set(vec![issue("acme/app", 7, "Dark mode")]);
    let report = sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    assert_eq!(report.closed, 1);
    let open = store.open().await.unwrap();
    assert!(!open.iter().any(|t| t.id == crash.id));
    assert!(open.iter().any(|t| t.title == "Dark mode"));
    let ship = open.iter().find(|t| t.id == release).unwrap();
    let crash_now = store
        .snapshot(now().date(), 0)
        .await
        .unwrap()
        .into_iter()
        .find(|t| t.id == crash.id)
        .unwrap();
    assert_eq!(crash_now.status, Status::Done);
    assert!(ship.blocked_by.contains(&crash.id));
}

/// R-12: a partial answer (more issues than one page) closes nothing it did not see.
#[tokio::test]
async fn a_partial_answer_closes_nothing() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("a/b", 1, "One"), issue("a/b", 2, "Two")]);
    let store = MemoryTaskStore::default();
    sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    fake.set(vec![issue("a/b", 2, "Two")]);
    *fake.total.lock().unwrap() = Some(40);
    let report = sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    assert_eq!(report.closed, 0);
    assert_eq!(mirrors(&store).await.len(), 2);
}

/// Another account's mirrors are never closed by this account's sync.
#[tokio::test]
async fn another_accounts_mirrors_are_left_alone() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("a/b", 1, "Home issue")]);
    let store = MemoryTaskStore::default();
    sync::pull_issues(&fake, &store, "github:home", &pull(), now(), &Utc)
        .await
        .unwrap();
    fake.set(vec![]);
    sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    assert_eq!(mirrors(&store).await.len(), 1);
}

/// D-5: a mirrored GitHub issue ticked done offers to close it at GitHub with one write; a
/// HyperMe task or an item from another source offers nothing.
#[tokio::test]
async fn ticking_a_github_task_done_offers_to_close_it() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("AndresHG/HyperMe", 350, "Crash on wake")]);
    let store = MemoryTaskStore::default();
    sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    let task = mirrors(&store).await.remove(0);
    let offer = sync::close_offer(&task, &registry(), &connectors()).unwrap();
    assert_eq!(offer.question, "Close AndresHG/HyperMe#350 in GitHub too?");
    assert_eq!(offer.account, "github:work");
    assert_eq!(offer.server, "issues");
    assert_eq!(offer.tool, "issue_write");
    assert_eq!(
        offer.arguments,
        json!({
            "method": "update",
            "owner": "AndresHG",
            "repo": "HyperMe",
            "issue_number": 350,
            "state": "closed",
            "state_reason": "completed",
        })
    );

    let mut local = task.clone();
    local.source = Source::HyperMe;
    assert!(sync::close_offer(&local, &registry(), &connectors()).is_none());
    let mut mail = task.clone();
    mail.source = Source::Mirror {
        name: "gmail".to_owned(),
        account: Some("google:work".to_owned()),
        reference: "t1".to_owned(),
        url: None,
    };
    assert!(sync::close_offer(&mail, &registry(), &connectors()).is_none());
}

/// Review of PR 346: more open issues than one page are all mirrored, page by page, so an issue
/// closed among them still resolves its task.
#[tokio::test]
async fn more_issues_than_one_page_are_all_seen() {
    let fake = FakeIssues::default();
    let many: Vec<Value> = (1..=150)
        .map(|n| issue("a/b", n, &format!("Issue {n}")))
        .collect();
    fake.set(many.clone());
    let store = MemoryTaskStore::default();
    let report = sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    assert_eq!(report.issues, 150);
    assert_eq!(fake.calls.lock().unwrap().len(), 2, "two pages of 100");

    fake.set(many[1..].to_vec());
    let report = sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    assert_eq!(report.closed, 1);
    assert_eq!(mirrors(&store).await.len(), 149);
}

/// Review of PR 346: an answer without its list or count closes nothing.
#[tokio::test]
async fn an_answer_without_its_list_closes_nothing() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("a/b", 1, "One")]);
    let store = MemoryTaskStore::default();
    sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap();
    *fake.broken.lock().unwrap() = true;
    let report = sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc).await;
    assert!(report.is_err() || report.unwrap().closed == 0);
    assert_eq!(mirrors(&store).await.len(), 1);
}
