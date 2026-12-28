//! Forget outside the knowledge (spec 12, R-19, and `forget.md` section 3): the commands, dictations
//! and chats of History, the samples and the to-dos. One look over all of it, one comparison at the
//! user's yes, and the fact itself goes last: until then a stop loses nothing.

use hyperme_core::knowledge::forget::same;
use hyperme_core::knowledge::remember;

use super::{Plan, Stay, Stop, as_shown, erase, stay};
use crate::history::{SqliteHistory, sound_ms};
use crate::holding::Row;
use crate::intake_store::IntakeStore;
use crate::knowledge_store::{Disk, KnowledgeStore};
use crate::remembering::{Moment, Why};
use crate::sample_store::SampleStore;
use crate::task_store::SqliteTaskStore;

/// The other places that may hold the words.
#[expect(missing_debug_implementations, reason = "`last` has the user's words")]
pub struct Places<'a> {
    pub history: &'a mut SqliteHistory,
    pub samples: &'a mut SampleStore,
    pub tasks: &'a SqliteTaskStore,
    /// The last dictation, as the app has it in memory to paste it again.
    pub last: &'a mut Option<String>,
}

/// The way to them. Nobody dictates while they are open, so they are open for as little as can be, and
/// after whoever is at the folder: the samples first, then History, then the to-dos (R-131).
pub trait Open {
    /// An error says why they cannot be opened.
    fn places<T>(&self, work: impl FnOnce(&mut Places<'_>) -> T) -> Result<T, String>;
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
    /// All the user would read of it.
    pub all: String,
    /// How long its sound is, in ms, when it has one.
    pub sound: Option<u64>,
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
    open: &impl Open,
    fact: &str,
    now: Moment<'_>,
) -> Result<Shown, Stop> {
    let plan = super::look(store, waits, fact, now)?;
    let found = open.places(|places| find(plan, places));
    found.map_err(|why| Stop::Other(Why::Other(why)))?
}

/// The same in the other places, for a `plan` just made.
fn find(plan: Plan, places: &Places<'_>) -> Result<Shown, Stop> {
    let unread = Stop::Unread;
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
        all: sample.text,
        sound: sample.sound.map(sound_ms),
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
    let read: &[&str] = match row.table.as_str() {
        "command_log" => &["said", "field"],
        "dictations" => &["text", "transcript"],
        "chat_turns" => &["question", "answer"],
        _ => &["title", "notes"],
    };
    let mut all: Vec<_> = read.iter().filter_map(|name| row.text(name)).collect();
    if row.table == "dictations" {
        // What was heard is much the same as what was typed.
        all.truncate(1);
        // Of an edit by voice, what was asked and the text before it go too.
        let edit = ["instruction", "original"];
        all.extend(edit.iter().filter_map(|name| row.text(name)));
        all.retain(|text| !text.is_empty());
    }
    let sound = row
        .number("audio_bytes")
        .and_then(|n| u64::try_from(n).ok());
    Some(Found {
        item: item(row.number("id")?),
        at_ms: row.number(at),
        words,
        all: all.join("\n\n"),
        sound: sound.filter(|bytes| *bytes > 0).map(sound_ms),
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
/// all is still as it was shown; otherwise nothing. Gives what [`super::forget`] gives.
pub fn forget<D: Disk>(
    store: &mut KnowledgeStore<D>,
    waits: &mut IntakeStore,
    open: &impl Open,
    shown: &Shown,
    chosen: &[Item],
    now: Moment<'_>,
) -> Result<Vec<String>, Stop> {
    let offered = |item: &Item| shown.may_go.iter().find(|found| found.item == *item);
    let chosen: Option<Vec<_>> = chosen.iter().map(offered).collect();
    let all: Vec<_> = chosen
        .ok_or(Stop::Changed)?
        .into_iter()
        .chain(&shown.told)
        .collect();
    as_shown(store, waits, &shown.plan, now)?;
    let went = open.places(|places| places.forget(shown, &all));
    went.map_err(|why| Stop::Other(Why::Other(why)))??;
    erase(store, waits, &shown.plan, now).map_err(|stop| match stop {
        // The fact is still there, and these are not.
        Stop::Other(_) => Stop::Halfway {
            gone: all.into_iter().cloned().collect(),
            left: Vec::new(),
        },
        stop => stop,
    })
}

impl Places<'_> {
    /// Erases `all`, one by one, if each place is still as it was shown.
    fn forget(&mut self, shown: &Shown, all: &[&Found]) -> Result<(), Stop> {
        if find(shown.plan.clone(), self)? != *shown {
            return Err(Stop::Changed);
        }
        let plan = &shown.plan;
        let has = |text: &mut String| {
            plan.seek.are_in(text) || plan.heard.iter().any(|heard| text.contains(heard))
        };
        self.last.take_if(has);
        for (n, found) in all.iter().enumerate() {
            if !self.erase(found) {
                let these = |some: &[&Found]| some.iter().map(|&found| found.clone()).collect();
                return Err(Stop::Halfway {
                    gone: these(&all[..n]),
                    left: these(&all[n..]),
                });
            }
        }
        Ok(())
    }

    fn erase(&mut self, found: &Found) -> bool {
        match &found.item {
            Item::Command(id) => self.history.forget_command(*id).is_ok(),
            Item::Dictation(id) => self.history.delete_item(*id).is_ok(),
            Item::Question(id) => self.history.delete_turn(*id).is_ok(),
            Item::Sample(name) => self.samples.delete_named(name).is_ok(),
            // Another thread may write to the to-dos at any time, so this one is compared again.
            Item::Todo(id) => self.tasks.remove_as(*id, &found.whole).unwrap_or(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use hyperme_core::knowledge::forget::Words;
    use hyperme_core::tasks::{NewTask, Source, TaskStore, TaskUpdate};
    use time::{Date, Month};

    use super::*;

    /// AC-8i: a to-do that was written anew between the last look and its turn stays, and so does one
    /// that took the id of a deleted one.
    #[tokio::test]
    async fn a_to_do_that_is_another_now_stays() {
        let dir = std::env::temp_dir().join(format!("hyperme-everywhere-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tasks = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
        let new = |title: &str| NewTask {
            title: title.to_owned(),
            notes: None,
            day: None,
            due: None,
            source: Source::HyperMe,
            blocked_by: Vec::new(),
            created_at: 5,
            arrived_day: Date::from_calendar_date(2026, Month::March, 5).unwrap(),
            check_date: false,
        };
        let bicycle = "chose the red bicycle";
        let id = tasks.add(new(bicycle)).await.unwrap();
        let whole = tasks.rows_with(&Words::of([bicycle])).unwrap()[0].whole();
        let change = TaskUpdate {
            title: Some("Buy oat milk".to_owned()),
            ..TaskUpdate::default()
        };
        tasks.update(id, change).await.unwrap();
        assert!(!tasks.remove_as(id, &whole).unwrap());
        assert!(tasks.task(id).await.unwrap().is_some());

        tasks.remove(id).await.unwrap();
        assert!(tasks.remove_as(id, &whole).unwrap(), "it is gone already");
        assert_eq!(tasks.add(new("Buy oat milk")).await.unwrap(), id);
        assert!(!tasks.remove_as(id, &whole).unwrap());

        tasks.remove(id).await.unwrap();
        assert_eq!(tasks.add(new(bicycle)).await.unwrap(), id);
        assert!(tasks.remove_as(id, &whole).unwrap());
        assert!(tasks.task(id).await.unwrap().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
