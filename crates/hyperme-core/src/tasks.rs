//! HyperMe's own task list: the types, the day and due rules, the order of Today, roll-over,
//! the dependency rules and the [`TaskStore`] trait (specs/92-daily-tasks, design.md).
//!
//! Pure logic: no clock and no store; a function that needs the time or the zone is given it. Days and due dates are local civil dates,
//! because "Friday" means Friday wherever the Mac is; the platform turns instants into local
//! times and passes them in. Finish and creation times are Unix ms, as the store keeps them.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::future::Future;

use time::{Date, PlainDateTime, SignedDuration, Time, UtcDateTime, Weekday};

use crate::schedule::{Zone, local_instant};
use crate::traits::Error;

/// Identifies one task in the store.
pub type TaskId = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Open,
    Done,
    Dropped,
}

/// Where a task came from (R-1). A mirrored item keeps a link back to its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Added in HyperMe itself.
    HyperMe,
    /// Mirrors an item from a connected source: a GitHub issue, a calendar event, a mail.
    Mirror {
        /// The source: `github`, `calendar`, `gmail`.
        name: String,
        /// Which account, for one profile with several.
        account: Option<String>,
        /// The item's id at the source.
        reference: String,
        url: Option<String>,
        /// The title came from outside and goes to a model only as data (#389). Set by a pull
        /// whose preset says `untrusted = true`, and stored, so it holds whatever the switches
        /// say and whether or not the preset is loaded. Chat's `day_context` wraps every mirror
        /// title whatever the mark says; the mark is for other places a title may reach a model.
        untrusted: bool,
    },
}

/// A hard deadline: a local date, and optionally a local time (T-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Due {
    pub date: Date,
    pub time: Option<Time>,
}

/// When a put-off to-do comes back (specs/1291-alerts, R-4, R-20 to R-23). Ahead of now, the to-do
/// is put off; past, it is back, and leads today's list until the day turns (R-33).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Reminder {
    /// Unix ms.
    pub at: i64,
    /// The local day and hour it was given as, which it keeps when the zone moves; `None` for a
    /// length ("in 30 minutes"), which keeps its instant (R-15).
    pub local: Option<PlainDateTime>,
}

impl Reminder {
    /// A length from `now`.
    pub fn after(now: UtcDateTime, length: SignedDuration) -> Reminder {
        Reminder {
            at: unix_ms(now + length),
            local: None,
        }
    }

    /// A day and an hour in `zone`; a day with no hour means 9:00 (R-22), unless the caller has the
    /// one of the setting ([`DayRules::no_hour`]).
    pub fn on(day: Date, time: Option<Time>, zone: &dyn Zone) -> Reminder {
        let time = time.unwrap_or(DayRules::default().no_hour);
        Reminder {
            at: unix_ms(local_instant(day, time, zone)),
            local: Some(day.with_time(time)),
        }
    }

    /// Still to come at `now_ms`: its to-do is put off.
    pub fn is_ahead(&self, now_ms: i64) -> bool {
        self.at > now_ms
    }

    /// The instant, to the ms.
    pub fn instant(&self) -> UtcDateTime {
        UtcDateTime::UNIX_EPOCH + SignedDuration::milliseconds(self.at)
    }

    /// The local day and hour it comes at in `zone`.
    pub fn local_in(&self, zone: &dyn Zone) -> PlainDateTime {
        let at = self.instant();
        let local = at.to_offset(zone.offset_at(at));
        local.date().with_time(local.time())
    }
}

/// `at` as the store keeps it.
fn unix_ms(at: UtcDateTime) -> i64 {
    (at - UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64
}

/// One item on the list (R-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub title: String,
    pub notes: Option<String>,
    pub status: Status,
    /// The local day the user plans to do it.
    pub day: Option<Date>,
    pub due: Option<Due>,
    /// When it was put off to, ahead or past; kept once it has come.
    pub remind: Option<Reminder>,
    pub source: Source,
    /// Unix ms.
    pub created_at: i64,
    /// The day it showed up, for Today and the "new" mark.
    pub arrived_day: Date,
    /// How many day starts found it open with its day in the past (R-13).
    pub rolled: u32,
    /// Unix ms, when done or dropped.
    pub finished_at: Option<i64>,
    /// The tasks this one waits for. The first open one is shown under "Waiting on"; the
    /// SQLite store lists them oldest first.
    pub blocked_by: Vec<TaskId>,
    /// Saved by voice while offline, with the spoken words as its title and no date read from
    /// them: Today marks it "check the date" (specs/27-voice-commands, R-22).
    pub check_date: bool,
}

