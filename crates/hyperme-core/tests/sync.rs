//! Slice 7 of specs/97-google-connectors: the calendar pull as data (G-5), its events cache,
//! retention, what the daily rhythm receives (R-25) and mirrored tasks (R-27). The tool is a
//! fake that answers with synthetic events; no network. Tests cite
//! `specs/97-google-connectors/spec.md`.

#[path = "common/pages.rs"]
mod pages;
#[path = "common/tasks.rs"]
mod tasks_store;

use std::path::Path;
use std::sync::Mutex;

use hyperme_core::chat::{DayMeeting, day_context};
use hyperme_core::config::{Config, Connectors, DEFAULT_CONFIG};
use hyperme_core::connector_settings as cs;
use hyperme_core::people::Mailbox;
use hyperme_core::registry::Pull;
use hyperme_core::schedule::{Schedule, Zone};
use hyperme_core::scheduler::JobKind;
use hyperme_core::sync::{self, EventStore, MemoryEvents, SyncError, ToolCaller};
use hyperme_core::tasks::{Source, Status, TaskStore};
use pages::PagedCalendar;
use serde_json::{Value, json};
use tasks_store::MemoryTaskStore;
use time::{Date, Month, Time, UtcDateTime, UtcOffset};

/// Madrid in winter, UTC+1.
struct Plus1;

impl Zone for Plus1 {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

fn utc(day: u8, h: u8, m: u8) -> UtcDateTime {
    UtcDateTime::new(
        Date::from_calendar_date(2026, Month::November, day).unwrap(),
        Time::from_hms(h, m, 0).unwrap(),
    )
}

fn date(day: u8) -> Date {
    Date::from_calendar_date(2026, Month::November, day).unwrap()
}

/// Answers `list_events` with the items it holds, and records the arguments.
#[derive(Default)]
struct FakeCalendar {
    items: Mutex<Vec<Value>>,
    calls: Mutex<Vec<(String, String, Value)>>,
}

impl FakeCalendar {
    fn set(&self, items: Vec<Value>) {
        *self.items.lock().unwrap() = items;
    }
}

impl ToolCaller for FakeCalendar {
    async fn call(&self, server: &str, tool: &str, args: Value) -> Result<Value, SyncError> {
        self.calls
            .lock()
            .unwrap()
            .push((server.to_owned(), tool.to_owned(), args));
        // The live answer's shape (slice 1): {accessRole, events, summary, timeZone, ...}.
        Ok(
            json!({ "accessRole": "owner", "timeZone": "Europe/Madrid", "events": self.items.lock().unwrap().clone() }),
        )
    }
}

fn event(id: &str, title: &str, start: &str, end: &str) -> Value {
    json!({
        "id": id,
        "summary": title,
        "start": { "dateTime": start },
        "end": { "dateTime": end },
        "conferenceUrl": format!("https://meet.example/{id}"),
        "htmlLink": format!("https://calendar.example/{id}"),
        "status": "confirmed",
    })
}

fn google_pull() -> Pull {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    registry.get("google").unwrap().pulls[0].clone()
}

/// R-16, AC-8: one sync job per connector server with a pull, every 30 minutes while the user
/// is present, allowed only the pull's read tool, for connectors with an account.
#[test]
fn sync_jobs_come_from_the_presets_with_accounts() {
    let empty = Connectors::default();
    let registry = cs::registry(None, &empty).unwrap();
    assert!(
        sync::sync_jobs(&registry, &empty).is_empty(),
        "no account, no job"
    );

    let connectors = Config::parse(
        &format!(
            "{DEFAULT_CONFIG}\n[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\n"
        ),
        Path::new("config.toml"),
    )
    .unwrap()
    .connectors;
    let registry = cs::registry(None, &connectors).unwrap();
    let jobs = sync::sync_jobs(&registry, &connectors);
    let names: Vec<&str> = jobs.iter().map(|j| j.name.as_str()).collect();
    assert_eq!(names, ["sync:google-calendar", "sync:google-gmail"]);
    // Issue #608, AC-1: the mail job also reads a thread its search no longer returns.
    assert_eq!(jobs[1].allowlist, ["search_threads", "get_thread"]);
    assert_eq!(jobs[0].kind, JobKind::Sync("google-calendar".to_owned()));
    assert_eq!(
        jobs[0].schedule,
        Schedule::EveryWhilePresent { minutes: 30 }
    );
    assert_eq!(jobs[0].allowlist, ["list_events"]);
}

/// G-5: the arguments are filled in with yesterday's start (spec 97 R-16, R-19: the cache keeps
/// yesterday) and the end of the 7th day after, in local time; the answer's items become events with UTC times; all-day events keep their day.
#[tokio::test]
async fn the_pull_maps_the_answer_into_events() {
    let calendar = FakeCalendar::default();
    calendar.set(vec![
        event(
            "a1",
            "Planning",
            "2026-11-27T10:00:00+01:00",
            "2026-11-27T10:30:00+01:00",
        ),
        json!({
            "id": "a2", "summary": "Holiday", "status": "confirmed",
            "start": { "date": "2026-11-28" }, "end": { "date": "2026-11-29" },
            "htmlLink": "https://calendar.example/a2",
        }),
        json!({ "summary": "no id, skipped" }),
    ]);
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let now = utc(27, 8, 0);
    let report = sync::pull_events(
        &calendar,
        &store,
        &tasks,
        "google:personal",
        &google_pull(),
        now,
        &Plus1,
    )
    .await
    .unwrap();
    assert_eq!(report.events, 2);
    assert_eq!(report.skipped, 1);

    let (server, tool, args) = calendar.calls.lock().unwrap()[0].clone();
    assert_eq!(
        (server.as_str(), tool.as_str()),
        ("calendar", "list_events")
    );
    assert_eq!(args["startTime"], "2026-11-26T00:00:00+01:00");
    assert_eq!(args["endTime"], "2026-12-05T00:00:00+01:00");

    let stored = store.between(None, utc(26, 0, 0), utc(30, 0, 0)).unwrap();
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[0].title, "Planning");
    assert_eq!(stored[0].start, utc(27, 9, 0));
    assert_eq!(stored[0].url.as_deref(), Some("https://meet.example/a1"));
    assert!(!stored[0].all_day);
    assert!(stored[1].all_day);
    assert_eq!(
        stored[1].start,
        utc(27, 23, 0),
        "all-day starts at local midnight"
    );
}

