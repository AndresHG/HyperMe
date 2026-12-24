//! AC-3 (the app's own pipeline) and AC-7 (offline), issue 99. Fake providers stand in for
//! Speechmatics and the cleanup host; the state machine is the app's.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::dictation::Settings;
use hyperme_core::dictionary::Dictionary;
use hyperme_core::traits::{
    CleanupProvider, Error, ErrorKind, LiveSession, SpeechProvider, Transcript,
};
use hyperme_quality::replay::{replay, replay_raw};
use hyperme_quality::set::{Lang, Sample};
use tokio::time::{Instant, sleep};

/// Each sample's first audio value picks its transcript; `None` fails the speech.
struct FakeSpeech {
    transcripts: Vec<Option<&'static str>>,
    /// Audio samples received by each session.
    received: Arc<Mutex<Vec<usize>>>,
}

struct FakeSession {
    transcripts: Vec<Option<&'static str>>,
    first: Option<i16>,
    count: usize,
    received: Arc<Mutex<Vec<usize>>>,
}

impl SpeechProvider for FakeSpeech {
    type Session = FakeSession;

    async fn open(&self) -> Result<FakeSession, Error> {
        sleep(Duration::from_millis(50)).await;
        Ok(FakeSession {
            transcripts: self.transcripts.clone(),
            first: None,
            count: 0,
            received: self.received.clone(),
        })
    }
}

impl LiveSession for FakeSession {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        self.first = self.first.or(pcm.first().copied());
        self.count += pcm.len();
        Ok(())
    }

    async fn finish(self) -> Result<Transcript, Error> {
        sleep(Duration::from_millis(100)).await;
        self.received.lock().unwrap().push(self.count);
        let index = self.first.unwrap_or_default() as usize;
        match self.transcripts[index] {
            Some(text) => Ok(Transcript {
                text: text.to_owned(),
                language: None,
                via: None,
            }),
            None => Err(Error {
                kind: ErrorKind::Network,
                message: "connection dropped".to_owned(),
            }),
        }
    }
}

/// Capitalises and adds a full stop after 200 ms; a raw text with "slow" takes 2 s.
struct FakeCleanup;

impl CleanupProvider for FakeCleanup {
    async fn warm(&self) -> Result<(), Error> {
        Ok(())
    }

    async fn clean(
        &self,
        raw: &str,
        app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        let delay = if raw.contains("slow") { 2000 } else { 200 };
        sleep(Duration::from_millis(delay)).await;
        if let Some(app) = app {
            on_text(&format!("[{app}] "));
        }
        let cleaned = raw.replace("eh ", "");
        let mut chars = cleaned.chars();
        let first: String = chars
            .next()
            .into_iter()
            .flat_map(char::to_uppercase)
            .collect();
        on_text(&first);
        on_text(&format!("{}.", chars.as_str()));
        Ok(())
    }
}

impl hyperme_core::traits::TextEditor for FakeCleanup {
    async fn edit(
        &self,
        _instruction: &str,
        _selection: &str,
        _app: Option<&str>,
        _on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        unreachable!("no edits in these tests")
    }
}

fn settings() -> Settings {
    Settings {
        min_hold: Duration::from_millis(300),
        max_length: Duration::from_secs(60),
        double_tap: Duration::from_millis(400),
        short_words: 3,
        cleanup_deadline: Duration::from_millis(1500),
        sounds: false,
        dictionary: Default::default(),
        prompt_cap: hyperme_core::dictionary::PROMPT_CAP,
    }
}

/// One second of audio whose first value picks the transcript.
fn sample(name: &str, pick: i16) -> Sample {
    let mut pcm = vec![0i16; 24_000];
    pcm[0] = pick;
    Sample {
        name: name.to_owned(),
        pcm,
    }
}

