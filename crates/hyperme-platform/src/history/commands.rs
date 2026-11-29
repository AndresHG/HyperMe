//! The log of commands for Home's Commands page (#231; docs/ux/commands-page.md; spec 27,
//! R-28), kept in the history database beside the dictations and chats.
//!
//! One row per command: when, what was said (the name stripped), the tool and its plain label,
//! the main field, the class, one of six outcomes, the result link, and the command's undo
//! record until local midnight (spec 27, R-15a, C-5). With history off a row keeps only the
//! numbers and the tool's label, never the words or the field, as traces do (AC-8). Rows follow
//! the history's days.

use hyperme_core::config::Retention;
use hyperme_core::traits::Error;
pub use hyperme_core::usage::CommandOutcome;
use rusqlite::{Connection, OptionalExtension, params};

use super::{DAY_MS, SqliteHistory, error, fold};

/// The page's filter (docs/ux/commands-page.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandGroup {
    All,
    /// Done and confirmed.
    Done,
    /// Failed, took too long and dropped.
    NeedsLook,
}

impl CommandGroup {
    /// The group's condition on `outcome`. Needs a look also holds an outcome this build does
    /// not know.
    fn condition(self) -> &'static str {
        match self {
            CommandGroup::All => "1",
            CommandGroup::Done => "outcome IN ('done', 'confirmed')",
            CommandGroup::NeedsLook => "outcome NOT IN ('done', 'confirmed', 'undone')",
        }
    }
}

/// A command as the command path hands it over when it ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCommand {
    /// The dictation it was spoken in, for its trace's stage bars.
    pub history_id: Option<i64>,
    /// What was said, the name stripped.
    pub said: Option<String>,
    /// The tool called, such as `add_tasks`.
    pub tool: String,
    /// Its plain label, such as "Task" or "GitHub issue".
    pub label: String,
    /// The main field, such as the task's title.
    pub field: Option<String>,
    /// The tool call's fields as JSON, for "Hyper understood" and Show details.
    pub fields: Option<String>,
    /// What the agent did, in order, in plain words (JSON array of strings): the details sheet's
    /// Steps (owner, 29 November 2026).
    pub steps: Option<String>,
    /// `local`, `outside`, `read` or `edit`.
    pub class: String,
    pub outcome: CommandOutcome,
    /// What the action made, when it made something with a link.
    pub link: Option<String>,
    /// The undo record (`task_actions::Undo` as JSON) of a local action. It carries the state
    /// the action wrote, so "Edited since" compares against what is stored, after a restart too.
    /// Undo is offered until the next local midnight in the history's zone.
    pub undo: Option<String>,
}

/// One row of the Commands page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRow {
    pub id: i64,
    pub started_ms: i64,
    pub history_id: Option<i64>,
    pub said: Option<String>,
    pub tool: String,
    pub label: String,
    pub field: Option<String>,
    pub class: String,
    /// `None` for an outcome a newer build wrote.
    pub outcome: Option<CommandOutcome>,
    pub link: Option<String>,
    /// Undo is offered now: a local action done or confirmed, not undone, before midnight.
    pub can_undo: bool,
    /// The tool call's fields as JSON (history on only).
    pub fields: Option<String>,
    /// The steps in plain words, as a JSON array (history on only).
    pub steps: Option<String>,
}

pub(super) fn create(db: &Connection) -> Result<(), Error> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS command_log (
            id INTEGER PRIMARY KEY,
            started_ms INTEGER NOT NULL,
            history_id INTEGER,
            said TEXT,
            tool TEXT NOT NULL,
            label TEXT NOT NULL,
            field TEXT,
            class TEXT NOT NULL,
            outcome TEXT NOT NULL,
            link TEXT,
            fields TEXT,
            steps TEXT,
            undo TEXT,
            undo_until_ms INTEGER NOT NULL DEFAULT 0,
            search TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS command_log_started ON command_log (started_ms, id);",
    )
    .map_err(|e| error(format!("creating the command log: {e}")))
}

const COLUMNS: &str = "id, started_ms, history_id, said, tool, label, field, class, outcome, \
     link, undo IS NOT NULL AND undo_until_ms > ?3 AND outcome IN ('done', 'confirmed'), \
     fields, steps";

