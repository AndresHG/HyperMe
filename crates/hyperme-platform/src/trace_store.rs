//! The trace store (specs/182-trace-store, slice 2): every dictation's trace, numbers and names
//! only, in two tables of the history's SQLite file, written on a thread of its own so a
//! dictation never waits for the disk (R-7, R-11).
//!
//! Retention (R-9, R-9a): with history on, a trace goes with its history item, and after the
//! history's retention days; with history off, after 30 days. With Keep timing traces off,
//! nothing is written.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};

use hyperme_core::config::Retention;
use hyperme_core::diagnostics::{OutputMark, StageTime, TraceRow};
use hyperme_core::trace;
use hyperme_core::trace::{FieldValue, FinishedTrace, TraceSink};
use hyperme_core::traits::{Error, ErrorKind};
use rusqlite::{Connection, params};
use serde_json::{Map, Value};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// With history off, traces are kept this many days (TS-1).
const DAYS_WITHOUT_HISTORY: i64 = 30;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS trace (
        id INTEGER PRIMARY KEY,
        history_id INTEGER,
        kind TEXT NOT NULL,
        started_ms INTEGER NOT NULL,
        duration_us INTEGER NOT NULL,
        outcome TEXT NOT NULL,
        speech_provider TEXT,
        speech_model TEXT,
        cleanup_provider TEXT,
        cleanup_model TEXT,
        cleanup_level TEXT,
        trace_key INTEGER
    );
    CREATE TABLE IF NOT EXISTS span (
        trace_id INTEGER NOT NULL REFERENCES trace(id) ON DELETE CASCADE,
        idx INTEGER NOT NULL,
        parent INTEGER,
        name TEXT NOT NULL,
        start_us INTEGER NOT NULL,
        duration_us INTEGER NOT NULL,
        fields TEXT NOT NULL,
        events TEXT NOT NULL,
        PRIMARY KEY (trace_id, idx)
    );
    CREATE INDEX IF NOT EXISTS trace_history ON trace (history_id);
    CREATE INDEX IF NOT EXISTS trace_started ON trace (started_ms);";

/// The providers, models and cleanup level the app is set to, recorded with each trace. Names
/// from the config only, never text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labels {
    pub speech_provider: String,
    pub speech_model: String,
    pub cleanup_provider: String,
    pub cleanup_model: String,
    pub cleanup_level: String,
}

/// What the store keeps, from the config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TraceSettings {
    /// `history.keep_traces` (R-9a).
    pub keep: bool,
    /// `history.enabled`.
    pub history: bool,
    /// `history.retention_days`.
    pub retention: Retention,
}

impl TraceSettings {
    pub fn from_config(history: &hyperme_core::config::History) -> Self {
        TraceSettings {
            keep: history.keep_traces,
            history: history.enabled,
            retention: history.retention_days,
        }
    }
}

/// One stored span.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredSpan {
    pub name: String,
    pub parent: Option<usize>,
    pub start_us: u64,
    pub duration_us: u64,
    pub fields: Map<String, Value>,
    pub events: Map<String, Value>,
}

/// One stored trace, its root first.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredTrace {
    pub history_id: Option<i64>,
    pub started_ms: i64,
    pub outcome: String,
    pub labels: Labels,
    pub spans: Vec<StoredSpan>,
}

/// The median and 90th percentile of one stage, for one provider and model where the stage has
/// one (speech and cleanup), over the traces of a window (R-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageStat {
    pub stage: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub count: usize,
    pub p50_us: u64,
    pub p90_us: u64,
}

enum Job {
    Write(Box<FinishedTrace>, Labels, i64, TraceSettings),
    Cleanup(TraceSettings, i64),
    Flush(SyncSender<()>),
}

#[derive(Debug, Clone)]
struct State {
    labels: Labels,
    settings: TraceSettings,
}

/// The trace store: a [`TraceSink`] that hands each trace to a writer thread, and the queries
/// Diagnostics and Settings read.
pub struct TraceStore {
    path: PathBuf,
    jobs: Mutex<Sender<Job>>,
    state: Mutex<State>,
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
}

impl fmt::Debug for TraceStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TraceStore")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

