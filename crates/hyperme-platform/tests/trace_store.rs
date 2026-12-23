//! Spec 182 (trace store), slice 2: traces kept in the history's SQLite file. Traces are made
//! with the core's own spans; every store lives in a fresh folder under the target directory.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use hyperme_core::config::Retention;
use hyperme_core::trace::{DictationTrace, Outcome, TraceSink, subscriber};
use hyperme_core::traits::History;
use hyperme_platform::history::{ChatSettings, HistorySettings, SqliteHistory};
use hyperme_platform::trace_store::{Labels, TraceSettings, TraceStore};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("traces")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn settings(history: bool) -> TraceSettings {
    TraceSettings {
        keep: true,
        history,
        retention: Retention::Days(30),
    }
}

/// A store on a manual clock starting at day 100, in the history's file.
fn open(dir: &Path, settings: TraceSettings) -> (Arc<TraceStore>, Arc<AtomicI64>) {
    let clock = Arc::new(AtomicI64::new(100 * DAY_MS));
    let now = clock.clone();
    let store = TraceStore::open_with_clock(&dir.join("history.sqlite3"), settings, move || {
        now.load(Ordering::SeqCst)
    })
    .unwrap();
    store.set_labels(Labels {
        speech_provider: "speechmatics".into(),
        speech_model: "enhanced".into(),
        cleanup_provider: "groq".into(),
        cleanup_model: "fast-model".into(),
        cleanup_level: "light".into(),
    });
    (Arc::new(store), clock)
}

fn history(dir: &Path, enabled: bool) -> SqliteHistory {
    SqliteHistory::open_with_clock(
        dir,
        HistorySettings {
            enabled,
            retention: Retention::Days(30),
            size_limit_bytes: 1024 * 1024 * 1024,
        },
        ChatSettings {
            keep: true,
            retention: Retention::Unlimited,
        },
        || 100 * DAY_MS,
    )
    .unwrap()
}

/// Runs one dictation's spans through a subscriber that writes to `store`.
fn dictation(store: &Arc<TraceStore>, history_id: Option<i64>, outcome: Outcome) {
    let sink: Arc<dyn TraceSink> = store.clone();
    tracing::dispatcher::with_default(&subscriber(vec![sink]), || {
        let mut trace = DictationTrace::dictation();
        if let Some(id) = history_id {
            trace.history_id(id);
        }
        trace.first_audio(None, None);
        trace.released();
        trace.transcript(Some("en"));
        trace.dictionary(1);
        trace.words(6);
        trace.cleanup_started();
        trace.first_token();
        trace.ready(false);
        trace.inserted();
        trace.end(outcome);
    });
    store.flush();
}

/// AC-2 (R-8), AC-5 (R-10): every dictation is kept, pasted or not, with its labels; a
/// history item's trace comes back with its spans in order; stage percentiles group speech and
/// cleanup by provider and model.
#[test]
fn traces_are_kept_and_read_back() {
    let dir = temp_dir("kept");
    let mut h = history(&dir, true);
    let (store, _) = open(&dir, settings(true));
    let id = h.begin(Some("TextEdit")).unwrap();
    h.done(id, "hello there", "heard", Some("en")).unwrap();
    dictation(&store, Some(id), Outcome::Pasted);
    dictation(&store, None, Outcome::Cancelled);
    assert_eq!(store.count().unwrap(), 2);

    let trace = store.trace_for(id).unwrap().unwrap();
    assert_eq!(trace.outcome, "pasted");
    assert_eq!(trace.labels.cleanup_model, "fast-model");
    let names: Vec<&str> = trace.spans.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "dictation",
            "mic_start",
            "capture",
            "speech",
            "dictionary",
            "cleanup",
            "insert"
        ]
    );
    assert_eq!(trace.spans[0].fields["words"], 6);
    assert_eq!(trace.spans[4].fields["entries_applied"], 1);
    assert!(trace.spans[5].events.contains_key("first_token"));

    let stats = store.stage_percentiles(0).unwrap();
    let speech = stats.iter().find(|s| s.stage == "speech").unwrap();
    assert_eq!(speech.count, 2);
    assert_eq!(speech.provider.as_deref(), Some("speechmatics"));
    let insert = stats.iter().find(|s| s.stage == "insert").unwrap();
    assert_eq!(insert.provider, None);
    assert!(store.trace_for(9999).unwrap().is_none());
}

