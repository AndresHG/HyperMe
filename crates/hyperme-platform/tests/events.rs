//! Connectors slice 7: the calendar cache on SQLite, table `events` (schema version 4). Tests
//! cite `specs/97-google-connectors/spec.md`, R-12, R-19 and AC-9.

use std::path::{Path, PathBuf};

use hyperme_core::connectors::AccountData;
use hyperme_core::people::Mailbox;
use hyperme_core::sync::{Event, EventStore};
use hyperme_platform::task_store::SqliteTaskStore;
use time::{Date, Duration, Month, Time, UtcDateTime};

fn temp_db(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("events")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("hyperme.sqlite3")
}

fn utc(day: u8, h: u8) -> UtcDateTime {
    UtcDateTime::new(
        Date::from_calendar_date(2026, Month::November, day).unwrap(),
        Time::from_hms(h, 0, 0).unwrap(),
    )
}

fn event(account: &str, id: &str, start: UtcDateTime) -> Event {
    Event {
        account: account.to_owned(),
        id: id.to_owned(),
        calendar: Some("primary".to_owned()),
        title: format!("Synthetic {id}"),
        start,
        end: start + Duration::hours(1),
        all_day: false,
        url: Some(format!("https://meet.example/{id}")),
        status: Some("confirmed".to_owned()),
        organizer: Some(mailbox(Some("host@example.test"), Some("Host Person"))),
        attendees: vec![
            mailbox(Some("host@example.test"), Some("Host Person")),
            mailbox(Some(&format!("guest-{id}@example.test")), None),
            mailbox(None, Some("Name Only")),
        ],
        popups: Some(vec![10, 30]),
        response: Some("accepted".to_owned()),
        kind: Some("DEFAULT".to_owned()),
    }
}

fn mailbox(address: Option<&str>, name: Option<&str>) -> Mailbox {
    Mailbox {
        address: address.map(str::to_owned),
        name: name.map(str::to_owned),
    }
}

/// The organiser and attendee rows on disk, of every event.
fn people_rows(path: &Path) -> i64 {
    rusqlite::Connection::open(path)
        .unwrap()
        .query_row("SELECT count(*) FROM event_people", [], |r| r.get(0))
        .unwrap()
}

/// R-19: events survive reopening, a pull replaces only its account's window, and the order is
/// by start.
#[test]
fn events_round_trip_and_replace_by_window() {
    let path = temp_db("round_trip");
    let store = SqliteTaskStore::open(&path).unwrap();
    store
        .replace(
            "google:work",
            utc(27, 0),
            utc(28, 0),
            &[event("google:work", "w", utc(27, 9))],
        )
        .unwrap();
    store
        .replace(
            "google:personal",
            utc(27, 0),
            utc(28, 0),
            &[
                event("google:personal", "b", utc(27, 15)),
                event("google:personal", "a", utc(27, 8)),
            ],
        )
        .unwrap();
    store
        .replace(
            "google:personal",
            utc(27, 0),
            utc(28, 0),
            &[event("google:personal", "c", utc(27, 10))],
        )
        .unwrap();
    drop(store);

    let store = SqliteTaskStore::open(&path).unwrap();
    let all = store.between(None, utc(27, 0), utc(28, 0)).unwrap();
    let ids: Vec<&str> = all.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(ids, ["w", "c"]);
    assert_eq!(all[1], event("google:personal", "c", utc(27, 10)));
    assert_eq!(
        store
            .between(Some("google:work"), utc(27, 0), utc(28, 0))
            .unwrap()
            .len(),
        1
    );
}

