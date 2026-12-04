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
    /// The dictation's trace key: the stage bars come from that trace, never from whatever
    /// trace the history id points at later (review of PR 365).
    pub trace_key: Option<i64>,
    /// The row this command retried, for Retry from the page.
    pub retry_of: Option<i64>,
    /// The tracker account a confirmed ticket went to (`linear:work`), so the next ticket with
    /// no tracker named goes there too (spec 382 R-16b). With history off it is not kept, and
    /// there is no last tracker.
    pub account: Option<String>,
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
    pub trace_key: Option<i64>,
    pub retry_of: Option<i64>,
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
            undo_started_ms INTEGER,
            search TEXT NOT NULL DEFAULT '',
            trace_key INTEGER,
            retry_of INTEGER,
            account TEXT
        );
        CREATE INDEX IF NOT EXISTS command_log_started ON command_log (started_ms, id);",
    )
    .map_err(|e| error(format!("creating the command log: {e}")))?;
    // Additive: a log from before these columns gets them (review of PR 365).
    // `account`: spec 382 slice 5, the tracker account of a confirmed ticket (R-16b).
    for (column, kind) in [
        ("trace_key", "INTEGER"),
        ("retry_of", "INTEGER"),
        ("account", "TEXT"),
    ] {
        let has: bool = db
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('command_log') WHERE name = ?1",
                [column],
                |r| r.get::<_, i64>(0),
            )
            .map_err(|e| error(format!("creating the command log: {e}")))?
            > 0;
        if !has {
            db.execute_batch(&format!(
                "ALTER TABLE command_log ADD COLUMN {column} {kind}"
            ))
            .map_err(|e| error(format!("creating the command log: {e}")))?;
        }
    }
    Ok(())
}

const COLUMNS: &str = "id, started_ms, history_id, said, tool, label, field, class, outcome, \
     link, undo IS NOT NULL, fields, steps, \
     undo_until_ms > ?3 AND outcome IN ('done', 'confirmed'), trace_key, retry_of";

/// How an Undo from the page ended, for [`SqliteHistory::end_command_undo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoEnd {
    /// The tasks were put back: the row says Undone and its count moves.
    Undone,
    /// "Undo anyway" found nothing it may change: the record goes, the outcome stays.
    NothingLeft,
    /// Edited since, or the task store failed: the record stays for another try.
    Kept,
}

/// What [`SqliteHistory::begin_command_undo`] hands out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoTake {
    pub record: String,
    /// An earlier Undo of this row began and never ended (the app quit between the two
    /// stores): run it with force, and count a run that changes nothing as undone.
    pub retry: bool,
}

/// An Undo that began less than this long ago is still running: a second one waits.
const UNDO_LEASE_MS: i64 = 60_000;

/// A row of [`COLUMNS`] (`?3` is now, for Undo), and whether Undo's window is open.
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<(CommandRow, bool)> {
    let window: bool = r.get(13)?;
    let row = CommandRow {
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
        can_undo: r.get::<_, bool>(10)? && window,
        fields: r.get(11)?,
        steps: r.get(12)?,
        trace_key: r.get(14)?,
        retry_of: r.get(15)?,
    };
    Ok((row, window))
}

