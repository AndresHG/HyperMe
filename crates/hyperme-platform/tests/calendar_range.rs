//! Slice A1 of specs/232-calendar: the Calendar section's read of a shown range from the events
//! cache and the task store (R-12, R-23). Read queries only; event titles are invented. Tests
//! cite `specs/232-calendar/spec.md`. Run the release bound with
//! `cargo test --release -p hyperme-platform --test calendar_range`.

use std::path::{Path, PathBuf};
use std::time::{Duration as Elapsed, Instant};

use hyperme_core::calendar::{self, View};
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{Event, EventStore};
use hyperme_core::tasks::{Due, Finish, NewTask, Source, Status, TaskStore};
use hyperme_platform::task_store::SqliteTaskStore;
use time::{Date, Duration, Month, Time, UtcDateTime, UtcOffset};

struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

fn temp_db(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("calendar_range")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("hyperme.sqlite3")
}

fn dec(d: u8) -> Date {
    Date::from_calendar_date(2026, Month::December, d).unwrap()
}

fn at(d: u8, h: u8, m: u8) -> UtcDateTime {
    UtcDateTime::new(dec(d), Time::from_hms(h, m, 0).unwrap())
}

fn event(id: &str, start: UtcDateTime, end: UtcDateTime) -> Event {
    Event {
        account: "google:work".to_owned(),
        id: id.to_owned(),
        calendar: None,
        title: format!("Invented {id}"),
        start,
        end,
        all_day: false,
        url: None,
        status: Some("confirmed".to_owned()),
        organizer: None,
        attendees: Vec::new(),
    }
}

fn task(title: &str, day: Option<Date>, due: Option<Due>) -> NewTask {
    NewTask {
        title: title.to_owned(),
        notes: None,
        day,
        due,
        source: Source::HyperMe,
        blocked_by: Vec::new(),
        created_at: 0,
        arrived_day: dec(1),
        check_date: false,
    }
}

/// R-12, design "The range model": the range read returns every event that overlaps the
/// range, also one that started the evening before and one of no length at its start, and no
/// event wholly outside it.
#[test]
fn events_overlapping_a_range() {
    let store = SqliteTaskStore::open(&temp_db("events")).unwrap();
    store
        .replace(
            "google:work",
            at(1, 0, 0),
            at(20, 0, 0),
            &[
                event("before", at(1, 9, 0), at(1, 10, 0)),
                event("ends-at-start", at(1, 23, 0), at(2, 0, 0)),
                event("overnight", at(1, 22, 0), at(2, 2, 0)),
                event("instant", at(2, 0, 0), at(2, 0, 0)),
                event("inside", at(3, 9, 0), at(3, 10, 0)),
                event("at-end", at(9, 0, 0), at(9, 1, 0)),
            ],
        )
        .unwrap();
    let (from, to) = calendar::utc_bounds(dec(2), dec(9), &Utc);
    let ids: Vec<String> = store
        .events_overlapping(from, to)
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(ids, ["overnight", "instant", "inside"]);
}

/// R-7, R-12: the range read returns the open and done tasks whose day is in the range, and
/// those with no day whose due day is; dropped tasks and tasks planned outside the range are
/// left out even when due inside it.
#[tokio::test]
async fn tasks_shown_in_a_range() {
    let store = SqliteTaskStore::open(&temp_db("tasks")).unwrap();
    let due = |d: u8| {
        Some(Due {
            date: dec(d),
            time: None,
        })
    };
    store
        .add(task("Planned", Some(dec(3)), None))
        .await
        .unwrap();
    store.add(task("Due only", None, due(4))).await.unwrap();
    store
        .add(task("Planned before, due inside", Some(dec(1)), due(4)))
        .await
        .unwrap();
    store
        .add(task("Next week", Some(dec(10)), None))
        .await
        .unwrap();
    store.add(task("No day", None, None)).await.unwrap();
    let done = store.add(task("Done", Some(dec(5)), None)).await.unwrap();
    store.finish(done, Finish::Done, 1).await.unwrap();
    let dropped = store
        .add(task("Dropped", Some(dec(5)), None))
        .await
        .unwrap();
    store.finish(dropped, Finish::Dropped, 1).await.unwrap();

    let titles: Vec<String> = store
        .tasks_on_days(dec(2), dec(9))
        .unwrap()
        .into_iter()
        .map(|t| t.title)
        .collect();
    assert_eq!(titles, ["Planned", "Due only", "Done"]);
}

