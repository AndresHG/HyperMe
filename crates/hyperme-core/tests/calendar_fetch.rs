//! Slice A1 of specs/232-calendar: `sync::fetch_range`, the Google preset's `list_events` pull
//! for any range, mapped as the cache's pull maps it, and never written to the cache (R-13,
//! R-14). The tool is a fake with invented events; no network. Tests cite
//! `specs/232-calendar/spec.md`.

#[path = "common/pages.rs"]
mod pages;

use std::sync::Mutex;

use hyperme_core::calendar;
use hyperme_core::config::Connectors;
use hyperme_core::connector_settings as cs;
use hyperme_core::registry::Pull;
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{self, SyncError, ToolCaller};
use pages::PagedCalendar;
use serde_json::{Value, json};
use time::{Date, Month, Time, UtcDateTime, UtcOffset};

/// Madrid: one hour east of UTC in winter, two in summer. In 2026 summer time starts on Sunday
/// 29 March at 01:00 UTC (02:00 becomes 03:00) and ends on Sunday 25 October at 01:00 UTC
/// (03:00 summer time becomes 02:00).
struct Madrid;

impl Zone for Madrid {
    fn offset_at(&self, at: UtcDateTime) -> UtcOffset {
        let starts = UtcDateTime::from_unix_timestamp(1_774_746_000).unwrap();
        let ends = UtcDateTime::from_unix_timestamp(1_792_890_000).unwrap();
        UtcOffset::from_hms(if at >= starts && at < ends { 2 } else { 1 }, 0, 0).unwrap()
    }
}

#[derive(Default)]
struct FakeCalendar {
    answer: Mutex<Value>,
    calls: Mutex<Vec<(String, String, Value)>>,
}

impl ToolCaller for FakeCalendar {
    async fn call(&self, server: &str, tool: &str, args: Value) -> Result<Value, SyncError> {
        self.calls
            .lock()
            .unwrap()
            .push((server.to_owned(), tool.to_owned(), args));
        Ok(self.answer.lock().unwrap().clone())
    }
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

fn date(month: Month, day: u8) -> Date {
    Date::from_calendar_date(2026, month, day).unwrap()
}

fn now() -> UtcDateTime {
    UtcDateTime::new(date(Month::December, 2), Time::from_hms(9, 0, 0).unwrap())
}

/// AC-6, fetch half (R-13, R-14): a week three weeks ahead makes one `list_events` call on the
/// calendar server with that week's local midnights; the answer maps as the cache's pull maps
/// it (timed, all day, no title); items without an id are skipped. Nothing reaches a store:
/// `fetch_range` takes none.
#[tokio::test]
async fn a_range_is_fetched_with_its_own_bounds() {
    let calendar = FakeCalendar::default();
    *calendar.answer.lock().unwrap() = json!({ "events": [
        {
            "id": "f1", "summary": "Team call", "status": "confirmed",
            "start": { "dateTime": "2026-12-22T09:00:00+01:00" },
            "end": { "dateTime": "2026-12-22T09:30:00+01:00" },
            "conferenceUrl": "https://meet.example/f1",
            "organizer": { "email": "host@example.test", "displayName": "Host Person" },
        },
        {
            "id": "f2", "status": "confirmed",
            "start": { "date": "2026-12-24" }, "end": { "date": "2026-12-26" },
            "htmlLink": "https://calendar.example/f2",
        },
        { "summary": "no id, skipped" },
    ]});
    let from = date(Month::December, 21);
    let to = date(Month::December, 28);
    let events = sync::fetch_range(
        &calendar,
        "google:work",
        &google_pull(),
        from,
        to,
        now(),
        &Madrid,
    )
    .await
    .unwrap();

    let calls = calendar.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 1, "one call per account and range");
    let (server, tool, args) = &calls[0];
    assert_eq!(
        (server.as_str(), tool.as_str()),
        ("calendar", "list_events")
    );
    assert_eq!(
        args,
        &json!({
            "startTime": "2026-12-21T00:00:00+01:00",
            "endTime": "2026-12-28T00:00:00+01:00",
            "pageSize": 250,
        })
    );

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].account, "google:work");
    assert_eq!(events[0].title, "Team call");
    assert_eq!(
        events[0].start,
        UtcDateTime::new(date(Month::December, 22), Time::from_hms(8, 0, 0).unwrap())
    );
    assert_eq!(events[0].url.as_deref(), Some("https://meet.example/f1"));
    assert!(!events[0].all_day);
    assert_eq!(events[1].title, "(no title)");
    assert!(events[1].all_day);
    assert_eq!(
        events[1].start,
        UtcDateTime::new(date(Month::December, 23), Time::from_hms(23, 0, 0).unwrap())
    );
}

/// R-11, R-13: a week ten weeks back, across the end of summer time, asks from Monday's local
/// midnight in summer time to the next Monday's in winter time.
#[tokio::test]
async fn a_range_across_the_end_of_summer_time() {
    let calendar = FakeCalendar::default();
    *calendar.answer.lock().unwrap() = json!({ "accessRole": "owner" });
    let events = sync::fetch_range(
        &calendar,
        "google:personal",
        &google_pull(),
        date(Month::October, 19),
        date(Month::October, 26),
        now(),
        &Madrid,
    )
    .await
    .unwrap();
    assert!(
        events.is_empty(),
        "an answer without the list has no events"
    );
    let calls = calendar.calls.lock().unwrap().clone();
    assert_eq!(
        calls[0].2,
        json!({
            "startTime": "2026-10-19T00:00:00+02:00",
            "endTime": "2026-10-26T00:00:00+01:00",
            "pageSize": 250,
        })
    );
}

