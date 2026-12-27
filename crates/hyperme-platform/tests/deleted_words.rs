//! What is deleted is overwritten in the files of the to-dos and of the dictionary (issue #1429).
//! All invented.

use std::path::{Path, PathBuf};

use hyperme_core::alerts::PlanTime;
use hyperme_core::connectors::AccountData;
use hyperme_core::dictionary::Term;
use hyperme_core::people::Mailbox;
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{Event, EventStore, MailMeta, MailStore};
use hyperme_core::tasks::{Due, NewTask, RevertStep, Source, TaskGuard, TaskStore, TaskUpdate};
use hyperme_platform::dictionary_store::{self, DictionaryStore};
use hyperme_platform::task_store::SqliteTaskStore;
use rusqlite::Connection;
use rusqlite::types::Value;
use time::{Date, Duration, Month, Time, UtcDateTime, UtcOffset};

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("deleted_words")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Which of these words are in some file of the folder, a write-ahead log included.
fn found<'a>(dir: &Path, words: &[&'a str]) -> Vec<(String, &'a str)> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let bytes = std::fs::read(&path).unwrap();
        for word in words {
            if bytes
                .windows(word.len())
                .any(|there| there == word.as_bytes())
            {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                all.push((name, *word));
            }
        }
    }
    all
}

const NOTHING: Vec<(String, &str)> = Vec::new();

fn todo(title: &str, notes: &str) -> NewTask {
    NewTask {
        title: title.into(),
        notes: Some(notes.into()),
        day: None,
        due: None,
        source: Source::HyperMe,
        blocked_by: vec![],
        created_at: 0,
        arrived_day: Date::from_calendar_date(2026, Month::November, 25).unwrap(),
        check_date: false,
    }
}

fn nine() -> UtcDateTime {
    let day = Date::from_calendar_date(2026, Month::November, 27).unwrap();
    UtcDateTime::new(day, Time::from_hms(9, 0, 0).unwrap())
}

fn event(id: &str, title: &str, guest: &str) -> Event {
    Event {
        account: "google:work".into(),
        id: id.into(),
        calendar: None,
        title: title.into(),
        start: nine(),
        end: nine() + Duration::hours(1),
        all_day: false,
        url: None,
        status: None,
        organizer: None,
        attendees: vec![Mailbox {
            address: None,
            name: Some(guest.into()),
        }],
        popups: None,
        response: None,
        kind: None,
    }
}

fn mail(id: &str, subject: &str, snippet: &str) -> MailMeta {
    MailMeta {
        account: "google:work".into(),
        id: id.into(),
        subject: subject.into(),
        sender: Mailbox {
            address: None,
            name: Some("Synthetic Sender".into()),
        },
        snippet: snippet.into(),
        received_at: nine(),
        labels: Vec::new(),
        to_answer: false,
    }
}

/// A deleted to-do, and the words an edit took away, are in no file while the app still runs.
#[tokio::test]
async fn a_deleted_to_do_leaves_no_words() {
    let dir = temp_dir("to_do");
    let store = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
    let kept = store.add(todo("Water the plants", "twice")).await.unwrap();
    let gone = store
        .add(todo("Order the lanterns", &"by the harbour ".repeat(600)))
        .await
        .unwrap();
    assert_eq!(found(&dir, &["Order the lanterns"]).len(), 1);
    store.remove(gone).await.unwrap();
    assert_eq!(
        found(&dir, &["Order the lanterns", "by the harbour"]),
        NOTHING
    );

    let change = TaskUpdate {
        title: Some("Feed the cat".into()),
        ..TaskUpdate::default()
    };
    store.update(kept, change).await.unwrap();
    assert_eq!(found(&dir, &["Water the plants"]), NOTHING);
    assert_eq!(found(&dir, &["Feed the cat"]).len(), 1);
}

