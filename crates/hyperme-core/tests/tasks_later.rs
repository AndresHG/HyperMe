//! "Later" in Today (#531, spec 92 R-10a): the open tasks dated after today, by day, so a task
//! saved for another day can be seen. Tests cite the AC-n of issue 531.

use hyperme_core::schedule::Zone;
use hyperme_core::tasks::{
    DayRules, Due, Group, Reminder, Status, Task, TaskId, order_later, order_today,
};
use time::{Date, Month, Time, UtcDateTime, UtcOffset};

/// UTC, for the days of reminders.
struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

/// Thursday 26 November 2026 is today.
fn day(d: u8) -> Date {
    Date::from_calendar_date(2026, Month::November, d).unwrap()
}
const THU: u8 = 26;

fn task(id: TaskId, title: &str) -> Task {
    Task::new(id, title, id * 10, day(THU))
}

fn planned(id: TaskId, title: &str, d: u8) -> Task {
    let mut t = task(id, title);
    t.day = Some(day(d));
    t
}

fn later(tasks: &[Task]) -> Vec<(String, Date)> {
    order_later(tasks, day(THU), 0, &Utc)
        .iter()
        .map(|l| (l.task.title.clone(), l.day))
        .collect()
}

/// AC-1, AC-4: open tasks planned after today are listed under their day, in day order; today's,
/// past, done and dropped tasks are not, and none of Later is in Today.
#[test]
fn later_lists_open_tasks_after_today_by_day() {
    let mut done = planned(5, "Done already", 28);
    done.status = Status::Done;
    done.finished_at = Some(1);
    let mut dropped = planned(6, "Dropped", 28);
    dropped.status = Status::Dropped;
    let tasks = vec![
        planned(1, "Monday's", 30),
        planned(2, "Tomorrow's", 27),
        planned(3, "Today's", THU),
        planned(4, "Yesterday's", 25),
        done,
        dropped,
        task(7, "No day, arrived today"),
        planned(8, "Saturday's", 28),
    ];

    assert_eq!(
        later(&tasks),
        [
            ("Tomorrow's".to_owned(), day(27)),
            ("Saturday's".to_owned(), day(28)),
            ("Monday's".to_owned(), day(30)),
        ]
    );
    let today = order_today(&tasks, day(THU), 0, 0, &DayRules::default());
    let in_today: Vec<&str> = today.lines.iter().map(|l| l.task.title.as_str()).collect();
    assert!(
        !in_today
            .iter()
            .any(|t| ["Tomorrow's", "Saturday's", "Monday's"].contains(t))
    );
}

/// AC-1: with no day, a later due date places the task (once it is no longer in Today as
/// arrived today); with both, the earlier one does. A due date of today or earlier keeps it in
/// Today only (AC-4).
#[test]
fn later_uses_the_earlier_of_day_and_due() {
    let due = |date: Date| Some(Due { date, time: None });
    let mut by_due = task(1, "Due Saturday");
    by_due.due = due(day(28));
    by_due.arrived_day = day(25);
    let mut arrived_today = task(5, "Due Saturday, said today");
    arrived_today.due = due(day(28));
    let mut due_first = planned(2, "Planned Monday, due Friday", 30);
    due_first.due = due(day(27));
    let mut day_first = planned(3, "Planned Friday, due Monday", 27);
    day_first.due = due(day(30));
    let mut due_today = planned(4, "Planned Monday, due today", 30);
    due_today.due = due(day(THU));

    assert_eq!(
        later(&[by_due, due_first, day_first, due_today, arrived_today]),
        [
            ("Planned Monday, due Friday".to_owned(), day(27)),
            ("Planned Friday, due Monday".to_owned(), day(27)),
            ("Due Saturday".to_owned(), day(28)),
        ]
    );
}

/// AC-3: within a day, tasks due at a time on that day come first by that time, then the rest
/// by creation.
#[test]
fn within_a_day_timed_due_tasks_come_first() {
    let at = |h: u8| {
        Some(Due {
            date: day(27),
            time: Some(Time::from_hms(h, 0, 0).unwrap()),
        })
    };
    let first = planned(1, "Created first", 27);
    let mut at_ten = planned(2, "Due at 10", 27);
    at_ten.due = at(10);
    let mut at_nine = planned(3, "Due at 9", 27);
    at_nine.due = at(9);
    let last = planned(4, "Created last", 27);

    let titles: Vec<String> = later(&[first, at_ten, at_nine, last])
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    assert_eq!(
        titles,
        ["Due at 9", "Due at 10", "Created first", "Created last"]
    );
}

