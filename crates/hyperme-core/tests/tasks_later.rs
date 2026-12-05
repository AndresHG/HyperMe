//! "Later" in Today (#531, spec 92 R-10a): the open tasks dated after today, by day, so a task
//! saved for another day can be seen. Tests cite the AC-n of issue 531.

use hyperme_core::tasks::{DayRules, Due, Status, Task, TaskId, order_later, order_today};
use time::{Date, Month, Time};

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
    order_later(tasks, day(THU))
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
    let today = order_today(&tasks, day(THU), 0, &DayRules::default());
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
    let lines = order_later(&tasks, day(THU));
    let on: Vec<Option<&str>> = lines
        .iter()
        .map(|l| l.on.map(|t| t.title.as_str()))
        .collect();
    assert_eq!(on, [Some("Call the insurance"), None]);
}