/// The one account's events after a pull of `calendar`, by id.
async fn pulled(calendar: &impl ToolCaller) -> Vec<sync::Event> {
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let (account, now) = ("google:personal", utc(27, 8, 0));
    sync::pull_events(
        calendar,
        &store,
        &tasks,
        account,
        &google_pull(),
        now,
        &Plus1,
    )
    .await
    .unwrap();
    let mut events = store.between(None, utc(26, 0, 0), utc(30, 0, 0)).unwrap();
    events.sort_by(|a, b| a.id.cmp(&b.id));
    events
}

/// An event with `more` keys in Google's answer.
fn event_with(id: &str, more: Value) -> Value {
    let mut item = event(
        id,
        "Weekly planning",
        "2026-11-27T10:00:00+01:00",
        "2026-11-27T10:30:00+01:00",
    );
    let keys = more.as_object().unwrap().clone();
    item.as_object_mut().unwrap().extend(keys);
    item
}

/// Spec 1291, AC-27 (R-50, R-53): an event's pop-ups are its own, or the calendar's defaults of the
/// page it came on when it uses them; never an email, nor one more than 7 days ahead. With nothing
/// said they are not known, which is not the same as none.
#[tokio::test]
async fn the_pull_reads_google_reminders() {
    let popup = |minutes: i64| json!({ "method": "popup", "minutes": minutes });
    let email = |minutes: i64| json!({ "method": "email", "minutes": minutes });
    let own = |list: Value| json!({ "useDefaultReminders": false, "overrideReminders": list });
    let defaults = json!({ "useDefaultReminders": true });
    let calendar = PagedCalendar {
        defaults: vec![json!([popup(30), email(60)]), json!([popup(15)])],
        ..PagedCalendar::new(vec![
            vec![
                event_with("a defaults", defaults.clone()),
                event_with("b own", own(json!([popup(60), popup(10), popup(10)]))),
                event_with("c email", own(json!([email(20)]))),
                event_with("d none", json!({ "useDefaultReminders": false })),
                event_with("e far", own(json!([popup(10_080), popup(10_081)]))),
                event_with("f not said", json!({})),
                event_with("g own only", json!({ "overrideReminders": [popup(45)] })),
            ],
            vec![event_with("h second page", defaults.clone())],
        ])
    };
    let events = pulled(&calendar).await;
    let popups: Vec<_> = events
        .iter()
        .map(|e| (e.id.as_str(), e.popups.as_deref()))
        .collect();
    let expected: [(&str, Option<&[u32]>); 8] = [
        ("a defaults", Some(&[30])),
        ("b own", Some(&[10, 60])),
        ("c email", Some(&[])),
        ("d none", Some(&[])),
        ("e far", Some(&[10_080])),
        ("f not said", None),
        ("g own only", Some(&[45])),
        ("h second page", Some(&[15])),
    ];
    assert_eq!(popups, expected);

    let no_defaults = PagedCalendar::new(vec![vec![event_with("a", defaults)]]);
    assert_eq!(pulled(&no_defaults).await[0].popups, None);
}

