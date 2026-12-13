//! The budget report (specs/671-test-rig, slice 2, AC-12 to AC-16; design.md section 4): every
//! store here is made up, in a fresh folder, written by the trace store's own writer. No test
//! opens a real store. Most tests run the built command, as the nightly does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use hyperme_core::config::Retention;
use hyperme_core::trace::{FieldValue, FinishedSpan, FinishedTrace, TraceSink};
use hyperme_platform::trace_store::{TraceSettings, TraceStore};
use rusqlite::Connection;
use serde_json::Value;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// Day 20000 is 2024-10-04 (UTC).
const D: i64 = 20_000;
/// The report's "now": three hours into day D+8, so the 7-day window is D+1 to D+7.
const NOW_MS: i64 = (D + 8) * DAY_MS + 3 * 60 * 60 * 1000;
const MS: u64 = 1000;

fn tool() -> Command {
    Command::new(env!("CARGO_BIN_EXE_hyperme-quality"))
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("budgets")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A made-up store, written by the store's own writer on a clock the test sets per trace.
struct Made {
    path: PathBuf,
    store: Option<Arc<TraceStore>>,
    clock: Arc<AtomicI64>,
}

impl Made {
    fn new(dir: &Path) -> Made {
        let path = dir.join("history.sqlite3");
        let clock = Arc::new(AtomicI64::new(D * DAY_MS));
        let now = clock.clone();
        // History on with unlimited days: nothing is deleted by age, so old rows stay (AC-16).
        let settings = TraceSettings {
            keep: true,
            history: true,
            retention: Retention::Unlimited,
        };
        let store =
            TraceStore::open_with_clock(&path, settings, move || now.load(Ordering::SeqCst))
                .unwrap();
        Made {
            path,
            store: Some(Arc::new(store)),
            clock,
        }
    }

    /// Writes `trace` so that it ends at `end_ms` (its start is `end_ms` less its length).
    fn write(&self, trace: &FinishedTrace, end_ms: i64) {
        self.clock.store(end_ms, Ordering::SeqCst);
        self.store.as_ref().unwrap().finished(trace);
        self.store.as_ref().unwrap().flush();
    }

    /// Closes the writer and waits until SQLite has folded the WAL into the main file, as when
    /// the app has quit.
    fn close(mut self) -> PathBuf {
        let store = self.store.take().unwrap();
        store.flush();
        drop(store);
        let wal = PathBuf::from(format!("{}-wal", self.path.display()));
        let started = Instant::now();
        while wal.exists() && started.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!wal.exists(), "the writer did not close");
        self.path.clone()
    }
}

fn span(name: &'static str, start_us: u64, duration_us: u64) -> FinishedSpan {
    FinishedSpan {
        name,
        parent: Some(0),
        start_us,
        duration_us,
        fields: Vec::new(),
        events: Vec::new(),
    }
}

fn root(kind: &'static str, duration_us: u64, outcome: &'static str) -> FinishedSpan {
    FinishedSpan {
        name: kind,
        parent: None,
        start_us: 0,
        duration_us,
        fields: vec![("outcome", FieldValue::Name(outcome.to_owned()))],
        events: Vec::new(),
    }
}

/// A dictation: key-down to the first frame `key_down`, release at `release`, `insert` starting
/// `to_text` after release and lasting 20 ms.
#[derive(Clone)]
struct Dictation {
    key_down: Option<u64>,
    mic_name: &'static str,
    no_audio: bool,
    release: u64,
    to_text: u64,
    outcome: &'static str,
    edit: bool,
}

impl Dictation {
    fn pasted(key_down_ms: u64, to_text_ms: u64) -> Dictation {
        Dictation {
            key_down: Some(key_down_ms * MS),
            mic_name: "mic_start",
            no_audio: false,
            release: 3000 * MS,
            to_text: to_text_ms * MS,
            outcome: "pasted",
            edit: false,
        }
    }

    fn trace(&self) -> FinishedTrace {
        let insert_start = self.release + self.to_text;
        let insert_len = 20 * MS;
        let mut root = root("dictation", insert_start + insert_len + MS, self.outcome);
        if self.edit {
            root.fields
                .push(("edit_read", FieldValue::Name("ax".to_owned())));
        }
        let mut spans = vec![root];
        if let Some(key_down) = self.key_down {
            let mut mic = span(self.mic_name, 0, key_down);
            if self.no_audio {
                mic.fields.push(("no_audio", FieldValue::Bool(true)));
            }
            spans.push(mic);
        }
        spans.push(span("capture", MS, self.release - MS));
        spans.push(span("speech", self.release, self.to_text / 2));
        spans.push(span("insert", insert_start, insert_len));
        FinishedTrace { spans }
    }
}

/// A spoken command: release at 3 s, the card `card_ms` after release.
fn command(card_ms: u64) -> FinishedTrace {
    let release = 3000 * MS;
    FinishedTrace {
        spans: vec![
            root("dictation", release + card_ms * MS, "acted"),
            span("capture", MS, release - MS),
        ],
    }
}

/// Writes one spoken question whose first word comes `first_word_ms` after the key release of
/// the dictation that asked it; the dictation ends at `at_ms`.
fn question(made: &Made, at_ms: i64, first_word_ms: u64) {
    let release = 3000 * MS;
    let asked = FinishedTrace {
        spans: vec![
            root("dictation", release + 200 * MS, "answered"),
            span("capture", MS, release - MS),
        ],
    };
    made.write(&asked, at_ms);
    // The dictation started at `at_ms - 3200` and released at `at_ms - 200`. The question starts
    // 100 ms after the dictation ends and lasts 4 s.
    let released_ms = at_ms - 200;
    let q_start = at_ms + 100;
    let first_us = (released_ms + first_word_ms as i64 - q_start) as u64 * MS;
    let mut answer = span("answer", 50 * MS, 3900 * MS);
    answer.events.push(("first_token", first_us));
    let q = FinishedTrace {
        spans: vec![root("question", 4000 * MS, "answered"), answer],
    };
    made.write(&q, q_start + 4000);
}

/// The moment `n` minutes into day `day`.
fn at(day: i64, minute: i64) -> i64 {
    day * DAY_MS + minute * 60 * 1000
}

fn run(args: &[&str]) -> Output {
    tool().arg("budgets").args(args).output().unwrap()
}

fn report(path: &Path, extra: &[&str]) -> (Output, Value) {
    let json = path.with_extension("result.json");
    let _ = std::fs::remove_file(&json);
    let mut args = vec![
        "--db".to_owned(),
        path.display().to_string(),
        "--now-ms".to_owned(),
        NOW_MS.to_string(),
        "--json".to_owned(),
        json.display().to_string(),
    ];
    args.extend(extra.iter().map(|s| (*s).to_owned()));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = run(&args);
    let value = std::fs::read_to_string(&json)
        .map(|text| serde_json::from_str(&text).unwrap())
        .unwrap_or(Value::Null);
    (out, value)
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn period<'a>(json: &'a Value, name: &str) -> &'a Value {
    json["periods"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == name)
        .unwrap_or_else(|| panic!("no period {name} in {json}"))
}

fn measure<'a>(json: &'a Value, name: &str, id: &str) -> &'a Value {
    &period(json, name)["measures"][id]
}

/// The four numbers of one measure: count, median, 90th percentile, share over 150 ms.
fn numbers(m: &Value) -> (u64, u64, u64, Option<f64>) {
    (
        m["count"].as_u64().unwrap(),
        m["p50_ms"].as_u64().unwrap(),
        m["p90_ms"].as_u64().unwrap(),
        m["over_150_pct"].as_f64(),
    )
}