impl Task {
    /// An open local task with no day, due, reminder, notes or blockers.
    pub fn new(id: TaskId, title: &str, created_at: i64, arrived_day: Date) -> Task {
        Task {
            id,
            title: title.to_owned(),
            notes: None,
            status: Status::Open,
            day: None,
            due: None,
            remind: None,
            source: Source::HyperMe,
            created_at,
            arrived_day,
            rolled: 0,
            finished_at: None,
            blocked_by: Vec::new(),
            check_date: false,
        }
    }

    /// Puts it off to `reminder` (specs/1291-alerts, R-23): the due time stays, a day becomes the
    /// reminder's, so its roll-overs start again, and no day stays none. `None` when the reminder
    /// is not ahead of `now` (R-21).
    pub fn put_off(
        &self,
        reminder: Reminder,
        now: UtcDateTime,
        zone: &dyn Zone,
        rules: &DayRules,
    ) -> Option<TaskUpdate> {
        reminder
            .is_ahead(unix_ms(now))
            .then(|| self.remind_at(reminder, zone, rules))
    }

    /// Bring back now (R-31): its reminder is now, whatever day it was put off to or planned for.
    pub fn bring_back(&self, now: UtcDateTime, zone: &dyn Zone, rules: &DayRules) -> TaskUpdate {
        // Just past, so it never alerts for this (R-14).
        let just_past = Reminder::after(now, SignedDuration::milliseconds(-1));
        self.remind_at(just_past, zone, rules)
    }

    fn remind_at(&self, reminder: Reminder, zone: &dyn Zone, rules: &DayRules) -> TaskUpdate {
        let day = rules.day_of(reminder.local_in(zone));
        TaskUpdate {
            day: self.day.map(|_| Some(day)),
            remind: Some(Some(reminder)),
            rolled: self.day.map(|_| 0),
            ..TaskUpdate::default()
        }
    }

    /// The fields `change` touches, as they are: what undoes it.
    pub fn before(&self, change: &TaskUpdate) -> TaskUpdate {
        TaskUpdate {
            title: change.title.as_ref().map(|_| self.title.clone()),
            notes: change.notes.as_ref().map(|_| self.notes.clone()),
            day: change.day.map(|_| self.day),
            due: change.due.map(|_| self.due),
            remind: change.remind.map(|_| self.remind),
            rolled: change.rolled.map(|_| self.rolled),
        }
    }
}

/// A set of weekdays, such as the workdays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WeekdaySet(u8);

impl WeekdaySet {
    pub const EMPTY: WeekdaySet = WeekdaySet(0);
    pub const ALL: WeekdaySet = WeekdaySet(0b111_1111);

    pub const fn from_array<const N: usize>(days: [Weekday; N]) -> WeekdaySet {
        let mut bits = 0;
        let mut i = 0;
        while i < N {
            bits |= 1 << days[i].number_days_from_monday();
            i += 1;
        }
        WeekdaySet(bits)
    }

    pub const fn contains(self, day: Weekday) -> bool {
        self.0 & (1 << day.number_days_from_monday()) != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn insert(&mut self, day: Weekday) {
        self.0 |= 1 << day.number_days_from_monday();
    }
}

/// The settings behind "day start", "workday" and the stale mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayRules {
    /// The hour the day turns over: before it, a time belongs to the day before.
    pub day_start: Time,
    pub workdays: WeekdaySet,
    /// Roll-overs after which Today marks a task and asks keep, pick a day or drop (R-14).
    pub stale_after: u32,
    /// When a to-do put off to a day with no hour comes back (specs/1291-alerts, R-22, R-62).
    pub no_hour: Time,
}

