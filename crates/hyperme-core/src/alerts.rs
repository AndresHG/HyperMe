//! When HyperMe speaks up on its own (specs/1291-alerts, slice 1): the moments of each to-do with
//! a time and of each meeting, and what a plan does to those already written down.
//!
//! Pure. The store keeps the [`Row`]s and runs [`wanted`] and [`reconcile`] in the transaction of
//! the write that caused them; the app runs the same two over what it kept in memory while the
//! store fails.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use time::{PlainDateTime, SignedDuration, UtcDateTime};

use crate::schedule::{Zone, local_instant};
use crate::scheduler::Clock;
use crate::sync::{Event, Meeting};
use crate::tasks::{Reminder, Status, Task, TaskId};

mod call;
mod speaker;
mod view;
mod words;
pub use call::*;
pub use speaker::*;
pub use view::*;
pub use words::*;

/// A meeting speaks this long before it starts (R-51).
pub const JOIN_LEAD: SignedDuration = SignedDuration::minutes(2);
/// A calendar reminder this close to the start, or closer, leaves it to the join alert (R-51).
const JOIN_ONLY: SignedDuration = SignedDuration::minutes(5);
/// The kinds of event that never alert (R-52), as [`plain_kind`] writes them.
const SILENT_KINDS: [&str; 4] = ["focustime", "outofoffice", "workinglocation", "birthday"];
/// A closed row is kept this long (section 5).
const KEEP_CLOSED: SignedDuration = SignedDuration::days(30);
/// "Pause alerts for 1 hour" (R-61).
pub const PAUSE: SignedDuration = SignedDuration::HOUR;
/// How far back the Mac's clock may be set with a pause still running.
const CLOCK_BACK: SignedDuration = SignedDuration::minutes(5);

/// What Settings says of the to-dos and the meetings (R-62).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// How long before its time a to-do speaks (R-1): zero, only at its time; `None`, never. A
    /// reminder the user asked for comes all the same.
    pub todos: Option<SignedDuration>,
    pub meetings: MeetingAlerts,
}

/// Which moments of a meeting speak (R-62).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeetingAlerts {
    /// Its calendar's reminders and its join (R-50, R-51).
    Calendar,
    /// Only its join.
    JoinOnly,
    Off,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            todos: Some(SignedDuration::minutes(10)),
            meetings: MeetingAlerts::Calendar,
        }
    }
}

impl Rules {
    /// How long before a to-do's time its first alert is; zero with none ahead.
    pub fn lead(&self) -> SignedDuration {
        self.todos.unwrap_or_default()
    }
}

/// Whether a pause that ends at `until` runs at `now` (R-61). Never for longer than it was asked
/// for: with the clock set back, its end would be further away than that.
pub fn paused(until: UtcDateTime, now: UtcDateTime) -> bool {
    until > now && until - now <= PAUSE + CLOCK_BACK
}

/// The time and zone a plan is made by: any scheduler clock. The store holds one, so a write plans
/// in its own transaction.
pub trait PlanTime: Zone + Send + Sync {
    fn plan_now(&self) -> UtcDateTime;
}

impl<C: Clock + Sync> PlanTime for C {
    fn plan_now(&self) -> UtcDateTime {
        self.now()
    }
}

/// One thing Hyper has to say, as it is wanted now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    /// What it is about and the time as it was given, never an instant worked out from it: the
    /// same to-do and hour is the same moment in every zone.
    pub key: String,
    pub at: UtcDateTime,
    /// After this it has nothing to say; `None` waits until it is shown.
    pub until: Option<UtcDateTime>,
    /// First planned after its time, it still speaks until this (R-14: a join before the start).
    late_until: Option<UtcDateTime>,
}

/// Where a moment written down stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Still to come, or waiting.
    Open,
    /// The user pressed something about it (R-7).
    Answered,
    /// It had its time on screen, or was past before it was ever planned.
    LetGo,
}

/// A moment written down (table `alert`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub key: String,
    pub at: UtcDateTime,
    pub until: Option<UtcDateTime>,
    pub state: State,
    /// When it was answered or let go.
    pub closed_at: Option<UtcDateTime>,
}

/// The key of a to-do's alert ahead, `None` without an hour.
pub fn ahead_key(task: &Task) -> Option<String> {
    task_key(task, "ahead")
}

/// The key of a to-do's alert at its time, `None` without an hour.
pub fn on_time_key(task: &Task) -> Option<String> {
    task_key(task, "on-time")
}

fn task_key(task: &Task, kind: &str) -> Option<String> {
    let due = task.due?;
    let at = local_text(due.date.with_time(due.time?));
    Some(format!("task:{}:{kind}:{at}", task.id))
}

fn local_text(at: PlainDateTime) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute()
    )
}

/// The key of a meeting's join alert.
pub fn join_key(meeting: &Meeting) -> String {
    meeting_key(meeting, "join")
}

/// The key of a meeting's alert at a reminder of its calendar, `minutes` before it starts.
pub fn calendar_key(meeting: &Meeting, minutes: u32) -> String {
    meeting_key(meeting, &format!("calendar:{minutes}"))
}

