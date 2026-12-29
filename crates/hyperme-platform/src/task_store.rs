//! The task list on SQLite (specs/92-daily-tasks, design.md, "The store"): [`TaskStore`] on one
//! file, with the blocked-by links, the cycle check, the ready query, undo, mirror upserts and
//! the day log. Portable code: the app passes the path.
//!
//! WAL mode, so the cards' reads never wait for a write. The schema version lives in
//! `user_version`; each migration runs once, in a transaction. Days and due dates are local
//! civil dates as `YYYY-MM-DD` text, due times as `HH:MM`.
//!
//! What takes words away (a delete, a changed title, a sync that replaces) also empties the
//! write-ahead log: the words would stay in it (#1429, `deleted_words`).

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use hyperme_core::alerts::{self, PlanTime};
use hyperme_core::connectors::{AccountData, RequestLog, Usage};
use hyperme_core::health::{AccountStatusStore, ServerState, ServerStatus, ServerStatusStore};
use hyperme_core::knowledge::forget::Words;
use hyperme_core::people::Mailbox;
use hyperme_core::schedule::Schedule;
use hyperme_core::scheduler::{Job, JobKind, JobStatus, JobStore};
use hyperme_core::sync::{Event, EventStore, MailMeta, MailStore, Meeting};
use hyperme_core::tasks::{
    Due, Finish, NewTask, Reminder, RevertStep, Source, Status, Task, TaskError, TaskId, TaskStore,
    TaskUpdate, WeekdaySet,
};
use hyperme_core::traits::{Error, ErrorKind};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use time::{Date, Month, PlainDateTime, SignedDuration, Time, UtcDateTime, Weekday};

use crate::deleted_words::{self, empty_log_after};
use crate::holding;

