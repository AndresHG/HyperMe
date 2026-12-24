//! Slice A1 of specs/232-calendar: the Calendar section's read of a shown range from the events
//! cache and the task store (R-12, R-23). Read queries only; event titles are invented. Tests
//! cite `specs/232-calendar/spec.md`. Run the release bound with
//! `cargo test --release -p hyperme-platform --test calendar_range`.

use std::path::{Path, PathBuf};
use std::time::{Duration as Elapsed, Instant};

use hyperme_core::calendar::{self, View};
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{Event, EventStore};
use hyperme_core::tasks::{Due, Finish, NewTask, Source, Status, Task, TaskStore};
use hyperme_platform::task_store::SqliteTaskStore;
use time::{Date, Duration, Month, Time, UtcDateTime, UtcOffset};

struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

fn db_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("calendar_range")
        .join(name)
        .join("hyperme.sqlite3")
}

fn temp_db(name: &str) -> PathBuf {
    let path = db_path(name);
    let dir = path.parent().unwrap();
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    path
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
        popups: None,
        response: None,
        kind: None,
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

/// The AC-11 test week in a new store named `name`: 1,000 events and 10,000 tasks in the week
/// of 2 December, and 40,000 tasks on other days. Returns the store, the week's local days and
/// its UTC bounds.
async fn busy_week(name: &str) -> (SqliteTaskStore, (Date, Date), (UtcDateTime, UtcDateTime)) {
    let store = SqliteTaskStore::open(&temp_db(name)).unwrap();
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
    (store, (from, to), (start, end))
}

/// AC-11 (R-23): reading a week of 1,000 events and 10,000 tasks from SQLite (with 40,000 more
/// tasks on other days) and laying it out takes under 20 ms in a release build. A debug build gets a generous bound, so CI still
/// catches a slow query.
#[tokio::test]
async fn a_busy_range_reads_fast() {
    let (store, (from, to), (start, end)) = busy_week("speed").await;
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

/// The task columns of the task store, in its order, for the A/B harness below.
const TASK_COLUMNS: &str = "id, title, notes, status, day, due_date, due_time, source, \
     source_account, source_ref, source_url, created_at, arrived_day, rolled, finished_at, \
     check_date, source_untrusted";

/// The `tasks_on_days` of master at 750958e, before #474: a scan of the whole table (forced
/// with `NOT INDEXED`, since the index now exists), every column copied, then parsed.
fn tasks_on_days_before_474(db: &rusqlite::Connection, from: Date, to: Date) -> Vec<Task> {
    let date = |t: &str| {
        let mut p = t.splitn(3, '-').map(|n| n.parse::<i32>().unwrap());
        let (y, m, d) = (p.next().unwrap(), p.next().unwrap(), p.next().unwrap());
        Date::from_calendar_date(y, Month::try_from(m as u8).unwrap(), d as u8).unwrap()
    };
    let clock = |t: &str| {
        let (h, m) = t.split_once(':').unwrap();
        Time::from_hms(h.parse().unwrap(), m.parse().unwrap(), 0).unwrap()
    };
    let mut query = db
        .prepare(&format!(
            "SELECT {TASK_COLUMNS} FROM task NOT INDEXED
             WHERE status != 'dropped'
               AND (day >= ?1 AND day < ?2
                    OR day IS NULL AND due_date >= ?1 AND due_date < ?2)
             ORDER BY id"
        ))
        .unwrap();
    type Raw = (
        (
            i64,
            String,
            Option<String>,
            String,
            Option<String>,
            Option<String>,
        ),
        (
            Option<String>,
            String,
            Option<String>,
            Option<String>,
            Option<String>,
        ),
        (i64, String, u32, Option<i64>, bool, bool),
    );
    let raw: Vec<Raw> = query
        .query_map([before_474_day(from), before_474_day(to)], |r| {
            Ok((
                (
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ),
                (r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?),
                (
                    r.get(11)?,
                    r.get(12)?,
                    r.get(13)?,
                    r.get(14)?,
                    r.get(15)?,
                    r.get(16)?,
                ),
            ))
        })
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    raw.into_iter()
        .map(
            |(
                (id, title, notes, status, day, due_date),
                (due_time, source, account, reference, url),
                (created_at, arrived, rolled, finished_at, check_date, untrusted),
            )| Task {
                id,
                title,
                notes,
                status: match status.as_str() {
                    "open" => Status::Open,
                    "done" => Status::Done,
                    _ => Status::Dropped,
                },
                day: day.as_deref().map(date),
                due: due_date.map(|d| Due {
                    date: date(&d),
                    time: due_time.as_deref().map(clock),
                }),
                remind: None,
                source: if source == "hyperme" {
                    Source::HyperMe
                } else {
                    Source::Mirror {
                        name: source,
                        account,
                        reference: reference.unwrap_or_default(),
                        url,
                        untrusted,
                    }
                },
                created_at,
                arrived_day: date(&arrived),
                rolled,
                finished_at,
                blocked_by: Vec::new(),
                check_date,
            },
        )
        .collect()
}

/// Median and minimum of `runs` timings of `f`.
fn timed(runs: usize, mut f: impl FnMut() -> usize) -> (Elapsed, Elapsed) {
    let mut times: Vec<Elapsed> = (0..runs)
        .map(|_| {
            let began = Instant::now();
            assert!(f() > 0);
            began.elapsed()
        })
        .collect();
    times.sort();
    (times[runs / 2], times[0])
}

/// #474: the A/B harness behind `docs/results/2026-12-04-tasks-on-days.md`. On the AC-11 week
/// it checks that the read before #474 and `tasks_on_days` return the same tasks, prints the
/// query plans, times each step 101 times, then times the whole range read 201 times with the
/// two versions alternated, so both see the same load. Run it with
/// `cargo test --release -p hyperme-platform --test calendar_range -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "timing harness, run by hand in release"]
async fn range_read_before_and_after_474() {
    let (store, (from, to), (start, end)) = busy_week("ab").await;
    let db = rusqlite::Connection::open(db_path("ab")).unwrap();
    let now = at(3, 12, 0);
    let before = tasks_on_days_before_474(&db, from, to);
    assert_eq!(before.len(), 10_000);
    assert_eq!(before, store.tasks_on_days(from, to).unwrap());

    let (f, t) = (before_474_day(from), before_474_day(to));
    let filter = "WHERE status != 'dropped'
                    AND (day >= ?1 AND day < ?2 OR day IS NULL AND due_date >= ?1 AND due_date < ?2)";
    let scan = format!("SELECT {TASK_COLUMNS} FROM task NOT INDEXED {filter} ORDER BY id");
    let or_indexed = format!("SELECT {TASK_COLUMNS} FROM task {filter} ORDER BY id");
    // The query of `tasks_on_days` since #474, copied so its SQL can be timed alone.
    let by_ids = format!(
        "SELECT {TASK_COLUMNS} FROM task
         WHERE id IN (SELECT id FROM task WHERE day >= ?1 AND day < ?2
                      UNION ALL
                      SELECT id FROM task WHERE day IS NULL AND due_date >= ?1 AND due_date < ?2)
           AND status != 'dropped'
         ORDER BY id"
    );
    let step = |q: &str| {
        let mut query = db.prepare(q).unwrap();
        let mut rows = query.query([&f, &t]).unwrap();
        let mut n = 0;
        while rows.next().unwrap().is_some() {
            n += 1;
        }
        n
    };
    for (label, q) in [
        ("before (scan)", &scan),
        ("OR with the index", &or_indexed),
        ("after (ids)", &by_ids),
    ] {
        let mut plan = db.prepare(&format!("EXPLAIN QUERY PLAN {q}")).unwrap();
        let plan: Vec<String> = plan
            .query_map([&f, &t], |r| r.get(3))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        eprintln!("plan, {label}: {plan:?}");
    }

    let events = store.events_overlapping(start, end).unwrap();
    let tasks = store.tasks_on_days(from, to).unwrap();
    let report = |label: &str, (median, min): (Elapsed, Elapsed)| {
        eprintln!("{label:46} median {median:>9.2?}  min {min:>9.2?}");
    };
    report(
        "SQL before: scan, step 10,000 rows",
        timed(101, || step(&scan)),
    );
    report(
        "SQL, OR with the index: step rows",
        timed(101, || step(&or_indexed)),
    );
    report(
        "SQL after: ids from the index, step rows",
        timed(101, || step(&by_ids)),
    );
    report(
        "tasks_on_days before #474",
        timed(101, || tasks_on_days_before_474(&db, from, to).len()),
    );
    report(
        "tasks_on_days after #474",
        timed(101, || store.tasks_on_days(from, to).unwrap().len()),
    );
    report(
        "events_overlapping",
        timed(101, || store.events_overlapping(start, end).unwrap().len()),
    );
    report(
        "calendar::layout",
        timed(101, || {
            calendar::layout(from, to, &events, &tasks, now, &Utc).len()
        }),
    );

    let (mut old, mut new) = (Vec::new(), Vec::new());
    for _ in 0..201 {
        for before in [true, false] {
            let began = Instant::now();
            let events = store.events_overlapping(start, end).unwrap();
            let tasks = if before {
                tasks_on_days_before_474(&db, from, to)
            } else {
                store.tasks_on_days(from, to).unwrap()
            };
            let days = calendar::layout(from, to, &events, &tasks, now, &Utc);
            let took = began.elapsed();
            assert_eq!((events.len(), tasks.len(), days.len()), (1_000, 10_000, 7));
            if before {
                old.push(took)
            } else {
                new.push(took)
            }
        }
    }
    for (label, times) in [
        ("whole read before #474 (201, alternated)", &mut old),
        ("whole read after #474 (201, alternated)", &mut new),
    ] {
        times.sort();
        report(label, (times[100], times[0]));
    }
}

fn before_474_day(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
}