/// AC-3 (R-5): the database file holds no text: not the transcript the history keeps in its
/// own table, not the app name; only the trace's numbers and names.
#[test]
fn the_trace_tables_hold_no_text() {
    let dir = temp_dir("no-text");
    let mut h = history(&dir, true);
    let (store, _) = open(&dir, settings(true));
    let id = h.begin(Some("SecretApp")).unwrap();
    h.done(id, "confidential quarterly numbers", "heard", Some("en"))
        .unwrap();
    dictation(&store, Some(id), Outcome::Pasted);
    let trace = store.trace_for(id).unwrap().unwrap();
    let shown = format!("{trace:?}");
    for text in ["confidential", "quarterly", "SecretApp"] {
        assert!(!shown.contains(text), "{shown}");
    }
}

/// AC-4 (R-9): deleting a history item deletes its trace; retention drops old traces; a
/// cancelled dictation, whose item is discarded at once, keeps its trace until it is old.
#[test]
fn traces_follow_their_history_items_and_retention() {
    let dir = temp_dir("retention");
    let mut h = history(&dir, true);
    let (store, clock) = open(&dir, settings(true));
    let id = h.begin(Some("TextEdit")).unwrap();
    h.done(id, "keep me", "heard", Some("en")).unwrap();
    dictation(&store, Some(id), Outcome::Pasted);
    let gone = h.begin(Some("TextEdit")).unwrap();
    h.discard(gone).unwrap();
    dictation(&store, Some(gone), Outcome::Cancelled);
    assert_eq!(store.count().unwrap(), 2);

    h.delete_item(id).unwrap();
    store.cleanup();
    store.flush();
    assert!(store.trace_for(id).unwrap().is_none());
    assert_eq!(store.count().unwrap(), 1, "the cancelled trace stays");

    clock.store(131 * DAY_MS, Ordering::SeqCst);
    store.cleanup();
    store.flush();
    assert_eq!(store.count().unwrap(), 0);
}

/// AC-4 (R-9a, TS-1): with history off, traces are kept 30 days though their items are gone;
/// with Keep timing traces off, nothing is written.
#[test]
fn history_off_keeps_traces_thirty_days_and_the_switch_stops_them() {
    let dir = temp_dir("history-off");
    let mut h = history(&dir, false);
    let (store, clock) = open(&dir, settings(false));
    let id = h.begin(Some("TextEdit")).unwrap();
    h.done(id, "gone at once", "heard", Some("en")).unwrap();
    h.cleanup().unwrap();
    dictation(&store, Some(id), Outcome::Pasted);
    store.cleanup();
    store.flush();
    assert_eq!(store.count().unwrap(), 1);
    clock.store(129 * DAY_MS, Ordering::SeqCst);
    store.cleanup();
    store.flush();
    assert_eq!(store.count().unwrap(), 1);
    clock.store(131 * DAY_MS, Ordering::SeqCst);
    store.cleanup();
    store.flush();
    assert_eq!(store.count().unwrap(), 0);

    store.set_settings(TraceSettings {
        keep: false,
        ..settings(false)
    });
    dictation(&store, None, Outcome::Pasted);
    assert_eq!(store.count().unwrap(), 0);
}

/// AC-6 (R-11): a store that cannot write drops the trace; the caller is not slowed or failed.
#[test]
fn a_store_that_cannot_write_drops_traces_quietly() {
    let dir = temp_dir("broken");
    let (store, _) = open(&dir, settings(true));
    // Replace the database with a folder: every write fails from now on.
    std::fs::remove_file(dir.join("history.sqlite3")).unwrap();
    let _ = std::fs::remove_file(dir.join("history.sqlite3-wal"));
    let _ = std::fs::remove_file(dir.join("history.sqlite3-shm"));
    std::fs::create_dir(dir.join("history.sqlite3")).unwrap();
    let started = std::time::Instant::now();
    dictation(&store, None, Outcome::Pasted);
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    assert!(store.count().is_err());
}

/// One failed dictation that ended after speech, its kind recorded on the root.
fn failed(store: &Arc<TraceStore>, kind: &'static str) {
    let sink: Arc<dyn TraceSink> = store.clone();
    tracing::dispatcher::with_default(&subscriber(vec![sink]), || {
        let mut trace = DictationTrace::dictation();
        trace.first_audio(None, None);
        trace.released();
        trace.fail(kind);
    });
    store.flush();
}

