//! Task commands (specs/27-voice-commands, R-11, R-13, R-15, R-22, R-24; specs/92-daily-tasks,
//! R-2 to R-4, R-8, R-9): a valid call to `add_tasks`, `update_task` or `finish_task` becomes a
//! [`Plan`], the change it makes and the questions still open. Nothing is written while a
//! question is open (R-24, R-11); then [`apply`] writes the change at once (T-3) and returns what
//! [`undo`] needs for ⌘Z.

use serde_json::Value;
use time::{Date, Time};

use super::dates::{CheckedDate, DateCheck};
use super::tools::ValidCall;
use crate::dictionary;
use crate::tasks::{Due, Finish, NewTask, Source, Task, TaskError, TaskId, TaskStore, TaskUpdate};

/// The most candidates a card lists, keyed 1, 2, 3 (R-24).
const MOST_CANDIDATES: usize = 3;

/// A task named in a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    Task(TaskId),
    /// An earlier task of the same add: the one before, in a chain (R-8).
    Earlier(usize),
    /// A blocker named but not on the list, added as a new task first (spec 92, R-9).
    New(String),
    /// Waiting for the answer to a question.
    Asked,
    /// No link: the user declined to add the blocker.
    Nothing,
}

/// One task to add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddTask {
    pub title: String,
    pub notes: Option<String>,
    pub day: Option<Date>,
    pub due: Option<Due>,
    pub after: Option<Pick>,
}

/// What a task command changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Add(Vec<AddTask>),
    Update {
        task: Pick,
        update: TaskUpdate,
        after: Option<Pick>,
    },
    Finish {
        task: Pick,
        how: Finish,
    },
}

/// Where a question's answer goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The task an update or finish acts on.
    Target,
    /// The blocker of the added task at this index, or of the update (`None`).
    After(Option<usize>),
    /// The day of the added task at this index, or of the update.
    Day(Option<usize>),
    /// The due date of the added task at this index, or of the update.
    Due(Option<usize>),
}

/// What the card asks before anything is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// Several open tasks match the words (R-24): 1, 2, 3 picks one.
    WhichTask {
        slot: Slot,
        said: String,
        candidates: Vec<(TaskId, String)>,
    },
    /// No open task matches a named blocker (spec 92, R-9): 1 adds it as a new task, 2 adds no
    /// link.
    AddBlocker { slot: Slot, said: String },
    /// The words and the model's ISO value disagree (R-11): 1 takes ours, 2 the model's.
    WhichDate {
        slot: Slot,
        said: String,
        ours: String,
        model: String,
    },
}

/// A change and the questions still open, answered in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub change: Change,
    pub questions: Vec<Question>,
}

/// Why a call cannot become a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// No open task matches the words; nothing changes.
    NoTask(String),
    /// Not a task tool.
    NotATaskTool(String),
}

/// Why an answer was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerError {
    NoQuestion,
    OutOfRange,
}

/// What was written, for the card and for ⌘Z.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    /// The tasks added, in order, or the one task changed.
    pub ids: Vec<TaskId>,
    pub undo: Undo,
}

/// How to reverse what [`apply`] wrote (R-15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undo {
    /// Remove these added tasks, with their links.
    Remove(Vec<TaskId>),
    /// Put a task's fields back, and remove the link the update added.
    Restore {
        id: TaskId,
        before: TaskUpdate,
        unblock: Option<TaskId>,
        /// A blocker the update added as a new task.
        remove: Option<TaskId>,
    },
    /// Open a finished task again.
    Reopen(TaskId),
}

