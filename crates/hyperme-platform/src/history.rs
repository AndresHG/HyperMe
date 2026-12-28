//! The dictation history on disk (design.md, "History"; R-18, R-28, R-31): one WAV file per
//! dictation, written while it is captured, and a SQLite index. Portable code: the app passes
//! the folder (`~/Library/Application Support/HyperMe/history/` on macOS).
//!
//! WAV (24 kHz mono PCM16, about 2.8 MB a minute) needs no codec and is still readable after a
//! crash; 1 GB holds about six hours of dictation.
//!
//! Cleanup runs at open and after each dictation:
//! - history on: items past the retention period go, then the oldest items until the total is
//!   under the size limit, done items before failed ones;
//! - history off: a successful dictation is deleted at once, and a failed one after 24 hours.
//!
//! Chat's threads live here too ([`chats`]), under their own retention but inside the same size
//! limit (spec 271, R-19, R-19a).

mod chats;
mod commands;
mod holding;
mod usage;

pub use chats::{ChatSettings, MAIL_KEPT_MS, MailRef, Thread, ThreadId, Turn, TurnId, TurnState};
pub use commands::{CommandGroup, CommandOutcome, CommandRow, NewCommand, UndoEnd, UndoTake};
pub use hyperme_core::usage::UsageDay;
pub use usage::DictationUsage;

use std::collections::HashMap;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use hyperme_core::config::{self, Retention};
use hyperme_core::traits::{DictationId, EditRecord, Error, ErrorKind, History};
use rusqlite::{Connection, OptionalExtension, params};

use crate::deleted_words::EmptiesLog;

const SAMPLE_RATE: u32 = 24_000;
const HEADER_BYTES: u64 = 44;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// With history off, a failed dictation's audio waits this long for a retry (R-31).
const FAILED_KEPT_MS: i64 = DAY_MS;
/// A clean-up leaves a dictation cancelled this short a time ago: Undo is offered or runs (#1486).
const CANCELLED_KEPT_MS: i64 = 60 * 1000;

/// What the history keeps, from the config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistorySettings {
    pub enabled: bool,
    pub retention: Retention,
    pub size_limit_bytes: u64,
}

impl HistorySettings {
    pub fn from_config(history: &config::History) -> Self {
        HistorySettings {
            enabled: history.enabled,
            retention: history.retention_days,
            size_limit_bytes: history.size_limit_mb * 1024 * 1024,
        }
    }
}

/// One dictation in the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: DictationId,
    pub started_ms: i64,
    pub app: Option<String>,
    pub language: Option<String>,
    pub text: Option<String>,
    /// `recording`, `done` or `failed`.
    pub state: String,
    pub audio_bytes: u64,
    /// The audio file is still on disk and holds more than a header, so the item can be
    /// retried (#98 R-16).
    pub has_audio: bool,
    /// Why a failed dictation failed (#98 R-11).
    pub message: Option<String>,
    /// What speech heard, before the dictionary and cleanup (spec 267, R-1); `None` for
    /// dictations made before it was kept.
    pub heard: Option<String>,
    /// A voice edit's instruction and the selection before it (spec 151, R-28); `None` for a
    /// dictation. `text` holds the edited text.
    pub edit: Option<EditParts>,
}

/// What a voice edit keeps besides its result (spec 151, R-28).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditParts {
    pub instruction: String,
    pub original: String,
}

/// The texts a benchmark sample needs (spec 267, R-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchmarkTexts {
    pub transcript: Option<String>,
    pub first_text: Option<String>,
}

/// The two numbers on the Home page (#98 R-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stats {
    /// Words of the dictations done since Monday 00:00 local time.
    pub words_this_week: u64,
    /// Seconds those words would take to type at [`TYPING_WPM`], less the time spent speaking
    /// them; never below zero.
    pub seconds_saved: i64,
}

/// The typing speed time saved is counted against (#98 R-7), shared with Insights (spec 235,
/// R-10).
pub use hyperme_core::usage::TYPING_WPM;