/// The same for an event the next sync no longer has, and for all that is kept of an account that
/// is disconnected.
#[test]
fn dropped_events_and_mail_leave_no_words() {
    let dir = temp_dir("account");
    let store = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
    let (from, to) = (nine() - Duration::DAY, nine() + Duration::DAY);
    let old = event("a", "Picnic on the hill", "Guest Example");
    store.replace("google:work", from, to, &[old]).unwrap();
    let new = event("b", "Lunch indoors", "Other Person");
    store.replace("google:work", from, to, &[new]).unwrap();
    assert_eq!(
        found(&dir, &["Picnic on the hill", "Guest Example"]),
        NOTHING
    );

    let first = mail("t1", "About the kites", "they fly high");
    store.upsert(&[first]).unwrap();
    store
        .upsert(&[mail("t1", "About the boats", "they float")])
        .unwrap();
    assert_eq!(found(&dir, &["About the kites", "they fly high"]), NOTHING);
    let mark = "Synthetic Sender\nsee you at the pier";
    store.hide_mail("google:work", "t2", 0, mark).unwrap();
    store.delete_account("google:work").unwrap();
    let gone = [
        "see you at the pier",
        "Lunch indoors",
        "Other Person",
        "About the boats",
        "they float",
    ];
    assert_eq!(found(&dir, &gone), NOTHING);
}

/// The same for every other way that words go: Undo of an added to-do, a ticket that is reworded, what
/// got too old, and a hidden mail thread.
#[tokio::test]
async fn no_other_way_out_leaves_words() {
    let dir = temp_dir("other_ways");
    let store = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
    let id = store.add(todo("Order the lanterns", "")).await.unwrap();
    let open = store.open().await.unwrap();
    let added = open.iter().find(|task| task.id == id).unwrap();
    let undo = vec![RevertStep::Remove(TaskGuard::of(added))];
    assert_eq!(store.revert(undo, false).await.unwrap(), 1);
    assert_eq!(found(&dir, &["Order the lanterns"]), NOTHING, "undone");

    let ticket = |title: &str| NewTask {
        source: Source::Mirror {
            name: "github".into(),
            account: None,
            reference: "7".into(),
            url: None,
            untrusted: false,
        },
        ..todo(title, "")
    };
    store
        .upsert_mirror(ticket("Paint the fence"), None)
        .await
        .unwrap();
    store
        .upsert_mirror(ticket("Mend the gate"), None)
        .await
        .unwrap();
    assert_eq!(found(&dir, &["Paint the fence"]), NOTHING, "reworded");

    let (from, to) = (nine() - Duration::DAY, nine() + Duration::DAY);
    let old = event("a", "Picnic on the hill", "Guest Example");
    store.replace("google:work", from, to, &[old]).unwrap();
    let later = nine() + Duration::days(60);
    assert_eq!(EventStore::retain(&store, later, later).unwrap(), 1);
    assert_eq!(
        found(&dir, &["Picnic on the hill"]),
        NOTHING,
        "an old event"
    );
    store.upsert(&[mail("t1", "About the kites", "")]).unwrap();
    assert_eq!(MailStore::retain(&store, later).unwrap(), 1);
    assert_eq!(found(&dir, &["About the kites"]), NOTHING, "old mail");

    store
        .hide_mail("google:work", "t1", 0, "see you at the pier")
        .unwrap();
    store
        .hide_mail("google:work", "t1", 1, "the boat is late")
        .unwrap();
    assert_eq!(
        found(&dir, &["see you at the pier"]),
        NOTHING,
        "hidden again"
    );
    store.unhide_mail("google:work", "t1").unwrap();
    assert_eq!(found(&dir, &["the boat is late"]), NOTHING, "shown again");
}

/// The clock the alerts are planned by: an hour before `nine`.
struct Eight;

