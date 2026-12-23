//! The Commands page (#231; docs/ux/commands-page.md): the log of commands in the history
//! database. Tests cite the page's acceptance criteria.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use hyperme_core::config::Retention;
use hyperme_core::schedule::Zone;
use hyperme_platform::history::{
    ChatSettings, CommandGroup, CommandOutcome, HistorySettings, NewCommand, SqliteHistory, UndoEnd,
};
use time::{UtcDateTime, UtcOffset};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const NOON: i64 = 100 * DAY_MS + 12 * 60 * 60 * 1000;

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("command_log")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open(dir: &Path, enabled: bool) -> (SqliteHistory, Arc<AtomicI64>) {
    let clock = Arc::new(AtomicI64::new(NOON));
    let now = clock.clone();
    let settings = HistorySettings {
        enabled,
        retention: Retention::Days(30),
        size_limit_bytes: 1 << 30,
    };
    let store = SqliteHistory::open_with_clock(
        dir,
        settings,
        ChatSettings {
            keep: true,
            retention: Retention::Unlimited,
        },
        move || now.load(Ordering::SeqCst),
    )
    .unwrap();
    (store, clock)
}

fn command(said: &str, outcome: CommandOutcome) -> NewCommand {
    NewCommand {
        history_id: None,
        said: Some(said.to_owned()),
        tool: "add_tasks".to_owned(),
        label: "Task".to_owned(),
        field: Some("Call the dentist".to_owned()),
        fields: Some("{\"tasks\":[{\"title\":\"Call the dentist\"}]}".to_owned()),
        steps: Some("[\"Read as a task\",\"Added Call the dentist\"]".to_owned()),
        class: "local".to_owned(),
        outcome,
        link: None,
        undo: Some("{\"Remove\":[]}".to_owned()),
        trace_key: None,
        retry_of: None,
        account: None,
    }
}

/// AC-1 (spec 27, R-28): commands are listed newest first, in pages, with what was said, what
/// Hyper did and the outcome.
#[test]
fn commands_list_newest_first_in_pages() {
    let dir = temp_dir("pages");
    let (mut store, clock) = open(&dir, true);
    for n in 0..60 {
        clock.store(NOON - (60 - n) * 60_000, Ordering::SeqCst);
        store
            .log_command(command(&format!("remind me {n}"), CommandOutcome::Done))
            .unwrap();
    }
    let first = store
        .commands(None, 50, CommandGroup::All, "", NOON)
        .unwrap();
    assert_eq!(first.len(), 50);
    assert_eq!(first[0].said.as_deref(), Some("remind me 59"));
    assert_eq!(first[0].label, "Task");
    assert_eq!(first[0].field.as_deref(), Some("Call the dentist"));
    assert_eq!(first[0].outcome, Some(CommandOutcome::Done));
    let one = store.command(first[0].id, NOON).unwrap().unwrap();
    assert!(one.steps.unwrap().contains("Added Call the dentist"));
    let last = first.last().unwrap();
    let rest = store
        .commands(
            Some((last.started_ms, last.id)),
            50,
            CommandGroup::All,
            "",
            NOON,
        )
        .unwrap();
    assert_eq!(rest.len(), 10);
}

/// AC-2: Done lists done and confirmed, Needs a look failed, took too long and dropped, All
/// all six; search finds what was said, ignoring case and accents.
#[test]
fn groups_and_search() {
    let dir = temp_dir("groups");
    let (mut store, _) = open(&dir, true);
    use CommandOutcome::*;
    for (said, outcome) in [
        ("a", Done),
        ("b", Confirmed),
        ("c", Dropped),
        ("d", Undone),
        ("e", Failed),
        ("f", TookTooLong),
    ] {
        store.log_command(command(said, outcome)).unwrap();
    }
    let said = |store: &SqliteHistory, group, query| -> Vec<String> {
        let mut s: Vec<String> = store
            .commands(None, 50, group, query, NOON)
            .unwrap()
            .into_iter()
            .filter_map(|c| c.said)
            .collect();
        s.sort();
        s
    };
    assert_eq!(
        said(&store, CommandGroup::All, ""),
        ["a", "b", "c", "d", "e", "f"]
    );
    assert_eq!(said(&store, CommandGroup::Done, ""), ["a", "b"]);
    assert_eq!(said(&store, CommandGroup::NeedsLook, ""), ["c", "e", "f"]);
    store
        .log_command(command("Recuérdame la reunión", Done))
        .unwrap();
    assert_eq!(
        said(&store, CommandGroup::All, "REUNION"),
        ["Recuérdame la reunión"]
    );
}

