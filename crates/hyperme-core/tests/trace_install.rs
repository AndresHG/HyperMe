//! Issue #1279: the app's one subscriber hears every dictation, on whatever thread, even when a
//! thread reached the spans before it was installed.
//!
//! Its own test binary: a subscriber is installed for the whole process, once.

mod common;

use std::sync::Arc;

use common::FakeTraces;
use hyperme_core::trace::{DictationTrace, Outcome, TraceSink, install_with};
use hyperme_core::warnings::{LineSink, WarningsLayer};

struct NoLines;

impl LineSink for NoLines {
    fn write_line(&self, _line: &str) {}
}

/// One dictation that pasted, on a thread of its own.
fn dictate() {
    std::thread::spawn(|| {
        let mut trace = DictationTrace::dictation();
        trace.released();
        trace.transcript(None);
        trace.ready(false);
        trace.inserted();
        trace.end(Outcome::Pasted);
    })
    .join()
    .unwrap();
}

#[test]
fn issue1279_the_apps_subscriber_hears_spans_reached_before_it_was_installed() {
    dictate();
    let traces = FakeTraces::default();
    let sinks: Vec<Arc<dyn TraceSink>> = vec![Arc::new(traces.clone())];
    let warnings = WarningsLayer::new(Arc::new(NoLines), None);
    assert!(install_with(sinks, warnings, Vec::new()));
    dictate();
    let all = traces.all();
    assert_eq!(all.len(), 1);
    let names: Vec<_> = all[0].spans.iter().map(|s| s.name).collect();
    assert_eq!(
        names,
        ["dictation", "mic_start", "capture", "speech", "insert"]
    );
}