fn error(what: impl fmt::Display) -> Error {
    Error {
        kind: ErrorKind::Device,
        message: format!("traces: {what}"),
    }
}

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn connect(path: &Path) -> Result<Connection, Error> {
    let db = Connection::open(path).map_err(|e| error(format!("opening: {e}")))?;
    db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")
        .map_err(|e| error(format!("opening: {e}")))?;
    db.busy_timeout(std::time::Duration::from_secs(2))
        .map_err(|e| error(format!("opening: {e}")))?;
    db.execute_batch(SCHEMA)
        .map_err(|e| error(format!("creating tables: {e}")))?;
    // Additive: a store from before the trace key gets the column (review of PR 365).
    let has_key: bool = db
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('trace') WHERE name = 'trace_key'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .map_err(|e| error(format!("creating tables: {e}")))?
        > 0;
    if !has_key {
        db.execute_batch("ALTER TABLE trace ADD COLUMN trace_key INTEGER")
            .map_err(|e| error(format!("creating tables: {e}")))?;
    }
    db.execute_batch("CREATE INDEX IF NOT EXISTS trace_by_key ON trace (trace_key)")
        .map_err(|e| error(format!("creating tables: {e}")))?;
    Ok(db)
}

impl TraceStore {
    /// Opens the store in the history's SQLite file at `path`, creating its tables.
    pub fn open(path: &Path, settings: TraceSettings) -> Result<Self, Error> {
        Self::open_with_clock(path, settings, system_now_ms)
    }

    /// As [`open`](Self::open), with a clock in milliseconds since the Unix epoch, for tests.
    pub fn open_with_clock(
        path: &Path,
        settings: TraceSettings,
        now: impl Fn() -> i64 + Send + Sync + 'static,
    ) -> Result<Self, Error> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| error(format!("creating folder: {e}")))?;
        }
        let db = connect(path)?;
        let (jobs, rx) = channel();
        std::thread::Builder::new()
            .name("hyperme-traces".to_owned())
            .spawn(move || write_loop(db, rx))
            .map_err(|e| error(format!("starting the writer: {e}")))?;
        let store = TraceStore {
            path: path.to_owned(),
            jobs: Mutex::new(jobs),
            state: Mutex::new(State {
                labels: Labels::default(),
                settings,
            }),
            now: Arc::new(now),
        };
        store.cleanup();
        Ok(store)
    }

    fn send(&self, job: Job) {
        // A stopped writer only loses traces; the dictation never notices (R-11).
        let _ = self
            .jobs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(job);
    }

    fn state(&self) -> State {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The providers and models recorded with the next traces, after a provider switch.
    pub fn set_labels(&self, labels: Labels) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .labels = labels;
    }

    /// New settings from the config; applies retention at once.
    pub fn set_settings(&self, settings: TraceSettings) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .settings = settings;
        self.cleanup();
    }

    /// Applies retention (R-9): call after history items are deleted.
    pub fn cleanup(&self) {
        let settings = self.state().settings;
        self.send(Job::Cleanup(settings, (self.now)()));
    }

    /// Waits until every trace handed over so far is written.
    pub fn flush(&self) {
        let (done, wait) = sync_channel(1);
        self.send(Job::Flush(done));
        let _ = wait.recv();
    }

    fn reader(&self) -> Result<Connection, Error> {
        connect(&self.path)
    }

    /// The trace of one history item, if it has one (R-10).
    pub fn trace_for(&self, history_id: i64) -> Result<Option<StoredTrace>, Error> {
        trace_for(&self.reader()?, history_id)
    }

    /// The trace with this key (`trace_key` on its root), if it was kept: a command log row's
    /// own trace, whatever its history id points at now (review of PR 365).
    pub fn trace_by_key(&self, key: i64) -> Result<Option<StoredTrace>, Error> {
        trace_by_key(&self.reader()?, key)
    }

    /// The traces started at or after `since_ms`, newest first, at most `limit` (spec 200 R-2 to
    /// R-4). Diagnostics reads a week with one call.
    pub fn traces_since(&self, since_ms: i64, limit: usize) -> Result<Vec<StoredTrace>, Error> {
        traces_since(&self.reader()?, since_ms, limit)
    }

    /// How many traces started at or after `since_ms` ended with each outcome, by outcome name
    /// (spec 200 R-4). Counts every trace, past any limit of [`TraceStore::traces_since`].
    pub fn outcome_counts(&self, since_ms: i64) -> Result<Vec<(String, usize)>, Error> {
        outcome_counts(&self.reader()?, since_ms)
    }

    /// The median and p90 of each stage over the traces started at or after `since_ms`, by
    /// provider and model for speech and cleanup (R-10). Stages: `mic_start`, `speech`,
    /// `cleanup`, `insert`, and `total` (key release, or a retry's start, to text ready) for
    /// pasted dictations.
    pub fn stage_percentiles(&self, since_ms: i64) -> Result<Vec<StageStat>, Error> {
        stage_percentiles(&self.reader()?, since_ms)
    }

    /// How many traces the store holds.
    pub fn count(&self) -> Result<usize, Error> {
        count(&self.reader()?)
    }
}

