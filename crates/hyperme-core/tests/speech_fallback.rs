//! Provider settings, slice 10: the speech fallback (`specs/96-provider-settings/spec.md`,
//! R-25 to R-28). Tests cite AC-11, AC-12 and AC-13.

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use hyperme_core::config::{self, Config, DEFAULT_CONFIG, Role};
use hyperme_core::dictation::{Event, Status};
use hyperme_core::fallback::{Fallback, FallbackStreak};
use hyperme_core::traits::{Error, ErrorKind, LiveSession, SpeechProvider, Transcript, Via};

fn via() -> Via {
    Via {
        provider: "openai-speech".into(),
        model: "gpt-live-transcribe".into(),
        name: "OpenAI".into(),
    }
}

/// A speech provider that records every sample it receives, and can refuse to open or drop
/// after some frames.
#[derive(Clone, Default)]
struct Rec {
    name: &'static str,
    refuse: bool,
    drop_after: Option<usize>,
    /// The second send takes this long (#1481).
    second_takes: std::time::Duration,
    finish_takes: std::time::Duration,
    /// Every send takes this long (#1481).
    each_takes: std::time::Duration,
    got: Arc<Mutex<Vec<i16>>>,
    opened: Arc<Mutex<usize>>,
    terms: Arc<Mutex<Vec<String>>>,
}

struct RecSession {
    rec: Rec,
    frames: usize,
}

impl SpeechProvider for Rec {
    type Session = RecSession;
    fn set_terms(&self, terms: &[String]) {
        *self.terms.lock().unwrap() = terms.to_vec();
    }
    async fn open(&self) -> Result<RecSession, Error> {
        *self.opened.lock().unwrap() += 1;
        if self.refuse {
            return Err(err(ErrorKind::Network, &format!("{}: refused", self.name)));
        }
        Ok(RecSession {
            rec: self.clone(),
            frames: 0,
        })
    }
}

impl LiveSession for RecSession {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        if self.rec.drop_after.is_some_and(|n| self.frames >= n) {
            return Err(err(ErrorKind::Network, "the connection dropped"));
        }
        if self.frames == 1 {
            tokio::time::sleep(self.rec.second_takes).await;
        }
        tokio::time::sleep(self.rec.each_takes).await;
        self.frames += 1;
        self.rec.got.lock().unwrap().extend_from_slice(pcm);
        Ok(())
    }
    async fn finish(self) -> Result<Transcript, Error> {
        tokio::time::sleep(self.rec.finish_takes).await;
        if self.rec.drop_after.is_some_and(|n| self.frames >= n) {
            return Err(err(ErrorKind::Network, "the connection dropped"));
        }
        Ok(Transcript {
            text: format!("from {}", self.rec.name),
            language: None,
            via: None,
        })
    }
}

fn frames() -> Vec<Vec<i16>> {
    (0..5).map(|i| vec![i as i16; 480]).collect()
}

/// AC-11 (R-25): the main provider refuses; the fallback opens and gets every frame.
#[tokio::test]
async fn ac11_a_refused_main_session_opens_the_fallback_with_every_frame() {
    let main = Rec {
        name: "main",
        refuse: true,
        ..Rec::default()
    };
    let spare = Rec {
        name: "spare",
        ..Rec::default()
    };
    let both = Fallback::new(Arc::new(main), Some((Arc::new(spare.clone()), via())));
    let mut session = both.open().await.unwrap();
    for f in frames() {
        session.send_audio(&f).await.unwrap();
    }
    let transcript = session.finish().await.unwrap();
    assert_eq!(transcript.text, "from spare");
    assert_eq!(transcript.via, Some(via()));
    assert_eq!(spare.got.lock().unwrap().len(), 5 * 480);
}

/// AC-12 (R-26): the main session drops mid-dictation; on release the saved audio, from the
/// first frame, goes to the fallback and its text comes back.
#[tokio::test]
async fn ac12_a_drop_mid_dictation_sends_the_saved_audio_on_release() {
    let main = Rec {
        name: "main",
        drop_after: Some(2),
        ..Rec::default()
    };
    let spare = Rec {
        name: "spare",
        ..Rec::default()
    };
    let both = Fallback::new(Arc::new(main), Some((Arc::new(spare.clone()), via())));
    let mut session = both.open().await.unwrap();
    for f in frames() {
        session.send_audio(&f).await.unwrap();
    }
    assert_eq!(
        *spare.opened.lock().unwrap(),
        0,
        "the fallback waits for the release"
    );
    let transcript = session.finish().await.unwrap();
    assert_eq!(transcript.text, "from spare");
    assert_eq!(transcript.via, Some(via()));
    let expected: Vec<i16> = frames().concat();
    assert_eq!(*spare.got.lock().unwrap(), expected);
}