/// A wrong answer is an error, and a pull that does not fill the events cache is refused
/// before any call.
#[tokio::test]
async fn wrong_answers_and_pulls_are_errors() {
    let calendar = FakeCalendar::default();
    *calendar.answer.lock().unwrap() = json!(["not", "an", "object"]);
    let pull = google_pull();
    let error = sync::fetch_range(
        &calendar,
        "google:work",
        &pull,
        date(Month::December, 21),
        date(Month::December, 28),
        now(),
        &Madrid,
    )
    .await
    .unwrap_err();
    assert!(matches!(error, SyncError::Failed(_)), "{error}");

    let mail = Pull {
        into: "mail".to_owned(),
        ..pull
    };
    let before = calendar.calls.lock().unwrap().len();
    let error = sync::fetch_range(
        &calendar,
        "google:work",
        &mail,
        date(Month::December, 21),
        date(Month::December, 28),
        now(),
        &Madrid,
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("events"), "{error}");
    assert_eq!(calendar.calls.lock().unwrap().len(), before);
}

/// Review of PR 408: a Day range on the Sunday summer time ends or starts asks from that day's
/// local midnight to the next, each with the offset in force at that midnight; an all-day event
/// on the day before or the change day itself shows on exactly one day.
#[tokio::test]
async fn daylight_saving_sundays_and_all_day_events() {
    let cases = [
        (
            date(Month::October, 25),
            "2026-10-25T00:00:00+02:00",
            "2026-10-26T00:00:00+01:00",
            ("2026-10-24", "2026-10-25"),
            ("2026-10-25", "2026-10-26"),
        ),
        (
            date(Month::March, 29),
            "2026-03-29T00:00:00+01:00",
            "2026-03-30T00:00:00+02:00",
            ("2026-03-28", "2026-03-29"),
            ("2026-03-29", "2026-03-30"),
        ),
    ];
    for (sunday, start, end, before, change) in cases {
        let calendar = FakeCalendar::default();
        *calendar.answer.lock().unwrap() = json!({ "events": [
            { "id": "b", "summary": "Day before", "status": "confirmed",
              "start": { "date": before.0 }, "end": { "date": before.1 } },
            { "id": "c", "summary": "Change day", "status": "confirmed",
              "start": { "date": change.0 }, "end": { "date": change.1 } },
        ]});
        let next = sunday + time::Duration::days(1);
        let events = sync::fetch_range(
            &calendar,
            "google:personal",
            &google_pull(),
            sunday,
            next,
            now(),
            &Madrid,
        )
        .await
        .unwrap();
        let args = calendar.calls.lock().unwrap()[0].2.clone();
        assert_eq!(
            args,
            json!({ "startTime": start, "endTime": end, "pageSize": 250 })
        );

        let from = sunday - time::Duration::days(2);
        let to = sunday + time::Duration::days(2);
        let days = calendar::layout(from, to, &events, &[], now(), &Madrid);
        let shown: Vec<(Date, Vec<&str>)> = days
            .iter()
            .map(|d| (d.day, d.all_day.iter().map(|e| e.title.as_str()).collect()))
            .collect();
        let saturday = sunday - time::Duration::days(1);
        assert_eq!(
            shown,
            [
                (from, vec![]),
                (saturday, vec!["Day before"]),
                (sunday, vec!["Change day"]),
                (next, vec![]),
            ],
            "around {sunday}"
        );
    }
}

/// One timed event on 22 December, local time.
fn timed(id: &str) -> Value {
    json!({
        "id": id, "summary": "Busy", "status": "confirmed",
        "start": { "dateTime": "2026-12-22T09:00:00+01:00" },
        "end": { "dateTime": "2026-12-22T09:30:00+01:00" },
    })
}

/// Fetches 21 to 28 December for the work account from `calendar`, as the view does.
async fn fetch_week(calendar: &PagedCalendar) -> Result<Vec<String>, SyncError> {
    let events = sync::fetch_range(
        calendar,
        "google:work",
        &google_pull(),
        date(Month::December, 21),
        date(Month::December, 28),
        now(),
        &Madrid,
    )
    .await?;
    Ok(events.into_iter().map(|e| e.id).collect())
}

/// Issue #554, AC-2: a range follows `nextPageToken`, one call a page with the range's bounds,
/// and returns the events of every page.
#[tokio::test]
async fn a_range_reads_every_page() {
    let paged = PagedCalendar::new(vec![vec![timed("p0a"), timed("p0b")], vec![timed("p1a")]]);
    assert_eq!(fetch_week(&paged).await.unwrap(), ["p0a", "p0b", "p1a"]);
    let calls = paged.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1]["pageToken"], "p1");
    assert_eq!(calls[1]["startTime"], calls[0]["startTime"]);
}

/// Issue #554, AC-4: a later page that fails fails the range, so the view keeps its cached
/// events (as for any failed fetch) rather than showing the first page alone.
#[tokio::test]
async fn a_failed_later_page_fails_the_range() {
    let failing = PagedCalendar {
        fail_at: Some(1),
        ..PagedCalendar::new(vec![vec![timed("a")], vec![timed("b")]])
    };
    let error = fetch_week(&failing).await.unwrap_err();
    assert!(matches!(error, SyncError::Failed(_)), "{error}");
}

/// Review of PR 565: an event on two pages shows once in the view.
#[tokio::test]
async fn an_event_on_two_pages_shows_once() {
    let paged = PagedCalendar::new(vec![vec![timed("a"), timed("b")], vec![timed("b")]]);
    assert_eq!(fetch_week(&paged).await.unwrap(), ["a", "b"]);
}
