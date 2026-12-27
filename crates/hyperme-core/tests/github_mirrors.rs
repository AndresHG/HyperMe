//! Spec 92 slice 11: GitHub mirrors. Open issues assigned to the account become tasks; an issue
//! confirmed closed at GitHub resolves its task and what it blocks (R-12, AC-6); ticking a
//! mirrored issue done offers to close it at GitHub, behind ↵ (owner's decision D-5 of
//! 29 November 2026). The costly mistake is marking a task done that isn't, so an issue missing
//! from the list is read once before its task changes (coordinator's review of PR 346).
//! The tool is a fake with synthetic issues; no network.

#[path = "common/tasks.rs"]
mod tasks_store;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use hyperme_core::config::{Config, Connectors};
use hyperme_core::connector_settings as cs;
use hyperme_core::registry::{Pull, Registry};
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{self, SyncError, ToolCaller};
use hyperme_core::tasks::{Finish, NewTask, Source, Status, Task, TaskStore};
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

fn ms(at: UtcDateTime) -> i64 {
    (at - UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64
}

/// How `issue_read` answers for one issue.
#[derive(Clone)]
enum Read {
    Closed,
    /// Open, assigned to these logins.
    Open(Vec<&'static str>),
    /// The lookup fails (a 404 for a deleted issue or lost access, or a network error).
    Fails,
}

/// Answers the search with the issues it holds, in the live answer's shape (29 November 2026),
/// paged as GitHub pages it, and `issue_read` from a table by issue number.
#[derive(Default)]
struct FakeIssues {
    items: Mutex<Vec<Value>>,
    total: Mutex<Option<usize>>,
    calls: Mutex<Vec<(String, Value)>>,
    /// Answers the search with an object that has no list, as a changed answer would.
    broken: Mutex<bool>,
    /// The search fails from this page on.
    fail_from_page: Mutex<Option<u64>>,
    reads: Mutex<HashMap<u64, Read>>,
}

impl FakeIssues {
    fn set(&self, items: Vec<Value>) {
        *self.items.lock().unwrap() = items;
    }

    fn read(&self, number: u64, read: Read) {
        self.reads.lock().unwrap().insert(number, read);
    }

    fn calls_of(&self, tool: &str) -> usize {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(t, _)| t == tool)
            .count()
    }
}

impl ToolCaller for FakeIssues {
    async fn call(&self, _server: &str, tool: &str, args: Value) -> Result<Value, SyncError> {
        self.calls
            .lock()
            .unwrap()
            .push((tool.to_owned(), args.clone()));
        if tool == "issue_read" {
            assert_eq!(args["method"], "get");
            let number = args["issue_number"].as_u64().unwrap();
            return match self.reads.lock().unwrap().get(&number).cloned() {
                Some(Read::Closed) => Ok(json!({"state": "closed", "assignees": []})),
                // As the live server answers (29 November 2026): logins as plain strings.
                Some(Read::Open(logins)) => Ok(json!({"state": "open", "assignees": logins})),
                Some(Read::Fails) | None => Err("issue_read answered with an error".into()),
            };
        }
        if *self.broken.lock().unwrap() {
            return Ok(json!({ "message": "something changed" }));
        }
        let page = args["page"].as_u64().unwrap_or(1);
        if self
            .fail_from_page
            .lock()
            .unwrap()
            .is_some_and(|from| page >= from)
        {
            return Err("search_issues answered with an error".into());
        }
        let items = self.items.lock().unwrap().clone();
        let total = self.total.lock().unwrap().unwrap_or(items.len());
        let per = args["perPage"].as_u64().unwrap_or(30) as usize;
        let shown: Vec<Value> = items
            .into_iter()
            .skip((page as usize - 1) * per)
            .take(per)
            .collect();
        Ok(json!({ "total_count": total, "incomplete_results": false, "items": shown }))
    }
}

/// An open issue assigned to `me`, in the live answer's shape (4 December 2026, PR 473's check):
/// no `id`, no `node_id`; keyed by its link (#475).
fn issue(repo: &str, number: u64, title: &str) -> Value {
    json!({
        "number": number,
        "title": title,
        "state": "open",
        "body": "Invented body.",
        "html_url": format!("https://github.com/{repo}/issues/{number}"),
        "repository_url": format!("https://api.github.com/repos/{repo}"),
        "created_at": "2026-11-28T08:00:00Z",
        "updated_at": "2026-11-29T08:00:00Z",
        "user": {"login": "someone"},
        "assignee": {"login": "me"},
        "assignees": [{"login": "me"}],
        "author_association": "OWNER",
        "comments": 0,
        "field_values": [],
        "locked": false,
        "milestone": null,
        "reactions": {"total_count": 0},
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

async fn sync_now(fake: &FakeIssues, store: &MemoryTaskStore) -> sync::IssueReport {
    sync::pull_issues(fake, store, "github:work", &pull(), now(), &Utc)
        .await
        .unwrap()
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

async fn status_of(store: &MemoryTaskStore, title: &str) -> Status {
    let id = store
        .open()
        .await
        .unwrap()
        .into_iter()
        .chain(store.snapshot(now().date(), 0, 0).await.unwrap())
        .find(|t| t.title == title)
        .map(|t| t.id);
    match id {
        Some(id) => store.task(id).await.unwrap().unwrap().status,
        None => panic!("no task {title}"),
    }
}

/// D-6: the preset pulls the open issues assigned to the account and may read one issue; both
/// are read tools in the job's allowlist.
#[test]
fn the_preset_pulls_open_issues_assigned_to_me() {
    let pull = pull();
    assert_eq!(pull.tool, "search_issues");
    assert_eq!(pull.into, "issues");
    assert_eq!(pull.check_tool.as_deref(), Some("issue_read"));
    assert!(pull.mirror);
    let query = pull.args["query"].as_str().unwrap();
    for part in ["is:open", "is:issue", "assignee:@me"] {
        assert!(query.contains(part), "{query}");
    }
    let jobs = sync::sync_jobs(&registry(), &connectors());
    let job = jobs
        .iter()
        .find(|j| j.name == "sync:github-issues")
        .unwrap();
    assert_eq!(job.allowlist, ["search_issues", "issue_read"]);
}

/// Slice 11: each open issue becomes one task keyed by GitHub's issue id, with its link and
/// `owner/repo#n`; a second sync adds no duplicate.
#[tokio::test]
async fn open_issues_become_tasks_once() {
    let fake = FakeIssues::default();
    fake.set(vec![
        issue("AndresHG/HyperMe", 350, "Crash on wake"),
        issue("acme/app", 7, "Dark mode"),
    ]);
    let store = MemoryTaskStore::default();
    assert_eq!(sync_now(&fake, &store).await.issues, 2);
    sync_now(&fake, &store).await;
    let tasks = mirrors(&store).await;
    assert_eq!(tasks.len(), 2);
    let crash = tasks.iter().find(|t| t.title == "Crash on wake").unwrap();
    assert_eq!(crash.notes.as_deref(), Some("AndresHG/HyperMe#350"));
    let Source::Mirror {
        account,
        reference,
        url,
        untrusted,
        ..
    } = &crash.source
    else {
        panic!("{:?}", crash.source);
    };
    assert_eq!(account.as_deref(), Some("github:work"));
    // #389: the GitHub preset marks its mirrors, so Chat wraps their titles as data.
    assert!(pull().untrusted);
    assert!(*untrusted);
    // #475: keyed by the link, since `search_issues` items carry no `id` any more.
    assert_eq!(reference, "https://github.com/AndresHG/HyperMe/issues/350");
    assert_eq!(
        url.as_deref(),
        Some("https://github.com/AndresHG/HyperMe/issues/350")
    );
}

/// Review of PR 346 (4), changed by #475: `search_issues` no longer sends the issue id, so a
/// mirror is keyed by its link, and a renamed or moved repository brings a second task. The
/// cost the review guarded against still never happens: the old task is not closed or dropped.
#[tokio::test]
async fn a_moved_repository_never_closes_the_old_task() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("acme/app", 7, "Dark mode")]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    fake.set(vec![issue("acme/mobile-app", 7, "Dark mode")]);
    let report = sync_now(&fake, &store).await;
    assert_eq!(report.closed + report.dropped, 0);
    let tasks = mirrors(&store).await;
    let notes: Vec<_> = tasks.iter().filter_map(|t| t.notes.as_deref()).collect();
    assert_eq!(notes, ["acme/app#7", "acme/mobile-app#7"]);
}

/// R-12, AC-6: an issue missing from the list and read as closed resolves its task, so a local
/// task it blocked is no longer waiting.
#[tokio::test]
async fn an_issue_closed_at_github_resolves_its_task_and_what_it_blocks() {
    let fake = FakeIssues::default();
    fake.set(vec![
        issue("AndresHG/HyperMe", 350, "Crash on wake"),
        issue("acme/app", 7, "Dark mode"),
    ]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    let crash = mirrors(&store)
        .await
        .into_iter()
        .find(|t| t.title == "Crash on wake")
        .unwrap();
    store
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
    fake.read(350, Read::Closed);
    let report = sync_now(&fake, &store).await;
    assert_eq!(report.closed, 1);
    assert_eq!(
        fake.calls_of("issue_read"),
        1,
        "only the missing issue is read"
    );
    assert_eq!(status_of(&store, "Crash on wake").await, Status::Done);
    assert_eq!(status_of(&store, "Dark mode").await, Status::Open);
    let ship = store
        .open()
        .await
        .unwrap()
        .into_iter()
        .find(|t| t.title == "Ship 0.2")
        .unwrap();
    assert!(ship.blocked_by.contains(&crash.id));
}

/// Review of PR 346 (2): an issue still open but no longer assigned to the account is dropped,
/// not done; one still assigned (the search lagging) and one whose lookup fails are left alone.
#[tokio::test]
async fn a_missing_issue_is_read_before_its_task_changes() {
    let fake = FakeIssues::default();
    fake.set(vec![
        issue("a/b", 1, "Unassigned"),
        issue("a/b", 2, "Lagging"),
        issue("a/b", 3, "Deleted or out of reach"),
        issue("a/b", 4, "Still listed"),
    ]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    fake.set(vec![issue("a/b", 4, "Still listed")]);
    fake.read(1, Read::Open(vec!["someone-else"]));
    fake.read(2, Read::Open(vec!["me", "someone-else"]));
    fake.read(3, Read::Fails);
    let report = sync_now(&fake, &store).await;
    assert_eq!((report.closed, report.dropped, report.unchecked), (0, 1, 2));
    assert_eq!(status_of(&store, "Unassigned").await, Status::Dropped);
    assert_eq!(status_of(&store, "Lagging").await, Status::Open);
    assert_eq!(
        status_of(&store, "Deleted or out of reach").await,
        Status::Open
    );
}

/// Review of PR 346 (6): an empty list (`total_count` 0) changes a task only after its issue
/// is read; when every lookup fails, as with a token that lost access, nothing changes.
#[tokio::test]
async fn an_empty_list_changes_nothing_without_a_read() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("a/b", 1, "One"), issue("a/b", 2, "Two")]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    fake.set(vec![]);
    let report = sync_now(&fake, &store).await;
    assert_eq!(report.closed + report.dropped, 0);
    assert_eq!(mirrors(&store).await.len(), 2);
}

/// Review of PR 346 (1): an item without an id or title is skipped and makes the answer
/// incomplete, so its issue's task is never closed for being "missing".
#[tokio::test]
async fn a_skipped_item_keeps_the_answer_incomplete() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("a/b", 1, "One"), issue("a/b", 2, "Two")]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    let mut broken = issue("a/b", 1, "One");
    broken.as_object_mut().unwrap().remove("html_url");
    fake.set(vec![broken, issue("a/b", 2, "Two")]);
    fake.read(1, Read::Closed);
    let report = sync_now(&fake, &store).await;
    assert_eq!(report.skipped, 1);
    assert_eq!(report.closed, 0);
    assert_eq!(fake.calls_of("issue_read"), 0);
    assert_eq!(mirrors(&store).await.len(), 2);
}

/// Review of PR 346 (1): an item repeated across pages counts once, so it cannot hide a missing
/// one from the count.
#[tokio::test]
async fn a_repeated_item_cannot_hide_a_missing_one() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("a/b", 1, "One"), issue("a/b", 2, "Two")]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    // Two items counted, but the answer repeats "Two" and lacks "One".
    fake.set(vec![issue("a/b", 2, "Two"), issue("a/b", 2, "Two")]);
    fake.read(1, Read::Closed);
    let report = sync_now(&fake, &store).await;
    assert_eq!(report.closed, 0);
    assert_eq!(status_of(&store, "One").await, Status::Open);
}