/// The made-up week of AC-13. Day A (D+5): 20 dictations with key-down 10 to 200 ms and release
/// to text 100 to 2000 ms, 10 commands with cards at 100 to 1000 ms, 10 spoken questions with a
/// first word at 1000 to 1900 ms. Day B (D+6): 20 dictations at 50 ms and 500 ms, and 10 voice
/// edits replaced 300 to 1200 ms after release (no microphone span: they leave key-down alone).
fn the_week(dir: &Path) -> PathBuf {
    let made = Made::new(dir);
    let (a, b) = (D + 5, D + 6);
    for i in 1..=20u64 {
        made.write(&Dictation::pasted(10 * i, 100 * i).trace(), at(a, i as i64));
        made.write(&Dictation::pasted(50, 500).trace(), at(b, i as i64));
    }
    for i in 1..=10u64 {
        made.write(&command(100 * i), at(a, 100 + i as i64));
        question(&made, at(a, 200 + 2 * i as i64), 900 + 100 * i);
        // Replaced is the end of `insert` after release: `to_text` plus 20 ms of insert, so
        // 300 to 1200 ms.
        let edit = Dictation {
            key_down: None,
            edit: true,
            to_text: (180 + 100 * i) * MS,
            ..Dictation::pasted(0, 0)
        };
        made.write(&edit.trace(), at(b, 100 + i as i64));
    }
    made.close()
}

/// AC-13: each measure's median and 90th percentile, per day and over the window, equal the
/// table computed by hand (nearest rank, as the trace store's own percentiles).
#[test]
fn numbers_match_the_table() {
    let dir = temp_dir("numbers");
    let path = the_week(&dir);
    let (out, json) = report(&path, &[]);
    assert!(out.status.code().is_some(), "{out:?}");

    // Day A: key-down 10..200 ms, ranks 10 and 18; 160 to 200 are over 150 ms.
    assert_eq!(
        numbers(measure(&json, "2024-10-09", "key_down")),
        (20, 100, 180, Some(25.0))
    );
    assert_eq!(
        numbers(measure(&json, "2024-10-09", "release_to_text")),
        (20, 1000, 1800, None)
    );
    assert_eq!(
        numbers(measure(&json, "2024-10-09", "release_to_card")),
        (10, 500, 900, None)
    );
    assert_eq!(
        numbers(measure(&json, "2024-10-09", "first_word")),
        (10, 1400, 1800, None)
    );
    // Day B.
    assert_eq!(
        numbers(measure(&json, "2024-10-10", "key_down")),
        (20, 50, 50, Some(0.0))
    );
    assert_eq!(
        numbers(measure(&json, "2024-10-10", "release_to_replaced")),
        (10, 700, 1100, None)
    );
    // The window: 40 key-downs, 21 of them at 50 ms, ranks 20 and 36; 5 of 40 over 150 ms.
    assert_eq!(
        numbers(measure(&json, "window", "key_down")),
        (40, 50, 160, Some(12.5))
    );
    // Voice edits are measured apart, not as release to text.
    assert_eq!(
        numbers(measure(&json, "window", "release_to_text")),
        (40, 500, 1600, None)
    );
    assert_eq!(
        numbers(measure(&json, "window", "release_to_replaced")),
        (10, 700, 1100, None)
    );
    // Day A is red on key-down (25% over 150 ms, median 100 ms is not over 100 ms), and the
    // window names it as the first red day (R-19).
    assert_eq!(measure(&json, "2024-10-09", "key_down")["status"], "red");
    assert_eq!(measure(&json, "window", "key_down")["status"], "red");
    assert_eq!(measure(&json, "window", "key_down")["since"], "2024-10-09");
    assert_eq!(json["verdict"], "red");
    assert_eq!(out.status.code(), Some(1));
    let text = stdout(&out);
    assert!(
        text.contains(
            "Key-down to recording: red, 12.5% over 150 ms (threshold 5.0%), since 2024-10-09"
        ),
        "{text}"
    );
}

/// AC-13: a measure with fewer dictations than its minimum is "too few", never red, however slow;
/// and a report with nothing judged is "no data", not green.
#[test]
fn too_few_is_not_red() {
    let dir = temp_dir("too-few");
    let made = Made::new(&dir);
    for i in 1..=19 {
        made.write(&Dictation::pasted(900, 5000).trace(), at(D + 7, i));
    }
    for i in 1..=9 {
        write_row(&made, "release_to_card", 9000, at(D + 7, 100 + i));
        write_row(&made, "first_word", 9000, at(D + 7, 200 + 10 * i));
        write_row(&made, "release_to_replaced", 9000, at(D + 7, 400 + i));
    }
    let path = made.close();
    let (out, json) = report(&path, &[]);
    for id in [
        "key_down",
        "release_to_text",
        "release_to_card",
        "first_word",
        "release_to_replaced",
    ] {
        assert_eq!(measure(&json, "window", id)["status"], "too_few", "{id}");
        assert_eq!(
            measure(&json, "2024-10-11", id)["status"],
            "too_few",
            "{id}"
        );
    }
    assert_eq!(json["verdict"], "no_data");
    assert_eq!(out.status.code(), Some(3));
    assert!(stdout(&out).contains("Verdict: no data"));
}

/// `--require` makes "too few" for that measure count as failed (the live job).
#[test]
fn a_required_measure_with_too_few_fails() {
    let dir = temp_dir("require");
    let made = Made::new(&dir);
    for i in 1..=5 {
        made.write(&Dictation::pasted(60, 400).trace(), at(D + 7, i));
    }
    let path = made.close();
    let (out, json) = report(&path, &["--require", "key_down"]);
    assert_eq!(json["verdict"], "red");
    assert_eq!(out.status.code(), Some(1));
    assert!(stdout(&out).contains("Key-down to recording: too few, and it is required"));
    let (out, _) = report(&path, &["--require", "no_such_measure"]);
    assert_eq!(out.status.code(), Some(2));
}

/// R-19: "since" names the first day of the latest run of red days, not the first red day of
/// the window (review of PR 837). Red on the first day, fine for four, red on the last two.
#[test]
fn since_is_the_start_of_the_latest_red_run() {
    let dir = temp_dir("since");
    let made = Made::new(&dir);
    for day in D + 1..=D + 7 {
        let key_down = if day == D + 1 || day >= D + 6 {
            300
        } else {
            60
        };
        for i in 1..=20 {
            made.write(&Dictation::pasted(key_down, 400).trace(), at(day, i));
        }
    }
    let (out, json) = report(&made.close(), &[]);
    assert_eq!(json["verdict"], "red");
    assert!(
        stdout(&out).contains(", since 2024-10-10"),
        "{}",
        stdout(&out)
    );
}

/// AC-14: 50 dictation traces whose microphone span carries another name: key-down was not
/// measured, and that is red.
#[test]
fn nothing_to_measure_is_red() {
    let dir = temp_dir("renamed");
    let made = Made::new(&dir);
    for i in 1..=50 {
        let d = Dictation {
            mic_name: "mic_open",
            ..Dictation::pasted(60, 400)
        };
        made.write(&d.trace(), at(D + 7, i));
    }
    let path = made.close();
    let (out, json) = report(&path, &[]);
    assert_eq!(
        measure(&json, "window", "key_down")["status"],
        "not_measured"
    );
    assert_eq!(
        measure(&json, "2024-10-11", "key_down")["status"],
        "not_measured"
    );
    assert_eq!(json["verdict"], "red");
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stdout(&out).contains("Key-down to recording: not measured"),
        "{}",
        stdout(&out)
    );
}

/// AC-14 and R-20, for the root span (review of PR 837): 50 dictations whose root span carries
/// another name read as red, never as the "no data" of a week with no dictating.
#[test]
fn a_renamed_root_is_red() {
    let dir = temp_dir("renamed-root");
    let made = Made::new(&dir);
    for i in 1..=50 {
        let mut trace = Dictation::pasted(60, 400).trace();
        trace.spans[0].name = "dictation_v2";
        made.write(&trace, at(D + 7, i));
    }
    let path = made.close();
    let (out, json) = report(&path, &[]);
    assert_eq!(json["verdict"], "red");
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stdout(&out).contains("50 traces in the window have a root span this report does not know"),
        "{}",
        stdout(&out)
    );
    // A root core declares that no measure reads (a typed command) is not unknown.
    let dir = temp_dir("typed-commands");
    let made = Made::new(&dir);
    for i in 1..=25 {
        made.write(&Dictation::pasted(60, 400).trace(), at(D + 7, i));
        let typed = FinishedTrace {
            spans: vec![root("typed_command", 500 * MS, "acted")],
        };
        made.write(&typed, at(D + 7, 100 + i));
    }
    let (_, json) = report(&made.close(), &[]);
    assert_eq!(json["verdict"], "green", "{json}");
}