/// AC-3 (spec 27, R-15a, C-5): Undo is there for a local action done today until local
/// midnight, then gone. An Undo marks the row and keeps the record until it ends: a second
/// Undo while one runs finds nothing; Kept (edited since) offers it again, after a reopen too;
/// a begun Undo the app never ended is handed out again as a retry; once undone the row says so.
#[test]
fn undo_lasts_until_midnight_and_once() {
    let dir = temp_dir("undo");
    let (mut store, _) = open(&dir, true);
    let id = store
        .log_command(command("remind me", CommandOutcome::Done))
        .unwrap();
    let row = |store: &SqliteHistory, now| {
        store
            .commands(None, 50, CommandGroup::All, "", now)
            .unwrap()[0]
            .clone()
    };
    assert!(row(&store, 101 * DAY_MS - 60_000).can_undo, "at 23:59");
    assert!(!row(&store, 101 * DAY_MS).can_undo, "after midnight");
    assert_eq!(store.begin_command_undo(id, 101 * DAY_MS).unwrap(), None);
    let take = store.begin_command_undo(id, NOON).unwrap().unwrap();
    assert_eq!(take.record, "{\"Remove\":[]}");
    assert!(!take.retry);
    assert_eq!(
        store.begin_command_undo(id, NOON).unwrap(),
        None,
        "one at a time"
    );
    // Edited since: the record stays, and survives a reopen of the database.
    store.end_command_undo(id, UndoEnd::Kept).unwrap();
    drop(store);
    let (mut store, _) = open(&dir, true);
    assert!(row(&store, NOON).can_undo);
    // Begun, then the app quit before it ended: the next Undo is a retry.
    store.begin_command_undo(id, NOON).unwrap().unwrap();
    drop(store);
    let (mut store, _) = open(&dir, true);
    let retry = store
        .begin_command_undo(id, NOON + 61_000)
        .unwrap()
        .unwrap();
    assert!(retry.retry);
    store.end_command_undo(id, UndoEnd::Undone).unwrap();
    let after = row(&store, NOON);
    assert_eq!(after.outcome, Some(CommandOutcome::Undone));
    assert!(!after.can_undo);
    assert_eq!(store.begin_command_undo(id, NOON).unwrap(), None);
}

/// Review of PR 358: "Undo anyway" that finds nothing to change drops the record, keeps the
/// outcome and does not move the count.
#[test]
fn nothing_left_drops_the_record_and_keeps_the_outcome() {
    let dir = temp_dir("nothing-left");
    let (mut store, _) = open(&dir, true);
    let id = store
        .log_command(command("remind me", CommandOutcome::Done))
        .unwrap();
    store.begin_command_undo(id, NOON).unwrap().unwrap();
    store.end_command_undo(id, UndoEnd::NothingLeft).unwrap();
    let row = store.command(id, NOON).unwrap().unwrap();
    assert_eq!(row.outcome, Some(CommandOutcome::Done));
    assert!(!row.can_undo);
    assert_eq!(store.usage_days().unwrap()[0].commands, [1, 0, 0, 0, 0, 0]);
}