/// R-12: a partial answer (more issues counted than listed) closes nothing.
#[tokio::test]
async fn a_partial_answer_closes_nothing() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("a/b", 1, "One"), issue("a/b", 2, "Two")]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    fake.set(vec![issue("a/b", 2, "Two")]);
    *fake.total.lock().unwrap() = Some(40);
    fake.read(1, Read::Closed);
    assert_eq!(sync_now(&fake, &store).await.closed, 0);
    assert_eq!(mirrors(&store).await.len(), 2);
}

/// R-12: a page that fails midway ends the pull with its error and changes nothing.
#[tokio::test]
async fn a_page_failing_midway_changes_nothing() {
    let fake = FakeIssues::default();
    let many: Vec<Value> = (1..=150)
        .map(|n| issue("a/b", n, &format!("Issue {n}")))
        .collect();
    fake.set(many.clone());
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    fake.set(many[1..].to_vec());
    fake.read(1, Read::Closed);
    *fake.fail_from_page.lock().unwrap() = Some(2);
    let result = sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc).await;
    assert!(result.is_err());
    assert_eq!(mirrors(&store).await.len(), 150);
}

/// R-12: past the 1,000-issue cap the answer is partial and nothing is closed.
#[tokio::test]
async fn past_the_cap_nothing_is_closed() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("a/b", 1, "One")]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    let many: Vec<Value> = (2..=1101)
        .map(|n| issue("a/b", n, &format!("Issue {n}")))
        .collect();
    fake.set(many);
    fake.read(1, Read::Closed);
    let report = sync_now(&fake, &store).await;
    assert_eq!(report.issues, 1000);
    assert_eq!(report.closed, 0);
    assert_eq!(status_of(&store, "One").await, Status::Open);
}