/// Traces missing a stage: 25 pasted dictations with no `insert` span cannot be measured for
/// release to text, and that is red, never a quiet green.
#[test]
fn traces_missing_a_stage_are_not_measured() {
    let dir = temp_dir("no-insert");
    let made = Made::new(&dir);
    for i in 1..=25 {
        let mut trace = Dictation::pasted(60, 400).trace();
        trace.spans.retain(|s| s.name != "insert");
        made.write(&trace, at(D + 7, i));
    }
    let path = made.close();
    let (out, json) = report(&path, &[]);
    assert_eq!(measure(&json, "window", "key_down")["status"], "ok");
    assert_eq!(
        measure(&json, "window", "release_to_text")["status"],
        "not_measured"
    );
    assert_eq!(json["verdict"], "red");
    assert_eq!(out.status.code(), Some(1));
}

/// A store with its tables and no trace (Keep timing traces off, or a new install), a window
/// with no dictation (the traces are older), and a file of another schema each read as "no
/// data", never green.
#[test]
fn nothing_read_is_no_data() {
    let dir = temp_dir("empty");
    let empty = Made::new(&dir).close();
    let (out, json) = report(&empty, &[]);
    assert_eq!(json["verdict"], "no_data");
    assert_eq!(out.status.code(), Some(3));
    assert!(stdout(&out).contains("no dictation in the window"));

    let dir = temp_dir("old-only");
    let made = Made::new(&dir);
    for i in 1..=30 {
        made.write(&Dictation::pasted(60, 400).trace(), at(D - 3, i));
    }
    let old = made.close();
    let (out, json) = report(&old, &[]);
    assert_eq!(json["verdict"], "no_data");
    assert_eq!(out.status.code(), Some(3));

    let dir = temp_dir("other-schema");
    let other = dir.join("history.sqlite3");
    let db = Connection::open(&other).unwrap();
    db.execute_batch(
        "CREATE TABLE trace (id INTEGER PRIMARY KEY, started INTEGER, what TEXT);
         INSERT INTO trace (started, what) VALUES (1, 'x');",
    )
    .unwrap();
    drop(db);
    let (out, json) = report(&other, &[]);
    assert_eq!(json["verdict"], "no_data");
    assert_eq!(out.status.code(), Some(3));
    assert!(stdout(&out).contains("not a trace store this report knows"));
}

