//! [`MeetingStore`] on the to-dos' database (specs/1293-meetings, section 5), so that accepting a
//! line of the notes and adding its to-do are one transaction. The sound is beside it, in a folder
//! for each meeting. Portable code: the app passes the paths.
//!
//! Forgotten words leave the file too. `secure_delete` overwrites what a change frees, but SQLite
//! keeps old copies of rows it has moved within the file, so after every deletion the file is
//! written anew and its journal emptied ([`sweep`]).

use std::collections::BTreeSet;
use std::fmt::Display;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use hyperme_core::meeting_store::{
    Meeting, MeetingCleanup, MeetingId, MeetingStore, NewMeeting, NewTurn, Run, Saved, Service,
    Sound, StartedBy, Step, StepLine, StepState, Turn, TurnId, TurnSide,
};
use hyperme_core::tasks::TaskId;
use hyperme_core::traits::{Error, ErrorKind};
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::task_store::SqliteTaskStore;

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
words!(step_text, step_in, Step,
    Step::Read => "read", Step::Clean => "clean", Step::Notes => "notes", Step::Facts => "facts");
words!(state_text, state_in, StepState,
    StepState::Waiting => "waiting", StepState::Running => "running", StepState::Done => "done",
    StepState::Empty => "empty", StepState::Failed => "failed", StepState::CutOff => "cut_off");

/// The meeting's words changed: what is running may not save.
fn raise(tx: &Transaction<'_>, id: &MeetingId) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE meeting SET revision = revision + 1 WHERE id = ?1",
        [&id.0],
    )?;
    Ok(())
}

