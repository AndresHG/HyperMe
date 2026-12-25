//! Open tasks with no day that arrived before today stay in Today until done or dropped (#737,
//! owner, 9 December 2026). Tests cite the AC-n of issue 737.

use hyperme_core::schedule::Zone;
use hyperme_core::tasks::{
    DayRules, Due, Group, Status, Task, TaskId, order_later, order_today, roll_over,
};
use time::{Date, Month, Time, UtcDateTime, UtcOffset};

/// UTC, for the days of reminders.
struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

/// Monday 23 to Friday 27 November 2026; Thursday is today.
fn day(d: u8) -> Date {
    Date::from_calendar_date(2026, Month::November, d).unwrap()
}
const MON: u8 = 23;
const WED: u8 = 25;
const THU: u8 = 26;
const FRI: u8 = 27;
const THU_BEGAN: i64 = 1_000_000;

/// An open task with no day that arrived on day `d`, created in id order.
fn arrived(id: TaskId, title: &str, d: u8) -> Task {
    Task::new(id, title, id * 10, day(d))
}

fn titles(tasks: &[Task]) -> Vec<String> {
    order_today(tasks, day(THU), THU_BEGAN, THU_BEGAN, &DayRules::default())
        .lines
        .iter()
        .map(|l| l.task.title.clone())
        .collect()
}

/// AC-1: an undated open task from Monday or Wednesday is still in Thursday's Today.
#[test]
fn an_undated_task_from_an_earlier_day_stays_in_today() {
    let tasks = vec![
        arrived(1, "Reply from Monday", MON),
        arrived(2, "Reply from Wednesday", WED),
    ];
    assert_eq!(
        titles(&tasks),
        vec!["Reply from Monday", "Reply from Wednesday"]
    );
}

/// AC-1, AC-5: once done or dropped it leaves Today, as before.
#[test]
fn a_finished_undated_task_leaves_today() {
    let mut done = arrived(1, "Done", MON);
    done.status = Status::Done;
    done.finished_at = Some(THU_BEGAN - 1);
    let mut dropped = arrived(2, "Dropped", WED);
    dropped.status = Status::Dropped;
    dropped.finished_at = Some(THU_BEGAN - 1);
    assert!(titles(&[done, dropped]).is_empty());
}

/// AC-3: such a task is never in Later, so no task is in both lists; an undated task due on a
/// later day is still in Later, not in Today.
#[test]
fn later_is_unchanged() {
    let from_monday = arrived(1, "Reply from Monday", MON);
    let mut due_friday = arrived(2, "Due Friday", MON);
    due_friday.due = Some(Due {
        date: day(FRI),
        time: None,
    });
    let tasks = vec![from_monday, due_friday];

    let later: Vec<&str> = order_later(&tasks, day(THU), 0, &Utc)
        .iter()
        .map(|l| l.task.title.as_str())
        .collect();
    assert_eq!(later, vec!["Due Friday"]);
    assert_eq!(titles(&tasks), vec!["Reply from Monday"]);
}

/// AC-4, AC-5: older undated tasks sit in the last group with today's arrivals, oldest first,
/// below due, planned and rolled-over tasks, which keep their order.
#[test]
fn older_undated_tasks_come_last_oldest_first() {
    let from_monday = arrived(1, "Reply from Monday", MON);
    let from_wednesday = arrived(2, "Reply from Wednesday", WED);
    let mut due = arrived(3, "Due today", THU);
    due.due = Some(Due {
        date: day(THU),
        time: Some(Time::from_hms(16, 0, 0).unwrap()),
    });
    let mut planned = arrived(4, "Planned", THU);
    planned.day = Some(day(THU));
    let mut rolled = arrived(5, "Rolled over", WED);
    rolled.day = Some(day(WED));
    rolled.rolled = 1;
    let new_today = arrived(6, "Arrived today", THU);
    let tasks = vec![new_today, rolled, planned, due, from_wednesday, from_monday];

    let today = order_today(&tasks, day(THU), THU_BEGAN, THU_BEGAN, &DayRules::default());
    let got: Vec<(&str, Group)> = today
        .lines
        .iter()
        .map(|l| (l.task.title.as_str(), l.group))
        .collect();
    assert_eq!(
        got,
        vec![
            ("Due today", Group::Due),
            ("Planned", Group::Planned),
            ("Rolled over", Group::RolledOver),
            ("Reply from Monday", Group::Arrived),
            ("Reply from Wednesday", Group::Arrived),
            ("Arrived today", Group::Arrived),
        ]
    );
}

/// AC-5: roll-over still counts only dated tasks; an undated task's count stays 0.
#[test]
fn roll_over_does_not_count_undated_tasks() {
    let mut tasks = vec![arrived(1, "Reply from Monday", MON)];
    assert!(roll_over(&mut tasks, day(THU)).is_empty());
    assert_eq!(tasks[0].rolled, 0);
}

/// Issue 740 AC-1: an undated task with no due date whose arrival day is after today (the Mac's
/// zone moved west after it came in) is in Today's last group and not in Later; an undated task
/// due on a later day that also arrived "tomorrow" stays in Later only. No task is in both.
#[test]
fn issue740_ac1_a_task_that_arrived_after_today_is_in_one_list() {
    let from_friday = arrived(1, "Arrived Friday", FRI);
    let mut due_friday = arrived(2, "Due Friday, arrived Friday", FRI);
    due_friday.due = Some(Due {
        date: day(FRI),
        time: None,
    });
    let tasks = vec![from_friday, due_friday];

    let today = order_today(&tasks, day(THU), THU_BEGAN, THU_BEGAN, &DayRules::default());
    let got: Vec<(&str, Group)> = today
        .lines
        .iter()
        .map(|l| (l.task.title.as_str(), l.group))
        .collect();
    assert_eq!(got, vec![("Arrived Friday", Group::Arrived)]);
    let later: Vec<&str> = order_later(&tasks, day(THU), 0, &Utc)
        .iter()
        .map(|l| l.task.title.as_str())
        .collect();
    assert_eq!(later, vec!["Due Friday, arrived Friday"]);
}
