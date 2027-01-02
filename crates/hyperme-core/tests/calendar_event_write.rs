//! Slice B4 of specs/232-calendar, the core half: what the one write sends besides the plan (the
//! Mac's time zone), what its answer gives the done card (the event's Google Calendar page), and
//! the new event put in the cache at once (R-29, AC-16). Invented accounts and events, a fake
//! zone and a fake calendar server; no network.

#[path = "common/tasks.rs"]
mod tasks_store;

use std::sync::Mutex;

use hyperme_core::commands::event::{self, CREATE_EVENT};
use hyperme_core::config::Connectors;
use hyperme_core::connector_settings::{self as cs, AccountEntry};
use hyperme_core::registry::Pull;
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{self, EventStore, MemoryEvents, SyncError, ToolCaller};
use serde_json::{Value, json};
use tasks_store::MemoryTaskStore;
use time::{Date, Month, Time, UtcDateTime, UtcOffset};

const WRITE: &str = "https://www.googleapis.com/auth/calendar.events";
const READ: [&str; 2] = [
    "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
    "https://www.googleapis.com/auth/calendar.events.readonly",
];

/// Madrid in winter: one hour east of UTC.
struct Madrid;

impl Zone for Madrid {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

fn date(month: Month, day: u8) -> Date {
    Date::from_calendar_date(2026, month, day).unwrap()
}

/// Tuesday 1 December 2026, 10:00 in Madrid.
fn now() -> UtcDateTime {
    UtcDateTime::new(date(Month::December, 1), Time::from_hms(9, 0, 0).unwrap())
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn allowed() -> Connectors {
    Connectors {
        accounts: vec![AccountEntry {
            connector: "google".to_owned(),
            label: "personal".to_owned(),
            enabled: true,
            features: strings(&["calendar", "calendar.events_write"]),
            default_repo: None,
            repos: Vec::new(),
            default_destination: None,
            destinations: Vec::new(),
            granted_scopes: Some(strings(&[READ[0], READ[1], WRITE])),
            default_events: false,
        }],
        ..Connectors::default()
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

/// What Google's `create_event` answered in B1, with invented values: the Event itself as
/// structured content, its times in UTC with `Z`, and its page on calendar.google.com.
fn made(id: &str, start: &str, end: &str) -> Value {
    json!({
        "id": id,
        "summary": "Lunch with Sam",
        "start": {"dateTime": start, "timeZone": "Europe/Madrid"},
        "end": {"dateTime": end, "timeZone": "Europe/Madrid"},
        "status": "confirmed",
        "eventType": "DEFAULT",
        "htmlLink": format!("https://calendar.google.com/calendar/event?eid={id}"),
        "organizer": {"email": "owner@example.test", "self": true},
        "creator": {"email": "owner@example.test", "self": true},
    })
}

fn answer(event: &Value) -> Value {
    json!({
        "content": [{"type": "text", "text": event.to_string()}],
        "structuredContent": event,
        "isError": false,
    })
}

fn plan(time_zone: &str) -> event::EventPlan {
    let connectors = allowed();
    let registry = cs::registry(None, &connectors).unwrap();
    event::plan(
        &json!({"title": "Lunch with Sam", "when": "on Thursday at one", "when_iso": "2026-12-03T13:00"}),
        event::Asked::Words("put lunch with Sam on my calendar on Thursday at one"),
        &registry,
        &connectors,
        now(),
        (&Madrid, time_zone),
        &MemoryEvents::default(),
        &hyperme_core::tasks::DayRules::default(),
    )
    .unwrap()
}

/// R-28 (brief for B4): the plan reads times in the Mac's zone, so the write names that zone;
/// Google would otherwise read them in the account's zone (B1). Nothing else changes.
#[test]
fn the_write_names_the_macs_time_zone() {
    let (plan, zoned) = (plan(""), plan("Europe/Madrid"));
    let sent = zoned.preview.arguments();
    assert_eq!(sent["timeZone"], "Europe/Madrid");
    assert_eq!(sent["startTime"], "2026-12-03T13:00:00");
    assert_eq!(sent["notificationLevel"], "NONE");
    assert!(sent.get("attendees").is_none());
    assert_eq!(
        zoned.preview.lines, plan.preview.lines,
        "the card is the same"
    );
    // No zone known: none sent, and Google uses the account's.
    assert!(plan.preview.arguments().get("timeZone").is_none());
}

/// R-29: the done card's Open is the event's page from the answer, structured or as text; only
/// Google Calendar's own pages, never a link from anywhere else.
#[test]
fn open_is_the_events_google_calendar_page() {
    let event = made("abc123", "2026-12-03T12:00:00Z", "2026-12-03T12:30:00Z");
    let structured = event::created(&answer(&event)).unwrap();
    assert_eq!(structured["id"], "abc123");
    let as_text = json!({"content": [{"type": "text", "text": event.to_string()}]});
    assert_eq!(event::created(&as_text).unwrap()["id"], "abc123");
    assert_eq!(event::created(&json!({"content": []})), None);
    assert_eq!(
        event::open_link(&structured).as_deref(),
        Some("https://calendar.google.com/calendar/event?eid=abc123")
    );
    let other_host = json!({"htmlLink": "https://www.google.com/calendar/event?eid=x"});
    assert!(event::open_link(&other_host).is_some());
    for bad in [
        "http://calendar.google.com/calendar/event?eid=x",
        "https://calendar.google.com.example.test/event",
        "https://example.test/calendar/event",
        "https://www.google.com/calendar/../url?q=https://example.test",
        "https://www.google.com/url?q=https://example.test",
        "https://calendar.google.com:8443/calendar/event?eid=x",
        "https://user@calendar.google.com/calendar/event?eid=x",
        "javascript:alert(1)",
    ] {
        assert_eq!(event::open_link(&json!({"htmlLink": bad})), None, "{bad}");
    }
    assert_eq!(event::open_link(&json!({})), None);
}

/// AC-16, R-29: after a successful write for a day in the cache, the event is in the cache at
/// once, read from the answer, on its account; putting it twice keeps one.
#[test]
fn a_new_event_inside_the_cache_is_put_in_it_at_once() {
    let cache = MemoryEvents::default();
    let event = made("abc123", "2026-12-03T12:00:00Z", "2026-12-03T12:30:00Z");
    let put = sync::put_made(
        &cache,
        "google:personal",
        &google_pull(),
        &event,
        now(),
        &Madrid,
    );
    assert_eq!(put, Ok(true));
    let all = cache
        .between(
            None,
            UtcDateTime::UNIX_EPOCH,
            now() + time::Duration::days(30),
        )
        .unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].account, "google:personal");
    assert_eq!(all[0].id, "abc123");
    assert_eq!(all[0].title, "Lunch with Sam");
    assert_eq!(
        all[0].start,
        UtcDateTime::new(date(Month::December, 3), Time::from_hms(12, 0, 0).unwrap())
    );
    assert!(!all[0].all_day);
    // Twice (a late answer read again): still one.
    sync::put_made(
        &cache,
        "google:personal",
        &google_pull(),
        &event,
        now(),
        &Madrid,
    )
    .unwrap();
    let again = cache
        .between(
            None,
            UtcDateTime::UNIX_EPOCH,
            now() + time::Duration::days(30),
        )
        .unwrap();
    assert_eq!(again.len(), 1);
}

/// R-29: an event outside the cache's days is not put in it (the Calendar page reads those
/// from Google), and an answer without the fields an event needs changes nothing.
#[test]
fn an_event_outside_the_cache_or_unreadable_is_not_put() {
    let cache = MemoryEvents::default();
    let later = made("later", "2027-01-05T12:00:00Z", "2027-01-05T12:30:00Z");
    assert_eq!(
        sync::put_made(
            &cache,
            "google:personal",
            &google_pull(),
            &later,
            now(),
            &Madrid
        ),
        Ok(false)
    );
    let no_id = json!({"summary": "x", "start": {"dateTime": "2026-12-03T12:00:00Z"}});
    assert_eq!(
        sync::put_made(
            &cache,
            "google:personal",
            &google_pull(),
            &no_id,
            now(),
            &Madrid
        ),
        Ok(false)
    );
    assert!(
        cache
            .between(
                None,
                UtcDateTime::UNIX_EPOCH,
                now() + time::Duration::days(60)
            )
            .unwrap()
            .is_empty()
    );
}

struct Calendar {
    answer: Value,
    calls: Mutex<usize>,
}

impl ToolCaller for Calendar {
    async fn call(&self, _server: &str, _tool: &str, _args: Value) -> Result<Value, SyncError> {
        *self.calls.lock().unwrap() += 1;
        Ok(self.answer.clone())
    }
}

/// AC-16: the next sync replaces the put event with Google's copy of it: one copy, not two.
#[tokio::test]
async fn a_sync_after_the_write_leaves_one_copy() {
    let cache = MemoryEvents::default();
    let pull = google_pull();
    let event = made("abc123", "2026-12-03T12:00:00Z", "2026-12-03T12:30:00Z");
    sync::put_made(&cache, "google:personal", &pull, &event, now(), &Madrid).unwrap();
    // get_event's form of the same instant: the local offset, not Z (B1).
    let listed = json!({"events": [made("abc123", "2026-12-03T13:00:00+01:00", "2026-12-03T13:30:00+01:00")]});
    let google = Calendar {
        answer: listed,
        calls: Mutex::new(0),
    };
    sync::pull_events(
        &google,
        &cache,
        &MemoryTaskStore::default(),
        "google:personal",
        &pull,
        now(),
        &Madrid,
    )
    .await
    .unwrap();
    assert_eq!(*google.calls.lock().unwrap(), 1);
    let all = cache
        .between(
            None,
            UtcDateTime::UNIX_EPOCH,
            now() + time::Duration::days(30),
        )
        .unwrap();
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].id, "abc123");
    assert_eq!(CREATE_EVENT, "create_event");
}