/// Slice 11: more open issues than one page are all mirrored, page by page.
#[tokio::test]
async fn more_issues_than_one_page_are_all_seen() {
    let fake = FakeIssues::default();
    let many: Vec<Value> = (1..=150)
        .map(|n| issue("a/b", n, &format!("Issue {n}")))
        .collect();
    fake.set(many);
    let store = MemoryTaskStore::default();
    assert_eq!(sync_now(&fake, &store).await.issues, 150);
    assert_eq!(fake.calls_of("search_issues"), 2, "two pages of 100");
}

/// R-12: an answer without its list or count closes nothing.
#[tokio::test]
async fn an_answer_without_its_list_closes_nothing() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("a/b", 1, "One")]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    *fake.broken.lock().unwrap() = true;
    fake.read(1, Read::Closed);
    let report = sync::pull_issues(&fake, &store, "github:work", &pull(), now(), &Utc).await;
    assert!(report.is_err() || report.unwrap().closed == 0);
    assert_eq!(mirrors(&store).await.len(), 1);
}

/// Review of PR 346 (3): an issue reopened or assigned again brings its task back, unless the
/// user finished the task in HyperMe after the issue last changed.
#[tokio::test]
async fn an_issue_that_comes_back_reopens_its_task() {
    let fake = FakeIssues::default();
    fake.set(vec![
        issue("a/b", 1, "Back again"),
        issue("a/b", 2, "Done by me"),
    ]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    let tasks = mirrors(&store).await;
    let back = tasks.iter().find(|t| t.title == "Back again").unwrap().id;
    let mine = tasks.iter().find(|t| t.title == "Done by me").unwrap().id;
    // Finished before the issue last changed (08:00), and after it.
    store
        .finish(back, Finish::Done, ms(now()) - 3 * 3_600_000)
        .await
        .unwrap();
    store.finish(mine, Finish::Done, ms(now())).await.unwrap();

    let later = now() + time::Duration::hours(1);
    let report = sync::pull_issues(&fake, &store, "github:work", &pull(), later, &Utc)
        .await
        .unwrap();
    assert_eq!(report.reopened, 1);
    assert_eq!(status_of(&store, "Back again").await, Status::Open);
    assert_eq!(status_of(&store, "Done by me").await, Status::Done);
    // Issue #621, AC-3: it comes back as new in Today, arrived at this sync.
    let back = mirrors(&store)
        .await
        .into_iter()
        .find(|t| t.id == back)
        .unwrap();
    assert_eq!(back.created_at, ms(later));
}

/// Issue #1138: before the close is offered, the issue is read once; one already closed at
/// GitHub (the Yes closed it, then ⌘Z, then the tick again) is known as such, and an open one,
/// or a read that fails, is not, so the offer shows as it did.
#[tokio::test]
async fn an_issue_already_closed_at_github_is_known_before_the_offer() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("AndresHG/HyperMe", 350, "Crash on wake")]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
    let task = mirrors(&store).await.remove(0);
    let closed_at = |read| {
        fake.read(350, read);
        let task = task.clone();
        let fake = &fake;
        async move { sync::issue_is_closed(fake, &task, &pull()).await }
    };
    assert!(closed_at(Read::Closed).await);
    assert!(!closed_at(Read::Open(vec!["me"])).await);
    assert!(!closed_at(Read::Fails).await);
    let mut local = task.clone();
    local.source = Source::HyperMe;
    assert!(!sync::issue_is_closed(&fake, &local, &pull()).await);
    let reads = fake.calls.lock().unwrap().clone();
    assert_eq!(
        reads[reads.len() - 2].1,
        json!({"method": "get", "owner": "AndresHG", "repo": "HyperMe", "issue_number": 350})
    );
}

