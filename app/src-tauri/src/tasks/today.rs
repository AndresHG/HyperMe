//! The Today view in Home: meetings, task lines and what is waiting, and the actions on a row.

use super::*;

/// One of today's meetings as Home lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct MeetingRow {
    pub title: String,
    /// Local times, `09:30`.
    pub start: String,
    pub end: String,
    /// A link to join or open the event.
    pub link: Option<String>,
    /// Minutes until the next meeting starts; set on that one only.
    pub starts_in_min: Option<i64>,
    /// Under way now.
    pub now: bool,
    /// Over already.
    pub past: bool,
}

/// One task line in Today.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LineRow {
    pub id: TaskId,
    pub title: String,
    /// Small marks after the title: `new`, `unblocked`, `blocker dropped`, `due 16:00`,
    /// `overdue` (R-11, R-21).
    pub marks: Vec<String>,
    /// Rolled over too often: ask keep, pick a day or drop (R-14).
    pub stale: bool,
    pub rolled: u32,
    /// A Reply task for a mail waiting for you: the row shows Reply (spec 381 R-9, only with
    /// the 0.3 preview on).
    pub reply: bool,
}

/// A task under "Waiting on", with the blocker's title (R-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct WaitingRow {
    pub id: TaskId,
    pub title: String,
    pub on: String,
    pub new: bool,
}

/// One day under "Later" (#531): its label and its tasks, as Home's rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LaterDay {
    /// `YYYY-MM-DD`.
    pub day: String,
    /// "Tomorrow", a weekday name within the coming week, then "Mon 14 Dec".
    pub label: String,
    /// Marks: `by 10:00` or `deadline` for a due date that day, `by Friday` for a later one,
    /// `after <blocker>` while waiting.
    pub lines: Vec<LineRow>,
}

/// The Today block: meetings, then the tasks in order, then "Waiting on", then "Later".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct TodayPage {
    /// `YYYY-MM-DD`, today and tomorrow, for the day picker.
    pub today: String,
    pub tomorrow: String,
    pub meetings: Vec<MeetingRow>,
    pub lines: Vec<LineRow>,
    pub waiting: Vec<WaitingRow>,
    pub done_today: usize,
    /// Something arrived that the user has not seen (R-21): Today's part of the mark, which Home's
    /// dot shows.
    pub has_new: bool,
    /// The open tasks dated after today, by day (#531). Home fills it ([`later_days`]); the
    /// quick sheet leaves it empty for now.
    pub later: Vec<LaterDay>,
}

pub(super) fn hhmm(at: UtcDateTime, zone: &dyn Zone) -> String {
    let t = at.to_offset(zone.offset_at(at)).time();
    format!("{:02}:{:02}", t.hour(), t.minute())
}

/// Builds the Today block from the view and today's meetings at `now`.
pub fn today_page(
    view: &TodayView,
    meetings: &[sync::Meeting],
    now: UtcDateTime,
    zone: &dyn Zone,
) -> TodayPage {
    let next = meetings.iter().position(|m| m.start > now);
    let meetings = meetings
        .iter()
        .enumerate()
        .map(|(i, m)| MeetingRow {
            title: m.title.clone(),
            start: hhmm(m.start, zone),
            end: hhmm(m.end, zone),
            link: m.url.clone(),
            // Rounded up, so a meeting 30 s away is "in 1 min", never "in 0 min".
            starts_in_min: (Some(i) == next).then(|| ((m.start - now).whole_seconds() + 59) / 60),
            now: m.start <= now && now < m.end,
            past: m.end <= now,
        })
        .collect();
    let lines = view
        .lines
        .iter()
        .map(|l| {
            let mut marks = Vec::new();
            if l.new {
                marks.push("new".to_owned());
            }
            match l.group {
                Group::Unblocked {
                    blocker_dropped: true,
                } => marks.push("blocker dropped".to_owned()),
                Group::Unblocked { .. } => marks.push("unblocked".to_owned()),
                _ => {}
            }
            if let Some(due) = l.due {
                if due.date < view.date {
                    marks.push("overdue".to_owned());
                } else if let (true, Some(t)) = (due.date == view.date, due.time) {
                    marks.push(format!("due {:02}:{:02}", t.hour(), t.minute()));
                }
            }
            LineRow {
                id: l.id,
                title: l.title.clone(),
                marks,
                stale: l.stale,
                rolled: l.rolled,
                reply: false,
            }
        })
        .collect::<Vec<_>>();
    let waiting = view
        .waiting
        .iter()
        .map(|w| WaitingRow {
            id: w.id,
            title: w.title.clone(),
            on: w.on.clone(),
            new: w.new,
        })
        .collect::<Vec<_>>();
    let has_new = view.lines.iter().any(|l| l.new) || view.waiting.iter().any(|w| w.new);
    TodayPage {
        today: view.date.to_string(),
        tomorrow: view.date.next_day().unwrap_or(view.date).to_string(),
        meetings,
        lines,
        waiting,
        done_today: view.done_today,
        has_new,
        later: Vec::new(),
    }
}