/// AC-16 (review of PR 517): an all-day event from the write's answer is put at local midnight
/// in the Mac's zone, all day, and the next sync leaves one copy.
#[tokio::test]
async fn an_all_day_event_is_put_at_local_midnight_and_synced_once() {
    let cache = MemoryEvents::default();
    let pull = google_pull();
    let all_day = json!({
        "id": "day1", "summary": "Offsite", "status": "confirmed",
        "start": {"date": "2026-12-03"}, "end": {"date": "2026-12-04"},
        "htmlLink": "https://calendar.google.com/calendar/event?eid=day1",
    });
    let put = sync::put_made(&cache, "google:personal", &pull, &all_day, now(), &Madrid);
    assert_eq!(put, Ok(true));
    let span = |c: &MemoryEvents| {
        c.between(
            None,
            UtcDateTime::UNIX_EPOCH,
            now() + time::Duration::days(30),
        )
        .unwrap()
    };
    let all = span(&cache);
    assert_eq!(all.len(), 1);
    assert!(all[0].all_day);
    // Midnight of 3 December in Madrid is 23:00 UTC the day before.
    assert_eq!(
        all[0].start,
        UtcDateTime::new(date(Month::December, 2), Time::from_hms(23, 0, 0).unwrap())
    );
    let google = Calendar {
        answer: json!({"events": [all_day]}),
        calls: Mutex::new(0),
    };
    sync::pull_events(
        &google,
        &cache,
        &MemoryTaskStore::default(),
        "google:personal",
        &pull,
        now(),
        &Madrid,
    )
    .await
    .unwrap();
    let after = span(&cache);
    assert_eq!(after.len(), 1, "{after:?}");
    assert!(after[0].all_day);
}
