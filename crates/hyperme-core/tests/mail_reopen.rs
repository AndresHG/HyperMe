//! Issue #621: a mirrored to-do whose source has something newer than its close comes back,
//! as new in Today; one closed with nothing newer at the source stays closed. The mail tool is
//! a fake with synthetic threads; no network. Tests cite the AC-n of issue #621.

#[path = "common/tasks.rs"]
mod tasks_store;

use std::sync::Mutex;

use hyperme_core::brief;
use hyperme_core::config::Connectors;
use hyperme_core::connector_settings as cs;
use hyperme_core::registry::Pull;
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{self, MemoryMail, SyncError, ToolCaller};
use hyperme_core::tasks::{Finish, Status, Task, TaskStore};
use serde_json::{Value, json};
use tasks_store::MemoryTaskStore;
use time::{Duration, Month, Time, UtcDateTime, UtcOffset};

struct Plus1;

impl Zone for Plus1 {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

/// Friday 27 November 2026, 09:00 local.
fn start() -> UtcDateTime {
    UtcDateTime::new(
        time::Date::from_calendar_date(2026, Month::November, 27).unwrap(),
        Time::from_hms(8, 0, 0).unwrap(),
    )
}

fn ms(at: UtcDateTime) -> i64 {
    (at - UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64
}

#[derive(Default)]
struct Gmail {
    threads: Mutex<Vec<Value>>,
}

impl ToolCaller for Gmail {
    async fn call(&self, _: &str, tool: &str, _: Value) -> Result<Value, SyncError> {
        match tool {
            "search_threads" => Ok(json!({ "threads": self.threads.lock().unwrap().clone() })),
            other => Err(format!("{other}: not in this fake").into()),
        }
    }
}

/// One inbox thread whose last message arrived at `last`, written by him when `mine`.
fn thread(last: UtcDateTime, mine: bool) -> Value {
    let labels = if mine {
        json!(["INBOX", "SENT"])
    } else {
        json!(["INBOX"])
    };
    json!({ "id": "t1", "messages": [
        { "subject": "Lunch on Friday", "sender": "Synthetic Sender <sender@example.test>",
          "snippet": "a question", "internalDate": ms(last).to_string(), "labelIds": labels },
    ]})
}

fn mail_pull() -> Pull {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    registry
        .get("google")
        .unwrap()
        .pulls
        .iter()
        .find(|p| p.into == "mail")
        .unwrap()
        .clone()
}

async fn sync_at(gmail: &Gmail, tasks: &MemoryTaskStore, store: &MemoryMail, at: UtcDateTime) {
    sync::pull_mail(gmail, store, tasks, "google:work", &mail_pull(), at, &Plus1)
        .await
        .unwrap();
}

async fn reply_task(tasks: &MemoryTaskStore) -> Task {
    let all = tasks.snapshot(start().date(), 0, 0).await.unwrap();
    assert_eq!(all.len(), 1, "one Reply task: {all:?}");
    all.into_iter().next().unwrap()
}

/// AC-1: he replied in Gmail, so the sync closed the Reply task; the other person writes again,
/// and the next sync opens it again, as new in Today: it arrived at that sync, today.
#[tokio::test]
async fn a_thread_that_waits_again_after_his_reply_reopens_as_new() {
    let (gmail, tasks, store) = (
        Gmail::default(),
        MemoryTaskStore::default(),
        MemoryMail::default(),
    );
    *gmail.threads.lock().unwrap() = vec![thread(start() - Duration::hours(1), false)];
    sync_at(&gmail, &tasks, &store, start()).await;
    *gmail.threads.lock().unwrap() = vec![thread(start() + Duration::minutes(10), true)];
    sync_at(&gmail, &tasks, &store, start() + Duration::minutes(30)).await;
    assert_eq!(reply_task(&tasks).await.status, Status::Done);

    let later = start() + Duration::minutes(60);
    *gmail.threads.lock().unwrap() = vec![thread(start() + Duration::minutes(45), false)];
    sync_at(&gmail, &tasks, &store, later).await;
    let task = reply_task(&tasks).await;
    assert_eq!(task.status, Status::Open);
    assert_eq!(task.finished_at, None);
    assert_eq!(task.created_at, ms(later), "arrives at this sync");
    assert_eq!(task.arrived_day, start().date());
    // Today counts it as new even after he looked at Today before it closed: the mark lights.
    let now = brief::Now {
        today: start().date(),
        day_began_ms: ms(start()),
        now_ms: ms(start()),
        rules: Default::default(),
        morning_shown_ms: None,
        today_seen_ms: Some(ms(start() + Duration::minutes(40))),
    };
    let view = brief::today(&[task], &now);
    assert!(view.lines.iter().any(|l| l.new), "{view:?}");
}

/// AC-2: he closed the Reply task in HyperMe while the thread still waited; with nothing newer
/// in the thread it stays closed at every sync. A new message later brings it back (AC-1).
#[tokio::test]
async fn a_task_he_closed_stays_closed_until_a_newer_message() {
    let (gmail, tasks, store) = (
        Gmail::default(),
        MemoryTaskStore::default(),
        MemoryMail::default(),
    );
    *gmail.threads.lock().unwrap() = vec![thread(start() - Duration::hours(1), false)];
    sync_at(&gmail, &tasks, &store, start()).await;
    let id = reply_task(&tasks).await.id;
    tasks
        .finish(id, Finish::Dropped, ms(start() + Duration::minutes(5)))
        .await
        .unwrap();
    for minutes in [30, 60, 90] {
        sync_at(&gmail, &tasks, &store, start() + Duration::minutes(minutes)).await;
        assert_eq!(
            reply_task(&tasks).await.status,
            Status::Dropped,
            "at +{minutes} min"
        );
    }

    *gmail.threads.lock().unwrap() = vec![thread(start() + Duration::minutes(100), false)];
    sync_at(&gmail, &tasks, &store, start() + Duration::minutes(120)).await;
    assert_eq!(reply_task(&tasks).await.status, Status::Open);
}

/// Critic of #621: a last message with no date HyperMe can read, or one dated in the future,
/// never reopens a task he closed; otherwise it would come back at every sync.
#[tokio::test]
async fn a_message_without_a_usable_date_never_reopens() {
    let (gmail, tasks, store) = (
        Gmail::default(),
        MemoryTaskStore::default(),
        MemoryMail::default(),
    );
    *gmail.threads.lock().unwrap() = vec![thread(start() - Duration::hours(1), false)];
    sync_at(&gmail, &tasks, &store, start()).await;
    let id = reply_task(&tasks).await.id;
    tasks
        .finish(id, Finish::Done, ms(start() + Duration::minutes(5)))
        .await
        .unwrap();

    let mut undated = thread(start(), false);
    undated["messages"][0]
        .as_object_mut()
        .unwrap()
        .remove("internalDate");
    let future = thread(start() + Duration::days(2), false);
    for (n, item) in [undated, future].into_iter().enumerate() {
        *gmail.threads.lock().unwrap() = vec![item];
        sync_at(
            &gmail,
            &tasks,
            &store,
            start() + Duration::minutes(30 * (n as i64 + 1)),
        )
        .await;
        assert_eq!(reply_task(&tasks).await.status, Status::Done, "case {n}");
    }
}

/// Critic of #621: a draft he started in Gmail is the thread's newest message, but not
/// someone writing again: it never reopens the task.
#[tokio::test]
async fn his_draft_does_not_reopen() {
    let (gmail, tasks, store) = (
        Gmail::default(),
        MemoryTaskStore::default(),
        MemoryMail::default(),
    );
    *gmail.threads.lock().unwrap() = vec![thread(start() - Duration::hours(1), false)];
    sync_at(&gmail, &tasks, &store, start()).await;
    let id = reply_task(&tasks).await.id;
    tasks
        .finish(id, Finish::Done, ms(start() + Duration::minutes(5)))
        .await
        .unwrap();

    let mut draft = thread(start() + Duration::minutes(20), false);
    draft["messages"][0]["labelIds"] = json!(["DRAFT"]);
    *gmail.threads.lock().unwrap() = vec![draft];
    sync_at(&gmail, &tasks, &store, start() + Duration::minutes(30)).await;
    assert_eq!(reply_task(&tasks).await.status, Status::Done);
}