/// The columns [`item_from_row`] reads, in order.
const ITEM_COLUMNS: &str = "id, started_ms, app, language, text, state, audio_bytes, message, \
     transcript, kind, instruction, original";

/// An item from a row of [`ITEM_COLUMNS`], before its audio is checked.
fn item_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Item> {
    Ok(Item {
        id: r.get(0)?,
        started_ms: r.get(1)?,
        app: r.get(2)?,
        language: r.get(3)?,
        text: r.get(4)?,
        state: r.get(5)?,
        audio_bytes: r.get::<_, i64>(6)? as u64,
        has_audio: false,
        message: r.get(7)?,
        heard: r.get(8)?,
        edit: match r.get::<_, Option<String>>(9)?.as_deref() {
            Some("edit") => Some(EditParts {
                instruction: r.get::<_, Option<String>>(10)?.unwrap_or_default(),
                original: r.get::<_, Option<String>>(11)?.unwrap_or_default(),
            }),
            _ => None,
        },
    })
}

/// Lower case without accents, for search (#98 R-12): "Canción" and "CANCION" both fold to
/// "cancion". A small map of the Latin letters Spanish and English text meets; other letters
/// are only lower-cased.
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' | 'ē' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' => 'u',
            'ý' | 'ÿ' => 'y',
            c => c,
        })
        .collect()
}

/// An item the size limit may remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Oldest {
    Dictation(DictationId),
    Thread(ThreadId),
}

/// The history store.
pub struct SqliteHistory {
    dir: PathBuf,
    db: Connection,
    settings: HistorySettings,
    chat: ChatSettings,
    /// The thread whose answer card is open, which Keep chats off still keeps until it closes.
    open_thread: Option<ThreadId>,
    /// Open audio files of dictations still recording.
    writers: HashMap<DictationId, File>,
    now: Box<dyn Fn() -> i64 + Send>,
    /// The zone Insights' days start in (spec 235, R-1).
    zone: Box<dyn hyperme_core::schedule::Zone + Send>,
    /// Keep usage stats (spec 235, R-4).
    keep_usage: bool,
    /// With history off, the commands' undo records (task titles, notes, values before), held
    /// in memory only until midnight or until the app quits (spec 27 AC-13, review of PR 358):
    /// command id → (record, Undo offered until, Unix ms).
    held_undo: HashMap<i64, (String, i64)>,
    /// Without it, if its thread did not start, the next start empties the log.
    log: Option<EmptiesLog>,
}

impl fmt::Debug for SqliteHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqliteHistory")
            .field("dir", &self.dir)
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

/// Spec 267, R-1: the speech transcript and the first text, added to an index made before
/// them. Old rows stay `NULL`.
fn add_benchmark_columns(db: &Connection) -> Result<(), Error> {
    let has = |column: &str| {
        db.query_row(
            "SELECT COUNT(*) FROM pragma_table_info('dictations') WHERE name = ?1",
            params![column],
            |r| r.get::<_, i64>(0),
        )
        .map(|n| n > 0)
        .map_err(|e| error(format!("reading the index: {e}")))
    };
    // Spec 151, R-28: a voice edit's kind, instruction and original selection.
    for column in [
        "transcript",
        "first_text",
        "kind",
        "instruction",
        "original",
    ] {
        if !has(column)? {
            db.execute_batch(&format!("ALTER TABLE dictations ADD COLUMN {column} TEXT;"))
                .map_err(|e| error(format!("updating the index: {e}")))?;
        }
    }
    Ok(())
}

fn error(what: impl fmt::Display) -> Error {
    Error {
        kind: ErrorKind::Device,
        message: format!("history: {what}"),
    }
}

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// How long a sound file of this many bytes is.
pub(crate) fn sound_ms(bytes: u64) -> u64 {
    bytes.saturating_sub(HEADER_BYTES) * 1000 / (u64::from(SAMPLE_RATE) * 2)
}