/// Later's days from [`order_later`]'s lines, which are in day order (#531).
pub fn later_days(lines: &[LaterLine<'_>], today: Date) -> Vec<LaterDay> {
    let mut days: Vec<LaterDay> = Vec::new();
    for line in lines {
        let task = line.task;
        let mut marks = Vec::new();
        // "by", not "due": a deadline days away is not a warning (review of PR 531).
        if let Some(due) = task.due {
            marks.push(match due.time {
                _ if due.date != line.day => format!("by {}", later_label(due.date, today)),
                Some(t) => format!("by {:02}:{:02}", t.hour(), t.minute()),
                None => "deadline".to_owned(),
            });
        }
        if let Some(on) = line.on {
            marks.push(format!("after {}", on.title));
        }
        let row = LineRow {
            id: task.id,
            title: task.title.clone(),
            marks,
            stale: false,
            rolled: task.rolled,
            reply: false,
        };
        let key = line.day.to_string();
        match days.last_mut() {
            Some(last) if last.day == key => last.lines.push(row),
            _ => days.push(LaterDay {
                day: key,
                label: later_label(line.day, today),
                lines: vec![row],
            }),
        }
    }
    days
}

/// "Tomorrow", the weekday name up to six days ahead, then the short date, with the year when
/// it is not this year's.
fn later_label(day: Date, today: Date) -> String {
    match (day - today).whole_days() {
        1 => "Tomorrow".to_owned(),
        2..=6 => day.weekday().to_string(),
        _ if day.year() != today.year() => {
            format!("{} {}", crate::calendar::short_day(day), day.year())
        }
        _ => crate::calendar::short_day(day),
    }
}

/// Marks the Reply tasks of `page` (spec 381 R-9): lines mirrored by a mail pull named in
/// `mirrors`, which is empty with the 0.3 preview off. Today's order is untouched.
pub fn mark_replies(page: &mut TodayPage, view: &TodayView, mirrors: &[String]) {
    for row in &mut page.lines {
        row.reply = view.lines.iter().any(|l| {
            l.id == row.id && l.mirror.as_ref().is_some_and(|m| mirrors.contains(&m.name))
        });
    }
}

/// The link Reply opens for a mirrored mail (spec 381 R-5): its thread in Gmail, from the mail
/// pull of the mirror's name (`pulls` holds each mail pull's server, link and done label), in
/// the thread's own account once its address is known from `store` (#452).
pub fn reply_link(
    mirror: &hyperme_core::brief::MirrorRef,
    pulls: &[(String, Option<String>, Option<String>)],
    store: &dyn hyperme_core::sync::MailStore,
) -> Option<String> {
    let (_, template, done) = pulls.iter().find(|(server, _, _)| *server == mirror.name)?;
    let address = mirror
        .account
        .as_deref()
        .and_then(|account| hyperme_core::mail::account_address(store, account, done.as_deref()));
    hyperme_core::mail::thread_link(template.as_deref()?, &mirror.reference, address.as_deref())
}

/// A `YYYY-MM-DD` day, as the page's day picker sends it.
pub fn parse_day(text: &str) -> Option<Date> {
    let mut parts = text.splitn(3, '-').map(str::parse::<i32>);
    let (y, m, d) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    let month = time::Month::try_from(u8::try_from(m).ok()?).ok()?;
    Date::from_calendar_date(y, month, u8::try_from(d).ok()?).ok()
}

/// What a row in Today does (R-4, R-14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Done,
    Drop,
    /// Plan it for tomorrow.
    Tomorrow,
    /// Plan it for this day.
    Move(Date),
    Rename(String),
    /// Keep a stale task in today, asking no more (R-14).
    Keep,
}