/// The plan for `call`, with its dates checked against the words (`dates`) and its named tasks
/// matched against `open`.
pub fn plan(call: &ValidCall, dates: &[CheckedDate], open: &[Task]) -> Result<Plan, PlanError> {
    let args = &call.arguments;
    let mut questions = Vec::new();
    let change = match call.tool.name.as_str() {
        "add_tasks" => {
            let chain = args["chain"].as_bool().unwrap_or(false);
            let items = args["tasks"].as_array().cloned().unwrap_or_default();
            let mut tasks = Vec::new();
            for (i, item) in items.iter().enumerate() {
                let at = Some(i);
                let pointer = format!("/tasks/{i}");
                let after = match text(item, "after") {
                    Some(said) => Some(blocker(Slot::After(at), &said, open, &mut questions)),
                    None if chain && i > 0 => Some(Pick::Earlier(i - 1)),
                    None => None,
                };
                tasks.push(AddTask {
                    title: text(item, "title").unwrap_or_default(),
                    notes: text(item, "notes"),
                    day: date(dates, &pointer, "day", Slot::Day(at), &mut questions)
                        .map(|(d, _)| d),
                    due: date(dates, &pointer, "due", Slot::Due(at), &mut questions)
                        .map(|(date, time)| Due { date, time }),
                    after,
                });
            }
            Change::Add(tasks)
        }
        "update_task" => {
            let task = target(args, open, &mut questions)?;
            let update = TaskUpdate {
                title: text(args, "title"),
                notes: text(args, "notes").map(Some),
                day: date(dates, "", "day", Slot::Day(None), &mut questions).map(|(d, _)| Some(d)),
                due: date(dates, "", "due", Slot::Due(None), &mut questions)
                    .map(|(date, time)| Some(Due { date, time })),
            };
            let after = text(args, "after")
                .map(|said| blocker(Slot::After(None), &said, open, &mut questions));
            Change::Update {
                task,
                update,
                after,
            }
        }
        "finish_task" => Change::Finish {
            task: target(args, open, &mut questions)?,
            how: match args["how"].as_str() {
                Some("dropped") => Finish::Dropped,
                _ => Finish::Done,
            },
        },
        other => return Err(PlanError::NotATaskTool(other.to_owned())),
    };
    Ok(Plan { change, questions })
}

impl Plan {
    /// Answers the first open question with the 0-based choice the card's key gave.
    pub fn answer(&mut self, choice: usize) -> Result<(), AnswerError> {
        let question = self
            .questions
            .first()
            .ok_or(AnswerError::NoQuestion)?
            .clone();
        match question {
            Question::WhichTask {
                slot, candidates, ..
            } => {
                let (id, _) = candidates.get(choice).ok_or(AnswerError::OutOfRange)?;
                self.set_pick(slot, Pick::Task(*id));
            }
            Question::AddBlocker { slot, said } => match choice {
                0 => self.set_pick(slot, Pick::New(said)),
                1 => self.set_pick(slot, Pick::Nothing),
                _ => return Err(AnswerError::OutOfRange),
            },
            Question::WhichDate {
                slot, ours, model, ..
            } => {
                let value = match choice {
                    0 => ours,
                    1 => model,
                    _ => return Err(AnswerError::OutOfRange),
                };
                let (date, time) = parse_iso(&value).ok_or(AnswerError::OutOfRange)?;
                self.set_date(slot, date, time);
            }
        }
        self.questions.remove(0);
        Ok(())
    }

    fn set_pick(&mut self, slot: Slot, pick: Pick) {
        match (&mut self.change, slot) {
            (Change::Update { task, .. } | Change::Finish { task, .. }, Slot::Target) => {
                *task = pick;
            }
            (Change::Add(tasks), Slot::After(Some(i))) => {
                if let Some(t) = tasks.get_mut(i) {
                    t.after = Some(pick);
                }
            }
            (Change::Update { after, .. }, Slot::After(None)) => *after = Some(pick),
            _ => {}
        }
    }

    fn set_date(&mut self, slot: Slot, date: Date, time: Option<Time>) {
        match (&mut self.change, slot) {
            (Change::Add(tasks), Slot::Day(Some(i))) => {
                if let Some(t) = tasks.get_mut(i) {
                    t.day = Some(date);
                }
            }
            (Change::Add(tasks), Slot::Due(Some(i))) => {
                if let Some(t) = tasks.get_mut(i) {
                    t.due = Some(Due { date, time });
                }
            }
            (Change::Update { update, .. }, Slot::Day(None)) => update.day = Some(Some(date)),
            (Change::Update { update, .. }, Slot::Due(None)) => {
                update.due = Some(Some(Due { date, time }));
            }
            _ => {}
        }
    }
}