/// AC-3: Undo lasts until the next local midnight in the history's zone, across a daylight-saving
/// change: a zone at +1 that moves to +2 at 01:00 UTC on day 101 still ends Undo at its 00:00.
#[test]
fn undo_ends_at_local_midnight_across_daylight_saving() {
    struct Spring;
    impl Zone for Spring {
        fn offset_at(&self, at: UtcDateTime) -> UtcOffset {
            let hours = if at.unix_timestamp() * 1000 >= 101 * DAY_MS + 3_600_000 {
                2
            } else {
                1
            };
            UtcOffset::from_hms(hours, 0, 0).unwrap()
        }
    }
    let dir = temp_dir("dst");
    let (mut store, _) = open(&dir, true);
    store.set_usage_zone(Box::new(Spring));
    let id = store
        .log_command(command("remind me", CommandOutcome::Done))
        .unwrap();
    // Local midnight starting day 101 at +1 is 23:00 UTC on day 100.
    let midnight = 101 * DAY_MS - 3_600_000;
    assert!(store.begin_command_undo(id, midnight).unwrap().is_none());
    assert!(
        store
            .begin_command_undo(id, midnight - 1)
            .unwrap()
            .is_some()
    );
}

/// AC-1, AC-3: one call at a command's end feeds the page and Insights' totals by outcome (spec 235,
/// R-1); an Undo on the page moves the count from Done to Undone; Clear history empties the
/// log with the rest of the history.
#[test]
fn the_log_and_the_totals_agree_and_clear_history_clears() {
    let dir = temp_dir("totals");
    let (mut store, _) = open(&dir, true);
    let id = store
        .log_command(command("a", CommandOutcome::Done))
        .unwrap();
    store
        .log_command(command("b", CommandOutcome::Failed))
        .unwrap();
    let counts = |store: &SqliteHistory| store.usage_days().unwrap()[0].commands;
    assert_eq!(counts(&store), [1, 0, 0, 0, 1, 0]);
    store.begin_command_undo(id, NOON).unwrap().unwrap();
    store.end_command_undo(id, UndoEnd::Undone).unwrap();
    store.command_undone(id).unwrap();
    assert_eq!(counts(&store), [0, 0, 0, 1, 1, 0]);
    store.clear_history().unwrap();
    assert!(
        store
            .commands(None, 50, CommandGroup::All, "", NOON)
            .unwrap()
            .is_empty()
    );
}

/// AC-8: with history off, a command keeps only numbers and its tool's label, never the words
/// or the field; Undo still works on today's local actions.
#[test]
fn history_off_keeps_no_words() {
    let dir = temp_dir("history-off");
    let (mut store, _) = open(&dir, false);
    let id = store
        .log_command(command(
            "remind me to call the dentist",
            CommandOutcome::Done,
        ))
        .unwrap();
    let row = &store
        .commands(None, 50, CommandGroup::All, "", NOON)
        .unwrap()[0];
    assert_eq!(row.said, None);
    assert_eq!(row.field, None);
    assert_eq!((row.fields.as_deref(), row.steps.as_deref()), (None, None));
    assert_eq!(row.label, "Task");
    assert!(row.can_undo);
    assert!(store.begin_command_undo(id, NOON).unwrap().is_some());
}

/// AC-8, spec 27 R-28 as amended: rows follow the history's days; deleting a row deletes it.
#[test]
fn rows_follow_the_retention() {
    let dir = temp_dir("retention");
    let (mut store, clock) = open(&dir, true);
    store
        .log_command(command("old", CommandOutcome::Done))
        .unwrap();
    clock.fetch_add(31 * DAY_MS, Ordering::SeqCst);
    store.cleanup().unwrap();
    assert!(
        store
            .commands(None, 50, CommandGroup::All, "", NOON)
            .unwrap()
            .is_empty()
    );
    let id2 = store
        .log_command(command("new", CommandOutcome::Done))
        .unwrap();
    store.delete_command(id2).unwrap();
    assert!(
        store
            .commands(None, 50, CommandGroup::All, "", NOON)
            .unwrap()
            .is_empty()
    );
}

