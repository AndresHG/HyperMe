//! [`MeetingStore`] on the to-dos' database (specs/1293-meetings, section 5), so that accepting a
//! line of the notes and adding its to-do are one transaction. The sound is beside it, in a folder
//! for each meeting. Portable code: the app passes the paths.
//!
//! Forgotten words leave the file too. `secure_delete` overwrites what a change frees, but SQLite
//! keeps old copies of rows it has moved within the file, so after every deletion the file is
//! written anew and its journal emptied ([`sweep`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use hyperme_core::commands::dates::said_in;
use hyperme_core::meeting_notes::{Guest, Kind, Line, Notes, Owner, Quote, not_answered};
use hyperme_core::meeting_store::{
    Gap, Had, Item, ItemId, ItemState, Meeting, MeetingCleanup, MeetingId, MeetingStore,
    NewMeeting, NewTurn, PersonId, ReadSide, Run, Saved, Service, Sound, StartedBy, Step, StepLine,
    StepState, Turn, TurnId, TurnSide, WordsFrom,
};
use hyperme_core::tasks::{NewTask, TaskId};
use hyperme_core::traits::{Error, ErrorKind};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::meeting_files::sound_path;
use crate::task_store::{SqliteTaskStore, date_text, insert, parse_date};
use crate::wav_file::HEADER_BYTES;

#[derive(Debug)]
pub struct SqliteMeetingStore {
    tasks: Arc<SqliteTaskStore>,
    sound: PathBuf,
}

fn failed(what: impl Display) -> Error {
    Error {
        kind: ErrorKind::Device,
        message: format!("meetings: {what}"),
    }
}

/// Both ways of each value that is written as a word.
macro_rules! words {
    ($to:ident, $from:ident, $type:ty, $($value:path => $word:literal),+ $(,)?) => {
        fn $to(value: $type) -> &'static str {
            match value { $($value => $word),+ }
        }
        fn $from(row: &Row<'_>, column: usize) -> rusqlite::Result<$type> {
            match row.get_ref(column)?.as_str()? {
                $($word => Ok($value),)+
                other => Err(rusqlite::Error::FromSqlConversionFailure(
                    column, Type::Text, format!("unknown word {other:?}").into(),
                )),
            }
        }
    };
}
words!(cleanup_text, cleanup_in, MeetingCleanup,
    MeetingCleanup::Off => "off", MeetingCleanup::ThisMac => "this-mac",
    MeetingCleanup::Cloud => "cloud");
words!(started_text, started_in, StartedBy,
    StartedBy::Card => "card", StartedBy::Hand => "hand", StartedBy::Room => "room");
words!(sound_text, sound_in, Sound, Sound::Kept => "kept", Sound::Gone => "gone");
words!(side_text, side_in, TurnSide,
    TurnSide::Me => "me", TurnSide::Them => "them", TurnSide::Room => "room");
words!(had_text, had_in, Had,
    Had::Words => "words", Had::Silence => "silence", Had::SoundNoWords => "sound_no_words",
    Had::NoFile => "no_file");
words!(step_text, step_in, Step,
    Step::Read => "read", Step::Clean => "clean", Step::Notes => "notes", Step::Facts => "facts");
words!(state_text, state_in, StepState,
    StepState::Waiting => "waiting", StepState::Running => "running", StepState::Done => "done",
    StepState::Empty => "empty", StepState::Unmended => "unmended", StepState::Failed => "failed", StepState::TooLong => "too_long",
    StepState::CutOff => "cut_off");
words!(kind_text, kind_in, Kind,
    Kind::Summary => "summary", Kind::Decision => "decision", Kind::Open => "open");
words!(item_state_text, item_state_in, ItemState,
    ItemState::Proposed => "proposed", ItemState::Accepted => "accepted", ItemState::Removed => "removed");
words!(from_text, from_in, WordsFrom,
    WordsFrom::Raw => "raw", WordsFrom::Cleaned => "cleaned", WordsFrom::Corrected => "corrected");

/// The columns [`turn_in`] reads, of a `meeting_turn t`.
const TURN: &str = "t.id, t.side, t.start_ms, t.end_ms, t.raw, t.cleaned, t.corrected, t.erased";

fn turn_in(r: &Row<'_>) -> rusqlite::Result<Turn> {
    Ok(Turn {
        id: TurnId(r.get(0)?),
        side: side_in(r, 1)?,
        start_ms: r.get(2)?,
        end_ms: r.get(3)?,
        raw: r.get(4)?,
        cleaned: r.get(5)?,
        corrected: r.get(6)?,
        erased: r.get::<_, i64>(7)? != 0,
    })
}

/// The meetings that nobody asked to delete. One in `meeting_gone` that still has its row is a
/// deletion that failed half way: it is read, shown and worked on no more, and the next launch
/// deletes it. Whatever shows a meeting or runs a step of it looks here, not in `meeting`.
const HERE: &str = "(SELECT * FROM meeting WHERE id NOT IN (SELECT id FROM meeting_gone))";

/// The lines of the notes that `which` picks, a clause over `meeting_item i`, `meeting m` and the
/// owner `p`, with their quotes. `value` is its `?1`.
fn items_in(db: &Connection, which: &str, value: &str) -> rusqlite::Result<Vec<Item>> {
    let mut items = db
        .prepare(&format!(
            "SELECT i.id, i.meeting, i.state, i.kind, i.text, i.owner, p.is_user, i.owner_said,
                    i.due_said, i.due_day
             FROM meeting_item i JOIN {HERE} m ON m.id = i.meeting
                  LEFT JOIN meeting_person p ON p.id = i.owner
             WHERE {which}"
        ))?
        .query_map([value], |r| {
            let owner = match (r.get(5)?, r.get(6)?, r.get(7)?) {
                (Some(_), Some(true), _) => Owner::Me,
                (Some(guest), _, _) => Owner::Guest(PersonId(guest)),
                (None, _, Some(name)) => Owner::Said(name),
                (None, _, None) => Owner::Unknown,
            };
            let day: Option<String> = r.get(9)?;
            let due = day.map(|day| parse_date(&day)).transpose().map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(9, Type::Text, e.to_string().into())
            })?;
            Ok(Item {
                id: ItemId(r.get(0)?),
                meeting: MeetingId(r.get(1)?),
                state: item_state_in(r, 2)?,
                line: Line {
                    kind: kind_in(r, 3)?,
                    text: r.get(4)?,
                    owner,
                    due_said: r.get(8)?,
                    due,
                    quotes: vec![],
                },
                turns: vec![],
            })
        })?
        .collect::<rusqlite::Result<Vec<Item>>>()?;
    let mut quotes = db.prepare(&format!(
        "SELECT {TURN}, q.words, q.words_from FROM meeting_quote q JOIN meeting_turn t ON t.id = q.turn
         WHERE q.item = ?1 ORDER BY q.id"
    ))?;
    for item in &mut items {
        for found in quotes.query_map([item.id.0], |r| {
            Ok((turn_in(r)?, r.get(8)?, from_in(r, 9)?))
        })? {
            let (turn, words, from) = found?;
            item.line.quotes.push(Quote {
                turn: turn.id,
                words,
                from,
            });
            item.turns.push(turn);
        }
    }
    Ok(items)
}

