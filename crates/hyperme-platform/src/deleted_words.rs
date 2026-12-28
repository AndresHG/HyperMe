//! What is deleted from a SQLite file is overwritten, not left in the file (issue #1429). For the
//! to-dos and the dictionary; the history sets `secure_delete` itself.
//!
//! Three things, since no one of them is enough: `secure_delete` for the file, emptying the
//! write-ahead log after a delete, and one rebuild for what was deleted before this was here.
//!
//! Its limit: when SQLite lays a page out anew to share rows with its neighbours, a copy of a row
//! can stay in that page's unused middle, which `secure_delete` does not clear. The words of a row
//! deleted later can then stay there until the page is used again.

use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;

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
/// sync does not promise that on a Mac (`checkpoint_fullfsync`; it does nothing elsewhere).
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

/// Copies what is in the write-ahead log into the file, on a connection of its own. Nobody waits for it,
/// and [`empty_log`] is short after it.
pub(crate) fn copy_log(file: &Path) -> rusqlite::Result<()> {
    let db = Connection::open(file)?;
    overwrite(&db)?;
    db.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |_| Ok(()))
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
