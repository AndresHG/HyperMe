//! What is deleted from a SQLite file is overwritten, not left in the file (issue #1429). For the
//! to-dos, the dictionary and the history.
//!
//! Three things, since no one of them is enough: `secure_delete` for the file, emptying the
//! write-ahead log after a delete, and one rebuild for what was deleted before this was here. The
//! history has no rebuild: a dictation cannot wait for one.
//!
//! Its limit: when SQLite lays a page out anew to share rows with its neighbours, a copy of a row
//! can stay in that page's unused middle, which `secure_delete` does not clear. The words of a row
//! deleted later can then stay there until the page is used again.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use rusqlite::{Connection, ErrorCode, OpenFlags};

/// How long after the start the rebuild waits: nothing of it runs while the app opens.
const AFTER_START: Duration = Duration::from_secs(60);

/// How long a statement waits for another connection: rusqlite's own.
const BUSY: Duration = Duration::from_secs(5);

/// The file's `application_id` once it was rebuilt: "HyMe". No schema version, so that an older
/// HyperMe still opens the file; what that one deletes is not overwritten, nor rebuilt later.
const REBUILT: i32 = 0x4879_4d65;

/// From now on this connection writes zeros over what it deletes. Said each time a file is opened.
///
/// The log is cut after each delete, so what was in it must be on the disk itself by then: a plain
/// sync does not promise that on a Mac (`checkpoint_fullfsync`; it does nothing elsewhere). It is for
/// what this connection copies: what another one copied before has that one's sync.
pub(crate) fn overwrite(db: &Connection) -> rusqlite::Result<()> {
    db.pragma_update(None, "secure_delete", "ON")?;
    db.pragma_update(None, "checkpoint_fullfsync", "ON")
}

/// Moves the write-ahead log into the file and cuts it to nothing. `false` when another connection
/// is reading: it does not wait, and the next delete or start does it.
pub(crate) fn empty_log(db: &Connection) -> rusqlite::Result<bool> {
    db.busy_timeout(Duration::ZERO)?;
    let busy = db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
        r.get::<_, i64>(0)
    });
    db.busy_timeout(BUSY)?;
    Ok(busy? == 0)
}

/// The same after a delete that is already done: a log that cannot be emptied now is no reason to
/// say that the delete failed.
pub(crate) fn empty_log_after(db: &Connection) {
    match empty_log(db) {
        Ok(true) => {}
        Ok(false) => tracing::debug!("the write-ahead log is in use: emptied later"),
        Err(e) => tracing::warn!("the write-ahead log was not emptied: {e}"),
    }
}

/// How often the log is copied while others write, before it is left for later.
const COPIES: usize = 5;

/// Empties the write-ahead log of `file` on a connection of its own: the caller needs no lock on its
/// store. `false` when someone else is using the file; it does not wait.
///
/// The copy into the file is the slow part, and holds up no one. The cut does hold up a write, and
/// would copy and sync what came during the copy: so it is cut only when a second look, which has
/// nothing left to copy, finds the log as long as the first did. One look is not enough: SQLite gives
/// the length from before its copy.
pub(crate) fn empty_log_of(file: &Path) -> rusqlite::Result<bool> {
    let empty = || {
        // It never makes the file: its folder may be gone.
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let db = Connection::open_with_flags(file, flags)?;
        overwrite(&db)?;
        let mut before = None;
        for _ in 0..COPIES {
            let (busy, pages, copied) =
                db.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })?;
            if busy != 0 {
                break;
            }
            let whole = (pages == copied).then_some(pages);
            if whole.is_some() && whole == before {
                let start = Instant::now();
                let done = empty_log(&db);
                // Read by the measurement `a_save_meanwhile`: how long a write can have waited.
                let cut_us = start.elapsed().as_micros() as u64;
                tracing::debug!(cut_us, emptied = matches!(done, Ok(true)));
                return done;
            }
            before = whole;
        }
        Ok(false)
    };
    match empty() {
        Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => Ok(false),
        done => done,
    }
}