impl Default for DayRules {
    fn default() -> Self {
        DayRules {
            day_start: Time::from_hms(4, 0, 0).expect("valid time"),
            workdays: WeekdaySet::from_array([
                Weekday::Monday,
                Weekday::Tuesday,
                Weekday::Wednesday,
                Weekday::Thursday,
                Weekday::Friday,
            ]),
            stale_after: 3,
            no_hour: Time::from_hms(9, 0, 0).expect("valid time"),
        }
    }
}

impl DayRules {
    /// The day a local time belongs to: 01:00 with a 04:00 day start is the day before.
    pub fn day_of(&self, local: PlainDateTime) -> Date {
        if local.time() < self.day_start {
            local
                .date()
                .previous_day()
                .expect("a day after the first date")
        } else {
            local.date()
        }
    }

    /// The local time `day` begins.
    pub fn starts_at(&self, day: Date) -> PlainDateTime {
        day.with_time(self.day_start)
    }

    pub fn is_workday(&self, day: Date) -> bool {
        self.workdays.contains(day.weekday())
    }

    /// The first workday after `after`. With no workdays set, the next day.
    pub fn next_workday(&self, after: Date) -> Date {
        let next = |d: Date| d.next_day().expect("a day before the last date");
        let mut day = next(after);
        if self.workdays.is_empty() {
            return day;
        }
        while !self.is_workday(day) {
            day = next(day);
        }
        day
    }

    /// Whether Today marks the task as rolled over too often (R-14).
    pub fn is_stale(&self, task: &Task) -> bool {
        task.status == Status::Open && task.rolled >= self.stale_after
    }
}

/// Finds tasks by id. Ids missing from the slice count as finished: the store deletes a
/// task's links with it.
struct Index<'a>(HashMap<TaskId, &'a Task>);

impl<'a> Index<'a> {
    fn new(tasks: &'a [Task]) -> Self {
        Index(tasks.iter().map(|t| (t.id, t)).collect())
    }

    fn get(&self, id: TaskId) -> Option<&'a Task> {
        self.0.get(&id).copied()
    }

    fn first_open_blocker(&self, task: &Task) -> Option<&'a Task> {
        task.blocked_by
            .iter()
            .filter_map(|id| self.get(*id))
            .find(|b| b.status == Status::Open)
    }
}

/// "Ready": open, and every task it is blocked by is done or dropped.
pub fn is_ready(task: &Task, tasks: &[Task]) -> bool {
    task.status == Status::Open && first_open_blocker(task, tasks).is_none()
}

/// The first blocker, in link order, that is still open (R-10).
pub fn first_open_blocker<'a>(task: &Task, tasks: &'a [Task]) -> Option<&'a Task> {
    Index::new(tasks).first_open_blocker(task)
}

/// At day start: every open task whose day is before `today` stays in Today and counts one
/// more roll-over; its day is kept (R-13). Returns the ids rolled. The scheduler runs it once
/// per day start.
pub fn roll_over(tasks: &mut [Task], today: Date) -> Vec<TaskId> {
    tasks
        .iter_mut()
        .filter(|t| t.status == Status::Open && t.day.is_some_and(|d| d < today))
        .map(|t| {
            t.rolled += 1;
            t.id
        })
        .collect()
}

/// Whether linking "`blocked` is blocked by `blocker`" would close a loop (R-7). If so, returns
/// the loop from `blocker` to `blocked`, each task blocked by the next; the new link closes it.
pub fn cycle(tasks: &[Task], blocked: TaskId, blocker: TaskId) -> Option<Vec<TaskId>> {
    let index = Index::new(tasks);
    let mut path = vec![blocker];
    let mut seen = HashSet::new();
    walk(&index, blocked, &mut path, &mut seen).then_some(path)
}

/// Depth-first along `blocked_by` from the last task on `path`, looking for `target`.
fn walk(
    index: &Index<'_>,
    target: TaskId,
    path: &mut Vec<TaskId>,
    seen: &mut HashSet<TaskId>,
) -> bool {
    let current = *path.last().expect("path starts with the blocker");
    if current == target {
        return true;
    }
    if !seen.insert(current) {
        return false;
    }
    let Some(task) = index.get(current) else {
        return false;
    };
    for &next in &task.blocked_by {
        path.push(next);
        if walk(index, target, path, seen) {
            return true;
        }
        path.pop();
    }
    false
}