/// Spec 1291, AC-28 (R-52): the pull keeps the event's type and the account's own answer to it, not
/// a guest's.
#[tokio::test]
async fn the_pull_keeps_the_type_and_the_own_answer() {
    let calendar = PagedCalendar::new(vec![vec![
        event_with(
            "a",
            json!({ "eventType": "FOCUS_TIME", "attendees": [
                { "email": "guest@example.test", "responseStatus": "declined" },
            ] }),
        ),
        event_with(
            "b",
            json!({ "attendees": [
                { "email": "guest@example.test", "responseStatus": "accepted" },
                { "email": "me@example.test", "self": true, "responseStatus": "declined" },
            ] }),
        ),
    ]]);
    let events = pulled(&calendar).await;
    assert_eq!(events[0].kind.as_deref(), Some("FOCUS_TIME"));
    assert_eq!(events[0].response, None);
    assert_eq!(events[1].kind, None);
    assert_eq!(events[1].response.as_deref(), Some("declined"));
}

/// What Chat sends to a model of the 27th, from the events in `store`.
fn sent_of_the_27th(store: &MemoryEvents) -> String {
    let meetings = sync::events_on(store, date(27), &Plus1).unwrap();
    let meetings = meetings
        .into_iter()
        .map(|m| DayMeeting {
            title: m.title,
            start: m.start.time(),
            end: m.end.time(),
            guests: m.attendees,
        })
        .collect();
    day_context("today", date(27), 0, &[], &[(date(27), meetings)]).to_string()
}

/// Issue #353, AC-3: a pull keeps each event's organiser and attendees, address and display name
/// apart, in the answer's order, without rooms and without the user. Spec 271, R-15 (owner, 30 December
/// 2026): of them, the day context Chat sends to a model holds the guests' names, never an address.
#[tokio::test]
async fn the_pull_keeps_people_apart_and_sends_their_names_never_addresses() {
    let calendar = FakeCalendar::default();
    let mut planning = event(
        "a1",
        "Planning",
        "2026-11-27T10:00:00+01:00",
        "2026-11-27T10:30:00+01:00",
    );
    planning["organizer"] =
        json!({ "email": "host@example.test", "displayName": "Host Person", "self": false });
    planning["attendees"] = json!([
        { "email": "host@example.test", "displayName": "Host Person", "organizer": true },
        { "email": "guest@example.test", "responseStatus": "accepted" },
        { "email": "room-4@resource.example.test", "displayName": "Room 4", "resource": true },
        { "email": "me@example.test", "displayName": "Synthetic Me", "self": true },
    ]);
    calendar.set(vec![
        planning,
        event(
            "a2",
            "Focus",
            "2026-11-27T12:00:00+01:00",
            "2026-11-27T13:00:00+01:00",
        ),
    ]);
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    sync::pull_events(
        &calendar,
        &store,
        &tasks,
        "google:personal",
        &google_pull(),
        utc(27, 8, 0),
        &Plus1,
    )
    .await
    .unwrap();

    let stored = store.between(None, utc(26, 0, 0), utc(30, 0, 0)).unwrap();
    let mailbox = |address: &str, name: Option<&str>| Mailbox {
        address: Some(address.to_owned()),
        name: name.map(str::to_owned),
    };
    assert_eq!(
        stored[0].organizer,
        Some(mailbox("host@example.test", Some("Host Person")))
    );
    assert_eq!(
        stored[0].attendees,
        [
            mailbox("host@example.test", Some("Host Person")),
            mailbox("guest@example.test", None),
        ]
    );
    assert_eq!(stored[1].organizer, None);
    assert!(stored[1].attendees.is_empty());

    assert_eq!(sync::events_on(&store, date(27), &Plus1).unwrap().len(), 2);
    let sent = sent_of_the_27th(&store);
    assert!(sent.contains("Planning"), "{sent}");
    assert!(sent.contains(">Host Person; 1 not named<"), "{sent}");
    assert_eq!(sent.matches("invited").count(), 1, "none for Focus: {sent}");
    for private in ["example.test", "Synthetic Me", "Room 4"] {
        assert!(
            !sent.contains(private),
            "{private} reached the model: {sent}"
        );
    }
}

