//! "Remind me later" on a to-do's row (specs/1291-alerts, R-20 to R-23, R-31): what the choices
//! say, putting it off, bringing it back, and the undo of either. The times are read by
//! `hyperme_core::commands::remind`; the undo is the one a voice command has.

use hyperme_core::commands::remind::{self, NoReminder};
use hyperme_core::commands::task_actions::{self, Undo, UndoError};
use hyperme_core::tasks::{Reminder, RevertStep, TaskGuard};
use hyperme_platform::task_store::DayCounter;

use super::*;

pub use crate::pill::RemindChoice;

/// "0 At 16:00", first on an alert of one to-do ahead of its time (R-20).
pub const AT_ITS_TIME: u8 = 0;
/// "6 Pick a day and time": it needs a field, so an alert opens the quick panel for it (R-25).
pub const PICK_A_TIME: u8 = 6;

/// The choices as an alert shows them, `ahead` the hour of its one to-do still ahead of its time.
pub fn alert_choices(
    ahead: Option<String>,
    now: UtcDateTime,
    zone: &dyn Zone,
    rules: &DayRules,
) -> Vec<RemindChoice> {
    let choice = |key, label: String| RemindChoice {
        key,
        label,
        at: String::new(),
    };
    let mut choices = remind_choices(now, zone, rules);
    if let Some(hour) = ahead {
        choices.insert(0, choice(AT_ITS_TIME, format!("At {hour}")));
    }
    choices.push(choice(PICK_A_TIME, "Pick a day and time".to_owned()));
    choices
}

/// When a to-do comes back, as its row is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    /// A choice by its digit, counted from now.
    Choice(u8),
    /// The words typed in the field (R-21).
    Words(String),
    /// A day of the calendar, at the hour of a day with none (R-22).
    Day(Date),
    /// "Bring back now" (R-31).
    Now,
}

/// What the field says to a time already past (R-21).
pub const PAST: &str = "That time has already passed";
/// What the field says to words with no time in them.
pub const NOT_A_TIME: &str = "Type a day or a time, like “Thursday” or “in 2 hours”";

/// The choices with their times. Those that are a day come back at the hour Settings has for a day
/// with none (R-62).
fn timed_choices(now: UtcDateTime, zone: &dyn Zone, rules: &DayRules) -> Vec<remind::Choice> {
    let mut choices = remind::choices(now, zone, rules);
    for choice in &mut choices {
        if let Some(local) = choice.reminder.local {
            choice.reminder = Reminder::on(local.date(), Some(rules.no_hour), zone);
        }
    }
    choices
}

/// The choices 1 to 5 now; "6 Pick a day and time" has no time yet, so the lists add it.
pub fn remind_choices(now: UtcDateTime, zone: &dyn Zone, rules: &DayRules) -> Vec<RemindChoice> {
    timed_choices(now, zone, rules)
        .into_iter()
        .map(|c| RemindChoice {
            key: c.key,
            label: c.label.to_owned(),
            at: remind::shown(&c.reminder, now, zone),
        })
        .collect()
}

/// What was put off, and what puts it back as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PutBack {
    undo: Vec<Undo>,
    /// The day whose log counted them as moved.
    moved: Option<Date>,
    /// When they come back, as the choices show it; `None` when brought back.
    pub to: Option<String>,
    pub titles: Vec<String>,
}