impl Zone for Eight {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

impl PlanTime for Eight {
    fn plan_now(&self) -> UtcDateTime {
        nine() - Duration::HOUR
    }
}

/// The same with the alerts on (#1291), as in the app: each of these writes also plans them, in its
/// own transaction, and the words still go.
#[tokio::test]
async fn words_go_while_alerts_are_planned() {
    let dir = temp_dir("alerts");
    let path = dir.join("hyperme.sqlite3");
    let store = SqliteTaskStore::open(&path).unwrap();
    store.plan_alerts_by(std::sync::Arc::new(Eight));
    let alerts = |of: &str| {
        let is_one = |row: &&String| row.starts_with("alert: ") && row.contains(of);
        rows(&path).iter().filter(is_one).count()
    };
    let at_ten = |title: &str| NewTask {
        due: Some(Due {
            date: nine().date(),
            time: Some(Time::from_hms(10, 0, 0).unwrap()),
        }),
        ..todo(title, "")
    };

    let id = store.add(at_ten("Order the lanterns")).await.unwrap();
    assert_eq!(alerts("task:"), 2);
    let change = TaskUpdate {
        title: Some("Water the plants".into()),
        ..TaskUpdate::default()
    };
    store.update(id, change).await.unwrap();
    assert_eq!(found(&dir, &["Order the lanterns"]), NOTHING, "reworded");
    assert_eq!(alerts("task:"), 2);
    store.remove(id).await.unwrap();
    assert_eq!(found(&dir, &["Water the plants"]), NOTHING, "deleted");
    assert_eq!(alerts("task:"), 0);

    let id = store.add(at_ten("Paint the fence")).await.unwrap();
    assert_eq!(alerts("task:"), 2);
    let added = store.open().await.unwrap();
    let added = added.iter().find(|task| task.id == id).unwrap();
    let undo = vec![RevertStep::Remove(TaskGuard::of(added))];
    assert_eq!(store.revert(undo, false).await.unwrap(), 1);
    assert_eq!(found(&dir, &["Paint the fence"]), NOTHING, "undone");
    assert_eq!(alerts("task:"), 0);

    let (from, to) = (nine() - Duration::DAY, nine() + Duration::DAY);
    let old = event("a", "Picnic on the hill", "Guest Example");
    store.replace("google:work", from, to, &[old]).unwrap();
    assert_eq!(alerts("meeting:"), 1);
    let new = event("b", "Lunch indoors", "Other Person");
    store.replace("google:work", from, to, &[new]).unwrap();
    let gone = ["Picnic on the hill", "Guest Example"];
    assert_eq!(found(&dir, &gone), NOTHING, "an event that went");
    assert_eq!(alerts("meeting:"), 1);
    store.delete_account("google:work").unwrap();
    let gone = ["Lunch indoors", "Other Person"];
    assert_eq!(found(&dir, &gone), NOTHING, "disconnected");
    assert_eq!(alerts("meeting:"), 0);
}

/// The same for a word of the dictionary, how it was heard, and a suggestion. One that HyperMe learned
/// stays in the list of those not to learn again (spec 93, R-19).
#[test]
fn a_deleted_dictionary_word_leaves_nothing() {
    let dir = temp_dir("dictionary");
    let mut store = DictionaryStore::open(&dir.join("dictionary.sqlite")).unwrap();
    let term = |written: &str, heard: &str| Term {
        written: written.into(),
        heard: vec![heard.into()],
    };
    let both = vec![term("Zubrowka", "sue brofka"), term("Kestrel", "kes trill")];
    store.save(both, dictionary_store::Source::Manual).unwrap();
    store
        .note_suggestion("Quillfern", "quill fan", None)
        .unwrap();
    assert_eq!(
        found(&dir, &["Zubrowka", "sue brofka", "quill fan"]).len(),
        3
    );
    let one = vec![term("Kestrel", "kes trill")];
    store.save(one, dictionary_store::Source::Manual).unwrap();
    store.drop_suggestion("Quillfern", "quill fan").unwrap();
    let gone = ["Zubrowka", "sue brofka", "Quillfern", "quill fan"];
    assert_eq!(found(&dir, &gone), NOTHING);
    assert_eq!(found(&dir, &["Kestrel"]).len(), 1);
}

/// Every row of every table, to compare.
fn rows(path: &Path) -> Vec<String> {
    let db = Connection::open(path).unwrap();
    let mut names = db
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
        .unwrap();
    let names: Vec<String> = names
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let mut all = Vec::new();
    for name in names {
        let mut query = db.prepare(&format!("SELECT * FROM {name}")).unwrap();
        let columns = query.column_count();
        let mut rows = query.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let row: Vec<Value> = (0..columns).map(|n| row.get(n).unwrap()).collect();
            all.push(format!("{name}: {row:?}"));
        }
    }
    all
}

fn pragma(path: &Path, name: &str) -> String {
    let db = Connection::open(path).unwrap();
    let value: Value = db
        .query_row(&format!("PRAGMA {name}"), [], |r| r.get(0))
        .unwrap();
    format!("{value:?}")
}