/// Every text in every column of the command log, for the history-off scan.
fn every_value(dir: &Path) -> Vec<String> {
    let db = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
    let mut query = db.prepare("SELECT * FROM command_log").unwrap();
    let columns = query.column_count();
    let mut rows = query.query([]).unwrap();
    let mut out = Vec::new();
    while let Some(r) = rows.next().unwrap() {
        for i in 0..columns {
            if let Ok(Some(text)) = r.get::<_, Option<String>>(i) {
                out.push(text);
            }
        }
    }
    out
}

/// AC-8, spec 27 AC-13 (review of PR 358): with history off, nothing of the words is written:
/// no column holds the task's title (the undo record is in memory) or the link. Undo works
/// until midnight, and not after the app quits (a new store has no record).
#[test]
fn history_off_writes_nothing_of_the_words() {
    let dir = temp_dir("history-off-scan");
    let (mut store, clock) = open(&dir, false);
    let new = || NewCommand {
        undo: Some("{\"Remove\":[{\"title\":\"Call the dentist\"}]}".to_owned()),
        link: Some("https://github.com/x/hyperme/issues/312".to_owned()),
        ..command("remind me to call the dentist", CommandOutcome::Done)
    };
    let id = store.log_command(new()).unwrap();
    let holding = |word: &str| {
        every_value(&dir)
            .into_iter()
            .filter(|v| v.contains(word))
            .count()
    };
    assert_eq!(holding("dentist"), 0);
    assert_eq!(holding("issues/312"), 0);
    let take = store.begin_command_undo(id, NOON).unwrap().unwrap();
    assert!(take.record.contains("dentist"), "held in memory");
    store.end_command_undo(id, UndoEnd::Kept).unwrap();
    assert!(store.command(id, NOON).unwrap().unwrap().can_undo);
    // At midnight the held record goes.
    clock.store(101 * DAY_MS, Ordering::SeqCst);
    store.expire_command_undo().unwrap();
    assert_eq!(
        store.begin_command_undo(id, 101 * DAY_MS - 1).unwrap(),
        None
    );
    // After a quit: nothing to undo.
    clock.store(NOON, Ordering::SeqCst);
    let id = store.log_command(new()).unwrap();
    drop(store);
    let (mut store, _) = open(&dir, false);
    assert!(!store.command(id, NOON).unwrap().unwrap().can_undo);
    assert_eq!(store.begin_command_undo(id, NOON).unwrap(), None);
}

/// With history on, an expired undo record is dropped at midnight (the app's timer), and the
/// history file overwrites what it deletes (`secure_delete`): a deleted row's words are not
/// left in free pages.
#[test]
fn an_expired_undo_record_is_dropped_and_overwritten() {
    let dir = temp_dir("expired");
    let (mut store, clock) = open(&dir, true);
    let id = store
        .log_command(NewCommand {
            undo: Some("{\"Remove\":[{\"title\":\"Water the plants\"}]}".to_owned()),
            ..command(&"Feed the cat ".repeat(400), CommandOutcome::Done)
        })
        .unwrap();
    assert_eq!(store.next_undo_expiry_ms(), 101 * DAY_MS);
    clock.store(101 * DAY_MS, Ordering::SeqCst);
    store.expire_command_undo().unwrap();
    assert_eq!(
        store.begin_command_undo(id, 101 * DAY_MS - 1).unwrap(),
        None
    );
    store.delete_command(id).unwrap();
    drop(store);
    let bytes = std::fs::read(dir.join("history.sqlite3")).unwrap();
    let wal = std::fs::read(dir.join("history.sqlite3-wal")).unwrap_or_default();
    let found = |b: &[u8], w: &[u8]| b.windows(w.len()).any(|x| x == w);
    for word in [&b"Water the plants"[..], b"Feed the cat"] {
        assert!(
            !found(&bytes, word) && !found(&wal, word),
            "nothing left in free pages"
        );
    }
}

