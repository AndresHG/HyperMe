//! "Remind me later" on a to-do's row (specs/1291-alerts, R-20 to R-23, R-31): what the choices
//! say, putting it off, bringing it back, and the undo of either. The times are read by
//! `hyperme_core::commands::remind`; the undo is the one a voice command has.

use hyperme_core::commands::remind::{self, NoReminder};
use hyperme_core::commands::task_actions::{self, Undo, UndoError};
use hyperme_core::tasks::{Reminder, TaskGuard};
use hyperme_platform::task_store::DayCounter;

use super::*;

/// One choice of "Remind me later" as a menu shows it (R-20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct RemindChoice {
    /// The digit that picks it, 1 to 5.
    pub key: u8,
    pub label: String,
    /// When that is: "15:30", "Thu 24, 09:00".
    pub at: String,
}

/// When a to-do comes back, as its row is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum When {
    /// A choice by its digit, counted from now.
    Choice(u8),
    /// The words typed in the field (R-21).
    Words(String),
    /// A day of the calendar, at 9:00 (R-22).
    Day(Date),
    /// "Bring back now" (R-31).
    Now,
}

/// What the field says to a time already past (R-21).
pub const PAST: &str = "That time has already passed";
/// What the field says to words with no time in them.
pub const NOT_A_TIME: &str = "Type a day or a time, like “Thursday” or “in 2 hours”";

/// The choices 1 to 5 now; "6 Pick a day and time" has no time yet, so the lists add it.
pub fn remind_choices(now: UtcDateTime, zone: &dyn Zone, rules: &DayRules) -> Vec<RemindChoice> {
    remind::choices(now, zone, rules)
        .into_iter()
        .map(|c| RemindChoice {
            key: c.key,
            label: c.label.to_owned(),
            at: remind::shown(&c.reminder, now, zone),
        })
        .collect()
}

/// What puts one to-do back as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PutBack {
    undo: Undo,
    /// The day whose log counted it as moved.
    moved: Option<Date>,
}

/// Puts to-do `id` off to `when`, or brings it back; what is written is returned with its undo.
/// Putting off past today counts as moved, as Tomorrow did.
pub async fn put_off(
    store: &SqliteTaskStore,
    id: TaskId,
    when: When,
    now: UtcDateTime,
    zone: &(dyn Zone + Sync),
    rules: &DayRules,
) -> Result<PutBack, String> {
    let e = |e: hyperme_core::tasks::TaskError| e.to_string();
    let task = open_task(store, id).await?;
    let reminder = match when {
        When::Now => None,
        When::Choice(key) => Some(
            remind::choices(now, zone, rules)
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
        When::Day(day) => Some(Reminder::on(day, None, zone)),
    };
    let change = match reminder {
        Some(reminder) => task.put_off(reminder, now, zone, rules).ok_or(PAST)?,
        None => task.bring_back(now, zone, rules),
    };
    let (today, _) = today_of(zone, rules, now);
    let moved = reminder
        .is_some_and(|r| rules.day_of(r.local_in(zone)) > today)
        .then_some(today);
    let before = task.before(&change);
    store.update(id, change).await.map_err(e)?;
    // As it is stored now: the undo stops if it changes again.
    let written = open_task(store, id).await?;
    if let Some(day) = moved {
        store.count(day, DayCounter::Moved, 1).map_err(e)?;
    }
    Ok(PutBack {
        undo: Undo::Restore {
            written: Box::new(TaskGuard::of(&written)),
            before,
            unblock: None,
            remove: None,
        },
        moved,
    })
}

async fn open_task(
    store: &SqliteTaskStore,
    id: TaskId,
) -> Result<hyperme_core::tasks::Task, String> {
    let open = store.open().await.map_err(|e| e.to_string())?;
    open.into_iter()
        .find(|t| t.id == id)
        .ok_or_else(|| "This task is already done or dropped".to_owned())
}

/// ⌘Z after [`put_off`]: the to-do is as it was, with the reminder, day and roll-overs it had. One
/// changed since is left alone, as a voice command's is.
pub async fn put_back(store: &SqliteTaskStore, back: PutBack) -> Result<(), UndoError> {
    task_actions::undo(back.undo, store).await?;
    if let Some(day) = back.moved {
        store.uncount(day, DayCounter::Moved, 1)?;
    }
    Ok(())
}

/// What was put off or brought back in this run of the app, the last one last: Home and the quick
/// panel undo by to-do.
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