/// The to-dos of a HyperMe from before #1429: 400 are there, and 400 were deleted and are still in
/// the file.
fn old_to_dos(dir: &Path) -> PathBuf {
    let path = dir.join("hyperme.sqlite3");
    drop(SqliteTaskStore::open(&path).unwrap());
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "PRAGMA application_id = 0;
         PRAGMA secure_delete = OFF;
         BEGIN;
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 800)
         INSERT INTO task (title, notes, created_at, arrived_day)
         SELECT iif(i % 2, 'kept', 'deleted') || ' errand ' || i, printf('%.*c', 300, 'x'),
                i, '2026-11-25' FROM n;
         INSERT INTO task_block (blocked, blocker) VALUES (3, 1), (5, 3);
         COMMIT;
         DELETE FROM task WHERE title LIKE 'deleted%';",
    )
    .unwrap();
    drop(db);
    assert_eq!(
        found(dir, &["deleted errand"]).len(),
        1,
        "an old file has them"
    );
    path
}

/// The one rebuild takes out what was deleted before, changes no row, and is not done again.
#[test]
fn an_old_file_is_rebuilt_once() {
    let dir = temp_dir("rebuilt");
    let path = old_to_dos(&dir);
    let (before, schema) = (rows(&path), pragma(&path, "user_version"));
    let store = SqliteTaskStore::open(&path).unwrap();
    assert!(store.rebuild_once().unwrap());
    assert_eq!(found(&dir, &["deleted errand"]), NOTHING);
    assert!(
        !store.rebuild_once().unwrap(),
        "once in the life of the file"
    );
    drop(store);
    assert_eq!(rows(&path), before);
    assert_eq!(pragma(&path, "user_version"), schema);
    assert_eq!(pragma(&path, "journal_mode"), "Text(\"wal\")");
    let store = SqliteTaskStore::open(&path).unwrap();
    assert!(!store.rebuild_once().unwrap(), "nor at the next start");
}

/// The same for the dictionary.
#[test]
fn an_old_dictionary_is_rebuilt_once() {
    let dir = temp_dir("rebuilt_dictionary");
    let path = dir.join("dictionary.sqlite");
    drop(DictionaryStore::open(&path).unwrap());
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "PRAGMA application_id = 0;
         PRAGMA secure_delete = OFF;
         INSERT INTO entry (written, position, source, created_ms)
         VALUES ('Zubrowka', 0, 'manual', 1), ('Kestrel', 1, 'manual', 2);
         INSERT INTO heard (entry_id, heard, position, source, created_ms)
         VALUES (2, 'kes trill', 0, 'learned', 2);
         DELETE FROM entry WHERE id = 1;",
    )
    .unwrap();
    drop(db);
    assert_eq!(found(&dir, &["Zubrowka"]).len(), 1);
    let before = rows(&path);
    let mut store = DictionaryStore::open(&path).unwrap();
    assert!(store.rebuild_once().unwrap());
    assert!(!store.rebuild_once().unwrap());
    drop(store);
    assert_eq!(found(&dir, &["Zubrowka"]), NOTHING);
    assert_eq!(rows(&path), before);
}

const TO_REBUILD: &str = "HYPERME_TEST_TO_REBUILD";

/// Run by [`a_rebuild_that_stops_changes_nothing`] in a program of its own.
#[test]
#[ignore = "only as the child of the test below"]
fn rebuilds_for_its_parent() {
    let Some(path) = std::env::var_os(TO_REBUILD) else {
        return;
    };
    let store = SqliteTaskStore::open(Path::new(&path)).unwrap();
    assert!(store.rebuild_once().unwrap());
}

/// Stopped by the system in the middle of a write, or told that it cannot be written, as the rebuild
/// writes its log: each to-do is there, the file is whole, and the next start rebuilds it.
///
/// The limit on a file's size stands for both: a write past it ends the program, or fails when the
/// signal is ignored (as a write error; a full disk is another code on the same path).
#[cfg(unix)]
#[test]
fn a_rebuild_that_stops_changes_nothing() {
    for (how, trap) in [("killed", ""), ("no_room", "trap '' XFSZ; ")] {
        let (mut stopped, mut done) = (0, 0);
        for tenth in 0..=12 {
            let dir = temp_dir(&format!("{how}_{tenth}"));
            let path = old_to_dos(&dir);
            let before = rows(&path);
            let blocks = std::fs::metadata(&path).unwrap().len() / 512 * tenth / 10;
            let child = std::process::Command::new("sh")
                .arg("-c")
                .arg(format!(
                    "{trap}ulimit -c 0; ulimit -f {blocks}; exec \"$0\" \"$@\""
                ))
                .arg(std::env::current_exe().unwrap())
                .args(["--exact", "rebuilds_for_its_parent", "--ignored"])
                .env(TO_REBUILD, &path)
                .output()
                .unwrap();
            if child.status.success() {
                done += 1;
            } else {
                stopped += 1;
            }
            assert_eq!(rows(&path), before, "{how} at {tenth}");
            assert_eq!(pragma(&path, "integrity_check"), "Text(\"ok\")");
            let store = SqliteTaskStore::open(&path).unwrap();
            let again = store.rebuild_once().unwrap();
            assert_eq!(again, !child.status.success(), "{how} at {tenth}");
            assert_eq!(
                found(&dir, &["deleted errand"]),
                NOTHING,
                "{how} at {tenth}"
            );
            drop(store);
            assert_eq!(rows(&path), before, "{how} at {tenth}");
        }
        assert!(
            stopped > 2 && done > 0,
            "{how}: {stopped} stopped, {done} done"
        );
    }
}

