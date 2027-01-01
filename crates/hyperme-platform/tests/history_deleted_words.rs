//! What is deleted in History leaves its files. All invented.
//!
//! As in the app, the traces are in the same file on a connection of their own, which gives it a
//! write-ahead log.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use hyperme_core::config::Retention;
use hyperme_core::traits::History;
use hyperme_platform::history::{
    ChatSettings, CommandOutcome, DictationUsage, HistorySettings, MailRef, NewCommand,
    SqliteHistory, UndoEnd,
};
use hyperme_platform::trace_store::{TraceSettings, TraceStore};
use rusqlite::Connection;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const NOON: i64 = 100 * DAY_MS + DAY_MS / 2;

/// How long a test waits for the words to go. It takes about a second.
const PATIENCE: Duration = Duration::from_secs(10);

struct Desk {
    dir: PathBuf,
    history: SqliteHistory,
    _traces: TraceStore,
    clock: Arc<AtomicI64>,
}

fn settings(enabled: bool, size_limit_bytes: u64) -> HistorySettings {
    HistorySettings {
        enabled,
        retention: Retention::Days(30),
        size_limit_bytes,
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("history_deleted_words")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Opens History as the app does, and waits for what it does at the start: from then on only a delete
/// has the log emptied.
fn desk(dir: PathBuf, settings: HistorySettings) -> Desk {
    let clock = Arc::new(AtomicI64::new(NOON));
    let now = clock.clone();
    let chat = ChatSettings {
        keep: true,
        retention: Retention::Days(30),
    };
    let traces = TraceSettings {
        keep: true,
        history: true,
        retention: Retention::Unlimited,
    };
    let desk = Desk {
        _traces: TraceStore::open(&dir.join("history.sqlite3"), traces).unwrap(),
        history: SqliteHistory::open_with_clock(&dir, settings, chat, move || now.load(Relaxed))
            .unwrap(),
        dir,
        clock,
    };
    let start = Instant::now();
    let log = desk.dir.join("history.sqlite3-wal");
    while std::fs::metadata(&log).is_ok_and(|m| m.len() > 0) && start.elapsed() < PATIENCE {
        std::thread::sleep(Duration::from_millis(50));
    }
    desk
}

/// The files of the folder that have these words. Not the `-shm`, which holds no content.
fn with(dir: &Path, words: &str) -> Vec<String> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            let bytes = std::fs::read(&path).unwrap();
            if bytes.windows(words.len()).any(|w| w == words.as_bytes()) {
                names.push(path.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    names.sort();
    names
}

const BOTH: [&str; 2] = ["history.sqlite3", "history.sqlite3-wal"];

impl Desk {
    fn dictated(&mut self, text: &str) -> i64 {
        let id = self.history.begin(Some("Notes")).unwrap();
        self.history.append(id, &[0; 2400]).unwrap();
        self.history.done(id, text, text, Some("en")).unwrap();
        id
    }

    fn command(&mut self, words: &str) -> i64 {
        let command = NewCommand {
            history_id: None,
            said: Some(format!("add {words}")),
            tool: "add_tasks".into(),
            label: "Task".into(),
            field: None,
            fields: None,
            steps: None,
            class: "local".into(),
            outcome: CommandOutcome::Done,
            link: None,
            undo: Some(format!("{{\"Undo of\":\"{words}\"}}")),
            trace_key: None,
            retry_of: None,
            account: None,
        };
        self.history.log_command(command).unwrap()
    }

    /// Copies the log into the file, as SQLite does by itself once it is long.
    fn copied(&self) {
        let db = Connection::open(self.dir.join("history.sqlite3")).unwrap();
        db.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |_| Ok(()))
            .unwrap();
    }

    /// Waits until no file has the words.
    #[track_caller]
    fn gone(&self, words: &str) {
        let start = Instant::now();
        while !with(&self.dir, words).is_empty() {
            let there = with(&self.dir, words);
            assert!(start.elapsed() < PATIENCE, "{words} is in {there:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Does `change`, which deletes the words and nothing of what stays.
    #[track_caller]
    fn deletes(&mut self, words: &str, change: impl FnOnce(&mut Self)) {
        self.copied();
        assert!(
            !with(&self.dir, words).is_empty(),
            "{words} was never there"
        );
        change(self);
        self.gone(words);
    }
}

/// One dictation, chat, question or command, by hand.
#[test]
fn one_by_hand() {
    let mut desk = desk(temp_dir("by_hand"), settings(true, 1 << 30));
    let stays = desk.dictated("the heron stays");
    let kept = desk.command("the kept heron");

    let id = desk.dictated("the red kite");
    desk.deletes("the red kite", |d| d.history.delete_item(id).unwrap());

    let (chat, turn) = desk.history.ask(None, "where is the pier", None).unwrap();
    desk.history.answered(turn, "past the mill", None).unwrap();
    desk.deletes("past the mill", |d| d.history.delete_thread(chat).unwrap());
    desk.gone("where is the pier");

    let (chat, _) = desk.history.ask(None, "the first question", None).unwrap();
    let (_, turn) = desk
        .history
        .ask(Some(chat), "the second one", None)
        .unwrap();
    desk.deletes("the second one", |d| d.history.delete_turn(turn).unwrap());
    assert_eq!(desk.history.turns(chat).unwrap().len(), 1);

    let mail = MailRef {
        account: "google:example".into(),
        thread: "t1".into(),
    };
    let (chat, _) = desk.history.ask(None, "about the boat", None).unwrap();
    desk.history.tie_mail(chat, &mail, "The boat").unwrap();
    desk.deletes("about the boat", |d| {
        d.history.delete_account_threads("google:example").unwrap();
    });

    let id = desk.command("buy a lantern");
    desk.deletes("buy a lantern", |d| d.history.delete_command(id).unwrap());

    // A failed dictation asked again as a question: its row goes, inside a longer change.
    let id = desk.history.begin(None).unwrap();
    desk.history.append(id, &[0; 2400]).unwrap();
    desk.history.failed(id, "no answer from there").unwrap();
    desk.deletes("no answer from there", |d| {
        d.history.ask(None, "asked again", Some(id)).unwrap();
    });

    assert!(desk.history.audio_file(stays).is_some());
    assert!(!with(&desk.dir, "the heron stays").is_empty());
    assert!(!with(&desk.dir, "the kept heron").is_empty());
    desk.history.delete_command(kept).unwrap();
}

/// The record of an Undo has a command's words of its own. It goes when it was used, when nothing is
/// left to undo and at midnight, and the command stays until it is old.
#[test]
fn an_undo_that_is_over() {
    let mut desk = desk(temp_dir("undo"), settings(true, 1 << 30));
    let undo = |words: &str| format!("Undo of\":\"{words}");
    let id = desk.command("one owl");
    desk.deletes(&undo("one owl"), |d| {
        d.history.end_command_undo(id, UndoEnd::Undone).unwrap();
    });
    let id = desk.command("two owls");
    desk.deletes(&undo("two owls"), |d| {
        d.history
            .end_command_undo(id, UndoEnd::NothingLeft)
            .unwrap();
    });
    desk.command("three owls");
    desk.deletes(&undo("three owls"), |d| {
        d.clock.fetch_add(DAY_MS, Relaxed);
        d.history.expire_command_undo().unwrap();
    });
    assert!(!with(&desk.dir, "add three owls").is_empty());
    desk.deletes("add three owls", |d| {
        d.clock.fetch_add(31 * DAY_MS, Relaxed);
        d.history.cleanup().unwrap();
    });
}

/// The clean-up by age, at the end of a later dictation, and Clear history.
#[test]
fn by_age_and_all() {
    let mut desk = desk(temp_dir("by_age"), settings(true, 1 << 30));
    desk.dictated("an old dictation");
    desk.command("an old command");
    desk.history.ask(None, "an old question", None).unwrap();
    desk.deletes("an old dictation", |d| {
        d.clock.fetch_add(31 * DAY_MS, Relaxed);
        d.dictated("a new dictation");
    });
    desk.gone("an old command");
    desk.gone("an old question");
    assert!(!with(&desk.dir, "a new dictation").is_empty());

    desk.command("a new command");
    desk.history.ask(None, "a new question", None).unwrap();
    desk.deletes("a new dictation", |d| d.history.clear_history().unwrap());
    desk.gone("a new command");
    desk.gone("a new question");
}

/// Reset stats: the names of the apps go.
#[test]
fn reset_stats() {
    let mut desk = desk(temp_dir("stats"), settings(true, 1 << 30));
    let usage = DictationUsage {
        words: 3,
        speaking_ms: 900,
        replacements: 0,
        cleanup_words: 0,
        app: Some("Invented Notes"),
    };
    desk.history.record_dictation(&usage).unwrap();
    desk.deletes("Invented Notes", |d| d.history.reset_usage().unwrap());
}

/// The clean-up by size: the oldest goes, the last one stays.
#[test]
fn by_size() {
    let mut desk = desk(temp_dir("by_size"), settings(true, 7_000));
    desk.dictated("the first of two");
    desk.deletes("the first of two", |d| {
        d.dictated("the second of two");
    });
    assert!(!with(&desk.dir, "the second of two").is_empty());
}

/// History turned off: what it held goes at the next clean-up. A Retry that works leaves nothing.
#[test]
fn history_turned_off() {
    let dir = temp_dir("off");
    let mut on = desk(dir.clone(), settings(true, 1 << 30));
    on.dictated("before it was off");
    on.copied();
    drop(on);
    let mut desk = desk(dir, settings(false, 1 << 30));
    desk.gone("before it was off");

    let id = desk.history.begin(None).unwrap();
    desk.history.append(id, &[0; 2400]).unwrap();
    desk.history.failed(id, "the reason it failed").unwrap();
    desk.deletes("the reason it failed", |d| {
        d.history.replace_text(id, "worked", Some("en")).unwrap();
    });
}

/// What an earlier version left in the log and in the file goes at the start. Such a version ends
/// with its connections open, and then SQLite empties nothing.
#[test]
fn what_was_left_before() {
    let dir = temp_dir("before");
    {
        let mut desk = desk(dir.clone(), settings(true, 1 << 30));
        let id = desk.dictated("left by the last version");
        desk.copied();
        // As that version deletes: nothing empties the log after it.
        let db = Connection::open(dir.join("history.sqlite3")).unwrap();
        db.pragma_update(None, "secure_delete", "ON").unwrap();
        db.execute("DELETE FROM dictations WHERE id = ?1", [id])
            .unwrap();
        assert_eq!(with(&dir, "left by the last version"), BOTH);
        std::mem::forget((desk, db));
    }
    assert_eq!(with(&dir, "left by the last version"), BOTH);
    desk(dir, settings(true, 1 << 30)).gone("left by the last version");
}

/// While someone reads the file the log cannot be emptied. Nothing waits for it, nothing else is lost,
/// and it is emptied later.
#[test]
fn a_file_in_use() {
    let mut desk = desk(temp_dir("in_use"), settings(true, 1 << 30));
    let id = desk.dictated("the grey seal");
    let reader = Connection::open(desk.dir.join("history.sqlite3")).unwrap();
    reader
        .execute_batch("BEGIN; SELECT count(*) FROM dictations;")
        .unwrap();
    desk.history.delete_item(id).unwrap();
    // Longer than the first try takes.
    let start = Instant::now();
    let mut said = 0;
    while start.elapsed() < Duration::from_secs(3) {
        let one = Instant::now();
        desk.dictated(&format!("meanwhile {said}"));
        // SQLite would give up after five.
        assert!(one.elapsed() < Duration::from_secs(4));
        said += 1;
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!with(&desk.dir, "the grey seal").is_empty());

    reader.execute_batch("COMMIT").unwrap();
    desk.gone("the grey seal");
    let left: i64 = reader
        .query_row(
            "SELECT count(*) FROM dictations WHERE text LIKE 'meanwhile %'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, said);
}

/// The cuts, from the line that `deleted_words` logs for each: how long it took, in microseconds, and
/// whether it emptied the log.
#[derive(Default)]
struct Cuts(std::sync::Mutex<Vec<(u64, bool)>>);

impl Cuts {
    fn emptied(&self) -> usize {
        self.0.lock().unwrap().iter().filter(|cut| cut.1).count()
    }
}

struct Listens(Arc<Cuts>);

impl tracing::Subscriber for Listens {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        metadata.target().ends_with("deleted_words")
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        #[derive(Default)]
        struct Reads(Option<u64>, bool);
        impl tracing::field::Visit for Reads {
            fn record_u64(&mut self, field: &tracing::field::Field, value: u64) {
                if field.name() == "cut_us" {
                    self.0 = Some(value);
                }
            }
            fn record_bool(&mut self, field: &tracing::field::Field, value: bool) {
                self.1 = field.name() == "emptied" && value;
            }
            fn record_debug(&mut self, _: &tracing::field::Field, _: &dyn std::fmt::Debug) {}
        }
        let mut reads = Reads::default();
        event.record(&mut reads);
        if let Reads(Some(cut_us), emptied) = reads {
            self.0.0.lock().unwrap().push((cut_us, emptied));
        }
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// Not a test: how long a dictation being saved can wait because the log is emptied, with the History
/// of a heavy user. Run by its name, with `--ignored --nocapture`.
///
/// The rule, which the end asserts:
/// - Of the locks, only the cut holds up a write. SQLite looks again after 1, 3, 8, 18, 33 and 53 ms in
///   all, so a save waits under 50 ms for one when every cut takes under 33 ms, also one that did not
///   empty the log. Each round has a cut that did, while dictations were saved.
/// - The copy shares the disk with the saves, so the saves themselves count too: with the emptying, each
///   write of each save takes under 50 ms. Those without it are beside them, and the two take turns to
///   go first. If those reach 50 ms too, the run fails but says nothing about the emptying.
#[test]
#[ignore = "a measurement"]
fn a_save_meanwhile() {
    const ROUNDS: usize = 20;
    /// As many pages as a day's clean-up of a heavy user has, several times over.
    const EACH: i64 = 400;
    let cuts = Arc::new(Cuts::default());
    tracing::subscriber::set_global_default(Listens(cuts.clone())).unwrap();
    let mut desk = desk(temp_dir("meanwhile"), settings(true, 1 << 40));
    let mut db = Connection::open(desk.dir.join("history.sqlite3")).unwrap();
    db.pragma_update(None, "secure_delete", "ON").unwrap();
    let dictations = |tx: &rusqlite::Transaction<'_>, count: i64| {
        for n in 0..count {
            let text = format!("invented dictation {n} ").repeat(12);
            tx.execute(
                "INSERT INTO dictations (started_ms, finished_ms, text, transcript, first_text, state)
                 VALUES (?1, ?1, ?2, ?2, ?2, 'done')",
                rusqlite::params![NOON - n, text],
            )
            .unwrap();
        }
    };
    let tx = db.transaction().unwrap();
    dictations(&tx, 10_000);
    for n in 0..10_000_i64 {
        tx.execute(
            "INSERT INTO trace (history_id, kind, started_ms, duration_us, outcome)
             VALUES (?1, 'dictation', ?2, 1, 'pasted')",
            [n, NOON],
        )
        .unwrap();
        let trace = tx.last_insert_rowid();
        for idx in 0..5 {
            tx.execute(
                "INSERT INTO span (trace_id, idx, name, start_us, duration_us, fields, events)
                 VALUES (?1, ?2, 'speech', 1, 1, '{}', '{}')",
                [trace, idx],
            )
            .unwrap();
        }
    }
    tx.commit().unwrap();

    // The slowest write of the saves of two seconds, 100 ms apart, after a large deletion. As in the
    // app, each ends with a trace. The deletion itself says nothing to the thread that empties. With a
    // dictation to delete, it does, and the saves go on until the log was emptied.
    let mut saves = |desk: &mut Desk, deleted: Option<i64>| {
        let tx = db.transaction().unwrap();
        tx.execute(
            "DELETE FROM dictations WHERE id IN
             (SELECT id FROM dictations WHERE text LIKE 'invented%' ORDER BY id LIMIT ?1)",
            [EACH],
        )
        .unwrap();
        dictations(&tx, EACH);
        tx.commit().unwrap();
        if let Some(id) = deleted {
            desk.history.delete_item(id).unwrap();
        }
        let (start, mut slowest) = (Instant::now(), Duration::ZERO);
        let before = cuts.emptied();
        while start.elapsed() < Duration::from_secs(2)
            || (deleted.is_some()
                && cuts.emptied() == before
                && start.elapsed() < Duration::from_secs(20))
        {
            let one = Instant::now();
            let id = desk.history.begin(None).unwrap();
            let begun = one.elapsed();
            let one = Instant::now();
            desk.history.done(id, "saved", "saved", None).unwrap();
            slowest = slowest.max(begun).max(one.elapsed());
            db.execute(
                "INSERT INTO trace (history_id, kind, started_ms, duration_us, outcome)
                 VALUES (?1, 'dictation', ?2, 1, 'pasted')",
                [id, NOON],
            )
            .unwrap();
            std::thread::sleep(Duration::from_millis(100));
        }
        slowest
    };
    cuts.0.lock().unwrap().clear();
    let (mut without, mut meanwhile, mut among) = (Vec::new(), Vec::new(), 0);
    for n in 0..ROUNDS {
        for with in [n % 2 == 0, n % 2 == 1] {
            if !with {
                without.push(saves(&mut desk, None));
                continue;
            }
            let words = format!("the words of round {n} end");
            let id = desk.dictated(&words);
            let before = cuts.emptied();
            meanwhile.push(saves(&mut desk, Some(id)));
            among += usize::from(cuts.emptied() > before);
        }
        println!("{n}: without {:?}, with {:?}", without[n], meanwhile[n]);
    }
    let mut all = cuts.0.lock().unwrap().clone();
    all.sort_unstable();
    println!("emptied while dictations were saved in {among} rounds; the cuts: {all:?}");
    let slowest = meanwhile.iter().max().copied().unwrap();
    for (name, mut all) in [("without", without), ("with", meanwhile)] {
        all.sort();
        println!(
            "{name}: median {:?}, 90th {:?}, longest {:?}",
            all[ROUNDS / 2],
            all[ROUNDS * 9 / 10 - 1],
            all[ROUNDS - 1]
        );
    }
    let dir = desk.dir.clone();
    drop((desk, db));
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(among, ROUNDS);
    assert!(all.iter().all(|(cut_us, _)| *cut_us < 33_000));
    assert!(slowest < Duration::from_millis(50));
}