/// #1481 AC-2, AC-3: a send that moves nothing for ten seconds is a dropped connection: no later
/// frame waits, and at the release the fallback answers with every frame or, with none, the
/// dictation fails. One that takes nine seconds is only slow, and the main provider answers.
#[tokio::test(start_paused = true)]
async fn a_stalled_send_is_a_drop_and_a_slow_one_is_not() {
    for (takes, answers) in [(ms(9_000), "from main"), (ms(3_600_000), "from spare")] {
        let main = Rec {
            name: "main",
            second_takes: takes,
            ..Rec::default()
        };
        let spare = Rec {
            name: "spare",
            ..Rec::default()
        };
        let both = Fallback::new(
            Arc::new(main.clone()),
            Some((Arc::new(spare.clone()), via())),
        );
        let alone = Fallback::alone(Arc::new(main.clone()));
        let began = tokio::time::Instant::now();
        let mut session = both.open().await.unwrap();
        for f in frames() {
            session.send_audio(&f).await.unwrap();
        }
        assert!(began.elapsed() <= ms(10_100), "{:?}", began.elapsed());
        assert_eq!(session.finish().await.unwrap().text, answers);
        let got = if answers == "from main" {
            &main.got
        } else {
            &spare.got
        };
        assert_eq!(*got.lock().unwrap(), frames().concat());

        // With no fallback nothing fails while the user still talks, only at the release.
        let mut session = alone.open().await.unwrap();
        for f in frames() {
            session.send_audio(&f).await.unwrap();
        }
        match session.finish().await {
            Ok(transcript) => assert_eq!(
                (transcript.text.as_str(), answers),
                ("from main", "from main")
            ),
            Err(error) => {
                assert_eq!((error.kind, answers), (ErrorKind::Network, "from spare"));
                assert!(error.message.contains("the connection dropped"));
            }
        }
    }
}

/// #1481 AC-2: resending to the fallback ends by itself too, after 45 s and twice the audio's
/// length; a network at half the speed the audio needs still gets through.
#[tokio::test(start_paused = true)]
async fn a_resend_that_only_trickles_ends_by_itself() {
    // 10 s of audio, 100 pieces: 20 s at half speed, and 100 s where the limit is 65 s.
    for (each, answers, took) in [(ms(200), true, 20_000), (ms(1000), false, 65_000)] {
        let main = Rec {
            name: "main",
            drop_after: Some(0),
            ..Rec::default()
        };
        let spare = Rec {
            name: "spare",
            each_takes: each,
            ..Rec::default()
        };
        let both = Fallback::new(Arc::new(main), Some((Arc::new(spare.clone()), via())));
        let mut session = both.open().await.unwrap();
        session.send_audio(&vec![1; 10 * 24_000]).await.unwrap();
        let began = tokio::time::Instant::now();
        let ended = session.finish().await;
        assert_eq!(ended.is_ok(), answers, "{ended:?}");
        assert!(began.elapsed() >= ms(took) && began.elapsed() < ms(took + 500));
    }
}

/// #1481 AC-2: a closing message that is stuck ends too, 45 s and the audio's length later.
#[tokio::test(start_paused = true)]
async fn a_finish_that_never_returns_is_a_drop() {
    let main = Rec {
        name: "main",
        finish_takes: ms(3_600_000),
        ..Rec::default()
    };
    let spare = Rec {
        name: "spare",
        ..Rec::default()
    };
    for (fallback, answers) in [(Some((Arc::new(spare), via())), true), (None, false)] {
        let mut session = Fallback::new(Arc::new(main.clone()), fallback)
            .open()
            .await
            .unwrap();
        session.send_audio(&vec![1; 10 * 24_000]).await.unwrap();
        let began = tokio::time::Instant::now();
        assert_eq!(session.finish().await.is_ok(), answers);
        assert!(began.elapsed() >= ms(55_000) && began.elapsed() < ms(55_100));
    }
}