/// Spec 271, R-15: a known limit, not the behaviour wanted. An event saved by a version before this
/// one still has the user among its guests, so their name can be sent until the account's next sync
/// that works (R-15 names the longer cases). Their address never is.
#[tokio::test]
async fn known_limit_an_event_saved_before_names_the_user_until_the_next_sync() {
    let calendar = FakeCalendar::default();
    let mut planning = event(
        "a1",
        "Planning",
        "2026-11-27T10:00:00+01:00",
        "2026-11-27T10:30:00+01:00",
    );
    planning["attendees"] = json!([
        { "email": "guest@example.test", "displayName": "Guest Person" },
        { "email": "me@example.test", "displayName": "Synthetic Me", "self": true },
    ]);
    calendar.set(vec![planning]);
    let (store, tasks, pull) = (
        MemoryEvents::default(),
        MemoryTaskStore::default(),
        google_pull(),
    );
    let sync = || {
        sync::pull_events(
            &calendar,
            &store,
            &tasks,
            "google:personal",
            &pull,
            utc(27, 8, 0),
            &Plus1,
        )
    };
    sync().await.unwrap();
    // As the version before kept it: the user too, with name and address.
    let (from, to) = (utc(26, 0, 0), utc(30, 0, 0));
    let mut saved = store.between(None, from, to).unwrap();
    saved[0].attendees.push(Mailbox {
        address: Some("me@example.test".to_owned()),
        name: Some("Synthetic Me".to_owned()),
    });
    store.replace("google:personal", from, to, &saved).unwrap();

    let before = sent_of_the_27th(&store);
    assert!(before.contains(">Guest Person; Synthetic Me<"), "{before}");
    assert!(!before.contains("example.test"), "{before}");

    sync().await.unwrap();
    let after = sent_of_the_27th(&store);
    assert!(after.contains(">Guest Person<"), "{after}");
    assert!(!after.contains("example.test"), "{after}");
}

/// R-25: the daily rhythm gets today's meetings as {title, start, end, account, url}, from
/// the cache only, every account together, cancelled ones left out.
#[tokio::test]
async fn todays_meetings_come_from_the_cache() {
    let calendar = FakeCalendar::default();
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let now = utc(27, 8, 0);
    calendar.set(vec![
        event(
            "p1",
            "Dentist",
            "2026-11-27T17:00:00+01:00",
            "2026-11-27T18:00:00+01:00",
        ),
        event(
            "p2",
            "Tomorrow",
            "2026-11-28T09:00:00+01:00",
            "2026-11-28T10:00:00+01:00",
        ),
    ]);
    sync::pull_events(
        &calendar,
        &store,
        &tasks,
        "google:personal",
        &google_pull(),
        now,
        &Plus1,
    )
    .await
    .unwrap();
    let mut cancelled = event(
        "w2",
        "Cancelled",
        "2026-11-27T12:00:00+01:00",
        "2026-11-27T13:00:00+01:00",
    );
    cancelled["status"] = json!("cancelled");
    calendar.set(vec![
        event(
            "w1",
            "Standup",
            "2026-11-27T09:30:00+01:00",
            "2026-11-27T09:45:00+01:00",
        ),
        cancelled,
    ]);
    sync::pull_events(
        &calendar,
        &store,
        &tasks,
        "google:work",
        &google_pull(),
        now,
        &Plus1,
    )
    .await
    .unwrap();

    let meetings = sync::meetings_on(&store, date(27), &Plus1).unwrap();
    let shown: Vec<(&str, &str)> = meetings
        .iter()
        .map(|m| (m.title.as_str(), m.account.as_str()))
        .collect();
    assert_eq!(
        shown,
        [("Standup", "google:work"), ("Dentist", "google:personal")]
    );
    assert_eq!(meetings[0].start, utc(27, 8, 30));
    assert_eq!(meetings[0].end, utc(27, 8, 45));
    assert_eq!(meetings[0].url.as_deref(), Some("https://meet.example/w1"));
}