/// A reader of a trace store that cannot write (spec 671, R-18): the budget report's way in to
/// the owner's store. It sets no journal mode, creates no table, starts no writer and applies no
/// retention; it offers the store's queries and nothing else.
///
/// How it opens, so that nothing beside the store is created or written (spec 671 slice 2):
///
/// - With a `-wal` file beside the store (the app is running, or stopped without closing it),
///   it opens with `SQLITE_OPEN_READ_ONLY`. Recent traces may be only in the WAL, so the WAL
///   must be read, and that needs the wal-index (`-shm`): a reader takes shared locks on it as
///   every reader does. A read-only connection never checkpoints, so it never writes the store
///   or the WAL (sqlite.org/wal.html, "3.2 Application-Initiated Checkpoints": a checkpoint runs
///   on a writable connection). If the `-wal` is there and the `-shm` is not, opening would
///   create the `-shm`, so it refuses instead.
///   It also opens the `-shm` read-only (`readonly_shm=1`, coordinator's decision on PR 837), so
///   it sets no read mark there: it reads through a mark the app already set, and when none fits
///   the read fails (the report could not read) rather than write. With no process holding the
///   `-shm` (after a crash) it reads the WAL into its own memory instead of rebuilding the
///   `-shm`. `readonly_shm` is a URI option of SQLite's Unix VFS (`os_unix.c`, read in the
///   bundled SQLite 3.54.1) that sqlite.org/uri.html does not list; the budgets test
///   `a_report_beside_another_process_changes_no_file` fails if SQLite ever ignores it.
/// - With no `-wal`, every committed row is in the main file. A read-only open would then create
///   an empty `-wal` and a 32 KB `-shm` beside the store and leave them there, since a read-only
///   last connection cannot checkpoint and delete them (sqlite.org/wal.html, "5. Read-Only
///   Databases": the files "can be created" when the folder is writable; seen on SQLite 3.54).
///   So it opens with `immutable=1`, which takes no lock and creates no file
///   (sqlite.org/uri.html: SQLite "skips all file locking and change detection"). If a writer
///   starts during the read, its rows go to a new WAL and reach the main file only at a
///   checkpoint; a read that sees a `-wal` appear is thrown away by [`TraceReader::still_valid`].
///
/// It never copies the store, which also holds dictation texts.
pub struct TraceReader {
    db: Connection,
    path: PathBuf,
    wal: PathBuf,
    immutable: bool,
    /// The main file's length and change time at the open, for [`TraceReader::still_valid`].
    stamp: Option<(u64, std::time::SystemTime)>,
}

/// The length and change time of the file at `path`, if it can be read.
fn stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

impl fmt::Debug for TraceReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TraceReader")
            .field("immutable", &self.immutable)
            .finish_non_exhaustive()
    }
}

/// `path` as an SQLite URI (sqlite.org/uri.html): every byte outside the unreserved set and `/`
/// is percent-encoded, so a folder such as `Application Support` or a `#` or `?` in a name reads
/// as part of the path.
fn file_uri(path: &Path) -> Result<String, Error> {
    let text = path
        .to_str()
        .ok_or_else(|| error("opening read-only: the path is not UTF-8"))?;
    let mut uri = String::from("file:");
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(byte as char);
            }
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    Ok(uri)
}

/// The file SQLite keeps beside `path` with this suffix (`-wal`, `-shm`).
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

impl TraceReader {
    /// Opens the store at `path` so that it cannot be written (see [`TraceReader`]). Fails if the
    /// file is missing; never creates it.
    pub fn open_read_only(path: &Path) -> Result<Self, Error> {
        use rusqlite::OpenFlags;
        if !path.is_file() {
            return Err(error("opening read-only: no store at that path"));
        }
        let wal = beside(path, "-wal");
        let opened = stamp(path);
        let immutable = !wal.exists();
        if !immutable && !beside(path, "-shm").exists() {
            return Err(error(
                "opening read-only: a -wal file without its -shm; opening would create one",
            ));
        }
        let uri = format!(
            "{}?mode=ro{}",
            file_uri(path)?,
            if immutable {
                "&immutable=1"
            } else {
                "&readonly_shm=1"
            }
        );
        let db = Connection::open_with_flags(
            uri,
            OpenFlags::SQLITE_OPEN_READ_ONLY
                | OpenFlags::SQLITE_OPEN_URI
                | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|e| error(format!("opening read-only: {e}")))?;
        // Belt and braces: even a statement that slipped through could not change the file.
        db.execute_batch("PRAGMA query_only = ON;")
            .map_err(|e| error(format!("opening read-only: {e}")))?;
        db.busy_timeout(std::time::Duration::from_secs(2))
            .map_err(|e| error(format!("opening read-only: {e}")))?;
        Ok(TraceReader {
            db,
            path: path.to_path_buf(),
            wal,
            immutable,
            stamp: opened,
        })
    }

