//! Task commands (specs/27-voice-commands, R-11, R-13, R-15, R-22, R-24; specs/92-daily-tasks,
//! R-2 to R-4, R-8, R-9): a valid call to `add_tasks`, `update_task` or `finish_task` becomes a
//! [`Plan`], the change it makes and the questions still open. Nothing is written while a
//! question is open (R-24); then [`apply`] writes the change at once (T-3) and returns what
//! [`undo`] needs for ⌘Z.

use serde_json::Value;
use time::{Date, Time};

use super::dates::{CheckedDate, DateCheck};
use super::tools::ValidCall;
use crate::dictionary;
use crate::schedule::Zone;
use crate::tasks::{
    DayRules, Due, Finish, NewTask, RevertStep, Source, Task, TaskError, TaskGuard, TaskId,
    TaskStore, TaskUpdate,
};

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
    /// More open tasks match than a card can list (R-24): the card asks for a more specific
    /// name instead of offering only some of them.
    TooMany { said: String, count: usize },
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
#[derive(Debug, PartialEq, Eq)]
pub struct Applied {
    /// The tasks added, in order, or the one task changed.
    pub ids: Vec<TaskId>,
    pub undo: Undo,
}

/// How to reverse what [`apply`] wrote (R-15). [`undo`] takes it by value; the app's card slot
/// hands a step out once, so ⌘Z runs once, and the Commands page takes its kept copy from the
/// database once. Both run through [`reverse`]: one transaction in the store, guarded by each
/// task's creation time. `Clone` and serializable so the command log keeps it until midnight
/// (#231; spec 27, R-15a, C-5).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Undo {
    /// Remove these added tasks, with their links, in this order.
    Remove(Vec<TaskGuard>),
    /// Put a task's fields back, and remove the link and the blocker the update added.
    Restore {
        written: Box<TaskGuard>,
        before: TaskUpdate,
        unblock: Option<TaskId>,
        /// A blocker the update added as a new task.
        remove: Option<Box<TaskGuard>>,
    },
    /// Open a finished task again: the task created at `created_at` and finished at
    /// `finished_at`, not a later one with its id or one finished again since.
    Reopen {
        id: TaskId,
        created_at: i64,
        finished_at: Option<i64>,
    },
    /// Take back these changes of the knowledge folder, the last one first (spec 12, R-14): the
    /// folder's own log has what they did. No task is concerned, so [`undo`] has nothing to do.
    Remembered(Vec<String>),
}

/// Why ⌘Z did nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoError {
    /// A task was changed, finished, reopened or removed after the command: undoing would
    /// overwrite that, so nothing is changed (docs/ux/commands-page.md, "Edited since").
    EditedSince,
    /// "Undo anyway" found nothing it may change: every task is gone, replaced or finished
    /// since, so nothing was changed (review of PR 358).
    NothingLeft,
    Store(TaskError),
}

impl From<TaskError> for UndoError {
    fn from(e: TaskError) -> Self {
        UndoError::Store(e)
    }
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
                    Some(said) => Some(blocker(Slot::After(at), &said, open, &mut questions)?),
                    None if chain && i > 0 => Some(Pick::Earlier(i - 1)),
                    None => None,
                };
                tasks.push(AddTask {
                    title: task_title(&text(item, "title").unwrap_or_default()),
                    notes: text(item, "notes"),
                    day: date(dates, &pointer, "day").map(|(d, _)| d),
                    due: date(dates, &pointer, "due").map(|(date, time)| Due { date, time }),
                    after,
                });
            }
            Change::Add(tasks)
        }
        "update_task" => {
            let task = target(args, open, false, &mut questions)?;
            let update = TaskUpdate {
                title: text(args, "title").map(|t| task_title(&t)),
                notes: text(args, "notes").map(Some),
                day: date(dates, "", "day").map(|(d, _)| Some(d)),
                due: date(dates, "", "due").map(|(date, time)| Some(Due { date, time })),
                ..TaskUpdate::default()
            };
            let after = text(args, "after")
                .map(|said| blocker(Slot::After(None), &said, open, &mut questions))
                .transpose()?;
            Change::Update {
                task,
                update,
                after,
            }
        }
        "finish_task" => Change::Finish {
            task: target(args, open, true, &mut questions)?,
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
                0 => self.set_pick(slot, Pick::New(task_title(&said))),
                1 => self.set_pick(slot, Pick::Nothing),
                _ => return Err(AnswerError::OutOfRange),
            },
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
}

