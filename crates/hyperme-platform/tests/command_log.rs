//! The Commands page (#231; docs/ux/commands-page.md): the log of commands in the history
//! database. Tests cite the page's acceptance criteria.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use hyperme_core::config::Retention;
use hyperme_core::schedule::Zone;
use hyperme_platform::history::{
    CommandGroup, CommandOutcome, HistorySettings, NewCommand, SqliteHistory,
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
    let store =
        SqliteHistory::open_with_clock(dir, settings, move || now.load(Ordering::SeqCst)).unwrap();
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
/// midnight, then gone; the record is taken once in the database (a second Undo finds
/// nothing), given back when the undo did not happen, and once undone the row says so.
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
    assert_eq!(store.take_command_undo(id, 101 * DAY_MS).unwrap(), None);
    let taken = store.take_command_undo(id, NOON).unwrap();
    assert_eq!(taken.as_deref(), Some("{\"Remove\":[]}"));
    assert_eq!(
        store.take_command_undo(id, NOON).unwrap(),
        None,
        "used once"
    );
    // "Edited since": the record goes back and survives a reopen of the database.
    store
        .command_undo_back(id, taken.as_deref().unwrap())
        .unwrap();
    drop(store);
    let (mut store, _) = open(&dir, true);
    assert!(row(&store, NOON).can_undo);
    assert!(store.take_command_undo(id, NOON).unwrap().is_some());
    store.command_undone(id).unwrap();
    let after = row(&store, NOON);
    assert_eq!(after.outcome, Some(CommandOutcome::Undone));
    assert!(!after.can_undo);
    assert_eq!(store.take_command_undo(id, NOON).unwrap(), None);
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
    assert!(store.take_command_undo(id, midnight).unwrap().is_none());
    assert!(store.take_command_undo(id, midnight - 1).unwrap().is_some());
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
    store.take_command_undo(id, NOON).unwrap();
    store.command_undone(id).unwrap();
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
    assert!(store.take_command_undo(id, NOON).unwrap().is_some());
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

/// AC-8 (review of PR 358): with history off, no column holds the task's title or the link
/// but the undo record, and that goes at the first cleanup after its midnight.
#[test]
fn history_off_keeps_the_title_only_in_the_undo_until_midnight() {
    let dir = temp_dir("history-off-scan");
    let (mut store, clock) = open(&dir, false);
    store
        .log_command(NewCommand {
            undo: Some("{\"Remove\":[{\"title\":\"Call the dentist\"}]}".to_owned()),
            link: Some("https://github.com/x/hyperme/issues/312".to_owned()),
            ..command("remind me to call the dentist", CommandOutcome::Done)
        })
        .unwrap();
    let holding =
        |values: Vec<String>, word: &str| values.into_iter().filter(|v| v.contains(word)).count();
    assert_eq!(
        holding(every_value(&dir), "dentist"),
        1,
        "the undo record only"
    );
    assert_eq!(holding(every_value(&dir), "issues/312"), 0);
    clock.store(101 * DAY_MS, Ordering::SeqCst);
    store.cleanup().unwrap();
    assert_eq!(holding(every_value(&dir), "dentist"), 0);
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