/// Takes out of the notes of a meeting what may come from words forgotten just now, in the lines
/// that quote other turns too: a line is written to be understood alone, so it may hold the day,
/// the name or the matter of another turn. The summary goes, and the title the notes gave. Every
/// other line stays, with its own quote for a text, and with the day and the name that its own turn
/// holds. Notes made again say it well.
fn forget_in_notes(tx: &Transaction<'_>, id: &MeetingId) -> rusqlite::Result<()> {
    tx.execute(
        "DELETE FROM meeting_item WHERE meeting = ?1 AND kind = 'summary'",
        [&id.0],
    )?;
    tx.execute(
        "UPDATE meeting SET title = NULL, title_by = NULL WHERE id = ?1 AND title_by = 'notes'",
        [&id.0],
    )?;
    for item in items_in(tx, "i.meeting = ?1", &id.0)? {
        let own = |words: &str| item.turns.iter().any(|t| said_in(words, t.words()));
        let text = item.line.quotes.iter().find_map(|q| q.words.as_deref());
        let day_said = item.line.due_said.as_deref().is_some_and(own);
        let name = match &item.line.owner {
            Owner::Said(name) if own(name) => Some(name),
            _ => None,
        };
        tx.execute(
            "UPDATE meeting_item SET text = ?2, owner_said = ?3, recipient = NULL,
                recipient_said = NULL,
                owner = CASE WHEN ?4 THEN owner END,
                due_said = CASE WHEN ?5 THEN due_said END,
                due_day = CASE WHEN ?5 THEN due_day END
             WHERE id = ?1",
            params![
                item.id.0,
                text.unwrap_or_default(),
                name,
                item.line.owner == Owner::Me,
                day_said
            ],
        )?;
    }
    older_words(tx, id, &[Step::Notes, Step::Facts])
}

/// The user's own row among the people of a meeting, made if it is not there: a call begun by
/// hand has no invitation.
fn user_of(tx: &Transaction<'_>, id: &str) -> rusqlite::Result<i64> {
    let there = tx
        .query_row(
            "SELECT id FROM meeting_person WHERE meeting = ?1 AND is_user = 1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(user) = there {
        return Ok(user);
    }
    tx.query_row(
        "INSERT INTO meeting_person (meeting, is_user, presence) VALUES (?1, 1, 'invited')
         RETURNING id",
        [id],
        |r| r.get(0),
    )
}

/// The meeting's words changed: what is running may not save.
fn raise(tx: &Transaction<'_>, id: &MeetingId) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE meeting SET revision = revision + 1 WHERE id = ?1",
        [&id.0],
    )?;
    Ok(())
}

/// Marks these steps as made from words that have changed. One that ended because the text was too
/// long has only failed now: that was said of the text before.
fn older_words(tx: &Transaction<'_>, id: &MeetingId, steps: &[Step]) -> rusqlite::Result<()> {
    for step in steps {
        tx.execute(
            "UPDATE meeting_step SET from_older_words = 1,
                 state = CASE state WHEN 'too_long' THEN 'failed' ELSE state END
             WHERE meeting = ?1 AND step = ?2",
            params![id.0, step_text(*step)],
        )?;
    }
    Ok(())
}

/// Whether a run may still save. When the meeting changed under it, its step waits again, or has
/// failed when it came from a press.
fn may_save(tx: &Transaction<'_>, run: &Run) -> rusqlite::Result<Saved> {
    let now: Option<u32> = tx
        .query_row(
            &format!(
                "SELECT m.revision FROM {HERE} m JOIN meeting_step s ON s.meeting = m.id
                 WHERE m.id = ?1 AND s.step = ?2 AND s.run = ?3 AND s.state = 'running'"
            ),
            params![run.meeting.0, step_text(run.step), run.number],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match now {
        None => Saved::No,
        Some(revision) if revision == run.revision => Saved::Yes,
        Some(_) => {
            let by_itself = tx.query_row(
                "SELECT by_itself FROM meeting_step WHERE meeting = ?1 AND step = ?2",
                params![run.meeting.0, step_text(run.step)],
                |r| r.get(0),
            )?;
            if by_itself {
                set_state(tx, run, StepState::Waiting)?;
                Saved::WaitsAgain
            } else {
                set_state(tx, run, StepState::Failed)?;
                Saved::No
            }
        }
    })
}

/// The number under which `meeting_side` keeps what the last try found when it gave no reading.
/// Readings are numbered from 1.
const NO_READING: u32 = 0;

/// What a reading found on each side, the user's first: `me` is before `them`.
fn sides_of(
    db: &Connection,
    id: &MeetingId,
    reading: Option<u32>,
) -> rusqlite::Result<Vec<ReadSide>> {
    db.prepare(
        "SELECT side, had FROM meeting_side WHERE meeting = ?1 AND reading = ?2 ORDER BY side",
    )?
    .query_map(params![id.0, reading], |r| {
        Ok(ReadSide {
            side: side_in(r, 0)?,
            had: had_in(r, 1)?,
        })
    })?
    .collect()
}

fn add_sides(
    tx: &Transaction<'_>,
    id: &MeetingId,
    reading: u32,
    sides: &[ReadSide],
) -> rusqlite::Result<()> {
    for ReadSide { side, had } in sides {
        tx.execute(
            "INSERT INTO meeting_side (meeting, reading, side, had) VALUES (?1, ?2, ?3, ?4)",
            params![id.0, reading, side_text(*side), had_text(*had)],
        )?;
    }
    Ok(())
}

/// Drops what the last try found, before one that knows better or knows nothing of the sides.
fn forget_try(tx: &Transaction<'_>, id: &MeetingId) -> rusqlite::Result<()> {
    tx.execute(
        "DELETE FROM meeting_side WHERE meeting = ?1 AND reading = ?2",
        params![id.0, NO_READING],
    )?;
    tx.execute(
        "UPDATE meeting SET tried_language = NULL WHERE id = ?1",
        [&id.0],
    )?;
    Ok(())
}

fn set_state(tx: &Transaction<'_>, run: &Run, state: StepState) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE meeting_step SET state = ?3 WHERE meeting = ?1 AND step = ?2",
        params![run.meeting.0, step_text(run.step), state_text(state)],
    )?;
    Ok(())
}

