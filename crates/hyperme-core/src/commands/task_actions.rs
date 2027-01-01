//! Task commands (specs/27-voice-commands, R-11, R-13, R-15, R-22, R-24; specs/92-daily-tasks,
//! R-2 to R-4, R-8, R-9): a valid call to `add_tasks`, `update_task` or `finish_task` becomes a
//! [`Plan`], the change it makes and the questions still open. Nothing is written while a
//! question is open (R-24); then [`apply`] writes the change at once (T-3) and returns what
//! [`undo`] needs for ⌘Z. "Remind me" (specs/1291-alerts, R-40 to R-44) puts a to-do off instead
//! of giving it a due time, and may mean one by "it".

use std::slice;

use serde_json::Value;
use time::{Date, PrimitiveDateTime, SignedDuration, Time, UtcDateTime};

use super::dates::{self, CheckedDate, DateCheck, Reading, parse_iso};
use super::remind::{self, Choice, NoReminder};
use super::tools::ValidCall;
use crate::dictionary;
use crate::schedule::Zone;
use crate::tasks::{
    DayRules, Due, Finish, NewTask, Reminder, RevertStep, Source, Task, TaskError, TaskGuard,
    TaskId, TaskStore, TaskUpdate,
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
    /// When it is put off to from the start (specs/1291-alerts, R-40).
    pub remind: Option<Reminder>,
    pub after: Option<Pick>,
}

/// What a command was said with, for its reminders (specs/1291-alerts, R-40 to R-44).
pub struct Heard<'a> {
    /// The command, with the name stripped.
    pub said: &'a str,
    pub now: UtcDateTime,
    pub zone: &'a dyn Zone,
    pub rules: &'a DayRules,
    /// What "it" may mean (R-42): one is that one, several are asked, none asks among all.
    pub it: &'a [TaskId],
    /// "Remember" with something to do reminds as "remind me" does (spec 12, R-135). Only while the
    /// knowledge base is on.
    pub remember: bool,
}

impl Heard<'_> {
    /// Whether a day or an hour in it is when to remind (R-40).
    fn asks(&self) -> bool {
        self.remember || remind::asked(self.said)
    }
}

/// By hand: `Zone` has no `Debug`, and what was said stays out of any log.
impl std::fmt::Debug for Heard<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Heard").finish_non_exhaustive()
    }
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
    /// No time, or one already past (specs/1291-alerts, R-44): each choice puts off the added
    /// task at `at`, or the one the update changes (`None`).
    When {
        at: Option<usize>,
        past: bool,
        choices: Vec<Choice>,
    },
}

/// A change and the questions still open, answered in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub change: Change,
    pub questions: Vec<Question>,
    /// A day in it is the model's, from words beside those it gave ([`CheckedDate::worked_out`]): the
    /// card says so.
    pub worked_out: bool,
}

