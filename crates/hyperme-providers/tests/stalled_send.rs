//! Issue #1481: a speech server that stops reading in the middle of a dictation and keeps the
//! connection open. The real clients against a loopback server, so the send that waits is a real
//! one: the system's buffers fill, and then nothing moves.

mod common;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{Got, Reply, serve, serve_greeting, started_then};
use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::dictation::{Engine, Event, Parts, Settings, Status, fixed};
use hyperme_core::fallback::Fallback;
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::traits::{
    CleanupProvider, DictationId, Error, ErrorKind, FocusInfo, History, Inserter, LiveSession,
    Microphone, Sound, Sounds, SpeechProvider,
};
use hyperme_providers::any::{self, Speech};
use serde_json::json;
use tokio::sync::{Notify, mpsc};
use tokio::time::{Instant, timeout};

/// One second of audio.
const SECOND: usize = 24_000;
/// More seconds of audio than the buffers of both ends hold (14 MB; Linux grows them to 10 MB).
const SECONDS: usize = 300;

/// The audio of second `i` of a dictation. Each 100 ms piece, as the client sends them, has a value
/// of its own, so a piece lost, repeated or out of place shows.
fn second(i: usize) -> Vec<i16> {
    (0..10)
        .flat_map(|piece| vec![(i * 10 + piece + 1) as i16; SECOND / 10])
        .collect()
}

/// The first `count` seconds of a dictation.
fn seconds(count: usize) -> Vec<i16> {
    (0..count).flat_map(second).collect()
}

/// The speech the app builds for `provider`, at `endpoint`, with no fallback.
fn speech(provider: &str, model: &str, endpoint: &str) -> Speech {
    let text = DEFAULT_CONFIG
        .replacen(
            "provider = \"speechmatics\"",
            &format!("provider = \"{provider}\""),
            1,
        )
        .replacen(
            "model = \"melia-1\"",
            &format!("model = \"{model}\"\nendpoint = \"{endpoint}\""),
            1,
        );
    let config = Config::parse(&text, Path::new("config.toml")).unwrap();
    let keys = MemorySecretStore::default();
    for name in [provider, "openai", "groq"] {
        keys.set(name, "not-a-real-key-for-tests").unwrap();
    }
    Fallback::alone(Arc::new(any::speech(&config, &keys).unwrap()))
}

/// A Speechmatics server that reads up to the first audio, says so and then reads nothing.
async fn stalled_speechmatics() -> (Speech, mpsc::UnboundedReceiver<()>) {
    let (first, heard) = mpsc::unbounded_channel();
    let (base, _server) = serve(
        None,
        started_then(move |got| match got {
            Got::Binary(_) => {
                let _ = first.send(());
                vec![Reply::Stall]
            }
            _ => vec![],
        }),
    )
    .await;
    (speech("speechmatics", "melia-1", &base), heard)
}

/// As [`stalled_speechmatics`], but it reads on once `back` is told, and answers the end of the
/// audio with two words. Also every sample it was sent, in order.
async fn recovering_speechmatics(
    back: Arc<Notify>,
) -> (Speech, mpsc::UnboundedReceiver<()>, Arc<Mutex<Vec<i16>>>) {
    let (first, heard) = mpsc::unbounded_channel();
    let samples = Arc::new(Mutex::new(Vec::new()));
    let got_samples = Arc::clone(&samples);
    let mut stalled = false;
    let (base, _server) = serve(
        None,
        started_then(move |got| match got {
            Got::Binary(bytes) => {
                let pcm = bytes.as_chunks::<2>().0;
                let pcm = pcm.iter().map(|b| i16::from_le_bytes(*b));
                got_samples.lock().unwrap().extend(pcm);
                if std::mem::replace(&mut stalled, true) {
                    return vec![];
                }
                let _ = first.send(());
                vec![Reply::StallUntil(Arc::clone(&back))]
            }
            got if got.is("EndOfStream") => {
                let word =
                    |w: &str| json!({"type": "word", "alternatives": [{"content": w, "language": "en"}]});
                vec![Reply::Json(
                    json!({"message": "AddTranscript", "results": [word("Still"), word("here")]}),
                )]
            }
            _ => vec![],
        }),
    )
    .await;
    let speech = speech("speechmatics", "melia-1", &base);
    (speech, heard, samples)
}