/// Why a task is in Today, in the order Today shows them (R-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Put off, and back since this day began (specs/1291-alerts, R-33).
    Back,
    /// Due today or overdue.
    Due,
    /// Its last open blocker was finished today (R-11). `blocker_dropped` when one of its
    /// blockers was dropped rather than done.
    Unblocked { blocker_dropped: bool },
    /// Planned for today.
    Planned,
    /// Planned for an earlier day and rolled over (R-13).
    RolledOver,
    /// Came in today without a day.
    Arrived,
}

impl Group {
    fn rank(self) -> u8 {
        match self {
            Group::Back => 0,
            Group::Due => 1,
            Group::Unblocked { .. } => 2,
            Group::Planned => 3,
            Group::RolledOver => 4,
            Group::Arrived => 5,
        }
    }
}

/// A ready task in Today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line<'a> {
    pub task: &'a Task,
    pub group: Group,
    /// Rolled over too often (R-14).
    pub stale: bool,
}

/// A task in Today that is not ready, under "Waiting on" (R-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waiting<'a> {
    pub task: &'a Task,
    /// Its first open blocker.
    pub on: &'a Task,
}

/// The open tasks of a day: ready ones in order, and the ones waiting on blockers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Today<'a> {
    pub lines: Vec<Line<'a>>,
    pub waiting: Vec<Waiting<'a>>,
}

/// Today for `today`, which began at `day_began_ms` (Unix ms, from [`DayRules::starts_at`]
/// in the local zone). `tasks` must hold every task Today needs and the blockers of those.
///
/// Today holds the open tasks whose day or due is `today` or earlier, plus those that came in
/// today without a day, and those with neither a day nor a due date whatever day they came in,
/// until done or dropped (#737, #740). At `now_ms`, one put off is not in it, and one whose
/// reminder has come is, whatever its dates (specs/1291-alerts, R-33, R-34). Ready ones are
/// ordered back since the day began (latest first), due (by due time, overdue first), unblocked today, planned for today, rolled over (fewest roll-overs first), arrived today; ties by
/// creation time. The rest wait on their first open blocker, by creation time.
pub fn order_today<'a>(
    tasks: &'a [Task],
    today: Date,
    day_began_ms: i64,
    now_ms: i64,
    rules: &DayRules,
) -> Today<'a> {
    let index = Index::new(tasks);
    let mut lines = Vec::new();
    let mut waiting = Vec::new();

    for task in tasks.iter().filter(|t| belongs_to(t, today, now_ms)) {
        if let Some(on) = index.first_open_blocker(task) {
            waiting.push(Waiting { task, on });
            continue;
        }
        lines.push(Line {
            task,
            group: group_of(task, today, day_began_ms, &index),
            stale: rules.is_stale(task),
        });
    }

    lines.sort_by(|a, b| {
        a.group
            .rank()
            .cmp(&b.group.rank())
            .then_with(|| within_group(a, b))
            .then_with(|| by_creation(a.task, b.task))
    });
    waiting.sort_by(|a, b| by_creation(a.task, b.task));
    Today { lines, waiting }
}

/// A task under "Later" in Today (#531): open, and put off or dated after today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaterLine<'a> {
    pub task: &'a Task,
    /// The day it comes into Today: its reminder's while it is put off, else the earlier of its
    /// day and its due date.
    pub day: Date,
    /// Its first open blocker, while it waits on one.
    pub on: Option<&'a Task>,
}