/// A file that cannot be read at all exits 2, and writes no green result.
#[test]
fn an_unreadable_store_exits_two() {
    let dir = temp_dir("unreadable");
    let path = dir.join("history.sqlite3");
    std::fs::write(&path, b"this is not a database file at all, not even close").unwrap();
    let (out, json) = report(&path, &[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        json.is_null() || json["verdict"] == "could_not_read",
        "{json}"
    );
    let (out, _) = report(&dir.join("missing.sqlite3"), &[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!dir.join("missing.sqlite3").exists());
}

/// Writes one row of `measure` worth `ms`, ending at `end_ms`: a dictation for key-down (release
/// to text 400 ms) and release to text (key-down 60 ms), a command, a spoken question, a voice
/// edit.
fn write_row(made: &Made, measure: &str, ms: u64, end_ms: i64) {
    match measure {
        "key_down" => made.write(&Dictation::pasted(ms, 400).trace(), end_ms),
        "release_to_text" => made.write(&Dictation::pasted(60, ms).trace(), end_ms),
        "release_to_card" => made.write(&command(ms), end_ms),
        "first_word" => question(made, end_ms, ms),
        "release_to_replaced" => {
            // Replaced is `to_text` plus 20 ms of insert.
            let edit = Dictation {
                key_down: None,
                edit: true,
                to_text: (ms - 20) * MS,
                ..Dictation::pasted(0, 0)
            };
            made.write(&edit.trace(), end_ms);
        }
        _ => panic!("no measure {measure}"),
    }
}

/// R-19 and AC-13, through the command (verifier of PR 837): each line of every rule is red on its
/// own one millisecond (or one tenth of a percent) over it, and not red on it. Each store holds
/// exactly the rule's minimum of rows. Key-down's share counts only rows over 150 ms, not at it.
#[test]
fn each_threshold_is_red_alone() {
    let n = |count: usize, ms: u64| vec![ms; count];
    let cases: Vec<(&str, Vec<u64>, Vec<u64>, &str)> = vec![
        (
            "key_down",
            n(20, 100),
            n(20, 101),
            "median 101 ms (threshold 100 ms)",
        ),
        (
            "key_down",
            [n(1, 300), n(2, 150), n(17, 60)].concat(),
            [n(2, 300), n(37, 60)].concat(),
            "5.1% over 150 ms (threshold 5.0%)",
        ),
        (
            "release_to_text",
            n(20, 800),
            n(20, 801),
            "median 801 ms (threshold 800 ms)",
        ),
        (
            "release_to_text",
            [n(16, 400), n(4, 1200)].concat(),
            [n(16, 400), n(4, 1201)].concat(),
            "90th percentile 1201 ms (threshold 1200 ms)",
        ),
        (
            "release_to_card",
            n(10, 1000),
            n(10, 1001),
            "median 1001 ms (threshold 1000 ms)",
        ),
        (
            "release_to_card",
            [n(8, 500), n(2, 1500)].concat(),
            [n(8, 500), n(2, 1501)].concat(),
            "90th percentile 1501 ms (threshold 1500 ms)",
        ),
        (
            "first_word",
            n(10, 1500),
            n(10, 1501),
            "median 1501 ms (threshold 1500 ms)",
        ),
        (
            "release_to_replaced",
            n(10, 1000),
            n(10, 1001),
            "median 1001 ms (threshold 1000 ms)",
        ),
        (
            "release_to_replaced",
            [n(8, 500), n(2, 1500)].concat(),
            [n(8, 500), n(2, 1501)].concat(),
            "90th percentile 1501 ms (threshold 1500 ms)",
        ),
    ];
    for (i, (id, on_the_line, over, reason)) in cases.into_iter().enumerate() {
        for (side, values) in [("on", on_the_line), ("over", over)] {
            let dir = temp_dir(&format!("line-{i}-{side}"));
            let made = Made::new(&dir);
            for (j, ms) in values.iter().enumerate() {
                write_row(&made, id, *ms, at(D + 7, 10 * j as i64 + 1));
            }
            let (out, json) = report(&made.close(), &[]);
            let m = measure(&json, "window", id);
            if side == "on" {
                assert_eq!(m["status"], "ok", "{id} {reason}, on the line: {m}");
            } else {
                assert_eq!(m["status"], "red", "{id} {reason}: {m}");
                assert_eq!(m["reasons"], serde_json::json!([reason]), "{id}: {m}");
                assert_eq!(out.status.code(), Some(1), "{id} {reason}");
            }
        }
    }
}

/// A healthy week is green, and green says so.
#[test]
fn a_good_week_is_green() {
    let dir = temp_dir("green");
    let made = Made::new(&dir);
    for day in D + 1..=D + 7 {
        for i in 1..=25 {
            made.write(&Dictation::pasted(60 + i as u64, 400).trace(), at(day, i));
        }
    }
    let path = made.close();
    let (out, json) = report(&path, &[]);
    assert_eq!(json["verdict"], "green", "{}", stdout(&out));
    assert_eq!(out.status.code(), Some(0));
    assert!(stdout(&out).contains("Verdict: green"));
    assert_eq!(json["thresholds_agreed"], true);
    assert!(stdout(&out).contains(
        "Thresholds: agreed from the owner's last 30 days (docs/results/2026-12-10-budgets-30-days.md)."
    ));
}

/// The last day alone is red even when the week is not (#645's days were 30% and 60%).
#[test]
fn a_red_last_day_is_red() {
    let dir = temp_dir("last-day");
    let made = Made::new(&dir);
    for day in D + 1..=D + 6 {
        for i in 1..=40 {
            made.write(&Dictation::pasted(60, 400).trace(), at(day, i));
        }
    }
    for i in 1..=20 {
        // 6 of 20 over 150 ms: 30%.
        let key_down = if i <= 6 { 300 } else { 60 };
        made.write(&Dictation::pasted(key_down, 400).trace(), at(D + 7, i));
    }
    let path = made.close();
    let (out, json) = report(&path, &[]);
    assert_eq!(measure(&json, "window", "key_down")["status"], "ok");
    assert_eq!(measure(&json, "2024-10-11", "key_down")["status"], "red");
    assert_eq!(json["verdict"], "red");
    assert_eq!(out.status.code(), Some(1));
}

/// A dictation released before any audio came is counted in key-down with its full length, and
/// shown as its own count.
#[test]
fn no_audio_counts_with_its_length() {
    let dir = temp_dir("no-audio");
    let made = Made::new(&dir);
    for i in 1..=20u64 {
        let d = Dictation {
            no_audio: i <= 2,
            ..Dictation::pasted(if i <= 2 { 2500 } else { 60 }, 400)
        };
        made.write(&d.trace(), at(D + 7, i as i64));
    }
    let path = made.close();
    let (_, json) = report(&path, &[]);
    let m = measure(&json, "window", "key_down");
    assert_eq!(m["count"], 20);
    assert_eq!(m["no_audio"], 2);
    assert_eq!(m["p90_ms"], 60);
    assert_eq!(m["over_150_pct"], 10.0);
}

/// Idle memory and processor time, when the nightly sampled them: over budget is red; not
/// sampled is neither red nor green.
#[test]
fn idle_samples_are_judged() {
    let dir = temp_dir("idle");
    let made = Made::new(&dir);
    for i in 1..=25 {
        made.write(&Dictation::pasted(60, 400).trace(), at(D + 7, i));
    }
    let path = made.close();
    let (out, json) = report(
        &path,
        &["--idle-memory-kib", "153600", "--idle-cpu-percent", "0.1"],
    );
    assert_eq!(json["idle"]["memory"]["status"], "red");
    assert_eq!(json["idle"]["cpu"]["status"], "ok");
    assert_eq!(json["verdict"], "red");
    assert_eq!(out.status.code(), Some(1));
    let (out, json) = report(&path, &[]);
    assert_eq!(json["idle"]["memory"]["status"], "not_sampled");
    assert_eq!(json["verdict"], "green", "{}", stdout(&out));
}

/// `--no-counts` gives the table that may be published (spec Q-2): speeds and shares per day and
/// whether the day had enough dictations, never how many.
#[test]
fn no_counts_holds_no_count() {
    let dir = temp_dir("no-counts");
    let path = the_week(&dir);
    let (out, json) = report(&path, &["--no-counts", "--days", "30"]);
    let text = serde_json::to_string(&json).unwrap();
    assert!(!text.contains("\"count\""), "{text}");
    assert!(!text.contains("\"dictations\""), "{text}");
    assert!(!text.contains("\"outcomes\""), "{text}");
    assert_eq!(period(&json, "2024-10-09")["enough"], true);
    assert_eq!(period(&json, "2024-10-08")["enough"], false);
    assert_eq!(json["periods"].as_array().unwrap().len(), 31);
    let md = stdout(&out);
    assert!(!md.contains("| 20 |"), "{md}");
    assert!(!md.contains("Dictations"), "{md}");
}

/// AC-11: a day "had enough dictations to count" from 20 dictations on, and not at 19.
#[test]
fn enough_is_twenty_dictations() {
    let dir = temp_dir("enough");
    let made = Made::new(&dir);
    for i in 1..=19 {
        made.write(&Dictation::pasted(60, 400).trace(), at(D + 6, i));
    }
    for i in 1..=20 {
        made.write(&Dictation::pasted(60, 400).trace(), at(D + 7, i));
    }
    let (_, json) = report(&made.close(), &["--no-counts"]);
    assert_eq!(period(&json, "2024-10-10")["enough"], false);
    assert_eq!(period(&json, "2024-10-11")["enough"], true);
}

/// The results file of the owner's last 30 days (spec 671 AC-11), as published.
const RECORDED: &str = include_str!("../../../docs/results/2026-12-10-budgets-30-days.md");

/// One day of that file that shows numbers: whether it had enough dictations to count; key-down
/// median, 90th percentile and share over 150 ms; release to text median and 90th percentile;
/// and the card, first word and replaced medians ("-" is `None`).
struct RecordedDay {
    day: &'static str,
    enough: bool,
    key_down: (u64, u64, f64),
    to_text: (u64, u64),
    card: Option<u64>,
    first_word: Option<u64>,
    replaced: Option<u64>,
}

/// The days of the results file that show numbers, copied from it. The other days have none.
const RECORDED_DAYS: &[RecordedDay] = &[
    RecordedDay {
        day: "2026-11-27",
        enough: false,
        key_down: (190, 308, 61.5),
        to_text: (595, 1323),
        card: None,
        first_word: None,
        replaced: None,
    },
    RecordedDay {
        day: "2026-11-28",
        enough: true,
        key_down: (71, 120, 9.0),
        to_text: (580, 1127),
        card: None,
        first_word: None,
        replaced: None,
    },
    RecordedDay {
        day: "2026-11-29",
        enough: true,
        key_down: (68, 117, 3.7),
        to_text: (458, 605),
        card: None,
        first_word: None,
        replaced: None,
    },
    RecordedDay {
        day: "2026-11-30",
        enough: true,
        key_down: (264, 481, 72.4),
        to_text: (740, 926),
        card: None,
        first_word: None,
        replaced: None,
    },
    RecordedDay {
        day: "2026-12-02",
        enough: false,
        key_down: (226, 496, 53.8),
        to_text: (667, 905),
        card: None,
        first_word: None,
        replaced: None,
    },
    RecordedDay {
        day: "2026-12-03",
        enough: true,
        key_down: (137, 276, 40.0),
        to_text: (620, 1126),
        card: None,
        first_word: None,
        replaced: None,
    },
    RecordedDay {
        day: "2026-12-04",
        enough: true,
        key_down: (161, 421, 57.1),
        to_text: (588, 1011),
        card: None,
        first_word: None,
        replaced: None,
    },
    RecordedDay {
        day: "2026-12-05",
        enough: true,
        key_down: (71, 138, 6.7),
        to_text: (534, 774),
        card: Some(1528),
        first_word: None,
        replaced: None,
    },
    RecordedDay {
        day: "2026-12-06",
        enough: true,
        key_down: (90, 288, 30.2),
        to_text: (567, 827),
        card: Some(1487),
        first_word: None,
        replaced: None,
    },
    RecordedDay {
        day: "2026-12-07",
        enough: true,
        key_down: (194, 284, 57.4),
        to_text: (520, 931),
        card: Some(1553),
        first_word: Some(1261),
        replaced: Some(560),
    },
    RecordedDay {
        day: "2026-12-08",
        enough: true,
        key_down: (76, 238, 21.5),
        to_text: (519, 794),
        card: Some(1799),
        first_word: None,
        replaced: None,
    },
    RecordedDay {
        day: "2026-12-09",
        enough: true,
        key_down: (70, 94, 0.0),
        to_text: (517, 812),
        card: Some(2373),
        first_word: Some(2681),
        replaced: None,
    },
];

/// The days red under the agreed rules and why, as the pull request that agreed them listed them
/// (BUDGETS.md, "The thresholds, agreed from this table"). Every other day with enough dictations
/// is green; a day without is "no data".
const RED_DAYS: &[(&str, &[&str])] = &[
    (
        "2026-11-28",
        &["key_down: 9.0% over 150 ms (threshold 5.0%)"],
    ),
    (
        "2026-11-30",
        &[
            "key_down: 72.4% over 150 ms (threshold 5.0%)",
            "key_down: median 264 ms (threshold 100 ms)",
        ],
    ),
    (
        "2026-12-03",
        &[
            "key_down: 40.0% over 150 ms (threshold 5.0%)",
            "key_down: median 137 ms (threshold 100 ms)",
        ],
    ),
    (
        "2026-12-04",
        &[
            "key_down: 57.1% over 150 ms (threshold 5.0%)",
            "key_down: median 161 ms (threshold 100 ms)",
        ],
    ),
    (
        "2026-12-05",
        &["key_down: 6.7% over 150 ms (threshold 5.0%)"],
    ),
    (
        "2026-12-06",
        &["key_down: 30.2% over 150 ms (threshold 5.0%)"],
    ),
    (
        "2026-12-07",
        &[
            "key_down: 57.4% over 150 ms (threshold 5.0%)",
            "key_down: median 194 ms (threshold 100 ms)",
            "release_to_card: median 1553 ms (threshold 1000 ms)",
            "release_to_card: 90th percentile 1553 ms (threshold 1500 ms)",
        ],
    ),
    (
        "2026-12-08",
        &["key_down: 21.5% over 150 ms (threshold 5.0%)"],
    ),
];
const GREEN_DAYS: &[&str] = &["2026-11-29", "2026-12-09"];

/// The smallest made-up number of rows from `from` on, and how many of them are over 150 ms,
/// whose share prints as `pct`. The real counts were never read (`--no-counts`).
fn rows_for_share(pct: f64, from: usize) -> (usize, usize) {
    for n in from.. {
        for over in 0..=n {
            if format!("{:.1}", over as f64 * 100.0 / n as f64) == format!("{pct:.1}") {
                return (n, over);
            }
        }
    }
    unreachable!()
}

/// `n` values, smallest first, whose nearest-rank median is `median` and 90th percentile `p90`;
/// with `over`, exactly that many of them are over 150 ms.
fn spread(n: usize, median: u64, p90: u64, over: Option<usize>) -> Vec<u64> {
    let r50 = (n * 50).div_ceil(100);
    (1..=n)
        .map(|i| {
            let v = if i <= r50 { median } else { p90 };
            match over {
                Some(k) if i > n - k => v.max(151),
                Some(_) => v.min(150),
                None => v,
            }
        })
        .collect()
}

/// A store whose days give the numbers of the results file: per day, made-up dictations whose
/// key-down and release to text have the recorded median, 90th percentile and share; one command,
/// question or voice edit at the recorded median where the table shows one. Where the table
/// cannot say whether a day's cards were enough to count: 2026-12-07's were (the window's cards
/// are red since that day, so they counted and 2026-12-06's did not); 2026-12-09's were not (the
/// day is green at a median of 2373 ms); 2026-12-05's and 2026-12-08's are taken as too few, which
/// changes no colour (both days are red on key-down).
fn the_recorded_days(dir: &Path) -> PathBuf {
    let made = Made::new(dir);
    for d in RECORDED_DAYS {
        let day = DAY_2026_11_10 + day_index(d.day);
        let (n, over) = if d.enough {
            rows_for_share(d.key_down.2, 20)
        } else {
            rows_for_share(d.key_down.2, 1)
        };
        assert!(d.enough == (n >= 20), "{}", d.day);
        let key_down = spread(n, d.key_down.0, d.key_down.1, Some(over));
        let to_text = spread(n, d.to_text.0, d.to_text.1, None);
        let mut minute = 60;
        for (k, t) in key_down.iter().zip(&to_text) {
            made.write(&Dictation::pasted(*k, *t).trace(), at(day, minute));
            minute += 1;
        }
        if let Some(card) = d.card {
            let cards = if d.day == "2026-12-07" { 10 } else { 1 };
            for _ in 0..cards {
                made.write(&command(card), at(day, minute));
                minute += 1;
            }
        }
        if let Some(first_word) = d.first_word {
            question(&made, at(day, minute), first_word);
            minute += 1;
        }
        if let Some(replaced) = d.replaced {
            write_row(&made, "release_to_replaced", replaced, at(day, minute));
        }
    }
    made.close()
}

/// 2026-11-10, the first day of the recorded window, in days since 1970-01-01.
const DAY_2026_11_10: i64 = 20_767;

/// The place of `day` in the recorded window, 2026-11-10 being 0.
fn day_index(day: &str) -> i64 {
    let (month, d): (i64, i64) = (day[5..7].parse().unwrap(), day[8..10].parse().unwrap());
    match month {
        11 => d - 10,
        12 => 20 + d,
        _ => panic!("{day} is outside the recorded window"),
    }
}

/// The rows of a report's per-day table.
fn day_rows(text: &str) -> Vec<&str> {
    text.lines().filter(|l| l.starts_with("| 2026-")).collect()
}

/// AC-12: on a store built from the recorded table, the report gives each recorded day the
/// numbers of the results file and the colour the pull request listed, red for the reasons it
/// listed. Every agreed threshold is in a reason or a colour here, so moving one fails.
#[test]
fn recorded_days_keep_their_colours() {
    let dir = temp_dir("recorded-days");
    let path = the_recorded_days(&dir);
    let json_path = dir.join("result.json");
    // Three hours into 2026-12-10, UTC: the window is 2026-11-10 to 2026-12-09.
    let now_ms = (DAY_2026_11_10 + 30) * DAY_MS + 3 * 60 * 60 * 1000;
    let out = run(&[
        "--db",
        path.to_str().unwrap(),
        "--now-ms",
        &now_ms.to_string(),
        "--days",
        "30",
        "--utc-offset",
        "+0000",
        "--no-counts",
        "--json",
        json_path.to_str().unwrap(),
    ]);
    let text = stdout(&out);
    let json: Value = serde_json::from_str(&std::fs::read_to_string(&json_path).unwrap()).unwrap();
    assert_eq!(json["thresholds_agreed"], true);

    // Each day's numbers, enough and colour, as in the published file.
    let (made, recorded) = (day_rows(&text), day_rows(RECORDED));
    assert_eq!(recorded.len(), 30, "{RECORDED}");
    assert_eq!(made, recorded, "{text}");

    for row in &made {
        let day = &row[2..12];
        let colour = row.trim_end_matches(" |").rsplit("| ").next().unwrap();
        let mut reasons = Vec::new();
        for (id, m) in period(&json, day)["measures"].as_object().unwrap() {
            for r in m["reasons"].as_array().into_iter().flatten() {
                reasons.push(format!("{id}: {}", r.as_str().unwrap()));
            }
        }
        match RED_DAYS.iter().find(|(d, _)| *d == day) {
            Some((_, why)) => {
                assert_eq!(colour, "red", "{day}");
                assert_eq!(reasons, *why, "{day}");
            }
            None if GREEN_DAYS.contains(&day) => {
                assert_eq!(colour, "green", "{day}");
                assert!(reasons.is_empty(), "{day}: {reasons:?}");
            }
            None => assert_eq!(colour, "no data", "{day}"),
        }
    }
}

/// Strings planted in every place a store can hold one: provider and model labels, declared and
/// undeclared span fields, span names, an outcome, the history's own dictation texts.
const MARKERS: &[&str] = &[
    "ZQXWORDS dictated sentence",
    "ZQXAPP Slack",
    "ZQXDEVICE AirPods",
    "ZQXTITLE window",
    "ZQXMODEL",
    "ZQXSPAN",
    "ZQXOUTCOME",
];

fn marked_store(dir: &Path, enough: bool) -> PathBuf {
    let made = Made::new(dir);
    made.store
        .as_ref()
        .unwrap()
        .set_labels(hyperme_platform::trace_store::Labels {
            speech_provider: MARKERS[4].to_owned(),
            speech_model: MARKERS[4].to_owned(),
            cleanup_provider: MARKERS[4].to_owned(),
            cleanup_model: MARKERS[4].to_owned(),
            cleanup_level: MARKERS[4].to_owned(),
        });
    let n = if enough { 30 } else { 4 };
    for i in 1..=n {
        let mut trace = Dictation::pasted(60 + i as u64 * 7, 400).trace();
        let r = &mut trace.spans[0];
        r.fields
            .push(("language", FieldValue::Name(MARKERS[0].to_owned())));
        r.fields
            .push(("speech_via", FieldValue::Name(MARKERS[1].to_owned())));
        r.fields
            .push(("app_name", FieldValue::Name(MARKERS[1].to_owned())));
        r.fields
            .push(("window_title", FieldValue::Name(MARKERS[3].to_owned())));
        trace.spans[1]
            .fields
            .push(("device", FieldValue::Name(MARKERS[2].to_owned())));
        trace.spans.push(span("ZQXSPAN", 10, 10));
        made.write(&trace, at(D + 7, i));
    }
    let mut odd = command(400);
    odd.spans[0].fields = vec![("outcome", FieldValue::Name(MARKERS[6].to_owned()))];
    made.write(&odd, at(D + 7, 500));
    let path = made.close();
    // The history's own table, in the same file, with text.
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE dictations (id INTEGER PRIMARY KEY, text TEXT, app TEXT);")
        .unwrap();
    for marker in MARKERS {
        db.execute(
            "INSERT INTO dictations (text, app) VALUES (?1, ?1)",
            [marker],
        )
        .unwrap();
    }
    drop(db);
    path
}

fn assert_no_marker(text: &str, what: &str) {
    let upper = text.to_uppercase();
    assert!(
        !upper.contains("ZQX"),
        "{what} holds a planted string:\n{text}"
    );
}

/// AC-15: on stores full of made-up words, app names, device names and window titles, nothing of
/// them appears on standard output, standard error, the report file or the JSON file; on a full
/// store, a thin one, and with `--each`.
#[test]
fn numbers_only() {
    for enough in [true, false] {
        let dir = temp_dir(if enough { "markers" } else { "markers-thin" });
        let path = marked_store(&dir, enough);
        let md = dir.join("report.md");
        let (out, json) = report(&path, &["--out", md.to_str().unwrap()]);
        assert!(out.status.code() != Some(2), "{out:?}");
        assert_no_marker(&stdout(&out), "stdout");
        assert_no_marker(&String::from_utf8_lossy(&out.stderr), "stderr");
        assert_no_marker(&std::fs::read_to_string(&md).unwrap(), "the report file");
        assert_no_marker(&serde_json::to_string(&json).unwrap(), "the JSON file");
        for id in [
            "key_down",
            "release_to_text",
            "release_to_card",
            "first_word",
        ] {
            let out = run(&[
                "--db",
                path.to_str().unwrap(),
                "--since-ms",
                "0",
                "--now-ms",
                &NOW_MS.to_string(),
                "--each",
                id,
            ]);
            assert_eq!(out.status.code(), Some(0), "{out:?}");
            assert_no_marker(&stdout(&out), "--each");
            assert_no_marker(&String::from_utf8_lossy(&out.stderr), "--each stderr");
        }
    }
}

/// The main file's bytes and modification time, both tables' row counts, and the names of the
/// files in its folder.
fn snapshot(path: &Path) -> (Vec<u8>, std::time::SystemTime, i64, i64, Vec<String>) {
    let bytes = std::fs::read(path).unwrap();
    let modified = std::fs::metadata(path).unwrap().modified().unwrap();
    // Immutable: a plain read-only open would itself leave a `-wal` and `-shm` beside the store.
    let uri = format!(
        "file:{}?immutable=1",
        path.display()
            .to_string()
            .replace('%', "%25")
            .replace(' ', "%20")
            .replace('#', "%23")
            .replace('?', "%3F")
    );
    let db = Connection::open_with_flags(
        uri,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap();
    let traces = db
        .query_row("SELECT COUNT(*) FROM trace", [], |r| r.get(0))
        .unwrap();
    let spans = db
        .query_row("SELECT COUNT(*) FROM span", [], |r| r.get(0))
        .unwrap();
    drop(db);
    (bytes, modified, traces, spans, folder(path))
}

fn folder(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("history.sqlite3"))
        .collect();
    names.sort();
    names
}

/// A store as AC-16 asks: traces older than every retention window, traces whose history item is
/// gone, and the history's table, in a folder whose name has a space, as the owner's has.
fn store_for_writing_checks(name: &str) -> PathBuf {
    let dir = temp_dir(name).join("Application Support");
    std::fs::create_dir_all(&dir).unwrap();
    let made = Made::new(&dir);
    let with_history = |id: u64| {
        let mut t = Dictation::pasted(60, 400).trace();
        t.spans[0].fields.push(("history_id", FieldValue::U64(id)));
        t
    };
    for i in 1..=30 {
        made.write(&with_history(i as u64), at(D - 400, i));
        made.write(&with_history(1000 + i as u64), at(D + 7, i));
    }
    let path = made.close();
    // History items 1 to 5 only: the rest of the traces point at items that are gone, which the
    // store's own retention would delete.
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE dictations (id INTEGER PRIMARY KEY, text TEXT);
         INSERT INTO dictations (id, text) VALUES (1, 'a'), (2, 'b'), (3, 'c'), (4, 'd'), (5, 'e');",
    )
    .unwrap();
    drop(db);
    path
}

/// AC-16, no other connection: after a full report the main file's bytes, its modification time,
/// both row counts and the folder's files are what they were: no `-wal` or `-shm` is left.
#[test]
fn reads_without_writing() {
    let path = store_for_writing_checks("no-writes");
    let before = snapshot(&path);
    assert_eq!(before.4, vec!["history.sqlite3".to_owned()]);
    assert_eq!((before.2, before.3), (60, 60 * 5));
    for extra in [&[][..], &["--days", "30"], &["--no-counts"]] {
        let (out, json) = report(&path, extra);
        assert_eq!(out.status.code(), Some(0), "{out:?} {json}");
    }
    let out = run(&[
        "--db",
        path.to_str().unwrap(),
        "--since-ms",
        "0",
        "--each",
        "key_down",
    ]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(snapshot(&path), before);
}

/// AC-16, while another connection holds the store open for writing and writes nothing during
/// the run: the main file, the WAL, the row counts and the folder are unchanged.
#[test]
fn reads_without_writing_beside_a_writer() {
    let path = store_for_writing_checks("beside-writer");
    let writer = Connection::open(&path).unwrap();
    writer
        .execute_batch("PRAGMA journal_mode = WAL; BEGIN; INSERT INTO dictations (id, text) VALUES (6, 'f'); COMMIT;")
        .unwrap();
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    let before = snapshot(&path);
    let wal_before = std::fs::read(&wal).unwrap();
    assert!(!wal_before.is_empty(), "the writer's row is in the WAL");
    assert_eq!(before.4.len(), 3, "{:?}", before.4);
    let (out, json) = report(&path, &[]);
    assert_eq!(out.status.code(), Some(0), "{out:?} {json}");
    assert_eq!(snapshot(&path), before);
    assert_eq!(std::fs::read(&wal).unwrap(), wal_before);
    drop(writer);
}

/// A report read while the app writes in a loop neither fails the writer nor stalls it, and the
/// report itself reads (exit 0, 1 or 3, never 2). The writer commits every 2 ms, hundreds of
/// times a second (the app writes a few rows per dictation), and waits for a lock as the app's
/// does (2 s, `trace_store::connect`). No write may take 1.5 s, which stays inside that wait: a
/// lock the report held for longer than a moment would show. (Writes of 500 to 900 ms were seen
/// under a full parallel test run, before and after the `-shm` was made read-only.) When a
/// reader finds the index's header mid-update it takes the write slot for a moment, exclusive
/// with a writable `-shm` and shared with a read-only one (SQLite's `walIndexReadHdr`); either
/// way the writer waits microseconds. A read-only `-shm` cannot repair the header, so that read
/// fails and is made again (`budgets::read_store`).
///
/// The test is judged on what the store does, never on the runner's speed (issue 897): the
/// reports start once the writer has written, the writer must write at least once while they
/// run, and then no write may fail or take 1.5 s. How many writes fit is the runner's speed (a
/// slow runner managed 10, and 6 under `taskpolicy -b`), so it is not counted.
#[test]
fn a_report_while_the_app_writes() {
    let dir = temp_dir("while-writing");
    let made = Made::new(&dir);
    for i in 1..=30 {
        made.write(&Dictation::pasted(60, 400).trace(), at(D + 7, i));
    }
    let path = made.close();
    let stop = Arc::new(AtomicBool::new(false));
    let writes = Arc::new(AtomicU64::new(0));
    let writer = {
        let path = path.clone();
        let stop = stop.clone();
        let writes = writes.clone();
        std::thread::spawn(move || {
            let db = Connection::open(&path).unwrap();
            db.execute_batch("PRAGMA journal_mode = WAL;").unwrap();
            db.busy_timeout(Duration::from_secs(2)).unwrap();
            let mut slowest = Duration::ZERO;
            let mut failures = Vec::new();
            while !stop.load(Ordering::SeqCst) {
                let started = Instant::now();
                let result = db.execute_batch(&format!(
                    "BEGIN IMMEDIATE;
                     INSERT INTO trace (kind, started_ms, duration_us, outcome)
                       VALUES ('dictation', {}, 1000, 'pasted');
                     INSERT INTO span (trace_id, idx, parent, name, start_us, duration_us, fields, events)
                       VALUES (last_insert_rowid(), 0, NULL, 'dictation', 0, 1000, '{{}}', '{{}}');
                     COMMIT;",
                    at(D + 7, 600)
                ));
                // Timed before the count moves, so the slowest write is in by the time it shows.
                slowest = slowest.max(started.elapsed());
                match result {
                    Ok(()) => {
                        writes.fetch_add(1, Ordering::SeqCst);
                    }
                    Err(e) => failures.push(e.to_string()),
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            (slowest, failures)
        })
    };
    // The reports start once the writer is writing, however slow the runner (a deadline, not a
    // fixed wait: a writer that never writes fails here).
    let deadline = Instant::now() + Duration::from_secs(10);
    while writes.load(Ordering::SeqCst) == 0 && !writer.is_finished() {
        assert!(Instant::now() < deadline, "the writer never wrote");
        std::thread::sleep(Duration::from_millis(1));
    }
    let before = writes.load(Ordering::SeqCst);
    for _ in 0..5 {
        let (out, json) = report(&path, &[]);
        assert!(
            matches!(out.status.code(), Some(0 | 1 | 3)),
            "{out:?} {json}"
        );
    }
    let during = writes.load(Ordering::SeqCst) - before;
    stop.store(true, Ordering::SeqCst);
    let (slowest, failures) = writer.join().unwrap();
    assert!(failures.is_empty(), "the writer failed: {failures:?}");
    assert!(during > 0, "no write while the reports ran");
    assert!(
        slowest < Duration::from_millis(1500),
        "a write took {slowest:?}"
    );
}

/// Design section 12: under 10 s on a store of 10,000 traces.
#[test]
fn a_large_store_is_read_in_time() {
    let dir = temp_dir("large");
    let made = Made::new(&dir);
    let path = made.close();
    let db = Connection::open(&path).unwrap();
    db.execute_batch("BEGIN").unwrap();
    for i in 0..10_000i64 {
        let started = at(D + 1 + i % 7, i % 1000);
        db.execute(
            "INSERT INTO trace (kind, started_ms, duration_us, outcome) VALUES ('dictation', ?1, 4000000, 'pasted')",
            [started],
        )
        .unwrap();
        let id = db.last_insert_rowid();
        for (idx, (name, start, len)) in [
            ("dictation", 0, 4_000_000),
            ("mic_start", 0, 60_000),
            ("capture", 1000, 2_999_000),
            ("speech", 3_000_000, 200_000),
            ("insert", 3_400_000, 20_000),
        ]
        .into_iter()
        .enumerate()
        {
            db.execute(
                "INSERT INTO span (trace_id, idx, parent, name, start_us, duration_us, fields, events)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, '{}', '{}')",
                rusqlite::params![id, idx as i64, if idx == 0 { None } else { Some(0) }, name, start, len],
            )
            .unwrap();
        }
    }
    db.execute_batch("COMMIT").unwrap();
    drop(db);
    let started = Instant::now();
    let (out, json) = report(&path, &[]);
    let took = started.elapsed();
    assert_eq!(json["verdict"], "green", "{out:?}");
    assert!(took < Duration::from_secs(10), "took {took:?}");
}

/// `--check` on the nightly's `latest.json`: red for a red result, for a result that could not
/// read, and for one older than 36 hours; "no data" is neither green nor red; green only when
/// green and fresh.
#[test]
fn the_check_of_latest() {
    let dir = temp_dir("check");
    let latest = dir.join("latest.json");
    let check = |verdict: &str, age_hours: i64| {
        let written = NOW_MS - age_hours * 60 * 60 * 1000;
        std::fs::write(
            &latest,
            format!("{{\"verdict\":\"{verdict}\",\"generated_ms\":{written}}}"),
        )
        .unwrap();
        let out = run(&[
            "--check",
            latest.to_str().unwrap(),
            "--now-ms",
            &NOW_MS.to_string(),
        ]);
        (out.status.code(), stdout(&out))
    };
    assert_eq!(check("green", 10).0, Some(0));
    assert_eq!(check("red", 10).0, Some(1));
    assert_eq!(check("could_not_read", 10).0, Some(1));
    let (code, text) = check("green", 37);
    assert_eq!(code, Some(1));
    assert!(text.contains("older than 36 hours"), "{text}");
    assert_eq!(check("no_data", 10).0, Some(3));
    assert_eq!(check("no_data", 40).0, Some(1));
    assert_eq!(check("something else", 1).0, Some(1));
    std::fs::write(&latest, "not json").unwrap();
    let out = run(&["--check", latest.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    let out = run(&["--check", dir.join("missing.json").to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
}

/// `--each` prints one line per row of a measure since a moment, numbers only, for the measure
/// scripts.
#[test]
fn each_lists_the_rows() {
    let dir = temp_dir("each");
    let path = the_week(&dir);
    let since = at(D + 5, 0).to_string();
    let out = run(&[
        "--db",
        path.to_str().unwrap(),
        "--since-ms",
        &since,
        "--each",
        "release_to_card",
    ]);
    let lines: Vec<String> = stdout(&out).lines().map(str::to_owned).collect();
    let expected: Vec<String> = (1..=10).map(|i| (100 * i).to_string()).collect();
    assert_eq!(lines, expected);
    let out = run(&[
        "--db",
        path.to_str().unwrap(),
        "--since-ms",
        &since,
        "--each",
        "first_word",
    ]);
    let lines: BTreeMap<usize, String> = stdout(&out)
        .lines()
        .map(str::to_owned)
        .enumerate()
        .collect();
    assert_eq!(lines.len(), 10);
    assert_eq!(lines[&0], "answered 1000");
}

/// Days are the owner's local days (`--utc-offset`, which the nightly takes from `date +%z`), and
/// the window holds whole days before today only: a dictation at 23:30 UTC belongs to the next
/// day at UTC+01:00, and one made today is not read yet.
#[test]
fn days_follow_the_utc_offset() {
    let dir = temp_dir("offset");
    let made = Made::new(&dir);
    for i in 1..=20 {
        // 23:30 UTC on D+6 plus up to 20 s: 00:30 on D+7 at UTC+01:00.
        made.write(
            &Dictation::pasted(60, 400).trace(),
            at(D + 6, 23 * 60 + 30) + i * 1000,
        );
        // Today (D+8), before the report's "now".
        made.write(&Dictation::pasted(60, 400).trace(), at(D + 8, i));
    }
    let path = made.close();
    let (_, utc) = report(&path, &[]);
    assert_eq!(period(&utc, "2024-10-10")["dictations"], 20);
    assert_eq!(period(&utc, "2024-10-11")["dictations"], 0);
    assert_eq!(period(&utc, "window")["dictations"], 20);
    let (_, local) = report(&path, &["--utc-offset", "+0100"]);
    assert_eq!(period(&local, "2024-10-10")["dictations"], 0);
    assert_eq!(period(&local, "2024-10-11")["dictations"], 20);
    assert_eq!(local["window"]["utc_offset_min"], 60);
}

// The `-shm` while the app runs (coordinator's decision on PR 837, for #754): the reader opens
// it read-only (`readonly_shm=1`). The app's writer runs in another process, as it does on the
// Mac: within one process SQLite shares one `-shm` mapping per file, so a writer in the same
// process would hide what the reader does. The other process is this test binary again, run as
// `writer_in_another_process` with the store's folder in `WRITER_DIR`, using the same bundled
// SQLite as the report.

const WRITER_DIR: &str = "HYPERME_BUDGETS_WRITER_DIR";

/// The app's writer, in a process of its own. Without `WRITER_DIR` this test does nothing. With
/// it, it opens the store with the trace store's own writer, says `READY`, and then reads
/// commands: `write <first minute> <count>` writes that many pasted dictations on day D+7, then
/// one history row, and says `OK`; `crash` ends the process at once, as a crash of the app would, leaving the `-wal`
/// and `-shm` behind.
#[test]
fn writer_in_another_process() {
    use std::io::BufRead;
    let Some(dir) = std::env::var_os(WRITER_DIR) else {
        return;
    };
    let made = Made::new(Path::new(&dir));
    // The same file also holds the dictation history, written by a connection of its own that
    // does not read afterwards; its writes leave the newest frames past every read mark, so a
    // reader that could would set one.
    let history = Connection::open(Path::new(&dir).join("history.sqlite3")).unwrap();
    history
        .execute_batch("CREATE TABLE IF NOT EXISTS history_stand_in (x INTEGER)")
        .unwrap();
    println!("READY");
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["write", first, count] => {
                let (first, count): (i64, i64) = (first.parse().unwrap(), count.parse().unwrap());
                for i in 0..count {
                    made.write(&Dictation::pasted(60, 400).trace(), at(D + 7, first + i));
                }
                history
                    .execute("INSERT INTO history_stand_in VALUES (1)", [])
                    .unwrap();
                println!("OK");
            }
            ["crash"] => std::process::abort(),
            _ => panic!("unknown command"),
        }
    }
}

/// The parent's end of [`writer_in_another_process`].
struct OtherWriter {
    child: std::process::Child,
    commands: std::process::ChildStdin,
    answers: std::io::Lines<std::io::BufReader<std::process::ChildStdout>>,
}

impl OtherWriter {
    fn start(dir: &Path) -> OtherWriter {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "writer_in_another_process",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(WRITER_DIR, dir)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let commands = child.stdin.take().unwrap();
        let answers =
            std::io::BufRead::lines(std::io::BufReader::new(child.stdout.take().unwrap()));
        let mut writer = OtherWriter {
            child,
            commands,
            answers,
        };
        writer.wait_for("READY");
        writer
    }

    fn wait_for(&mut self, word: &str) {
        for line in self.answers.by_ref() {
            // libtest writes "test writer_in_another_process ... " before the test runs, with
            // no line break, so the first word shares its line.
            if line.unwrap().trim_end().ends_with(word) {
                return;
            }
        }
        panic!("the writer process ended before {word}");
    }

    fn write(&mut self, first_minute: i64, count: i64) {
        use std::io::Write;
        writeln!(self.commands, "write {first_minute} {count}").unwrap();
        self.commands.flush().unwrap();
        self.wait_for("OK");
    }

    fn crash(mut self) {
        use std::io::Write;
        writeln!(self.commands, "crash").unwrap();
        self.commands.flush().unwrap();
        let _ = self.child.wait();
    }
}

impl Drop for OtherWriter {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The store, its `-wal` and its `-shm`, byte for byte.
fn three_files(path: &Path) -> [Vec<u8>; 3] {
    ["", "-wal", "-shm"].map(|suffix| {
        std::fs::read(format!("{}{suffix}", path.display()))
            .unwrap_or_else(|e| panic!("reading {suffix}: {e}"))
    })
}

fn assert_unchanged(before: &[Vec<u8>; 3], path: &Path, what: &str) {
    let after = three_files(path);
    for (i, name) in ["the store", "the -wal", "the -shm"].iter().enumerate() {
        assert!(before[i] == after[i], "{what}: {name} changed");
    }
}

/// AC-16 with the app running in another process: a full report leaves the store, the `-wal`
/// and the `-shm` byte for byte as they were, and reads the newest rows; twice, with the writer
/// writing between the reports. Without `readonly_shm=1` each read sets a read mark in the
/// `-shm` (4 bytes). `readonly_shm` is a URI option of SQLite's Unix VFS that sqlite.org/uri.html
/// does not list: if the bundled SQLite ever ignores it, this `-shm` check is the test that fails.
#[test]
fn a_report_beside_another_process_changes_no_file() {
    let dir = temp_dir("other-process");
    let path = dir.join("history.sqlite3");
    let mut writer = OtherWriter::start(&dir);
    writer.write(1, 25);
    for (newest, expected) in [(0, 25), (100, 30)] {
        if newest > 0 {
            writer.write(newest, 5);
        }
        let before = three_files(&path);
        let (out, json) = report(&path, &[]);
        assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
        assert_eq!(
            measure(&json, "window", "key_down")["count"],
            expected,
            "the newest rows were not read"
        );
        assert_unchanged(&before, &path, "a report beside a writer");
    }
}

/// The cost of a read-only `-shm`: when no read mark in it fits, the reader cannot set one, so
/// the report could not read (exit 2, red), and nothing changed. It never falls back to a mode
/// that writes. The test leaves the made-up store's marks unusable (all "not used"), with the
/// writer open and its last frames not yet checkpointed.
#[test]
fn no_read_mark_is_could_not_read() {
    let dir = temp_dir("no-read-mark");
    let path = dir.join("history.sqlite3");
    let mut writer = OtherWriter::start(&dir);
    writer.write(1, 25);
    let shm = PathBuf::from(format!("{}-shm", path.display()));
    // Read marks 1 to 4, at bytes 104 to 119 of the WAL index (sqlite.org/walformat.html, 2.1),
    // written in place: the idle writer has the file mapped, so it is not truncated.
    {
        use std::io::{Seek, SeekFrom, Write};
        let mut file = std::fs::OpenOptions::new().write(true).open(&shm).unwrap();
        file.seek(SeekFrom::Start(104)).unwrap();
        file.write_all(&[0xff; 16]).unwrap();
    }
    let before = three_files(&path);
    let (out, json) = report(&path, &[]);
    assert_eq!(out.status.code(), Some(2), "{}", stdout(&out));
    assert_eq!(json["verdict"], "could_not_read");
    // SQLite's own reason, SQLITE_READONLY_CANTINIT: a read-only `-shm` could not set a mark.
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("readonly database"), "{stderr}");
    assert_unchanged(&before, &path, "a report with no read mark");
    drop(writer);
}

/// After a crash of the app (the `-wal` and `-shm` left, no process holding them), the reader
/// reads the WAL into its own memory: the newest rows are read and no file is rebuilt or changed.
#[test]
fn after_a_crash_nothing_is_rebuilt() {
    let dir = temp_dir("after-crash");
    let path = dir.join("history.sqlite3");
    let mut writer = OtherWriter::start(&dir);
    writer.write(1, 25);
    writer.crash();
    let before = three_files(&path);
    let (out, json) = report(&path, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    assert_eq!(measure(&json, "window", "key_down")["count"], 25);
    assert_unchanged(&before, &path, "a report after a crash");
}
