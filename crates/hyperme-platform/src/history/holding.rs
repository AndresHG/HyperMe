//! What History holds of a fact that the user forgets (spec 12, R-19).

use std::path::PathBuf;

use hyperme_core::traits::{DictationId, Error};
use rusqlite::{OptionalExtension, params};

use super::{SqliteHistory, fold};
use crate::deleted_words;
use crate::holding::{self, Row};

impl SqliteHistory {
    /// How many rows were ever written, changed or deleted while it is open. When it says the same
    /// again, History's own tables are as they were. The traces, in the same file, have their own
    /// connection and are not counted: they hold names and times, and no word that was said.
    pub(crate) fn writes(&self) -> Result<i64, Error> {
        Self::sql(
            self.db
                .query_row("SELECT total_changes()", [], |row| row.get(0)),
        )
    }

    pub(crate) fn file(&self) -> PathBuf {
        self.dir.join("history.sqlite3")
    }

    /// Takes what was deleted out of the write-ahead log, which the file has since the traces are in it.
    /// `false`: someone else is reading.
    pub(crate) fn empty_log(&self) -> Result<bool, Error> {
        // Only here, since it is slow and a dictation is written on this connection.
        Self::sql(self.db.pragma_update(None, "checkpoint_fullfsync", "ON"))?;
        let empty = deleted_words::empty_log(&self.db);
        Self::sql(self.db.pragma_update(None, "checkpoint_fullfsync", "OFF"))?;
        Self::sql(empty)
    }

    pub(crate) fn tables(&self) -> Result<Vec<String>, Error> {
        Self::sql(holding::tables(&self.db))
    }

    /// [`holding::some`]: a few at a time, since nobody can dictate while they are read (R-131).
    pub(crate) fn some_rows(
        &self,
        table: &str,
        from: Option<i64>,
    ) -> Result<(Vec<Row>, Option<i64>), Error> {
        Self::sql(holding::some(&self.db, table, from))
    }

    /// The row with this id is still `whole`, or gone.
    pub(crate) fn is_still(&self, table: &str, id: i64, whole: &str) -> Result<bool, Error> {
        let row = holding::read(&self.db, table, "WHERE id = ?1", [id], |_| true);
        Ok(Self::sql(row)?.iter().all(|row| row.whole() == whole))
    }

    /// The dictation with this id, if it had begun by `ms`.
    pub(crate) fn dictation_before(&self, id: DictationId, ms: i64) -> Result<Vec<Row>, Error> {
        let filter = "WHERE id = ?1 AND started_ms <= ?2";
        Self::sql(holding::read(
            &self.db,
            "dictations",
            filter,
            params![id, ms],
            |_| true,
        ))
    }

    /// Takes every word out of one command's row. That there was one stays, with its label and how
    /// it ended, as the day's totals count it.
    pub(crate) fn forget_command(&mut self, id: i64) -> Result<(), Error> {
        self.held_undo.remove(&id);
        let label = self
            .db
            .query_row("SELECT label FROM command_log WHERE id = ?1", [id], |row| {
                row.get::<_, String>(0)
            });
        // Gone already, with its words.
        let Some(label) = Self::sql(label.optional())? else {
            return Ok(());
        };
        Self::sql(self.db.execute(
            "UPDATE command_log SET said = NULL, field = NULL, fields = NULL, steps = NULL,
                 link = NULL, undo = NULL, undo_started_ms = NULL, search = ?2 WHERE id = ?1",
            params![id, fold(&format!(" {label} "))],
        ))?;
        Ok(())
    }
}
