//! The card models for Today and the morning card (specs/92-daily-tasks, design.md, "The
//! cards"; R-14, R-17, R-18, R-21). Pure builders: a snapshot of tasks and what other parts
//! already know go in, a model for the web view comes out. No store, no network, no model call.
//!
//! The evening card is deferred (owner, 26 November 2026).

use std::collections::HashMap;

use time::{Date, PrimitiveDateTime, Time};

use crate::tasks::{DayRules, Due, Group, Source, Status, Task, TaskId, order_today};

/// How many tasks the morning card lists (R-17).
pub const MORNING_TOP: usize = 5;

/// With a mail feed, the three-part card lists up to six to-dos and up to five mail
/// items, fewer when the card would not fit, never fewer than three of each (spec 381 R-7).
pub const MORNING_TODOS: usize = 6;
pub const MORNING_MAIL: usize = 5;
pub const MORNING_FLOOR: usize = 3;

/// A part of a card that needs a sync: "Updating…" until it returns (R-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part<T> {
    Pending,
    Ready(T),
}

/// One of today's meetings, in local time, from the calendar connector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meeting {
    pub title: String,
    pub start: Time,
    pub end: Time,
    pub account: Option<String>,
    pub link: Option<String>,
}

/// One day's counts from the day log (R-29).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DayCounts {
    pub captured: u32,
    pub done: u32,
    pub moved: u32,
    pub dropped: u32,
}

/// The moment a card is built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    pub today: Date,
    /// When today began, Unix ms ([`DayRules::starts_at`] in the local zone).
    pub day_began_ms: i64,
    /// Unix ms: a to-do put off is not in Today before its reminder (specs/1291-alerts, R-34).
    pub now_ms: i64,
    pub rules: DayRules,
    /// When today's morning card showed, Unix ms; items after it are "new" (R-21).
    pub morning_shown_ms: Option<i64>,
    /// When the user last opened Today, Unix ms; it clears "new".
    pub today_seen_ms: Option<i64>,
}

/// What other parts know: the calendar and mail syncs, proposals waiting for a yes, and
/// yesterday's line of the day log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sources {
    pub meetings: Part<Vec<Meeting>>,
    pub mail_to_answer: Part<u32>,
    pub proposals: u32,
    pub yesterday: Option<DayCounts>,
    /// Mail waiting for you, with a mail feed (spec 381 R-1, R-7); `None` without one is the
    /// two-part card.
    pub mail: Option<MailSource>,
    /// The mail pull is off because a tool is switched Off in Settings (issue #745).
    pub mail_off: bool,
    /// The to-dos the card is the alert of: it lists them first (specs/1291-alerts, R-12).
    pub alerting: Vec<TaskId>,
}

/// The mail part's input (spec 381 R-7): the threads waiting, already in
/// [`crate::sync::order_waiting`]'s order, and the mirror names of Reply tasks, which the card
/// shows in the mail part only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailSource {
    pub waiting: Part<Vec<MailLine>>,
    pub mirrors: Vec<String>,
}

/// One thread waiting for you as a card shows it (spec 381 R-4): plain text from the mail
/// cache, never a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailLine {
    pub account: String,
    pub thread: String,
    /// The display name, or the address when there is none.
    pub sender: String,
    pub subject: String,
    pub preview: String,
    /// The last message's time, local.
    pub at: PrimitiveDateTime,
    /// What Reply opens: that thread in Gmail, in its account (R-5).
    pub link: Option<String>,
}

/// Where a mirrored task comes from, so the app can act on it (spec 381 R-9: Reply on a Reply
/// task).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorRef {
    pub name: String,
    pub account: Option<String>,
    pub reference: String,
    pub url: Option<String>,
}

/// A task as a card shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskLine {
    pub id: TaskId,
    pub title: String,
    pub group: Group,
    pub due: Option<Due>,
    pub rolled: u32,
    /// Rolled over too often: ask keep, pick a day or drop (R-14).
    pub stale: bool,
    /// Arrived after the morning card and not yet seen (R-21).
    pub new: bool,
    /// The item it mirrors, for a mirrored task.
    pub mirror: Option<MirrorRef>,
}

/// A task under "Waiting on", with its first open blocker's title (R-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingLine {
    pub id: TaskId,
    pub title: String,
    pub on: String,
    pub new: bool,
}

/// The answers to the stale question (R-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaleChoice {
    Keep,
    PickDay,
    Drop,
}

impl StaleChoice {
    pub const ALL: [StaleChoice; 3] = [StaleChoice::Keep, StaleChoice::PickDay, StaleChoice::Drop];
}

/// Today, for Home and the quick sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodayView {
    pub date: Date,
    pub lines: Vec<TaskLine>,
    pub waiting: Vec<WaitingLine>,
    /// The stale lines again, for the question (R-14).
    pub stale: Vec<TaskLine>,
    /// Tasks done since day start.
    pub done_today: usize,
}

/// The morning card (R-17). Parts that do not exist are empty or `None`; the view hides them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MorningCard {
    pub date: Date,
    pub meetings: Part<Vec<Meeting>>,
    /// Up to five tasks for today, in order.
    pub top: Vec<TaskLine>,
    /// How many more tasks Today holds.
    pub more: usize,
    pub waiting_on: usize,
    pub proposals: u32,
    pub mail_to_answer: Part<u32>,
    pub yesterday: Option<DayCounts>,
    pub stale: Vec<TaskLine>,
    /// Every thread waiting for you, newest first, with a mail feed (spec 381 R-7); the view
    /// shows as many as fit.
    pub mail: Option<Part<Vec<MailLine>>>,
    /// Mail is not updating: its pull is off because a tool is switched Off (issue #745, AC-3).
    pub mail_off: bool,
}