/// AC-4: a later task still waiting on an open blocker is listed, with that blocker; a done
/// blocker is not named.
#[test]
fn a_waiting_later_task_names_its_open_blocker() {
    let blocker = planned(1, "Call the insurance", THU);
    let mut waiting = planned(2, "Send Ana the numbers", 27);
    waiting.blocked_by = vec![1];
    let mut done = planned(3, "Book the room", THU);
    done.status = Status::Done;
    let mut free = planned(4, "Print the slides", 27);
    free.blocked_by = vec![3];

    let tasks = [blocker, waiting, done, free];
    let lines = order_later(&tasks, day(THU), 0, &Utc);
    let on: Vec<Option<&str>> = lines
        .iter()
        .map(|l| l.on.map(|t| t.title.as_str()))
        .collect();
    assert_eq!(on, [Some("Call the insurance"), None]);
}

// --- Put off (specs/1291-alerts, slice 3) ----------------------------------------------------

const MINUTE: i64 = 60_000;

/// `h:m` on Thursday, in ms.
fn at(h: i64, m: i64) -> i64 {
    let midnight = day(THU).midnight().as_utc();
    midnight.unix_timestamp() * 1000 + (h * 60 + m) * MINUTE
}

fn off(id: TaskId, title: &str, at: i64) -> Task {
    let mut t = task(id, title);
    t.remind = Some(Reminder { at, local: None });
    t
}

/// AC-16 (R-30, R-33, R-34): a to-do put off is in Later, among the others by when it comes back;
/// from its minute on it leads Today, the latest first, until the day turns.
#[test]
fn put_off_is_in_later_then_first_in_today() {
    let mut friday = off(3, "Was Friday's", at(15, 30));
    friday.day = Some(day(27));
    let mut overdue = off(4, "Overdue", at(18, 0));
    overdue.due = Some(Due {
        date: day(25),
        time: None,
    });
    let mut due_today = task(5, "Due today");
    due_today.due = Some(Due {
        date: day(THU),
        time: None,
    });
    let tasks = [
        planned(1, "Tomorrow's", 27),
        off(2, "Friday at nine", at(33, 0)),
        friday,
        overdue,
        due_today,
    ];
    let lists = |now: i64| {
        let began = at(4, 0);
        let today = order_today(&tasks, day(THU), began, now, &DayRules::default());
        let today: Vec<_> = today.lines.iter().map(|l| l.task.title.clone()).collect();
        let later: Vec<_> = order_later(&tasks, day(THU), now, &Utc)
            .iter()
            .map(|l| l.task.title.clone())
            .collect();
        (today, later)
    };
    let titles = |t: &[&str]| t.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
    let shown = |today: &[&str], later: &[&str]| (titles(today), titles(later));
    assert_eq!(
        lists(at(15, 29)),
        shown(
            &["Due today"],
            &["Was Friday's", "Overdue", "Friday at nine", "Tomorrow's"]
        )
    );
    assert_eq!(
        lists(at(15, 30)),
        shown(
            &["Was Friday's", "Due today"],
            &["Overdue", "Friday at nine", "Tomorrow's"]
        )
    );
    assert_eq!(
        lists(at(18, 0)),
        shown(
            &["Overdue", "Was Friday's", "Due today"],
            &["Friday at nine", "Tomorrow's"]
        )
    );
    // The day after, what came back on Thursday is in its usual place.
    let friday = order_today(&tasks, day(27), at(28, 0), at(33, 0), &DayRules::default());
    let groups: Vec<_> = friday
        .lines
        .iter()
        .map(|l| (l.task.title.as_str(), l.group))
        .collect();
    assert_eq!(
        groups,
        [
            ("Friday at nine", Group::Back),
            ("Overdue", Group::Due),
            ("Due today", Group::Due),
            ("Tomorrow's", Group::Planned),
            ("Was Friday's", Group::Planned),
        ]
    );
}