fn meeting_key(meeting: &Meeting, kind: &str) -> String {
    let start = meeting.start.unix_timestamp_nanos() / 1_000_000;
    format!("meeting:{start}:{kind}:{}:{}", meeting.account, meeting.id)
}

/// Whether `key` is a moment of `meeting`: its join, or a reminder of its calendar.
pub fn is_about(meeting: &Meeting, key: &str) -> bool {
    let minutes = || key.split(':').nth(3)?.parse().ok();
    key == join_key(meeting) || minutes().is_some_and(|m| key == calendar_key(meeting, m))
}

/// Whether `key` is a moment of a meeting of `account`, whatever its state.
pub fn is_of_account(account: &str, key: &str) -> bool {
    let Some((_, moment)) = key.strip_prefix("meeting:").and_then(|k| k.split_once(':')) else {
        return false;
    };
    let of = match moment.strip_prefix("calendar:") {
        Some(rest) => rest.split_once(':').map(|(_, of)| of),
        None => moment.strip_prefix("join:"),
    };
    of.and_then(|of| of.strip_prefix(account))
        .is_some_and(|event| event.starts_with(':'))
}

/// When a to-do is due, at its local hour in `zone` (R-15).
pub fn due_at(task: &Task, zone: &dyn Zone) -> Option<UtcDateTime> {
    let due = task.due?;
    Some(local_instant(due.date, due.time?, zone))
}

/// The key of the moment a put-off to-do comes back at: the local day and hour it was given as, or
/// the instant of a length.
pub fn reminder_key(task: TaskId, reminder: &Reminder) -> String {
    match reminder.local {
        Some(local) => format!("task:{task}:reminder:{}", local_text(local)),
        None => format!("task:{task}:reminder:{}", reminder.at),
    }
}

/// The reminders still ahead of `now`, at their local hour in `zone` (R-15). One that has come is
/// left, so flying west does not put its to-do off twice.
pub fn follow_zone(tasks: &mut [Task], now: UtcDateTime, zone: &dyn Zone) {
    for reminder in tasks.iter_mut().filter_map(|t| t.remind.as_mut()) {
        if let Some(local) = reminder.local.filter(|_| reminder.instant() > now) {
            *reminder = Reminder::on(local.date(), local.time(), zone);
        }
    }
}

/// The to-do a moment's key is about.
pub fn task_of(key: &str) -> Option<TaskId> {
    key.strip_prefix("task:")?.split(':').next()?.parse().ok()
}

/// The cached events a plan reads: every meeting that has not ended at `now`, whatever its day.
/// What never alerts is left out (R-52): all-day and cancelled events, one the user declined, and
/// Google's focus time, out of office, working location and birthday.
pub fn meetings_ahead(events: Vec<Event>, now: UtcDateTime) -> Vec<Meeting> {
    events
        .into_iter()
        .filter(|e| !e.cancelled() && !e.all_day && e.end > now)
        .filter(|e| e.response.as_deref() != Some("declined"))
        .filter(|e| {
            let kind = e.kind.as_deref().map(plain_kind);
            !kind.is_some_and(|kind| SILENT_KINDS.contains(&kind.as_str()))
        })
        .map(Meeting::from)
        .collect()
}

/// An event type in one spelling: Google's calendar tool says `FOCUS_TIME`, its API `focusTime`.
fn plain_kind(kind: &str) -> String {
    kind.replace('_', "").to_ascii_lowercase()
}