/// Both failing gives the main provider's error, as today (Phase 1 R-19); with no fallback, a
/// drop fails at once and nothing is kept in memory.
#[tokio::test]
async fn both_failing_shows_the_main_error_and_no_fallback_fails_at_once() {
    let main = Rec {
        name: "main",
        refuse: true,
        ..Rec::default()
    };
    let spare = Rec {
        name: "spare",
        refuse: true,
        ..Rec::default()
    };
    let both = Fallback::new(Arc::new(main.clone()), Some((Arc::new(spare), via())));
    let error = both.open().await.unwrap_err();
    assert!(error.message.starts_with("main:"), "{}", error.message);

    let dropping = Rec {
        name: "main",
        drop_after: Some(1),
        ..Rec::default()
    };
    let alone = Fallback::alone(Arc::new(dropping));
    let mut session = alone.open().await.unwrap();
    session.send_audio(&[1; 480]).await.unwrap();
    assert!(session.send_audio(&[2; 480]).await.is_err());
    assert!(format!("{session:?}").contains("saved: 0"));
}

/// AC-11 (R-27): the pill says "via" the fallback, and the timing line names it.
#[tokio::test(start_paused = true)]
async fn ac11_the_pill_and_timing_line_name_the_speech_fallback() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "hi there");
    speech.via = Some(via());
    let timing = FakeTiming::default();
    let cleanup = FakeCleanup::new(&log, "unused");
    let mut h = Harness::start_timed(&log, speech, cleanup, settings(), timing.clone(), true);
    h.send(Event::KeyDown).await;
    h.frames(0, 5).await;
    tokio::time::sleep(ms(600)).await;
    h.send(Event::KeyUp).await;
    h.until(&Status::Done {
        raw: false,
        via: Some("OpenAI".into()),
    })
    .await;
    h.settle().await;
    let line = timing.lines.lock().unwrap()[0].clone();
    assert_eq!(
        line.speech_via,
        Some(("openai-speech".to_owned(), "gpt-live-transcribe".to_owned()))
    );
}

/// AC-13 (R-28): three fallbacks in a row bring one notice for that role; a dictation on the
/// main provider starts the count again.
#[tokio::test(start_paused = true)]
async fn ac13_three_fallbacks_in_a_row_bring_one_notice() {
    let log = Log::new();
    let mut speech = FakeSpeech::new(&log, "hi there");
    speech.via = Some(via());
    let cleanup = FakeCleanup::new(&log, "unused");
    let mut h = Harness::start(&log, speech.clone(), cleanup, settings());
    let dictate = async |h: &mut Harness| {
        h.send(Event::KeyDown).await;
        h.frames(0, 3).await;
        tokio::time::sleep(ms(400)).await;
        h.send(Event::KeyUp).await;
        h.until(&Status::Idle).await;
    };
    for _ in 0..4 {
        dictate(&mut h).await;
    }
    h.switch
        .send(Arc::new(hyperme_core::dictation::Providers {
            speech: FakeSpeech::new(&log, "hi there"),
            cleanup: FakeCleanup::new(&log, "unused"),
        }))
        .unwrap();
    dictate(&mut h).await;
    h.settle().await;

    let mut streak = FallbackStreak::default();
    let notices: Vec<Vec<Role>> = h.traces.all().iter().map(|t| streak.observe(t)).collect();
    assert_eq!(notices.len(), 5);
    assert_eq!(notices[2], [Role::Speech], "{notices:?}");
    let total: usize = notices.iter().map(Vec::len).sum();
    assert_eq!(total, 1, "one notice, not one per dictation: {notices:?}");
}

/// R-3: a speech fallback in the config takes its endpoint from the catalogue.
#[test]
fn a_speech_fallback_in_the_config() {
    let text = config::set_fallback(
        DEFAULT_CONFIG,
        Role::Speech,
        Some(("openai-speech", "gpt-live-transcribe")),
    )
    .unwrap();
    let config = Config::parse(&text, std::path::Path::new("config.toml")).unwrap();
    let fallback = config.speech_fallback().unwrap();
    assert_eq!(fallback.provider, "openai-speech");
    assert!(fallback.endpoint.starts_with("wss://api.openai.com/"));
    assert!(
        config::set_fallback(DEFAULT_CONFIG, Role::Speech, Some(("groq", "x"))).is_err(),
        "a cleanup provider cannot be a speech fallback"
    );
}

/// #1043 AC-7: the dictionary's terms reach the main provider and its fallback alike, so a
/// fallback session that opens instead gets them too.
#[test]
fn the_terms_reach_the_main_provider_and_its_fallback() {
    let main = Rec::default();
    let spare = Rec::default();
    let both = Fallback::new(
        Arc::new(main.clone()),
        Some((Arc::new(spare.clone()), via())),
    );
    both.set_terms(&["Hyper".to_owned(), "Zentrix".to_owned()]);
    assert_eq!(*main.terms.lock().unwrap(), ["Hyper", "Zentrix"]);
    assert_eq!(*spare.terms.lock().unwrap(), ["Hyper", "Zentrix"]);
}