/// Writes `plan` (R-13: a local change runs at once). Refused while a question is open. A due
/// date with no day said plans the task for the due date's day by `rules`' day start (spec 92,
/// AC-1 and Day start): due at 02:00 on Saturday is on Friday's list.
///
/// All or nothing: what can be checked is checked before the first write (a blocker that is the
/// task itself or would close a loop, R-7), and a write that fails later puts back what this
/// call already wrote, so a retry never duplicates a task.
pub async fn apply<S: TaskStore + Sync>(
    plan: Plan,
    store: &S,
    now_ms: i64,
    today: Date,
    zone: &(dyn Zone + Sync),
    rules: &DayRules,
) -> Result<Applied, TaskError> {
    if !plan.questions.is_empty() {
        return Err(TaskError::Store(crate::traits::Error {
            kind: crate::traits::ErrorKind::Other,
            message: "a question is still open".to_owned(),
        }));
    }
    let new = |title: String| NewTask {
        title: task_title(&title),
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
            let mut failed = None;
            for task in tasks {
                let mut blocked_by = Vec::new();
                match task.after {
                    Some(Pick::Task(id)) => blocked_by.push(id),
                    Some(Pick::Earlier(i)) => blocked_by.extend(ids.get(i).copied()),
                    Some(Pick::New(said)) => match store.add(new(said)).await {
                        Ok(id) => {
                            added.push(id);
                            blocked_by.push(id);
                        }
                        Err(e) => {
                            failed = Some(e);
                            break;
                        }
                    },
                    Some(Pick::Asked | Pick::Nothing) | None => {}
                }
                let task = NewTask {
                    notes: task.notes,
                    day: task.day.or(task.due.map(|d| match d.time {
                        Some(time) => rules.day_of(d.date.with_time(time)),
                        None => d.date,
                    })),
                    due: task.due,
                    blocked_by,
                    ..new(task.title)
                };
                match store.add(task).await {
                    Ok(id) => {
                        ids.push(id);
                        added.push(id);
                    }
                    Err(e) => {
                        failed = Some(e);
                        break;
                    }
                }
            }
            added.reverse();
            if let Some(error) = failed {
                for id in &added {
                    let _ = store.remove(*id).await;
                }
                return Err(error);
            }
            let open = store.open().await?;
            let written = added
                .iter()
                .filter_map(|id| open.iter().find(|t| t.id == *id).map(TaskGuard::of))
                .collect();
            Ok(Applied {
                ids,
                undo: Undo::Remove(written),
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
            // R-7: a blocker that is the task itself, or that waits on it, is refused before
            // anything is written.
            if let Some(Pick::Task(b)) = after {
                if b == id {
                    return Err(TaskError::Cycle(vec![id]));
                }
                if let Some(path) = crate::tasks::cycle(&open, id, b) {
                    return Err(TaskError::Cycle(path));
                }
            }
            let update = update.given_for(before, zone, rules);
            let restore = before.before(&update);
            let had = before.blocked_by.clone();
            let mut new_blocker = None;
            let mut updated = false;
            let mut unblock = None;
            let result: Result<(), TaskError> = async {
                let blocker = match after {
                    Some(Pick::Task(b)) => Some(b),
                    Some(Pick::New(said)) => {
                        let b = store.add(new(said)).await?;
                        new_blocker = Some(b);
                        Some(b)
                    }
                    _ => None,
                };
                store.update(id, update).await?;
                updated = true;
                if let Some(b) = blocker
                    && !had.contains(&b)
                {
                    store.block(id, b).await?;
                    unblock = Some(b);
                }
                Ok(())
            }
            .await;
            if let Err(error) = result {
                if updated {
                    let _ = store.update(id, restore).await;
                }
                if let Some(b) = new_blocker {
                    let _ = store.remove(b).await;
                }
                return Err(error);
            }
            let open = store.open().await?;
            let written = open
                .iter()
                .find(|t| t.id == id)
                .map(TaskGuard::of)
                .ok_or(TaskError::NotFound(id))?;
            let remove = new_blocker
                .and_then(|b| open.iter().find(|t| t.id == b).map(TaskGuard::of))
                .map(Box::new);
            Ok(Applied {
                ids: vec![id],
                undo: Undo::Restore {
                    written: Box::new(written),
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
            let task = store.task(id).await?.ok_or(TaskError::NotFound(id))?;
            Ok(Applied {
                ids: vec![id],
                undo: Undo::Reopen {
                    id,
                    created_at: task.created_at,
                    finished_at: task.finished_at,
                },
            })
        }
    }
}

/// Reverses an [`apply`] (R-15), once: it takes the [`Undo`] by value. When a task was changed
/// since the command, nothing is changed and the answer is [`UndoError::EditedSince`].
pub async fn undo<S: TaskStore + Sync>(undo: Undo, store: &S) -> Result<(), UndoError> {
    reverse(vec![undo], store, false).await
}

/// As [`undo`] for several at once: all of them, or none when one was changed since
/// (specs/1291-alerts, R-23).
pub async fn undo_all<S: TaskStore + Sync>(undos: Vec<Undo>, store: &S) -> Result<(), UndoError> {
    reverse(undos, store, false).await
}

/// As [`undo`], over an edit made since: "Edited since. Undo anyway?" answered yes on the
/// Commands page (#231, AC-5). A task already gone is skipped.
pub async fn undo_anyway<S: TaskStore + Sync>(undo: Undo, store: &S) -> Result<(), UndoError> {
    reverse(vec![undo], store, true).await
}

/// One implementation for ⌘Z on the card and Undo on the Commands page: the undos become
/// [`RevertStep`]s that the store checks and runs in one transaction, so a failure part way
/// leaves nothing half undone and a task that reused an id or was finished since is never
/// touched.
async fn reverse<S: TaskStore + Sync>(
    undos: Vec<Undo>,
    store: &S,
    force: bool,
) -> Result<(), UndoError> {
    let steps = undos.into_iter().flat_map(steps).collect();
    match store.revert(steps, force).await {
        Ok(0) => Err(UndoError::NothingLeft),
        Ok(_) => Ok(()),
        Err(TaskError::Changed(_)) => Err(UndoError::EditedSince),
        Err(other) => Err(UndoError::Store(other)),
    }
}

fn steps(undo: Undo) -> Vec<RevertStep> {
    match undo {
        Undo::Remove(written) => written.into_iter().map(RevertStep::Remove).collect(),
        Undo::Restore {
            written,
            before,
            unblock,
            remove,
        } => {
            let mut steps = vec![RevertStep::Restore {
                task: *written,
                before,
                unblock,
            }];
            steps.extend(remove.map(|g| RevertStep::Remove(*g)));
            steps
        }
        Undo::Reopen {
            id,
            created_at,
            finished_at,
        } => vec![RevertStep::Reopen {
            id,
            created_at,
            finished_at,
        }],
        // Not a task: the knowledge folder undoes it.
        Undo::Remembered(_) => vec![],
    }
}

/// The task a command saves offline (R-22): the spoken words as its title, no date read from
/// them, marked to check the date.
pub fn offline(words: &str, now_ms: i64, today: Date) -> NewTask {
    NewTask {
        title: task_title(words.trim()),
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

/// A task title as a command writes it (#1027, owner's feedback 22): its first letter in capitals
/// and every other character as said. A leading quote, bracket or emoji is kept. A title whose
/// first word starts with a digit or a capital, has a capital inside it ("iPhone"), is a link,
/// an address, a domain, a path or a file name, or follows `@`, `#` or `/` (a handle, a tag, a
/// path) is left as it was, so names, acronyms, URLs and paths are never changed. A domain,
/// path or file name is a word with a `/` in it, or a `.` followed by a letter or digit
/// ("example.com", "src/main.rs", "package.json"; #1057); "etc." still gets its capital.
fn task_title(title: &str) -> String {
    let Some((at, first)) = title.char_indices().find(|(_, c)| c.is_alphanumeric()) else {
        return title.to_owned();
    };
    let word = title[at..].split(char::is_whitespace).next().unwrap_or("");
    let leave = !first.is_lowercase()
        || title[..at].ends_with(['@', '#', '/'])
        || word.chars().skip(1).any(char::is_uppercase)
        || word.contains(['/', '@'])
        || word
            .split('.')
            .skip(1)
            .any(|rest| rest.starts_with(char::is_alphanumeric));
    if leave {
        return title.to_owned();
    }
    let mut out = String::with_capacity(title.len() + 2);
    out.push_str(&title[..at]);
    out.extend(first.to_uppercase());
    out.push_str(&title[at + first.len_utf8()..]);
    out
}

fn text(value: &Value, key: &str) -> Option<String> {
    value[key]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// The task an update or finish acts on. A finish named by a single word ("done with the
/// report") is never taken as certain: even one match is asked, with 1 to confirm.
fn target(
    args: &Value,
    open: &[Task],
    finishing: bool,
    questions: &mut Vec<Question>,
) -> Result<Pick, PlanError> {
    let said = text(args, "task").unwrap_or_default();
    let found = matching(&said, open);
    let vague = finishing && significant(&said).len() <= 1;
    match found.as_slice() {
        [] => Err(PlanError::NoTask(said)),
        [one] if !vague => Ok(Pick::Task(one.id)),
        many if many.len() > MOST_CANDIDATES => Err(PlanError::TooMany {
            said,
            count: many.len(),
        }),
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
fn blocker(
    slot: Slot,
    said: &str,
    open: &[Task],
    questions: &mut Vec<Question>,
) -> Result<Pick, PlanError> {
    let found = matching(said, open);
    match found.as_slice() {
        [one] => Ok(Pick::Task(one.id)),
        [] => {
            questions.push(Question::AddBlocker {
                slot,
                said: said.to_owned(),
            });
            Ok(Pick::Asked)
        }
        many if many.len() > MOST_CANDIDATES => Err(PlanError::TooMany {
            said: said.to_owned(),
            count: many.len(),
        }),
        many => {
            questions.push(Question::WhichTask {
                slot,
                said: said.to_owned(),
                candidates: candidates(many),
            });
            Ok(Pick::Asked)
        }
    }
}

fn candidates(tasks: &[&Task]) -> Vec<(TaskId, String)> {
    tasks.iter().map(|t| (t.id, t.title.clone())).collect()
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

/// The date a field ends with (R-11, owner 29 November 2026): the words' own reading when there
/// is one, so a model's date slip never wins over what was said, and the model's value only for
/// words the reader cannot read. The card shows the date saved, and ⌘Z undoes it.
fn date(dates: &[CheckedDate], pointer: &str, key: &str) -> Option<(Date, Option<Time>)> {
    let field = format!("{pointer}/{key}");
    let checked = dates.iter().find(|d| d.field == field)?;
    match &checked.check {
        DateCheck::Agree(value)
        | DateCheck::WordsOnly(value)
        | DateCheck::Disagree { ours: value, .. }
        | DateCheck::ModelOnly(value) => parse_iso(value),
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