/// One entry per schema version: entry n takes `user_version` from n to n + 1.
const MIGRATIONS: &[&str] = &[
    // 1: tasks, their links and the day log. The job table comes with the scheduler (slice 4).
    "CREATE TABLE task (
        id             INTEGER PRIMARY KEY,
        title          TEXT    NOT NULL,
        notes          TEXT,
        status         TEXT    NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'done', 'dropped')),
        day            TEXT,
        due_date       TEXT,
        due_time       TEXT,
        source         TEXT    NOT NULL DEFAULT 'hyperme',
        source_account TEXT,
        source_ref     TEXT,
        source_url     TEXT,
        created_at     INTEGER NOT NULL,
        arrived_day    TEXT    NOT NULL,
        rolled         INTEGER NOT NULL DEFAULT 0,
        finished_at    INTEGER,
        UNIQUE (source, source_account, source_ref)
    );
    CREATE TABLE task_block (
        blocked INTEGER NOT NULL REFERENCES task (id) ON DELETE CASCADE,
        blocker INTEGER NOT NULL REFERENCES task (id) ON DELETE CASCADE,
        PRIMARY KEY (blocked, blocker)
    ) WITHOUT ROWID;
    CREATE INDEX task_block_blocker ON task_block (blocker);
    CREATE INDEX task_open ON task (day, due_date) WHERE status = 'open';
    CREATE INDEX task_finished ON task (finished_at) WHERE status != 'open';
    CREATE TABLE day_log (
        day TEXT PRIMARY KEY,
        captured INTEGER NOT NULL DEFAULT 0, done INTEGER NOT NULL DEFAULT 0,
        moved INTEGER NOT NULL DEFAULT 0,    dropped INTEGER NOT NULL DEFAULT 0,
        morning_at INTEGER, evening_at INTEGER, closed_at INTEGER
    ) WITHOUT ROWID;",
    // 2: the scheduler's jobs (R-31). The schedule is text: `at HH:MM 1111100`,
    // `every 30` or `presence HH:MM HH:MM 1111100`, weekdays Monday first.
    "CREATE TABLE job (
        name         TEXT PRIMARY KEY,
        kind         TEXT NOT NULL,
        schedule     TEXT NOT NULL,
        enabled      INTEGER NOT NULL DEFAULT 1,
        catch_up_min INTEGER NOT NULL,
        allowlist    TEXT,
        prompt       TEXT,
        last_run     INTEGER,
        last_status  TEXT,
        fails_today  INTEGER NOT NULL DEFAULT 0,
        fails_day    TEXT
    ) WITHOUT ROWID;",
    // 3: the connector request counter (specs/97-google-connectors, design.md, "Storage").
    "CREATE TABLE connector_requests (
        account TEXT    NOT NULL,
        day     TEXT    NOT NULL,
        server  TEXT    NOT NULL,
        calls   INTEGER NOT NULL DEFAULT 0,
        units   INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (account, day, server)
    ) WITHOUT ROWID;",
    // 4: the calendar cache (specs/97-google-connectors, design.md, "Storage"). Times are
    // Unix seconds, UTC.
    "CREATE TABLE events (
        account   TEXT    NOT NULL,
        id        TEXT    NOT NULL,
        calendar  TEXT,
        title     TEXT    NOT NULL,
        starts_at INTEGER NOT NULL,
        ends_at   INTEGER NOT NULL,
        all_day   INTEGER NOT NULL DEFAULT 0,
        url       TEXT,
        status    TEXT,
        PRIMARY KEY (account, id)
    ) WITHOUT ROWID;
    CREATE INDEX events_start ON events (starts_at);",
    // 5: inbox metadata (specs/97-google-connectors, design.md, "Storage"): never a body
    // (R-18). Labels are one per line; received_at is Unix seconds, UTC.
    "CREATE TABLE mail_meta (
        account     TEXT    NOT NULL,
        id          TEXT    NOT NULL,
        subject     TEXT    NOT NULL,
        sender      TEXT    NOT NULL,
        snippet     TEXT    NOT NULL,
        received_at INTEGER NOT NULL,
        labels      TEXT    NOT NULL,
        to_answer   INTEGER NOT NULL,
        PRIMARY KEY (account, id)
    ) WITHOUT ROWID;",
    // 6: accounts waiting for a new sign-in (specs/97-google-connectors, R-10).
    "CREATE TABLE connector_sign_in (
        account TEXT    PRIMARY KEY,
        since   INTEGER NOT NULL
    ) WITHOUT ROWID;",
    // 7: the last time the user saw Today, which clears "new" (specs/92-daily-tasks, R-21).
    "ALTER TABLE day_log ADD COLUMN seen_at INTEGER;",
    // 8: why a connector server waits for the user, its once-a-day pull and alert, and what its
    // last pull held back (specs/166-gmail-approvals, R-8, R-15 to R-17). Days are local dates.
    "CREATE TABLE connector_server_status (
        account    TEXT    NOT NULL,
        server     TEXT    NOT NULL,
        state      TEXT,
        last_try   TEXT,
        last_alert TEXT,
        held_back  INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (account, server)
    ) WITHOUT ROWID;",
    // 9: a task saved by voice while offline, to check its date (specs/27-voice-commands, R-22).
    "ALTER TABLE task ADD COLUMN check_date INTEGER NOT NULL DEFAULT 0;",
    // 10: people data for the people index after 1.0 (#353). A mail sender's address and display
    // name apart: old rows are copied with their sender text in `sender_name`, then split by
    // `Mailbox::parse` in the same transaction (`split_old_senders`), so there is one parser. An
    // event's organiser and attendees, address and name apart, in the answer's order, gone with
    // their event.
    "CREATE TABLE mail_meta_new (
        account        TEXT    NOT NULL,
        id             TEXT    NOT NULL,
        subject        TEXT    NOT NULL,
        sender_address TEXT,
        sender_name    TEXT,
        snippet        TEXT    NOT NULL,
        received_at    INTEGER NOT NULL,
        labels         TEXT    NOT NULL,
        to_answer      INTEGER NOT NULL,
        PRIMARY KEY (account, id)
    ) WITHOUT ROWID;
    INSERT INTO mail_meta_new
        (account, id, subject, sender_address, sender_name, snippet, received_at, labels, to_answer)
    SELECT account, id, subject, NULL, sender, snippet, received_at, labels, to_answer
    FROM mail_meta;
    DROP TABLE mail_meta;
    ALTER TABLE mail_meta_new RENAME TO mail_meta;
    CREATE TABLE event_people (
        account  TEXT    NOT NULL,
        event_id TEXT    NOT NULL,
        role     TEXT    NOT NULL CHECK (role IN ('organizer', 'attendee')),
        position INTEGER NOT NULL,
        address  TEXT,
        name     TEXT,
        PRIMARY KEY (account, event_id, role, position),
        FOREIGN KEY (account, event_id) REFERENCES events (account, id) ON DELETE CASCADE
    ) WITHOUT ROWID;",
    // 11: the untrusted mark on a mirror (#389): its title reaches a model only as data. GitHub
    // mirrors already stored (source `issues`, the GitHub preset's server) are marked now, so
    // they are wrapped before their next pull marks them.
    "ALTER TABLE task ADD COLUMN source_untrusted INTEGER NOT NULL DEFAULT 0;
    UPDATE task SET source_untrusted = 1 WHERE source = 'issues';",
    // 12: the Calendar's tasks of a range, open or done (specs/232-calendar, R-12; #474).
    // Only adds an index: no row changes.
    "CREATE INDEX IF NOT EXISTS task_day_due ON task (day, due_date);",
    // 13: GitHub mirrors keyed by their link (#475): `search_issues` no longer sends the
    // numeric issue id the key was. Each GitHub mirror (source `issues`, a github.com link)
    // still keyed by a number takes its stored link as its key, in place, open or finished, so
    // the next pull updates the same task and keeps its day and blockers. Never two tasks with
    // one key, none removed: a row whose link is already some task's key keeps its old key, and
    // of several number-keyed rows of one account with the same link only one takes it (the
    // open one, else the newest); the others keep their old keys.
    "UPDATE task SET source_ref = source_url
     WHERE source = 'issues'
       AND source_url LIKE 'https://github.com/%/issues/%'
       AND source_ref <> '' AND source_ref NOT GLOB '*[^0-9]*'
       AND NOT EXISTS (
           SELECT 1 FROM task AS other
           WHERE other.source = task.source
             AND other.source_account IS task.source_account
             AND other.source_ref = task.source_url
       )
       AND NOT EXISTS (
           SELECT 1 FROM task AS twin
           WHERE twin.source = task.source
             AND twin.source_account IS task.source_account
             AND twin.source_url = task.source_url
             AND twin.id <> task.id
             AND twin.source_ref <> '' AND twin.source_ref NOT GLOB '*[^0-9]*'
             AND ((twin.status = 'open') > (task.status = 'open')
                  OR ((twin.status = 'open') = (task.status = 'open') AND twin.id > task.id))
       );",
    // 14: why a task closed (issues #749, #703): 1 when its item left the source's list (the
    // mail left the inbox), so it may open again when the item comes back; 0 when the user
    // closed it, here or at the source (a reply), or it is open. Tasks closed before this read
    // as 0: never reopened.
    "ALTER TABLE task ADD COLUMN closed_by_source INTEGER NOT NULL DEFAULT 0;",
    // 15: mail threads the quick panel's Not now hid (spec 1049, 5.6): each with the time of its
    // last message then (Unix seconds, UTC) and its mark (its last sender and text), so a newer
    // message shows it again. `IF NOT EXISTS`: the tests that rebuild an older schema leave this
    // table in place.
    "CREATE TABLE IF NOT EXISTS mail_not_now (
        account     TEXT    NOT NULL,
        thread      TEXT    NOT NULL,
        received_at INTEGER NOT NULL,
        mark        TEXT    NOT NULL DEFAULT '',
        PRIMARY KEY (account, thread)
    ) WITHOUT ROWID;",
    // 16: the moments HyperMe speaks up at (specs/1291-alerts, section 5): when, until when, and
    // whether each is open, answered or let go. Times are Unix ms, UTC; no title is copied here.
    // `IF NOT EXISTS`, as in 15.
    "CREATE TABLE IF NOT EXISTS alert (
        key       TEXT    PRIMARY KEY,
        at        INTEGER NOT NULL,
        until     INTEGER,
        state     TEXT    NOT NULL,
        closed_at INTEGER
    ) WITHOUT ROWID;",
    // 17: when a put-off to-do comes back (specs/1291-alerts, section 5): the instant (Unix ms, UTC)
    // and, unless it was given as a length, the local day and hour it was given as
    // (`YYYY-MM-DDTHH:MM`).
    "ALTER TABLE task ADD COLUMN remind_at INTEGER;
    ALTER TABLE task ADD COLUMN remind_local TEXT;",
    // 18: what says when an event alerts, and whether (specs/1291-alerts, section 5): the minutes of
    // its pop-up reminders, by commas (NULL when Google did not say, empty for none), the account's
    // own answer to it and its type, as Google words them.
    "ALTER TABLE events ADD COLUMN popups TEXT;
    ALTER TABLE events ADD COLUMN response TEXT;
    ALTER TABLE events ADD COLUMN kind TEXT;",
    // 19: meetings (specs/1293-meetings, section 5; `meeting_store.rs`). The whole form at once,
    // so that the knowledge base reads it with no migration. AUTOINCREMENT: an id that others
    // point at is never used again. `erased`: 1 blanked when the user forgot it, 2 blank since it
    // was read, over such a stretch. `owner_said`: a name in the words that is nobody on the list.
    // `owner_by`: `user` when he made the line his. `left_out`: lines of the notes that the text
    // does not hold. `meeting_side`: what a reading found on each side, and as reading 0 the last
    // try that gave none. `meeting_gap`: when a side was lost while it was recorded. `not_read`:
    // why the last try to read gave no reading. `tried_language`: the language of that try.
    // `meeting_sweep`: a row while deleted words may still be in the file's unused space.
    // `IF NOT EXISTS`: as in 15. A later migration that makes `task` anew turns `foreign_keys` off
    // first, or every `meeting_item.task` is lost.
    "CREATE TABLE IF NOT EXISTS meeting (
        id             TEXT    PRIMARY KEY,
        started_ms     INTEGER NOT NULL,
        utc_offset_min INTEGER NOT NULL,
        ended_ms       INTEGER,
        started_by     TEXT    NOT NULL,
        language       TEXT    NOT NULL,
        cleanup        TEXT    NOT NULL,
        named_provider TEXT,
        named_endpoint TEXT,
        title          TEXT,
        title_by       TEXT,
        reading        INTEGER,
        not_read       TEXT,
        tried_language TEXT,
        to_delete_ms   INTEGER,
        sound          TEXT    NOT NULL DEFAULT 'kept',
        revision       INTEGER NOT NULL DEFAULT 0,
        guests_partial INTEGER NOT NULL DEFAULT 0,
        event_account  TEXT,
        event_id       TEXT,
        event_series   TEXT,
        event_title    TEXT,
        event_start    INTEGER,
        event_end      INTEGER
    );
    CREATE INDEX IF NOT EXISTS meeting_started ON meeting (started_ms);
    CREATE TABLE IF NOT EXISTS meeting_person (
        id       INTEGER PRIMARY KEY AUTOINCREMENT,
        meeting  TEXT    NOT NULL REFERENCES meeting (id) ON DELETE CASCADE,
        name     TEXT,
        address  TEXT,
        is_user  INTEGER NOT NULL DEFAULT 0,
        role     TEXT,
        answer   TEXT,
        presence TEXT    NOT NULL
    );
    CREATE INDEX IF NOT EXISTS meeting_person_meeting ON meeting_person (meeting);
    CREATE TABLE IF NOT EXISTS meeting_reading (
        meeting  TEXT    NOT NULL REFERENCES meeting (id) ON DELETE CASCADE,
        number   INTEGER NOT NULL,
        language TEXT    NOT NULL,
        model    TEXT    NOT NULL,
        made_ms  INTEGER NOT NULL,
        PRIMARY KEY (meeting, number)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS meeting_side (
        meeting TEXT    NOT NULL REFERENCES meeting (id) ON DELETE CASCADE,
        reading INTEGER NOT NULL,
        side    TEXT    NOT NULL,
        had     TEXT    NOT NULL,
        PRIMARY KEY (meeting, reading, side)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS meeting_gap (
        id      INTEGER PRIMARY KEY,
        meeting TEXT    NOT NULL REFERENCES meeting (id) ON DELETE CASCADE,
        side    TEXT    NOT NULL,
        from_ms INTEGER NOT NULL,
        to_ms   INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS meeting_gap_meeting ON meeting_gap (meeting);
    CREATE TABLE IF NOT EXISTS meeting_turn (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        meeting   TEXT    NOT NULL REFERENCES meeting (id) ON DELETE CASCADE,
        reading   INTEGER NOT NULL,
        position  INTEGER NOT NULL,
        side      TEXT    NOT NULL,
        speaker   TEXT,
        start_ms  INTEGER NOT NULL,
        end_ms    INTEGER NOT NULL,
        language  TEXT    NOT NULL,
        raw       TEXT    NOT NULL,
        cleaned   TEXT,
        corrected TEXT,
        erased    INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX IF NOT EXISTS meeting_turn_reading ON meeting_turn (meeting, reading, start_ms);
    CREATE TABLE IF NOT EXISTS meeting_item (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        meeting   TEXT    NOT NULL REFERENCES meeting (id) ON DELETE CASCADE,
        kind      TEXT    NOT NULL,
        text      TEXT    NOT NULL,
        language  TEXT    NOT NULL,
        owner     INTEGER REFERENCES meeting_person (id) ON DELETE SET NULL,
        recipient INTEGER REFERENCES meeting_person (id) ON DELETE SET NULL,
        owner_said     TEXT,
        owner_by       TEXT,
        recipient_said TEXT,
        due_said  TEXT,
        due_day   TEXT,
        notes_run INTEGER NOT NULL,
        state     TEXT    NOT NULL DEFAULT 'proposed',
        task      INTEGER REFERENCES task (id) ON DELETE SET NULL,
        ticket    TEXT
    );
    CREATE INDEX IF NOT EXISTS meeting_item_meeting ON meeting_item (meeting);
    CREATE INDEX IF NOT EXISTS meeting_item_task ON meeting_item (task);
    CREATE INDEX IF NOT EXISTS meeting_item_owner ON meeting_item (owner);
    CREATE INDEX IF NOT EXISTS meeting_item_recipient ON meeting_item (recipient);
    CREATE TABLE IF NOT EXISTS meeting_quote (
        id         INTEGER PRIMARY KEY,
        item       INTEGER NOT NULL REFERENCES meeting_item (id) ON DELETE CASCADE,
        turn       INTEGER NOT NULL REFERENCES meeting_turn (id) ON DELETE CASCADE,
        words      TEXT,
        words_from TEXT
    );
    CREATE INDEX IF NOT EXISTS meeting_quote_item ON meeting_quote (item);
    CREATE INDEX IF NOT EXISTS meeting_quote_turn ON meeting_quote (turn);
    CREATE TABLE IF NOT EXISTS meeting_step (
        meeting          TEXT    NOT NULL REFERENCES meeting (id) ON DELETE CASCADE,
        step             TEXT    NOT NULL,
        state            TEXT    NOT NULL,
        service          TEXT    NOT NULL DEFAULT '',
        model            TEXT    NOT NULL DEFAULT '',
        at_ms            INTEGER,
        reading          INTEGER,
        run              INTEGER NOT NULL DEFAULT 0,
        from_older_words INTEGER NOT NULL DEFAULT 0,
        by_itself        INTEGER NOT NULL DEFAULT 0,
        left_out         INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (meeting, step)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS meeting_gone (
        id         TEXT    PRIMARY KEY,
        deleted_ms INTEGER NOT NULL
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS meeting_sweep (id INTEGER PRIMARY KEY);",
    // 20: 1 while the question of Stop and delete has no answer (specs/1293-meetings, R-21;
    // #1490). Meetings from before this read as 0: nothing to ask.
    "ALTER TABLE meeting ADD COLUMN asked_delete INTEGER NOT NULL DEFAULT 0;",
    // 21: when "Pause alerts for 1 hour" ends (specs/1291-alerts, R-61), Unix ms, UTC: one row
    // once a pause was asked for, none after Resume. `IF NOT EXISTS`, as in 15.
    "CREATE TABLE IF NOT EXISTS alert_pause (
        id    INTEGER PRIMARY KEY CHECK (id = 1),
        until INTEGER NOT NULL
    );",
];

/// The schema version whose migration leaves old senders whole in `sender_name`, to be split.
const SPLIT_SENDERS_AT: usize = 10;

/// Splits each old sender text, left whole in `sender_name` by migration 10, into address and
/// display name with the same parser the mail pull uses (#353).
fn split_old_senders(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    let rows: Vec<(String, String, Option<String>)> = tx
        .prepare("SELECT account, id, sender_name FROM mail_meta")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut update = tx.prepare(
        "UPDATE mail_meta SET sender_address = ?3, sender_name = ?4 WHERE account = ?1 AND id = ?2",
    )?;
    for (account, id, sender) in rows {
        let mailbox = Mailbox::parse(sender.as_deref().unwrap_or_default());
        update.execute(params![account, id, mailbox.address, mailbox.name])?;
    }
    Ok(())
}

const TASK_COLUMNS: &str = "id, title, notes, status, day, due_date, due_time, source, \
     source_account, source_ref, source_url, created_at, arrived_day, rolled, finished_at, \
     check_date, source_untrusted, remind_at, remind_local";

/// The ids a snapshot needs: open tasks that belong to the day (?1) at this time (?3), tasks
/// finished since day start (?2), and the blockers of those. The rule for the open ones is
/// `belongs_to` in `hyperme_core::tasks`; a test compares the two.
const WANTED: &str = "WITH today(id) AS (
        SELECT id FROM task
        WHERE (status = 'open'
               AND CASE WHEN remind_at IS NOT NULL THEN remind_at <= ?3
                        ELSE day <= ?1 OR due_date <= ?1
                             OR (day IS NULL AND (arrived_day = ?1 OR due_date IS NULL)) END)
           OR (status != 'open' AND finished_at >= ?2)
    ),
    wanted(id) AS (
        SELECT id FROM today
        UNION SELECT blocker FROM task_block WHERE blocked IN (SELECT id FROM today)
    )";

/// A counter of the day log (R-29).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayCounter {
    Captured,
    Done,
    Moved,
    Dropped,
}

impl DayCounter {
    fn column(self) -> &'static str {
        match self {
            DayCounter::Captured => "captured",
            DayCounter::Done => "done",
            DayCounter::Moved => "moved",
            DayCounter::Dropped => "dropped",
        }
    }
}

/// One day's line of the day log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DayLog {
    pub captured: u32,
    pub done: u32,
    pub moved: u32,
    pub dropped: u32,
}