/// AC-2: an outcome a newer build wrote shows as unknown under Needs a look, never as Done.
#[test]
fn an_unknown_outcome_needs_a_look() {
    let dir = temp_dir("unknown");
    let (mut store, _) = open(&dir, true);
    let id = store
        .log_command(command("a", CommandOutcome::Done))
        .unwrap();
    let db = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
    db.execute(
        "UPDATE command_log SET outcome = 'paused' WHERE id = ?1",
        [id],
    )
    .unwrap();
    let rows = store
        .commands(None, 50, CommandGroup::NeedsLook, "", NOON)
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].outcome, None);
    assert!(
        store
            .commands(None, 50, CommandGroup::Done, "", NOON)
            .unwrap()
            .is_empty()
    );
    assert_eq!(store.command(id, NOON).unwrap().unwrap().outcome, None);
}

/// Review of PR 365 (spec 235, R-1): the row and the day's count are one transaction; when the
/// count cannot be written, the row is not either.
#[test]
fn the_row_and_the_count_are_written_together_or_not_at_all() {
    let dir = temp_dir("together");
    let (mut store, _) = open(&dir, true);
    store
        .log_command(command("first", CommandOutcome::Done))
        .unwrap();
    let raw = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
    raw.execute_batch("ALTER TABLE usage_day RENAME TO usage_day_gone")
        .unwrap();
    assert!(
        store
            .log_command(command("second", CommandOutcome::Failed))
            .is_err()
    );
    raw.execute_batch("ALTER TABLE usage_day_gone RENAME TO usage_day")
        .unwrap();
    let said: Vec<String> = store
        .commands(None, 50, CommandGroup::All, "", NOON)
        .unwrap()
        .into_iter()
        .filter_map(|c| c.said)
        .collect();
    assert_eq!(said, ["first"], "no row without its count");
    assert_eq!(store.usage_days().unwrap()[0].commands, [1, 0, 0, 0, 0, 0]);
}

/// Review of PR 365: a row keeps its trace key and the row it retried.
#[test]
fn a_row_keeps_its_trace_key_and_what_it_retried() {
    let dir = temp_dir("keys");
    let (mut store, _) = open(&dir, true);
    let first = store
        .log_command(NewCommand {
            trace_key: Some(1_795_000_000_123_456),
            ..command("a", CommandOutcome::Failed)
        })
        .unwrap();
    let again = store
        .log_command(NewCommand {
            retry_of: Some(first),
            ..command("a", CommandOutcome::Confirmed)
        })
        .unwrap();
    let first_row = store.command(first, NOON).unwrap().unwrap();
    assert_eq!(first_row.trace_key, Some(1_795_000_000_123_456));
    assert_eq!(
        store.command(again, NOON).unwrap().unwrap().retry_of,
        Some(first)
    );
}

/// Review of PR 365: how long `log_command` holds the history lock, on a real file with a
/// month of rows: the most the next dictation's key-down can wait behind a command's row.
/// A measurement, run in release mode:
///   cargo test --release -p hyperme-platform --test command_log -- --ignored --nocapture
#[test]
#[ignore = "a measurement: run with --release -- --ignored --nocapture"]
fn the_log_write_is_short() {
    let dir = temp_dir("cost");
    let (mut store, _) = open(&dir, true);
    for n in 0..1500 {
        store
            .log_command(command(&format!("warm {n}"), CommandOutcome::Done))
            .unwrap();
    }
    let mut us: Vec<u64> = (0..1000)
        .map(|n| {
            let start = std::time::Instant::now();
            store
                .log_command(command(&format!("remind me {n}"), CommandOutcome::Done))
                .unwrap();
            start.elapsed().as_micros() as u64
        })
        .collect();
    us.sort_unstable();
    let at = |p: usize| us[(us.len() * p / 100).min(us.len() - 1)];
    println!(
        "\n| log_command, µs | p50 | p90 | p99 | max |\n| --- | --- | --- | --- | --- |\n| 1000 writes | {} | {} | {} | {} |",
        at(50),
        at(90),
        at(99),
        us[us.len() - 1]
    );
}