/// Spec 200 AC-1 (R-2 to R-4): `traces_since` gives the traces of a window newest first, up to
/// a limit, as rows Diagnostics computes from; `outcome_counts` counts every trace of the
/// window, past the limit. A fallback's provider is the one a row names.
#[test]
fn diagnostics_reads_the_traces_of_a_window() {
    let dir = temp_dir("diagnostics");
    let (store, clock) = open(&dir, settings(false));
    dictation(&store, None, Outcome::Pasted);
    clock.store(105 * DAY_MS, Ordering::SeqCst);
    for _ in 0..3 {
        dictation(&store, None, Outcome::Pasted);
    }
    // A trace starts at the clock minus its real duration, so each later trace moves the clock
    // on: on a frozen clock a slower trace would start earlier and the order would flake (#656).
    clock.store(105 * DAY_MS + 60_000, Ordering::SeqCst);
    {
        let sink: Arc<dyn TraceSink> = store.clone();
        tracing::dispatcher::with_default(&subscriber(vec![sink]), || {
            let mut trace = DictationTrace::dictation();
            trace.first_audio(None, None);
            trace.released();
            trace.transcript(Some("es"));
            trace.speech_via("backup", "backup-model");
            trace.cleanup_started();
            trace.ready(true);
            trace.inserted();
            trace.end(Outcome::Copied);
        });
        store.flush();
    }
    clock.store(105 * DAY_MS + 120_000, Ordering::SeqCst);
    failed(&store, "speech_timeout");

    let since = 101 * DAY_MS;
    let traces = store.traces_since(since, 100).unwrap();
    assert_eq!(
        traces.len(),
        5,
        "the trace of day 100 is outside the window"
    );
    assert_eq!(traces[0].outcome, "failed", "newest first");
    assert_eq!(store.traces_since(since, 2).unwrap().len(), 2);

    let rows: Vec<_> = traces.iter().map(|t| t.row()).collect();
    assert_eq!(rows[0].error_kind.as_deref(), Some("speech_timeout"));
    assert_eq!(rows[0].release_to_text_us, None);
    let copied = &rows[1];
    assert_eq!(copied.outcome, "copied");
    assert_eq!(
        copied.speech,
        Some(("backup".to_string(), "backup-model".to_string()))
    );
    assert_eq!(
        copied.cleanup,
        Some(("groq".to_string(), "fast-model".to_string()))
    );
    assert!(copied.release_to_text_us.is_some());
    let pasted = &rows[2];
    assert_eq!(
        pasted.speech,
        Some(("speechmatics".to_string(), "enhanced".to_string()))
    );
    let names: Vec<&str> = pasted.stages.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "mic_start",
            "capture",
            "speech",
            "dictionary",
            "cleanup",
            "insert"
        ]
    );
    let after_capture: u64 = pasted
        .stages
        .iter()
        .filter(|s| !["mic_start", "capture"].contains(&s.name.as_str()))
        .map(|s| s.duration_us)
        .sum();
    assert!(pasted.release_to_text_us.unwrap() >= after_capture);

    let view = hyperme_core::diagnostics::compute(&rows, 105 * DAY_MS);
    assert_eq!(view.failures, vec![("speech_timeout".to_string(), 1)]);

    let counts = store.outcome_counts(since).unwrap();
    assert_eq!(
        counts,
        vec![
            ("copied".to_string(), 1),
            ("failed".to_string(), 1),
            ("pasted".to_string(), 3)
        ]
    );
    assert_eq!(
        store.outcome_counts(0).unwrap()[2],
        ("pasted".to_string(), 4)
    );
}

/// Spec 200 AC-4 (R-10, R-11): a history item's trace gives one bar per stage, offsets from
/// key-down and durations from the trace, in the order the stages ran; an item without a trace
/// gives none.
#[test]
fn a_history_items_trace_gives_one_bar_per_stage() {
    let dir = temp_dir("bars");
    let mut h = history(&dir, true);
    let (store, _) = open(&dir, settings(true));
    let id = h.begin(Some("TextEdit")).unwrap();
    h.done(id, "hello", "heard", Some("en")).unwrap();
    dictation(&store, Some(id), Outcome::Pasted);
    let trace = store.trace_for(id).unwrap().unwrap();
    let bars = trace.bars();
    let names: Vec<&str> = bars.iter().map(|b| b.stage.as_str()).collect();
    assert_eq!(
        names,
        ["mic_start", "speech", "dictionary", "cleanup", "insert"]
    );
    for bar in &bars {
        let span = trace.spans.iter().find(|s| s.name == bar.stage).unwrap();
        assert_eq!(bar.start_us, span.start_us - trace.spans[0].start_us);
        assert_eq!(bar.duration_us, span.duration_us);
    }
    assert!(bars.windows(2).all(|w| w[0].start_us <= w[1].start_us));
    assert!(store.trace_for(id + 1).unwrap().is_none());
}