/// The task list in one SQLite file.
pub struct SqliteTaskStore {
    db: Mutex<Connection>,
    /// The time and zone alerts are planned by, once the app gave them
    /// ([`SqliteTaskStore::plan_alerts_by`]).
    plan_time: OnceLock<Arc<dyn PlanTime>>,
    /// Alerts that left the screen and could not be written: each plan counts them until one has
    /// written them.
    closings: Mutex<Vec<Closing>>,
    /// What Settings says of alerts ([`SqliteTaskStore::plan_by_rules`]).
    alert_rules: Mutex<alerts::Rules>,
    /// While on, every read and write fails ([`SqliteTaskStore::rig_fail_calls`]).
    #[cfg(feature = "rig")]
    fails: std::sync::atomic::AtomicBool,
}

/// What a failing store reads and writes in place of its file: a database with no table, so each
/// statement is refused by SQLite itself, as with a damaged file (a rig build only).
#[cfg(feature = "rig")]
static RIG_BROKEN: std::sync::LazyLock<Mutex<Connection>> = std::sync::LazyLock::new(|| {
    Mutex::new(Connection::open_in_memory().expect("a database in memory"))
});

impl fmt::Debug for SqliteTaskStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SqliteTaskStore").finish_non_exhaustive()
    }
}

fn store_error(what: impl fmt::Display) -> TaskError {
    TaskError::Store(Error {
        kind: ErrorKind::Device,
        message: format!("tasks: {what}"),
    })
}

fn sql<T>(result: rusqlite::Result<T>) -> Result<T, TaskError> {
    result.map_err(store_error)
}

pub(crate) fn date_text(d: Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day())
}

fn time_text(t: Time) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

pub(crate) fn parse_date(text: &str) -> Result<Date, TaskError> {
    let bad = || store_error(format!("bad date {text:?}"));
    let mut parts = text.splitn(3, '-');
    let mut next = || parts.next().ok_or_else(bad);
    let year: i32 = next()?.parse().map_err(|_| bad())?;
    let month: u8 = next()?.parse().map_err(|_| bad())?;
    let day: u8 = next()?.parse().map_err(|_| bad())?;
    let month = Month::try_from(month).map_err(|_| bad())?;
    Date::from_calendar_date(year, month, day).map_err(|_| bad())
}

fn local_text(at: PlainDateTime) -> String {
    format!("{}T{}", date_text(at.date()), time_text(at.time()))
}

fn parse_local(text: &str) -> Result<PlainDateTime, TaskError> {
    let (date, time) = text
        .split_once('T')
        .ok_or_else(|| store_error(format!("bad day and hour {text:?}")))?;
    Ok(parse_date(date)?.with_time(parse_time(time)?))
}

fn parse_time(text: &str) -> Result<Time, TaskError> {
    let bad = || store_error(format!("bad time {text:?}"));
    let (h, m) = text.split_once(':').ok_or_else(bad)?;
    let h: u8 = h.parse().map_err(|_| bad())?;
    let m: u8 = m.parse().map_err(|_| bad())?;
    Time::from_hms(h, m, 0).map_err(|_| bad())
}

fn status_text(status: Status) -> &'static str {
    match status {
        Status::Open => "open",
        Status::Done => "done",
        Status::Dropped => "dropped",
    }
}

/// The source columns: name, account, reference, link, untrusted mark.
type SourceColumns<'a> = (
    &'a str,
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
    bool,
);

fn source_columns(source: &Source) -> SourceColumns<'_> {
    match source {
        Source::HyperMe => ("hyperme", None, None, None, false),
        Source::Mirror {
            name,
            account,
            reference,
            url,
            untrusted,
        } => (
            name,
            account.as_deref(),
            Some(reference.as_str()),
            url.as_deref(),
            *untrusted,
        ),
    }
}

/// A task from a row of [`TASK_COLUMNS`]. The outer error is SQLite's; the inner one a value
/// that does not parse. Text columns that become a status, a date or a time are read in
/// place, not copied: with 10,000 rows (spec 232, AC-11) that saves about 2 ms (#474).
fn task_from_row(row: &Row<'_>) -> rusqlite::Result<Result<Task, TaskError>> {
    // A conversion error names its column, as `Row::get` does.
    let failed = |i: usize, kind: rusqlite::types::Type| {
        move |e| rusqlite::Error::FromSqlConversionFailure(i, kind, Box::new(e))
    };
    let text = |i: usize| {
        let value = row.get_ref(i)?;
        value.as_str().map_err(failed(i, value.data_type()))
    };
    let optional_text = |i: usize| {
        let value = row.get_ref(i)?;
        value.as_str_or_null().map_err(failed(i, value.data_type()))
    };
    let (status, day, due_date, due_time, source, arrived_day, remind_local) = (
        text(3)?,
        optional_text(4)?,
        optional_text(5)?,
        optional_text(6)?,
        text(7)?,
        text(12)?,
        optional_text(18)?,
    );
    let remind_at: Option<i64> = row.get(17)?;
    let parsed = (|| {
        let status = match status {
            "open" => Status::Open,
            "done" => Status::Done,
            "dropped" => Status::Dropped,
            other => return Err(store_error(format!("bad status {other:?}"))),
        };
        let due = match due_date {
            Some(date) => Some(Due {
                date: parse_date(date)?,
                time: due_time.map(parse_time).transpose()?,
            }),
            None => None,
        };
        Ok((
            status,
            day.map(parse_date).transpose()?,
            due,
            parse_date(arrived_day)?,
            match remind_at {
                Some(at) => Some(Reminder {
                    at,
                    local: remind_local.map(parse_local).transpose()?,
                }),
                None => None,
            },
        ))
    })();
    let (status, day, due, arrived_day, remind) = match parsed {
        Ok(parsed) => parsed,
        Err(e) => return Ok(Err(e)),
    };
    let source = if source == "hyperme" {
        Source::HyperMe
    } else {
        Source::Mirror {
            name: source.to_owned(),
            account: row.get(8)?,
            reference: row.get::<_, Option<String>>(9)?.unwrap_or_default(),
            url: row.get(10)?,
            untrusted: row.get(16)?,
        }
    };
    Ok(Ok(Task {
        id: row.get(0)?,
        title: row.get(1)?,
        notes: row.get(2)?,
        status,
        day,
        due,
        remind,
        source,
        created_at: row.get(11)?,
        arrived_day,
        rolled: row.get(13)?,
        finished_at: row.get(14)?,
        blocked_by: Vec::new(),
        check_date: row.get(15)?,
    }))
}

/// Every task a query of [`TASK_COLUMNS`] returns, in its order.
fn read_tasks(
    query: &mut rusqlite::Statement<'_>,
    params: impl rusqlite::Params,
) -> Result<Vec<Task>, TaskError> {
    sql(query.query_map(params, task_from_row))?
        .map(|row| sql(row)?)
        .collect()
}

/// One task by id, without its blockers.
fn read_task(db: &Connection, id: TaskId) -> Result<Option<Task>, TaskError> {
    sql(db
        .query_row(
            &format!("SELECT {TASK_COLUMNS} FROM task WHERE id = ?1"),
            [id],
            task_from_row,
        )
        .optional())?
    .transpose()
}

fn exists(db: &Connection, id: TaskId) -> Result<(), TaskError> {
    let found = sql(db
        .query_row("SELECT 1 FROM task WHERE id = ?1", [id], |_| Ok(()))
        .optional())?;
    found.ok_or(TaskError::NotFound(id))
}

/// Inserts a task and its links. Every blocker must exist.
pub(crate) fn insert(tx: &Transaction<'_>, task: &NewTask) -> Result<TaskId, TaskError> {
    for &blocker in &task.blocked_by {
        exists(tx, blocker)?;
    }
    let (source, account, reference, url, untrusted) = source_columns(&task.source);
    sql(tx.execute(
        "INSERT INTO task (title, notes, day, due_date, due_time, source, source_account,
                           source_ref, source_url, created_at, arrived_day, check_date,
                           source_untrusted)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            task.title,
            task.notes,
            task.day.map(date_text),
            task.due.map(|d| date_text(d.date)),
            task.due.and_then(|d| d.time).map(time_text),
            source,
            account,
            reference,
            url,
            task.created_at,
            date_text(task.arrived_day),
            task.check_date,
            untrusted,
        ],
    ))?;
    let id = tx.last_insert_rowid();
    for &blocker in &task.blocked_by {
        sql(tx.execute(
            "INSERT OR IGNORE INTO task_block (blocked, blocker) VALUES (?1, ?2)",
            params![id, blocker],
        ))?;
    }
    Ok(id)
}

/// Changes a task's fields inside a transaction.
fn update_in(tx: &Connection, id: TaskId, change: &TaskUpdate) -> Result<(), TaskError> {
    exists(tx, id)?;
    if let Some(title) = &change.title {
        sql(tx.execute(
            "UPDATE task SET title = ?2 WHERE id = ?1",
            params![id, title],
        ))?;
    }
    if let Some(notes) = &change.notes {
        sql(tx.execute(
            "UPDATE task SET notes = ?2 WHERE id = ?1",
            params![id, notes],
        ))?;
    }
    if let Some(day) = change.day {
        sql(tx.execute(
            "UPDATE task SET day = ?2 WHERE id = ?1",
            params![id, day.map(date_text)],
        ))?;
    }
    if let Some(due) = change.due {
        sql(tx.execute(
            "UPDATE task SET due_date = ?2, due_time = ?3 WHERE id = ?1",
            params![
                id,
                due.map(|d| date_text(d.date)),
                due.and_then(|d| d.time).map(time_text)
            ],
        ))?;
    }
    if let Some(remind) = change.remind {
        set_reminder(tx, id, remind)?;
        if let Some(reminder) = &remind {
            // Given again after it was closed, for a time still to come then, it alerts again. One
            // closed when it came stays closed: an undo that puts it back says nothing twice.
            sql(tx.execute(
                "DELETE FROM alert WHERE key = ?1 AND closed_at < ?2",
                params![alerts::reminder_key(id, reminder), reminder.at],
            ))?;
        }
    }
    if let Some(rolled) = change.rolled {
        sql(tx.execute(
            "UPDATE task SET rolled = ?2 WHERE id = ?1",
            params![id, rolled],
        ))?;
    }
    Ok(())
}

fn set_reminder(tx: &Connection, id: TaskId, remind: Option<Reminder>) -> Result<(), TaskError> {
    sql(tx.execute(
        "UPDATE task SET remind_at = ?2, remind_local = ?3 WHERE id = ?1",
        params![
            id,
            remind.map(|r| r.at),
            remind.and_then(|r| r.local).map(local_text)
        ],
    ))?;
    Ok(())
}

/// Deletes a task, its links and its alerts inside a transaction. The next task may get its id, so
/// an alert answered for this one must not silence that one's.
fn remove_in(tx: &Connection, id: TaskId) -> Result<(), TaskError> {
    sql(tx.execute(
        "DELETE FROM alert WHERE key GLOB 'task:' || ?1 || ':*'",
        [id],
    ))?;
    sql(tx.execute(
        "DELETE FROM task_block WHERE blocked = ?1 OR blocker = ?1",
        [id],
    ))?;
    if sql(tx.execute("DELETE FROM task WHERE id = ?1", [id]))? == 0 {
        return Err(TaskError::NotFound(id));
    }
    Ok(())
}

/// One task, open or finished, with its blockers (oldest first).
fn load(db: &Connection, id: TaskId) -> Result<Option<Task>, TaskError> {
    let Some(mut task) = read_task(db, id)? else {
        return Ok(None);
    };
    let mut links =
        sql(db.prepare("SELECT blocker FROM task_block WHERE blocked = ?1 ORDER BY blocker"))?;
    task.blocked_by = sql(sql(links.query_map([id], |r| r.get(0)))?.collect())?;
    Ok(Some(task))
}