/// AC-3: the engine's own rules decide the text: cleaned, raw after the deadline, short
/// formatting, and a speech failure. The raw transcript and stage timings are recorded.
#[tokio::test(start_paused = true)]
async fn samples_run_through_the_app_state_machine() {
    let received = Arc::new(Mutex::new(Vec::new()));
    let speech = FakeSpeech {
        transcripts: vec![
            Some("eh hola equipo esto es una prueba"),
            Some("the slow one passes the deadline"),
            Some("ok"),
            None,
        ],
        received: received.clone(),
    };
    let samples = [
        sample("es-01", 0),
        sample("en-01", 1),
        sample("en-02", 2),
        sample("es-02", 3),
    ];
    let mut seen = Vec::new();
    let start = Instant::now();
    let results = replay(
        &speech,
        &FakeCleanup,
        settings(),
        &samples,
        &BTreeMap::new(),
        |r| seen.push(r.sample.clone()),
    )
    .await;
    assert_eq!(seen, ["es-01", "en-01", "en-02", "es-02"]);

    let cleaned = results[0].outcome.as_ref().unwrap();
    assert_eq!(results[0].lang, Some(Lang::Es));
    assert_eq!(
        results[0].raw.as_deref(),
        Some("eh hola equipo esto es una prueba")
    );
    assert_eq!(cleaned.text, "Hola equipo esto es una prueba.");
    assert!(!cleaned.fallback);
    // From key release, as in the app's timing log: 100 ms of speech, then 200 of cleanup.
    assert_eq!(cleaned.stt_ms, 100);
    assert_eq!(cleaned.first_ms, Some(300));
    assert_eq!(cleaned.total_ms, 300);

    let late = results[1].outcome.as_ref().unwrap();
    assert!(late.fallback);
    assert_eq!(late.text, "the slow one passes the deadline");
    assert_eq!(late.first_ms, None);
    assert_eq!(late.total_ms, 1600);

    let short = results[2].outcome.as_ref().unwrap();
    assert_eq!(short.text, "Ok.");
    assert!(!short.fallback);

    let failed = results[3].outcome.as_ref().unwrap_err();
    assert!(failed.contains("connection dropped"), "{failed}");
    assert_eq!(results[3].raw, None);

    // Every sample's audio reached the speech session, paced in real time: four seconds of
    // audio take at least four seconds.
    assert_eq!(*received.lock().unwrap(), [24_000; 4]);
    assert!(start.elapsed() >= Duration::from_secs(4));
}

/// AC-3: a sample shorter than the minimum hold is cancelled by the engine, as in the app.
#[tokio::test(start_paused = true)]
async fn a_sample_shorter_than_the_minimum_hold_is_reported() {
    let speech = FakeSpeech {
        transcripts: vec![Some("never used")],
        received: Arc::default(),
    };
    let short = Sample {
        name: "en-09".to_owned(),
        pcm: vec![0; 2_400],
    };
    let results = replay(
        &speech,
        &FakeCleanup,
        settings(),
        &[short],
        &BTreeMap::new(),
        |_| {},
    )
    .await;
    let error = results[0].outcome.as_ref().unwrap_err();
    assert!(error.contains("minimum hold"), "{error}");
}