/// Stopped after the new pages are in the log and before they are in the file: the deleted words are
/// still there, so the next start does it again.
#[test]
fn a_stop_before_the_log_is_emptied() {
    let dir = temp_dir("before_the_log");
    let path = old_to_dos(&dir);
    let before = rows(&path);
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA wal_autocheckpoint = 0; VACUUM;")
        .unwrap();
    let stopped = temp_dir("before_the_log_copy");
    for name in ["hyperme.sqlite3", "hyperme.sqlite3-wal"] {
        std::fs::copy(dir.join(name), stopped.join(name)).unwrap();
    }
    assert_eq!(found(&stopped, &["deleted errand"]).len(), 1);
    let path = stopped.join("hyperme.sqlite3");
    let store = SqliteTaskStore::open(&path).unwrap();
    assert!(store.rebuild_once().unwrap());
    assert_eq!(found(&stopped, &["deleted errand"]), NOTHING);
    drop(store);
    assert_eq!(rows(&path), before);
}

/// Another program that is reading the file neither makes a delete fail nor makes it wait. The log is
/// emptied, and an old file rebuilt, once it is gone.
#[tokio::test]
async fn a_reader_only_puts_it_off() {
    let dir = temp_dir("reader");
    let path = old_to_dos(&dir);
    let store = SqliteTaskStore::open(&path).unwrap();
    let id = store.add(todo("Order the lanterns", "")).await.unwrap();
    let reader = Connection::open(&path).unwrap();
    reader
        .execute_batch("BEGIN; SELECT count(*) FROM task;")
        .unwrap();
    let began = std::time::Instant::now();
    store.remove(id).await.unwrap();
    assert!(!store.rebuild_once().unwrap());
    assert!(began.elapsed() < std::time::Duration::from_secs(2));
    reader.execute_batch("COMMIT").unwrap();
    assert!(store.rebuild_once().unwrap());
    assert_eq!(
        found(&dir, &["Order the lanterns", "deleted errand"]),
        NOTHING
    );
}

/// Many to-dos of many lengths, added, edited and deleted in turn, move about in the file, and the
/// deleted ones are gone. One such sequence, no proof for all (see the limit in `deleted_words.rs`).
#[tokio::test]
async fn nothing_is_left_as_rows_move_about() {
    let dir = temp_dir("moving");
    let store = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
    let mut ids = Vec::new();
    for n in 0..300 {
        let title = format!("errand-{n:03}-first");
        let notes = "y".repeat(n * 7 % 900);
        ids.push(store.add(todo(&title, &notes)).await.unwrap());
        // The even ones are deleted, and some of the odd ones edited.
        if n % 3 == 0 && n > 3 {
            let odd = (n / 2) | 1;
            let change = TaskUpdate {
                title: Some(format!("errand-{odd:03}-second {}", "z".repeat(n))),
                ..TaskUpdate::default()
            };
            store.update(ids[odd], change).await.unwrap();
        }
        if n % 2 == 1 {
            store.remove(ids[n - 1]).await.unwrap();
        }
    }
    let there = rows(&dir.join("hyperme.sqlite3")).join("\n");
    let all: Vec<_> = (0..300).map(|n| format!("errand-{n:03}-first")).collect();
    let gone: Vec<_> = all
        .iter()
        .map(String::as_str)
        .filter(|title| !there.contains(title))
        .collect();
    assert!(gone.len() > 180, "{}", gone.len());
    assert_eq!(found(&dir, &gone), NOTHING);
}