/// What happened, and when, on the real clock.
type Log = Arc<Mutex<Vec<(Instant, String)>>>;

struct Mic(Log);
impl Microphone for Mic {
    fn start(&mut self) -> Result<(), Error> {
        Ok(())
    }
    fn stop(&mut self) {
        self.0
            .lock()
            .unwrap()
            .push((Instant::now(), "mic stop".to_owned()));
    }
}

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
        unreachable!("no transcript here is long enough to clean")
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
        unreachable!("no edits in these tests")
    }
}

struct Pasted(Arc<Mutex<Vec<String>>>);
impl Inserter for Pasted {
    async fn paste(&mut self, text: &str) -> Result<(), Error> {
        self.0.lock().unwrap().push(text.to_owned());
        Ok(())
    }
    async fn copy(&mut self, _text: &str) -> Result<(), Error> {
        unreachable!("nothing is copied in these tests")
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

struct Silent;
impl Sounds for Silent {
    fn play(&self, _sound: Sound) {}
}

/// One dictation's audio.
struct Kept(Arc<Mutex<Vec<i16>>>);
impl History for Kept {
    fn begin(&mut self, _app: Option<&str>) -> Result<DictationId, Error> {
        Ok(1)
    }
    fn append(&mut self, _id: DictationId, pcm: &[i16]) -> Result<(), Error> {
        self.0.lock().unwrap().extend_from_slice(pcm);
        Ok(())
    }
    fn done(
        &mut self,
        _id: DictationId,
        _text: &str,
        _transcript: &str,
        _language: Option<&str>,
    ) -> Result<(), Error> {
        Ok(())
    }
    fn failed(&mut self, _id: DictationId, _message: &str) -> Result<(), Error> {
        Ok(())
    }
    fn discard(&mut self, _id: DictationId) -> Result<(), Error> {
        self.0.lock().unwrap().clear();
        Ok(())
    }
    fn audio(&self, _id: DictationId) -> Result<Vec<i16>, Error> {
        Ok(Vec::new())
    }
    fn app(&self, _id: DictationId) -> Result<Option<String>, Error> {
        Ok(None)
    }
    fn replace_text(
        &mut self,
        _id: DictationId,
        _text: &str,
        _language: Option<&str>,
    ) -> Result<(), Error> {
        Ok(())
    }
}

struct Dictation {
    events: mpsc::Sender<Event>,
    status: mpsc::UnboundedReceiver<Status>,
    log: Log,
    kept: Arc<Mutex<Vec<i16>>>,
    pasted: Arc<Mutex<Vec<String>>>,
}

impl Dictation {
    /// A dictation of at most `max_length` whose server has taken the first second and stalled.
    async fn begin(max_length: Duration) -> Self {
        let (speech, heard) = stalled_speechmatics().await;
        Self::begin_with(speech, heard, max_length).await
    }

    /// The same with this server, which tells `heard` of the first audio it takes.
    async fn begin_with(
        speech: Speech,
        mut heard: mpsc::UnboundedReceiver<()>,
        max_length: Duration,
    ) -> Self {
        let (events, events_rx) = mpsc::channel(64);
        let (status_tx, status) = mpsc::unbounded_channel();
        let mut settings = Settings::from_config(&Config::default());
        settings.min_hold = Duration::ZERO;
        settings.max_length = max_length;
        // No cleanup: these tests are about the speech.
        settings.short_words = usize::MAX;
        let (log, kept, pasted) = (Log::default(), Arc::default(), Arc::default());
        let parts = Parts {
            mic: Mic(Arc::clone(&log)),
            providers: fixed(speech, NoCleanup),
            inserter: Pasted(Arc::clone(&pasted)),
            focus: NoFocus,
            history: Kept(Arc::clone(&kept)),
            sounds: Silent,
        };
        tokio::spawn(Engine::new(parts, settings, status_tx).run(events_rx));
        events.send(Event::KeyDown).await.unwrap();
        // Until the session is open the audio waits in memory, and nothing can stall.
        events.send(Event::Audio(second(0))).await.unwrap();
        timeout(Duration::from_secs(10), heard.recv())
            .await
            .expect("the server heard nothing");
        Dictation {
            events,
            status,
            log,
            kept,
            pasted,
        }
    }

    /// Sends more audio than the buffers hold: the engine must go on taking it.
    async fn fill(&self) {
        let all = async {
            for i in 1..=SECONDS {
                self.events.send(Event::Audio(second(i))).await.unwrap();
            }
        };
        timeout(Duration::from_secs(10), all)
            .await
            .expect("the recording loop waits for the stalled send");
    }

    async fn until(&mut self, within: Duration, want: impl Fn(&Status) -> bool) -> Status {
        let found = async {
            loop {
                let status = self.status.recv().await.expect("the engine stopped");
                if want(&status) {
                    return status;
                }
            }
        };
        timeout(within, found).await.expect("the status never came")
    }

    fn mic_stopped(&self) -> Instant {
        let log = self.log.lock().unwrap();
        log.first().expect("the microphone is still open").0
    }
}

const AT_ONCE: Duration = Duration::from_millis(1000);
/// The app's own limit on all that is sent after a release: 75 s (`SENDING` in the core's
/// `dictation.rs`) and the length recorded, here 21 s at most. The stall ends well before it,
/// ten seconds after the last audio went through. When that was is the system's choice: a Mac
/// takes a last 14 KB some 5 s into a stall, so the end comes 15 s after it began, and on Linux
/// 10 s. Which of the two limits ended it is told by the message ([`STALL`]), and the ten seconds
/// themselves are tested on a fake clock (the core's `speech_fallback.rs`). A provider's session
/// alone, without the engine, has only the ten seconds; there this is just a cap.
const LONGEST_WAIT: Duration = Duration::from_secs(75 + 1);
/// What a stall says; at the longest wait it is "too slow for the audio".
const STALL: &str = "the connection dropped: nothing more went through";

/// AC-1, AC-2: a release stops the microphone at once; the dictation then ends as on any dropped
/// connection, with Retry and all of its audio kept, the blocks that waited included.
#[tokio::test]
async fn a_release_ends_a_stalled_dictation_with_its_audio_kept() {
    let mut d = Dictation::begin(Duration::from_secs(600)).await;
    d.fill().await;
    let released = Instant::now();
    d.events.send(Event::KeyUp).await.unwrap();
    d.until(AT_ONCE, |s| *s == Status::Transcribing).await;
    assert!(d.mic_stopped() - released < AT_ONCE);
    // Meanwhile a new dictation cannot start, and the pill says why.
    d.events.send(Event::KeyDown).await.unwrap();
    d.until(AT_ONCE, |s| *s == Status::StillWorking).await;
    // It ends by itself, as a stall.
    let failed = d
        .until(LONGEST_WAIT, |s| matches!(s, Status::Failed { .. }))
        .await;
    let Status::Failed { message, retry } = failed else {
        unreachable!()
    };
    assert!(retry, "{message}");
    assert!(message.contains(STALL), "{message}");
    assert!(*d.kept.lock().unwrap() == seconds(1 + SECONDS));
    // And the next one starts.
    d.events.send(Event::KeyDown).await.unwrap();
    d.until(AT_ONCE, |s| *s == Status::Recording).await;
}

/// Seconds of audio the person goes on with once the network is back.
const MORE: usize = 5;

/// A dictation whose network is stuck for `stall` and comes back, and the person goes on talking
/// before the key goes up. Also what the server was sent.
async fn talks_through_a_stall_of(stall: Duration) -> (Dictation, Arc<Mutex<Vec<i16>>>) {
    let back = Arc::new(Notify::new());
    let (speech, heard, sent) = recovering_speechmatics(Arc::clone(&back)).await;
    let mut d = Dictation::begin_with(speech, heard, Duration::from_secs(600)).await;
    d.fill().await;
    tokio::time::sleep(stall).await;
    assert_eq!(sent.lock().unwrap().len(), SECOND / 10, "it read on");
    back.notify_one();
    for i in 1..=MORE {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let more = Event::Audio(second(SECONDS + i));
        d.events.send(more).await.unwrap();
    }
    while let Ok(status) = d.status.try_recv() {
        assert_eq!(status, Status::Recording, "the recording did not go on");
    }
    d.events.send(Event::KeyUp).await.unwrap();
    d.until(AT_ONCE, |s| *s == Status::Transcribing).await;
    (d, sent)
}

/// AC-3: the network is back within ten seconds: the server gets every sample in order, what was
/// said during the stall and after it included, and the text is pasted.
#[tokio::test]
async fn a_network_back_within_ten_seconds_loses_nothing() {
    let (mut d, sent) = talks_through_a_stall_of(Duration::from_secs(5)).await;
    let ended = d
        .until(LONGEST_WAIT, |s| {
            matches!(s, Status::Done { .. } | Status::Failed { .. })
        })
        .await;
    assert!(matches!(ended, Status::Done { .. }), "{ended:?}");
    assert_eq!(*d.pasted.lock().unwrap(), ["Still here."]);
    assert!(*sent.lock().unwrap() == seconds(1 + SECONDS + MORE));
}

/// AC-2: the network is back only after the ten seconds (15 on a Mac, see [`LONGEST_WAIT`]) that
/// make a stall a dropped connection: the recording goes on, and the release ends it at once with
/// Retry and all of its audio, what was said after the network came back included.
#[tokio::test]
async fn a_network_back_too_late_keeps_all_the_audio() {
    let (mut d, _) = talks_through_a_stall_of(Duration::from_secs(20)).await;
    let ended = d
        .until(AT_ONCE, |s| {
            matches!(s, Status::Done { .. } | Status::Failed { .. })
        })
        .await;
    let Status::Failed { message, retry } = ended else {
        panic!("{ended:?}")
    };
    assert!(retry && message.contains(STALL), "{message}");
    assert!(d.pasted.lock().unwrap().is_empty());
    assert!(*d.kept.lock().unwrap() == seconds(1 + SECONDS + MORE));
}

/// AC-1, AC-2: Esc stops the microphone at once and discards the dictation, as always.
#[tokio::test]
async fn esc_cancels_a_stalled_dictation() {
    let mut d = Dictation::begin(Duration::from_secs(600)).await;
    d.fill().await;
    let pressed = Instant::now();
    d.events.send(Event::Esc).await.unwrap();
    d.until(AT_ONCE, |s| *s == Status::Cancelled).await;
    assert!(d.mic_stopped() - pressed < AT_ONCE);
    assert!(d.kept.lock().unwrap().is_empty(), "discarded");
}

/// AC-1: the longest length stops the microphone on time.
#[tokio::test]
async fn the_longest_length_ends_a_stalled_dictation() {
    let began = Instant::now();
    let longest = Duration::from_secs(5);
    let mut d = Dictation::begin(longest).await;
    d.fill().await;
    d.until(longest + AT_ONCE, |s| *s == Status::Transcribing)
        .await;
    let recorded = d.mic_stopped() - began;
    assert!(
        recorded >= longest && recorded < longest + AT_ONCE,
        "{recorded:?}"
    );
}

/// AC-2: with each provider, a send that has moved nothing for ten seconds is a dropped
/// connection, so nothing waits for the system to give up on it.
#[tokio::test]
async fn every_provider_gives_up_on_a_stalled_send() {
    let stall_on = |kind: &'static str| {
        move |got: &Got| match got {
            Got::Json(v) if v["type"] == "session.update" => {
                vec![Reply::Json(json!({"type": "session.updated"}))]
            }
            Got::Json(v) if v["type"] == kind => vec![Reply::Stall],
            Got::Binary(_) => vec![Reply::Stall],
            _ => vec![],
        }
    };
    let (openai, _a) = serve(None, stall_on("input_audio_buffer.append")).await;
    let model = "assemblyai-stt-3-7-realtime";
    let begin = json!({"type": "Begin", "id": "test", "expires_at": 0,
        "configuration": {"model": model}});
    let (assemblyai, _b) =
        serve_greeting(None, vec![Reply::Json(begin)], stall_on("no message")).await;
    let gives_up = async |speech: Speech| {
        let mut session = speech.open().await.unwrap();
        let sending = async {
            for _ in 0..SECONDS {
                session.send_audio(&[3; SECOND]).await.unwrap();
            }
            session.finish().await
        };
        timeout(LONGEST_WAIT, sending)
            .await
            .expect("the send still waits")
            .expect_err("the server took nothing")
    };
    let errors: [Error; 3] = tokio::join!(
        gives_up(stalled_speechmatics().await.0),
        gives_up(speech("openai-speech", "gpt-live-transcribe", &openai)),
        gives_up(speech("assemblyai", model, &assemblyai)),
    )
    .into();
    for error in errors {
        assert_eq!(error.kind, ErrorKind::Network, "{}", error.message);
        assert_eq!(error.message, STALL);
    }
}