/// A row of [`COLUMNS`] (`?3` is now, for Undo).
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<CommandRow> {
    Ok(CommandRow {
        id: r.get(0)?,
        started_ms: r.get(1)?,
        history_id: r.get(2)?,
        said: r.get(3)?,
        tool: r.get(4)?,
        label: r.get(5)?,
        field: r.get(6)?,
        class: r.get(7)?,
        outcome: CommandOutcome::parse(&r.get::<_, String>(8)?),
        link: r.get(9)?,
        can_undo: r.get(10)?,
        fields: r.get(11)?,
        steps: r.get(12)?,
    })
}

impl SqliteHistory {
    /// Logs a command when it ends (spec 27, R-28), and adds it to today's totals by outcome
    /// (spec 235, R-1): the one call at a command's end, so the page and Insights never disagree.
    /// With history off, the words, the field and the link are not kept (AC-8); the undo
    /// record is, until the next local midnight, and is dropped at the first write or cleanup
    /// after that (`cleanup_commands`).
    pub fn log_command(&mut self, command: NewCommand) -> Result<i64, Error> {
        let now = (self.now)();
        let keep_words = self.settings.enabled;
        let undo_until_ms = self.next_local_midnight_ms(now);
        let outcome = command.outcome;
        let search = fold(&format!(
            "{} {} {}",
            command
                .said
                .as_deref()
                .filter(|_| keep_words)
                .unwrap_or_default(),
            command.label,
            command
                .field
                .as_deref()
                .filter(|_| keep_words)
                .unwrap_or_default()
        ));
        self.expire_undo(now)?;
        Self::sql(self.db.execute(
            "INSERT INTO command_log (started_ms, history_id, said, tool, label, field, class,
                 outcome, link, undo, undo_until_ms, fields, steps, search)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                now,
                command.history_id,
                command.said.filter(|_| keep_words),
                command.tool,
                command.label,
                command.field.filter(|_| keep_words),
                command.class,
                CommandOutcome::as_str(command.outcome),
                command.link.filter(|_| keep_words),
                command.undo,
                undo_until_ms,
                command.fields.filter(|_| keep_words),
                command.steps.filter(|_| keep_words),
                search,
            ],
        ))?;
        let id = self.db.last_insert_rowid();
        self.record_command(outcome)?;
        Ok(id)
    }

    /// Commands newest first, older than `before`, in `group`, holding every word of `query`
    /// in what was said, the label or the field (ignoring case and accents), up to `limit`.
    /// `now_ms` decides whether Undo is still offered. The filter and the limit run in SQL, on
    /// a folded `search` column, so a page reads only its own rows.
    pub fn commands(
        &self,
        before: Option<(i64, i64)>,
        limit: usize,
        group: CommandGroup,
        query: &str,
        now_ms: i64,
    ) -> Result<Vec<CommandRow>, Error> {
        let (ms, id) = before.unwrap_or((i64::MAX, i64::MAX));
        let words: Vec<String> = fold(query)
            .split_whitespace()
            .map(|w| {
                let escaped = w
                    .replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_");
                format!("%{escaped}%")
            })
            .collect();
        let mut sql = format!(
            "SELECT {COLUMNS} FROM command_log
             WHERE (started_ms < ?1 OR (started_ms = ?1 AND id < ?2)) AND {}",
            group.condition()
        );
        for n in 0..words.len() {
            sql.push_str(&format!(" AND search LIKE ?{} ESCAPE '\\'", n + 5));
        }
        sql.push_str(" ORDER BY started_ms DESC, id DESC LIMIT ?4");
        let mut values: Vec<rusqlite::types::Value> = vec![
            ms.into(),
            id.into(),
            now_ms.into(),
            i64::try_from(limit).unwrap_or(i64::MAX).into(),
        ];
        values.extend(words.into_iter().map(rusqlite::types::Value::from));
        let mut statement = Self::sql(self.db.prepare(&sql))?;
        let rows = Self::sql(statement.query_map(rusqlite::params_from_iter(values), row))?;
        Self::sql(rows.collect())
    }

    /// One command, for the details sheet.
    pub fn command(&self, id: i64, now_ms: i64) -> Result<Option<CommandRow>, Error> {
        Self::sql(
            self.db
                .query_row(
                    &format!("SELECT {COLUMNS} FROM command_log WHERE id = ?1"),
                    params![id, 0, now_ms],
                    row,
                )
                .optional(),
        )
    }

    /// Takes a command's undo record while Undo is offered (before midnight, done or
    /// confirmed, not undone), clearing it in the database so it is used once: a second Undo,
    /// on this page or after a restart, finds nothing. Give it back with
    /// [`command_undo_back`](Self::command_undo_back) when the undo did not happen.
    pub fn take_command_undo(&mut self, id: i64, now_ms: i64) -> Result<Option<String>, Error> {
        let tx = Self::sql(
            self.db
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate),
        )?;
        let undo: Option<String> = Self::sql(
            tx.query_row(
                "SELECT undo FROM command_log WHERE id = ?1 AND undo IS NOT NULL
                 AND undo_until_ms > ?2 AND outcome IN ('done', 'confirmed')",
                params![id, now_ms],
                |r| r.get(0),
            )
            .optional(),
        )?;
        if undo.is_some() {
            Self::sql(tx.execute(
                "UPDATE command_log SET undo = NULL WHERE id = ?1",
                params![id],
            ))?;
        }
        Self::sql(tx.commit())?;
        Ok(undo)
    }

    /// Puts back an undo record taken for an undo that did not happen ("Edited since", or the
    /// task store failed), so the row offers Undo again until midnight.
    pub fn command_undo_back(&mut self, id: i64, undo: &str) -> Result<(), Error> {
        Self::sql(self.db.execute(
            "UPDATE command_log SET undo = ?2 WHERE id = ?1 AND undo IS NULL
             AND outcome IN ('done', 'confirmed')",
            params![id, undo],
        ))?;
        Ok(())
    }

    /// The command was undone: its row says so and offers Undo no more, and its count moves to
    /// Undone on the day it was given (spec 235, R-1).
    pub fn command_undone(&mut self, id: i64) -> Result<(), Error> {
        let found: Option<(i64, String)> = Self::sql(
            self.db
                .query_row(
                    "SELECT started_ms, outcome FROM command_log WHERE id = ?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional(),
        )?;
        let Some((started_ms, outcome)) = found else {
            return Ok(());
        };
        let Some(outcome) = CommandOutcome::parse(&outcome) else {
            return Ok(());
        };
        if outcome == CommandOutcome::Undone {
            return Ok(());
        }
        Self::sql(self.db.execute(
            "UPDATE command_log SET outcome = 'undone', undo = NULL WHERE id = ?1",
            params![id],
        ))?;
        self.move_command_count(started_ms, outcome, CommandOutcome::Undone)
    }

    /// Deletes one command's row.
    pub fn delete_command(&mut self, id: i64) -> Result<(), Error> {
        Self::sql(
            self.db
                .execute("DELETE FROM command_log WHERE id = ?1", params![id]),
        )?;
        Ok(())
    }

    /// **Clear history**'s part: every command's row.
    pub(super) fn clear_commands(&mut self) -> Result<(), Error> {
        Self::sql(self.db.execute("DELETE FROM command_log", []))?;
        Ok(())
    }

    /// Drops every undo record past its midnight, in every mode: with history off it holds task
    /// titles, so it is kept no longer than Undo is offered (AC-8).
    fn expire_undo(&mut self, now: i64) -> Result<(), Error> {
        Self::sql(self.db.execute(
            "UPDATE command_log SET undo = NULL WHERE undo IS NOT NULL AND undo_until_ms <= ?1",
            params![now],
        ))?;
        Ok(())
    }

    /// The command log's part of the cleanup: expired undo records go, and rows past the
    /// history's days (with history off, 30 days, as traces).
    pub(super) fn cleanup_commands(&mut self, now: i64) -> Result<(), Error> {
        self.expire_undo(now)?;
        let days = match (self.settings.enabled, self.settings.retention) {
            (true, Retention::Days(days)) => i64::from(days),
            (true, Retention::Unlimited) => return Ok(()),
            (false, _) => 30,
        };
        Self::sql(self.db.execute(
            "DELETE FROM command_log WHERE started_ms < ?1",
            params![now - days * DAY_MS],
        ))?;
        Ok(())
    }
}