    /// Starts one read transaction, so the queries that follow read one snapshot and meet a
    /// writer's commit once rather than once each. It writes nothing; end it with
    /// [`TraceReader::end_read`].
    pub fn begin_read(&self) -> Result<(), Error> {
        self.db
            .execute_batch("BEGIN DEFERRED;")
            .map_err(|e| error(format!("starting a read: {e}")))
    }

    /// Ends the read started by [`TraceReader::begin_read`]. A read-only transaction ends
    /// without writing anything.
    pub fn end_read(&self) -> Result<(), Error> {
        self.db
            .execute_batch("COMMIT;")
            .map_err(|e| error(format!("ending a read: {e}")))
    }

    /// Whether what was read still stands: `false` when the store was read without locks (no
    /// `-wal` at the open) and a writer has since started, or has started, written and quit (the
    /// main file changed). Read again then.
    pub fn still_valid(&self) -> bool {
        !self.immutable || (!self.wal.exists() && stamp(&self.path) == self.stamp)
    }

    /// Whether the store has the tables and columns these queries read: `false` for a file of
    /// another kind or of a schema these queries do not know.
    pub fn has_trace_tables(&self) -> Result<bool, Error> {
        const NEEDED: &[(&str, &[&str])] = &[
            (
                "trace",
                &[
                    "id",
                    "history_id",
                    "kind",
                    "started_ms",
                    "duration_us",
                    "outcome",
                    "speech_provider",
                    "speech_model",
                    "cleanup_provider",
                    "cleanup_model",
                    "cleanup_level",
                ],
            ),
            (
                "span",
                &[
                    "trace_id",
                    "idx",
                    "parent",
                    "name",
                    "start_us",
                    "duration_us",
                    "fields",
                    "events",
                ],
            ),
        ];
        for (table, columns) in NEEDED {
            let mut query = self
                .db
                .prepare("SELECT name FROM pragma_table_info(?1)")
                .map_err(error)?;
            let have = query
                .query_map(params![table], |r| r.get::<_, String>(0))
                .map_err(error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(error)?;
            if columns.iter().any(|c| !have.iter().any(|h| h == c)) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// As [`TraceStore::traces_since`]; `usize::MAX` reads every trace.
    pub fn traces_since(&self, since_ms: i64, limit: usize) -> Result<Vec<StoredTrace>, Error> {
        traces_since(&self.db, since_ms, limit)
    }

    /// As [`TraceStore::outcome_counts`].
    pub fn outcome_counts(&self, since_ms: i64) -> Result<Vec<(String, usize)>, Error> {
        outcome_counts(&self.db, since_ms)
    }

    /// As [`TraceStore::stage_percentiles`].
    pub fn stage_percentiles(&self, since_ms: i64) -> Result<Vec<StageStat>, Error> {
        stage_percentiles(&self.db, since_ms)
    }

    /// As [`TraceStore::count`].
    pub fn count(&self) -> Result<usize, Error> {
        count(&self.db)
    }
}

/// The trace of one history item, newest if several (R-10).
fn trace_for(db: &Connection, history_id: i64) -> Result<Option<StoredTrace>, Error> {
    let row = db.query_row(
        "SELECT id, started_ms, outcome, speech_provider, speech_model, cleanup_provider,
                cleanup_model, cleanup_level
         FROM trace WHERE history_id = ?1 ORDER BY id DESC LIMIT 1",
        params![history_id],
        |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                labels_from(r, 3)?,
            ))
        },
    );
    let (id, started_ms, outcome, labels) = match row {
        Ok(found) => found,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(e) => return Err(error(e)),
    };
    let spans = spans_of(db, id)?;
    Ok(Some(StoredTrace {
        history_id: Some(history_id),
        started_ms,
        outcome,
        labels,
        spans,
    }))
}

fn trace_by_key(db: &Connection, key: i64) -> Result<Option<StoredTrace>, Error> {
    let row = db.query_row(
        "SELECT id, history_id, started_ms, outcome, speech_provider, speech_model,
                cleanup_provider, cleanup_model, cleanup_level
         FROM trace WHERE trace_key = ?1 ORDER BY id DESC LIMIT 1",
        params![key],
        |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                labels_from(r, 4)?,
            ))
        },
    );
    let (id, history_id, started_ms, outcome, labels) = match row {
        Ok(found) => found,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(e) => return Err(error(e)),
    };
    Ok(Some(StoredTrace {
        history_id,
        started_ms,
        outcome,
        labels,
        spans: spans_of(db, id)?,
    }))
}