/// A second pull replaces the account's window: an event that is gone is gone, and the other
/// account's events stay.
#[tokio::test]
async fn a_new_pull_replaces_the_window() {
    let calendar = FakeCalendar::default();
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let now = utc(27, 8, 0);
    calendar.set(vec![event(
        "o1",
        "Other",
        "2026-11-27T11:00:00+01:00",
        "2026-11-27T12:00:00+01:00",
    )]);
    sync::pull_events(
        &calendar,
        &store,
        &tasks,
        "google:work",
        &google_pull(),
        now,
        &Plus1,
    )
    .await
    .unwrap();
    calendar.set(vec![
        event(
            "a",
            "A",
            "2026-11-27T10:00:00+01:00",
            "2026-11-27T11:00:00+01:00",
        ),
        event(
            "b",
            "B",
            "2026-11-27T12:00:00+01:00",
            "2026-11-27T13:00:00+01:00",
        ),
    ]);
    sync::pull_events(
        &calendar,
        &store,
        &tasks,
        "google:personal",
        &google_pull(),
        now,
        &Plus1,
    )
    .await
    .unwrap();
    calendar.set(vec![event(
        "b",
        "B moved",
        "2026-11-27T14:00:00+01:00",
        "2026-11-27T15:00:00+01:00",
    )]);
    sync::pull_events(
        &calendar,
        &store,
        &tasks,
        "google:personal",
        &google_pull(),
        now,
        &Plus1,
    )
    .await
    .unwrap();

    let titles: Vec<String> = store
        .between(None, utc(27, 0, 0), utc(28, 0, 0))
        .unwrap()
        .into_iter()
        .map(|e| e.title)
        .collect();
    assert_eq!(titles, ["Other", "B moved"]);
}

/// R-19, AC-9: retention keeps events from 1 day back to 7 days ahead.
#[test]
fn retention_keeps_one_day_back_and_seven_ahead() {
    let store = MemoryEvents::default();
    let make = |id: &str, start: UtcDateTime| sync::Event {
        account: "google:personal".to_owned(),
        id: id.to_owned(),
        calendar: None,
        title: id.to_owned(),
        start,
        end: start + time::Duration::hours(1),
        all_day: false,
        url: None,
        status: None,
        organizer: None,
        attendees: Vec::new(),
        popups: None,
        response: None,
        kind: None,
    };
    let now = utc(27, 12, 0);
    store
        .replace(
            "google:personal",
            utc(1, 0, 0),
            utc(30, 0, 0),
            &[
                make("old", utc(25, 9, 0)),
                make("yesterday", utc(26, 13, 0)),
                make("soon", utc(29, 9, 0)),
            ],
        )
        .unwrap();
    store
        .replace(
            "google:personal",
            utc(30, 0, 0),
            utc(30, 0, 0) + time::Duration::days(30),
            &[make("far", utc(28, 0, 0) + time::Duration::days(9))],
        )
        .unwrap();
    let (from, to) = sync::cache_window(now, &Plus1);
    let removed = store.retain(from, to).unwrap();
    assert_eq!(removed, 2);
    let left: Vec<String> = store
        .between(None, utc(1, 0, 0), utc(30, 0, 0) + time::Duration::days(30))
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(left, ["yesterday", "soon"]);
}