/// An alert that left the screen: its key, how, and when.
type Closing = (String, alerts::State, UtcDateTime);

/// What a plan of the alerts was made from and what it left (specs/1291-alerts, section 5).
#[derive(Debug, Clone, Default)]
pub struct AlertPlan {
    /// Every open task.
    pub tasks: Vec<Task>,
    /// Every cached meeting still to end.
    pub meetings: Vec<Meeting>,
    pub rows: Vec<alerts::Row>,
}

fn alert_state_text(state: alerts::State) -> &'static str {
    match state {
        alerts::State::Open => "open",
        alerts::State::Answered => "answered",
        alerts::State::LetGo => "let go",
    }
}

fn alert_rows(db: &Connection) -> Result<Vec<alerts::Row>, TaskError> {
    type Raw = (String, i64, Option<i64>, String, Option<i64>);
    let mut query = sql(db.prepare("SELECT key, at, until, state, closed_at FROM alert"))?;
    let raw: Vec<Raw> = sql(sql(query.query_map([], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
    }))?
    .collect())?;
    raw.into_iter()
        .map(|(key, at, until, state, closed_at)| {
            Ok(alerts::Row {
                key,
                at: from_unix_ms(at)?,
                until: until.map(from_unix_ms).transpose()?,
                state: match state.as_str() {
                    "open" => alerts::State::Open,
                    "answered" => alerts::State::Answered,
                    "let go" => alerts::State::LetGo,
                    other => return Err(store_error(format!("unknown alert state {other}"))),
                },
                closed_at: closed_at.map(from_unix_ms).transpose()?,
            })
        })
        .collect()
}

/// Every open task with its blockers, oldest first.
fn open_tasks(db: &Connection) -> Result<Vec<Task>, TaskError> {
    let mut query = sql(db.prepare(&format!(
        "SELECT {TASK_COLUMNS} FROM task WHERE status = 'open' ORDER BY id"
    )))?;
    let mut tasks = read_tasks(&mut query, [])?;
    let mut links = sql(db.prepare(
        "SELECT blocked, blocker FROM task_block
             WHERE blocked IN (SELECT id FROM task WHERE status = 'open')
             ORDER BY blocked, blocker",
    ))?;
    let pairs: Vec<(TaskId, TaskId)> =
        sql(sql(links.query_map([], |r| Ok((r.get(0)?, r.get(1)?))))?.collect())?;
    let mut blocked_by: HashMap<TaskId, Vec<TaskId>> = HashMap::new();
    for (blocked, blocker) in pairs {
        blocked_by.entry(blocked).or_default().push(blocker);
    }
    for task in &mut tasks {
        task.blocked_by = blocked_by.remove(&task.id).unwrap_or_default();
    }
    Ok(tasks)
}

/// Writes down that the alert `key` was answered or let go, with every row that closes with it, or
/// none of them.
fn close_in(
    db: &mut Connection,
    key: &str,
    state: alerts::State,
    at: UtcDateTime,
    lead: SignedDuration,
) -> Result<(), TaskError> {
    let tx = sql(db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate))?;
    for row in alert_rows(&tx)? {
        if alerts::closes(&row, key, state, at, lead) {
            sql(tx.execute(
                "UPDATE alert SET state = ?2, closed_at = ?3 WHERE key = ?1",
                params![row.key, alert_state_text(state), unix_ms(at)],
            ))?;
        }
    }
    sql(tx.commit())
}

/// Closes what left the screen and plans the alerts again, inside the caller's transaction: the
/// moments wanted now against the rows, writing only the rows that change.
fn plan_in(
    tx: &Connection,
    closings: &[Closing],
    time: &dyn PlanTime,
    rules: &alerts::Rules,
) -> Result<AlertPlan, TaskError> {
    let now = time.plan_now();
    let before = alert_rows(tx)?;
    let mut rows = before.clone();
    for (key, state, at) in closings {
        rows = alerts::close(&rows, key, *state, *at, rules.lead());
    }
    let mut tasks = open_tasks(tx)?;
    let as_kept: Vec<Option<Reminder>> = tasks.iter().map(|t| t.remind).collect();
    alerts::follow_zone(&mut tasks, now, time);
    for (task, _) in (tasks.iter().zip(as_kept)).filter(|(t, kept)| t.remind != *kept) {
        set_reminder(tx, task.id, task.remind)?;
    }
    let events = sql(events_between(tx, now, UtcDateTime::MAX))?;
    let meetings = alerts::meetings_ahead(events, now);
    let wanted = alerts::wanted(&tasks, &meetings, &rows, time, rules);
    let rows = alerts::reconcile(&rows, &wanted, now);
    let old: HashMap<&str, &alerts::Row> = before.iter().map(|r| (r.key.as_str(), r)).collect();
    for row in rows.iter().filter(|r| old.get(r.key.as_str()) != Some(r)) {
        sql(tx.execute(
            "INSERT OR REPLACE INTO alert (key, at, until, state, closed_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                row.key,
                unix_ms(row.at),
                row.until.map(unix_ms),
                alert_state_text(row.state),
                row.closed_at.map(unix_ms),
            ],
        ))?;
    }
    let kept: std::collections::HashSet<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    for row in before.iter().filter(|r| !kept.contains(r.key.as_str())) {
        sql(tx.execute("DELETE FROM alert WHERE key = ?1", [&row.key]))?;
    }
    Ok(AlertPlan {
        tasks,
        meetings,
        rows,
    })
}

impl SqliteTaskStore {
    /// From now on every write that changes what alerts are wanted plans them again by `time`, in
    /// its own transaction (specs/1291-alerts, R-16). Before this the rows are left alone.
    pub fn plan_alerts_by(&self, time: Arc<dyn PlanTime>) {
        let _ = self.plan_time.set(time);
    }

    /// From now on every plan and every answer follows `rules` (specs/1291-alerts, R-62).
    pub fn plan_by_rules(&self, rules: alerts::Rules) {
        *self.alert_rules.lock().unwrap_or_else(|e| e.into_inner()) = rules;
    }

    /// The rules alerts are planned by now.
    pub fn alert_rules(&self) -> alerts::Rules {
        *self.alert_rules.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// When the last pause of the alerts ends, past or to come; `None` after Resume.
    pub fn pause_until(&self) -> Result<Option<UtcDateTime>, TaskError> {
        let until: Option<i64> = sql(self
            .db()
            .query_row("SELECT until FROM alert_pause", [], |r| r.get(0))
            .optional())?;
        until.map(from_unix_ms).transpose()
    }

    /// Keeps when a pause of the alerts ends, so a restart does not end it (specs/1291-alerts,
    /// R-61); `None` for no pause.
    pub fn set_pause(&self, until: Option<UtcDateTime>) -> Result<(), TaskError> {
        let db = self.db();
        sql(match until {
            Some(until) => db.execute(
                "INSERT OR REPLACE INTO alert_pause (id, until) VALUES (1, ?1)",
                [unix_ms(until)],
            ),
            None => db.execute("DELETE FROM alert_pause", []),
        })?;
        Ok(())
    }

    fn closings(&self) -> MutexGuard<'_, Vec<Closing>> {
        self.closings.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The alert `key` left the screen, answered or let go: written at once, so no write or quit
    /// before the next plan loses it. When the store fails it is kept for the plans to come.
    pub fn close_alert(&self, key: &str, state: alerts::State, at: UtcDateTime) {
        // Kept first, so a write in between already counts it.
        self.closings().push((key.to_owned(), state, at));
        let written = close_in(&mut self.db(), key, state, at, self.alert_rules().lead());
        if written.is_ok() {
            self.closings().retain(|(kept, ..)| kept != key);
        }
    }

    /// The answers of removed to-dos go, as their rows: the next to-do may get the id.
    fn forget_closings(&self, removed: &[TaskId]) {
        self.closings()
            .retain(|(key, ..)| alerts::task_of(key).is_none_or(|id| !removed.contains(&id)));
    }

    /// Plans the alerts again, in one transaction.
    pub fn plan_alerts(&self, time: &dyn PlanTime) -> Result<AlertPlan, TaskError> {
        let closings = self.closings().clone();
        let mut db = self.db();
        let tx = sql(db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate))?;
        let plan = plan_in(&tx, &closings, time, &self.alert_rules())?;
        sql(tx.commit())?;
        self.closings().retain(|kept| !closings.contains(kept));
        Ok(plan)
    }

