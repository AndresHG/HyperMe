//! The Calendar section's range model (specs/232-calendar, design.md, "The range model"):
//! events and tasks by local day, their order, overlap columns, the current-time line and week
//! maths. Pure and portable: callers pass the events (from the cache or a fetched range), the
//! tasks, `now` and the zone. Tasks are placed by their day only, never tied to an event (R-7).

use std::collections::HashSet;

use time::{Date, Duration, OffsetDateTime, Time, UtcDateTime};

use crate::schedule::Zone;
use crate::sync::{Event, local_day, local_midnight};
use crate::tasks::{Status, Task};

/// Minutes in a day on the wall clock; the grid runs from 0 to this.
pub const DAY_MINUTES: u16 = 24 * 60;
/// A task with a due time is laid out as an item this long (design.md).
pub const TASK_MINUTES: u16 = 30;
/// The grid opens at 07:00 unless an item starts earlier (R-3).
pub const OPENING_MINUTE: u16 = 7 * 60;

/// The section's two views (R-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Day,
    Week,
}

/// The Monday of `day`'s week (R-3: Monday first).
pub fn week_start(day: Date) -> Date {
    day - Duration::days(i64::from(day.weekday().number_days_from_monday()))
}

/// The local days a view of `day` shows, as `[from, to)`.
pub fn range(view: View, day: Date) -> (Date, Date) {
    match view {
        View::Day => (day, day + Duration::days(1)),
        View::Week => {
            let from = week_start(day);
            (from, from + Duration::weeks(1))
        }
    }
}

/// The day `by` days (Day) or weeks (Week) from `day` (R-11).
pub fn step(view: View, day: Date, by: i64) -> Date {
    match view {
        View::Day => day + Duration::days(by),
        View::Week => day + Duration::weeks(by),
    }
}

/// Local midnight of `from` and of `to`, as UTC: the bounds a store or fetch is read with.
pub fn utc_bounds(from: Date, to: Date, zone: &dyn Zone) -> (UtcDateTime, UtcDateTime) {
    (
        local_midnight(from, zone).to_utc(),
        local_midnight(to, zone).to_utc(),
    )
}

/// What a timed item on the grid is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Event(Event),
    Task(Task),
}

/// A timed item on one day's grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timed {
    pub entry: Entry,
    /// Minutes from local midnight on the wall clock, cut at the day's edges.
    pub start: u16,
    pub end: u16,
    /// Its column among the items it overlaps, and how many columns they share.
    pub column: usize,
    pub columns: usize,
    /// An event that has ended (R-5). Tasks are never marked past.
    pub past: bool,
}

/// One day of the shown range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    pub day: Date,
    /// All-day events, by start then title.
    pub all_day: Vec<Event>,
    /// Open and done tasks without a due time on this day, in the order given.
    pub tasks: Vec<Task>,
    /// Events and tasks with a due time, by start, longer first.
    pub timed: Vec<Timed>,
    /// The current-time line, in minutes, only on today (R-5).
    pub now: Option<u16>,
}

fn local(at: UtcDateTime, zone: &dyn Zone) -> OffsetDateTime {
    at.to_offset(zone.offset_at(at))
}

fn minute_of(time: Time) -> u16 {
    u16::from(time.hour()) * 60 + u16::from(time.minute())
}

/// The first and last local day an item from `start` to `end` covers: an end at midnight
/// belongs to the day before; an item of no length is on its start's day.
fn days_covered(start: OffsetDateTime, end: OffsetDateTime) -> (Date, Date) {
    let first = start.date();
    let last = if end <= start {
        first
    } else if end.time() == Time::MIDNIGHT {
        end.date() - Duration::days(1)
    } else {
        end.date()
    };
    (first, last.max(first))
}

/// The day a task shows on: its planned day, else its due day (R-7). Dropped tasks show
/// nowhere.
fn task_day(task: &Task) -> Option<Date> {
    if task.status == Status::Dropped {
        return None;
    }
    task.day.or(task.due.map(|d| d.date))
}