/// A confirmed ticket to `account`, or one that ended `outcome`.
fn ticket(account: &str, outcome: CommandOutcome) -> NewCommand {
    NewCommand {
        tool: "create_ticket".to_owned(),
        label: "Ticket".to_owned(),
        class: "outside".to_owned(),
        undo: None,
        account: Some(account.to_owned()),
        ..command("create a ticket for this", outcome)
    }
}

/// Spec 382 AC-10, R-16b: "last used" is the tracker account of the newest ticket that ended
/// confirmed; Esc (dropped), a refused write (failed) and a timeout never change it; with
/// history off, or the row deleted, there is none.
#[test]
fn the_last_ticket_account_is_the_newest_confirmed_one() {
    let dir = temp_dir("last-ticket");
    let (mut store, clock) = open(&dir, true);
    assert_eq!(store.last_ticket_account("create_ticket").unwrap(), None);
    clock.store(NOON + 1, Ordering::SeqCst);
    store
        .log_command(ticket("github:work", CommandOutcome::Confirmed))
        .unwrap();
    for (n, outcome) in [
        CommandOutcome::Dropped,
        CommandOutcome::Failed,
        CommandOutcome::TookTooLong,
    ]
    .into_iter()
    .enumerate()
    {
        clock.store(NOON + 2 + n as i64, Ordering::SeqCst);
        store.log_command(ticket("linear:test", outcome)).unwrap();
    }
    // Another tool's confirmed row is not a ticket.
    store
        .log_command(NewCommand {
            account: Some("linear:test".to_owned()),
            ..command("x", CommandOutcome::Confirmed)
        })
        .unwrap();
    assert_eq!(
        store
            .last_ticket_account("create_ticket")
            .unwrap()
            .as_deref(),
        Some("github:work")
    );

    clock.store(NOON + 10, Ordering::SeqCst);
    let made = store
        .log_command(ticket("linear:test", CommandOutcome::Confirmed))
        .unwrap();
    assert_eq!(
        store
            .last_ticket_account("create_ticket")
            .unwrap()
            .as_deref(),
        Some("linear:test")
    );
    store.delete_command(made).unwrap();
    assert_eq!(
        store
            .last_ticket_account("create_ticket")
            .unwrap()
            .as_deref(),
        Some("github:work")
    );
    drop(store);

    // The history switched off: no last tracker, and none is kept from now on.
    let (mut off, _) = open(&dir, false);
    assert_eq!(off.last_ticket_account("create_ticket").unwrap(), None);
    off.log_command(ticket("linear:test", CommandOutcome::Confirmed))
        .unwrap();
    drop(off);
    let (on, _) = open(&dir, true);
    assert_eq!(
        on.last_ticket_account("create_ticket").unwrap().as_deref(),
        Some("github:work")
    );
}

/// Spec 382 slice 5: a log from before the `account` column gets it, and its rows read as no
/// last ticket.
#[test]
fn an_older_log_gets_the_account_column() {
    let dir = temp_dir("account-column");
    {
        let (mut store, _) = open(&dir, true);
        store
            .log_command(ticket("github:work", CommandOutcome::Confirmed))
            .unwrap();
    }
    let db = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
    db.execute_batch(
        "UPDATE command_log SET account = NULL; ALTER TABLE command_log DROP COLUMN account;",
    )
    .unwrap();
    drop(db);
    let (store, _) = open(&dir, true);
    assert_eq!(store.last_ticket_account("create_ticket").unwrap(), None);
    // The rows written before the column are still there (review of PR 430).
    let rows = store
        .commands(None, 10, CommandGroup::All, "", NOON)
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].tool, "create_ticket");
    assert_eq!(rows[0].outcome, Some(CommandOutcome::Confirmed));
}