    /// The alerts after a write, in its transaction. `task`: the one task it changed, so one with
    /// no due time, no reminder and no alert costs one lookup. A plan that fails never loses the write: the
    /// next one puts the rows right.
    fn plan_after(&self, tx: &Connection, task: Option<TaskId>) {
        let Some(time) = self.plan_time.get() else {
            return;
        };
        let planned = task
            .map_or(Ok(true), |id| {
                sql(tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM task WHERE id = ?1
                                     AND (due_time IS NOT NULL OR remind_at IS NOT NULL))
                         OR EXISTS (SELECT 1 FROM alert WHERE key GLOB 'task:' || ?1 || ':*')",
                    [id],
                    |r| r.get(0),
                ))
            })
            .and_then(|concerned: bool| {
                if concerned {
                    plan_in(tx, &self.closings().clone(), &**time, &self.alert_rules())?;
                }
                Ok(())
            });
        if let Err(e) = planned {
            tracing::warn!("alerts not planned with a write: {e}");
        }
    }

    /// One statement on `task` and the alerts it leaves, in one transaction. Returns how many
    /// tasks it changed; with none, nothing is planned.
    fn change_task(
        &self,
        task: TaskId,
        statement: &str,
        params: impl rusqlite::Params,
    ) -> Result<usize, TaskError> {
        let mut db = self.db();
        let tx = sql(db.transaction())?;
        let changed = sql(tx.execute(statement, params))?;
        if changed > 0 {
            self.plan_after(&tx, Some(task));
        }
        sql(tx.commit())?;
        Ok(changed)
    }

    /// Opens or creates the store at `path`, bringing its schema up to date. A file written by a
    /// newer HyperMe is refused rather than changed.
    pub fn open(path: &Path) -> Result<Self, TaskError> {
        let mut db = sql(Connection::open(path))?;
        let mode: String = sql(db.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0)))?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(store_error(format!("journal mode is {mode}, not WAL")));
        }
        sql(db.execute_batch("PRAGMA foreign_keys = ON"))?;
        sql(deleted_words::overwrite(&db))?;
        let version: i64 = sql(db.query_row("PRAGMA user_version", [], |r| r.get(0)))?;
        let version = usize::try_from(version).map_err(store_error)?;
        if version > MIGRATIONS.len() {
            return Err(store_error(format!(
                "the file is from a newer HyperMe (schema {version}, this one knows {})",
                MIGRATIONS.len()
            )));
        }
        for (n, migration) in MIGRATIONS.iter().enumerate().skip(version) {
            let tx = sql(db.transaction())?;
            sql(tx.execute_batch(migration))?;
            if n + 1 == SPLIT_SENDERS_AT {
                sql(split_old_senders(&tx))?;
            }
            sql(tx.execute_batch(&format!("PRAGMA user_version = {}", n + 1)))?;
            sql(tx.commit())?;
        }
        Ok(SqliteTaskStore {
            db: Mutex::new(db),
            plan_time: OnceLock::new(),
            closings: Mutex::default(),
            alert_rules: Mutex::default(),
            #[cfg(feature = "rig")]
            fails: std::sync::atomic::AtomicBool::new(false),
        })
    }

    /// Takes out of the file what was deleted before deletes were overwritten (#1429): once in the
    /// file's life. Gives whether it did it now. It holds the store meanwhile: the rest of the app
    /// waits for it, and no write of this app fails because of it.
    pub fn rebuild_once(&self) -> Result<bool, TaskError> {
        sql(deleted_words::rebuild_once(&self.db()))
    }

    /// Makes every read and write of this store fail from now on, or work again with what it held
    /// (`POST /rig/task-store-fault/<on|off>`, spec 1291 slice 1a; a rig build only).
    #[cfg(feature = "rig")]
    pub fn rig_fail_calls(&self, on: bool) {
        self.fails.store(on, std::sync::atomic::Ordering::SeqCst);
    }

    /// The one way to the database: every read and write goes through here, and a wait for it holds
    /// up no other task ([`crate::store_lock`]).
    pub(crate) fn db(&self) -> MutexGuard<'_, Connection> {
        #[cfg(feature = "rig")]
        if self.fails.load(std::sync::atomic::Ordering::SeqCst) {
            return RIG_BROKEN.lock().unwrap_or_else(|e| e.into_inner());
        }
        crate::store_lock::lock(&self.db)
    }

    /// "Ready": open, and no blocker still open.
    pub fn ready(&self, id: TaskId) -> Result<bool, TaskError> {
        let ready = sql(self
            .db()
            .query_row(
                "SELECT status = 'open' AND NOT EXISTS (
                     SELECT 1 FROM task_block b JOIN task t ON t.id = b.blocker
                     WHERE b.blocked = task.id AND t.status = 'open')
                 FROM task WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional())?;
        ready.ok_or(TaskError::NotFound(id))
    }

    /// Adds `n` to one counter of `day`'s line in the day log.
    pub fn count(&self, day: Date, counter: DayCounter, n: u32) -> Result<(), TaskError> {
        let column = counter.column();
        sql(self.db().execute(
            &format!(
                "INSERT INTO day_log (day, {column}) VALUES (?1, ?2)
                 ON CONFLICT (day) DO UPDATE SET {column} = {column} + excluded.{column}"
            ),
            params![date_text(day), n],
        ))?;
        Ok(())
    }

    /// Finishes a task only while it is open, so a second Done or a Drop after it changes and
    /// counts nothing (review of PR 425). Returns whether it was open.
    pub fn finish_open(&self, id: TaskId, how: Finish, at_ms: i64) -> Result<bool, TaskError> {
        let status = match how {
            Finish::Done => Status::Done,
            Finish::Dropped => Status::Dropped,
        };
        let changed = self.change_task(
            id,
            "UPDATE task SET status = ?2, finished_at = ?3, closed_by_source = 0
             WHERE id = ?1 AND status = 'open'",
            params![id, status_text(status), at_ms],
        )?;
        if changed == 0 {
            // Closed by its source a moment before the user's Done: the close is now the
            // user's, so the net never opens it again (issue #749, review of PR 765).
            sql(self.db().execute(
                "UPDATE task SET closed_by_source = 0 WHERE id = ?1",
                params![id],
            ))?;
        }
        Ok(changed > 0)
    }

    /// Takes `n` back from one counter of `day`'s line, never below zero: an undone Done
    /// (spec 391, R-18).
    pub fn uncount(&self, day: Date, counter: DayCounter, n: u32) -> Result<(), TaskError> {
        let column = counter.column();
        sql(self.db().execute(
            &format!("UPDATE day_log SET {column} = MAX({column} - ?2, 0) WHERE day = ?1"),
            params![date_text(day), n],
        ))?;
        Ok(())
    }

    /// Tasks done from `from` on, and in all, from the day log (spec 235, R-6): Insights'
    /// tasks done this week and all time.
    pub fn done_totals(&self, from: Date) -> Result<(u64, u64), TaskError> {
        let (since, all): (i64, i64) = sql(self.db().query_row(
            "SELECT COALESCE(SUM(CASE WHEN day >= ?1 THEN done ELSE 0 END), 0),
                    COALESCE(SUM(done), 0) FROM day_log",
            [date_text(from)],
            |r| Ok((r.get(0)?, r.get(1)?)),
        ))?;
        Ok((since.max(0) as u64, all.max(0) as u64))
    }

    /// Records when `day`'s morning card showed (Unix ms); a later write that day keeps the
    /// first (R-15).
    pub fn mark_morning(&self, day: Date, at_ms: i64) -> Result<(), TaskError> {
        sql(self.db().execute(
            "INSERT INTO day_log (day, morning_at) VALUES (?1, ?2)
             ON CONFLICT (day) DO UPDATE SET morning_at = coalesce(morning_at, excluded.morning_at)",
            params![date_text(day), at_ms],
        ))?;
        Ok(())
    }

    /// When `day`'s morning card showed, Unix ms.
    pub fn morning_at(&self, day: Date) -> Result<Option<i64>, TaskError> {
        let at = sql(self
            .db()
            .query_row(
                "SELECT morning_at FROM day_log WHERE day = ?1",
                [date_text(day)],
                |r| r.get::<_, Option<i64>>(0),
            )
            .optional())?;
        Ok(at.flatten())
    }

    /// Records that the user saw Today at `at_ms` (Unix ms); the latest look wins (R-21).
    pub fn mark_seen(&self, day: Date, at_ms: i64) -> Result<(), TaskError> {
        sql(self.db().execute(
            "INSERT INTO day_log (day, seen_at) VALUES (?1, ?2)
             ON CONFLICT (day) DO UPDATE SET seen_at = max(coalesce(seen_at, 0), excluded.seen_at)",
            params![date_text(day), at_ms],
        ))?;
        Ok(())
    }

    /// When the user last saw `day`'s Today, Unix ms.
    pub fn seen_at(&self, day: Date) -> Result<Option<i64>, TaskError> {
        let at = sql(self
            .db()
            .query_row(
                "SELECT seen_at FROM day_log WHERE day = ?1",
                [date_text(day)],
                |r| r.get::<_, Option<i64>>(0),
            )
            .optional())?;
        Ok(at.flatten())
    }

    /// "Keep" on a stale task: plans it for `today` and starts its roll-over count again, so
    /// the question is asked once (R-14). As any day the user gives, it ends its reminder
    /// (specs/1291-alerts, R-23).
    pub fn keep(&self, id: TaskId, today: Date) -> Result<(), TaskError> {
        let changed = self.change_task(
            id,
            "UPDATE task SET day = ?2, rolled = 0, remind_at = NULL, remind_local = NULL
             WHERE id = ?1",
            params![id, date_text(today)],
        )?;
        if changed == 0 {
            return Err(TaskError::NotFound(id));
        }
        Ok(())
    }

    /// The tasks planned or due from `from` to `to`, both included, in any state, oldest
    /// first; their blockers are left out. For Chat's day context (spec 271, R-15).
    pub fn tasks_between(&self, from: Date, to: Date) -> Result<Vec<Task>, TaskError> {
        let db = self.db();
        let mut query = sql(db.prepare(&format!(
            "SELECT {TASK_COLUMNS} FROM task
             WHERE day BETWEEN ?1 AND ?2 OR due_date BETWEEN ?1 AND ?2 ORDER BY id"
        )))?;
        read_tasks(&mut query, params![date_text(from), date_text(to)])
    }

    /// The tasks the Calendar section shows on the local days `[from, to)` (specs/232-calendar,
    /// R-7, R-12): open and done tasks whose day is in the range, and those with no day whose
    /// due day is, oldest first; their blockers are left out. The ids come from two ranges of
    /// `task_day_due` and the rows are read in id order, so nothing is sorted; with 10,000 of
    /// 50,000 tasks in the week (AC-11 test) this beats a scan, and the `OR` or a `UNION ALL`
    /// of whole rows, which scan or sort (#474, `docs/results/2026-12-04-tasks-on-days.md`).
    pub fn tasks_on_days(&self, from: Date, to: Date) -> Result<Vec<Task>, TaskError> {
        let db = self.db();
        let mut query = sql(db.prepare(&format!(
            "SELECT {TASK_COLUMNS} FROM task
             WHERE id IN (SELECT id FROM task WHERE day >= ?1 AND day < ?2
                          UNION ALL
                          SELECT id FROM task WHERE day IS NULL AND due_date >= ?1 AND due_date < ?2)
               AND status != 'dropped'
             ORDER BY id"
        )))?;
        read_tasks(&mut query, params![date_text(from), date_text(to)])
    }

    /// `day`'s line of the day log; zeros for a day with none.
    pub fn day_log(&self, day: Date) -> Result<DayLog, TaskError> {
        let log = sql(self
            .db()
            .query_row(
                "SELECT captured, done, moved, dropped FROM day_log WHERE day = ?1",
                [date_text(day)],
                |r| {
                    Ok(DayLog {
                        captured: r.get(0)?,
                        done: r.get(1)?,
                        moved: r.get(2)?,
                        dropped: r.get(3)?,
                    })
                },
            )
            .optional())?;
        Ok(log.unwrap_or_default())
    }

    fn add_now(&self, task: &NewTask) -> Result<TaskId, TaskError> {
        let mut db = self.db();
        let tx = sql(db.transaction())?;
        let id = insert(&tx, task)?;
        self.plan_after(&tx, Some(id));
        sql(tx.commit())?;
        Ok(id)
    }

    fn update_now(&self, id: TaskId, change: &TaskUpdate) -> Result<(), TaskError> {
        let mut db = self.db();
        let tx = sql(db.transaction())?;
        update_in(&tx, id, change)?;
        self.plan_after(&tx, Some(id));
        sql(tx.commit())?;
        if change.title.is_some() || change.notes.is_some() {
            empty_log_after(&db);
        }
        Ok(())
    }

    /// [`TaskStore::revert`]: checks every step against the tasks as this transaction finds
    /// them, then runs the steps that pass; any failure rolls all of it back.
    fn revert_now(&self, steps: Vec<RevertStep>, force: bool) -> Result<usize, TaskError> {
        let mut db = self.db();
        let tx = sql(db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate))?;
        let mut run = Vec::new();
        for step in steps {
            let current = load(&tx, step.id())?;
            if step.check(current.as_ref(), force)? {
                run.push(step);
            }
        }
        let ran = run.len();
        let mut removed = Vec::new();
        for step in run {
            match step {
                RevertStep::Remove(g) => {
                    remove_in(&tx, g.id)?;
                    removed.push(g.id);
                }
                RevertStep::Restore {
                    task,
                    before,
                    unblock,
                } => {
                    update_in(&tx, task.id, &before)?;
                    if let Some(b) = unblock {
                        sql(tx.execute(
                            "DELETE FROM task_block WHERE blocked = ?1 AND blocker = ?2",
                            params![task.id, b],
                        ))?;
                    }
                }
                RevertStep::Reopen { id, .. } => {
                    if sql(tx.execute(
                        "UPDATE task SET status = 'open', finished_at = NULL, closed_by_source = 0
                         WHERE id = ?1",
                        [id],
                    ))? == 0
                    {
                        return Err(TaskError::NotFound(id));
                    }
                }
            }
        }
        self.plan_after(&tx, None);
        sql(tx.commit())?;
        empty_log_after(&db);
        self.forget_closings(&removed);
        Ok(ran)
    }

    fn finish_now(&self, id: TaskId, how: Finish, at_ms: i64) -> Result<(), TaskError> {
        let status = match how {
            Finish::Done => Status::Done,
            Finish::Dropped => Status::Dropped,
        };
        let changed = self.change_task(
            id,
            "UPDATE task SET status = ?2, finished_at = ?3, closed_by_source = 0 WHERE id = ?1",
            params![id, status_text(status), at_ms],
        )?;
        if changed == 0 {
            return Err(TaskError::NotFound(id));
        }
        Ok(())
    }

    fn finish_from_source_now(&self, id: TaskId, how: Finish, at_ms: i64) -> Result<(), TaskError> {
        let status = match how {
            Finish::Done => Status::Done,
            Finish::Dropped => Status::Dropped,
        };
        let changed = self.change_task(
            id,
            "UPDATE task SET status = ?2, finished_at = ?3, closed_by_source = 1
             WHERE id = ?1 AND status = 'open'",
            params![id, status_text(status), at_ms],
        )?;
        if changed == 0 && read_task(&self.db(), id)?.is_none() {
            return Err(TaskError::NotFound(id));
        }
        Ok(())
    }

    fn reopen_source_closed_now(&self, id: TaskId) -> Result<bool, TaskError> {
        let changed = self.change_task(
            id,
            "UPDATE task SET status = 'open', finished_at = NULL, closed_by_source = 0
             WHERE id = ?1 AND status != 'open' AND closed_by_source = 1",
            [id],
        )?;
        Ok(changed > 0)
    }

    fn reopen_now(&self, id: TaskId) -> Result<(), TaskError> {
        let changed = self.change_task(
            id,
            "UPDATE task SET status = 'open', finished_at = NULL, closed_by_source = 0
             WHERE id = ?1",
            [id],
        )?;
        if changed == 0 {
            return Err(TaskError::NotFound(id));
        }
        Ok(())
    }

    fn reopen_arrived_now(
        &self,
        id: TaskId,
        changed_at: i64,
        at_ms: i64,
        day: Date,
    ) -> Result<bool, TaskError> {
        let changed = self.change_task(
            id,
            "UPDATE task SET status = 'open', finished_at = NULL, created_at = ?3,
                             arrived_day = ?4, closed_by_source = 0,
                             remind_at = NULL, remind_local = NULL
             WHERE id = ?1 AND status != 'open'
               AND (finished_at IS NULL OR finished_at < ?2)",
            params![id, changed_at, at_ms, date_text(day)],
        )?;
        Ok(changed > 0)
    }

    fn finished_since_now(&self, since_ms: i64) -> Result<Vec<Task>, TaskError> {
        let db = self.db();
        let mut query = sql(db.prepare(&format!(
            "SELECT {TASK_COLUMNS} FROM task
             WHERE status != 'open' AND finished_at >= ?1 ORDER BY id"
        )))?;
        read_tasks(&mut query, [since_ms])
    }

    fn task_now(&self, id: TaskId) -> Result<Option<Task>, TaskError> {
        read_task(&self.db(), id)
    }

    /// Every open task with its blockers, at once: for a caller already on a blocking thread.
    pub fn open_now(&self) -> Result<Vec<Task>, TaskError> {
        open_tasks(&self.db())
    }

    /// Every row, of any table, that holds `words`: what the user is shown before they forget a fact
    /// (spec 12, R-19).
    pub(crate) fn rows_with(&self, words: &Words) -> Result<Vec<holding::Row>, TaskError> {
        let tables = sql(holding::tables(&self.db()))?;
        let mut all = Vec::new();
        for table in tables {
            let mut from = None;
            loop {
                // The file is let go between them: a meeting that starts writes to it first.
                let (some, next) = sql(holding::some(&self.db(), &table, from))?;
                if some.is_empty() {
                    break;
                }
                from = next;
                all.extend(some.into_iter().filter(|row| !row.lines(words).is_empty()));
            }
        }
        Ok(all)
    }

    /// Whether nothing deleted is left in the write-ahead log.
    pub(crate) fn empty_log(&self) -> Result<bool, TaskError> {
        sql(deleted_words::empty_log(&self.db()))
    }

    /// Deletes the task when its row is still `whole`, or gone already. `false`: it says something
    /// else now, or its id is another one's, and it stays.
    pub(crate) fn remove_as(&self, id: TaskId, whole: &str) -> Result<bool, TaskError> {
        let mut db = self.db();
        let tx = sql(db.transaction())?;
        let now = sql(holding::read(&tx, "task", "WHERE id = ?1", [id], |_| true))?;
        if let Some(now) = now.first() {
            if now.whole() != whole {
                return Ok(false);
            }
            remove_in(&tx, id)?;
        }
        sql(tx.commit())?;
        empty_log_after(&db);
        self.forget_closings(&[id]);
        Ok(true)
    }

    fn remove_now(&self, id: TaskId) -> Result<(), TaskError> {
        let mut db = self.db();
        let tx = sql(db.transaction())?;
        remove_in(&tx, id)?;
        sql(tx.commit())?;
        empty_log_after(&db);
        self.forget_closings(&[id]);
        Ok(())
    }

    fn upsert_mirror_now(
        &self,
        task: &NewTask,
        closed_at: Option<i64>,
    ) -> Result<TaskId, TaskError> {
        let mut db = self.db();
        let tx = sql(db.transaction())?;
        let mut reworded = false;
        let id = match source_columns(&task.source) {
            (_, _, None, _, _) => insert(&tx, task)?,
            (source, account, Some(reference), url, untrusted) => {
                let found: Option<(TaskId, bool)> = sql(tx
                    .query_row(
                        "SELECT id, title IS NOT ?4 OR notes IS NOT ?5 OR source_url IS NOT ?6
                         FROM task
                         WHERE source = ?1 AND source_account IS ?2 AND source_ref = ?3",
                        params![source, account, reference, task.title, task.notes, url],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional())?;
                match found {
                    Some((id, other_words)) => {
                        reworded = other_words;
                        sql(tx.execute(
                            // The untrusted mark is set, never cleared (#389).
                            "UPDATE task SET title = ?2, notes = ?3, due_date = ?4,
                                             due_time = ?5, source_url = ?6,
                                             source_untrusted = source_untrusted OR ?7
                             WHERE id = ?1",
                            params![
                                id,
                                task.title,
                                task.notes,
                                task.due.map(|d| date_text(d.date)),
                                task.due.and_then(|d| d.time).map(time_text),
                                url,
                                untrusted,
                            ],
                        ))?;
                        id
                    }
                    None => insert(&tx, task)?,
                }
            }
        };
        if let Some(at) = closed_at {
            sql(tx.execute(
                "UPDATE task SET status = 'done', finished_at = ?2 WHERE id = ?1 AND status = 'open'",
                params![id, at],
            ))?;
        }
        self.plan_after(&tx, Some(id));
        sql(tx.commit())?;
        if reworded {
            empty_log_after(&db);
        }
        Ok(id)
    }

    fn block_now(&self, blocked: TaskId, blocker: TaskId) -> Result<(), TaskError> {
        let mut db = self.db();
        let tx = sql(db.transaction())?;
        exists(&tx, blocker)?;
        exists(&tx, blocked)?;
        // Walk the blockers of `blocker`; reaching `blocked` means the new link closes a loop.
        // The graph has no loop yet, so the walk ends.
        let path: Option<String> = sql(tx
            .query_row(
                "WITH RECURSIVE walk(id, path) AS (
                     SELECT ?2, CAST(?2 AS TEXT)
                     UNION ALL
                     SELECT b.blocker, walk.path || ',' || b.blocker
                     FROM walk JOIN task_block b ON b.blocked = walk.id
                     WHERE walk.id != ?1
                 )
                 SELECT path FROM walk WHERE id = ?1 LIMIT 1",
                params![blocked, blocker],
                |r| r.get(0),
            )
            .optional())?;
        if let Some(path) = path {
            let ids = path
                .split(',')
                .map(|id| id.parse().map_err(store_error))
                .collect::<Result<Vec<TaskId>, TaskError>>()?;
            return Err(TaskError::Cycle(ids));
        }
        sql(tx.execute(
            "INSERT OR IGNORE INTO task_block (blocked, blocker) VALUES (?1, ?2)",
            params![blocked, blocker],
        ))?;
        sql(tx.commit())
    }

    fn unblock_now(&self, blocked: TaskId, blocker: TaskId) -> Result<(), TaskError> {
        let db = self.db();
        exists(&db, blocked)?;
        sql(db.execute(
            "DELETE FROM task_block WHERE blocked = ?1 AND blocker = ?2",
            params![blocked, blocker],
        ))?;
        Ok(())
    }

    fn roll_over_now(&self, today: Date) -> Result<Vec<TaskId>, TaskError> {
        let db = self.db();
        let mut query = sql(db.prepare(
            "UPDATE task SET rolled = rolled + 1
             WHERE status = 'open' AND day < ?1 RETURNING id",
        ))?;
        let rows = sql(query.query_map([date_text(today)], |r| r.get(0)))?;
        let mut ids: Vec<TaskId> = sql(rows.collect())?;
        ids.sort_unstable();
        Ok(ids)
    }

    fn snapshot_now(
        &self,
        today: Date,
        day_began_ms: i64,
        now_ms: i64,
    ) -> Result<Vec<Task>, TaskError> {
        let db = self.db();
        let today = date_text(today);
        let mut query = sql(db.prepare(&format!(
            "{WANTED} SELECT {TASK_COLUMNS} FROM task WHERE id IN (SELECT id FROM wanted)
             ORDER BY id"
        )))?;
        let mut tasks = read_tasks(&mut query, params![today, day_began_ms, now_ms])?;

        let mut links = sql(db.prepare(&format!(
            "{WANTED} SELECT blocked, blocker FROM task_block
             WHERE blocked IN (SELECT id FROM wanted) ORDER BY blocked, blocker"
        )))?;
        let pairs: Vec<(TaskId, TaskId)> = sql(sql(links
            .query_map(params![today, day_began_ms, now_ms], |r| {
                Ok((r.get(0)?, r.get(1)?))
            }))?
        .collect())?;
        let mut blocked_by: HashMap<TaskId, Vec<TaskId>> = HashMap::new();
        for (blocked, blocker) in pairs {
            blocked_by.entry(blocked).or_default().push(blocker);
        }
        for task in &mut tasks {
            task.blocked_by = blocked_by.remove(&task.id).unwrap_or_default();
        }
        Ok(tasks)
    }
}