/// Slice A, AC-1: a cleanup-only replay runs saved transcripts through the same engine, at once
/// (no audio pacing): dictionary substitution, the short rule, the cleanup and the deadline's
/// raw fallback are the app's. Only the cleanup is called.
#[tokio::test(start_paused = true)]
async fn saved_transcripts_replay_through_the_engine_without_audio() {
    let raw: BTreeMap<String, String> = [
        ("es-01", "eh hola equipo esto es zen trix"),
        ("en-01", "the slow one passes the deadline"),
        ("en-02", "ok"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let settings = Settings {
        dictionary: Dictionary::parse("Zentrix: zen trix"),
        ..settings()
    };
    // Ten seconds of audio each, which a live replay would take in real time.
    let samples = [
        Sample {
            name: "es-01".to_owned(),
            pcm: vec![0; 240_000],
        },
        Sample {
            name: "en-01".to_owned(),
            pcm: vec![0; 240_000],
        },
        Sample {
            name: "en-02".to_owned(),
            pcm: vec![0; 240_000],
        },
    ];
    let start = Instant::now();
    let results = replay_raw(
        &FakeCleanup,
        settings,
        &samples,
        &BTreeMap::new(),
        &raw,
        Duration::ZERO,
        |_| {},
    )
    .await;

    let cleaned = results[0].outcome.as_ref().unwrap();
    assert_eq!(
        results[0].raw.as_deref(),
        Some("eh hola equipo esto es zen trix")
    );
    assert_eq!(cleaned.text, "Hola equipo esto es Zentrix.");
    assert_eq!(cleaned.stt_ms, 0);
    assert_eq!(cleaned.total_ms, 200);
    let late = results[1].outcome.as_ref().unwrap();
    assert!(late.fallback);
    assert_eq!(late.text, "the slow one passes the deadline");
    assert_eq!(results[2].outcome.as_ref().unwrap().text, "Ok.");
    // 200 ms + 1500 ms of cleanup, nothing for the 30 s of audio.
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
}

/// Slice A, AC-2: `--pace-ms` waits between samples; a sample with no saved transcript is
/// reported, not sent.
#[tokio::test(start_paused = true)]
async fn a_replay_of_saved_transcripts_is_paced_and_reports_missing_ones() {
    let raw: BTreeMap<String, String> = [
        ("es-01", "hola equipo esto es una prueba"),
        ("es-03", "hola equipo esto es otra prueba"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    let samples = [sample("es-01", 0), sample("es-02", 0), sample("es-03", 0)];
    let start = Instant::now();
    let results = replay_raw(
        &FakeCleanup,
        settings(),
        &samples,
        // Formatting, AC-7: a sample's app from `apps.json` reaches the cleanup.
        &[("es-03".to_owned(), "Notes".to_owned())].into(),
        &raw,
        Duration::from_secs(3),
        |_| {},
    )
    .await;
    assert!(results[0].outcome.is_ok());
    let notes = &results[2].outcome.as_ref().unwrap().text;
    assert!(notes.starts_with("[Notes] "), "{notes}");
    assert!(!results[0].outcome.as_ref().unwrap().text.contains('['));
    let missing = results[1].outcome.as_ref().unwrap_err();
    assert!(missing.contains("no saved transcript"), "{missing}");
    // One gap between the two samples sent, plus two cleanups.
    assert!(start.elapsed() >= Duration::from_secs(3));
    assert!(start.elapsed() < Duration::from_secs(4));
}

/// Slice C: a fallback after a cleanup error says why, so a rate limit is not mistaken for a
/// slow model.
#[tokio::test(start_paused = true)]
async fn a_fallback_after_a_cleanup_error_says_why() {
    struct Limited;
    impl CleanupProvider for Limited {
        async fn warm(&self) -> Result<(), Error> {
            Ok(())
        }
        async fn clean(
            &self,
            _raw: &str,
            _app: Option<&str>,
            _on_text: &mut (dyn FnMut(&str) + Send),
        ) -> Result<(), Error> {
            Err(Error {
                kind: ErrorKind::Other,
                message: "groq: HTTP 429 Too Many Requests".to_owned(),
            })
        }
    }
    impl hyperme_core::traits::TextEditor for Limited {
        async fn edit(
            &self,
            _instruction: &str,
            _selection: &str,
            _app: Option<&str>,
            _on_text: &mut (dyn FnMut(&str) + Send),
        ) -> Result<(), Error> {
            unreachable!("no edits in these tests")
        }
    }

    let raw: BTreeMap<String, String> = [("es-01", "hola equipo esto es una prueba")]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    let results = replay_raw(
        &Limited,
        settings(),
        &[sample("es-01", 0)],
        &BTreeMap::new(),
        &raw,
        Duration::ZERO,
        |_| {},
    )
    .await;
    let pasted = results[0].outcome.as_ref().unwrap();
    assert!(pasted.fallback);
    assert!(pasted.why.as_deref().unwrap().contains("429"), "{pasted:?}");
}

/// Spec 671 step 4 (design.md 3.4): the app's engine, fed by the capture policy over the replay
/// microphone. Only what the speech session received is asserted, never a time: the engine runs
/// on tokio's paused clock, which cannot move while `start` charges the made-up device's clock.
mod mic {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use hyperme_core::dictation::{Engine, Event, Parts, Status, fixed};
    use hyperme_core::trace::{WithSubscriber, subscriber};
    use hyperme_core::traits::{
        Error, FocusInfo, Inserter, LiveSession, SpeechProvider, Transcript,
    };
    use hyperme_platform::microphone::clips::{Clip, heard, heard_for, lost_lead, repeats};
    use hyperme_platform::microphone::replay::{Device, Late, ReplayBackend, Scenario};
    use hyperme_platform::microphone::{Capture, LastUsed, MicSettings};
    use hyperme_quality::replay::{NoHistory, NoSounds};
    use hyperme_quality::set::SAMPLE_RATE;
    use tokio::sync::mpsc;
    use tokio::time::sleep;

    use super::{FakeCleanup, settings};

    const MS: Duration = Duration::from_millis(1);

    /// Keeps every sample the session is sent. Opening takes 50 ms, so audio captured before it
    /// waits in the engine's own buffer, which this test covers.
    struct KeepAudio(Arc<Mutex<Vec<i16>>>);

    struct KeepAudioSession(Arc<Mutex<Vec<i16>>>);

    impl SpeechProvider for KeepAudio {
        type Session = KeepAudioSession;

        async fn open(&self) -> Result<KeepAudioSession, Error> {
            sleep(Duration::from_millis(50)).await;
            Ok(KeepAudioSession(self.0.clone()))
        }
    }

    impl LiveSession for KeepAudioSession {
        async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
            self.0.lock().unwrap().extend_from_slice(pcm);
            Ok(())
        }

        async fn finish(self) -> Result<Transcript, Error> {
            Ok(Transcript {
                text: "one two three four".to_owned(),
                language: None,
                via: None,
            })
        }
    }

    struct Discard;

    impl Inserter for Discard {
        async fn paste(&mut self, _text: &str) -> Result<(), Error> {
            Ok(())
        }

        async fn copy(&mut self, _text: &str) -> Result<(), Error> {
            Ok(())
        }
    }

    struct NoFocus;

    impl FocusInfo for NoFocus {
        fn frontmost_app(&self) -> Option<String> {
            None
        }
        fn secure_input(&self) -> bool {
            false
        }
    }

    /// One dictation of the scenario's clip, with the stream prepared at launch as in the app:
    /// key-down, the air until key-up with both clocks moved together, key-up, then the engine's
    /// statuses until it is idle. Returns what the speech session received.
    async fn session_hears(scenario: Scenario) -> Vec<i16> {
        let air = scenario.air.clone();
        let backend = ReplayBackend::new(scenario);
        let (events, events_rx) = mpsc::channel(1024);
        let mic = Capture::with_backend(
            backend.clone(),
            events.clone(),
            SAMPLE_RATE,
            MicSettings::default(),
            LastUsed::default(),
        );
        assert!(mic.prepare(true));
        backend.advance(Duration::from_secs(1));
        let received = Arc::new(Mutex::new(Vec::new()));
        let parts = Parts {
            mic,
            providers: fixed(KeepAudio(received.clone()), FakeCleanup),
            inserter: Discard,
            focus: NoFocus,
            history: NoHistory,
            sounds: NoSounds,
        };
        let (status, mut statuses) = mpsc::unbounded_channel();
        let engine = Engine::new(parts, settings(), status);
        let drive = async {
            backend.key_down();
            events.send(Event::KeyDown).await.unwrap();
            while statuses.recv().await.unwrap() != Status::Recording {}
            let key_up = Duration::from_millis(u64::from(air.key_up_ms));
            while backend.since_key_down() < key_up {
                // Tokio's clock first, so the engine has run up to this moment before the device
                // delivers the next buffer.
                tokio::time::advance(MS).await;
                backend.advance(MS);
            }
            events.send(Event::KeyUp).await.unwrap();
            let mut done = false;
            loop {
                match statuses.recv().await.unwrap() {
                    Status::Done { .. } => done = true,
                    Status::Idle if done => break,
                    Status::Failed { message, .. } => panic!("{message}"),
                    _ => {}
                }
            }
        };
        // The microphone holds a sender of the engine's channel, so the engine never sees it
        // close: the dictation's end ends the run.
        // It listens to its own spans, or it could switch them off for the replays that run beside
        // it in this binary (#1279).
        let run = engine
            .run(events_rx)
            .with_subscriber(subscriber(Vec::new()));
        tokio::select! {
            () = run => panic!("the engine stopped"),
            () = drive => {}
        }
        received.lock().unwrap().clone()
    }

    /// The same dictation at policy level, with no engine: every frame the microphone sends,
    /// read straight from its channel (as `replay::Rig::dictate` in the platform crate).
    fn policy_delivers(scenario: Scenario) -> Vec<i16> {
        use hyperme_core::traits::Microphone;
        let air = scenario.air.clone();
        let backend = ReplayBackend::new(scenario);
        let (events, mut frames) = mpsc::channel(1024);
        let mut mic = Capture::with_backend(
            backend.clone(),
            events,
            SAMPLE_RATE,
            MicSettings::default(),
            LastUsed::default(),
        );
        assert!(mic.prepare(true));
        backend.advance(Duration::from_secs(1));
        backend.key_down();
        mic.start().unwrap();
        let mut pcm = Vec::new();
        let key_up = Duration::from_millis(u64::from(air.key_up_ms));
        while backend.since_key_down() < key_up {
            backend.advance(MS);
            while let Ok(Event::Audio(frame)) = frames.try_recv() {
                pcm.extend(frame);
            }
        }
        mic.stop();
        while let Ok(Event::Audio(frame)) = frames.try_recv() {
            pcm.extend(frame);
        }
        pcm
    }

    fn ms(d: Duration) -> u64 {
        d.as_millis() as u64
    }

    /// Spec 671 step 4 with #645's fix: the measured headset is the default and the Mac's own
    /// microphone is listed. The speech session gets exactly what the policy delivers on its own,
    /// sample for sample, the audio that came before the session opened included: the four words
    /// of `name-at-once`, word 1 for all but the part spoken before the first sound (as at policy
    /// level, `replay::late_start_first_words`), and no air twice or out of order.
    #[tokio::test(start_paused = true)]
    async fn mic_engine_hears_what_the_policy_delivers() {
        let mut scenario = Scenario::new(
            Clip::name_at_once(),
            vec![Device::built_in(), Device::measured_headset()],
        );
        scenario.default = 1;
        let air = scenario.air.clone();
        let pcm = session_hears(scenario.clone()).await;
        assert!(
            pcm == policy_delivers(scenario),
            "the engine changed the audio"
        );
        let words: Vec<usize> = heard(&pcm, SAMPLE_RATE).iter().map(|h| h.word).collect();
        assert_eq!(words, vec![1, 2, 3, 4]);
        let lead = lost_lead(&pcm, SAMPLE_RATE, &air).expect("placed on the air");
        // The prepared built-in microphone's own start and at most one buffer (AC-2).
        assert!(ms(lead) <= 55, "first sound at {lead:?}");
        let word = air.word(1).unwrap();
        let heard = ms(heard_for(&pcm, SAMPLE_RATE, 1));
        let cut = ms(lead).saturating_sub(u64::from(word.start_ms));
        assert!(
            heard + 20 >= u64::from(word.length_ms) - cut,
            "word 1: {heard} of {} ms",
            word.length_ms
        );
        assert_eq!(repeats(&pcm, SAMPLE_RATE, &air), Duration::ZERO);
    }

    /// Spec 671 step 4, AC-1's pin as #645 kept it: with only a headset whose start is 300 ms
    /// late, in each shape, word 1 of `name-at-once` never reaches the speech session, and the
    /// later words do.
    #[tokio::test(start_paused = true)]
    async fn mic_engine_keeps_a_lone_headsets_late_start() {
        for shape in Late::ALL {
            let late = Device::bluetooth(shape, Duration::from_millis(300));
            let scenario = Scenario::new(Clip::name_at_once(), vec![late]);
            let air = scenario.air.clone();
            let pcm = session_hears(scenario.clone()).await;
            assert!(
                pcm == policy_delivers(scenario),
                "{shape:?}: the engine changed the audio"
            );
            assert_eq!(heard_for(&pcm, SAMPLE_RATE, 1), Duration::ZERO, "{shape:?}");
            for word in 2..=4 {
                let expected = u64::from(air.word(word).unwrap().length_ms);
                let got = ms(heard_for(&pcm, SAMPLE_RATE, word));
                assert!(
                    got.abs_diff(expected) <= 10,
                    "{shape:?}: word {word} {got} ms"
                );
            }
            assert_eq!(
                repeats(&pcm, SAMPLE_RATE, &air),
                Duration::ZERO,
                "{shape:?}"
            );
        }
    }
}
