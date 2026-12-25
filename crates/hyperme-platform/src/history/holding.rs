//! What History holds of a fact that the user forgets (spec 12, R-19).

use hyperme_core::knowledge::forget::Words;
use hyperme_core::traits::{DictationId, Error};
use rusqlite::params;

use super::{SqliteHistory, fold};
use crate::holding::{self, Row};

impl SqliteHistory {
    /// Every row, of any table, that holds `words`.
    pub(crate) fn rows_with(&self, words: &Words) -> Result<Vec<Row>, Error> {
        Self::sql(holding::rows(&self.db, words))
    }

    /// The commands that called `tool`.
    pub(crate) fn commands_of(&self, tool: &str) -> Result<Vec<Row>, Error> {
        let filter = "WHERE tool = ?1 AND said IS NOT NULL ORDER BY id";
        Self::sql(holding::read(
            &self.db,
            "command_log",
            filter,
            [tool],
            |_| true,
        ))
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
        let label: String = Self::sql(self.db.query_row(
            "SELECT label FROM command_log WHERE id = ?1",
            [id],
            |row| row.get(0),
        ))?;
        Self::sql(self.db.execute(
            "UPDATE command_log SET said = NULL, field = NULL, fields = NULL, steps = NULL,
                 link = NULL, undo = NULL, undo_started_ms = NULL, search = ?2 WHERE id = ?1",
            params![id, fold(&format!(" {label} "))],
        ))?;
        Ok(())
    }
}
