//! What is deleted from a SQLite file is overwritten, not left in the file (issue #1429). For the
//! to-dos and the dictionary; the history sets `secure_delete` itself.
//!
//! Three things, since no one of them is enough: `secure_delete` for the file, emptying the
//! write-ahead log after a delete, and one rebuild for what was deleted before this was here.

use std::time::Duration;

use rusqlite::Connection;

/// How long after the start the rebuild waits: nothing of it runs while the app opens.
const AFTER_START: Duration = Duration::from_secs(60);

/// How long a statement waits for another connection: rusqlite's own.
const BUSY: Duration = Duration::from_secs(5);

/// The file's `application_id` once it was rebuilt: "HyMe". No schema version, so that an older
/// HyperMe still opens the file.
const REBUILT: i32 = 0x4879_4d65;

/// From now on this connection writes zeros over what it deletes. Said each time a file is opened.
pub(crate) fn overwrite(db: &Connection) -> rusqlite::Result<()> {
    db.pragma_update(None, "secure_delete", "ON")
}

/// Marks a file that was just made: it has nothing deleted from before.
pub(crate) fn is_new(db: &Connection) -> rusqlite::Result<()> {
    db.pragma_update(None, "application_id", REBUILT)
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
    // The whole file is written at once: on a Mac, wait until the disk itself has it.
    db.pragma_update(None, "fullfsync", "ON")?;
    let built = db.execute_batch("VACUUM");
    // Also after a failure: a half-written rebuild gives its space back.
    let emptied = empty_log(db);
    db.pragma_update(None, "fullfsync", "OFF")?;
    built?;
    if !emptied? {
        return Ok(false);
    }
    is_new(db)?;
    Ok(true)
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