/// Adds a task for today from Home's one-line field (R-1, R-4).
pub async fn add_today(
    store: &SqliteTaskStore,
    title: &str,
    today: Date,
    now_ms: i64,
) -> Result<TaskId, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("Type what to do".to_owned());
    }
    let id = store
        .add(NewTask {
            title: title.to_owned(),
            notes: None,
            day: Some(today),
            due: None,
            source: Source::HyperMe,
            blocked_by: Vec::new(),
            created_at: now_ms,
            arrived_day: today,
            check_date: false,
        })
        .await
        .map_err(|e| e.to_string())?;
    store
        .count(today, hyperme_platform::task_store::DayCounter::Captured, 1)
        .map_err(|e| e.to_string())?;
    Ok(id)
}

/// Applies a row action and counts it in the day log (R-4, R-29).
pub async fn act(
    store: &SqliteTaskStore,
    id: TaskId,
    action: Act,
    today: Date,
    now_ms: i64,
) -> Result<(), String> {
    use hyperme_platform::task_store::DayCounter;
    let e = |e: hyperme_core::tasks::TaskError| e.to_string();
    let day = |day: Date| TaskUpdate {
        title: None,
        notes: None,
        day: Some(Some(day)),
        due: None,
    };
    match action {
        Act::Done | Act::Drop => {
            let (how, counter) = match action {
                Act::Done => (Finish::Done, DayCounter::Done),
                _ => (Finish::Dropped, DayCounter::Dropped),
            };
            if !store.finish_open(id, how, now_ms).map_err(e)? {
                return Err("This task is already done or dropped".to_owned());
            }
            store.count(today, counter, 1).map_err(e)?;
        }
        Act::Tomorrow | Act::Move(_) => {
            let to = match action {
                Act::Move(to) => to,
                _ => today.next_day().ok_or("no tomorrow")?,
            };
            if to < today {
                return Err("Pick today or a later day".to_owned());
            }
            store.update(id, day(to)).await.map_err(e)?;
            if to > today {
                store.count(today, DayCounter::Moved, 1).map_err(e)?;
            }
        }
        Act::Rename(title) => {
            let title = title.trim();
            if title.is_empty() {
                return Err("A task needs a title".to_owned());
            }
            store
                .update(
                    id,
                    TaskUpdate {
                        title: Some(title.to_owned()),
                        notes: None,
                        day: None,
                        due: None,
                    },
                )
                .await
                .map_err(e)?;
        }
        Act::Keep => store.keep(id, today).map_err(e)?,
    }
    Ok(())
}

/// The day a done task's count belongs to: the day of its `finished_at`, or `today` when the
/// store has no time for it (review of PR 446).
pub fn done_day(finished_at: Option<i64>, today: Date, day_of: impl Fn(i64) -> Date) -> Date {
    finished_at.map_or(today, day_of)
}

/// Undoes Done (⌘Z in the quick sheet, spec 391 R-18): the task is open again, and the done
/// count goes back on the day it was marked done ([`done_day`]; a ⌘Z after the day turned
/// leaves the new day's count alone).
pub async fn undo_done(
    store: &SqliteTaskStore,
    id: TaskId,
    today: Date,
    day_of: impl Fn(i64) -> Date,
) -> Result<(), String> {
    use hyperme_platform::task_store::DayCounter;
    let e = |e: hyperme_core::tasks::TaskError| e.to_string();
    let Some(task) = store
        .task(id)
        .await
        .map_err(e)?
        .filter(|t| t.status == hyperme_core::tasks::Status::Done)
    else {
        return Err("Only a done task can be undone".to_owned());
    };
    store.reopen(id).await.map_err(e)?;
    store
        .uncount(
            done_day(task.finished_at, today, day_of),
            DayCounter::Done,
            1,
        )
        .map_err(e)?;
    Ok(())
}

// --- The app's wiring ----------------------------------------------------------------------