/// Writes `plan` (R-13: a local change runs at once). Refused while a question is open. A due
/// date with no day said plans the task for the due date (spec 92, AC-1).
pub async fn apply<S: TaskStore + Sync>(
    plan: Plan,
    store: &S,
    now_ms: i64,
    today: Date,
) -> Result<Applied, TaskError> {
    if !plan.questions.is_empty() {
        return Err(TaskError::Store(crate::traits::Error {
            kind: crate::traits::ErrorKind::Other,
            message: "a question is still open".to_owned(),
        }));
    }
    let new = |title: String| NewTask {
        title,
        notes: None,
        day: None,
        due: None,
        source: Source::HyperMe,
        blocked_by: vec![],
        created_at: now_ms,
        arrived_day: today,
        check_date: false,
    };
    match plan.change {
        Change::Add(tasks) => {
            let mut ids: Vec<TaskId> = Vec::new();
            let mut added: Vec<TaskId> = Vec::new();
            for task in tasks {
                let mut blocked_by = Vec::new();
                match task.after {
                    Some(Pick::Task(id)) => blocked_by.push(id),
                    Some(Pick::Earlier(i)) => blocked_by.extend(ids.get(i).copied()),
                    Some(Pick::New(said)) => {
                        let id = store.add(new(said)).await?;
                        added.push(id);
                        blocked_by.push(id);
                    }
                    Some(Pick::Asked | Pick::Nothing) | None => {}
                }
                let id = store
                    .add(NewTask {
                        notes: task.notes,
                        day: task.day.or(task.due.map(|d| d.date)),
                        due: task.due,
                        blocked_by,
                        ..new(task.title)
                    })
                    .await?;
                ids.push(id);
                added.push(id);
            }
            added.reverse();
            Ok(Applied {
                ids,
                undo: Undo::Remove(added),
            })
        }
        Change::Update {
            task,
            update,
            after,
        } => {
            let Pick::Task(id) = task else {
                return Err(TaskError::NotFound(0));
            };
            let open = store.open().await?;
            let before = open
                .iter()
                .find(|t| t.id == id)
                .ok_or(TaskError::NotFound(id))?;
            let restore = TaskUpdate {
                title: update.title.as_ref().map(|_| before.title.clone()),
                notes: update.notes.as_ref().map(|_| before.notes.clone()),
                day: update.day.map(|_| before.day),
                due: update.due.map(|_| before.due),
            };
            let had = before.blocked_by.clone();
            store.update(id, update).await?;
            let mut unblock = None;
            let mut remove = None;
            let blocker = match after {
                Some(Pick::Task(b)) => Some(b),
                Some(Pick::New(said)) => {
                    let b = store.add(new(said)).await?;
                    remove = Some(b);
                    Some(b)
                }
                _ => None,
            };
            if let Some(b) = blocker
                && !had.contains(&b)
            {
                store.block(id, b).await?;
                unblock = Some(b);
            }
            Ok(Applied {
                ids: vec![id],
                undo: Undo::Restore {
                    id,
                    before: restore,
                    unblock,
                    remove,
                },
            })
        }
        Change::Finish { task, how } => {
            let Pick::Task(id) = task else {
                return Err(TaskError::NotFound(0));
            };
            store.finish(id, how, now_ms).await?;
            Ok(Applied {
                ids: vec![id],
                undo: Undo::Reopen(id),
            })
        }
    }
}

/// Reverses an [`apply`] (R-15).
pub async fn undo<S: TaskStore + Sync>(undo: &Undo, store: &S) -> Result<(), TaskError> {
    match undo {
        Undo::Remove(ids) => {
            for id in ids {
                store.remove(*id).await?;
            }
        }
        Undo::Restore {
            id,
            before,
            unblock,
            remove,
        } => {
            store.update(*id, before.clone()).await?;
            if let Some(b) = unblock {
                store.unblock(*id, *b).await?;
            }
            if let Some(b) = remove {
                store.remove(*b).await?;
            }
        }
        Undo::Reopen(id) => store.reopen(*id).await?,
    }
    Ok(())
}