fn traces_since(db: &Connection, since_ms: i64, limit: usize) -> Result<Vec<StoredTrace>, Error> {
    let mut query = db
        .prepare(
            "SELECT id, history_id, started_ms, outcome, speech_provider, speech_model,
                    cleanup_provider, cleanup_model, cleanup_level
             FROM trace WHERE started_ms >= ?1 ORDER BY started_ms DESC, id DESC LIMIT ?2",
        )
        .map_err(error)?;
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let heads = query
        .query_map(params![since_ms, limit], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                labels_from(r, 4)?,
            ))
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    heads
        .into_iter()
        .map(|(id, history_id, started_ms, outcome, labels)| {
            Ok(StoredTrace {
                history_id,
                started_ms,
                outcome,
                labels,
                spans: spans_of(db, id)?,
            })
        })
        .collect()
}

fn outcome_counts(db: &Connection, since_ms: i64) -> Result<Vec<(String, usize)>, Error> {
    let mut query = db
        .prepare(
            "SELECT outcome, COUNT(*) FROM trace WHERE started_ms >= ?1
             GROUP BY outcome ORDER BY outcome",
        )
        .map_err(error)?;
    query
        .query_map(params![since_ms], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize))
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)
}

fn stage_percentiles(db: &Connection, since_ms: i64) -> Result<Vec<StageStat>, Error> {
    let mut query = db
        .prepare(
            "SELECT s.name, s.duration_us, t.speech_provider, t.speech_model,
                    t.cleanup_provider, t.cleanup_model
             FROM span s JOIN trace t ON t.id = s.trace_id
             WHERE t.started_ms >= ?1 AND s.name IN ('mic_start', 'speech', 'cleanup', 'insert')",
        )
        .map_err(error)?;
    let rows = query
        .query_map(params![since_ms], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)? as u64,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    let mut groups: std::collections::BTreeMap<(String, Option<String>, Option<String>), Vec<u64>> =
        Default::default();
    for (stage, us, sp, sm, cp, cm) in rows {
        let (provider, model) = match stage.as_str() {
            "speech" => (sp, sm),
            "cleanup" => (cp, cm),
            _ => (None, None),
        };
        groups.entry((stage, provider, model)).or_default().push(us);
    }
    Ok(groups
        .into_iter()
        .map(|((stage, provider, model), mut values)| {
            values.sort_unstable();
            StageStat {
                stage,
                provider,
                model,
                count: values.len(),
                p50_us: percentile(&values, 50),
                p90_us: percentile(&values, 90),
            }
        })
        .collect())
}

fn count(db: &Connection) -> Result<usize, Error> {
    db.query_row("SELECT COUNT(*) FROM trace", [], |r| r.get::<_, i64>(0))
        .map(|n| n as usize)
        .map_err(error)
}

/// The spans of one trace, its root first.
fn spans_of(db: &Connection, trace_id: i64) -> Result<Vec<StoredSpan>, Error> {
    let mut query = db
        .prepare(
            "SELECT name, parent, start_us, duration_us, fields, events FROM span
             WHERE trace_id = ?1 ORDER BY idx",
        )
        .map_err(error)?;
    query
        .query_map(params![trace_id], |r| {
            Ok(StoredSpan {
                name: r.get(0)?,
                parent: r.get::<_, Option<i64>>(1)?.map(|p| p as usize),
                start_us: r.get::<_, i64>(2)? as u64,
                duration_us: r.get::<_, i64>(3)? as u64,
                fields: json_map(&r.get::<_, String>(4)?),
                events: json_map(&r.get::<_, String>(5)?),
            })
        })
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)
}

/// One stage of a trace as a bar on a shared axis from key-down (spec 200 R-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageBar {
    pub stage: String,
    pub start_us: u64,
    pub duration_us: u64,
}

impl StoredTrace {
    /// The stages Diagnostics names, as bars from the root's start (key-down), in the order
    /// they started (spec 200 R-10).
    pub fn bars(&self) -> Vec<StageBar> {
        let origin = self.spans.first().map_or(0, |root| root.start_us);
        let mut bars: Vec<StageBar> = self
            .spans
            .iter()
            .skip(1)
            .filter(|s| {
                let name = s.name.as_str();
                hyperme_core::diagnostics::STAGES.contains(&name)
                    || hyperme_core::diagnostics::COMMAND_STAGES.contains(&name)
            })
            .map(|s| StageBar {
                stage: s.name.clone(),
                start_us: s.start_us.saturating_sub(origin),
                duration_us: s.duration_us,
            })
            .collect();
        bars.sort_by_key(|b| b.start_us);
        bars
    }