impl TaskStore for SqliteTaskStore {
    async fn add(&self, task: NewTask) -> Result<TaskId, TaskError> {
        self.add_now(&task)
    }

    async fn update(&self, id: TaskId, change: TaskUpdate) -> Result<(), TaskError> {
        self.update_now(id, &change)
    }

    async fn finish(&self, id: TaskId, how: Finish, at_ms: i64) -> Result<(), TaskError> {
        self.finish_now(id, how, at_ms)
    }

    async fn reopen(&self, id: TaskId) -> Result<(), TaskError> {
        self.reopen_now(id)
    }

    async fn reopen_arrived(
        &self,
        id: TaskId,
        changed_at: i64,
        at_ms: i64,
        day: Date,
    ) -> Result<bool, TaskError> {
        self.reopen_arrived_now(id, changed_at, at_ms, day)
    }

    async fn finish_from_source(
        &self,
        id: TaskId,
        how: Finish,
        at_ms: i64,
    ) -> Result<(), TaskError> {
        self.finish_from_source_now(id, how, at_ms)
    }

    async fn reopen_source_closed(&self, id: TaskId) -> Result<bool, TaskError> {
        self.reopen_source_closed_now(id)
    }

    async fn open(&self) -> Result<Vec<Task>, TaskError> {
        self.open_now()
    }

    async fn task(&self, id: TaskId) -> Result<Option<Task>, TaskError> {
        self.task_now(id)
    }

    async fn finished_since(&self, since_ms: i64) -> Result<Vec<Task>, TaskError> {
        self.finished_since_now(since_ms)
    }