/// R-27: a pull with `mirror` upserts each item as a mirrored task keyed by (source, account,
/// reference) with a link back; a second pull makes no duplicate; an item that is cancelled or
/// gone marks its task done.
#[tokio::test]
async fn mirrored_tasks_follow_their_source() {
    let mut pull = google_pull();
    pull.mirror = true;
    let calendar = FakeCalendar::default();
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let now = utc(27, 8, 0);
    calendar.set(vec![
        event(
            "m1",
            "Prep the review",
            "2026-11-27T15:00:00+01:00",
            "2026-11-27T16:00:00+01:00",
        ),
        event(
            "m2",
            "Board call",
            "2026-11-28T15:00:00+01:00",
            "2026-11-28T16:00:00+01:00",
        ),
    ]);
    for _ in 0..2 {
        let report =
            sync::pull_events(&calendar, &store, &tasks, "google:work", &pull, now, &Plus1)
                .await
                .unwrap();
        assert_eq!(report.mirrored, 2);
    }
    let all = tasks.snapshot(date(28), 0, 0).await.unwrap();
    assert_eq!(all.len(), 2, "no duplicates: {all:?}");
    let review = all.iter().find(|t| t.title == "Prep the review").unwrap();
    assert_eq!(review.day, Some(date(27)));
    assert_eq!(
        review.source,
        Source::Mirror {
            name: "calendar".to_owned(),
            account: Some("google:work".to_owned()),
            reference: "m1".to_owned(),
            url: Some("https://meet.example/m1".to_owned()),
            untrusted: false,
        }
    );

    let mut cancelled = event(
        "m1",
        "Prep the review",
        "2026-11-27T15:00:00+01:00",
        "2026-11-27T16:00:00+01:00",
    );
    cancelled["status"] = json!("cancelled");
    calendar.set(vec![cancelled]);
    sync::pull_events(
        &calendar,
        &store,
        &tasks,
        "google:work",
        &pull,
        now + time::Duration::minutes(30),
        &Plus1,
    )
    .await
    .unwrap();
    let all = tasks.snapshot(date(28), 0, 0).await.unwrap();
    assert!(all.iter().all(|t| t.status == Status::Done), "{all:?}");
}

/// A tool answer that is not the expected shape is an error naming the problem, and the cache
/// is left as it was. An answer without the list is an empty list: Google's JSON leaves empty
/// lists out (live check, slice 1).
#[tokio::test]
async fn a_wrong_answer_leaves_the_cache_alone() {
    struct Broken;
    impl ToolCaller for Broken {
        async fn call(&self, _: &str, _: &str, _: Value) -> Result<Value, SyncError> {
            Ok(json!({ "events": "not a list" }))
        }
    }
    struct Empty;
    impl ToolCaller for Empty {
        async fn call(&self, _: &str, _: &str, _: Value) -> Result<Value, SyncError> {
            Ok(json!({ "accessRole": "owner", "timeZone": "Europe/Madrid" }))
        }
    }
    let empty = sync::pull_events(
        &Empty,
        &MemoryEvents::default(),
        &MemoryTaskStore::default(),
        "google:work",
        &google_pull(),
        utc(27, 8, 0),
        &Plus1,
    )
    .await
    .unwrap();
    assert_eq!(empty.events, 0);
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let error = sync::pull_events(
        &Broken,
        &store,
        &tasks,
        "google:work",
        &google_pull(),
        utc(27, 8, 0),
        &Plus1,
    )
    .await
    .unwrap_err()
    .to_string();
    assert!(error.contains("events"), "{error}");
}

/// Spec 97 R-16, R-19 (owner's live check of AC-20, 5 December 2026): the cache keeps
/// yesterday, so the sync refreshes it too. An event deleted from yesterday in Google leaves
/// the cache at the next sync, as one deleted from today does.
#[tokio::test]
async fn an_event_deleted_from_yesterday_leaves_at_the_next_sync() {
    let calendar = FakeCalendar::default();
    let yesterday = event(
        "y1",
        "Retro",
        "2026-11-26T16:00:00+01:00",
        "2026-11-26T17:00:00+01:00",
    );
    let today = event(
        "t1",
        "Planning",
        "2026-11-27T10:00:00+01:00",
        "2026-11-27T10:30:00+01:00",
    );
    calendar.set(vec![yesterday, today.clone()]);
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let pull = google_pull();
    let now = utc(27, 8, 0);
    let sync = || {
        sync::pull_events(
            &calendar,
            &store,
            &tasks,
            "google:personal",
            &pull,
            now,
            &Plus1,
        )
    };
    sync().await.unwrap();
    let ids = |store: &MemoryEvents| -> Vec<String> {
        store
            .between(None, utc(25, 0, 0), utc(30, 0, 0))
            .unwrap()
            .into_iter()
            .map(|e| e.id)
            .collect()
    };
    assert_eq!(ids(&store), ["y1", "t1"]);

    // Deleted from yesterday in Google: the next answer no longer holds it.
    calendar.set(vec![today]);
    sync().await.unwrap();
    assert_eq!(ids(&store), ["t1"]);
}