/// The moments that apply to these to-dos and meetings by `rules` (R-62): the lead before a to-do's
/// time (R-1), at its time unless the one ahead was answered (R-2; [`closes`] has a reminder's
/// part), when a put-off one comes back (R-4), which leaves out what falls before that (R-5), at each reminder of
/// a meeting's calendar (R-50) and 2 minutes before it (R-51). Once the one at its time has spoken
/// there is no more to say ahead of it, in whatever zone (R-15). One meeting kept by two accounts is
/// one, with the reminders of both.
pub fn wanted(
    tasks: &[Task],
    meetings: &[Meeting],
    rows: &[Row],
    zone: &dyn Zone,
    rules: &Rules,
) -> Vec<Moment> {
    let answered: HashSet<&str> = rows
        .iter()
        .filter(|r| r.state == State::Answered)
        .map(|r| r.key.as_str())
        .collect();
    let closed: HashSet<&str> = rows
        .iter()
        .filter(|r| r.state != State::Open)
        .map(|r| r.key.as_str())
        .collect();
    let mut moments = Vec::new();
    for task in tasks.iter().filter(|t| t.status == Status::Open) {
        let reminder = task.remind.map(|r| r.instant());
        if let Some(reminder) = &task.remind {
            moments.push(Moment {
                key: reminder_key(task.id, reminder),
                at: reminder.instant(),
                until: None,
                late_until: None,
            });
        }
        let (Some(lead), Some(due), Some(ahead), Some(on_time)) = (
            rules.todos,
            due_at(task, zone),
            ahead_key(task),
            on_time_key(task),
        ) else {
            continue;
        };
        let put_off_past = |at: UtcDateTime| reminder.is_some_and(|reminder| at < reminder);
        let silent = answered.contains(ahead.as_str());
        if lead.is_positive() && !closed.contains(on_time.as_str()) && !put_off_past(due - lead) {
            moments.push(Moment {
                key: ahead,
                at: due - lead,
                until: Some(due),
                late_until: None,
            });
        }
        if !silent && !put_off_past(due) {
            moments.push(Moment {
                key: on_time,
                at: due,
                until: None,
                late_until: None,
            });
        }
    }
    if rules.meetings == MeetingAlerts::Off {
        return moments;
    }
    // Always the same account's copy, so its key does not depend on the order they were read in.
    let mut copies: BTreeMap<_, (&Meeting, BTreeSet<u32>)> = BTreeMap::new();
    for meeting in meetings {
        let (copy, popups) = copies
            .entry((meeting.start, &meeting.id))
            .or_insert((meeting, BTreeSet::new()));
        if meeting.account < copy.account {
            *copy = meeting;
        }
        popups.extend(&meeting.popups);
    }
    for (meeting, popups) in copies.into_values() {
        let join = meeting.start - JOIN_LEAD;
        for minutes in popups {
            let lead = SignedDuration::minutes(minutes.into());
            if lead > JOIN_ONLY && rules.meetings == MeetingAlerts::Calendar {
                moments.push(Moment {
                    key: calendar_key(meeting, minutes),
                    at: meeting.start - lead,
                    until: Some(join),
                    late_until: None,
                });
            }
        }
        moments.push(Moment {
            key: join_key(meeting),
            at: join,
            until: Some(meeting.end),
            late_until: Some(meeting.start),
        });
    }
    moments
}

/// The rows after a plan at `now` (section 5, "Reconcile"), by time. A moment with no row is
/// written as open, or as let go when its time has passed (R-14). An open row follows its moment,
/// and goes with it or once its `until` passes. A closed row is never touched until it goes, 30
/// days after it closed.
pub fn reconcile(rows: &[Row], wanted: &[Moment], now: UtcDateTime) -> Vec<Row> {
    let mut left: HashMap<&str, &Row> = rows
        .iter()
        .filter(|r| r.closed_at.is_none_or(|at| now - at < KEEP_CLOSED))
        .map(|r| (r.key.as_str(), r))
        .collect();
    let mut after: Vec<Row> = Vec::with_capacity(wanted.len());
    for moment in wanted {
        let state = match left.remove(moment.key.as_str()) {
            Some(row) if row.state != State::Open => {
                after.push(row.clone());
                continue;
            }
            // Over: nothing is left to say, whether it was written down or not.
            _ if moment.until.is_some_and(|until| until <= now) => continue,
            Some(_) => State::Open,
            None if moment.at >= now || moment.late_until.is_some_and(|until| now < until) => {
                State::Open
            }
            None => State::LetGo,
        };
        after.push(Row {
            key: moment.key.clone(),
            at: moment.at,
            until: moment.until,
            state,
            closed_at: (state != State::Open).then_some(now),
        });
    }
    after.extend(
        left.into_values()
            .filter(|r| r.state != State::Open)
            .cloned(),
    );
    after.sort_by(|a, b| (a.at, &a.key).cmp(&(b.at, &b.key)));
    after
}

/// Whether `row` closes when the moment `key` is answered or let go at `now`: its own row, and with
/// a reminder answered inside `lead` ([`Rules::lead`]) before the due time, the alert at that time
/// (R-2). That is settled here, once: worked out later, a zone change would move the due time under
/// the answer.
///
/// One already closed keeps its state, but an answer counts over let go: a to-do ticked and undone
/// with its card up has a row let go, and the card can still be answered.
pub fn closes(row: &Row, key: &str, state: State, now: UtcDateTime, lead: SignedDuration) -> bool {
    if row.key == key {
        return row.state == State::Open || (state == State::Answered && row.state == State::LetGo);
    }
    let silenced = || {
        let task = key.split_once(":reminder:")?.0;
        row.key.strip_prefix(task)?.strip_prefix(":on-time:")
    };
    state == State::Answered
        && row.state == State::Open
        && (row.at - lead..row.at).contains(&now)
        && silenced().is_some()
}

/// `rows` with those that [`closes`] closed at `now`.
pub fn close(
    rows: &[Row],
    key: &str,
    state: State,
    now: UtcDateTime,
    lead: SignedDuration,
) -> Vec<Row> {
    rows.iter()
        .cloned()
        .map(|mut row| {
            if closes(&row, key, state, now, lead) {
                row.state = state;
                row.closed_at = Some(now);
            }
            row
        })
        .collect()
}

/// The open moments, the next one first: what the scheduler's one timer waits for.
pub fn next(rows: &[Row]) -> Vec<&Row> {
    let mut open: Vec<&Row> = rows.iter().filter(|r| r.state == State::Open).collect();
    open.sort_by(|a, b| (a.at, &a.key).cmp(&(b.at, &b.key)));
    open
}