/// Lays out `[from, to)`: one [`Day`] per local day with its all-day events, tasks and timed
/// items in overlap columns. Cancelled events and dropped tasks are left out; an event seen
/// twice (same account and id) shows once.
pub fn layout(
    from: Date,
    to: Date,
    events: &[Event],
    tasks: &[Task],
    now: UtcDateTime,
    zone: &dyn Zone,
) -> Vec<Day> {
    let today = local_day(now, zone);
    let now_minute = minute_of(local(now, zone).time());
    let mut days: Vec<Day> = Vec::new();
    let mut day = from;
    while day < to {
        days.push(Day {
            day,
            all_day: Vec::new(),
            tasks: Vec::new(),
            timed: Vec::new(),
            now: (day == today).then_some(now_minute),
        });
        day += Duration::days(1);
    }
    let index = |day: Date| -> Option<usize> {
        (day >= from && day < to).then(|| (day - from).whole_days() as usize)
    };

    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    for event in events {
        if event.status.as_deref() == Some("cancelled")
            || !seen.insert((event.account.as_str(), event.id.as_str()))
        {
            continue;
        }
        let (start, end) = (local(event.start, zone), local(event.end, zone));
        let (first, last) = days_covered(start, end);
        let mut day = first.max(from);
        while day <= last && day < to {
            let Some(at) = index(day) else { break };
            if event.all_day {
                days[at].all_day.push(event.clone());
            } else {
                let begin = if start.date() < day {
                    0
                } else {
                    minute_of(start.time())
                };
                let finish = if end.date() > day {
                    DAY_MINUTES
                } else {
                    minute_of(end.time())
                };
                // An event that ends at or before its start (no length, or a bad answer) sits
                // at its start minute with no length on its start's day (`days_covered`);
                // `place_columns` still gives it a minute of room.
                let past = day < today || (day == today && finish <= now_minute);
                days[at].timed.push(Timed {
                    entry: Entry::Event(event.clone()),
                    start: begin,
                    end: finish.max(begin),
                    column: 0,
                    columns: 1,
                    past,
                });
            }
            day += Duration::days(1);
        }
    }

    for task in tasks {
        let Some(at) = task_day(task).and_then(index) else {
            continue;
        };
        match task.due {
            Some(due) if due.date == days[at].day && due.time.is_some() => {
                let start = due.time.map(minute_of).unwrap_or(0);
                days[at].timed.push(Timed {
                    entry: Entry::Task(task.clone()),
                    start,
                    end: (start + TASK_MINUTES).min(DAY_MINUTES),
                    column: 0,
                    columns: 1,
                    past: false,
                });
            }
            _ => days[at].tasks.push(task.clone()),
        }
    }

    for day in &mut days {
        day.all_day
            .sort_by(|a, b| (a.start, &a.title, &a.id).cmp(&(b.start, &b.title, &b.id)));
        place_columns(&mut day.timed);
    }
    days
}

/// Sorts by start, longer first, and gives each item the first free column of its cluster
/// (items that overlap, directly or through others); every item of a cluster gets the
/// cluster's column count.
fn place_columns(timed: &mut [Timed]) {
    timed.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then(b.end.cmp(&a.end))
            .then_with(|| key(a).cmp(&key(b)))
    });
    // An item of no length still takes a minute of room, so it never hides under another.
    let end = |t: &Timed| t.end.max(t.start + 1);
    let mut cluster_start = 0;
    let mut cluster_end = 0;
    let mut column_ends: Vec<u16> = Vec::new();
    for i in 0..timed.len() {
        if timed[i].start >= cluster_end {
            for item in &mut timed[cluster_start..i] {
                item.columns = column_ends.len();
            }
            cluster_start = i;
            cluster_end = 0;
            column_ends.clear();
        }
        let column = match column_ends.iter().position(|&e| e <= timed[i].start) {
            Some(free) => free,
            None => {
                column_ends.push(0);
                column_ends.len() - 1
            }
        };
        column_ends[column] = end(&timed[i]);
        timed[i].column = column;
        cluster_end = cluster_end.max(end(&timed[i]));
    }
    let columns = column_ends.len().max(1);
    for item in &mut timed[cluster_start..] {
        item.columns = columns;
    }
}

/// A stable tie-break: events before tasks, then by title and id.
fn key(t: &Timed) -> (u8, &str, &str, i64) {
    match &t.entry {
        Entry::Event(e) => (0, e.title.as_str(), e.id.as_str(), 0),
        Entry::Task(task) => (1, task.title.as_str(), "", task.id),
    }
}

/// The minute the grid opens at: 07:00, or the earliest timed item of the range (R-3).
pub fn opening_minute(days: &[Day]) -> u16 {
    days.iter()
        .flat_map(|d| d.timed.iter().map(|t| t.start))
        .fold(OPENING_MINUTE, u16::min)
}