/// Spec 97 R-19 (review of PR 553): the cache keeps all of yesterday, as Home → Calendar reads
/// it, not only what ended in the last 24 hours: yesterday morning never looks free in the
/// evening. It still drops what ended before yesterday and what starts after the window.
#[test]
fn retention_keeps_all_of_yesterday() {
    let store = MemoryEvents::default();
    // Times in UTC: Madrid is an hour ahead.
    let item = |id: &str, start: UtcDateTime, minutes: i64| sync::Event {
        account: "google:personal".to_owned(),
        id: id.to_owned(),
        calendar: None,
        title: id.to_owned(),
        start,
        end: start + time::Duration::minutes(minutes),
        all_day: false,
        url: None,
        status: None,
        organizer: None,
        attendees: Vec::new(),
        popups: None,
        response: None,
        kind: None,
    };
    let december = |day: u8, h: u8| {
        UtcDateTime::new(
            Date::from_calendar_date(2026, Month::December, day).unwrap(),
            Time::from_hms(h, 0, 0).unwrap(),
        )
    };
    let events = [
        item("before", utc(25, 21, 0), 60),
        item("morning", utc(26, 7, 0), 60),
        item("today", utc(27, 9, 0), 60),
        item("last", december(4, 22), 30),
        item("after", december(4, 23), 60),
    ];
    store
        .replace(
            "google:personal",
            utc(1, 0, 0),
            utc(30, 0, 0) + time::Duration::days(30),
            &events,
        )
        .unwrap();
    // 21:00 in Madrid: yesterday morning ended 36 hours ago.
    let now = utc(27, 20, 0);
    let (from, to) = sync::cache_window(now, &Plus1);
    assert_eq!(store.retain(from, to).unwrap(), 2);
    let left: Vec<String> = store
        .between(None, utc(1, 0, 0), utc(30, 0, 0) + time::Duration::days(30))
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(left, ["morning", "today", "last"]);
}

/// The ids in the cache over the whole window, by start.
fn cached_ids(store: &MemoryEvents) -> Vec<String> {
    store
        .between(
            None,
            utc(25, 0, 0),
            utc(30, 0, 0) + time::Duration::days(10),
        )
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect()
}

/// `n` events on 27 November, one a minute from 10:00 local, with ids `{prefix}{i}`.
fn many(prefix: &str, n: usize) -> Vec<Value> {
    (0..n)
        .map(|i| {
            let at = |m: usize| format!("2026-11-27T{:02}:{:02}:00+01:00", 10 + m / 60, m % 60);
            event(&format!("{prefix}{i}"), "Busy", &at(i), &at(i + 1))
        })
        .collect()
}

/// Issue #554, AC-1 and AC-5: the sync asks for 250 events a page and follows
/// `nextPageToken` with `pageToken`, one call a page, the window's bounds on every page. The
/// events of every page are in the cache and mirrored: one on page 2 is not closed as gone.
#[tokio::test]
async fn every_page_of_the_window_reaches_the_cache() {
    let calendar = PagedCalendar::new(vec![many("a", 3), many("b", 2)]);
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let mut pull = google_pull();
    pull.mirror = true;
    let report = sync::pull_events(
        &calendar,
        &store,
        &tasks,
        "google:work",
        &pull,
        utc(27, 8, 0),
        &Plus1,
    )
    .await
    .unwrap();

    let calls = calendar.calls();
    assert_eq!(calls.len(), 2, "one call a page: {calls:?}");
    assert_eq!(calls[0]["pageSize"], 250);
    assert!(calls[0].get("pageToken").is_none(), "{:?}", calls[0]);
    assert_eq!(calls[1]["pageToken"], "p1");
    assert_eq!(calls[1]["pageSize"], 250);
    assert_eq!(calls[1]["startTime"], calls[0]["startTime"]);
    assert_eq!(calls[1]["endTime"], calls[0]["endTime"]);

    assert_eq!(report.events, 5);
    let mut ids = cached_ids(&store);
    ids.sort();
    assert_eq!(ids, ["a0", "a1", "a2", "b0", "b1"]);
    assert_eq!(report.mirrored, 5);
    let open = tasks.snapshot(date(28), 0, 0).await.unwrap();
    assert!(open.iter().all(|t| t.status != Status::Done), "{open:?}");
}