/// A WAV header for `data_bytes` of 24 kHz mono PCM16.
pub(crate) fn wav_header(data_bytes: u32) -> [u8; HEADER_BYTES as usize] {
    let mut h = [0u8; HEADER_BYTES as usize];
    h[0..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36 + data_bytes).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes()); // PCM
    h[22..24].copy_from_slice(&1u16.to_le_bytes()); // mono
    h[24..28].copy_from_slice(&SAMPLE_RATE.to_le_bytes());
    h[28..32].copy_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    h
}

impl SqliteHistory {
    /// Opens or creates the history in `dir`. Its first cleanup applies `chat`'s days before the
    /// size limit, so an expired thread goes before an older dictation would (issue 1185).
    pub fn open(dir: &Path, settings: HistorySettings, chat: ChatSettings) -> Result<Self, Error> {
        Self::open_with_clock(dir, settings, chat, system_now_ms)
    }

    /// As [`open`](Self::open), with a clock in milliseconds since the Unix epoch, for tests.
    pub fn open_with_clock(
        dir: &Path,
        settings: HistorySettings,
        chat: ChatSettings,
        now: impl Fn() -> i64 + Send + 'static,
    ) -> Result<Self, Error> {
        std::fs::create_dir_all(dir.join("audio"))
            .map_err(|e| error(format!("creating {}: {e}", dir.display())))?;
        let db = Connection::open(dir.join("history.sqlite3"))
            .map_err(|e| error(format!("opening the index: {e}")))?;
        // A deleted or cleared row is overwritten, not left in free pages: words removed by
        // retention, Clear history or an expired undo record do not linger in the file (review
        // of PR 358). The cost is a page write per deleted page; the audio is in files. The traces
        // give the file a write-ahead log, which has them until it is emptied (`words_went`).
        db.pragma_update(None, "secure_delete", "ON")
            .map_err(|e| error(format!("opening the index: {e}")))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS dictations (
                id INTEGER PRIMARY KEY,
                started_ms INTEGER NOT NULL,
                finished_ms INTEGER,
                app TEXT,
                language TEXT,
                text TEXT,
                state TEXT NOT NULL CHECK (state IN ('recording', 'done', 'failed')),
                message TEXT,
                audio_bytes INTEGER NOT NULL DEFAULT 0
            );",
        )
        .map_err(|e| error(format!("creating the index: {e}")))?;
        db.execute_batch(
            "CREATE INDEX IF NOT EXISTS dictations_started ON dictations (started_ms, id);",
        )
        .map_err(|e| error(format!("creating the index: {e}")))?;
        add_benchmark_columns(&db)?;
        chats::create(&db)?;
        commands::create(&db)?;
        usage::create(&db)?;
        let mut store = SqliteHistory {
            dir: dir.to_owned(),
            db,
            settings,
            chat,
            open_thread: None,
            writers: HashMap::new(),
            now: Box::new(now),
            zone: Box::new(usage::Utc),
            keep_usage: true,
            held_undo: HashMap::new(),
            log: EmptiesLog::of(dir.join("history.sqlite3"))
                .inspect_err(|e| tracing::warn!("deleted words may stay in the log: {e}"))
                .ok(),
        };
        // What an earlier run left there.
        store.words_went();
        store.recover()?;
        if !store.settings.enabled {
            // No Undo outlives a quit (#1486), so a cancelled dictation left by one goes now.
            for id in store.ids(
                "SELECT id FROM dictations
                 WHERE state = 'failed' AND kind = 'cancelled' AND id > ?1",
                0,
            )? {
                store.delete(id)?;
            }
        }
        store.cleanup()?;
        Ok(store)
    }

    fn audio_path(&self, id: DictationId) -> PathBuf {
        self.dir.join("audio").join(format!("{id}.wav"))
    }

    fn sql<T>(result: rusqlite::Result<T>) -> Result<T, Error> {
        result.map_err(|e| error(format!("index: {e}")))
    }

    /// Runs a statement that takes words away, and then has them leave the write-ahead log too.
    fn take_away(&self, sql: &str, params: impl rusqlite::Params) -> Result<(), Error> {
        if Self::sql(self.db.execute(sql, params))? > 0 {
            self.words_went();
        }
        Ok(())
    }

    fn words_went(&self) {
        if let Some(log) = &self.log {
            log.soon();
        }
    }

    /// A dictation still `recording` from an earlier run was cut off by a crash or a quit: its
    /// audio is on disk, so it becomes a failed dictation that can be retried (R-31).
    fn recover(&mut self) -> Result<(), Error> {
        let ids: Vec<DictationId> = {
            let mut query = Self::sql(
                self.db
                    .prepare("SELECT id FROM dictations WHERE state = 'recording'"),
            )?;
            let rows = Self::sql(query.query_map([], |row| row.get(0)))?;
            Self::sql(rows.collect())?
        };
        for id in ids {
            self.finalize(id)?;
            let now = (self.now)();
            Self::sql(self.db.execute(
                "UPDATE dictations SET state = 'failed', finished_ms = ?2,
                 message = 'HyperMe stopped while recording' WHERE id = ?1",
                params![id, now],
            ))?;
        }
        Ok(())
    }

    /// Closes the audio file, writes the WAV sizes and records the file's size.
    fn finalize(&mut self, id: DictationId) -> Result<(), Error> {
        self.writers.remove(&id);
        let path = self.audio_path(id);
        let Ok(mut file) = OpenOptions::new().read(true).write(true).open(&path) else {
            return Ok(());
        };
        let len = file.metadata().map_err(error)?.len();
        let data = u32::try_from(len.saturating_sub(HEADER_BYTES)).unwrap_or(u32::MAX);
        file.seek(SeekFrom::Start(0)).map_err(error)?;
        file.write_all(&wav_header(data)).map_err(error)?;
        Self::sql(self.db.execute(
            "UPDATE dictations SET audio_bytes = ?2 WHERE id = ?1",
            params![id, len as i64],
        ))?;
        Ok(())
    }

    fn remove_audio_file(&self, path: PathBuf) -> Result<(), Error> {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(error(format!("deleting audio: {e}"))),
        }
    }

    fn delete(&mut self, id: DictationId) -> Result<(), Error> {
        self.writers.remove(&id);
        self.remove_audio_file(self.audio_path(id))?;
        self.take_away("DELETE FROM dictations WHERE id = ?1", params![id])
    }

    fn ids(&self, sql: &str, value: i64) -> Result<Vec<DictationId>, Error> {
        let mut query = Self::sql(self.db.prepare(sql))?;
        let rows = Self::sql(query.query_map(params![value], |row| row.get(0)))?;
        Self::sql(rows.collect())
    }

    /// Applies the retention period, the size limit and, with history off, the 24 hours for
    /// failed audio; Chat's threads follow their own days (spec 271, R-19).
    pub fn cleanup(&mut self) -> Result<(), Error> {
        let now = (self.now)();
        self.cleanup_chats(now)?;
        self.cleanup_commands(now)?;
        if !self.settings.enabled {
            let expired = self.ids(
                "SELECT id FROM dictations WHERE state = 'done'
                 OR (state = 'failed' AND kind IS NOT 'cancelled' AND finished_ms < ?1)",
                now - FAILED_KEPT_MS,
            )?;
            let cancelled = self.ids(
                "SELECT id FROM dictations
                 WHERE state = 'failed' AND kind = 'cancelled' AND finished_ms < ?1",
                now - CANCELLED_KEPT_MS,
            )?;
            for id in expired.into_iter().chain(cancelled) {
                self.delete(id)?;
            }
            return Ok(());
        }
        if let Retention::Days(days) = self.settings.retention {
            let cutoff = now - i64::from(days) * DAY_MS;
            for id in self.ids(
                "SELECT id FROM dictations WHERE state != 'recording' AND started_ms < ?1",
                cutoff,
            )? {
                self.delete(id)?;
            }
        }
        // Cancelled dictations first (#1486 AC-11), failed ones last, and in between the rest,
        // dictations and threads alike (spec 271, R-19a); each oldest first.
        let mut order: Vec<(i64, i64, Oldest)> = {
            let mut query = Self::sql(self.db.prepare(
                "SELECT CASE WHEN state != 'failed' THEN 1 WHEN kind = 'cancelled' THEN 0 ELSE 2 END,
                 started_ms, id FROM dictations WHERE state != 'recording'",
            ))?;
            let rows = Self::sql(query.query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, Oldest::Dictation(r.get(2)?)))
            }))?;
            Self::sql(rows.collect())?
        };
        order.extend(
            self.threads_by_age()?
                .into_iter()
                .map(|(ms, id)| (1, ms, Oldest::Thread(id))),
        );
        order.sort_by_key(|(rank, ms, item)| (*rank, *ms, *item));
        // One that can still be undone is left, and nothing else is deleted to make room for it.
        let (undoable, undoable_bytes): (Vec<DictationId>, i64) = {
            let mut query = Self::sql(self.db.prepare(
                "SELECT id, audio_bytes FROM dictations
                 WHERE state = 'failed' AND kind = 'cancelled' AND finished_ms >= ?1",
            ))?;
            let rows = Self::sql(query.query_map(params![now - CANCELLED_KEPT_MS], |r| {
                Ok((r.get::<_, DictationId>(0)?, r.get::<_, i64>(1)?))
            }))?;
            let rows: Vec<(DictationId, i64)> = Self::sql(rows.collect())?;
            let bytes = rows.iter().map(|(_, bytes)| bytes).sum();
            (rows.into_iter().map(|(id, _)| id).collect(), bytes)
        };
        for (_, _, item) in order {
            if self.total_bytes()? <= self.settings.size_limit_bytes + undoable_bytes as u64 {
                break;
            }
            if matches!(item, Oldest::Dictation(id) if undoable.contains(&id)) {
                continue;
            }
            match item {
                Oldest::Dictation(id) => self.delete(id)?,
                Oldest::Thread(id) => self.delete_thread(id)?,
            }
        }
        Ok(())
    }

    /// The audio bytes on disk, dictations and spoken questions.
    pub fn total_bytes(&self) -> Result<u64, Error> {
        let total: i64 = Self::sql(self.db.query_row(
            "SELECT COALESCE(SUM(audio_bytes), 0) FROM dictations",
            [],
            |r| r.get(0),
        ))?;
        Ok(total as u64 + self.chat_audio_bytes()?)
    }

    /// The text of the last successful dictation, for "Copy last dictation" and "Paste last
    /// dictation" (R-18). With history off there is none on disk.
    pub fn last_text(&self) -> Result<Option<String>, Error> {
        Self::sql(
            self.db
                .query_row(
                    "SELECT text FROM dictations WHERE state = 'done' ORDER BY started_ms DESC, id DESC LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional(),
        )
    }

    /// Every dictation, newest first.
    pub fn items(&self) -> Result<Vec<Item>, Error> {
        self.query_items(
            &format!("SELECT {ITEM_COLUMNS} FROM dictations ORDER BY started_ms DESC, id DESC"),
            [],
        )
    }

    fn query_items(&self, sql: &str, args: impl rusqlite::Params) -> Result<Vec<Item>, Error> {
        let mut query = Self::sql(self.db.prepare(sql))?;
        let rows = Self::sql(query.query_map(args, item_from_row))?;
        let items: Vec<Item> = Self::sql(rows.collect())?;
        Ok(items.into_iter().map(|i| self.with_audio(i)).collect())
    }

    /// Finished dictations older than `before` (start time, then id), newest first, that pass
    /// `keep`, up to `limit`. Keyset paging: a dictation added between two pages is newer than
    /// the cursor, so it never shifts a later page (#98 AC-7). Dictations still recording are
    /// left out.
    fn scan(
        &self,
        before: Option<(i64, DictationId)>,
        limit: usize,
        mut keep: impl FnMut(&Item) -> bool,
    ) -> Result<Vec<Item>, Error> {
        let (ms, id) = before.unwrap_or((i64::MAX, DictationId::MAX));
        let mut query = Self::sql(self.db.prepare(&format!(
            "SELECT {ITEM_COLUMNS} FROM dictations
             WHERE state != 'recording' AND (started_ms < ?1 OR (started_ms = ?1 AND id < ?2))
             ORDER BY started_ms DESC, id DESC"
        )))?;
        let mut rows = Self::sql(query.query(params![ms, id]))?;
        let mut items = Vec::new();
        while items.len() < limit {
            let Some(row) = Self::sql(rows.next())? else {
                break;
            };
            let item = Self::sql(item_from_row(row))?;
            if keep(&item) {
                items.push(self.with_audio(item));
            }
        }
        Ok(items)
    }

    /// A page of History: up to `limit` finished dictations older than `before`, the start
    /// time and id of the last item of the previous page (#98 R-10, AC-7).
    pub fn page(
        &self,
        before: Option<(i64, DictationId)>,
        limit: usize,
    ) -> Result<Vec<Item>, Error> {
        self.scan(before, limit, |_| true)
    }

    /// As [`page`](Self::page), only the dictations whose text holds every word of `query`,
    /// ignoring case and accents (#98 R-12, AC-8). In Rust over the texts: a 30-day history is
    /// a few thousand items, too few to need a full-text index.
    pub fn search(
        &self,
        query: &str,
        before: Option<(i64, DictationId)>,
        limit: usize,
    ) -> Result<Vec<Item>, Error> {
        let folded = fold(query);
        let words: Vec<&str> = folded.split_whitespace().collect();
        self.scan(before, limit, |item| {
            let text = fold(item.text.as_deref().unwrap_or_default());
            words.iter().all(|w| text.contains(w))
        })
    }

    /// Words this week and time saved (#98 R-7, AC-6). The week starts on Monday at 00:00 in
    /// the local time `utc_offset_minutes` east of UTC. Speaking time is the length of each
    /// dictation's audio.
    pub fn stats(&self, now_ms: i64, utc_offset_minutes: i32) -> Result<Stats, Error> {
        let offset_ms = i64::from(utc_offset_minutes) * 60_000;
        let local_day = (now_ms + offset_ms).div_euclid(DAY_MS);
        // Day 4 since the epoch, 5 January 1970, was a Monday.
        let since_monday = (local_day - 4).rem_euclid(7);
        let week_start = (local_day - since_monday) * DAY_MS - offset_ms;
        self.stats_since(week_start, now_ms)
    }

    /// Words and time saved of the dictations done from `start_ms` to `now_ms`, both in
    /// milliseconds since the epoch: the Home page's count over a window the caller sets
    /// (spec 235, R-10: Insights passes its week's start from the Mac's zone).
    pub fn stats_since(&self, week_start: i64, now_ms: i64) -> Result<Stats, Error> {
        let mut query = Self::sql(self.db.prepare(
            // Spec 151: a voice edit's words were not dictated, so they save no typing.
            "SELECT text, audio_bytes FROM dictations
             WHERE state = 'done' AND kind IS NOT 'edit' AND started_ms >= ?1 AND started_ms <= ?2",
        ))?;
        let mut rows = Self::sql(query.query(params![week_start, now_ms]))?;
        let mut words: u64 = 0;
        let mut audio_bytes: u64 = 0;
        while let Some(row) = Self::sql(rows.next())? {
            let text: Option<String> = Self::sql(row.get(0))?;
            words += text.map_or(0, |t| t.split_whitespace().count() as u64);
            let bytes = Self::sql(row.get::<_, i64>(1))? as u64;
            audio_bytes += bytes.saturating_sub(HEADER_BYTES);
        }
        let speaking_ms = audio_bytes * 1000 / (u64::from(SAMPLE_RATE) * 2);
        Ok(Stats {
            words_this_week: words,
            seconds_saved: hyperme_core::usage::seconds_saved(words, speaking_ms),
        })
    }

    fn audio_exists(&self, item: &Item) -> bool {
        item.audio_bytes > HEADER_BYTES && self.audio_path(item.id).exists()
    }

    fn with_audio(&self, mut item: Item) -> Item {
        item.has_audio = self.audio_exists(&item);
        item
    }

    /// One dictation by id (#98).
    pub fn item(&self, id: DictationId) -> Result<Option<Item>, Error> {
        let sql = format!("SELECT {ITEM_COLUMNS} FROM dictations WHERE id = ?1");
        Ok(self.query_items(&sql, params![id])?.pop())
    }

    /// What a benchmark needs of a dictation (spec 267, R-1): the speech transcript before the
    /// dictionary and the text first pasted, neither changed by Retry, Fix a word or Correct.
    /// `None` for an unknown id; the fields are `None` for dictations made before them.
    pub fn benchmark_texts(&self, id: DictationId) -> Result<Option<BenchmarkTexts>, Error> {
        Self::sql(
            self.db
                .query_row(
                    "SELECT transcript, first_text FROM dictations WHERE id = ?1",
                    params![id],
                    |r| {
                        Ok(BenchmarkTexts {
                            transcript: r.get(0)?,
                            first_text: r.get(1)?,
                        })
                    },
                )
                .optional(),
        )
    }

    /// Where a dictation's audio is, while it holds more than a header: for Play and Save
    /// audio in History. Never shown to the page (#98 R-24).
    pub fn audio_file(&self, id: DictationId) -> Option<PathBuf> {
        let path = self.audio_path(id);
        let bytes = std::fs::metadata(&path).ok()?.len();
        (bytes > HEADER_BYTES).then_some(path)
    }

    /// A dictation's audio file as it is on disk, for a sample (spec 267, R-9).
    pub fn audio_wav(&self, id: DictationId) -> Result<Vec<u8>, Error> {
        std::fs::read(self.audio_path(id))
            .map_err(|e| error(format!("no audio for dictation {id}: {e}")))
    }

    /// Deletes a dictation's text and audio (#98 R-18, AC-12).
    pub fn delete_item(&mut self, id: DictationId) -> Result<(), Error> {
        self.delete(id)
    }

    /// As [`page`](Self::page), only the failed dictations that still have their audio: all
    /// History lists while history is off (#98 R-19, AC-13; #1333).
    pub fn failed_with_audio(
        &self,
        before: Option<(i64, DictationId)>,
        limit: usize,
    ) -> Result<Vec<Item>, Error> {
        self.scan(before, limit, |item| {
            item.state == "failed" && self.audio_exists(item)
        })
    }
}