    async fn remove(&self, id: TaskId) -> Result<(), TaskError> {
        self.remove_now(id)
    }

    async fn upsert_mirror(
        &self,
        task: NewTask,
        closed_at: Option<i64>,
    ) -> Result<TaskId, TaskError> {
        self.upsert_mirror_now(&task, closed_at)
    }

    async fn block(&self, blocked: TaskId, blocker: TaskId) -> Result<(), TaskError> {
        self.block_now(blocked, blocker)
    }

    async fn unblock(&self, blocked: TaskId, blocker: TaskId) -> Result<(), TaskError> {
        self.unblock_now(blocked, blocker)
    }

    async fn revert(&self, steps: Vec<RevertStep>, force: bool) -> Result<usize, TaskError> {
        self.revert_now(steps, force)
    }

    async fn roll_over(&self, today: Date) -> Result<Vec<TaskId>, TaskError> {
        self.roll_over_now(today)
    }

    async fn snapshot(
        &self,
        today: Date,
        day_began_ms: i64,
        now_ms: i64,
    ) -> Result<Vec<Task>, TaskError> {
        self.snapshot_now(today, day_began_ms, now_ms)
    }
}

// --- The job table ----------------------------------------------------------------------------

const WEEK: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

fn weekdays_text(days: WeekdaySet) -> String {
    WEEK.iter()
        .map(|d| if days.contains(*d) { '1' } else { '0' })
        .collect()
}

fn parse_weekdays(text: &str) -> Result<WeekdaySet, TaskError> {
    if text.len() != 7 || !text.bytes().all(|b| b == b'0' || b == b'1') {
        return Err(store_error(format!("bad weekdays {text:?}")));
    }
    let mut days = WeekdaySet::EMPTY;
    for (day, bit) in WEEK.iter().zip(text.bytes()) {
        if bit == b'1' {
            days.insert(*day);
        }
    }
    Ok(days)
}

fn schedule_text(schedule: &Schedule) -> String {
    match *schedule {
        Schedule::At { time, weekdays } => {
            format!("at {} {}", time_text(time), weekdays_text(weekdays))
        }
        Schedule::EveryWhilePresent { minutes } => format!("every {minutes}"),
        Schedule::OnPresenceAfter {
            from,
            latest,
            weekdays,
        } => format!(
            "presence {} {} {}",
            time_text(from),
            time_text(latest),
            weekdays_text(weekdays)
        ),
    }
}

fn parse_schedule(text: &str) -> Result<Schedule, TaskError> {
    let parts: Vec<&str> = text.split(' ').collect();
    match parts.as_slice() {
        ["at", time, days] => Ok(Schedule::At {
            time: parse_time(time)?,
            weekdays: parse_weekdays(days)?,
        }),
        ["every", minutes] => Ok(Schedule::EveryWhilePresent {
            minutes: minutes.parse().map_err(store_error)?,
        }),
        ["presence", from, latest, days] => Ok(Schedule::OnPresenceAfter {
            from: parse_time(from)?,
            latest: parse_time(latest)?,
            weekdays: parse_weekdays(days)?,
        }),
        _ => Err(store_error(format!("bad schedule {text:?}"))),
    }
}

fn kind_text(kind: &JobKind) -> String {
    match kind {
        JobKind::RollOver => "rollover".into(),
        JobKind::Morning => "morning".into(),
        JobKind::Evening => "evening".into(),
        JobKind::Nudge => "nudge".into(),
        JobKind::Sync(connector) => format!("sync:{connector}"),
        JobKind::Prompt => "prompt".into(),
    }
}

fn parse_kind(text: &str) -> Result<JobKind, TaskError> {
    Ok(match text {
        "rollover" => JobKind::RollOver,
        "morning" => JobKind::Morning,
        "evening" => JobKind::Evening,
        "nudge" => JobKind::Nudge,
        "prompt" => JobKind::Prompt,
        other => match other.strip_prefix("sync:") {
            Some(connector) => JobKind::Sync(connector.to_owned()),
            None => return Err(store_error(format!("bad job kind {other:?}"))),
        },
    })
}

fn status_text_of(status: &JobStatus) -> String {
    match status {
        JobStatus::Ok => "ok".into(),
        JobStatus::Failed(message) => format!("failed: {message}"),
    }
}

fn parse_status(text: &str) -> JobStatus {
    match text.strip_prefix("failed: ") {
        Some(message) => JobStatus::Failed(message.to_owned()),
        None => JobStatus::Ok,
    }
}

fn unix_ms(at: UtcDateTime) -> i64 {
    (at.unix_timestamp_nanos() / 1_000_000) as i64
}

fn from_unix_ms(ms: i64) -> Result<UtcDateTime, TaskError> {
    UtcDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).map_err(store_error)
}

/// A job row as stored, before its text is parsed.
type RawJob = (
    String,
    String,
    String,
    bool,
    i64,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<String>,
    u32,
    Option<String>,
);

fn job_from_raw(raw: RawJob) -> Result<Job, TaskError> {
    let (
        name,
        kind,
        schedule,
        enabled,
        catch_up_min,
        allowlist,
        prompt,
        last_run,
        status,
        fails,
        day,
    ) = raw;
    Ok(Job {
        name,
        kind: parse_kind(&kind)?,
        schedule: parse_schedule(&schedule)?,
        enabled,
        catch_up: SignedDuration::minutes(catch_up_min),
        allowlist: allowlist
            .filter(|a| !a.is_empty())
            .map(|a| a.split(',').map(str::to_owned).collect())
            .unwrap_or_default(),
        prompt,
        last_run: last_run.map(from_unix_ms).transpose()?,
        last_status: status.as_deref().map(parse_status),
        fails_today: fails,
        fails_day: day.as_deref().map(parse_date).transpose()?,
    })
}

impl SqliteTaskStore {
    fn jobs_now(&self) -> Result<Vec<Job>, TaskError> {
        let db = self.db();
        let mut query = sql(db.prepare(
            "SELECT name, kind, schedule, enabled, catch_up_min, allowlist, prompt, last_run,
                    last_status, fails_today, fails_day
             FROM job ORDER BY name",
        ))?;
        let raw: Vec<RawJob> = sql(sql(query.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
            ))
        }))?
        .collect())?;
        raw.into_iter().map(job_from_raw).collect()
    }

    fn save_job_now(&self, job: &Job) -> Result<(), TaskError> {
        sql(self.db().execute(
            "INSERT OR REPLACE INTO job (name, kind, schedule, enabled, catch_up_min, allowlist,
                                         prompt, last_run, last_status, fails_today, fails_day)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                job.name,
                kind_text(&job.kind),
                schedule_text(&job.schedule),
                job.enabled,
                job.catch_up.whole_minutes(),
                job.allowlist.join(","),
                job.prompt,
                job.last_run.map(unix_ms),
                job.last_status.as_ref().map(status_text_of),
                job.fails_today,
                job.fails_day.map(date_text),
            ],
        ))?;
        Ok(())
    }
}

impl JobStore for SqliteTaskStore {
    async fn jobs(&self) -> Result<Vec<Job>, TaskError> {
        self.jobs_now()
    }

    async fn save_job(&self, job: &Job) -> Result<(), TaskError> {
        self.save_job_now(job)
    }
}

/// The request counter of connectors (R-20), in the same file as the task list.
impl RequestLog for SqliteTaskStore {
    fn record(&self, account: &str, day: Date, server: &str, units: u32) -> Result<(), String> {
        self.db()
            .execute(
                "INSERT INTO connector_requests (account, day, server, calls, units)
                 VALUES (?1, ?2, ?3, 1, ?4)
                 ON CONFLICT (account, day, server)
                 DO UPDATE SET calls = calls + 1, units = units + excluded.units",
                params![account, date_text(day), server, units],
            )
            .map(drop)
            .map_err(|error| format!("connector requests: {error}"))
    }

    fn usage(&self, account: &str, day: Date, server: &str) -> Result<Usage, String> {
        self.db()
            .query_row(
                "SELECT calls, units FROM connector_requests
                 WHERE account = ?1 AND day = ?2 AND server = ?3",
                params![account, date_text(day), server],
                |row| {
                    Ok(Usage {
                        calls: row.get(0)?,
                        units: row.get(1)?,
                    })
                },
            )
            .optional()
            .map(Option::unwrap_or_default)
            .map_err(|error| format!("connector requests: {error}"))
    }
}

/// Disconnect deletes every row kept from the account (R-12, AC-6).
impl AccountData for SqliteTaskStore {
    fn delete_account(&self, account: &str) -> Result<(), String> {
        let mut db = self.db();
        let tx = db.transaction().map_err(|e| e.to_string())?;
        for table in [
            "connector_requests",
            "event_people",
            "events",
            "mail_meta",
            "mail_not_now",
            "connector_sign_in",
            "connector_server_status",
        ] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE account = ?1"),
                params![account],
            )
            .map_err(|error| format!("{table}: {error}"))?;
        }
        // Its meetings went, and their alerts with them. The closed ones too: a key names the account
        // and the event (#1513).
        for row in alert_rows(&tx).map_err(|e| e.to_string())? {
            if alerts::is_of_account(account, &row.key) {
                tx.execute("DELETE FROM alert WHERE key = ?1", [&row.key])
                    .map_err(|error| format!("alert: {error}"))?;
            }
        }
        self.plan_after(&tx, None);
        tx.commit().map_err(|e| e.to_string())?;
        empty_log_after(&db);
        Ok(())
    }
}

fn unix(at: UtcDateTime) -> i64 {
    (at - UtcDateTime::UNIX_EPOCH).whole_seconds()
}

fn from_unix(seconds: i64) -> rusqlite::Result<UtcDateTime> {
    UtcDateTime::from_unix_timestamp(seconds).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Integer, Box::new(e))
    })
}

fn events_error(error: rusqlite::Error) -> String {
    format!("events: {error}")
}

/// The columns [`read_event`] reads, in its order.
const EVENT_COLUMNS: &str = "account, id, calendar, title, starts_at, ends_at, all_day, url, \
                             status, popups, response, kind";

/// A cached event, without its organiser and attendees.
fn read_event(row: &rusqlite::Row<'_>) -> rusqlite::Result<Event> {
    let popups: Option<String> = row.get(9)?;
    Ok(Event {
        account: row.get(0)?,
        id: row.get(1)?,
        calendar: row.get(2)?,
        title: row.get(3)?,
        start: from_unix(row.get(4)?)?,
        end: from_unix(row.get(5)?)?,
        all_day: row.get(6)?,
        url: row.get(7)?,
        status: row.get(8)?,
        organizer: None,
        attendees: Vec::new(),
        popups: popups.map(|p| p.split(',').filter_map(|m| m.parse().ok()).collect()),
        response: row.get(10)?,
        kind: row.get(11)?,
    })
}

fn popups_text(popups: &[u32]) -> String {
    let minutes: Vec<String> = popups.iter().map(u32::to_string).collect();
    minutes.join(",")
}

