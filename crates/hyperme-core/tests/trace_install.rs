//! Issue #1279: installing the app's one subscriber switches the dictation's spans on for every
//! thread, even when an earlier dictation had switched them off for the whole process.
//!
//! Its own test binary: a subscriber is installed for the whole process, once.

mod common;

use std::sync::Arc;

use common::FakeTraces;
use hyperme_core::trace::{DictationTrace, Outcome, TraceSink, install_with, subscriber};
use hyperme_core::warnings::{LineSink, WarningsLayer};

struct NoLines;

impl LineSink for NoLines {
    fn write_line(&self, _line: &str) {}
}

/// One dictation that pasted.
fn dictate() {
    let mut trace = DictationTrace::dictation();
    trace.released();
    trace.transcript(None);
    trace.ready(false);
    trace.inserted();
    trace.end(Outcome::Pasted);
}

fn on_another_thread(run: fn()) {
    std::thread::spawn(run).join().unwrap();
}

#[test]
fn issue1279_the_apps_subscriber_hears_spans_that_were_switched_off_before_it() {
    // A subscriber exists, but not on the thread that reaches the spans first: they are off for
    // everyone, that subscriber included.
    let unheard = FakeTraces::default();
    let earlier = subscriber(vec![Arc::new(unheard.clone())]);
    on_another_thread(dictate);
    tracing::dispatcher::with_default(&earlier, dictate);
    assert_eq!(unheard.all().len(), 0);
    drop(earlier);

    let traces = FakeTraces::default();
    let sinks: Vec<Arc<dyn TraceSink>> = vec![Arc::new(traces.clone())];
    let warnings = WarningsLayer::new(Arc::new(NoLines), None);
    assert!(install_with(sinks, warnings, Vec::new()));
    on_another_thread(dictate);
    let all = traces.all();
    assert_eq!(all.len(), 1);
    let names: Vec<_> = all[0].spans.iter().map(|s| s.name).collect();
    assert_eq!(
        names,
        ["dictation", "mic_start", "capture", "speech", "insert"]
    );
}