impl History for SqliteHistory {
    fn begin(&mut self, app: Option<&str>) -> Result<DictationId, Error> {
        let now = (self.now)();
        Self::sql(self.db.execute(
            "INSERT INTO dictations (started_ms, app, state) VALUES (?1, ?2, 'recording')",
            params![now, app],
        ))?;
        let id = self.db.last_insert_rowid();
        let mut file =
            File::create(self.audio_path(id)).map_err(|e| error(format!("creating audio: {e}")))?;
        file.write_all(&wav_header(0)).map_err(error)?;
        self.writers.insert(id, file);
        Ok(id)
    }

    fn append(&mut self, id: DictationId, pcm: &[i16]) -> Result<(), Error> {
        let file = self
            .writers
            .get_mut(&id)
            .ok_or_else(|| error("no dictation is recording"))?;
        let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        // Unbuffered: each frame reaches the OS at once, so a crash loses at most one frame.
        file.write_all(&bytes)
            .map_err(|e| error(format!("writing audio: {e}")))
    }

    fn done(
        &mut self,
        id: DictationId,
        text: &str,
        transcript: &str,
        language: Option<&str>,
    ) -> Result<(), Error> {
        if !self.settings.enabled {
            // R-28: with history off, a successful dictation leaves nothing behind.
            return self.delete(id);
        }
        self.finalize(id)?;
        let now = (self.now)();
        Self::sql(self.db.execute(
            // Spec 267, R-1: the first text and transcript are never overwritten, so a failed
            // dictation retried later keeps what its first success gave.
            "UPDATE dictations SET state = 'done', text = ?2, language = ?3, finished_ms = ?4,
             message = NULL, first_text = COALESCE(first_text, ?2),
             transcript = COALESCE(transcript, ?5) WHERE id = ?1",
            params![id, text, language, now, transcript],
        ))?;
        self.cleanup()
    }