impl SqliteHistory {
    /// Logs a command when it ends (spec 27, R-28), and adds it to today's totals by outcome
    /// (spec 235, R-1): the one call at a command's end, so the page and Insights never disagree.
    /// With history off, nothing of the words reaches the disk (spec 27 AC-13, page AC-8): not
    /// the words, the field, the fields, the steps or the link, and the undo record is held in
    /// memory only, until midnight or until the app quits.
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
        // One transaction: the expiry, the row and the day's count go in together or not at
        // all, so the page and Insights never disagree (review of PR 365).
        Self::sql(self.db.execute_batch("BEGIN IMMEDIATE"))?;
        let written = self.write_command(command, now, undo_until_ms, keep_words, search, outcome);
        match written {
            Ok((id, held)) => {
                Self::sql(self.db.execute_batch("COMMIT"))?;
                if let Some(undo) = held {
                    self.held_undo.insert(id, (undo, undo_until_ms));
                }
                Ok(id)
            }
            Err(e) => {
                let _ = self.db.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }

    /// The writes of [`log_command`](Self::log_command), inside its transaction. Returns the row
    /// and, with history off, the undo record to hold in memory once it commits.
    fn write_command(
        &mut self,
        command: NewCommand,
        now: i64,
        undo_until_ms: i64,
        keep_words: bool,
        search: String,
        outcome: CommandOutcome,
    ) -> Result<(i64, Option<String>), Error> {
        self.expire_undo(now)?;
        Self::sql(self.db.execute(
            "INSERT INTO command_log (started_ms, history_id, said, tool, label, field, class,
                 outcome, link, undo, undo_until_ms, fields, steps, search, trace_key, retry_of,
                 account)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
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
                command.undo.as_ref().filter(|_| keep_words),
                undo_until_ms,
                command.fields.filter(|_| keep_words),
                command.steps.filter(|_| keep_words),
                search,
                command.trace_key,
                command.retry_of,
                command.account.filter(|_| keep_words),
            ],
        ))?;
        let id = self.db.last_insert_rowid();
        self.record_command(outcome)?;
        Ok((id, command.undo.filter(|_| !keep_words)))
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
        let rows: Vec<(CommandRow, bool)> = Self::sql(rows.collect())?;
        Ok(rows.into_iter().map(|r| self.with_held(r)).collect())
    }

    /// The tracker account of the newest ticket that ended confirmed (spec 382 R-16b): "last
    /// used". `None` with history off, or when no such row is left (none made yet, aged out or
    /// deleted). Esc, a refused write and a timeout end otherwise, so they never change it.
    pub fn last_ticket_account(&self, tool: &str) -> Result<Option<String>, Error> {
        if !self.settings.enabled {
            return Ok(None);
        }
        Self::sql(
            self.db
                .query_row(
                    "SELECT account FROM command_log
                     WHERE tool = ?1 AND outcome = 'confirmed' AND account IS NOT NULL
                     ORDER BY started_ms DESC, id DESC LIMIT 1",
                    [tool],
                    |r| r.get::<_, String>(0),
                )
                .optional(),
        )
    }

    /// A row's Undo, counting a record held in memory with history off.
    fn with_held(&self, (mut row, window): (CommandRow, bool)) -> CommandRow {
        row.can_undo |= window && self.held_undo.contains_key(&row.id);
        row
    }

    /// One command, for the details sheet.
    pub fn command(&self, id: i64, now_ms: i64) -> Result<Option<CommandRow>, Error> {
        let found = Self::sql(
            self.db
                .query_row(
                    &format!("SELECT {COLUMNS} FROM command_log WHERE id = ?1"),
                    params![id, 0, now_ms],
                    row,
                )
                .optional(),
        )?;
        Ok(found.map(|r| self.with_held(r)))
    }

    /// Begins an Undo from the page (mark, then apply, then end): while Undo is offered
    /// (before midnight, done or confirmed, a record kept), marks the row as undoing and hands
    /// out its record. The record stays until [`end_command_undo`](Self::end_command_undo), so
    /// a quit between this database and the task store loses nothing, and the next Undo sees
    /// the mark and retries (`retry`). A second Undo while one runs finds nothing.
    pub fn begin_command_undo(&mut self, id: i64, now_ms: i64) -> Result<Option<UndoTake>, Error> {
        let tx = Self::sql(
            self.db
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate),
        )?;
        let found: Option<(Option<String>, Option<i64>)> = Self::sql(
            tx.query_row(
                "SELECT undo, undo_started_ms FROM command_log WHERE id = ?1
                 AND undo_until_ms > ?2 AND outcome IN ('done', 'confirmed')",
                params![id, now_ms],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional(),
        )?;
        let Some((stored, started)) = found else {
            return Ok(None);
        };
        let Some(record) = stored.or_else(|| self.held_undo.get(&id).map(|(r, _)| r.clone()))
        else {
            return Ok(None);
        };
        if started.is_some_and(|ms| now_ms - ms < UNDO_LEASE_MS) {
            return Ok(None);
        }
        Self::sql(tx.execute(
            "UPDATE command_log SET undo_started_ms = ?2 WHERE id = ?1",
            params![id, now_ms],
        ))?;
        Self::sql(tx.commit())?;
        Ok(Some(UndoTake {
            record,
            retry: started.is_some(),
        }))
    }

    /// Ends an Undo begun with [`begin_command_undo`](Self::begin_command_undo). Undone marks
    /// the row, drops its record and moves its count to Undone on the day it was given (spec
    /// 235, R-1); Nothing left drops the record and keeps the outcome; Kept only clears the
    /// mark.
    pub fn end_command_undo(&mut self, id: i64, end: UndoEnd) -> Result<(), Error> {
        match end {
            UndoEnd::Kept => {
                Self::sql(self.db.execute(
                    "UPDATE command_log SET undo_started_ms = NULL WHERE id = ?1",
                    params![id],
                ))?;
            }
            UndoEnd::NothingLeft => {
                self.held_undo.remove(&id);
                Self::sql(self.db.execute(
                    "UPDATE command_log SET undo = NULL, undo_started_ms = NULL WHERE id = ?1",
                    params![id],
                ))?;
            }
            UndoEnd::Undone => self.command_undone(id)?,
        }
        Ok(())
    }

    /// The command was undone (from the page, or ⌘Z on its card): its row says so and offers
    /// Undo no more, and its count moves to Undone on the day it was given (spec 235, R-1).
    pub fn command_undone(&mut self, id: i64) -> Result<(), Error> {
        self.held_undo.remove(&id);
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
        Self::sql(self.db.execute(
            "UPDATE command_log SET outcome = 'undone', undo = NULL, undo_started_ms = NULL
             WHERE id = ?1",
            params![id],
        ))?;
        match CommandOutcome::parse(&outcome) {
            Some(CommandOutcome::Undone) | None => Ok(()),
            Some(outcome) => self.move_command_count(started_ms, outcome, CommandOutcome::Undone),
        }
    }

    /// Deletes one command's row.
    pub fn delete_command(&mut self, id: i64) -> Result<(), Error> {
        self.held_undo.remove(&id);
        Self::sql(
            self.db
                .execute("DELETE FROM command_log WHERE id = ?1", params![id]),
        )?;
        Ok(())
    }

    /// **Clear history**'s part: every command's row.
    pub(super) fn clear_commands(&mut self) -> Result<(), Error> {
        self.held_undo.clear();
        Self::sql(self.db.execute("DELETE FROM command_log", []))?;
        Ok(())
    }

    /// Drops every undo record past its midnight, in every mode: with history off it holds task
    /// titles, so it is kept no longer than Undo is offered (AC-8).
    fn expire_undo(&mut self, now: i64) -> Result<(), Error> {
        self.held_undo.retain(|_, (_, until)| *until > now);
        Self::sql(self.db.execute(
            "UPDATE command_log SET undo = NULL WHERE undo IS NOT NULL AND undo_until_ms <= ?1",
            params![now],
        ))?;
        Ok(())
    }

    /// Drops the undo records past their midnight now; the app calls it at each local midnight
    /// (see [`next_undo_expiry_ms`](Self::next_undo_expiry_ms)), besides every open, write and
    /// cleanup.
    pub fn expire_command_undo(&mut self) -> Result<(), Error> {
        let now = (self.now)();
        self.expire_undo(now)
    }

    /// The next local midnight from now, in the history's zone: when undo records expire.
    pub fn next_undo_expiry_ms(&self) -> i64 {
        self.next_local_midnight_ms((self.now)())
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
