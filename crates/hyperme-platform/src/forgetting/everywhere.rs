//! Forget outside the knowledge (spec 12, R-19, and `forget.md` section 3): the commands, dictations
//! and chats of History, the samples and the to-dos. One look over all of it, one comparison at the
//! user's yes, and the fact itself goes last: until then a stop loses nothing.

use std::time::Duration;

use hyperme_core::agent::label::Used;
use hyperme_core::knowledge::forget::same;
use hyperme_core::knowledge::remember;
use hyperme_core::traits::Error;
use serde_json::Value;

use super::{Plan, Stay, Stop, as_shown, erase, stay};
use crate::deleted_words::empty_log_of;
use crate::history::{SqliteHistory, sound_ms};
use crate::holding::Row;
use crate::intake_store::IntakeStore;
use crate::knowledge_store::{Disk, KnowledgeStore};
use crate::remembering::{Moment, Why};
use crate::sample_store::SampleStore;
use crate::task_store::SqliteTaskStore;

/// The other places that may hold the words, besides History.
#[derive(Debug)]
pub struct Places<'a> {
    pub samples: &'a mut SampleStore,
    pub tasks: &'a SqliteTaskStore,
}

/// The way to them, after whoever is at the folder: the samples first, then History, then the to-dos
/// (R-131). An error says why they cannot be opened.
pub trait Open {
    fn places<T>(&self, work: impl FnOnce(&mut Places<'_>) -> T) -> Result<T, String>;

    /// History, and the last dictation as the app has it in memory to paste it again. Nobody dictates
    /// while it is open, so it is for a moment, and again and again while the places are open.
    fn history_and_last<T>(
        &self,
        work: impl FnOnce(&mut SqliteHistory, &mut Option<String>) -> T,
    ) -> Result<T, String>;
}

/// How often History is looked through at the yes when it is written to meanwhile.
const LOOKS: usize = 3;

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
    let has = in_history(&plan, open)?;
    let found = open.places(|places| find(plan, has, places));
    found.map_err(|why| Stop::Other(Why::Other(why)))?
}

/// What History has of a plan's words.
#[derive(Default)]
struct Has {
    /// The commands that told the fact, each with its dictation.
    told: Vec<(Row, Option<Row>)>,
    rows: Vec<Row>,
    /// What [`SqliteHistory::writes`] said before the first of them was read.
    writes: i64,
}

/// Looks History through a few rows at a time, and for the words with it closed. It takes long, so no
/// other place is open meanwhile.
fn in_history(plan: &Plan, open: &impl Open) -> Result<Has, Stop> {
    let mut has = Has::default();
    let tables = of_history(open, |history| {
        has.writes = history.writes()?;
        history.tables()
    })?;
    for table in tables {
        let mut from = None;
        loop {
            let (some, next) = of_history(open, |history| history.some_rows(&table, from))?;
            if some.is_empty() {
                break;
            }
            from = next;
            for row in some {
                // Known by what was heard, since its Undo is cleared each midnight, and also when that
                // is too short to be looked for.
                let said = row.text("said").filter(|_| {
                    row.table == "command_log" && row.text("tool") == Some(remember::NAME)
                });
                if said.is_some_and(|said| plan.heard.iter().any(|heard| same(heard, said))) {
                    // The id of a deleted dictation may be another one's now, which began after this
                    // ended.
                    let spoken = row.number("history_id").zip(row.number("started_ms"));
                    let spoken = spoken.map(|(id, ended)| {
                        of_history(open, |history| history.dictation_before(id, ended))
                    });
                    let spoken = spoken.transpose()?.and_then(|rows| rows.into_iter().next());
                    has.told.push((row.clone(), spoken));
                }
                if !row.lines(&plan.seek).is_empty() {
                    has.rows.push(row);
                }
            }
        }
    }
    Ok(has)
}

fn of_history<T>(
    open: &impl Open,
    read: impl FnOnce(&SqliteHistory) -> Result<T, Error>,
) -> Result<T, Stop> {
    let read = open.history_and_last(|history, _| read(history));
    let read = read.map_err(|why| Stop::Other(Why::Other(why)))?;
    read.map_err(|_| Stop::Unread("your history"))
}

/// The same in the other places, for a `plan` just made and what History has of it.
fn find(plan: Plan, history: Has, places: &Places<'_>) -> Result<Shown, Stop> {
    let unread = Stop::Unread;
    let (mut told, mut may_go, mut stays) = (Vec::new(), Vec::<Found>::new(), Vec::new());

    for (row, spoken) in history.told {
        let said = row.text("said").unwrap_or_default();
        if let Some(spoken) = spoken {
            let text = spoken.text("text").or(spoken.text("transcript"));
            let words = text.map(str::to_owned).into_iter().collect();
            let spoken = copy(&spoken, words, "started_ms", Item::Dictation);
            may_go.extend(spoken.filter(|new| !may_go.contains(new)));
        }
        told.extend(copy(
            &row,
            vec![said.to_owned()],
            "started_ms",
            Item::Command,
        ));
    }

    let tasks = places.tasks.rows_with(&plan.seek);
    let tasks = tasks.map_err(|_| unread("your to-do list"))?;
    for row in history.rows.iter().chain(&tasks) {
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
        "chat_turns" => &["question", "answer", "note"],
        _ => &["title", "notes"],
    };
    let mut all: Vec<_> = read.iter().filter_map(|name| row.text(name)).collect();
    // Its row stays without any of these.
    let more = ["fields", "steps"].map(|name| row.text(name).map(texts).unwrap_or_default());
    if row.table == "command_log" {
        for text in more
            .iter()
            .flatten()
            .map(String::as_str)
            .chain(row.text("link"))
        {
            if !all.contains(&text) {
                all.push(text);
            }
        }
    }
    // What an answer of the agent's used, which is on its page too.
    let used = row.text("used").filter(|_| row.table == "chat_turns");
    let used: Vec<Used> = used
        .and_then(|json| serde_json::from_str(json).ok())
        .unwrap_or_default();
    all.extend(used.iter().map(|item| item.title.as_str()));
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

/// The texts in some JSON.
fn texts(json: &str) -> Vec<String> {
    fn add(all: &mut Vec<String>, json: Value) {
        match json {
            Value::String(text) => all.push(text),
            Value::Array(some) => some.into_iter().for_each(|one| add(all, one)),
            Value::Object(some) => some.into_iter().for_each(|(_, one)| add(all, one)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    add(&mut all, serde_json::from_str(json).unwrap_or_default());
    all
}

/// Where a row that is not offered is, in the user's words.
fn place(table: &str) -> &'static str {
    match table {
        "chat_threads" => "The title of a chat, as long as the chat is there",
        "task" => "A to-do that comes from GitHub, Linear or mail",
        "mail_meta" | "mail_not_now" => "Your mail, as HyperMe last read it",
        "events" | "event_people" => "Your calendar, as HyperMe last read it",
        _ if table.starts_with("meeting") => "A meeting, as long as the meeting is there",
        _ => "HyperMe’s own data",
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
    let mut went = false;
    for _ in 0..LOOKS {
        let has = in_history(&shown.plan, open)?;
        let done = open.places(|places| places.forget(open, has, shown, &all));
        went = match done.map_err(|why| Stop::Other(Why::Other(why)))? {
            Err(Stop::Halfway { gone, left, .. }) => {
                let emptied = gone.is_empty() || empty_logs(open);
                return Err(Stop::Halfway {
                    gone,
                    left,
                    emptied,
                });
            }
            done => done?,
        };
        if went {
            break;
        }
    }
    if !went {
        return Err(Stop::Changed);
    }
    // The fact is still there, and these are not.
    let halfway = |emptied| Stop::Halfway {
        gone: all.iter().map(|&found| found.clone()).collect(),
        left: Vec::new(),
        emptied,
    };
    // Before the fact goes, so that the user can ask for it again.
    if !empty_logs(open) {
        return Err(halfway(false));
    }
    erase(store, waits, &shown.plan, now).map_err(|stop| match stop {
        Stop::Other(_) => halfway(true),
        stop => stop,
    })
}

/// What was deleted is still in the write-ahead logs of the two files until these are emptied, which
/// cannot be while someone else reads them: a trace being written, for a moment.
fn empty_logs(open: &impl Open) -> bool {
    (0..20).any(|n| {
        if n > 0 {
            std::thread::sleep(Duration::from_millis(50));
        }
        let file = open.history_and_last(|history, _| history.file());
        file.is_ok_and(|file| matches!(empty_log_of(&file), Ok(true)))
            && matches!(open.places(|places| places.tasks.empty_log()), Ok(Ok(true)))
    })
}

impl Places<'_> {
    /// Erases `all`, one by one, if each place is still as it was shown. `false`, and nothing went:
    /// History was written to since it was looked through, and that may have the words.
    fn forget(
        &mut self,
        open: &impl Open,
        history: Has,
        shown: &Shown,
        all: &[&Found],
    ) -> Result<bool, Stop> {
        let plan = &shown.plan;
        let writes = history.writes;
        if find(plan.clone(), history, self)? != *shown {
            return Err(Stop::Changed);
        }
        let same = open.history_and_last(|history, last| {
            let same = history.writes().is_ok_and(|now| now == writes);
            if same {
                last.take_if(|text| plan.are_in(text));
                // Kept one by one, so no look for the words finds them.
                history
                    .forget_left_words(|word| plan.seek.share_one(word))
                    .map_err(|why| why.to_string())?;
            }
            Ok(same)
        });
        let same = same.and_then(|same| same);
        if !same.map_err(|why| Stop::Other(Why::Other(why)))? {
            return Ok(false);
        }
        for (n, found) in all.iter().enumerate() {
            if !self.erase(open, found) {
                let these = |some: &[&Found]| some.iter().map(|&found| found.clone()).collect();
                return Err(Stop::Halfway {
                    gone: these(&all[..n]),
                    left: these(&all[n..]),
                    emptied: false,
                });
            }
        }
        Ok(true)
    }

    /// Others may write to History and to the to-dos meanwhile, so what is theirs is compared again.
    fn erase(&mut self, open: &impl Open, found: &Found) -> bool {
        let of_history = |table, id, erase: fn(&mut SqliteHistory, i64) -> Result<(), Error>| {
            let done = open.history_and_last(|history, _| {
                let same = history.is_still(table, id, &found.whole);
                same.unwrap_or(false) && erase(history, id).is_ok()
            });
            done.unwrap_or(false)
        };
        match &found.item {
            Item::Command(id) => of_history("command_log", *id, SqliteHistory::forget_command),
            Item::Dictation(id) => of_history("dictations", *id, SqliteHistory::delete_item),
            Item::Question(id) => of_history("chat_turns", *id, SqliteHistory::delete_turn),
            Item::Sample(name) => self.samples.delete_named(name).is_ok(),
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