    /// Spec 151, R-28: one row, with the edited text as its text. With history off, nothing
    /// is left behind, as for a dictation.
    fn edited(&mut self, id: DictationId, edit: &EditRecord<'_>) -> Result<(), Error> {
        self.done(id, edit.result, edit.transcript, edit.language)?;
        if !self.settings.enabled {
            return Ok(());
        }
        Self::sql(self.db.execute(
            "UPDATE dictations SET kind = 'edit', instruction = ?2, original = ?3 WHERE id = ?1",
            params![id, edit.instruction, edit.original],
        ))?;
        Ok(())
    }

    /// Spec 151, R-27, R-28: a failed edit's row, marked as an edit so Home offers no
    /// dictation steps on it.
    fn edit_failed(
        &mut self,
        id: DictationId,
        message: &str,
        edit: &EditRecord<'_>,
    ) -> Result<(), Error> {
        self.failed(id, message)?;
        Self::sql(self.db.execute(
            "UPDATE dictations SET kind = 'edit', instruction = ?2, original = ?3 WHERE id = ?1",
            params![id, edit.instruction, edit.original],
        ))?;
        Ok(())
    }

    fn failed(&mut self, id: DictationId, message: &str) -> Result<(), Error> {
        self.finalize(id)?;
        let now = (self.now)();
        Self::sql(self.db.execute(
            // An Undo that failed is a failed dictation, no longer a cancelled one (#1486).
            "UPDATE dictations SET state = 'failed', message = ?2, finished_ms = ?3,
             kind = NULLIF(kind, 'cancelled') WHERE id = ?1",
            params![id, message, now],
        ))?;
        self.cleanup()
    }