    fn span(&self, name: &str) -> Option<&StoredSpan> {
        self.spans.iter().skip(1).find(|s| s.name == name)
    }

    fn root_name(&self, field: &str) -> Option<&str> {
        self.spans.first()?.fields.get(field)?.as_str()
    }

    /// The trace as Diagnostics reads it (spec 200): stage durations, the provider and model
    /// that answered (a fallback's when one was used), and key release to text, the end of
    /// `insert` after the end of `capture`, for a pasted or copied dictation.
    pub fn row(&self) -> TraceRow {
        let via = |provider: &str, model: &str, label: (&str, &str)| match (
            self.root_name(provider),
            self.root_name(model),
        ) {
            (Some(p), Some(m)) => Some((p.to_owned(), m.to_owned())),
            _ if !label.0.is_empty() => Some((label.0.to_owned(), label.1.to_owned())),
            _ => None,
        };
        let l = &self.labels;
        let speech = self.span(trace::SPEECH).and_then(|_| {
            via(
                "speech_via",
                "speech_via_model",
                (&l.speech_provider, &l.speech_model),
            )
        });
        let cleanup = self.span(trace::CLEANUP).and_then(|_| {
            via(
                "cleanup_via",
                "cleanup_via_model",
                (&l.cleanup_provider, &l.cleanup_model),
            )
        });
        let end = |s: &StoredSpan| s.start_us + s.duration_us;
        let release_to_text_us = match self.outcome.as_str() {
            "pasted" | "copied" => self
                .span(trace::CAPTURE)
                .zip(self.span(trace::INSERT))
                .map(|(capture, insert)| end(insert).saturating_sub(end(capture))),
            _ => None,
        };
        TraceRow {
            started_ms: self.started_ms,
            outcome: self.outcome.clone(),
            error_kind: self.root_name("error_kind").map(str::to_owned),
            speech,
            cleanup,
            release_to_text_us,
            stages: self
                .spans
                .iter()
                .skip(1)
                .filter(|s| !is_output(&s.name))
                .map(|s| StageTime::new(&s.name, s.duration_us))
                .collect(),
            output: self.output_marks(),
        }
    }

    /// The output's mute and restore (#1075), from key-down.
    fn output_marks(&self) -> Vec<OutputMark> {
        let origin = self.spans.first().map_or(0, |root| root.start_us);
        self.spans
            .iter()
            .skip(1)
            .filter(|s| is_output(&s.name))
            .map(|s| {
                let restore = s.name == trace::OUTPUT_RESTORE;
                OutputMark {
                    restore,
                    at_us: s.start_us.saturating_sub(origin),
                    ok: s
                        .fields
                        .get(if restore { "restored" } else { "applied" })
                        .and_then(Value::as_bool),
                    kind: s
                        .fields
                        .get("output")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    rate_hz: s.fields.get("rate_hz").and_then(Value::as_u64),
                }
            })
            .collect()
    }
}

fn is_output(name: &str) -> bool {
    name == trace::OUTPUT_MUTE || name == trace::OUTPUT_RESTORE
}

/// The nearest-rank percentile of sorted values (the budget report uses the same).
pub fn percentile(sorted: &[u64], p: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (p * sorted.len()).div_ceil(100).max(1);
    sorted[rank.min(sorted.len()) - 1]
}

fn labels_from(r: &rusqlite::Row<'_>, from: usize) -> rusqlite::Result<Labels> {
    let text = |i: usize| -> rusqlite::Result<String> {
        Ok(r.get::<_, Option<String>>(from + i)?.unwrap_or_default())
    };
    Ok(Labels {
        speech_provider: text(0)?,
        speech_model: text(1)?,
        cleanup_provider: text(2)?,
        cleanup_model: text(3)?,
        cleanup_level: text(4)?,
    })
}