/// Every open task that is not in Today at `now_ms` (#531; specs/1291-alerts, R-30), the next to
/// come in first: by its day, then those put off to a time or due at one that day by that time,
/// then by creation. `tasks` must hold the open tasks and their open blockers
/// ([`TaskStore::open`] does).
pub fn order_later<'a>(
    tasks: &'a [Task],
    today: Date,
    now_ms: i64,
    zone: &dyn Zone,
) -> Vec<LaterLine<'a>> {
    let index = Index::new(tasks);
    let mut lines: Vec<(LaterLine<'a>, Option<Time>)> = tasks
        .iter()
        .filter(|t| t.status == Status::Open && !belongs_to(t, today, now_ms))
        .filter_map(|task| {
            let (day, time) = match task.remind {
                Some(reminder) => {
                    let at = reminder.local_in(zone);
                    (at.date(), Some(at.time()))
                }
                None => {
                    let due = task.due;
                    let day = [task.day, due.map(|d| d.date)]
                        .into_iter()
                        .flatten()
                        .min()?;
                    (day, due.filter(|d| d.date == day).and_then(|d| d.time))
                }
            };
            let on = index.first_open_blocker(task);
            Some((LaterLine { task, day, on }, time))
        })
        .collect();
    lines.sort_by(|(a, a_time), (b, b_time)| {
        a.day
            .cmp(&b.day)
            .then_with(|| (a_time.is_none(), a_time).cmp(&(b_time.is_none(), b_time)))
            .then_with(|| by_creation(a.task, b.task))
    });
    lines.into_iter().map(|(line, _)| line).collect()
}

/// Whether an open task is in Today: not put off, and its reminder has come or its dates say so.
/// The SQLite store has the same rule in SQL (`WANTED`); a test compares the two.
pub(crate) fn belongs_to(task: &Task, today: Date, now_ms: i64) -> bool {
    if task.status != Status::Open {
        return false;
    }
    if let Some(reminder) = task.remind {
        return !reminder.is_ahead(now_ms);
    }
    task.day.is_some_and(|d| d <= today)
        || task.due.is_some_and(|d| d.date <= today)
        || (task.day.is_none()
            && (task.arrived_day == today
                // Undated and with no due date, it stays until done or dropped (#737),
                // whatever its arrival day: one dated after today (the zone moved west)
                // would otherwise be in no list (#740).
                || task.due.is_none()))
}

fn group_of(task: &Task, today: Date, day_began_ms: i64, index: &Index<'_>) -> Group {
    if task.remind.is_some_and(|r| r.at >= day_began_ms) {
        return Group::Back;
    }
    if task.due.is_some_and(|d| d.date <= today) {
        return Group::Due;
    }
    let blockers: Vec<&Task> = task
        .blocked_by
        .iter()
        .filter_map(|id| index.get(*id))
        .collect();
    let unblocked_at = blockers.iter().filter_map(|b| b.finished_at).max();
    if unblocked_at.is_some_and(|at| at >= day_began_ms) {
        let blocker_dropped = blockers.iter().any(|b| b.status == Status::Dropped);
        return Group::Unblocked { blocker_dropped };
    }
    match task.day {
        Some(d) if d == today => Group::Planned,
        Some(_) => Group::RolledOver,
        None => Group::Arrived,
    }
}

fn within_group(a: &Line<'_>, b: &Line<'_>) -> Ordering {
    match a.group {
        Group::Back => b
            .task
            .remind
            .map(|r| r.at)
            .cmp(&a.task.remind.map(|r| r.at)),
        // A due date without a time sorts after the timed ones of that date.
        Group::Due => {
            let key = |t: &Task| t.due.map(|d| (d.date, d.time.is_none(), d.time));
            key(a.task).cmp(&key(b.task))
        }
        Group::RolledOver => a.task.rolled.cmp(&b.task.rolled),
        _ => Ordering::Equal,
    }
}

fn by_creation(a: &Task, b: &Task) -> Ordering {
    a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id))
}

/// A task to add. The caller passes the times, so the store reads no clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTask {
    pub title: String,
    pub notes: Option<String>,
    pub day: Option<Date>,
    pub due: Option<Due>,
    pub source: Source,
    pub blocked_by: Vec<TaskId>,
    /// Unix ms.
    pub created_at: i64,
    pub arrived_day: Date,
    /// Saved offline by voice: Today marks it "check the date" (specs/27-voice-commands, R-22).
    pub check_date: bool,
}

/// The fields to change; `None` leaves a field as it is, `Some(None)` clears it.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TaskUpdate {
    pub title: Option<String>,
    #[serde(with = "kept")]
    pub notes: Option<Option<String>>,
    #[serde(with = "kept")]
    pub day: Option<Option<Date>>,
    #[serde(with = "kept")]
    pub due: Option<Option<Due>>,
    /// Kept apart from a field left as it is when an undo is written down: a missing one is not a
    /// cleared one.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "given"
    )]
    pub remind: Option<Option<Reminder>>,
    /// The roll-over count: putting a to-do off starts it again, and the undo puts it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolled: Option<u32>,
}