    /// No clean-up here: it deletes cancelled dictations first, and this one can still be undone.
    fn cancelled(&mut self, id: DictationId) -> Result<(), Error> {
        self.finalize(id)?;
        let now = (self.now)();
        Self::sql(self.db.execute(
            "UPDATE dictations SET state = 'failed', message = 'Cancelled', finished_ms = ?2,
             kind = 'cancelled' WHERE id = ?1",
            params![id, now],
        ))?;
        Ok(())
    }

    fn undo_over(&mut self, id: DictationId) -> Result<(), Error> {
        if self.settings.enabled {
            return Ok(());
        }
        self.delete(id)
    }

    fn discard(&mut self, id: DictationId) -> Result<(), Error> {
        self.delete(id)
    }

    fn audio(&self, id: DictationId) -> Result<Vec<i16>, Error> {
        let mut file = File::open(self.audio_path(id))
            .map_err(|e| error(format!("no audio for dictation {id}: {e}")))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(error)?;
        // The data runs to the end of the file, whatever the header says: a crash may have left
        // the sizes unwritten.
        let data = bytes.get(HEADER_BYTES as usize..).unwrap_or_default();
        Ok(data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| i16::from_le_bytes(*b))
            .collect())
    }

    fn app(&self, id: DictationId) -> Result<Option<String>, Error> {
        Self::sql(
            self.db
                .query_row(
                    "SELECT app FROM dictations WHERE id = ?1",
                    params![id],
                    |r| r.get::<_, Option<String>>(0),
                )
                .optional(),
        )?
        .ok_or_else(|| error(format!("no dictation {id}")))
    }

    /// #98 R-16: the audio stays. With history off, a successful retry leaves nothing behind,
    /// as `done` does (Phase 1 R-28). An unknown or still-recording id is an error.
    fn replace_text(
        &mut self,
        id: DictationId,
        text: &str,
        language: Option<&str>,
    ) -> Result<(), Error> {
        if !self.settings.enabled {
            return self.delete(id);
        }
        let now = (self.now)();
        let changed = Self::sql(self.db.execute(
            "UPDATE dictations SET state = 'done', text = ?2, language = ?3, finished_ms = ?4,
             message = NULL WHERE id = ?1 AND state != 'recording'",
            params![id, text, language, now],
        ))?;
        if changed == 0 {
            return Err(error(format!("no finished dictation {id}")));
        }
        Ok(())
    }
}