fn json_map(text: &str) -> Map<String, Value> {
    match serde_json::from_str(text) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

impl TraceSink for TraceStore {
    fn finished(&self, trace: &FinishedTrace) {
        let State { labels, settings } = self.state();
        if !settings.keep {
            return;
        }
        let now = (self.now)();
        self.send(Job::Write(Box::new(trace.clone()), labels, now, settings));
    }
}

fn write_loop(mut db: Connection, jobs: Receiver<Job>) {
    while let Ok(job) = jobs.recv() {
        let result = match job {
            Job::Write(trace, labels, now, settings) => {
                write(&mut db, &trace, &labels, now).and_then(|()| retain(&db, now, settings))
            }
            Job::Cleanup(settings, now) => retain(&db, now, settings),
            Job::Flush(done) => {
                let _ = done.send(());
                Ok(())
            }
        };
        // R-11: a failed write is a warning in the warnings file, never a failed dictation;
        // the trace is dropped.
        if let Err(e) = result {
            tracing::warn!("trace store: {}", e.message);
        }
    }
}

fn write(
    db: &mut Connection,
    trace: &FinishedTrace,
    labels: &Labels,
    now: i64,
) -> Result<(), Error> {
    let root = trace.root();
    let history_id = root.u64("history_id").map(|v| v as i64);
    let trace_key = root.u64("trace_key").map(|v| v as i64);
    let outcome = root.name("outcome").unwrap_or("cancelled").to_owned();
    let started_ms = now - (root.duration_us / 1000) as i64;
    let tx = db.transaction().map_err(error)?;
    tx.execute(
        "INSERT INTO trace (history_id, kind, started_ms, duration_us, outcome, speech_provider,
             speech_model, cleanup_provider, cleanup_model, cleanup_level, trace_key)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            history_id,
            root.name,
            started_ms,
            root.duration_us as i64,
            outcome,
            labels.speech_provider,
            labels.speech_model,
            labels.cleanup_provider,
            labels.cleanup_model,
            labels.cleanup_level,
            trace_key,
        ],
    )
    .map_err(error)?;
    let id = tx.last_insert_rowid();
    for (idx, span) in trace.spans.iter().enumerate() {
        let fields: Map<String, Value> = span
            .fields
            .iter()
            .map(|(name, value)| {
                let value = match value {
                    FieldValue::U64(v) => Value::from(*v),
                    FieldValue::Bool(v) => Value::from(*v),
                    FieldValue::Name(v) => Value::from(v.as_str()),
                };
                ((*name).to_owned(), value)
            })
            .collect();
        let events: Map<String, Value> = span
            .events
            .iter()
            .map(|(name, at)| ((*name).to_owned(), Value::from(*at)))
            .collect();
        tx.execute(
            "INSERT INTO span (trace_id, idx, parent, name, start_us, duration_us, fields, events)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                idx as i64,
                span.parent.map(|p| p as i64),
                span.name,
                span.start_us as i64,
                span.duration_us as i64,
                Value::Object(fields).to_string(),
                Value::Object(events).to_string(),
            ],
        )
        .map_err(error)?;
    }
    tx.commit().map_err(error)
}

