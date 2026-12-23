//! Issue #1279: a replay keeps its timings when a thread nobody listens to reaches the engine's
//! spans first.
//!
//! Its own test binary: `tracing` decides once per process whether a span is wanted, when any
//! thread first reaches it, and this test chooses that thread.

use std::collections::BTreeMap;
use std::time::Duration;

use hyperme_core::dictation::Settings;
use hyperme_core::trace::DictationTrace;
use hyperme_core::traits::{CleanupProvider, Error, LiveSession, SpeechProvider, Transcript};
use hyperme_quality::replay::replay;
use hyperme_quality::set::Sample;

/// Hears "ok". While it opens, another thread that listens to no trace reaches the engine's
/// `insert` span before the replay does.
struct Overtaken;

struct Heard;

impl SpeechProvider for Overtaken {
    type Session = Heard;

    async fn open(&self) -> Result<Heard, Error> {
        std::thread::spawn(|| DictationTrace::dictation().ready(false))
            .join()
            .unwrap();
        Ok(Heard)
    }
}

impl LiveSession for Heard {
    async fn send_audio(&mut self, _pcm: &[i16]) -> Result<(), Error> {
        Ok(())
    }

    async fn finish(self) -> Result<Transcript, Error> {
        Ok(Transcript {
            text: "ok".to_owned(),
            language: None,
            via: None,
        })
    }
}

/// "ok" is a short dictation, which is not cleaned.
struct NoCleanup;

impl CleanupProvider for NoCleanup {
    async fn warm(&self) -> Result<(), Error> {
        Ok(())
    }

    async fn clean(
        &self,
        _raw: &str,
        _app: Option<&str>,
        _on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        unreachable!("a short dictation is not cleaned")
    }
}

impl hyperme_core::traits::TextEditor for NoCleanup {
    async fn edit(
        &self,
        _instruction: &str,
        _selection: &str,
        _app: Option<&str>,
        _on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        unreachable!("no edits in a replay")
    }
}

#[tokio::test(start_paused = true)]
async fn issue1279_a_replay_keeps_its_timings_when_another_thread_reaches_a_span_first() {
    let settings = Settings {
        min_hold: Duration::from_millis(300),
        max_length: Duration::from_secs(60),
        double_tap: Duration::from_millis(400),
        short_words: 3,
        cleanup_deadline: Duration::from_millis(1500),
        sounds: false,
        dictionary: Default::default(),
        prompt_cap: hyperme_core::dictionary::PROMPT_CAP,
    };
    let sample = Sample {
        name: "en-01".to_owned(),
        pcm: vec![0; 24_000],
    };
    let results = replay(
        &Overtaken,
        &NoCleanup,
        settings,
        &[sample],
        &BTreeMap::new(),
        |_| {},
    )
    .await;
    assert_eq!(results[0].outcome.as_ref().unwrap().text, "Ok.");
}