/// Whether there are lines that wait for an answer, of today's words, in notes that left out fewer
/// than these, or as many when these are not mended. A press makes notes of the same words again only
/// when those are [`StepState::Unmended`], to get lines back, so it must not take others away.
fn no_better(
    tx: &Transaction<'_>,
    id: &str,
    left_out: usize,
    unmended: bool,
) -> rusqlite::Result<bool> {
    tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM meeting_step
                        WHERE meeting = ?1 AND step = 'notes' AND NOT from_older_words
                          AND (left_out < ?2 OR (?3 AND left_out = ?2)))
            AND EXISTS (SELECT 1 FROM meeting_item
                        WHERE meeting = ?1 AND state = 'proposed' AND owner_by IS NULL)",
        params![id, left_out as i64, unmended],
        |r| r.get(0),
    )
}

/// The run saved: its step is of today's words.
fn finished(tx: &Transaction<'_>, run: &Run, state: StepState) -> rusqlite::Result<()> {
    set_state(tx, run, state)?;
    tx.execute(
        "UPDATE meeting_step SET from_older_words = 0 WHERE meeting = ?1 AND step = ?2",
        params![run.meeting.0, step_text(run.step)],
    )?;
    Ok(())
}

/// Notes, with the deletion itself, that the file has to be swept: a crash or a busy file leaves
/// it for the next time, at the next launch at the latest.
fn to_sweep(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute("INSERT OR IGNORE INTO meeting_sweep (id) VALUES (1)", [])?;
    Ok(())
}

/// Writes the file anew and empties its journal, if words were deleted since the last time.
fn sweep(db: &Connection) -> Result<(), Error> {
    let busy = |e| {
        failed(format!(
            "deleted, but old copies may stay until the next launch: {e}"
        ))
    };
    let waiting: bool = db
        .query_row("SELECT EXISTS (SELECT 1 FROM meeting_sweep)", [], |r| {
            r.get(0)
        })
        .map_err(failed)?;
    if !waiting {
        return Ok(());
    }
    db.execute_batch("VACUUM")
        .map_err(|e| busy(e.to_string()))?;
    let in_use: bool = db
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0))
        .map_err(|e| busy(e.to_string()))?;
    if in_use {
        return Err(busy("somebody else reads the file".into()));
    }
    db.execute("DELETE FROM meeting_sweep", [])
        .map_err(failed)?;
    Ok(())
}

/// The step no longer runs by itself. One that never began is as if it had not been asked for;
/// one left halfway has failed, and waits for a press.
fn turn_off(tx: &Transaction<'_>, id: &MeetingId, step: Step) -> rusqlite::Result<bool> {
    let never_began = tx.execute(
        "DELETE FROM meeting_step
         WHERE meeting = ?1 AND step = ?2 AND by_itself AND state = 'waiting' AND run = 0",
        params![id.0, step_text(step)],
    )?;
    let had_begun = tx.execute(
        "UPDATE meeting_step SET by_itself = 0,
             state = iif(state IN ('waiting', 'cut_off'), 'failed', state)
         WHERE meeting = ?1 AND step = ?2 AND by_itself",
        params![id.0, step_text(step)],
    )?;
    Ok(never_began + had_begun == 1)
}

impl SqliteMeetingStore {
    /// Opens the meetings of the to-dos' database, with their sound under `sound`. Once, at
    /// launch: a step that was running is written down as cut off, or failed when it came from a
    /// press, and a deletion that was cut
    /// short is finished. When that cannot be, the meetings open all the same, and the next launch
    /// tries again.
    pub fn open(tasks: Arc<SqliteTaskStore>, sound: PathBuf) -> Result<Self, Error> {
        let store = SqliteMeetingStore { tasks, sound };
        {
            let db = store.tasks.db();
            db.execute_batch("PRAGMA secure_delete = ON")
                .map_err(failed)?;
            db.execute(
                "UPDATE meeting_step SET state = iif(by_itself, 'cut_off', 'failed')
                 WHERE state = 'running'",
                [],
            )
            .map_err(failed)?;
            // A meeting whose Delete was never done. If this fails nothing opens: its text could
            // be read and sent.
            db.execute(
                "INSERT OR IGNORE INTO meeting_gone (id, deleted_ms)
                 SELECT id, to_delete_ms FROM meeting WHERE to_delete_ms IS NOT NULL",
                [],
            )
            .map_err(failed)?;
        }
        // The rows before the sweep, which takes their words out of the file.
        let rows = store.finish_rows();
        let swept = sweep(&store.tasks.db());
        for done in [rows, swept, store.finish_deletions().map(|_| ())] {
            if let Err(e) = done {
                tracing::warn!("{e}");
            }
        }
        Ok(store)
    }

    /// Writes down that this meeting is to be deleted, and no more: the next
    /// [`SqliteMeetingStore::open`] deletes it, also one with no end. Until then it is `HERE`, since
    /// it may still be recorded.
    pub fn to_delete(&self, id: &MeetingId, now_ms: i64) -> Result<(), Error> {
        self.write(|tx| {
            tx.execute(
                "UPDATE meeting SET to_delete_ms = ?2 WHERE id = ?1",
                params![id.0, now_ms],
            )?;
            Ok(())
        })
    }

    /// Writes down that the question of Stop and delete is open for this meeting (R-21). Also for
    /// one with no end: it is written before the recording closes.
    pub fn ask_delete(&self, id: &MeetingId) -> Result<(), Error> {
        self.write(|tx| {
            tx.execute("UPDATE meeting SET asked_delete = 1 WHERE id = ?1", [&id.0])?;
            Ok(())
        })
    }

    /// The meetings whose question is still open. Not those that are being deleted.
    pub fn asked_delete(&self) -> Result<Vec<MeetingId>, Error> {
        let db = self.tasks.db();
        let asked: rusqlite::Result<Vec<MeetingId>> = db
            .prepare(&format!("SELECT id FROM {HERE} WHERE asked_delete"))
            .and_then(|mut found| found.query_map([], |r| r.get(0).map(MeetingId))?.collect());
        asked.map_err(failed)
    }

    /// Takes [`SqliteMeetingStore::to_delete`] and [`SqliteMeetingStore::ask_delete`] back. An error
    /// when it is being deleted already.
    pub fn keep(&self, id: &MeetingId) -> Result<(), Error> {
        let kept = self.write(|tx| {
            tx.execute(
                "UPDATE meeting SET to_delete_ms = NULL, asked_delete = 0
                 WHERE id = ?1 AND id NOT IN (SELECT id FROM meeting_gone)",
                [&id.0],
            )
        })?;
        match kept {
            1 => Ok(()),
            _ => Err(failed("its deletion has begun")),
        }
    }