/// AC-11 (R-23): reading a week of 1,000 events and 10,000 tasks from SQLite (with 40,000 more
/// tasks on other days) and laying it out takes under 20 ms in a release build. A debug build gets a generous bound, so CI still
/// catches a slow query.
#[tokio::test]
async fn a_busy_range_reads_fast() {
    let store = SqliteTaskStore::open(&temp_db("speed")).unwrap();
    let (from, to) = calendar::range(View::Week, dec(2));
    let (start, end) = calendar::utc_bounds(from, to, &Utc);
    let events: Vec<Event> = (0..1_000)
        .map(|n| {
            let begins = start + Duration::minutes(n * 10);
            event(&format!("e{n}"), begins, begins + Duration::minutes(45))
        })
        .collect();
    store.replace("google:work", start, end, &events).unwrap();
    for n in 0..10_000u32 {
        let day = from + Duration::days(i64::from(n % 7));
        let due = (n % 3 == 0).then(|| Due {
            date: day,
            time: Some(Time::from_hms((n % 24) as u8, 0, 0).unwrap()),
        });
        store
            .add(task(&format!("Invented task {n}"), Some(day), due))
            .await
            .unwrap();
    }
    // Four times as many on other days, half planned and half with only a due date, as a store
    // that has kept a few years of tasks; a query that reads the whole table shows up as slow.
    for n in 0..40_000u32 {
        let away = i64::from(n % 300) + 1;
        let day = if n % 2 == 0 {
            from - Duration::days(away)
        } else {
            to + Duration::days(away)
        };
        let (planned, due) = if n % 4 < 2 {
            (Some(day), None)
        } else {
            (
                None,
                Some(Due {
                    date: day,
                    time: None,
                }),
            )
        };
        store
            .add(task(&format!("Invented task away {n}"), planned, due))
            .await
            .unwrap();
    }

    let mut times: Vec<Elapsed> = (0..5)
        .map(|_| {
            let began = Instant::now();
            let events = store.events_overlapping(start, end).unwrap();
            let tasks = store.tasks_on_days(from, to).unwrap();
            let days = calendar::layout(from, to, &events, &tasks, at(3, 12, 0), &Utc);
            let took = began.elapsed();
            assert_eq!(events.len(), 1_000);
            assert_eq!(tasks.len(), 10_000);
            assert_eq!(days.len(), 7);
            took
        })
        .collect();
    times.sort();
    let median = times[times.len() / 2];
    let bound = if cfg!(debug_assertions) {
        Elapsed::from_millis(400)
    } else {
        Elapsed::from_millis(20)
    };
    eprintln!("calendar range read: median {median:?} (bound {bound:?})");
    assert!(median < bound, "median {median:?}, bound {bound:?}");
}

/// AC-11, #474: on data shaped like the AC-11 week, with done, dropped and mirrored tasks,
/// notes and due times, the range read returns exactly the tasks R-7 and R-12 name, field for
/// field, oldest first: each as `task` reads it on its own, which shares no SQL with it.
#[tokio::test]
async fn range_read_matches_the_tasks_one_by_one() {
    let store = SqliteTaskStore::open(&temp_db("same")).unwrap();
    let (from, to) = calendar::range(View::Week, dec(2));
    let mut ids = Vec::new();
    for n in 0..3_000u32 {
        let away = i64::from(n % 20) - 7;
        let day = from + Duration::days(away);
        let planned = (n % 5 != 0).then_some(day);
        let due = (n % 3 == 0).then(|| Due {
            date: from + Duration::days(i64::from(n % 11) - 2),
            time: (n % 2 == 0).then(|| Time::from_hms((n % 24) as u8, 30, 0).unwrap()),
        });
        let mut new = task(&format!("Invented task {n}"), planned, due);
        new.notes = (n % 4 == 0).then(|| format!("Invented notes {n}"));
        if n % 7 == 0 {
            new.source = Source::Mirror {
                name: "issues".to_owned(),
                account: Some("invented".to_owned()),
                reference: format!("r{n}"),
                url: Some(format!("https://example.com/{n}")),
                untrusted: n % 2 == 0,
            };
        }
        let id = store.add(new).await.unwrap();
        match n % 6 {
            1 => store.finish(id, Finish::Done, 1).await.unwrap(),
            2 => store.finish(id, Finish::Dropped, 1).await.unwrap(),
            _ => {}
        }
        ids.push(id);
    }
    let in_range = |d: Date| d >= from && d < to;
    let mut expected = Vec::new();
    for id in ids {
        let t = store.task(id).await.unwrap().unwrap();
        let shown = t.status != Status::Dropped
            && match t.day {
                Some(day) => in_range(day),
                None => t.due.is_some_and(|d| in_range(d.date)),
            };
        if shown {
            expected.push(t);
        }
    }
    assert!(expected.len() > 500);
    assert_eq!(store.tasks_on_days(from, to).unwrap(), expected);
}