/// Issue #1138 (mutation run of PR 1170): a mirror whose link names no issue cannot be read, so
/// it is counted as unchecked and no read is made for it.
#[tokio::test]
async fn a_mirror_whose_link_names_no_issue_is_counted_unchecked() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("a/b", 1, "Listed")]);
    let store = MemoryTaskStore::default();
    store
        .add(NewTask {
            title: "Linkless".to_owned(),
            notes: None,
            day: None,
            due: None,
            source: Source::Mirror {
                name: pull().server,
                account: Some("github:work".to_owned()),
                reference: "r1".to_owned(),
                url: None,
                untrusted: false,
            },
            blocked_by: vec![],
            created_at: 0,
            arrived_day: now().date(),
            check_date: false,
        })
        .await
        .unwrap();
    let report = sync_now(&fake, &store).await;
    assert_eq!(report.unchecked, 1);
    assert_eq!(fake.calls_of("issue_read"), 0);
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
    fake.read(1, Read::Closed);
    sync_now(&fake, &store).await;
    assert_eq!(mirrors(&store).await.len(), 1);
    assert_eq!(fake.calls_of("issue_read"), 0);
}

/// D-5: a mirrored GitHub issue ticked done offers to close it at GitHub with one write; a
/// HyperMe task or an item from another source offers nothing.
#[tokio::test]
async fn ticking_a_github_task_done_offers_to_close_it() {
    let fake = FakeIssues::default();
    fake.set(vec![issue("AndresHG/HyperMe", 350, "Crash on wake")]);
    let store = MemoryTaskStore::default();
    sync_now(&fake, &store).await;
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
        untrusted: false,
    };
    assert!(sync::close_offer(&mail, &registry(), &connectors()).is_none());
}