impl TaskUpdate {
    /// This change to `task` as the user gives it (specs/1291-alerts, R-23): a day clears the
    /// reminder, and a due time does when it falls before it; with no hour it counts to the end
    /// of its day. A tracker's change does not go through here: it clears nothing.
    pub fn given_for(mut self, task: &Task, zone: &dyn Zone, rules: &DayRules) -> TaskUpdate {
        let Some(reminder) = task.remind.filter(|_| self.remind.is_none()) else {
            return self;
        };
        let due_before = self.due.flatten().is_some_and(|due| {
            let end = match due.time {
                Some(time) => due.date.with_time(time),
                None => rules.starts_at(due.date.next_day().unwrap_or(due.date)),
            };
            local_instant(end.date(), end.time(), zone) < reminder.instant()
        });
        if due_before || self.day.flatten().is_some() {
            self.remind = Some(None);
        }
        self
    }
}

/// A field that is there, `null` included.
fn given<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<Reminder>>, D::Error> {
    serde::Deserialize::deserialize(d).map(Some)
}

/// How a field of a [`TaskUpdate`] is kept as JSON (#1345): `null` leaves it, as it always meant
/// in the undos already kept, `false` clears it, and anything else is its value. On its own, serde
/// writes both of the first two as `null`.
mod kept {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Field<T> {
        Cleared(bool),
        Value(T),
    }

    pub fn serialize<T: Serialize, S: Serializer>(
        field: &Option<Option<T>>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        match field {
            Some(None) => to.serialize_bool(false),
            Some(Some(value)) => value.serialize(to),
            None => to.serialize_none(),
        }
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        from: D,
    ) -> Result<Option<Option<T>>, D::Error> {
        Ok(match Option::<Field<T>>::deserialize(from)? {
            None => None,
            Some(Field::Cleared(false)) => Some(None),
            Some(Field::Cleared(true)) => return Err(D::Error::custom("only false clears")),
            Some(Field::Value(value)) => Some(Some(value)),
        })
    }
}

/// How a task ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    Done,
    Dropped,
}

/// What a task store refuses or fails at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    NotFound(TaskId),
    /// The link would close a loop (R-7): the tasks from the blocker to the blocked task, each
    /// blocked by the next, as [`cycle`] returns them.
    Cycle(Vec<TaskId>),
    /// The store itself failed.
    Store(Error),
    /// A task an undo would change was edited, finished, removed or replaced since
    /// ([`RevertStep::check`]); nothing was changed.
    Changed(TaskId),
}

impl fmt::Display for TaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TaskError::NotFound(id) => write!(f, "no task {id}"),
            TaskError::Cycle(path) => {
                let ids: Vec<String> = path.iter().map(|id| id.to_string()).collect();
                write!(f, "the link would make a loop: {}", ids.join(" ← "))
            }
            TaskError::Store(e) => write!(f, "{e}"),
            TaskError::Changed(id) => write!(f, "task {id} changed since"),
        }
    }
}

impl std::error::Error for TaskError {}

impl From<Error> for TaskError {
    fn from(e: Error) -> Self {
        TaskError::Store(e)
    }
}

/// The task list on disk (SQLite in `hyperme-platform`, slice 2). Async methods return
/// `impl Future + Send`, as in [`crate::traits`]; implementations may write `async fn`.
/// A task as a command left it, to tell whether it was edited since (specs/27-voice-commands,
/// R-15) and, by `created_at`, from a later task that reused its id (#231).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TaskGuard {
    pub id: TaskId,
    pub created_at: i64,
    title: String,
    notes: Option<String>,
    day: Option<Date>,
    due: Option<Due>,
    /// Missing in an undo written down by a version without reminders.
    #[serde(default)]
    remind: Option<Reminder>,
    blocked_by: Vec<TaskId>,
}