/// R-9, R-9a: drops traces past their time, and, with history on, traces whose history item was
/// deleted. A cancelled dictation's item is discarded at once, so its trace is kept by age (R-8).
fn retain(db: &Connection, now: i64, settings: TraceSettings) -> Result<(), Error> {
    let days = if settings.history {
        match settings.retention {
            Retention::Days(days) => Some(i64::from(days)),
            Retention::Unlimited => None,
        }
    } else {
        Some(DAYS_WITHOUT_HISTORY)
    };
    if let Some(days) = days {
        db.execute(
            "DELETE FROM trace WHERE started_ms < ?1",
            params![now - days * DAY_MS],
        )
        .map_err(error)?;
    }
    if settings.history {
        // The dictations table belongs to the history, in the same file.
        let has_history: bool = db
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'dictations'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map_err(error)?
            > 0;
        if has_history {
            db.execute(
                "DELETE FROM trace WHERE history_id IS NOT NULL
                 AND outcome IN ('pasted', 'copied', 'failed')
                 AND history_id NOT IN (SELECT id FROM dictations)",
                [],
            )
            .map_err(error)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "hyperme-trace-reader-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A store with one row, made by the store's own schema code, and every connection closed.
    fn made_up_store(dir: &Path) -> PathBuf {
        let path = dir.join("history.sqlite3");
        let db = connect(&path).unwrap();
        db.execute(
            "INSERT INTO trace (kind, started_ms, duration_us, outcome) VALUES ('dictation', 1, 2, 'pasted')",
            [],
        )
        .unwrap();
        drop(db);
        path
    }

    fn tries_to_write(reader: &TraceReader, path: &Path) {
        let before = std::fs::read(path).unwrap();
        for statement in [
            "DELETE FROM trace",
            "INSERT INTO trace (kind, started_ms, duration_us, outcome) VALUES ('x', 1, 1, 'x')",
            "CREATE TABLE more (x)",
        ] {
            let result = reader.db.execute_batch(statement);
            assert!(result.is_err(), "{statement} was allowed");
        }
        // A journal mode change is answered, not refused, on an immutable file; it must not reach
        // the file.
        let _ = reader.db.execute_batch("PRAGMA journal_mode = DELETE");
        assert_eq!(reader.count().unwrap(), 1);
        assert_eq!(std::fs::read(path).unwrap(), before);
    }

    /// Spec 671 R-18 (AC-16): with no `-wal` beside the store, a statement that would write fails
    /// and nothing is created beside it.
    #[test]
    fn a_reader_cannot_write_a_closed_store() {
        let dir = store_dir("closed");
        let path = made_up_store(&dir);
        assert!(!beside(&path, "-wal").exists());
        let reader = TraceReader::open_read_only(&path).unwrap();
        assert!(reader.immutable);
        tries_to_write(&reader, &path);
        drop(reader);
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, vec![std::ffi::OsString::from("history.sqlite3")]);
    }

    /// Spec 671 R-18 (AC-16): while a writer holds the store open (its `-wal` and `-shm` are
    /// there), a statement that would write fails too.
    #[test]
    fn a_reader_cannot_write_a_store_in_use() {
        let dir = store_dir("in-use");
        let path = made_up_store(&dir);
        let writer = connect(&path).unwrap();
        assert!(beside(&path, "-wal").exists());
        let reader = TraceReader::open_read_only(&path).unwrap();
        assert!(!reader.immutable);
        tries_to_write(&reader, &path);
        drop(writer);
    }

    /// AC-16, the reader closing last (verifier of PR 837): the app writes and quits while a
    /// report is still reading, so the report's connection is the last one to close. A connection
    /// that could write would then checkpoint into the main file and delete the `-wal`; the
    /// reader must leave both as they are.
    #[test]
    fn a_reader_closing_last_leaves_the_store_and_its_wal() {
        let dir = store_dir("closes-last");
        let path = made_up_store(&dir);
        let writer = connect(&path).unwrap();
        let reader = TraceReader::open_read_only(&path).unwrap();
        assert!(!reader.immutable);
        // SQLite's own answer: the connection cannot write (sqlite3_db_readonly).
        assert!(reader.db.is_readonly(rusqlite::MAIN_DB).unwrap());
        assert_eq!(reader.count().unwrap(), 1);
        writer
            .execute(
                "INSERT INTO trace (kind, started_ms, duration_us, outcome) VALUES ('dictation', 3, 4, 'pasted')",
                [],
            )
            .unwrap();
        drop(writer);
        let wal = beside(&path, "-wal");
        assert!(
            wal.exists(),
            "the writer folded its WAL while the reader was open"
        );
        let main = (
            std::fs::read(&path).unwrap(),
            std::fs::metadata(&path).unwrap().modified().unwrap(),
        );
        let wal_bytes = std::fs::read(&wal).unwrap();
        assert_eq!(reader.count().unwrap(), 2, "the reader reads the WAL");
        drop(reader);
        assert_eq!(
            std::fs::read(&path).unwrap(),
            main.0,
            "the main file changed"
        );
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            main.1,
            "the main file's change time moved"
        );
        assert!(wal.exists(), "the -wal was deleted");
        assert_eq!(std::fs::read(&wal).unwrap(), wal_bytes, "the -wal changed");
    }

    /// A `-wal` without its `-shm`: opening would create the `-shm`, so the reader refuses.
    #[test]
    fn a_wal_without_its_index_is_refused() {
        let dir = store_dir("no-shm");
        let path = made_up_store(&dir);
        std::fs::write(beside(&path, "-wal"), b"").unwrap();
        assert!(TraceReader::open_read_only(&path).is_err());
        assert!(!beside(&path, "-shm").exists());
    }

    /// A missing store is an error and is never created.
    #[test]
    fn a_missing_store_is_not_created() {
        let dir = store_dir("missing");
        let path = dir.join("history.sqlite3");
        assert!(TraceReader::open_read_only(&path).is_err());
        assert!(!path.exists());
    }

    /// A path with a space, a `#` and a `?` opens the file it names.
    #[test]
    fn a_path_with_odd_characters_opens() {
        let dir = store_dir("odd").join("Application Support #1 ?x %20");
        std::fs::create_dir_all(&dir).unwrap();
        let path = made_up_store(&dir);
        let reader = TraceReader::open_read_only(&path).unwrap();
        assert_eq!(reader.count().unwrap(), 1);
    }
}