/// The task a command saves offline (R-22): the spoken words as its title, no date read from
/// them, marked to check the date.
pub fn offline(words: &str, now_ms: i64, today: Date) -> NewTask {
    NewTask {
        title: words.trim().to_owned(),
        notes: None,
        day: None,
        due: None,
        source: Source::HyperMe,
        blocked_by: vec![],
        created_at: now_ms,
        arrived_day: today,
        check_date: true,
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value[key]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// The task an update or finish acts on.
fn target(args: &Value, open: &[Task], questions: &mut Vec<Question>) -> Result<Pick, PlanError> {
    let said = text(args, "task").unwrap_or_default();
    let found = matching(&said, open);
    match found.as_slice() {
        [] => Err(PlanError::NoTask(said)),
        [one] => Ok(Pick::Task(one.id)),
        many => {
            questions.push(Question::WhichTask {
                slot: Slot::Target,
                said,
                candidates: candidates(many),
            });
            Ok(Pick::Asked)
        }
    }
}

/// A blocker named by description (spec 92, R-9).
fn blocker(slot: Slot, said: &str, open: &[Task], questions: &mut Vec<Question>) -> Pick {
    let found = matching(said, open);
    match found.as_slice() {
        [one] => Pick::Task(one.id),
        [] => {
            questions.push(Question::AddBlocker {
                slot,
                said: said.to_owned(),
            });
            Pick::Asked
        }
        many => {
            questions.push(Question::WhichTask {
                slot,
                said: said.to_owned(),
                candidates: candidates(many),
            });
            Pick::Asked
        }
    }
}

fn candidates(tasks: &[&Task]) -> Vec<(TaskId, String)> {
    tasks
        .iter()
        .take(MOST_CANDIDATES)
        .map(|t| (t.id, t.title.clone()))
        .collect()
}

/// Words that say nothing about which task: articles, possessives and the like.
const FILLER: [&str; 28] = [
    "the", "a", "an", "to", "my", "of", "for", "with", "and", "on", "task", "after", "el", "la",
    "los", "las", "lo", "de", "del", "un", "una", "mi", "para", "con", "al", "y", "tarea",
    "despues",
];

fn significant(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(dictionary::key)
        .filter(|w| !FILLER.contains(&w.as_str()))
        .collect()
}

/// The open tasks whose title holds every significant word said, in list order. A word matches
/// a title word that starts with it or that it starts with ("insurance" and "insurer" do not).
fn matching<'t>(said: &str, open: &'t [Task]) -> Vec<&'t Task> {
    let words = significant(said);
    if words.is_empty() {
        return Vec::new();
    }
    open.iter()
        .filter(|task| {
            let title = significant(&task.title);
            words.iter().all(|w| {
                title.iter().any(|t| {
                    t == w
                        || (w.len() >= 4
                            && t.len() >= 4
                            && (t.starts_with(w.as_str()) || w.starts_with(t.as_str())))
                })
            })
        })
        .collect()
}

/// The date a field ends with: the words' value when they agree or the model gave none, the
/// model's when the words could not be read, and a question when the two disagree (R-11).
fn date(
    dates: &[CheckedDate],
    pointer: &str,
    key: &str,
    slot: Slot,
    questions: &mut Vec<Question>,
) -> Option<(Date, Option<Time>)> {
    let field = format!("{pointer}/{key}");
    let checked = dates.iter().find(|d| d.field == field)?;
    match &checked.check {
        DateCheck::Agree(value) | DateCheck::WordsOnly(value) | DateCheck::ModelOnly(value) => {
            parse_iso(value)
        }
        DateCheck::Disagree { ours, model } => {
            questions.push(Question::WhichDate {
                slot,
                said: checked.words.clone(),
                ours: ours.clone(),
                model: model.clone(),
            });
            None
        }
    }
}

/// `2026-11-27`, or `2026-11-27T10:00` with seconds and an offset that are ignored.
fn parse_iso(value: &str) -> Option<(Date, Option<Time>)> {
    let year: i32 = value.get(..4)?.parse().ok()?;
    let month: u8 = value.get(5..7)?.parse().ok()?;
    let day: u8 = value.get(8..10)?.parse().ok()?;
    let date = Date::from_calendar_date(year, time::Month::try_from(month).ok()?, day).ok()?;
    let time = match value.get(10..11) {
        Some("T") => {
            let h: u8 = value.get(11..13)?.parse().ok()?;
            let m: u8 = value.get(14..16)?.parse().ok()?;
            Some(Time::from_hms(h, m, 0).ok()?)
        }
        _ => None,
    };
    Some((date, time))
}