    /// Whether some side of this meeting has a file with sound in it, be it only silence.
    pub fn has_sound(&self, id: &MeetingId) -> bool {
        [TurnSide::Me, TurnSide::Them, TurnSide::Room]
            .map(|side| sound_path(&self.sound, id, side))
            .iter()
            .any(|path| std::fs::metadata(path).is_ok_and(|file| file.len() > HEADER_BYTES))
    }

    /// Whether the folder of this meeting's sound is still there, for one whose sound should be
    /// gone. What cannot be told counts as there: nobody may be told that it is gone when it is not.
    pub fn sound_left(&self, id: &MeetingId) -> bool {
        let folder = std::fs::symlink_metadata(self.sound.join(&id.0));
        !matches!(folder, Err(e) if e.kind() == io::ErrorKind::NotFound)
    }

    /// Runs `change` in one transaction.
    fn write<T>(
        &self,
        change: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
    ) -> Result<T, Error> {
        let mut db = self.tasks.db();
        let tx = db.transaction().map_err(failed)?;
        let done = change(&tx).map_err(failed)?;
        tx.commit().map_err(failed)?;
        Ok(done)
    }

    /// Moves a line of the notes from one state to another; `false` when it was not in the first.
    fn answer(&self, item: ItemId, from: ItemState, to: ItemState) -> Result<bool, Error> {
        self.write(|tx| {
            let moved = tx.execute(
                "UPDATE meeting_item SET state = ?3
                 WHERE id = ?1 AND state = ?2 AND kind != 'summary'",
                params![item.0, item_state_text(from), item_state_text(to)],
            )?;
            Ok(moved == 1)
        })
    }

    /// Deletes the folder of a meeting whose sound should be gone. Any other is left alone.
    /// `false` when there was nothing to delete.
    fn delete_sound(&self, id: &str) -> Result<bool, Error> {
        let gone: bool = self
            .tasks
            .db()
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM meeting_gone WHERE id = ?1)
                     OR EXISTS (SELECT 1 FROM meeting WHERE id = ?1 AND sound = 'gone')",
                [id],
                |r| r.get(0),
            )
            .map_err(failed)?;
        if !gone {
            return Ok(false);
        }
        match std::fs::remove_dir_all(self.sound.join(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(failed(e)),
            done => Ok(done.is_ok()),
        }
    }

    /// Deletes the row of a meeting in `meeting_gone`, with all that hangs from it.
    fn delete_row(&self, id: &str) -> Result<(), Error> {
        self.write(|tx| {
            let there = tx.execute(
                "DELETE FROM meeting WHERE id = ?1 AND id IN (SELECT id FROM meeting_gone)",
                [id],
            )?;
            if there == 1 {
                to_sweep(tx)?;
            }
            Ok(())
        })
    }

    /// Tries every row that a deletion left, also after one that fails.
    fn finish_rows(&self) -> Result<(), Error> {
        let left: Vec<String> = self
            .tasks
            .db()
            .prepare("SELECT id FROM meeting WHERE id IN (SELECT id FROM meeting_gone)")
            .and_then(|mut found| found.query_map([], |r| r.get(0))?.collect())
            .map_err(failed)?;
        let mut done = Ok(());
        for id in left {
            done = self.delete_row(&id).and(done);
        }
        done
    }
}

fn service_in(row: &Row<'_>) -> rusqlite::Result<Option<Service>> {
    let provider: Option<String> = row.get("named_provider")?;
    let endpoint: Option<String> = row.get("named_endpoint")?;
    Ok(provider
        .zip(endpoint)
        .map(|(provider, endpoint)| Service { provider, endpoint }))
}