/// The calendar cache (specs/97-google-connectors, R-19), in the app's one SQLite file.
impl EventStore for SqliteTaskStore {
    fn replace(
        &self,
        account: &str,
        from: UtcDateTime,
        to: UtcDateTime,
        events: &[Event],
    ) -> Result<(), String> {
        let mut db = self.db();
        let tx = db.transaction().map_err(events_error)?;
        tx.execute(
            "DELETE FROM events WHERE account = ?1 AND starts_at >= ?2 AND starts_at < ?3",
            params![account, unix(from), unix(to)],
        )
        .map_err(events_error)?;
        for e in events {
            tx.execute(
                "INSERT OR REPLACE INTO events
                 (account, id, calendar, title, starts_at, ends_at, all_day, url, status,
                  popups, response, kind)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    account,
                    e.id,
                    e.calendar,
                    e.title,
                    unix(e.start),
                    unix(e.end),
                    e.all_day,
                    e.url,
                    e.status,
                    e.popups.as_deref().map(popups_text),
                    e.response,
                    e.kind
                ],
            )
            .map_err(events_error)?;
            put_people(&tx, account, e).map_err(events_error)?;
        }
        self.plan_after(&tx, None);
        tx.commit().map_err(events_error)?;
        empty_log_after(&db);
        Ok(())
    }

    fn between(
        &self,
        account: Option<&str>,
        from: UtcDateTime,
        to: UtcDateTime,
    ) -> Result<Vec<Event>, String> {
        let db = self.db();
        let mut statement = db
            .prepare(&format!(
                "SELECT {EVENT_COLUMNS} FROM events
                 WHERE (?1 IS NULL OR account = ?1) AND starts_at >= ?2 AND starts_at < ?3
                 ORDER BY starts_at, id",
            ))
            .map_err(events_error)?;
        let mut people = db
            .prepare(
                "SELECT role, address, name FROM event_people
                 WHERE account = ?1 AND event_id = ?2 ORDER BY role DESC, position",
            )
            .map_err(events_error)?;
        let rows = statement
            .query_map(params![account, unix(from), unix(to)], read_event)
            .map_err(events_error)?;
        let mut events = rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(events_error)?;
        for event in &mut events {
            let rows = people
                .query_map(params![event.account, event.id], |row| {
                    let role: String = row.get(0)?;
                    let mailbox = Mailbox {
                        address: row.get(1)?,
                        name: row.get(2)?,
                    };
                    Ok((role, mailbox))
                })
                .map_err(events_error)?;
            for row in rows {
                let (role, mailbox) = row.map_err(events_error)?;
                if role == "organizer" {
                    event.organizer = Some(mailbox);
                } else {
                    event.attendees.push(mailbox);
                }
            }
        }
        Ok(events)
    }

    fn retain(&self, from: UtcDateTime, to: UtcDateTime) -> Result<usize, String> {
        let db = self.db();
        let gone = db
            .execute(
                "DELETE FROM events WHERE ends_at < ?1 OR starts_at >= ?2",
                params![unix(from), unix(to)],
            )
            .map_err(events_error)?;
        if gone > 0 {
            empty_log_after(&db);
        }
        Ok(gone)
    }
}

impl SqliteTaskStore {
    /// The cached events of every account that overlap `[from, to)`, an event of no length
    /// when it starts inside, by start (specs/232-calendar, R-12): also one that began before
    /// `from`, which [`EventStore::between`] leaves out. Organiser and attendees are not read;
    /// the Calendar section does not show them.
    pub fn events_overlapping(
        &self,
        from: UtcDateTime,
        to: UtcDateTime,
    ) -> Result<Vec<Event>, String> {
        events_between(&self.db(), from, to).map_err(events_error)
    }
}

/// [`SqliteTaskStore::events_overlapping`], on a connection the caller holds.
fn events_between(
    db: &Connection,
    from: UtcDateTime,
    to: UtcDateTime,
) -> rusqlite::Result<Vec<Event>> {
    let mut statement = db.prepare(&format!(
        "SELECT {EVENT_COLUMNS} FROM events
         WHERE starts_at < ?2 AND (ends_at > ?1 OR starts_at >= ?1)
         ORDER BY starts_at, account, id",
    ))?;
    let rows = statement.query_map(params![unix(from), unix(to)], read_event)?;
    rows.collect()
}

/// Stores an event's organiser and attendees in place of those it had (#353).
fn put_people(tx: &Transaction<'_>, account: &str, event: &Event) -> rusqlite::Result<()> {
    tx.execute(
        "DELETE FROM event_people WHERE account = ?1 AND event_id = ?2",
        params![account, event.id],
    )?;
    let organizer = event.organizer.iter().map(|m| ("organizer", m));
    let attendees = event.attendees.iter().map(|m| ("attendee", m));
    let mut positions = HashMap::new();
    for (role, mailbox) in organizer.chain(attendees) {
        let position = positions.entry(role).or_insert(0_i64);
        tx.execute(
            "INSERT INTO event_people (account, event_id, role, position, address, name)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                account,
                event.id,
                role,
                *position,
                mailbox.address,
                mailbox.name
            ],
        )?;
        *position += 1;
    }
    Ok(())
}

fn mail_error(error: rusqlite::Error) -> String {
    format!("mail: {error}")
}

/// The inbox metadata cache (specs/97-google-connectors, R-18, R-19).
impl MailStore for SqliteTaskStore {
    fn upsert(&self, threads: &[MailMeta]) -> Result<(), String> {
        let mut db = self.db();
        let tx = db.transaction().map_err(mail_error)?;
        for t in threads {
            tx.execute(
                "INSERT OR REPLACE INTO mail_meta
                 (account, id, subject, sender_address, sender_name, snippet, received_at,
                  labels, to_answer)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    t.account,
                    t.id,
                    t.subject,
                    t.sender.address,
                    t.sender.name,
                    t.snippet,
                    unix(t.received_at),
                    t.labels.join("\n"),
                    t.to_answer
                ],
            )
            .map_err(mail_error)?;
        }
        tx.commit().map_err(mail_error)?;
        empty_log_after(&db);
        Ok(())
    }

    fn all(&self, account: Option<&str>) -> Result<Vec<MailMeta>, String> {
        let db = self.db();
        let mut statement = db
            .prepare(
                "SELECT account, id, subject, sender_address, sender_name, snippet, received_at,
                        labels, to_answer
                 FROM mail_meta WHERE (?1 IS NULL OR account = ?1)
                 ORDER BY received_at DESC, id",
            )
            .map_err(mail_error)?;
        let rows = statement
            .query_map(params![account], |row| {
                let labels: String = row.get(7)?;
                Ok(MailMeta {
                    account: row.get(0)?,
                    id: row.get(1)?,
                    subject: row.get(2)?,
                    sender: Mailbox {
                        address: row.get(3)?,
                        name: row.get(4)?,
                    },
                    snippet: row.get(5)?,
                    received_at: from_unix(row.get(6)?)?,
                    labels: labels.lines().map(str::to_owned).collect(),
                    to_answer: row.get(8)?,
                })
            })
            .map_err(mail_error)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(mail_error)
    }

    fn retain(&self, now: UtcDateTime) -> Result<usize, String> {
        let db = self.db();
        let gone = db
            .execute(
                "DELETE FROM mail_meta WHERE received_at < ?1",
                params![unix(now - hyperme_core::sync::KEEP_MAIL)],
            )
            .map_err(mail_error)?;
        if gone > 0 {
            empty_log_after(&db);
        }
        Ok(gone)
    }
}

/// Mail threads hidden by the quick panel's Not now (spec 1049, 5.6): kept on disk, so a hidden
/// thread stays hidden across a restart until a newer message arrives.
impl SqliteTaskStore {
    /// Hides `thread` of `account`, whose last message is at `received_at` (Unix seconds) with
    /// `mark` (its sender and text, `panel_todo::mark`).
    pub fn hide_mail(
        &self,
        account: &str,
        thread: &str,
        received_at: i64,
        mark: &str,
    ) -> Result<(), String> {
        let db = self.db();
        db.execute(
            "INSERT OR REPLACE INTO mail_not_now (account, thread, received_at, mark)
             VALUES (?1, ?2, ?3, ?4)",
            params![account, thread, received_at, mark],
        )
        .map_err(mail_error)?;
        empty_log_after(&db);
        Ok(())
    }

    /// Shows `thread` of `account` again (⌘Z, or a newer message).
    pub fn unhide_mail(&self, account: &str, thread: &str) -> Result<(), String> {
        let db = self.db();
        db.execute(
            "DELETE FROM mail_not_now WHERE account = ?1 AND thread = ?2",
            params![account, thread],
        )
        .map_err(mail_error)?;
        empty_log_after(&db);
        Ok(())
    }

    /// Every hidden thread: account, thread, and the time and mark of its last message when
    /// hidden.
    pub fn hidden_mail(&self) -> Result<Vec<(String, String, i64, String)>, String> {
        let db = self.db();
        let mut statement = db
            .prepare("SELECT account, thread, received_at, mark FROM mail_not_now")
            .map_err(mail_error)?;
        let rows = statement
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(mail_error)?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(mail_error)
    }
}

/// Accounts marked "Sign in again" (specs/97-google-connectors, R-10, AC-4).
impl AccountStatusStore for SqliteTaskStore {
    fn sign_in_needed(&self, account: &str) -> Result<bool, String> {
        self.db()
            .query_row(
                "SELECT 1 FROM connector_sign_in WHERE account = ?1",
                params![account],
                |_| Ok(()),
            )
            .optional()
            .map(|found| found.is_some())
            .map_err(|error| format!("sign-in state: {error}"))
    }

    fn mark_sign_in_needed(&self, account: &str, at: UtcDateTime) -> Result<bool, String> {
        self.db()
            .execute(
                "INSERT OR IGNORE INTO connector_sign_in (account, since) VALUES (?1, ?2)",
                params![account, unix(at)],
            )
            .map(|inserted| inserted == 1)
            .map_err(|error| format!("sign-in state: {error}"))
    }

    fn clear(&self, account: &str) -> Result<(), String> {
        self.db()
            .execute(
                "DELETE FROM connector_sign_in WHERE account = ?1",
                params![account],
            )
            .map(drop)
            .map_err(|error| format!("sign-in state: {error}"))
    }
}

/// Why each connector server waits for the user (specs/166-gmail-approvals, R-8, R-16a).
impl ServerStatusStore for SqliteTaskStore {
    fn status(&self, account: &str, server: &str) -> Result<ServerStatus, String> {
        let error = |e: rusqlite::Error| format!("server state: {e}");
        let row = self
            .db()
            .query_row(
                "SELECT state, last_try, last_alert, held_back FROM connector_server_status
                 WHERE account = ?1 AND server = ?2",
                params![account, server],
                |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(error)?;
        let Some((state, last_try, last_alert, held_back)) = row else {
            return Ok(ServerStatus::default());
        };
        let day = |text: Option<String>| text.and_then(|t| parse_date(&t).ok());
        Ok(ServerStatus {
            state: state.as_deref().and_then(ServerState::parse),
            last_try: day(last_try),
            last_alert: day(last_alert),
            held_back: u32::try_from(held_back).unwrap_or(0),
        })
    }

    fn save(&self, account: &str, server: &str, status: &ServerStatus) -> Result<(), String> {
        self.db()
            .execute(
                "INSERT INTO connector_server_status
                     (account, server, state, last_try, last_alert, held_back)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT (account, server) DO UPDATE SET
                     state = ?3, last_try = ?4, last_alert = ?5, held_back = ?6",
                params![
                    account,
                    server,
                    status.state.map(ServerState::as_str),
                    status.last_try.map(date_text),
                    status.last_alert.map(date_text),
                    i64::from(status.held_back),
                ],
            )
            .map(drop)
            .map_err(|e| format!("server state: {e}"))
    }

    fn clear_account(&self, account: &str) -> Result<(), String> {
        self.db()
            .execute(
                "DELETE FROM connector_server_status WHERE account = ?1",
                params![account],
            )
            .map(drop)
            .map_err(|e| format!("server state: {e}"))
    }
}