impl TaskGuard {
    pub fn of(task: &Task) -> TaskGuard {
        let mut blocked_by = task.blocked_by.clone();
        blocked_by.sort_unstable();
        TaskGuard {
            id: task.id,
            created_at: task.created_at,
            title: task.title.clone(),
            notes: task.notes.clone(),
            day: task.day,
            due: task.due,
            remind: task.remind,
            blocked_by,
        }
    }

    /// The same task (not a later one with its id), still open.
    fn same_and_open(&self, task: &Task) -> bool {
        task.id == self.id && task.created_at == self.created_at && task.status == Status::Open
    }

    /// The same task, open and as it was written.
    fn unchanged(&self, task: &Task) -> bool {
        task.status == Status::Open && TaskGuard::of(task) == *self
    }
}

/// One step of an undo, run by [`TaskStore::revert`] (specs/27-voice-commands, R-15; #231).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevertStep {
    /// Remove a task the command added, with its links.
    Remove(TaskGuard),
    /// Put a changed task's fields back, and remove the link the command added.
    Restore {
        task: TaskGuard,
        before: TaskUpdate,
        unblock: Option<TaskId>,
    },
    /// Open again a task the command finished.
    Reopen {
        id: TaskId,
        created_at: i64,
        finished_at: Option<i64>,
    },
}

impl RevertStep {
    pub fn id(&self) -> TaskId {
        match self {
            RevertStep::Remove(g) | RevertStep::Restore { task: g, .. } => g.id,
            RevertStep::Reopen { id, .. } => *id,
        }
    }

    /// The rule every store applies to a step, against the task with that id as the
    /// transaction found it (with its blockers): `Ok(true)` runs the step, `Ok(false)` skips it,
    /// `Err(Changed)` stops the whole undo. Without `force`, the task must be as the command
    /// left it. With `force` ("Undo anyway?"), edits are overwritten, but a task that is gone,
    /// was replaced by a later task with its id, or was finished since (or, for a reopen,
    /// reopened since) is skipped: an undo never removes or changes a finished task.
    pub fn check(&self, current: Option<&Task>, force: bool) -> Result<bool, TaskError> {
        let ok = match self {
            RevertStep::Remove(g) | RevertStep::Restore { task: g, .. } => {
                current.is_some_and(|t| {
                    if force {
                        g.same_and_open(t)
                    } else {
                        g.unchanged(t)
                    }
                })
            }
            RevertStep::Reopen {
                id,
                created_at,
                finished_at,
            } => current.is_some_and(|t| {
                t.id == *id
                    && t.created_at == *created_at
                    && t.status != Status::Open
                    && t.finished_at == *finished_at
            }),
        };
        match (ok, force) {
            (true, _) => Ok(true),
            (false, true) => Ok(false),
            (false, false) => Err(TaskError::Changed(self.id())),
        }
    }
}

pub trait TaskStore {
    /// Adds a task, with its blockers. A blocker that does not exist is `NotFound`.
    fn add(&self, task: NewTask) -> impl Future<Output = Result<TaskId, TaskError>> + Send;

    fn update(
        &self,
        id: TaskId,
        change: TaskUpdate,
    ) -> impl Future<Output = Result<(), TaskError>> + Send;

    /// Marks a task done or dropped at `at_ms` (Unix ms).
    fn finish(
        &self,
        id: TaskId,
        how: Finish,
        at_ms: i64,
    ) -> impl Future<Output = Result<(), TaskError>> + Send;

    /// Opens a done or dropped task again, for ⌘Z right after finishing it by voice
    /// (specs/27-voice-commands, R-15).
    fn reopen(&self, id: TaskId) -> impl Future<Output = Result<(), TaskError>> + Send;

    /// Opens a finished mirrored task again when its source changed after it was finished
    /// (`changed_at` later than its finish, Unix ms), as arrived at `at_ms` on `day`, so Today
    /// counts it as new and the mark on Hyper lights (issue #621). A task the user finished
    /// after that change stays finished: the check and the write are one step. Returns whether
    /// it reopened.
    fn reopen_arrived(
        &self,
        id: TaskId,
        changed_at: i64,
        at_ms: i64,
        day: Date,
    ) -> impl Future<Output = Result<bool, TaskError>> + Send;