/// Spec 1291, AC-27 (R-53): no pop-ups and pop-ups Google did not tell of come back apart, in both
/// reads.
#[test]
fn no_popups_and_popups_not_known_are_kept_apart() {
    let store = SqliteTaskStore::open(&temp_db("popups")).unwrap();
    let with = |id: &str, popups| Event {
        popups,
        response: None,
        kind: None,
        ..event("google:work", id, utc(27, 9))
    };
    let events = [
        with("a", None),
        with("b", Some(Vec::new())),
        with("c", Some(vec![30])),
    ];
    let (from, to) = (utc(27, 0), utc(28, 0));
    store.replace("google:work", from, to, &events).unwrap();
    assert_eq!(store.between(None, from, to).unwrap(), events);
    let popups: Vec<_> = (store.events_overlapping(from, to).unwrap().into_iter())
        .map(|e| e.popups)
        .collect();
    assert_eq!(popups, events.map(|e| e.popups));
}

/// R-19, AC-9: retention deletes what ended before the cache's window (yesterday's local
/// midnight, here the 26th at 00:00) and what starts at or after its end.
#[test]
fn retention_deletes_outside_the_window() {
    let store = SqliteTaskStore::open(&temp_db("retention")).unwrap();
    let now = utc(27, 12);
    let far = now + Duration::days(9);
    store
        .replace(
            "google:work",
            utc(1, 0),
            far + Duration::days(1),
            &[
                event("google:work", "old", utc(25, 9)),
                event("google:work", "yesterday", utc(26, 13)),
                event("google:work", "soon", utc(29, 9)),
                event("google:work", "far", far),
            ],
        )
        .unwrap();
    assert_eq!(
        store.retain(utc(26, 0), now + Duration::days(8)).unwrap(),
        2
    );
    let ids: Vec<String> = store
        .between(None, utc(1, 0), far + Duration::days(1))
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(ids, ["yesterday", "soon"]);
}

/// R-12, AC-6: Disconnect deletes that account's events and leaves the others'.
#[test]
fn disconnect_deletes_the_accounts_events() {
    let store = SqliteTaskStore::open(&temp_db("disconnect")).unwrap();
    store
        .replace(
            "google:work",
            utc(27, 0),
            utc(28, 0),
            &[event("google:work", "w", utc(27, 9))],
        )
        .unwrap();
    store
        .replace(
            "google:personal",
            utc(27, 0),
            utc(28, 0),
            &[event("google:personal", "p", utc(27, 9))],
        )
        .unwrap();
    store.delete_account("google:work").unwrap();
    let left = store.between(None, utc(27, 0), utc(28, 0)).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].account, "google:personal");
}

/// Issue #353, AC-3: organiser and attendees come back with their event, address and name
/// apart and in order; a new pull of the window replaces them; they go with the event, by
/// retention or Disconnect, and leave no row behind.
#[test]
fn attendees_live_and_go_with_their_event() {
    let path = temp_db("attendees");
    let store = SqliteTaskStore::open(&path).unwrap();
    let mut changed = event("google:work", "w", utc(27, 9));
    store
        .replace(
            "google:work",
            utc(27, 0),
            utc(28, 0),
            &[event("google:work", "w", utc(27, 9))],
        )
        .unwrap();
    assert_eq!(people_rows(&path), 4);

    changed.organizer = None;
    changed.attendees = vec![mailbox(Some("new@example.test"), Some("New Guest"))];
    store
        .replace("google:work", utc(27, 0), utc(28, 0), &[changed.clone()])
        .unwrap();
    assert_eq!(
        store.between(None, utc(27, 0), utc(28, 0)).unwrap(),
        [changed]
    );
    assert_eq!(
        people_rows(&path),
        1,
        "the old people went with the old row"
    );

    store
        .replace(
            "google:personal",
            utc(1, 0),
            utc(30, 0),
            &[
                event("google:personal", "old", utc(20, 9)),
                event("google:personal", "p", utc(27, 9)),
            ],
        )
        .unwrap();
    assert_eq!(people_rows(&path), 9);
    assert_eq!(
        store
            .retain(utc(26, 0), utc(27, 12) + Duration::days(8))
            .unwrap(),
        1
    );
    assert_eq!(
        people_rows(&path),
        5,
        "retention took the old event's people"
    );
    store.delete_account("google:personal").unwrap();
    assert_eq!(
        people_rows(&path),
        1,
        "Disconnect took the account's people"
    );
}