/// Review of PR 365 (spec 27 R-29): a command's trace is found by its own key, even after its
/// history id is reused by the next dictation, whose trace then answers to that id.
#[test]
fn a_trace_is_found_by_its_key_after_its_history_id_is_reused() {
    let dir = temp_dir("by-key");
    let (store, _) = open(&dir, settings(true));
    let sink: Arc<dyn TraceSink> = store.clone();
    let mut key = 0;
    tracing::dispatcher::with_default(&subscriber(vec![sink]), || {
        let mut trace = DictationTrace::dictation();
        trace.history_id(5);
        key = trace.key();
        trace.released();
        trace.transcript(Some("en"));
        drop(trace.command());
        trace.end(Outcome::Acted);
    });
    // The command's row went; the next, plain dictation reused id 5.
    dictation(&store, Some(5), Outcome::Pasted);
    store.flush();
    let latest = store.trace_for(5).unwrap().unwrap();
    assert_eq!(latest.outcome, "pasted");
    let own = store.trace_by_key(key as i64).unwrap().unwrap();
    assert_eq!(own.outcome, "acted");
    assert!(own.spans.iter().any(|s| s.name == "command"));
    assert!(store.trace_by_key(key as i64 + 1).unwrap().is_none());
}

/// A Bluetooth output that can be muted, for #1075.
struct Headset;

impl hyperme_core::microphones::OutputMute for Headset {
    fn mute(&mut self) -> bool {
        true
    }
    fn unmute(&mut self) -> bool {
        true
    }
    fn playing(&self) -> bool {
        false
    }
    fn info(&self) -> hyperme_core::microphones::OutputInfo {
        hyperme_core::microphones::OutputInfo {
            kind: Some("bluetooth"),
            rate_hz: Some(48_000),
        }
    }
}

struct Silent;

impl hyperme_core::traits::Microphone for Silent {
    fn start(&mut self) -> Result<(), hyperme_core::traits::Error> {
        Ok(())
    }
    fn stop(&mut self) {}
}

/// #1075: the output's mute and restore are kept with the dictation's trace and read back as
/// marks for Report a problem, with their fields; they are neither stages nor History bars.
#[test]
fn issue1075_the_output_mute_and_restore_are_kept_as_marks() {
    use hyperme_core::microphones::{MuteSettings, Muting};
    use hyperme_core::traits::Microphone;

    let dir = temp_dir("output");
    let mut h = history(&dir, true);
    let (store, _) = open(&dir, settings(true));
    let id = h.begin(Some("TextEdit")).unwrap();
    h.done(id, "hello", "heard", Some("en")).unwrap();
    let mut mic = Muting::new(
        Silent,
        Headset,
        MuteSettings::new(true),
        std::time::Duration::ZERO,
    );
    let sink: Arc<dyn TraceSink> = store.clone();
    tracing::dispatcher::with_default(&subscriber(vec![sink]), || {
        let mut trace = DictationTrace::dictation();
        trace.history_id(id);
        trace.in_scope(|| mic.start()).unwrap();
        trace.first_audio(None, None);
        trace.released();
        mic.stop();
        trace.transcript(Some("en"));
        trace.inserted();
        trace.end(Outcome::Pasted);
    });
    store.flush();

    let trace = store.trace_for(id).unwrap().unwrap();
    let row = trace.row();
    assert!(
        row.stages.iter().all(|s| !s.name.starts_with("output_")),
        "{:?}",
        row.stages
    );
    assert!(trace.bars().iter().all(|b| !b.stage.starts_with("output_")));
    let marks: Vec<_> = row
        .output
        .iter()
        .map(|m| (m.restore, m.ok, m.kind.as_deref(), m.rate_hz))
        .collect();
    assert_eq!(
        marks,
        [
            (false, Some(true), Some("bluetooth"), Some(48_000)),
            (true, Some(true), Some("bluetooth"), Some(48_000)),
        ]
    );
    assert!(row.output[0].at_us <= row.output[1].at_us);
}
