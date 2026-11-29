//! Spec 151, AC-1 and AC-18 (R-31, R-32), and the 0.2 rule "measure the dictation path before
//! and after": what voice edits add to key-down to recording and to key release to text, in the
//! engine itself.
//!
//! Ignored by default because it measures on the real clock. Run it in release mode on the
//! machine whose numbers go to `docs/results/`:
//!
//!   cargo test --release -p hyperme-core --test voice_edits_overhead -- --ignored --nocapture
//!
//! Every provider is a fake that answers at once, and the selection reader answers at once, so
//! the numbers are the engine's own work: "before" is an engine without edits (the 0.2 preview
//! off, the exact 0.1 path), "after" is the same dictation with edits on and text selected (the
//! probe on the blocking pool, then the router). The edit row is a voice edit with an instant
//! model. Runs alternate in blocks so drift hits each alike. The live numbers with a real model
//! and real Accessibility (AC-17) come from the owner's Mac.

mod common;

use std::time::{Duration, Instant};

use common::*;
use hyperme_core::dictation::{Event, Settings, Status};

const BLOCKS: usize = 20;
const PER_BLOCK: usize = 50;

fn fast_settings() -> Settings {
    let mut s = settings();
    s.min_hold = Duration::ZERO;
    s.double_tap = Duration::ZERO;
    s.sounds = false;
    s
}

const DICTATION: &str = "please send the quarterly numbers to the whole team today";

fn engine(edits: Option<FakeEdits>, said: &str, log: &Log) -> Harness {
    let speech = FakeSpeech::new(log, said);
    let cleanup = FakeCleanup::new(
        log,
        "Please send the quarterly numbers to the whole team today.",
    );
    match edits {
        Some(edits) => Harness::with_edits_settings(log, speech, cleanup, fast_settings(), edits),
        None => Harness::start(log, speech, cleanup, fast_settings()),
    }
}

/// One dictation: microseconds from key-down to `Recording`, and from key release to `end`.
async fn run(h: &mut Harness, end: &Status) -> (u64, u64) {
    let down = Instant::now();
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    let to_recording = down.elapsed().as_micros() as u64;
    h.frames(0, 3).await;
    tokio::time::sleep(Duration::from_millis(2)).await;
    let released = Instant::now();
    h.send(Event::KeyUp).await;
    h.until(end).await;
    let to_text = released.elapsed().as_micros() as u64;
    h.until(&Status::Idle).await;
    (to_recording, to_text)
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    let rank = ((p / 100.0) * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

fn row(name: &str, samples: &mut [u64]) -> String {
    samples.sort_unstable();
    format!(
        "| {name} | {} | {} | {} |",
        percentile(samples, 50.0),
        percentile(samples, 90.0),
        percentile(samples, 99.0)
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a measurement: run with --release -- --ignored --nocapture"]
async fn voice_edits_overhead_on_the_dictation_path() {
    let log = Log::new();
    let done = Status::Done {
        raw: false,
        via: None,
    };
    let replaced = Status::Replaced { via: None };
    let mut off = engine(None, DICTATION, &log);
    let mut on = engine(
        Some(FakeEdits::on(FakeSelection::text(
            &log,
            "some selected text",
        ))),
        DICTATION,
        &log,
    );
    let mut edit = engine(
        Some(FakeEdits::on(FakeSelection::text(
            &log,
            "some selected text",
        ))),
        "Hyper, make this shorter",
        &log,
    );
    for _ in 0..20 {
        run(&mut off, &done).await;
        run(&mut on, &done).await;
        run(&mut edit, &replaced).await;
    }
    let (mut off_down, mut off_text) = (Vec::new(), Vec::new());
    let (mut on_down, mut on_text) = (Vec::new(), Vec::new());
    let (mut edit_down, mut edit_text) = (Vec::new(), Vec::new());
    for _ in 0..BLOCKS {
        for _ in 0..PER_BLOCK {
            let (d, t) = run(&mut off, &done).await;
            off_down.push(d);
            off_text.push(t);
        }
        for _ in 0..PER_BLOCK {
            let (d, t) = run(&mut on, &done).await;
            on_down.push(d);
            on_text.push(t);
        }
        for _ in 0..PER_BLOCK {
            let (d, t) = run(&mut edit, &replaced).await;
            edit_down.push(d);
            edit_text.push(t);
        }
    }
    println!("\n| Engine, µs | p50 | p90 | p99 |\n| --- | --- | --- | --- |");
    println!(
        "{}",
        row("Key-down to recording, edits off (0.1)", &mut off_down)
    );
    println!("{}", row("Key-down to recording, edits on", &mut on_down));
    println!("{}", row("Key-down to recording, edit", &mut edit_down));
    println!("{}", row("Release to text, edits off (0.1)", &mut off_text));
    println!(
        "{}",
        row("Release to text, edits on, plain dictation", &mut on_text)
    );
    println!(
        "{}",
        row("Release to replaced, edit (instant model)", &mut edit_text)
    );
    // R-31: key-down to recording stays far inside the 50 ms budget with edits on.
    assert!(percentile(&on_down, 99.0) < 50_000);
}
