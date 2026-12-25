//! Forget outside the knowledge (spec 12, R-19, and `forget.md` section 3): the commands, dictations
//! and chats of History, the samples and the to-dos. One look over all of it, one comparison at the
//! user's yes, and the fact itself goes last: until then a stop loses nothing.

use hyperme_core::knowledge::forget::same;
use hyperme_core::knowledge::remember;
use hyperme_core::tasks::TaskError;

use super::{Plan, Stay, erase, ready, stay};
use crate::history::SqliteHistory;
use crate::holding::Row;
use crate::intake_store::IntakeStore;
use crate::knowledge_store::{Disk, KnowledgeStore};
use crate::remembering::{Moment, Why};
use crate::sample_store::SampleStore;
use crate::task_store::SqliteTaskStore;

/// The other places that may hold the words.
pub struct Places<'a> {
    pub history: &'a mut SqliteHistory,
    pub samples: &'a mut SampleStore,
    pub tasks: &'a SqliteTaskStore,
}

/// One thing in one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// Its row stays, with its label and how it ended.
    Command(i64),
    /// With its sound.
    Dictation(i64),
    /// With its sound, by its name in the samples' folder.
    Sample(String),
    /// One question of a chat with its answer and its sound.
    Question(i64),
    Todo(i64),
}

/// What the card shows of an item.
#[derive(Clone, PartialEq, Eq)]
pub struct Found {
    pub item: Item,
    /// Unix ms, when it is known.
    pub at_ms: Option<i64>,
    /// Its lines that hold the words.
    pub words: Vec<String>,
    /// All it holds: with anything else in it, it is not what was shown.
    whole: String,
}

/// No word of a fact reaches a log (R-79).
impl std::fmt::Debug for Found {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Found({:?})", self.item)
    }
}

/// All that the card shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The knowledge's own part.
    pub plan: Plan,
    /// The commands that told it: they go with it.
    pub told: Vec<Found>,
    /// What goes only if the user chooses it, one by one (Q-D).
    pub may_go: Vec<Found>,
    /// What has the words in these places and is not offered.
    pub stays: Vec<Stay>,
}

/// Reads all the places and says what forgetting this fact would erase. Writes nothing but what a
/// stop had left on its way in the knowledge.
pub fn look<D: Disk>(
    store: &mut KnowledgeStore<D>,
    waits: &mut IntakeStore,
    places: &Places<'_>,
    fact: &str,
    now: Moment<'_>,
) -> Result<Shown, Why> {
    let plan = super::look(store, waits, fact, now)?;
    let unread = |place: &str| Why::Other(format!("Not forgotten: {place} cannot be read"));
    let (mut told, mut may_go, mut stays) = (Vec::new(), Vec::<Found>::new(), Vec::new());

    // Known by what was heard, since its Undo is cleared each midnight, and also when that is too
    // short to be looked for.
    let commands = places.history.commands_of(remember::NAME);
    for row in commands.map_err(|_| unread("your history"))? {
        let said = row.text("said").unwrap_or_default();
        if !plan.heard.iter().any(|heard| same(heard, said)) {
            continue;
        }
        // The id of a deleted dictation may be another one's now, which began after this ended.
        if let Some((id, ended)) = row.number("history_id").zip(row.number("started_ms")) {
            let spoken = places.history.dictation_before(id, ended);
            for spoken in spoken.map_err(|_| unread("your history"))? {
                let text = spoken.text("text").or(spoken.text("transcript"));
                let words = text.map(str::to_owned).into_iter().collect();
                let spoken = copy(&spoken, words, "started_ms", Item::Dictation);
                may_go.extend(spoken.filter(|new| !may_go.contains(new)));
            }
        }
        told.extend(copy(
            &row,
            vec![said.to_owned()],
            "started_ms",
            Item::Command,
        ));
    }

    let history = places.history.rows_with(&plan.seek);
    let history = history.map_err(|_| unread("your history"))?;
    let tasks = places.tasks.rows_with(&plan.seek);
    let tasks = tasks.map_err(|_| unread("your to-do list"))?;
    for row in history.iter().chain(&tasks) {
        let words = row.lines(&plan.seek);
        let found = match row.table.as_str() {
            "command_log" => copy(row, words, "started_ms", Item::Command),
            "dictations" => copy(row, words, "started_ms", Item::Dictation),
            "chat_turns" => copy(row, words, "asked_ms", Item::Question),
            // One from elsewhere comes back with the next sync.
            "task" if row.text("source") == Some("hyperme") => {
                copy(row, words, "created_at", Item::Todo)
            }
            table => {
                stay(&mut stays, place(table), words);
                None
            }
        };
        let Some(found) = found else { continue };
        if !told.iter().chain(&may_go).any(|c| c.item == found.item) {
            may_go.push(found);
        }
    }

    let samples = places.samples.with(&plan.seek);
    let (samples, left) = samples.map_err(|_| unread("the ground truth folder"))?;
    may_go.extend(samples.into_iter().map(|sample| Found {
        item: Item::Sample(sample.name),
        at_ms: sample.dictated_ms,
        words: sample.lines,
        whole: sample.whole,
    }));
    stay(&mut stays, "The ground truth folder", left);
    Ok(Shown {
        plan,
        told,
        may_go,
        stays,
    })
}