/// Syncs `account` once from `calendar` into `store` and `tasks` with a mirroring pull.
async fn mirrored_sync(
    calendar: &PagedCalendar,
    store: &MemoryEvents,
    tasks: &MemoryTaskStore,
) -> Result<sync::PullReport, SyncError> {
    let mut pull = google_pull();
    pull.mirror = true;
    sync::pull_events(
        calendar,
        store,
        tasks,
        "google:work",
        &pull,
        utc(27, 8, 0),
        &Plus1,
    )
    .await
}

/// A store and task list after one good sync of `k0` and `k1`, both mirrored and open.
async fn synced_once() -> (MemoryEvents, MemoryTaskStore) {
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    mirrored_sync(&PagedCalendar::new(vec![many("k", 2)]), &store, &tasks)
        .await
        .unwrap();
    (store, tasks)
}

/// The partial sync failed saying the list was incomplete, and the cache and the mirrored
/// tasks are as `synced_once` left them.
async fn changed_nothing(
    result: Result<sync::PullReport, SyncError>,
    store: &MemoryEvents,
    tasks: &MemoryTaskStore,
) {
    let error = result.unwrap_err().to_string();
    assert!(error.contains("incomplete"), "{error}");
    assert_eq!(cached_ids(store), ["k0", "k1"]);
    let all = tasks.snapshot(date(28), 0, 0).await.unwrap();
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(all.iter().all(|t| t.status != Status::Done), "{all:?}");
}

/// Issue #554, AC-3: past 10 pages with a token still there, the list is partial: the sync
/// fails saying so after 10 calls, and the cache and mirrored tasks stay as they were.
#[tokio::test]
async fn a_list_past_the_page_cap_changes_nothing() {
    let (store, tasks) = synced_once().await;
    let endless = PagedCalendar {
        endless: true,
        ..PagedCalendar::new(vec![many("n", 1)])
    };
    changed_nothing(
        mirrored_sync(&endless, &store, &tasks).await,
        &store,
        &tasks,
    )
    .await;
    assert_eq!(endless.calls().len(), 10);
}

/// Issue #554, AC-3: a next token that repeats the one just sent is partial, not a loop.
#[tokio::test]
async fn a_repeated_page_token_changes_nothing() {
    let (store, tasks) = synced_once().await;
    let repeated = PagedCalendar {
        repeat: true,
        ..PagedCalendar::new(vec![many("r", 1), many("s", 1)])
    };
    changed_nothing(
        mirrored_sync(&repeated, &store, &tasks).await,
        &store,
        &tasks,
    )
    .await;
    assert_eq!(repeated.calls().len(), 2);
}

/// Review of PR 565: a next token that is there but not text is partial, never the last page.
#[tokio::test]
async fn a_page_token_that_is_not_text_changes_nothing() {
    let (store, tasks) = synced_once().await;
    let numeric = PagedCalendar {
        numeric_token: true,
        ..PagedCalendar::new(vec![many("t", 1), many("u", 1)])
    };
    changed_nothing(
        mirrored_sync(&numeric, &store, &tasks).await,
        &store,
        &tasks,
    )
    .await;
    assert_eq!(numeric.calls().len(), 1);
}

/// Issue #554, AC-4: a later page that fails fails the sync; the first page's events are not
/// written alone, the cache keeps what it had, and no mirrored task closes.
#[tokio::test]
async fn a_failed_later_page_changes_nothing() {
    let (store, tasks) = synced_once().await;
    let failing = PagedCalendar {
        fail_at: Some(1),
        ..PagedCalendar::new(vec![many("n", 1), many("m", 1)])
    };
    let error = mirrored_sync(&failing, &store, &tasks).await.unwrap_err();
    assert!(matches!(error, SyncError::Failed(_)), "{error}");
    assert_eq!(cached_ids(&store), ["k0", "k1"]);
    let all = tasks.snapshot(date(28), 0, 0).await.unwrap();
    assert!(all.iter().all(|t| t.status != Status::Done), "{all:?}");
}

/// Review of PR 565: an event on two pages (Google's list moving between calls) is counted and
/// cached once.
#[tokio::test]
async fn an_event_on_two_pages_is_kept_once() {
    let store = MemoryEvents::default();
    let tasks = MemoryTaskStore::default();
    let first = many("a", 2);
    let calendar = PagedCalendar::new(vec![first.clone(), vec![first[1].clone()]]);
    let report = mirrored_sync(&calendar, &store, &tasks).await.unwrap();
    assert_eq!(report.events, 2);
    assert_eq!(cached_ids(&store), ["a0", "a1"]);
}
