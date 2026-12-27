//! Spec 271 slice 4 with spec 27 slice 8, and the 0.2 rule "measure before and after": what
//! handing a question to Chat costs from key release, in the engine itself.
//!
//! Ignored by default because it measures on the real clock. Run it in release mode on the
//! machine whose numbers go to `docs/results/`:
//!
//!   cargo test --release -p hyperme-core --test questions_overhead -- --ignored --nocapture
//!
//! Every provider is a fake that answers at once, so the numbers are the engine's own work.
//! "Before" is "Hyper, what's on today?" with no question handler (as 0.1 was): it is
//! cleaned and pasted, release to text. "After" is the same words with the handler set: release
//! to `Question`, the moment the engine calls the handler, which shows the answer card at once
//! (the card's own drawing is the pill's, measured by `scripts/measure-pill.sh`). The answer's
//! own time is the model's (spec 271 AC-13, live on the owner's Mac).

mod common;

use std::time::{Duration, Instant};

use common::*;
use hyperme_core::commands::questions::Asked;
use hyperme_core::dictation::{Event, Settings, Status};
use hyperme_core::traits::Probe;

const BLOCKS: usize = 20;
const PER_BLOCK: usize = 50;
const SAID: &str = "Hyper, what's on today?";

fn fast_settings() -> Settings {
    let mut s = settings();
    s.min_hold = Duration::ZERO;
    s.double_tap = Duration::ZERO;
    s.sounds = false;
    s
}

fn engine(questions: bool, log: &Log) -> Harness {
    let speech = FakeSpeech::new(log, SAID);
    let cleanup = FakeCleanup::new(log, "Hyper, what's on today?");
    if !questions {
        return Harness::start(log, speech, cleanup, fast_settings());
    }
    let mut edits = FakeEdits::on(FakeSelection::with(log, Probe::Empty));
    edits.questions = Some(FakeQuestions {
        log: log.clone(),
        answer: Some(Asked::Answered),
        holds: false,
        takes: Duration::ZERO,
    });
    Harness::with_edits_settings(log, speech, cleanup, fast_settings(), edits)
}

/// Microseconds from key release to `end`.
async fn run(h: &mut Harness, end: &Status) -> u64 {
    h.send(Event::KeyDown).await;
    h.until(&Status::Recording).await;
    h.frames(0, 3).await;
    tokio::time::sleep(Duration::from_millis(2)).await;
    let released = Instant::now();
    h.send(Event::KeyUp).await;
    h.until(end).await;
    let micros = released.elapsed().as_micros() as u64;
    h.until(&Status::Idle).await;
    micros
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
async fn release_to_card_for_a_question() {
    let log = Log::new();
    let done = Status::Done {
        raw: false,
        via: None,
    };
    let mut before = engine(false, &log);
    let mut after = engine(true, &log);
    for _ in 0..20 {
        run(&mut before, &done).await;
        run(&mut after, &Status::Question).await;
    }
    let (mut pasted, mut asked) = (Vec::new(), Vec::new());
    for _ in 0..BLOCKS {
        for _ in 0..PER_BLOCK {
            pasted.push(run(&mut before, &done).await);
        }
        for _ in 0..PER_BLOCK {
            asked.push(run(&mut after, &Status::Question).await);
        }
    }
    println!("\n| Engine, µs | p50 | p90 | p99 |\n| --- | --- | --- | --- |");
    println!(
        "{}",
        row("Before: release to text (pasted, no handler)", &mut pasted)
    );
    println!(
        "{}",
        row("After: release to Question (card shown)", &mut asked)
    );
    // Spec 27 R-34: release to card under 1 s; the engine's part is a sliver of it.
    assert!(percentile(&asked, 99.0) < 50_000);
}