fn copy(row: &Row, words: Vec<String>, at: &str, item: fn(i64) -> Item) -> Option<Found> {
    Some(Found {
        item: item(row.number("id")?),
        at_ms: row.number(at),
        words,
        whole: row.whole(),
    })
}

/// Where a row that is not offered is, in the user's words.
fn place(table: &str) -> &'static str {
    match table {
        "chat_threads" => "The title of a chat, as long as the chat is there",
        "task" => "A to-do that comes from GitHub, Linear or mail",
        "mail_meta" | "mail_not_now" => "Your mail, as HyperMe last read it",
        "events" | "event_people" => "Your calendar, as HyperMe last read it",
        _ => "HyperMe's own data",
    }
}

/// The user's yes, with what they chose of [`Shown::may_go`]. Erases that and what always goes, if
/// all is still as it was shown; otherwise nothing. Gives what [`super::forget`] gives. After an
/// error the fact is still there, or the log finishes it, as with that one.
pub fn forget<D: Disk>(
    store: &mut KnowledgeStore<D>,
    waits: &mut IntakeStore,
    places: &mut Places<'_>,
    shown: &Shown,
    chosen: &[Item],
    now: Moment<'_>,
) -> Result<Vec<String>, Why> {
    ready(store)?;
    let offered = |item: &Item| shown.may_go.iter().any(|copy| copy.item == *item);
    let same = look(store, waits, places, &shown.plan.forgot.fact, now)? == *shown;
    if !same || !chosen.iter().all(offered) {
        return Err(super::changed());
    }
    let told = shown.told.iter().map(|copy| &copy.item);
    for item in chosen.iter().chain(told) {
        places.erase(item)?;
    }
    erase(store, waits, &shown.plan, now)
}

impl Places<'_> {
    fn erase(&mut self, item: &Item) -> Result<(), Why> {
        let done = match item {
            Item::Command(id) => self.history.forget_command(*id),
            Item::Dictation(id) => self.history.delete_item(*id),
            Item::Question(id) => self.history.delete_turn(*id),
            Item::Sample(name) => self.samples.delete_named(name),
            // One that is gone already is as the user wants it.
            Item::Todo(id) => match self.tasks.remove_now(*id) {
                Err(TaskError::Store(error)) => Err(error),
                _ => Ok(()),
            },
        };
        done.map_err(|_| {
            let why = "Not finished: something could not be deleted, so the fact is still there";
            Why::Other(why.to_owned())
        })
    }
}
