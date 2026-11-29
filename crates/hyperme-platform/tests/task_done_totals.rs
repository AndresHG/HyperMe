//! Spec 235, R-6: Insights reads tasks done from the task store's day log, not a copy.

use std::path::Path;

use hyperme_platform::task_store::{DayCounter, SqliteTaskStore};
use time::{Date, Month};

fn day(d: u8) -> Date {
    Date::from_calendar_date(2026, Month::November, d).unwrap()
}

/// AC-6 (R-6, R-8): tasks done this week and all time match the day log; other counters and
/// days before the week do not count toward the week.
#[test]
fn done_totals_read_the_day_log() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("task-done-totals");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let store = SqliteTaskStore::open(&dir.join("tasks.sqlite3")).unwrap();
    assert_eq!(store.done_totals(day(23)).unwrap(), (0, 0));
    store.count(day(10), DayCounter::Done, 4).unwrap();
    store.count(day(22), DayCounter::Done, 1).unwrap();
    store.count(day(23), DayCounter::Done, 2).unwrap();
    store.count(day(27), DayCounter::Done, 3).unwrap();
    store.count(day(27), DayCounter::Captured, 9).unwrap();
    assert_eq!(store.done_totals(day(23)).unwrap(), (5, 10));
}
