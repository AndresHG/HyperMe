//! Spec 27 slice 6 (R-33, R-34, AC-16) and the 0.2 rule "measure the dictation path before and
//! after": what the command path adds to key-down to recording, to key release to text for a
//! plain dictation, and how long the engine takes from key release to handing a command over.
//!
//! Ignored by default because it measures on the real clock. Run it in release mode on the
//! machine whose numbers go to `docs/results/`:
//!
//!   cargo test --release -p hyperme-core --test commands_overhead -- --ignored --nocapture
//!
//! Every provider is a fake that answers at once, and so is the command handler, so the numbers
//! are the engine's own work. "Before" is the 0.2 engine with voice edits on and no command
//! handler (what master ran before this change); "after" adds the command handler. Release to
//! card on the owner's Mac, with the real models, is AC-15 (slice 10): the stages' own times are
//! in `docs/results/2026-11-29-command-stages.md`.

mod common;

use std::time::{Duration, Instant};

use common::*;
use hyperme_core::commands::handler::Ran;
use hyperme_core::dictation::{Event, Settings, Status};
use hyperme_core::traits::Probe;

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
const COMMAND: &str = "Hyper, remind me to send the quarterly numbers tomorrow";

fn edits(log: &Log, commands: bool) -> FakeEdits {
    FakeEdits {
        commands: commands.then(|| FakeCommands {
            log: log.clone(),
            ran: Some(Ran::Taken),
        }),
        ..FakeEdits::on(FakeSelection::with(log, Probe::Empty))
    }
}

fn engine(edits: FakeEdits, said: &str, log: &Log) -> Harness {
    let speech = FakeSpeech::new(log, said);
    let cleanup = FakeCleanup::new(
        log,
        "Please send the quarterly numbers to the whole team today.",
    );
    Harness::with_edits_settings(log, speech, cleanup, fast_settings(), edits)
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
    let to_end = released.elapsed().as_micros() as u64;
    h.until(&Status::Idle).await;
    (to_recording, to_end)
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
async fn commands_overhead_on_the_dictation_path() {
    let log = Log::new();
    let done = Status::Done {
        raw: false,
        via: None,
    };
    let mut before = engine(edits(&log, false), DICTATION, &log);
    let mut after = engine(edits(&log, true), DICTATION, &log);
    let mut command = engine(edits(&log, true), COMMAND, &log);
    for _ in 0..20 {
        run(&mut before, &done).await;
        run(&mut after, &done).await;
        run(&mut command, &Status::Acted).await;
    }
    let (mut before_down, mut before_text) = (Vec::new(), Vec::new());
    let (mut after_down, mut after_text) = (Vec::new(), Vec::new());
    let (mut command_down, mut command_handed) = (Vec::new(), Vec::new());
    for _ in 0..BLOCKS {
        for _ in 0..PER_BLOCK {
            let (d, t) = run(&mut before, &done).await;
            before_down.push(d);
            before_text.push(t);
        }
        for _ in 0..PER_BLOCK {
            let (d, t) = run(&mut after, &done).await;
            after_down.push(d);
            after_text.push(t);
        }
        for _ in 0..PER_BLOCK {
            let (d, t) = run(&mut command, &Status::Acted).await;
            command_down.push(d);
            command_handed.push(t);
        }
    }
    println!("\n| Engine, µs | p50 | p90 | p99 |\n| --- | --- | --- | --- |");
    println!(
        "{}",
        row(
            "Key-down to recording, before (no command handler)",
            &mut before_down
        )
    );
    println!(
        "{}",
        row(
            "Key-down to recording, after, plain dictation",
            &mut after_down
        )
    );
    println!(
        "{}",
        row("Key-down to recording, after, command", &mut command_down)
    );
    println!(
        "{}",
        row("Release to text, before, plain dictation", &mut before_text)
    );
    println!(
        "{}",
        row("Release to text, after, plain dictation", &mut after_text)
    );
    println!(
        "{}",
        row(
            "Release to command handed over (instant handler)",
            &mut command_handed
        )
    );
    // R-34: key-down to recording stays far inside the 50 ms budget with commands on.
    assert!(percentile(&after_down, 99.0) < 50_000);
    assert!(percentile(&command_down, 99.0) < 50_000);
}
