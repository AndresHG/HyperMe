//! Issue #615: Google refuses a whole `list_events` range when one event in it is withheld by
//! data protection. The range fetch and the sync then ask day by day, keep the days that
//! answer, and list the refused ones. The tool is a fake with invented events; no network.
//! Tests cite the AC-n of issue #615.

#[path = "common/tasks.rs"]
mod tasks_store;

use std::sync::Mutex;

use hyperme_core::config::Connectors;
use hyperme_core::connector_settings as cs;
use hyperme_core::registry::Pull;
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{self, EventStore, MemoryEvents, SyncError, ToolCaller};
use hyperme_core::tasks::{Status, TaskStore};
use serde_json::{Value, json};
use tasks_store::MemoryTaskStore;
use time::format_description::well_known::Rfc3339;
use time::{Date, Month, OffsetDateTime, Time, UtcDateTime, UtcOffset};

/// UTC+1 all year, enough for December.
struct Plus1;

impl Zone for Plus1 {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

/// Answers `list_events` with the events that overlap the asked range, and refuses as withheld
/// any range that reaches a day in `withheld` (what Google does for a protected event). A day
/// in `broken` fails like any other server error.
#[derive(Default)]
struct Calendar {
    events: Vec<Value>,
    withheld: Vec<Date>,
    broken: Vec<Date>,
    calls: Mutex<Vec<(String, String)>>,
}

fn at(text: &str) -> OffsetDateTime {
    OffsetDateTime::parse(text, &Rfc3339).unwrap()
}

/// Whether the local days of `[from, to)` include `day`.
fn reaches(from: OffsetDateTime, to: OffsetDateTime, day: Date) -> bool {
    let start = day.with_time(Time::MIDNIGHT).assume_offset(from.offset());
    start < to && start + time::Duration::DAY > from
}

impl ToolCaller for Calendar {
    async fn call(&self, _: &str, _: &str, args: Value) -> Result<Value, SyncError> {
        let (from, to) = (
            args["startTime"].as_str().unwrap().to_owned(),
            args["endTime"].as_str().unwrap().to_owned(),
        );
        self.calls.lock().unwrap().push((from.clone(), to.clone()));
        let (from, to) = (at(&from), at(&to));
        if self.withheld.iter().any(|d| reaches(from, to, *d)) {
            return Err(SyncError::Withheld);
        }
        if self.broken.iter().any(|d| reaches(from, to, *d)) {
            return Err(SyncError::Failed(
                "list_events answered with an error".into(),
            ));
        }
        let events: Vec<Value> = self
            .events
            .iter()
            .filter(|e| {
                at(e["start"]["dateTime"].as_str().unwrap()) < to
                    && at(e["end"]["dateTime"].as_str().unwrap()) > from
            })
            .cloned()
            .collect();
        Ok(json!({ "events": events }))
    }
}

fn day(d: u8) -> Date {
    Date::from_calendar_date(2026, Month::December, d).unwrap()
}

fn event(id: &str, start: &str, end: &str) -> Value {
    json!({
        "id": id, "summary": "Busy", "status": "confirmed",
        "start": { "dateTime": start }, "end": { "dateTime": end },
    })
}

fn google_pull() -> Pull {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    registry
        .get("google")
        .unwrap()
        .pulls
        .iter()
        .find(|p| p.into == "events")
        .unwrap()
        .clone()
}

/// Monday 7 December 2026, 09:00 local.
fn now() -> UtcDateTime {
    UtcDateTime::new(day(7), Time::from_hms(8, 0, 0).unwrap())
}

/// The week of 30 November to 7 December, with one protected event on Wednesday 2 December.
fn week_calendar() -> Calendar {
    Calendar {
        events: vec![
            event(
                "mon",
                "2026-11-30T09:00:00+01:00",
                "2026-11-30T10:00:00+01:00",
            ),
            // From Thursday evening into Friday morning: on two days' answers, kept once.
            event(
                "night",
                "2026-12-03T22:00:00+01:00",
                "2026-12-04T02:00:00+01:00",
            ),
            event(
                "sun",
                "2026-12-06T18:00:00+01:00",
                "2026-12-06T19:00:00+01:00",
            ),
        ],
        withheld: vec![day(2)],
        ..Calendar::default()
    }
}

async fn fetch_week(calendar: &Calendar) -> Result<sync::RangeEvents, SyncError> {
    let from = Date::from_calendar_date(2026, Month::November, 30).unwrap();
    sync::fetch_range_or_days(
        calendar,
        "google:work",
        &google_pull(),
        from,
        day(7),
        now(),
        &Plus1,
    )
    .await
}

/// AC-3: a range Google answers takes one call, with no per-day calls and no refused day.
#[tokio::test]
async fn an_answered_range_takes_one_call() {
    let calendar = Calendar {
        withheld: Vec::new(),
        ..week_calendar()
    };
    let got = fetch_week(&calendar).await.unwrap();
    assert_eq!(calendar.calls.lock().unwrap().len(), 1);
    assert!(got.withheld.is_empty());
    assert_eq!(got.events.len(), 3);
}

/// AC-2: a range refused as withheld is asked again day by day, each day once: the days that
/// answer give their events, each event once, and the refused day is listed.
#[tokio::test]
async fn a_withheld_range_is_asked_day_by_day() {
    let calendar = week_calendar();
    let got = fetch_week(&calendar).await.unwrap();

    let calls = calendar.calls.lock().unwrap().clone();
    assert_eq!(
        calls.len(),
        1 + 7,
        "the week once, then each day once: {calls:?}"
    );
    assert!(calls[1..].contains(&(
        "2026-12-02T00:00:00+01:00".to_owned(),
        "2026-12-03T00:00:00+01:00".to_owned()
    )));
    assert_eq!(got.withheld, [day(2)]);
    let mut ids: Vec<&str> = got.events.iter().map(|e| e.id.as_str()).collect();
    ids.sort_unstable();
    assert_eq!(ids, ["mon", "night", "sun"]);
}

/// AC-2: any other failure on a day fails the fetch as before, so the view keeps its cached
/// events and says it could not reach Google.
#[tokio::test]
async fn another_failure_on_a_day_fails_the_range() {
    let calendar = Calendar {
        broken: vec![day(4)],
        ..week_calendar()
    };
    let error = fetch_week(&calendar).await.unwrap_err();
    assert!(matches!(error, SyncError::Failed(_)), "{error}");
}

/// AC-4: the sync on a window with a refused day keeps the account's cached events on that day,
/// replaces the other days with Google's answer, does not close the mirrored task of an event
/// on the refused day, lists the day, and counts as done.
#[tokio::test]
async fn the_sync_keeps_the_refused_day_and_updates_the_rest() {
    let mut pull = google_pull();
    pull.mirror = true;
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let at_first = Calendar {
        events: vec![
            event(
                "tue",
                "2026-12-08T09:00:00+01:00",
                "2026-12-08T10:00:00+01:00",
            ),
            event(
                "wed",
                "2026-12-09T09:00:00+01:00",
                "2026-12-09T10:00:00+01:00",
            ),
            event(
                "gone",
                "2026-12-10T09:00:00+01:00",
                "2026-12-10T10:00:00+01:00",
            ),
        ],
        ..Calendar::default()
    };
    sync::pull_events(
        &at_first,
        &store,
        &tasks,
        "google:work",
        &pull,
        now(),
        &Plus1,
    )
    .await
    .unwrap();

    // Later "wed" is protected (Google refuses the 9th) and "gone" was deleted.
    let later = Calendar {
        events: vec![event(
            "tue",
            "2026-12-08T09:00:00+01:00",
            "2026-12-08T10:00:00+01:00",
        )],
        withheld: vec![day(9)],
        ..Calendar::default()
    };
    let report = sync::pull_events(&later, &store, &tasks, "google:work", &pull, now(), &Plus1)
        .await
        .unwrap();
    assert_eq!(report.withheld, [day(9)]);

    let (from, to) = sync::cache_window(now(), &Plus1);
    let mut cached: Vec<String> = store
        .between(Some("google:work"), from, to)
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    cached.sort_unstable();
    assert_eq!(
        cached,
        ["tue", "wed"],
        "the refused day keeps its copy, the deleted one left"
    );

    let all = tasks.snapshot(day(10), 0, 0).await.unwrap();
    let status = |reference: &str| {
        all.iter()
            .find(|t| matches!(&t.source, hyperme_core::tasks::Source::Mirror { reference: r, .. } if r == reference))
            .map(|t| t.status)
            .unwrap()
    };
    assert_ne!(status("wed"), Status::Done, "not closed for being withheld");
    assert_eq!(status("gone"), Status::Done);
}

/// AC-4 (critic of #615): an event that starts on a refused day and runs into a day that
/// answers is cached once, as Google's copy from the day that answered.
#[tokio::test]
async fn an_event_across_a_refused_day_is_kept_once_as_googles_copy() {
    let pull = google_pull();
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let late = |end: &str| event("late", "2026-12-09T23:00:00+01:00", end);
    let first = Calendar {
        events: vec![late("2026-12-10T00:30:00+01:00")],
        ..Calendar::default()
    };
    sync::pull_events(&first, &store, &tasks, "google:work", &pull, now(), &Plus1)
        .await
        .unwrap();
    let moved = Calendar {
        events: vec![late("2026-12-10T01:00:00+01:00")],
        withheld: vec![day(9)],
        ..Calendar::default()
    };
    sync::pull_events(&moved, &store, &tasks, "google:work", &pull, now(), &Plus1)
        .await
        .unwrap();
    let (from, to) = sync::cache_window(now(), &Plus1);
    let cached = store.between(Some("google:work"), from, to).unwrap();
    assert_eq!(cached.len(), 1, "{cached:?}");
    assert_eq!(
        cached[0].end,
        UtcDateTime::new(day(10), Time::from_hms(0, 0, 0).unwrap()),
        "Google's newer end"
    );
}

/// Critic of #615: a sync where every day is refused kept nothing up to date, so it fails and
/// the freshness line says the calendar may be out of date; the cache stays as it was.
#[tokio::test]
async fn a_sync_with_every_day_refused_fails_and_changes_nothing() {
    let pull = google_pull();
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let first = Calendar {
        events: vec![event(
            "tue",
            "2026-12-08T09:00:00+01:00",
            "2026-12-08T10:00:00+01:00",
        )],
        ..Calendar::default()
    };
    sync::pull_events(&first, &store, &tasks, "google:work", &pull, now(), &Plus1)
        .await
        .unwrap();
    let refused = Calendar {
        withheld: (6..=15).map(day).collect(),
        ..Calendar::default()
    };
    let error = sync::pull_events(
        &refused,
        &store,
        &tasks,
        "google:work",
        &pull,
        now(),
        &Plus1,
    )
    .await
    .unwrap_err();
    assert_eq!(error, SyncError::Withheld);
    let (from, to) = sync::cache_window(now(), &Plus1);
    assert_eq!(
        store.between(Some("google:work"), from, to).unwrap().len(),
        1
    );
}

/// Critic of #615: a one-day range refused whole is that day refused; it is not asked again.
#[tokio::test]
async fn a_refused_day_view_is_not_asked_twice() {
    let calendar = week_calendar();
    let got = sync::fetch_range_or_days(
        &calendar,
        "google:work",
        &google_pull(),
        day(2),
        day(3),
        now(),
        &Plus1,
    )
    .await
    .unwrap();
    assert_eq!(calendar.calls.lock().unwrap().len(), 1);
    assert_eq!(got.withheld, [day(2)]);
    assert!(got.events.is_empty());
}