/// What it costs, on a large file (docs/results). By hand, in release:
/// `cargo test --release -p hyperme-platform --test deleted_words -- --ignored --nocapture costs`
#[tokio::test]
#[ignore = "a measurement"]
async fn what_it_costs() {
    let dir = temp_dir("costs");
    let path = dir.join("hyperme.sqlite3");
    drop(SqliteTaskStore::open(&path).unwrap());
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "PRAGMA application_id = 0;
         BEGIN;
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 20000)
         INSERT INTO task (title, notes, created_at, arrived_day)
         SELECT 'errand number ' || i, printf('%.*c', 300, 'x'), i, '2026-11-25' FROM n;
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10000)
         INSERT INTO mail_meta (account, id, subject, sender_name, snippet, received_at, labels,
                                to_answer)
         SELECT 'google:other', 'm' || i, 'subject ' || i, 'Synthetic Sender',
                printf('%.*c', 200, 'x'), i, 'INBOX', 0 FROM n;
         COMMIT;",
    )
    .unwrap();
    let median = |mut all: Vec<f64>| {
        all.sort_by(f64::total_cmp);
        (all[all.len() / 2], all[all.len() - 1])
    };
    let ms = |began: std::time::Instant| began.elapsed().as_secs_f64() * 1000.0;
    let mut report = String::new();
    let mut say = |what: &str, all: Vec<f64>| {
        let (middle, worst) = median(all);
        report += &format!("TIMING {what}: median {middle:.2} ms, worst {worst:.2} ms\n");
    };

    // As it was: no overwriting, and the log left as it is.
    db.execute_batch("PRAGMA secure_delete = OFF; PRAGMA foreign_keys = ON;")
        .unwrap();
    let mut before = Vec::new();
    for id in 1..=100 {
        let began = std::time::Instant::now();
        db.execute_batch("BEGIN").unwrap();
        db.execute(
            "DELETE FROM task_block WHERE blocked = ?1 OR blocker = ?1",
            [id],
        )
        .unwrap();
        db.execute("DELETE FROM task WHERE id = ?1", [id]).unwrap();
        db.execute_batch("COMMIT").unwrap();
        before.push(ms(began));
    }
    say("delete one to-do, before", before);
    drop(db);

    let store = SqliteTaskStore::open(&path).unwrap();
    let mut after = Vec::new();
    for id in 101..=200 {
        let began = std::time::Instant::now();
        store.remove(id).await.unwrap();
        after.push(ms(began));
    }
    say("delete one to-do, now", after);
    let (from, to) = (nine() - Duration::DAY, nine() + Duration::DAY);
    let week: Vec<_> = (0..50)
        .map(|n| Event {
            attendees: vec![mail("", "", "").sender; 8],
            ..event(&format!("e{n}"), "A meeting", "Guest Example")
        })
        .collect();
    let mut sync = Vec::new();
    for _ in 0..50 {
        let began = std::time::Instant::now();
        store.replace("google:work", from, to, &week).unwrap();
        sync.push(ms(began));
    }
    say("replace 50 events of 8 guests, now", sync);
    let megabytes = std::fs::metadata(&path).unwrap().len() as f64 / 1e6;
    let began = std::time::Instant::now();
    assert!(store.rebuild_once().unwrap());
    say(
        &format!("rebuild of {megabytes:.1} MB of to-dos"),
        vec![ms(began)],
    );

    let path = dir.join("dictionary.sqlite");
    drop(DictionaryStore::open(&path).unwrap());
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "PRAGMA application_id = 0;
         BEGIN;
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000)
         INSERT INTO entry (id, written, position, source, created_ms)
         SELECT i, 'Word' || i, i, 'manual', 1 FROM n;
         INSERT INTO heard (entry_id, heard, position, source, created_ms)
         SELECT id, 'heard as ' || id, 0, 'manual', 1 FROM entry;
         COMMIT;",
    )
    .unwrap();
    drop(db);
    let mut store = DictionaryStore::open(&path).unwrap();
    let began = std::time::Instant::now();
    assert!(store.rebuild_once().unwrap());
    say("rebuild of a dictionary of 1,000 words", vec![ms(began)]);
    print!("{report}");
}