    /// Finishes an open mirrored task because its item left the source's list (a mail no longer
    /// in the inbox), and remembers that, so [`TaskStore::reopen_source_closed`] may open it
    /// again when the item is back (issues #749, #703). Only that close sets the mark: a close
    /// because the user acted, here or at the source (a reply in Gmail, through
    /// [`TaskStore::upsert_mirror`] with `closed_at`), never does. A task already finished is
    /// left as it is, with whoever closed it. Every other status write ([`TaskStore::finish`],
    /// [`TaskStore::reopen`], [`TaskStore::reopen_arrived`], the undo) clears the mark.
    fn finish_from_source(
        &self,
        id: TaskId,
        how: Finish,
        at_ms: i64,
    ) -> impl Future<Output = Result<(), TaskError>> + Send;

    /// Opens a finished task again only when it was closed because its item left the source's
    /// list ([`TaskStore::finish_from_source`]): its mail is back in the inbox (issues #749,
    /// #703). Quietly: its day and arrival stay as they were. Returns
    /// whether it reopened.
    fn reopen_source_closed(
        &self,
        id: TaskId,
    ) -> impl Future<Output = Result<bool, TaskError>> + Send;

    /// Every open task with its blockers, for matching a task named by voice ("the report",
    /// specs/92-daily-tasks, R-9; specs/27-voice-commands, R-24).
    fn open(&self) -> impl Future<Output = Result<Vec<Task>, TaskError>> + Send;

    /// One task, open or finished, without its blockers; `None` when there is none. A mirror
    /// sync reads it to know whether an issue that came back should reopen it (spec 92 slice 11).
    fn task(&self, id: TaskId) -> impl Future<Output = Result<Option<Task>, TaskError>> + Send;

    /// Every task finished (done or dropped) at or after `since_ms` (Unix ms), without its
    /// blockers: what mail waiting for you leaves out once its Reply to-do is closed (#697).
    fn finished_since(
        &self,
        since_ms: i64,
    ) -> impl Future<Output = Result<Vec<Task>, TaskError>> + Send;

    /// Deletes a task and its links, for ⌘Z right after adding it (R-3).
    fn remove(&self, id: TaskId) -> impl Future<Output = Result<(), TaskError>> + Send;

    /// Adds or updates the task that mirrors a source item, found by source name, account and
    /// reference; returns its id. An update takes the source's title, notes, due and link, and
    /// keeps the user's day and blockers. `closed_at` (Unix ms) marks an open task done when
    /// the item closed at its source (R-12). A task with the HyperMe source is simply added.
    fn upsert_mirror(
        &self,
        task: NewTask,
        closed_at: Option<i64>,
    ) -> impl Future<Output = Result<TaskId, TaskError>> + Send;

    /// Links "`blocked` is blocked by `blocker`". A link that would close a loop is refused
    /// with [`TaskError::Cycle`] (R-7).
    fn block(
        &self,
        blocked: TaskId,
        blocker: TaskId,
    ) -> impl Future<Output = Result<(), TaskError>> + Send;

    fn unblock(
        &self,
        blocked: TaskId,
        blocker: TaskId,
    ) -> impl Future<Output = Result<(), TaskError>> + Send;

    /// Runs an undo in one transaction (specs/27-voice-commands, R-15; #231): every step is
    /// checked with [`RevertStep::check`] against the tasks as the transaction found them, then
    /// the steps that pass run in order. A failed check or write changes nothing. Returns how
    /// many steps ran: under `force` it may be none.
    fn revert(
        &self,
        steps: Vec<RevertStep>,
        force: bool,
    ) -> impl Future<Output = Result<usize, TaskError>> + Send;

    /// Applies [`roll_over`] for the day start of `today` and returns the ids rolled.
    fn roll_over(&self, today: Date)
    -> impl Future<Output = Result<Vec<TaskId>, TaskError>> + Send;

    /// Every task [`order_today`] needs for `today` at `now_ms`: the open tasks that belong to it,
    /// the tasks finished since `day_began_ms`, and the blockers of all of those.
    fn snapshot(
        &self,
        today: Date,
        day_began_ms: i64,
        now_ms: i64,
    ) -> impl Future<Output = Result<Vec<Task>, TaskError>> + Send;
}