/// How long nothing was deleted before the log is emptied: by then what comes with a delete, as the
/// end of a dictation, is written.
const QUIET: Duration = Duration::from_secs(1);

/// The longest wait between two tries at a file in use.
const LONGEST: Duration = Duration::from_secs(60);

/// Empties the log of a file soon after something was deleted in it, on a thread of its own, so that
/// nobody waits for it. The thread ends with it.
#[derive(Debug)]
pub(crate) struct EmptiesLog(Sender<()>);

impl EmptiesLog {
    pub(crate) fn of(file: PathBuf) -> std::io::Result<Self> {
        let (deleted, asked) = channel();
        std::thread::Builder::new()
            .name("hyperme-deleted".to_owned())
            .spawn(move || empty_when_asked(&file, &asked))?;
        Ok(Self(deleted))
    }

    /// Something was deleted.
    pub(crate) fn soon(&self) {
        // Without its thread, the next start does it.
        let _ = self.0.send(());
    }
}

fn empty_when_asked(file: &Path, asked: &Receiver<()>) {
    while asked.recv().is_ok() {
        let mut wait = QUIET;
        let mut told = false;
        let mut tell = |why: &str| {
            if !std::mem::replace(&mut told, true) {
                tracing::warn!("the write-ahead log is not emptied yet: {why}");
            }
        };
        loop {
            match asked.recv_timeout(wait) {
                Ok(()) => {
                    wait = QUIET;
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            match empty_log_of(file) {
                Ok(true) => break,
                Ok(false) => {
                    wait = (wait * 2).min(LONGEST);
                    if wait == LONGEST {
                        tell("the file is in use");
                    }
                }
                Err(e) => {
                    wait = LONGEST;
                    tell(&e.to_string());
                }
            }
        }
    }
}

/// Rebuilds the file, once in its life, so that nothing deleted before is left in it. Gives whether
/// it did.
///
/// SQLite makes the new file's pages apart and commits them in one transaction: an app that stops,
/// or a full disk, leaves the old ones as they were. The mark comes last, so a rebuild that did not
/// reach the end is done again.
pub(crate) fn rebuild_once(db: &Connection) -> rusqlite::Result<bool> {
    // What a stop left in the log, on every start.
    let emptied = empty_log(db)?;
    let mark: i32 = db.query_row("PRAGMA application_id", [], |r| r.get(0))?;
    if mark == REBUILT || !emptied {
        return Ok(false);
    }
    // On a Mac, wait until the disk itself has each step. The dictionary has no log, so its file is
    // written over in place.
    db.pragma_update(None, "fullfsync", "ON")?;
    #[cfg(feature = "rig")]
    hold_for_the_rig();
    let built = db.execute_batch("VACUUM");
    // Also after a failure: a half-written rebuild gives its space back.
    let emptied = empty_log(db);
    db.pragma_update(None, "fullfsync", "OFF")?;
    built?;
    if !emptied? {
        return Ok(false);
    }
    db.pragma_update(None, "application_id", REBUILT)?;
    Ok(true)
}

/// The end to end run makes the rebuild long (`HYPERME_RIG_REBUILD_HOLD_MS`), the store held
/// meanwhile, to see that the app goes on. A build without the rig feature has none of it.
#[cfg(feature = "rig")]
fn hold_for_the_rig() {
    let ms = std::env::var("HYPERME_RIG_REBUILD_HOLD_MS").ok();
    if let Some(ms) = ms.and_then(|ms| ms.parse().ok()) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// Runs a store's rebuild on a thread of its own, once the app has long started. A failure is only
/// logged: the file is as it was, and the next start tries again.
pub fn after_start(rebuild: impl FnOnce() -> Result<bool, String> + Send + 'static) {
    std::thread::spawn(move || {
        std::thread::sleep(AFTER_START);
        match rebuild() {
            Ok(true) => tracing::info!("a file was rebuilt without its deleted words"),
            Ok(false) => {}
            Err(e) => tracing::warn!("a file could not be rebuilt, and is as it was: {e}"),
        }
    });
}
