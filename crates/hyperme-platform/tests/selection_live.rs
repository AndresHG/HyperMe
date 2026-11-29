//! Spec 151, R-1, R-18 (review of PR 324): how long the real Accessibility reads take on this
//! Mac. Ignored by default: it reads the frontmost app, needs the Accessibility permission, and
//! measures rather than checks. Prints timings and the kind of answer only, never any text.
//!
//!   cargo test --release -p hyperme-platform --test selection_live -- --ignored --nocapture

#![cfg(target_os = "macos")]

use std::time::Instant;

use hyperme_core::traits::{Probe, Selection};
use hyperme_platform::selection::MacSelection;

#[test]
#[ignore = "a measurement on the real frontmost app: run with --ignored --nocapture"]
fn accessibility_read_times() {
    let selection = MacSelection;
    let mut probes = Vec::new();
    let mut checks = Vec::new();
    let mut kinds = Vec::new();
    for _ in 0..30 {
        let start = Instant::now();
        let probe = selection.probe();
        probes.push(start.elapsed().as_micros() as u64);
        kinds.push(match &probe {
            Probe::Text { .. } => "text",
            Probe::Empty => "empty",
            Probe::Unknown { .. } => "unknown",
            Probe::Secure => "secure",
        });
        let start = Instant::now();
        let _ = selection.still_focused(&probe);
        checks.push(start.elapsed().as_micros() as u64);
    }
    let pct = |v: &mut Vec<u64>, p: usize| {
        v.sort_unstable();
        v[((v.len() - 1) * p).div_ceil(100)]
    };
    kinds.dedup();
    println!(
        "answers {kinds:?}; probe µs p50 {} p90 {} max {}; focus check µs p50 {} p90 {} max {}",
        pct(&mut probes, 50),
        pct(&mut probes, 90),
        pct(&mut probes, 100),
        pct(&mut checks, 50),
        pct(&mut checks, 90),
        pct(&mut checks, 100),
    );
}