/// Puts the to-dos `ids` off to `when`, or brings them back, all of them or none; what is written is
/// returned with its undo. One that is finished by now is left out, unless there is no other.
/// Putting off past today counts as moved, as Tomorrow did.
pub async fn put_off(
    store: &SqliteTaskStore,
    ids: &[TaskId],
    when: When,
    now: UtcDateTime,
    zone: &(dyn Zone + Sync),
    rules: &DayRules,
) -> Result<PutBack, String> {
    let e = |e: hyperme_core::tasks::TaskError| e.to_string();
    let tasks = open_tasks(store, ids).await?;
    let reminder = match when {
        When::Now => None,
        When::Choice(key) => Some(
            timed_choices(now, zone, rules)
                .into_iter()
                .find(|c| c.key == key)
                .ok_or_else(|| format!("{key} is not a choice"))?
                .reminder,
        ),
        When::Words(words) => Some(remind::read(&words, now, zone, rules).map_err(
            |why| match why {
                NoReminder::Past => PAST,
                NoReminder::NotRead | NoReminder::Open => NOT_A_TIME,
            },
        )?),
        When::Day(day) => Some(Reminder::on(day, Some(rules.no_hour), zone)),
    };
    let mut before = Vec::new();
    let mut steps = Vec::new();
    for task in &tasks {
        let change = match reminder {
            Some(reminder) => task.put_off(reminder, now, zone, rules).ok_or(PAST)?,
            None => task.bring_back(now, zone, rules),
        };
        before.push((task.id, task.before(&change)));
        steps.push(RevertStep::Restore {
            task: TaskGuard::of(task),
            before: change,
            unblock: None,
        });
    }
    let (today, _) = today_of(zone, rules, now);
    let moved = reminder
        .is_some_and(|r| rules.day_of(r.local_in(zone)) > today)
        .then_some(today);
    // One transaction, as an undo's: a to-do changed since it was read stops all of it.
    store.revert(steps, false).await.map_err(e)?;
    // Written: nothing from here on may say that it was not. As they are stored now, so that the
    // undo stops if one changes again; unread, there is nothing ⌘Z can bring back, and it says so.
    let written = open_tasks(store, ids).await.unwrap_or_else(|why| {
        tracing::warn!("a put-off has no undo: {why}");
        Vec::new()
    });
    let undo: Vec<Undo> = before
        .into_iter()
        .filter_map(|(id, before)| {
            let written = written.iter().find(|t| t.id == id)?;
            Some(Undo::Restore {
                written: Box::new(TaskGuard::of(written)),
                before,
                unblock: None,
                remove: None,
            })
        })
        .collect();
    let counted = moved.filter(|day| {
        let counted = store.count(*day, DayCounter::Moved, undo.len() as u32);
        if let Err(why) = &counted {
            tracing::warn!("a put-off is not in the day's count: {why}");
        }
        counted.is_ok()
    });
    Ok(PutBack {
        undo,
        moved: counted,
        to: reminder.map(|r| remind::shown(&r, now, zone)),
        titles: tasks.into_iter().map(|t| t.title).collect(),
    })
}

/// The to-dos `ids` still open, in that order; an error when none is.
pub(super) async fn open_tasks(
    store: &SqliteTaskStore,
    ids: &[TaskId],
) -> Result<Vec<hyperme_core::tasks::Task>, String> {
    let open = store.open().await.map_err(|e| e.to_string())?;
    let tasks: Vec<_> = (ids.iter())
        .filter_map(|id| open.iter().find(|t| t.id == *id).cloned())
        .collect();
    if tasks.is_empty() {
        return Err("This task is already done or dropped".to_owned());
    }
    Ok(tasks)
}

/// ⌘Z after [`put_off`]: the to-dos are as they were, with the reminder, day and roll-overs they
/// had. With one changed since nothing is, as with a voice command's.
pub async fn put_back(store: &SqliteTaskStore, back: PutBack) -> Result<(), UndoError> {
    let n = back.undo.len() as u32;
    task_actions::undo_all(back.undo, store).await?;
    if let Some(day) = back.moved {
        // They are back: a count that fails does not say otherwise.
        if let Err(why) = store.uncount(day, DayCounter::Moved, n) {
            tracing::warn!("an undone put-off is still in the day's count: {why}");
        }
    }
    Ok(())
}

/// What was put off or brought back in this run of the app, the last one last: Home and the quick
/// panel undo by to-do, several put off together by the first.
static PUT_BACKS: std::sync::Mutex<Vec<(TaskId, PutBack)>> = std::sync::Mutex::new(Vec::new());

pub(super) fn keep_put_back(id: TaskId, back: PutBack) {
    let mut kept = PUT_BACKS.lock().unwrap_or_else(|p| p.into_inner());
    kept.push((id, back));
}

/// Takes the last undo of to-do `id`, which runs once.
pub(super) fn take_put_back(id: TaskId) -> Option<PutBack> {
    let mut kept = PUT_BACKS.lock().unwrap_or_else(|p| p.into_inner());
    let at = kept.iter().rposition(|(of, _)| *of == id)?;
    Some(kept.remove(at).1)
}

/// Why ⌘Z on a put-off to-do can never work now: it was changed since, or is finished or gone.
pub const CHANGED_SINCE: &str = "Changed since, so it stays as it is now";

/// Undoes the last "Remind me later" or "Bring back now" on to-do `id`. One the store could not run
/// is kept, so ⌘Z can try again.
pub(super) async fn put_back_kept(store: &SqliteTaskStore, id: TaskId) -> Result<(), String> {
    let back = take_put_back(id).ok_or(CHANGED_SINCE)?;
    match put_back(store, back.clone()).await {
        Ok(()) => Ok(()),
        Err(UndoError::EditedSince | UndoError::NothingLeft) => Err(CHANGED_SINCE.to_owned()),
        Err(UndoError::Store(why)) => {
            keep_put_back(id, back);
            Err(why.to_string())
        }
    }
}