/// Today from a snapshot (R-10, R-17, R-21).
pub fn today(snapshot: &[Task], now: &Now) -> TodayView {
    let order = order_today(
        snapshot,
        now.today,
        now.day_began_ms,
        now.now_ms,
        &now.rules,
    );
    let by_id: HashMap<TaskId, &Task> = snapshot.iter().map(|t| (t.id, t)).collect();
    let new_after = new_after(now);
    let is_new = |task: &Task| arrived_at(task, &by_id) > new_after;

    let lines: Vec<TaskLine> = order
        .lines
        .iter()
        .map(|l| TaskLine {
            id: l.task.id,
            title: l.task.title.clone(),
            group: l.group,
            due: l.task.due,
            rolled: l.task.rolled,
            stale: l.stale,
            new: is_new(l.task),
            mirror: match &l.task.source {
                Source::Mirror {
                    name,
                    account,
                    reference,
                    url,
                    ..
                } => Some(MirrorRef {
                    name: name.clone(),
                    account: account.clone(),
                    reference: reference.clone(),
                    url: url.clone(),
                }),
                Source::HyperMe => None,
            },
        })
        .collect();
    let waiting = order
        .waiting
        .iter()
        .map(|w| WaitingLine {
            id: w.task.id,
            title: w.task.title.clone(),
            on: w.on.title.clone(),
            new: is_new(w.task),
        })
        .collect();
    let stale = lines.iter().filter(|l| l.stale).cloned().collect();
    let done_today = snapshot
        .iter()
        .filter(|t| t.status == Status::Done)
        .filter(|t| t.finished_at.is_some_and(|at| at >= now.day_began_ms))
        .count();
    TodayView {
        date: now.today,
        lines,
        waiting,
        stale,
        done_today,
    }
}

/// The morning card from a snapshot and what the syncs know so far (R-17, R-18).
pub fn morning(snapshot: &[Task], now: &Now, sources: &Sources) -> MorningCard {
    let view = today(snapshot, now);
    let mut top = view.lines;
    // Spec 381 R-7: with the mail part, up to six to-dos, and a Reply task shows in the mail
    // part instead when that part lists its thread (same account and id). One the part does not
    // list (older than the week, or the pull still running) stays a to-do, so it shows
    // somewhere (review of PR 451).
    let cap = match &sources.mail {
        Some(mail) => {
            let listed: &[MailLine] = match &mail.waiting {
                Part::Ready(lines) => lines,
                Part::Pending => &[],
            };
            top.retain(|l| {
                !l.mirror.as_ref().is_some_and(|m| {
                    mail.mirrors.contains(&m.name)
                        && listed.iter().any(|t| {
                            t.thread == m.reference && Some(&t.account) == m.account.as_ref()
                        })
                })
            });
            MORNING_TODOS
        }
        None => MORNING_TOP,
    };
    top.sort_by_key(|l| !sources.alerting.contains(&l.id));
    let more = top.len().saturating_sub(cap);
    top.truncate(cap);
    let meetings = match &sources.meetings {
        Part::Pending => Part::Pending,
        Part::Ready(list) => {
            let mut list = list.clone();
            list.sort_by_key(|m| m.start);
            Part::Ready(list)
        }
    };
    MorningCard {
        date: now.today,
        meetings,
        top,
        more,
        waiting_on: view.waiting.len(),
        proposals: sources.proposals,
        mail_to_answer: sources.mail_to_answer.clone(),
        yesterday: sources.yesterday,
        stale: view.stale,
        mail: sources.mail.as_ref().map(|m| m.waiting.clone()),
        mail_off: sources.mail_off,
    }
}

/// How many to-dos and mail items fit in `room` points (spec 381 R-7): up to six and five, then
/// to-dos drop first and mail items next, never below three of each (or all there are, when
/// fewer).
pub fn fit_rows(todos: usize, mail: usize, room: f64, todo_h: f64, mail_h: f64) -> (usize, usize) {
    let mut t = todos.min(MORNING_TODOS);
    let mut m = mail.min(MORNING_MAIL);
    let floor_t = todos.min(MORNING_FLOOR);
    let floor_m = mail.min(MORNING_FLOOR);
    while t as f64 * todo_h + m as f64 * mail_h > room {
        if t > floor_t {
            t -= 1;
        } else if m > floor_m {
            m -= 1;
        } else {
            break;
        }
    }
    (t, m)
}

/// Items after this instant are new: the later of the morning card and the last look at
/// Today. With no morning card today (a weekend, or before the card), Day start stands in for
/// it (R-21, amended: owner, 5 December 2026, picked "Since you last looked").
fn new_after(now: &Now) -> i64 {
    let from = now.morning_shown_ms.unwrap_or(now.day_began_ms);
    now.today_seen_ms.map_or(from, |seen| seen.max(from))
}

/// When a task arrived in Today: created, or unblocked by its last blocker finishing.
fn arrived_at(task: &Task, by_id: &HashMap<TaskId, &Task>) -> i64 {
    let unblocked = task
        .blocked_by
        .iter()
        .filter_map(|id| by_id.get(id))
        .filter_map(|b| b.finished_at)
        .max();
    unblocked.map_or(task.created_at, |at| at.max(task.created_at))
}