/// Marks these steps as made from words that have changed.
fn older_words(tx: &Transaction<'_>, id: &MeetingId, steps: &[Step]) -> rusqlite::Result<()> {
    for step in steps {
        tx.execute(
            "UPDATE meeting_step SET from_older_words = 1 WHERE meeting = ?1 AND step = ?2",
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
            "SELECT m.revision FROM meeting m JOIN meeting_step s ON s.meeting = m.id
             WHERE m.id = ?1 AND s.step = ?2 AND s.run = ?3 AND s.state = 'running'",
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

fn set_state(tx: &Transaction<'_>, run: &Run, state: StepState) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE meeting_step SET state = ?3 WHERE meeting = ?1 AND step = ?2",
        params![run.meeting.0, step_text(run.step), state_text(state)],
    )?;
    Ok(())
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
            if let Err(e) = sweep(&db) {
                tracing::warn!("{e}");
            }
        }
        if let Err(e) = store.finish_deletions() {
            tracing::warn!("{e}");
        }
        Ok(store)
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

    /// Deletes the folder of a meeting whose sound should be gone. Any other is left alone.
    fn delete_sound(&self, id: &str) -> Result<(), Error> {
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
            return Ok(());
        }
        match std::fs::remove_dir_all(self.sound.join(id)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(failed(e)),
            _ => Ok(()),
        }
    }

    /// Tries every folder, also after one that fails.
    fn finish_deletions(&self) -> Result<(), Error> {
        let mut done = Ok(());
        let folders = match std::fs::read_dir(&self.sound) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            folders => folders.map_err(failed)?,
        };
        for folder in folders {
            if let Some(id) = folder.map_err(failed)?.file_name().to_str() {
                done = self.delete_sound(id).and(done);
            }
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

    fn end(&self, id: &MeetingId, ended_ms: i64) -> Result<(), Error> {
        self.write(|tx| {
            tx.execute(
                "UPDATE meeting SET ended_ms = ?2 WHERE id = ?1 AND ended_ms IS NULL",
                params![id.0, ended_ms],
            )?;
            Ok(())
        })
    }

    fn meeting(&self, id: &MeetingId) -> Result<Option<Meeting>, Error> {
        self.tasks
            .db()
            .query_row(
                "SELECT started_ms, utc_offset_min, started_by, language, cleanup, ended_ms,
                        sound, reading, named_provider, named_endpoint
                 FROM meeting WHERE id = ?1",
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
                    })
                },
            )
            .optional()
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
            let begun = tx.execute(
                "INSERT INTO meeting_step (meeting, step, state, service, model, at_ms, reading,
                                           run, by_itself)
                 SELECT id, ?2, 'running', ?3, ?4, ?5, reading, 1, ?6 FROM meeting
                 WHERE id = ?1 AND ended_ms IS NOT NULL
                   AND (NOT ?6 OR EXISTS (SELECT 1 FROM meeting_step
                                          WHERE meeting = ?1 AND step = ?2 AND by_itself))
                 ON CONFLICT DO UPDATE SET state = 'running', service = ?3, model = ?4, at_ms = ?5,
                     reading = excluded.reading, run = run + 1, by_itself = ?6",
                params![id.0, step_text(step), service, model, now_ms, by_itself],
            )?;
            if begun == 0 {
                return Ok(None);
            }
            if step == Step::Notes && !by_itself {
                turn_off(tx, id, Step::Clean)?;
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
                "SELECT step, state, service, model, from_older_words, by_itself
                 FROM meeting_step WHERE meeting = ?1",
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
                            by_itself: r.get(5)?,
                        })
                    })?
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
            .map_err(failed)?;
        lines.sort_by_key(|line| line.step as u8);
        Ok(lines)
    }

    fn save_reading(&self, run: &Run, language: &str, turns: &[NewTurn]) -> Result<Saved, Error> {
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
            .prepare(
                "SELECT t.id, t.side, t.start_ms, t.end_ms, t.raw, t.cleaned, t.corrected, t.erased
                 FROM meeting_turn t JOIN meeting m ON m.id = t.meeting AND m.reading = t.reading
                 WHERE m.id = ?1 ORDER BY t.start_ms, t.position",
            )
            .and_then(|mut found| {
                found
                    .query_map([&id.0], |r| {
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
                    })?
                    .collect()
            })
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
            let mut meetings: BTreeSet<String> = BTreeSet::new();
            for turn in turns {
                let mut overlapping = tx.prepare(
                    "SELECT t.id, t.meeting FROM meeting_turn n JOIN meeting_turn t
                       ON t.id = n.id
                       OR (t.meeting = n.meeting AND t.reading != n.reading AND t.side = n.side
                           AND t.start_ms < n.end_ms AND t.end_ms > n.start_ms)
                     WHERE n.id = ?1",
                )?;
                for found in overlapping.query_map([turn.0], |r| Ok((r.get(0)?, r.get(1)?)))? {
                    let (id, meeting) = found?;
                    blank.insert(id);
                    meetings.insert(meeting);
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
            for id in meetings {
                raise(tx, &MeetingId(id))?;
                to_sweep(tx)?;
            }
            Ok(accepted)
        })?;
        sweep(&self.tasks.db())?;
        Ok(accepted.into_iter().collect())
    }

    fn remove_sound(&self, id: &MeetingId) -> Result<(), Error> {
        self.write(|tx| {
            tx.execute(
                "UPDATE meeting SET sound = ?2 WHERE id = ?1",
                params![id.0, sound_text(Sound::Gone)],
            )?;
            Ok(())
        })?;
        self.delete_sound(&id.0)
    }

    fn delete(&self, id: &MeetingId, now_ms: i64) -> Result<(), Error> {
        self.write(|tx| {
            if tx.execute("DELETE FROM meeting WHERE id = ?1", [&id.0])? == 1 {
                tx.execute(
                    "INSERT INTO meeting_gone (id, deleted_ms) VALUES (?1, ?2)",
                    params![id.0, now_ms],
                )?;
                to_sweep(tx)?;
            }
            Ok(())
        })?;
        // Neither waits for the other: a folder that stays must not keep the words, nor a busy
        // file the sound.
        let sound = self.delete_sound(&id.0);
        sweep(&self.tasks.db()).and(sound)
    }
}

#[cfg(test)]
mod tests;