/// Why a call cannot become a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// No open task matches the words; nothing changes.
    NoTask(String),
    /// More open tasks match than a card can list (R-24): the card asks for a more specific
    /// name instead of offering only some of them.
    TooMany { said: String, count: usize },
    /// "It" may be any of more tasks than a card can list (specs/1291-alerts, R-42).
    WhichIt,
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
/// matched against `open`. `heard` reads its reminders.
pub fn plan(
    call: &ValidCall,
    dates: &[CheckedDate],
    open: &[Task],
    heard: &Heard<'_>,
) -> Result<Plan, PlanError> {
    let args = &call.arguments;
    let mut questions = Vec::new();
    let mut moved = false;
    let change = match call.tool.name.as_str() {
        "add_tasks" => {
            let chain = args["chain"].as_bool().unwrap_or(false);
            let items = args["tasks"].as_array().cloned().unwrap_or_default();
            // "Remind me of it" as a new task: no to-do is called "it".
            if let [item] = items.as_slice()
                && heard.asks()
                && remind::is_it(&text(item, "title").unwrap_or_default())
            {
                let (change, moved) =
                    change_of(item, "/tasks/0", None, dates, open, heard, &mut questions)?;
                return Ok(Plan::new(change, questions, dates, moved));
            }
            // "Remind me of the budget" as a new task: it is one on the list (R-41). A change that
            // is not only a reminder, or that the card cannot ask about, adds it after all.
            let mut asks = Vec::new();
            if let [item] = items.as_slice()
                && let Some(item) = known(item, open, heard)
                && let Ok((change, moved)) =
                    change_of(&item, "/tasks/0", None, dates, open, heard, &mut asks)
                && matches!(&change, Change::Update { update, .. } if update.day.is_none() && update.due.is_none())
            {
                return Ok(Plan::new(change, asks, dates, moved));
            }
            let alone = items.len() == 1;
            let mut all: Vec<Times> = (items.iter().enumerate())
                .map(|(i, item)| times(item, &format!("/tasks/{i}"), dates, heard, alone))
                .collect();
            account(&items, &mut all, heard);
            moved = all.iter().any(Times::is_moved);
            let mut tasks = Vec::new();
            for ((i, item), times) in items.iter().enumerate().zip(all) {
                let at = Some(i);
                let after = match text(item, "after") {
                    Some(said) => Some(blocker(Slot::After(at), &said, open, &mut questions)?),
                    None if chain && i > 0 => Some(Pick::Earlier(i - 1)),
                    None => None,
                };
                tasks.push(AddTask {
                    title: task_title(&text(item, "title").unwrap_or_default()),
                    notes: text(item, "notes"),
                    day: times.day,
                    due: times.due,
                    remind: (times.remind).and_then(|r| r.or_ask(at, heard, &mut questions)),
                    after,
                });
            }
            Change::Add(tasks)
        }
        "update_task" => {
            let title = text(args, "title").map(|t| task_title(&t));
            let change = change_of(args, "", title, dates, open, heard, &mut questions)?;
            moved = change.1;
            change.0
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
    Ok(Plan::new(change, questions, dates, moved))
}

/// The new task `item` as a change to the open one it names (specs/1291-alerts, R-41), or `None`
/// when it is a new one or there is any doubt: the wrong task must never be put off. One open task
/// at least is just that thing, or one word and it: "Review the budget", and not "Call Ana" for
/// "the call" nor "Buy wine for the party" for "the party".
fn known(item: &Value, open: &[Task], heard: &Heard<'_>) -> Option<Value> {
    let title = text(item, "title")?;
    let times = texts(slice::from_ref(item), &["remind", "day", "due"]);
    let more = !texts(slice::from_ref(item), &["notes", "after"]).is_empty();
    if more
        || times.is_empty()
        || !remind::asked(heard.said)
        || !remind::is_of(&title, &times, heard.said)
    {
        return None;
    }
    let words = significant(&title);
    let is_it = |task: &&Task| {
        let named = significant(&task.title);
        named.ends_with(&words) && named.len() <= words.len() + 1
    };
    matching(&title, open).iter().find(|task| is_it(task))?;
    let mut item = item.clone();
    let fields = item.as_object_mut()?;
    fields.remove("title");
    fields.insert("task".to_owned(), title.into());
    Some(item)
}

/// The change to an open task that `item`, at `pointer` in the arguments, describes, and whether its
/// reminder [is moved](Times::is_moved). In a reminder the task may be "it" (specs/1291-alerts, R-42),
/// as it is when a new task is called so.
fn change_of(
    item: &Value,
    pointer: &str,
    title: Option<String>,
    dates: &[CheckedDate],
    open: &[Task],
    heard: &Heard<'_>,
    questions: &mut Vec<Question>,
) -> Result<(Change, bool), PlanError> {
    let asked = heard.asks();
    let said = text(item, "task").or_else(|| text(item, "title"));
    let task = match said {
        Some(said) if asked && remind::is_it(&said) => it(said, open, heard, questions)?,
        _ => target(item, open, false, questions)?,
    };
    let notes = text(item, "notes");
    let after = text(item, "after")
        .map(|said| blocker(Slot::After(None), &said, open, questions))
        .transpose()?;
    let mut times = times(item, pointer, dates, heard, true);
    if asked && times.is_empty() && title.is_none() && after.is_none() {
        times.remind = Some(Remind::Ask { past: false });
    }
    account(slice::from_ref(item), slice::from_mut(&mut times), heard);
    let moved = times.is_moved();
    let change = Change::Update {
        task,
        update: TaskUpdate {
            title,
            notes: notes.map(Some),
            day: times.day.map(Some),
            due: times.due.map(Some),
            remind: (times.remind)
                .and_then(|r| r.or_ask(None, heard, questions))
                .map(Some),
            ..TaskUpdate::default()
        },
        after,
    };
    Ok((change, moved))
}

/// The day, the due time and the reminder of one task in a command.
struct Times {
    day: Option<Date>,
    due: Option<Due>,
    remind: Option<Remind>,
    /// The words of the reminder and of the due time.
    saved: Vec<String>,
    /// The reminder's day is the model's ([`dates::other_week`]).
    moved: bool,
}

impl Times {
    fn is_moved(&self) -> bool {
        self.moved && matches!(self.remind, Some(Remind::At(_)))
    }

    fn is_empty(&self) -> bool {
        self.day.is_none() && self.due.is_none() && self.remind.is_none()
    }
}

/// A reminder as said: its time, or the choices to ask with (R-44).
enum Remind {
    At(Reminder),
    Ask { past: bool },
}

impl Remind {
    /// The time, or `None` and the question for the task at `at`.
    fn or_ask(
        self,
        at: Option<usize>,
        heard: &Heard<'_>,
        questions: &mut Vec<Question>,
    ) -> Option<Reminder> {
        match self {
            Remind::At(reminder) => Some(reminder),
            Remind::Ask { past } => {
                questions.push(Question::When {
                    at,
                    past,
                    choices: remind::choices(heard.now, heard.zone, heard.rules),
                });
                None
            }
        }
    }
}

/// What `item` says about time. After "remind me" a day or an hour is the reminder, wherever the
/// model put it, unless it is said as a deadline; without it nothing is a reminder (R-40).
/// `alone`: it is the command's one task, so a time the model left out is its own.
fn times(
    item: &Value,
    pointer: &str,
    dates: &[CheckedDate],
    heard: &Heard<'_>,
    alone: bool,
) -> Times {
    let mut day = date(dates, pointer, "day").map(|(date, _)| date);
    let mut due = date(dates, pointer, "due").map(|(date, time)| Due { date, time });
    let local = heard.now.to_offset(heard.zone.offset_at(heard.now));
    let local = local.date().with_time(local.time());
    let check = |words: &str, iso: Option<&str>| {
        let check = dates::check_one(
            Some(words),
            iso,
            heard.said,
            local,
            heard.rules,
            Reading::Task,
        );
        check.as_ref().and_then(value)
    };
    let words = text(item, "remind");
    let iso = text(item, "remind_iso");
    if !heard.asks() {
        let hour = words.filter(|words| due.is_none() && remind::all_in(words, heard.said));
        if let Some(words) = hour {
            // The hour of the day beside it, wherever the two were said.
            let on = text(item, "day").filter(|_| day.is_some());
            let read = if let Some(on) = on {
                let both = joined(on, words);
                let said = dates::resolve_on(&both, local, heard.rules, Reading::Task);
                said.map(|said| (said.date, said.time))
            } else {
                check(&words, iso.as_deref())
            };
            match read {
                Some((date, time @ Some(_))) => due = Some(Due { date, time }),
                Some((date, None)) => day = day.or(Some(date)),
                None => {}
            }
        }
        return Times {
            day,
            due,
            remind: None,
            saved: Vec::new(),
            moved: false,
        };
    }

    // A day the user must be done by is a deadline: the task's day is the reminder's (R-23).
    let mut due_said = due.and_then(|_| text(item, "due"));
    for key in ["due", "day", "remind"] {
        let by = text(item, key).filter(|words| remind::is_deadline(words, heard.said));
        if let Some(by) = by.filter(|_| key == "due" || due.is_none()) {
            let iso = text(item, &format!("{key}_iso"));
            let field = format!("{pointer}/{key}");
            let worked_out = dates.iter().find(|d| d.worked_out && d.field == field);
            due = match worked_out.and_then(|d| value(&d.check)) {
                Some((date, time)) => Some(Due { date, time }),
                None => deadline(&by, iso.as_deref(), local, heard.rules),
            };
            due_said = due.and(Some(by));
        }
    }
    let mut words = words.filter(|words| !remind::is_deadline(words, heard.said));
    let mut iso = iso.filter(|_| words.is_some());
    for key in ["day", "due"] {
        // Words nobody said are left out, as `check_dates` leaves them out.
        let part = text(item, key).filter(|words| {
            remind::all_in(words, heard.said) && !remind::is_deadline(words, heard.said)
        });
        let Some(part) = part else {
            continue;
        };
        // "Remind me on Thursday to call Ana at 5": one day and one hour, wherever they were said.
        let both = match &words {
            Some(words) => joined(words.clone(), part.clone()),
            None => part.clone(),
        };
        let one = both == part
            || words.as_ref() == Some(&both)
            || remind::read(&both, heard.now, heard.zone, heard.rules) != Err(NoReminder::NotRead);
        if one {
            words = Some(both);
            iso = iso.or_else(|| text(item, &format!("{key}_iso")));
            if key == "due" {
                (due, due_said) = (None, None);
            }
        }
    }
    if words.is_none() && due.is_none() && alone {
        let named = texts(slice::from_ref(item), &["title", "task", "notes", "after"]);
        let named = named.join(" ");
        words = remind::find(heard.said, &named, heard.now, heard.zone, heard.rules);
    }
    let saved = words.iter().cloned().chain(due_said).collect();
    let mut remind = words
        .as_ref()
        .map(|words| read_reminder(words, iso.as_deref(), heard));
    // With another task or a due date, what stands beside the day may be theirs.
    let other = match (&words, &iso, &remind) {
        (Some(words), Some(iso), Some(Remind::At(reminder))) if alone && due.is_none() => {
            reminder.local.and_then(|ours| {
                let day = dates::other_week(words, ours.date(), iso, heard.said)?;
                Some(Reminder::on(day, ours.time(), heard.zone))
            })
        }
        _ => None,
    };
    let moved = other.is_some();
    if let Some(other) = other {
        remind = Some(if other.instant() > heard.now {
            Remind::At(other)
        } else {
            Remind::Ask { past: true }
        });
    }
    Times {
        day: None,
        due,
        remind,
        saved,
        moved,
    }
}

/// The due date `by` says in a command with "remind me". "Para las 8" may be 8:00 tomorrow, as due
/// times are read, or 20:00 today, as reminders are: the model's value says which, and with none it
/// is not known.
fn deadline(by: &str, iso: Option<&str>, now: PrimitiveDateTime, rules: &DayRules) -> Option<Due> {
    let words = remind::date_of(by);
    let read = |reading| dates::resolve_on(&words, now, rules, reading);
    if let Some(said) = read(Reading::Task).filter(|said| read(Reading::Reminder) == Some(*said)) {
        return Some(Due {
            date: said.date,
            time: said.time,
        });
    }
    let (date, time) = iso.and_then(parse_iso)?;
    let kept = match time {
        Some(time) => date.with_time(time) > now,
        None => !remind::has_hour(by),
    };
    kept.then_some(Due { date, time })
}

/// Every time in a command with "remind me" is the reminder, the due date, or a part of what its
/// task is called. With one left over, or cut short, all its tasks ask when: a needless question
/// costs less than a wrong hour or a time that is lost. Of several tasks, one with no time asks
/// when another has one: "remind me tomorrow to call Ana and buy milk".
fn account(items: &[Value], all: &mut [Times], heard: &Heard<'_>) {
    if !heard.asks() {
        return;
    }
    let saved: Vec<String> = all.iter().flat_map(|times| times.saved.clone()).collect();
    let mut names = texts(items, &["task", "after"]);
    names.retain(|name| dates::said_in(name, heard.said));
    // With no reminder at all, a time in a title may be the one that was meant.
    let titles = if all.iter().any(|times| times.remind.is_some()) {
        texts(items, &["title", "notes"])
    } else {
        Vec::new()
    };
    let lost = remind::left_out(heard.said, &saved, &names, &titles);
    let timed = all.iter().any(|times| !times.is_empty());
    for times in all {
        let asks = matches!(times.remind, Some(Remind::Ask { .. }));
        if (lost && !asks) || (timed && times.is_empty()) {
            times.remind = Some(Remind::Ask { past: false });
        }
    }
}

/// The texts `items` have under `keys`.
fn texts(items: &[Value], keys: &[&str]) -> Vec<String> {
    items
        .iter()
        .flat_map(|item| keys.iter().filter_map(move |key| text(item, key)))
        .collect()
}

/// Two parts of one time as one phrase; the longer when it holds the other.
fn joined(day: String, hour: String) -> String {
    if remind::all_in(&day, &hour) {
        hour
    } else if remind::all_in(&hour, &day) {
        day
    } else {
        format!("{day} {hour}")
    }
}

/// The reminder `words` name. The model's value counts only for words the reader cannot read
/// (R-43), and never for words nobody said.
fn read_reminder(words: &str, iso: Option<&str>, heard: &Heard<'_>) -> Remind {
    if !remind::all_in(words, heard.said) {
        return Remind::Ask { past: false };
    }
    let no_hour = heard.rules.no_hour;
    match remind::read(words, heard.now, heard.zone, heard.rules) {
        Ok(reminder) => Remind::At(reminder),
        Err(NoReminder::NotRead) => iso
            .and_then(parse_iso)
            // "Tomorrow at half past five" with only a date: the hour would be lost.
            .filter(|(_, time)| time.is_some() || !remind::has_hour(words))
            .map(|(date, time)| Reminder::on(date, time.unwrap_or(no_hour), heard.zone))
            .filter(|reminder| reminder.instant() > heard.now)
            .map_or(Remind::Ask { past: false }, Remind::At),
        Err(no) => Remind::Ask {
            past: no == NoReminder::Past,
        },
    }
}

impl Plan {
    /// `moved`: a reminder's day is the model's. A day in `dates` counts only if it is saved as one.
    fn new(change: Change, questions: Vec<Question>, dates: &[CheckedDate], moved: bool) -> Plan {
        let sets_a_day = match &change {
            Change::Add(tasks) => (tasks.iter()).any(|t| t.day.is_some() || t.due.is_some()),
            Change::Update { update, .. } => update.day.is_some() || update.due.is_some(),
            Change::Finish { .. } => false,
        };
        Plan {
            change,
            questions,
            worked_out: moved || (sets_a_day && dates.iter().any(|date| date.worked_out)),
        }
    }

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
            Question::When { at, choices, .. } => {
                let choice = choices.get(choice).ok_or(AnswerError::OutOfRange)?;
                self.set_reminder(at, choice.reminder);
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

    fn set_reminder(&mut self, at: Option<usize>, reminder: Reminder) {
        match (&mut self.change, at) {
            (Change::Add(tasks), Some(i)) => {
                if let Some(task) = tasks.get_mut(i) {
                    task.remind = Some(reminder);
                }
            }
            (Change::Update { update, .. }, None) => update.remind = Some(Some(reminder)),
            _ => {}
        }
    }
}

/// Writes `plan` (R-13: a local change runs at once). Refused while a question is open. A due
/// date with no day said plans the task for the due date's day by `rules`' day start (spec 92,
/// AC-1 and Day start): due at 02:00 on Saturday is on Friday's list. A reminder puts its task off
/// (specs/1291-alerts, R-23); one no longer ahead, since the card can wait, is refused.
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
    let now = UtcDateTime::UNIX_EPOCH + SignedDuration::milliseconds(now_ms);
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
                let remind = task.remind;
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
                match add(store, task, remind, now, zone, rules).await {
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
            let update = match update.remind.flatten() {
                Some(reminder) => {
                    let put_off = before
                        .put_off(reminder, now, zone, rules)
                        .ok_or_else(already_past)?;
                    TaskUpdate {
                        title: update.title,
                        notes: update.notes,
                        due: update.due,
                        ..put_off
                    }
                }
                None => update.given_for(before, zone, rules),
            };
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

/// Adds `task`, put off to `remind` when it has one. One that could not be put off is removed
/// again: it would be on the list with its time lost.
async fn add<S: TaskStore + Sync>(
    store: &S,
    task: NewTask,
    remind: Option<Reminder>,
    now: UtcDateTime,
    zone: &(dyn Zone + Sync),
    rules: &DayRules,
) -> Result<TaskId, TaskError> {
    let id = store.add(task).await?;
    let Some(reminder) = remind else {
        return Ok(id);
    };
    let put_off = async {
        let task = store.task(id).await?.ok_or(TaskError::NotFound(id))?;
        let update = task
            .put_off(reminder, now, zone, rules)
            .ok_or_else(already_past)?;
        store.update(id, update).await
    }
    .await;
    if let Err(error) = put_off {
        let _ = store.remove(id).await;
        return Err(error);
    }
    Ok(id)
}

fn already_past() -> TaskError {
    TaskError::Store(crate::traits::Error {
        kind: crate::traits::ErrorKind::Other,
        message: "That time has already passed".to_owned(),
    })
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
pub fn task_title(title: &str) -> String {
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
        many => which(Slot::Target, said, many, questions),
    }
}

/// The task "it" means (specs/1291-alerts, R-42): the one the app knows, or the question. Never a
/// guess, so one task alone on the list is asked too.
fn it(
    said: String,
    open: &[Task],
    heard: &Heard<'_>,
    questions: &mut Vec<Question>,
) -> Result<Pick, PlanError> {
    let known: Vec<&Task> = open.iter().filter(|t| heard.it.contains(&t.id)).collect();
    match (heard.it, known.as_slice()) {
        ([_], [one]) => Ok(Pick::Task(one.id)),
        _ if open.is_empty() => Err(PlanError::NoTask(said)),
        (_, known) => {
            let all: Vec<&Task> = open.iter().collect();
            let among = if known.is_empty() { &all[..] } else { known };
            which(Slot::Target, said, among, questions).map_err(|_| PlanError::WhichIt)
        }
    }
}

/// Asks which of `many` tasks `said` means (R-24).
fn which(
    slot: Slot,
    said: String,
    many: &[&Task],
    questions: &mut Vec<Question>,
) -> Result<Pick, PlanError> {
    if many.len() > MOST_CANDIDATES {
        return Err(PlanError::TooMany {
            said,
            count: many.len(),
        });
    }
    questions.push(Question::WhichTask {
        slot,
        said,
        candidates: candidates(many),
    });
    Ok(Pick::Asked)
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
        many => which(slot, said.to_owned(), many, questions),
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
    value(&dates.iter().find(|d| d.field == field)?.check)
}

fn value(check: &DateCheck) -> Option<(Date, Option<Time>)> {
    match check {
        DateCheck::Agree(value)
        | DateCheck::WordsOnly(value)
        | DateCheck::Disagree { ours: value, .. }
        | DateCheck::ModelOnly(value) => parse_iso(value),
    }
}