impl MeetingStore for SqliteMeetingStore {
    fn create(&self, meeting: &NewMeeting, by_themselves: &[Step]) -> Result<MeetingId, Error> {
        self.write(|tx| {
            loop {
                let id: String =
                    tx.query_row("SELECT lower(hex(randomblob(5)))", [], |r| r.get(0))?;
                let new = tx.execute(
                    "INSERT INTO meeting (id, started_ms, utc_offset_min, started_by, language, cleanup,
                                          named_provider, named_endpoint)
                     SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8
                     WHERE NOT EXISTS (SELECT 1 FROM meeting WHERE id = ?1)
                       AND NOT EXISTS (SELECT 1 FROM meeting_gone WHERE id = ?1)",
                    params![
                        id,
                        meeting.started_ms,
                        meeting.utc_offset_min,
                        started_text(meeting.started_by),
                        meeting.language,
                        cleanup_text(meeting.cleanup),
                        meeting.named.as_ref().map(|s| &s.provider),
                        meeting.named.as_ref().map(|s| &s.endpoint)
                    ],
                )?;
                if new == 1 {
                    let notes = by_themselves.contains(&Step::Notes);
                    for step in by_themselves {
                        if *step == Step::Clean && !notes {
                            continue;
                        }
                        tx.execute(
                            "INSERT INTO meeting_step (meeting, step, state, by_itself)
                             VALUES (?1, ?2, 'waiting', 1)",
                            params![id, step_text(*step)],
                        )?;
                    }
                    return Ok(MeetingId(id));
                }
            }
        })
    }

    fn end(&self, id: &MeetingId, ended_ms: i64, gaps: &[Gap]) -> Result<(), Error> {
        self.write(|tx| {
            let ended = tx.execute(
                "UPDATE meeting SET ended_ms = ?2 WHERE id = ?1 AND ended_ms IS NULL",
                params![id.0, ended_ms],
            )?;
            if ended == 0 {
                return Ok(());
            }
            for gap in gaps {
                tx.execute(
                    "INSERT INTO meeting_gap (meeting, side, from_ms, to_ms) VALUES (?1, ?2, ?3, ?4)",
                    params![id.0, side_text(gap.side), gap.from_ms, gap.to_ms],
                )?;
            }
            Ok(())
        })
    }

    fn meeting(&self, id: &MeetingId) -> Result<Option<Meeting>, Error> {
        let db = self.tasks.db();
        let found = db
            .query_row(
                &format!(
                    "SELECT started_ms, utc_offset_min, started_by, language, cleanup, ended_ms,
                            sound, reading, title, named_provider, named_endpoint, not_read,
                            tried_language
                     FROM {HERE} WHERE id = ?1"
                ),
                [&id.0],
                |r| {
                    Ok(Meeting {
                        id: id.clone(),
                        start: NewMeeting {
                            started_ms: r.get(0)?,
                            utc_offset_min: r.get(1)?,
                            started_by: started_in(r, 2)?,
                            language: r.get(3)?,
                            cleanup: cleanup_in(r, 4)?,
                            named: service_in(r)?,
                        },
                        ended_ms: r.get(5)?,
                        sound: sound_in(r, 6)?,
                        reading: r.get(7)?,
                        title: r.get(8)?,
                        sides: vec![],
                        gaps: vec![],
                        not_read: r.get(11)?,
                        tried: vec![],
                        tried_language: r.get(12)?,
                    })
                },
            )
            .optional()
            .map_err(failed)?;
        let Some(mut meeting) = found else {
            return Ok(None);
        };
        meeting.sides = sides_of(&db, id, meeting.reading).map_err(failed)?;
        meeting.tried = sides_of(&db, id, Some(NO_READING)).map_err(failed)?;
        meeting.gaps = db
            .prepare(
                "SELECT side, from_ms, to_ms FROM meeting_gap WHERE meeting = ?1
                 ORDER BY from_ms, id",
            )
            .and_then(|mut found| {
                found
                    .query_map([&id.0], |r| {
                        Ok(Gap {
                            side: side_in(r, 0)?,
                            from_ms: r.get(1)?,
                            to_ms: r.get(2)?,
                        })
                    })?
                    .collect()
            })
            .map_err(failed)?;
        Ok(Some(meeting))
    }

    fn left_open(&self) -> Result<Vec<MeetingId>, Error> {
        self.tasks
            .db()
            .prepare(&format!(
                "SELECT id FROM {HERE} WHERE ended_ms IS NULL ORDER BY started_ms, id"
            ))
            .and_then(|mut found| found.query_map([], |r| r.get(0).map(MeetingId))?.collect())
            .map_err(failed)
    }

    fn all(&self) -> Result<Vec<MeetingId>, Error> {
        self.tasks
            .db()
            .prepare(&format!(
                "SELECT id FROM {HERE} ORDER BY started_ms DESC, id"
            ))
            .and_then(|mut found| found.query_map([], |r| r.get(0).map(MeetingId))?.collect())
            .map_err(failed)
    }

    fn left_to_do(&self) -> Result<Vec<MeetingId>, Error> {
        self.tasks
            .db()
            .prepare(&format!(
                "SELECT id FROM {HERE} m WHERE ended_ms IS NOT NULL AND EXISTS
                    (SELECT 1 FROM meeting_step WHERE meeting = m.id AND by_itself
                       AND state IN ('waiting', 'running', 'cut_off'))
                 ORDER BY started_ms DESC, id"
            ))
            .and_then(|mut found| found.query_map([], |r| r.get(0).map(MeetingId))?.collect())
            .map_err(failed)
    }

    fn set_by_itself(&self, id: &MeetingId, step: Step, on: bool) -> Result<bool, Error> {
        self.write(|tx| {
            if on {
                return Ok(tx.execute(
                    "INSERT INTO meeting_step (meeting, step, state, by_itself)
                     SELECT id, ?2, 'waiting', 1 FROM meeting WHERE id = ?1 AND ended_ms IS NULL
                       AND (?2 != ?3 OR EXISTS (SELECT 1 FROM meeting_step
                                                WHERE meeting = ?1 AND step = ?4 AND by_itself))
                     ON CONFLICT DO NOTHING",
                    params![
                        id.0,
                        step_text(step),
                        step_text(Step::Clean),
                        step_text(Step::Notes)
                    ],
                )? == 1);
            }
            if step == Step::Notes {
                turn_off(tx, id, Step::Clean)?;
            }
            turn_off(tx, id, step)
        })
    }

    fn set_language(&self, id: &MeetingId, language: &str) -> Result<bool, Error> {
        self.write(|tx| {
            let changed = tx.execute(
                "UPDATE meeting SET language = ?2
                 WHERE id = ?1 AND ended_ms IS NOT NULL AND sound = ?3
                   AND NOT EXISTS (SELECT 1 FROM meeting_step
                                   WHERE meeting = ?1 AND step = ?4 AND state = 'running')",
                params![
                    id.0,
                    language,
                    sound_text(Sound::Kept),
                    step_text(Step::Read)
                ],
            )?;
            if changed == 0 {
                return Ok(false);
            }
            // They were of a try in the other language.
            forget_try(tx, id)?;
            // So that it is read at the next launch if this one ends before it.
            tx.execute(
                "UPDATE meeting_step SET state = 'waiting'
                 WHERE meeting = ?1 AND step = ?2 AND by_itself",
                params![id.0, step_text(Step::Read)],
            )?;
            Ok(true)
        })
    }

    fn wait(&self, id: &MeetingId, step: Step) -> Result<(), Error> {
        self.write(|tx| {
            tx.execute(
                "UPDATE meeting_step SET state = 'waiting'
                 WHERE meeting = ?1 AND step = ?2 AND by_itself",
                params![id.0, step_text(step)],
            )?;
            Ok(())
        })
    }

    fn begin(
        &self,
        id: &MeetingId,
        step: Step,
        service: &str,
        model: &str,
        by_itself: bool,
        now_ms: i64,
    ) -> Result<Option<Run>, Error> {
        self.write(|tx| {
            let before = tx
                .query_row(
                    "SELECT service, model FROM meeting_step WHERE meeting = ?1 AND step = ?2 AND run > 0",
                    params![id.0, step_text(step)],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let begun = tx.execute(
                &format!(
                    "INSERT INTO meeting_step (meeting, step, state, service, model, at_ms, reading,
                                               run, by_itself)
                     SELECT id, ?2, 'running', ?3, ?4, ?5, reading, 1, ?6 FROM {HERE}
                     WHERE id = ?1 AND ended_ms IS NOT NULL
                       AND (NOT ?6 OR EXISTS (SELECT 1 FROM meeting_step
                                              WHERE meeting = ?1 AND step = ?2 AND by_itself))
                       AND (?2 != ?7 OR sound = ?8)
                     ON CONFLICT DO UPDATE SET state = 'running', service = ?3, model = ?4,
                         at_ms = ?5, reading = excluded.reading, run = run + 1, by_itself = ?6"
                ),
                params![
                    id.0,
                    step_text(step),
                    service,
                    model,
                    now_ms,
                    by_itself,
                    step_text(Step::Read),
                    sound_text(Sound::Kept)
                ],
            )?;
            if begun == 0 {
                return Ok(None);
            }
            if step == Step::Notes && !by_itself {
                turn_off(tx, id, Step::Clean)?;
            }
            if step == Step::Read {
                tx.execute("UPDATE meeting SET not_read = NULL WHERE id = ?1", [&id.0])?;
                forget_try(tx, id)?;
            }
            tx.query_row(
                "SELECT s.run, m.revision, m.reading
                 FROM meeting m JOIN meeting_step s ON s.meeting = m.id
                 WHERE m.id = ?1 AND s.step = ?2",
                params![id.0, step_text(step)],
                |r| {
                    Ok(Run {
                        meeting: id.clone(),
                        step,
                        number: r.get(0)?,
                        revision: r.get(1)?,
                        reading: r.get(2)?,
                        before,
                    })
                },
            )
            .optional()
        })
    }

    fn steps(&self, id: &MeetingId) -> Result<Vec<StepLine>, Error> {
        let db = self.tasks.db();
        let mut lines = db
            .prepare(
                "SELECT step, state, service, model, from_older_words, left_out, by_itself
                 FROM meeting_step
                 WHERE meeting = ?1 AND meeting NOT IN (SELECT id FROM meeting_gone)",
            )
            .and_then(|mut found| {
                found
                    .query_map([&id.0], |r| {
                        Ok(StepLine {
                            step: step_in(r, 0)?,
                            state: state_in(r, 1)?,
                            service: r.get(2)?,
                            model: r.get(3)?,
                            from_older_words: r.get(4)?,
                            left_out: r.get(5)?,
                            by_itself: r.get(6)?,
                        })
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .map_err(failed)?;
        lines.sort_by_key(|line| line.step as u8);
        Ok(lines)
    }

    fn save_reading(
        &self,
        run: &Run,
        language: &str,
        sides: &[ReadSide],
        turns: &[NewTurn],
    ) -> Result<Saved, Error> {
        self.write(|tx| {
            let saved = may_save(tx, run)?;
            if saved != Saved::Yes {
                return Ok(saved);
            }
            let id = &run.meeting.0;
            let number: u32 = tx.query_row(
                "INSERT INTO meeting_reading (meeting, number, language, model, made_ms)
                 SELECT ?1, 1 + coalesce((SELECT max(number) FROM meeting_reading WHERE meeting = ?1), 0),
                        ?2, model, at_ms
                 FROM meeting_step WHERE meeting = ?1 AND step = 'read'
                 RETURNING number",
                params![id, language],
                |r| r.get(0),
            )?;
            add_sides(tx, &run.meeting, number, sides)?;
            // The stretches that `erase` blanked, not those a reading blanked after it: or each
            // new reading would forget a little more.
            let mut forgotten = tx.prepare(
                "SELECT EXISTS (SELECT 1 FROM meeting_turn WHERE meeting = ?1 AND side = ?2
                    AND erased = 1 AND start_ms < ?4 AND end_ms > ?3)",
            )?;
            let mut add = tx.prepare(
                "INSERT INTO meeting_turn (meeting, reading, position, side, start_ms, end_ms, language, raw, erased)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            let mut state = StepState::Empty;
            for (position, turn) in turns.iter().enumerate() {
                // A turn takes some time, so that it can overlap another.
                let end = turn.end_ms.max(turn.start_ms + 1);
                let side = side_text(turn.side);
                let erased: bool =
                    forgotten.query_row(params![id, side, turn.start_ms, end], |r| r.get(0))?;
                let words = if erased { "" } else { turn.words.as_str() };
                if !words.trim().is_empty() {
                    state = StepState::Done;
                }
                add.execute(params![
                    id,
                    number,
                    position as i64,
                    side,
                    turn.start_ms,
                    end,
                    language,
                    words,
                    if erased { 2 } else { 0 }
                ])?;
            }
            tx.execute("UPDATE meeting SET reading = ?2 WHERE id = ?1", params![id, number])?;
            raise(tx, &run.meeting)?;
            older_words(tx, &run.meeting, &[Step::Clean, Step::Notes, Step::Facts])?;
            finished(tx, run, state)?;
            Ok(saved)
        })
    }

    fn save_not_read(&self, run: &Run, sides: &[ReadSide], why: &str) -> Result<Saved, Error> {
        self.write(|tx| {
            let saved = may_save(tx, run)?;
            if saved != Saved::Yes {
                return Ok(saved);
            }
            // The beginning of this run took away the sides of the try before.
            add_sides(tx, &run.meeting, NO_READING, sides)?;
            tx.execute(
                "UPDATE meeting SET not_read = ?2, tried_language = language,
                    language = coalesce((SELECT r.language FROM meeting_reading r
                                         WHERE r.meeting = meeting.id AND r.number = meeting.reading),
                                        language)
                 WHERE id = ?1",
                params![run.meeting.0, why],
            )?;
            set_state(tx, run, StepState::Failed)?;
            Ok(saved)
        })
    }

    fn say_not_read(&self, id: &MeetingId, why: &str) -> Result<(), Error> {
        self.write(|tx| {
            let said = tx.execute(
                "UPDATE meeting SET not_read = ?2 WHERE id = ?1 AND sound = ?3",
                params![id.0, why, sound_text(Sound::Kept)],
            )?;
            if said == 1 {
                forget_try(tx, id)?;
            }
            Ok(())
        })
    }

    fn save_cleaned(&self, run: &Run, words: &[(TurnId, String)]) -> Result<Saved, Error> {
        self.write(|tx| {
            let saved = may_save(tx, run)?;
            if saved != Saved::Yes {
                return Ok(saved);
            }
            for (turn, cleaned) in words {
                tx.execute(
                    "UPDATE meeting_turn SET cleaned = ?4
                     WHERE id = ?1 AND meeting = ?2 AND reading = ?3 AND erased = 0",
                    params![turn.0, run.meeting.0, run.reading, cleaned],
                )?;
            }
            raise(tx, &run.meeting)?;
            older_words(tx, &run.meeting, &[Step::Notes, Step::Facts])?;
            finished(tx, run, StepState::Done)?;
            Ok(saved)
        })
    }

    fn end_step(&self, run: &Run, state: StepState) -> Result<Saved, Error> {
        self.write(|tx| {
            let saved = may_save(tx, run)?;
            match (saved, state) {
                (Saved::Yes, StepState::Done | StepState::Empty) => finished(tx, run, state)?,
                (Saved::Yes, _) => set_state(tx, run, state)?,
                _ => {}
            }
            Ok(saved)
        })
    }

    fn turns(&self, id: &MeetingId) -> Result<Vec<Turn>, Error> {
        self.tasks
            .db()
            .prepare(&format!(
                "SELECT {TURN} FROM meeting_turn t JOIN {HERE} m ON m.id = t.meeting AND m.reading = t.reading
                 WHERE m.id = ?1 ORDER BY t.start_ms, t.position"
            ))
            .and_then(|mut found| found.query_map([&id.0], turn_in)?.collect())
            .map_err(failed)
    }

    fn correct(&self, turn: TurnId, words: Option<&str>) -> Result<bool, Error> {
        self.write(|tx| {
            let id: Option<String> = tx
                .query_row(
                    "UPDATE meeting_turn SET corrected = ?2
                     WHERE id = ?1 AND erased = 0
                       AND reading = (SELECT reading FROM meeting WHERE id = meeting_turn.meeting)
                     RETURNING meeting",
                    params![turn.0, words],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(id) = id.map(MeetingId) else {
                return Ok(false);
            };
            raise(tx, &id)?;
            // Not the cleaning: the user's words win over it.
            older_words(tx, &id, &[Step::Notes, Step::Facts])?;
            Ok(true)
        })
    }

    fn erase(&self, turns: &[TurnId]) -> Result<Vec<TaskId>, Error> {
        let accepted = self.write(|tx| {
            let mut blank: BTreeSet<i64> = BTreeSet::new();
            // Each meeting, and whether some words of it go now.
            let mut meetings: BTreeMap<String, bool> = BTreeMap::new();
            for turn in turns {
                let mut overlapping = tx.prepare(
                    "SELECT t.id, t.meeting, t.erased = 0 FROM meeting_turn n JOIN meeting_turn t
                       ON t.id = n.id
                       OR (t.meeting = n.meeting AND t.reading != n.reading AND t.side = n.side
                           AND t.start_ms < n.end_ms AND t.end_ms > n.start_ms)
                     WHERE n.id = ?1",
                )?;
                for found in overlapping
                    .query_map([turn.0], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, bool>(2)?)))?
                {
                    let (id, meeting, had_words) = found?;
                    blank.insert(id);
                    *meetings.entry(meeting).or_default() |= had_words;
                }
            }
            let mut accepted = BTreeSet::new();
            for id in &blank {
                let named = turns.contains(&TurnId(*id));
                tx.execute(
                    "UPDATE meeting_turn SET raw = '', cleaned = NULL, corrected = NULL,
                        erased = CASE WHEN ?2 OR erased != 2 THEN 1 ELSE 2 END
                     WHERE id = ?1",
                    params![id, named],
                )?;
                // The line of an accepted to-do stays with no words, so that asking twice gives
                // the same answer.
                let mut lines = tx.prepare(
                    "UPDATE meeting_item SET text = '', owner_said = NULL, recipient_said = NULL,
                        due_said = NULL, due_day = NULL
                     WHERE state = 'accepted' AND id IN (SELECT item FROM meeting_quote WHERE turn = ?1)
                     RETURNING task",
                )?;
                for task in lines.query_map([id], |r| r.get::<_, Option<TaskId>>(0))? {
                    accepted.extend(task?);
                }
                tx.execute(
                    "DELETE FROM meeting_item
                     WHERE state != 'accepted' AND id IN (SELECT item FROM meeting_quote WHERE turn = ?1)",
                    [id],
                )?;
                tx.execute(
                    "UPDATE meeting_quote SET words = NULL WHERE item IN
                        (SELECT item FROM meeting_quote WHERE turn = ?1)",
                    [id],
                )?;
            }
            for (id, had_words) in meetings {
                // Not when asked twice: notes made since then hold none of these words.
                let id = MeetingId(id);
                if had_words {
                    forget_in_notes(tx, &id)?;
                }
                raise(tx, &id)?;
                to_sweep(tx)?;
            }
            Ok(accepted)
        })?;
        sweep(&self.tasks.db())?;
        Ok(accepted.into_iter().collect())
    }

    fn guests(&self, id: &MeetingId) -> Result<Vec<Guest>, Error> {
        self.tasks
            .db()
            .prepare(
                "SELECT id, name FROM meeting_person
                 WHERE meeting = ?1 AND is_user = 0 AND name IS NOT NULL ORDER BY id",
            )
            .and_then(|mut found| {
                found
                    .query_map([&id.0], |r| {
                        Ok(Guest {
                            id: PersonId(r.get(0)?),
                            name: r.get(1)?,
                        })
                    })?
                    .collect()
            })
            .map_err(failed)
    }

    fn save_notes(&self, run: &Run, notes: &Notes) -> Result<Saved, Error> {
        let turns = self.turns(&run.meeting)?;
        self.write(|tx| {
            let saved = may_save(tx, run)?;
            if saved != Saved::Yes {
                return Ok(saved);
            }
            let id = &run.meeting.0;
            // The words of a turn that is not shown now, or is forgotten, do not come back.
            let (lines, lost): (Vec<Line>, Vec<Line>) =
                notes.lines.iter().cloned().partition(|line| {
                    let shown = |q: &Quote| turns.iter().any(|t| t.id == q.turn && !t.erased);
                    line.quotes.iter().all(shown)
                });
            let left_out = notes.dropped + lost.len();
            if no_better(tx, id, left_out, notes.unmended)? {
                // Who made those, not who tried now.
                if let Some((service, model)) = &run.before {
                    tx.execute(
                        "UPDATE meeting_step SET service = ?2, model = ?3
                         WHERE meeting = ?1 AND step = 'notes'",
                        params![id, service, model],
                    )?;
                }
                set_state(tx, run, StepState::Unmended)?;
                return Ok(Saved::Kept);
            }
            tx.execute(
                "DELETE FROM meeting_item
                 WHERE meeting = ?1 AND state = 'proposed' AND owner_by IS NULL",
                [id],
            )?;
            let answered: Vec<_> = items_in(tx, "i.meeting = ?1", id)?
                .iter()
                .map(Item::answered)
                .collect();
            let mut add = tx.prepare(
                "INSERT INTO meeting_item (meeting, kind, text, language, owner, owner_said,
                                           due_said, due_day, notes_run)
                 SELECT ?1, ?2, ?3, coalesce(r.language, m.language), ?4, ?5, ?6, ?7, ?8
                 FROM meeting m LEFT JOIN meeting_reading r
                      ON r.meeting = m.id AND r.number = m.reading
                 WHERE m.id = ?1",
            )?;
            let mut quote = tx.prepare(
                "INSERT INTO meeting_quote (item, turn, words, words_from) VALUES (?1, ?2, ?3, ?4)",
            )?;
            let nothing = lines.is_empty() && left_out == 0;
            for line in not_answered(lines, &turns, &answered) {
                let (owner, owner_said) = match line.owner {
                    Owner::Me => (Some(user_of(tx, id)?), None),
                    Owner::Guest(guest) => (Some(guest.0), None),
                    Owner::Said(name) => (None, Some(name)),
                    Owner::Unknown => (None, None),
                };
                add.execute(params![
                    id,
                    kind_text(line.kind),
                    line.text,
                    owner,
                    owner_said,
                    line.due_said,
                    line.due.map(date_text),
                    run.number,
                ])?;
                let item = tx.last_insert_rowid();
                for q in line.quotes {
                    quote.execute(params![item, q.turn.0, q.words, from_text(q.from)])?;
                }
            }
            if let Some(title) = &notes.title {
                tx.execute(
                    "UPDATE meeting SET title = ?2, title_by = 'notes'
                     WHERE id = ?1 AND (title IS NULL OR title_by = 'notes')",
                    params![id, title],
                )?;
            }
            tx.execute(
                "UPDATE meeting_step SET left_out = ?2 WHERE meeting = ?1 AND step = 'notes'",
                params![id, left_out as i64],
            )?;
            older_words(tx, &run.meeting, &[Step::Facts])?;
            let state = if nothing {
                StepState::Empty
            } else if notes.unmended {
                StepState::Unmended
            } else {
                StepState::Done
            };
            finished(tx, run, state)?;
            Ok(saved)
        })
    }

    fn items(&self, id: &MeetingId) -> Result<Vec<Item>, Error> {
        items_in(&self.tasks.db(), "i.meeting = ?1 ORDER BY i.id", &id.0).map_err(failed)
    }

    fn waiting_items(&self) -> Result<Vec<Item>, Error> {
        items_in(
            &self.tasks.db(),
            "i.state = ?1 AND i.kind = 'open' AND p.is_user = 1
             ORDER BY m.started_ms DESC, m.id, i.id",
            item_state_text(ItemState::Proposed),
        )
        .map_err(failed)
    }

    fn accept(&self, item: ItemId, task: &NewTask) -> Result<Option<TaskId>, Error> {
        let mut db = self.tasks.db();
        let tx = db.transaction().map_err(failed)?;
        let task = insert(&tx, task).map_err(failed)?;
        let waited = tx
            .execute(
                "UPDATE meeting_item SET state = 'accepted', task = ?2
                 WHERE id = ?1 AND state = 'proposed' AND kind = 'open'
                   AND owner IN (SELECT id FROM meeting_person WHERE is_user = 1)",
                params![item.0, task],
            )
            .map_err(failed)?;
        if waited == 0 {
            return Ok(None); // The to-do goes with the transaction.
        }
        tx.commit().map_err(failed)?;
        Ok(Some(task))
    }

    fn remove_item(&self, item: ItemId) -> Result<bool, Error> {
        self.answer(item, ItemState::Proposed, ItemState::Removed)
    }

    fn put_back(&self, item: ItemId) -> Result<bool, Error> {
        self.answer(item, ItemState::Removed, ItemState::Proposed)
    }

    fn make_mine(&self, item: ItemId) -> Result<bool, Error> {
        self.write(|tx| {
            let meeting: Option<String> = tx
                .query_row(
                    "SELECT meeting FROM meeting_item
                     WHERE id = ?1 AND state = 'proposed' AND kind = 'open'",
                    [item.0],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(meeting) = meeting else {
                return Ok(false);
            };
            let user = user_of(tx, &meeting)?;
            tx.execute(
                "UPDATE meeting_item SET owner = ?2, owner_said = NULL, owner_by = 'user'
                 WHERE id = ?1",
                params![item.0, user],
            )?;
            Ok(true)
        })
    }

    fn with_sound(&self) -> Result<Vec<MeetingId>, Error> {
        self.tasks
            .db()
            .prepare(&format!(
                "SELECT id FROM {HERE} WHERE sound = ?1 ORDER BY started_ms, id"
            ))
            .and_then(|mut found| {
                found
                    .query_map([sound_text(Sound::Kept)], |r| r.get(0).map(MeetingId))?
                    .collect()
            })
            .map_err(failed)
    }

    fn remove_sound(&self, id: &MeetingId) -> Result<bool, Error> {
        // Asked in the same statement, so that a reading cannot begin in between.
        let may_go = self.write(|tx| {
            let changed = tx.execute(
                "UPDATE meeting SET sound = ?2 WHERE id = ?1 AND ended_ms IS NOT NULL
                   AND NOT EXISTS (SELECT 1 FROM meeting_step
                                   WHERE meeting = ?1 AND step = ?3 AND state = 'running')",
                params![id.0, sound_text(Sound::Gone), step_text(Step::Read)],
            )?;
            if changed == 1 {
                // It says what there is in the sound.
                forget_try(tx, id)?;
                // Nobody can read it now, so nothing may wait for that, and the page can say why.
                tx.execute(
                    "UPDATE meeting SET not_read = 'its sound was deleted before it was read'
                     WHERE id = ?1 AND EXISTS (SELECT 1 FROM meeting_step
                                               WHERE meeting = ?1 AND step = ?2
                                                 AND state IN ('waiting', 'cut_off'))",
                    params![id.0, step_text(Step::Read)],
                )?;
                tx.execute(
                    "UPDATE meeting_step SET state = 'failed'
                     WHERE meeting = ?1 AND state IN ('waiting', 'cut_off')
                       AND (step = ?2 OR (SELECT reading FROM meeting WHERE id = ?1) IS NULL)",
                    params![id.0, step_text(Step::Read)],
                )?;
            }
            Ok(changed == 1)
        })?;
        if may_go {
            self.delete_sound(&id.0)?;
        }
        Ok(may_go)
    }

    fn finish_deletions(&self) -> Result<Vec<MeetingId>, Error> {
        let folders = match std::fs::read_dir(&self.sound) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            folders => folders.map_err(failed)?,
        };
        let mut went = vec![];
        for folder in folders {
            // One that cannot be listed now is there at the next look.
            let Ok(folder) = folder else { continue };
            let name = folder.file_name();
            let Some(id) = name.to_str() else { continue };
            match self.delete_sound(id) {
                Ok(true) => went.push(MeetingId(id.to_owned())),
                Ok(false) => {}
                Err(e) => tracing::warn!("the sound of a meeting is still there: {:?}", e.kind),
            }
        }
        Ok(went)
    }

    fn delete(&self, id: &MeetingId, now_ms: i64) -> Result<(), Error> {
        // First the wish, alone: whatever fails after it, the meeting is not `HERE` any more, and
        // the next launch goes on with it.
        self.write(|tx| {
            tx.execute(
                "INSERT OR IGNORE INTO meeting_gone (id, deleted_ms)
                 SELECT id, ?2 FROM meeting WHERE id = ?1",
                params![id.0, now_ms],
            )?;
            Ok(())
        })?;
        let row = self.delete_row(&id.0);
        // None waits for another: a folder that stays must not keep the words, nor a busy file the
        // sound.
        let sound = self.delete_sound(&id.0);
        row.and(sweep(&self.tasks.db())).and(sound.map(|_| ()))
    }
}

#[cfg(test)]
mod tests;
