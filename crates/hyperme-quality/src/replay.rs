//! Replays samples through the app's own state machine (AC-3): `hyperme_core::dictation::Engine`
//! with the given speech and cleanup providers, so the short-dictation rule, the cleanup
//! deadline and the raw fallback are exactly the app's. For each sample it sends key-down, the
//! audio in 20 ms frames at the pace of real time, as the microphone would, and key-up.
//!
//! [`replay_raw`] is the cleanup-only variant: the speech provider is a stand-in that returns a
//! transcript saved by an earlier live run, at once, so only the cleanup call is live.
//!
//! [`replay_with_input_delay`] (spec 671 slice 1b, feature `input-delay`) plays each sample
//! through the replay microphone instead: the app's capture policy over one made-up input that
//! starts late, so the engine gets the sample less its first moments, as from a slow headset.
//!
//! The other parts are stand-ins: no microphone (but in that last case), sound or history, and an
//! inserter that keeps the text instead of pasting it.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use hyperme_core::audio::frame_samples;
use hyperme_core::dictation::{Engine, Event, Parts, Settings, Status, fixed};
use hyperme_core::trace::{TimingSink, TraceSink, WithSubscriber, subscriber};
use hyperme_core::traits::{
    CleanupProvider, DictationId, Error, ErrorKind, FocusInfo, History, Inserter, LiveSession,
    Microphone, Sound, Sounds, SpeechProvider, TimingLine, TimingLog, Transcript,
};
use std::sync::atomic::AtomicBool;
use tokio::sync::mpsc;
use tokio::time::{MissedTickBehavior, interval, sleep, timeout};

use crate::set::{Lang, SAMPLE_RATE, Sample};

/// How long a sample may take after key-up before it counts as failed.
const AFTER_KEY_UP: Duration = Duration::from_secs(60);

/// Why nothing was pasted when the engine heard nothing. Against a gold text of nothing (spec
/// 267, AC-13) the report scores it as an empty result.
pub const NOTHING_HEARD: &str = "nothing heard";

/// The text the app would have pasted, and its stage timings from key release (R-30).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pasted {
    pub text: String,
    /// The raw transcript was pasted: the cleanup missed its deadline or failed.
    pub fallback: bool,
    /// The cleanup's error, when a fallback came from one rather than from the deadline.
    pub why: Option<String>,
    pub stt_ms: u64,
    pub first_ms: Option<u64>,
    pub total_ms: u64,
}

/// One sample's replay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replayed {
    pub sample: String,
    pub lang: Option<Lang>,
    /// The speech provider's final transcript, when one arrived.
    pub raw: Option<String>,
    /// What was pasted, or why nothing was.
    pub outcome: Result<Pasted, String>,
}

/// What the stand-ins saw during one sample.
#[derive(Debug, Default)]
struct Seen {
    /// The saved transcript the stand-in speech provider returns, in a cleanup-only replay.
    saved: Option<String>,
    /// The app in front for this sample.
    app: Option<String>,
    raw: Option<String>,
    /// The cleanup's last error.
    error: Option<String>,
    pasted: Option<String>,
    timing: Option<TimingLine>,
}

type Shared = Arc<Mutex<Seen>>;

fn with<T>(seen: &Shared, f: impl FnOnce(&mut Seen) -> T) -> T {
    f(&mut seen.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Wraps the real speech provider to keep the raw transcript, which the engine does not report.
struct KeepRaw<'a, S> {
    inner: &'a S,
    seen: Shared,
}

struct KeepRawSession<L> {
    inner: L,
    seen: Shared,
}

impl<S: SpeechProvider + Sync> SpeechProvider for KeepRaw<'_, S> {
    type Session = KeepRawSession<S::Session>;

    async fn open(&self) -> Result<Self::Session, Error> {
        Ok(KeepRawSession {
            inner: self.inner.open().await?,
            seen: self.seen.clone(),
        })
    }

    fn set_terms(&self, terms: &[String]) {
        self.inner.set_terms(terms);
    }
}

impl<L: LiveSession + Send> LiveSession for KeepRawSession<L> {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        self.inner.send_audio(pcm).await
    }

    async fn finish(self) -> Result<Transcript, Error> {
        let transcript = self.inner.finish().await?;
        with(&self.seen, |s| s.raw = Some(transcript.text.clone()));
        Ok(transcript)
    }
}

/// Returns the saved transcript of the current sample, at once, whatever audio it gets.
struct Saved(Shared);

struct SavedSession(Option<String>);

impl SpeechProvider for Saved {
    type Session = SavedSession;

    async fn open(&self) -> Result<SavedSession, Error> {
        Ok(SavedSession(with(&self.0, |s| s.saved.clone())))
    }
}

impl LiveSession for SavedSession {
    async fn send_audio(&mut self, _pcm: &[i16]) -> Result<(), Error> {
        Ok(())
    }

    async fn finish(self) -> Result<Transcript, Error> {
        Ok(Transcript {
            text: self.0.unwrap_or_default(),
            language: None,
            via: None,
        })
    }
}

/// The speech provider id that selects [`StandIn`] in a run's config (T-13, #817). The config's
/// own catalogue declares the entry, so the app's parser accepts it; the harness then builds the
/// stand-in instead of a client, and reads no key for speech.
pub const STAND_IN: &str = "stand-in";

/// A speech provider with no network and no key, for tests of the harness itself (T-13, #817):
/// its transcript is how much audio it heard, "heard 600 ms", so a clip's raw text names that
/// clip and a transcript credited to the wrong clip shows.
#[derive(Debug, Default)]
pub struct StandIn;

/// One stand-in session: the audio samples it was sent.
#[derive(Debug)]
pub struct StandInSession(usize);

impl SpeechProvider for StandIn {
    type Session = StandInSession;

    async fn open(&self) -> Result<StandInSession, Error> {
        Ok(StandInSession(0))
    }
}

impl LiveSession for StandInSession {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        self.0 += pcm.len();
        Ok(())
    }

    async fn finish(self) -> Result<Transcript, Error> {
        Ok(Transcript {
            text: format!("heard {} ms", self.0 * 1000 / SAMPLE_RATE as usize),
            language: None,
            via: None,
        })
    }
}

/// Borrows the real cleanup provider, so the caller keeps it, and keeps its error.
struct Borrowed<'a, C>(&'a C, Shared);

impl<C: CleanupProvider + Sync> CleanupProvider for Borrowed<'_, C> {
    async fn warm(&self) -> Result<(), Error> {
        self.0.warm().await
    }

    async fn clean(
        &self,
        raw: &str,
        app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        let result = self.0.clean(raw, app, on_text).await;
        if let Err(error) = &result {
            with(&self.1, |s| s.error = Some(error.message.clone()));
        }
        result
    }
}

/// A replay runs dictations only: the engine is given no voice edits (spec 151), so it never
/// asks for one.
impl<C: CleanupProvider + Sync> hyperme_core::traits::TextEditor for Borrowed<'_, C> {
    async fn edit(
        &self,
        _instruction: &str,
        _selection: &str,
        _app: Option<&str>,
        _on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        Err(Error {
            kind: ErrorKind::Other,
            message: "a replay does not edit".to_owned(),
        })
    }
}

/// The audio comes from the replay's own events, not a device.
struct NoMicrophone;

impl Microphone for NoMicrophone {
    fn start(&mut self) -> Result<(), Error> {
        Ok(())
    }
    fn stop(&mut self) {}
}

/// Keeps the text instead of pasting it.
struct KeepText(Shared);

impl Inserter for KeepText {
    async fn paste(&mut self, text: &str) -> Result<(), Error> {
        with(&self.0, |s| s.pasted = Some(text.to_owned()));
        Ok(())
    }

    async fn copy(&mut self, text: &str) -> Result<(), Error> {
        self.paste(text).await
    }
}

/// The sample's app from the set's `apps.json`, or none: then the cleanup prompt gets no app
/// name, the same for every sample.
struct SampleFocus(Shared);

impl FocusInfo for SampleFocus {
    fn frontmost_app(&self) -> Option<String> {
        with(&self.0, |s| s.app.clone())
    }
    fn secure_input(&self) -> bool {
        false
    }
}

/// Nothing written: replayed audio is already saved, and the app's history stays untouched.
/// Public for the engine-level replay test (spec 671, design.md 3.4).
#[derive(Debug)]
pub struct NoHistory;

impl History for NoHistory {
    fn begin(&mut self, _app: Option<&str>) -> Result<DictationId, Error> {
        Err(no_history())
    }
    fn append(&mut self, _id: DictationId, _pcm: &[i16]) -> Result<(), Error> {
        Err(no_history())
    }
    fn done(
        &mut self,
        _id: DictationId,
        _text: &str,
        _transcript: &str,
        _lang: Option<&str>,
    ) -> Result<(), Error> {
        Err(no_history())
    }
    fn failed(&mut self, _id: DictationId, _message: &str) -> Result<(), Error> {
        Err(no_history())
    }
    fn discard(&mut self, _id: DictationId) -> Result<(), Error> {
        Err(no_history())
    }
    fn audio(&self, _id: DictationId) -> Result<Vec<i16>, Error> {
        Err(no_history())
    }
    fn app(&self, _id: DictationId) -> Result<Option<String>, Error> {
        Err(no_history())
    }
    fn replace_text(
        &mut self,
        _id: DictationId,
        _text: &str,
        _lang: Option<&str>,
    ) -> Result<(), Error> {
        Err(no_history())
    }
}

fn no_history() -> Error {
    Error {
        kind: ErrorKind::Device,
        message: "no history in a replay".to_owned(),
    }
}

/// No start or stop sound. Public for the engine-level replay test.
#[derive(Debug)]
pub struct NoSounds;

impl Sounds for NoSounds {
    fn play(&self, _sound: Sound) {}
}

/// Keeps the timing line of the last dictation, from its trace (spec 182, R-12).
struct KeepTiming(Shared);

impl TimingLog for KeepTiming {
    fn record(&mut self, line: &TimingLine) {
        with(&self.0, |s| s.timing = Some(line.clone()));
    }
}

/// Replays each sample in turn and calls `each` as it finishes. The engine's settings are the
/// app's, with sounds off and the timing log on, as the replay reads its timings from it.
pub async fn replay<S, C>(
    speech: &S,
    cleanup: &C,
    settings: Settings,
    samples: &[Sample],
    apps: &BTreeMap<String, String>,
    each: impl FnMut(&Replayed),
) -> Vec<Replayed>
where
    S: SpeechProvider + Send + Sync,
    C: CleanupProvider + Sync,
{
    let seen = Shared::default();
    let speech = KeepRaw {
        inner: speech,
        seen: seen.clone(),
    };
    drive(
        speech,
        cleanup,
        settings,
        samples,
        apps,
        Feed::Frames,
        NoMicrophone,
        seen,
        each,
    )
    .await
}

/// As [`replay`], but each sample plays through the replay microphone (spec 671 slice 1b, AC-10):
/// the app's capture policy over one made-up input whose audio starts `delay` after it is told to
/// play, the "silent" shape (that air is never delivered). The input runs at the samples' rate, so
/// no resampler stands between a sample and the engine; the policy's own costs (listing the
/// inputs, a few ms) come on top of `delay`, as on a real start. The key goes up a frame and a
/// buffer after the sample ends, so its tail reaches the engine, with at most a frame of zeros.
#[cfg(any(test, feature = "input-delay"))]
pub async fn replay_with_input_delay<S, C>(
    speech: &S,
    cleanup: &C,
    settings: Settings,
    samples: &[Sample],
    apps: &BTreeMap<String, String>,
    delay: Duration,
    each: impl FnMut(&Replayed),
) -> Vec<Replayed>
where
    S: SpeechProvider + Send + Sync,
    C: CleanupProvider + Sync,
{
    let seen = Shared::default();
    let speech = KeepRaw {
        inner: speech,
        seen: seen.clone(),
    };
    let late = late::LateInput::new(delay);
    let mic = late.microphone();
    drive(
        speech,
        cleanup,
        settings,
        samples,
        apps,
        Feed::Late(late),
        mic,
        seen,
        each,
    )
    .await
}

/// The longest `--input-delay-ms`: far more than any real late start (#645 measured up to
/// 439 ms), and small enough that no clock of the replay microphone can overflow.
pub const MAX_INPUT_DELAY_MS: u64 = 10_000;

/// The audio input of a replay with audio, chosen from `--input-delay-ms` (spec 671 AC-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// The sample's own frames, sent as the replay always has.
    Frames,
    /// The replay microphone, one input whose audio starts this late.
    #[cfg(any(test, feature = "input-delay"))]
    Late(Duration),
}

impl Input {
    /// The input `--input-delay-ms` asks for. Refused, never ignored, above the cap or when the
    /// replay microphone is not built in (feature `input-delay`).
    pub fn from_option(ms: Option<u64>) -> Result<Input, String> {
        match ms {
            None => Ok(Input::Frames),
            Some(ms) if ms > MAX_INPUT_DELAY_MS => Err(format!(
                "--input-delay-ms takes a number of milliseconds up to {MAX_INPUT_DELAY_MS}, not {ms}"
            )),
            #[cfg(any(test, feature = "input-delay"))]
            Some(ms) => Ok(Input::Late(Duration::from_millis(ms))),
            #[cfg(not(any(test, feature = "input-delay")))]
            Some(_) => Err("--input-delay-ms needs the replay microphone: \
                 cargo run --release -p hyperme-quality --features input-delay -- run ..."
                .to_owned()),
        }
    }
}

/// [`replay`] through `input`, with what it ran through in the words of the results file: none
/// for the sample's own frames. The words come from the same branch that feeds the engine, so
/// the report cannot name an input the engine did not get.
pub async fn replay_through<S, C>(
    speech: &S,
    cleanup: &C,
    settings: Settings,
    samples: &[Sample],
    apps: &BTreeMap<String, String>,
    input: Input,
    each: impl FnMut(&Replayed),
) -> (Vec<Replayed>, Option<String>)
where
    S: SpeechProvider + Send + Sync,
    C: CleanupProvider + Sync,
{
    match input {
        Input::Frames => (
            replay(speech, cleanup, settings, samples, apps, each).await,
            None,
        ),
        #[cfg(any(test, feature = "input-delay"))]
        Input::Late(delay) => (
            replay_with_input_delay(speech, cleanup, settings, samples, apps, delay, each).await,
            Some(format!(
                "each sample through the replay microphone: one input whose audio starts {} ms \
                 late (spec 671, AC-10), not the real microphone",
                delay.as_millis()
            )),
        ),
    }
}

/// Where each sample's audio comes from.
enum Feed<'a> {
    /// The sample's own frames, sent by the replay at the pace of real time.
    Frames,
    /// A saved transcript (`replay_raw`), with the gap between samples.
    Saved(&'a BTreeMap<String, String>, Duration),
    /// The replay microphone, starting late.
    #[cfg(any(test, feature = "input-delay"))]
    Late(late::LateInput),
}

/// The cleanup-only replay: each sample's transcript comes from `raw` (saved by a live run), at
/// once and with no audio, through the same engine, so the dictionary, the short rule, the
/// prompt, the deadline and the raw fallback stay the app's. `pace` is a gap between samples,
/// for a provider's rate limit. A sample `raw` lacks is reported and not sent. `stt_ms` is 0.
pub async fn replay_raw<C>(
    cleanup: &C,
    settings: Settings,
    samples: &[Sample],
    apps: &BTreeMap<String, String>,
    raw: &BTreeMap<String, String>,
    pace: Duration,
    each: impl FnMut(&Replayed),
) -> Vec<Replayed>
where
    C: CleanupProvider + Sync,
{
    let seen = Shared::default();
    let speech = KeepRaw {
        inner: &Saved(seen.clone()),
        seen: seen.clone(),
    };
    // No audio is sent, so the key is held for no time at all.
    let settings = Settings {
        min_hold: Duration::ZERO,
        ..settings
    };
    drive(
        speech,
        cleanup,
        settings,
        samples,
        apps,
        Feed::Saved(raw, pace),
        NoMicrophone,
        seen,
        each,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn drive<S, C, M>(
    speech: S,
    cleanup: &C,
    settings: Settings,
    samples: &[Sample],
    apps: &BTreeMap<String, String>,
    feed: Feed<'_>,
    mic: M,
    seen: Shared,
    mut each: impl FnMut(&Replayed),
) -> Vec<Replayed>
where
    S: SpeechProvider + Send + Sync,
    C: CleanupProvider + Sync,
    M: Microphone + Send,
{
    let parts = Parts {
        mic,
        providers: fixed(speech, Borrowed(cleanup, seen.clone())),
        inserter: KeepText(seen.clone()),
        focus: SampleFocus(seen.clone()),
        history: NoHistory,
        sounds: NoSounds,
    };
    let settings = Settings {
        sounds: false,
        ..settings
    };
    let timing: Arc<dyn TraceSink> = Arc::new(TimingSink::new(
        Arc::new(AtomicBool::new(true)),
        KeepTiming(seen.clone()),
    ));
    // Held for the whole run (#1279). `tracing` decides once per process whether a span is wanted,
    // when a thread first reaches it, and with a single subscriber alive it asks only that thread's
    // own: an engine without one, on another thread, would switch the span off here too, and the
    // timings with it. With a second one alive it asks them all.
    let _second = subscriber(Vec::new());
    let (events, events_rx) = mpsc::channel(1024);
    let (status_tx, mut statuses) = mpsc::unbounded_channel();
    let engine = Engine::new(parts, settings, status_tx);

    let drive = async {
        let mut out = Vec::new();
        let mut sent = 0;
        for sample in samples {
            with(&seen, |s| {
                *s = Seen {
                    app: apps.get(&sample.name).cloned(),
                    ..Seen::default()
                };
            });
            let outcome = match &feed {
                Feed::Frames => dictate(&events, &mut statuses, &sample.pcm, &seen).await,
                #[cfg(any(test, feature = "input-delay"))]
                Feed::Late(late) => {
                    late.dictate(&events, &mut statuses, &sample.pcm, &seen)
                        .await
                }
                Feed::Saved(raw, pace) => match raw.get(&sample.name) {
                    Some(text) => {
                        if sent > 0 {
                            sleep(*pace).await;
                        }
                        sent += 1;
                        with(&seen, |s| s.saved = Some(text.clone()));
                        dictate(&events, &mut statuses, &[], &seen).await
                    }
                    None => Err("no saved transcript for this sample".to_owned()),
                },
            };
            let (raw, pasted, timing, error) = with(&seen, |s| {
                (
                    s.raw.take(),
                    s.pasted.take(),
                    s.timing.take(),
                    s.error.take(),
                )
            });
            let outcome = outcome.and_then(|fallback| match (pasted, timing) {
                (Some(text), Some(t)) => Ok(Pasted {
                    text,
                    fallback,
                    why: error.filter(|_| fallback),
                    stt_ms: t.stt_ms,
                    first_ms: t.first_ms,
                    total_ms: t.total_ms,
                }),
                (None, _) => Err("the engine reported a paste but no text".to_owned()),
                (Some(_), None) => {
                    Err("the text was pasted but its timings are missing".to_owned())
                }
            });
            let replayed = Replayed {
                sample: sample.name.clone(),
                lang: Lang::of_sample(&sample.name),
                raw,
                outcome,
            };
            each(&replayed);
            out.push(replayed);
        }
        // Closing the channel ends the engine, unless a replay microphone still holds a sender of
        // it: the drive's end ends the run either way, after the last sample went idle.
        drop(events);
        out
    };
    let run = engine
        .run(events_rx)
        .with_subscriber(subscriber(vec![timing]));
    tokio::select! {
        biased;
        out = drive => out,
        () = run => unreachable!("the engine ends only when the drive closes its channel"),
    }
}

/// How long the engine may take from key-down to Recording before the sample counts as failed:
/// far longer than any start, so only a stuck engine reaches it.
const TO_RECORDING: Duration = Duration::from_secs(10);

/// How a sample's key-down went.
enum Started {
    Recording,
    /// The engine is still busy with a sample before.
    Busy,
    No(String),
}

/// What an earlier sample left in `seen` is not this sample's: only this sample's app and
/// saved transcript stay, which the drive set for it.
fn forget_earlier(seen: &Shared) {
    with(seen, |s| {
        *s = Seen {
            app: s.app.take(),
            saved: s.saved.take(),
            ..Seen::default()
        };
    });
}

/// Key-down, then the engine's statuses until it records this sample (#808; review of PR 801),
/// in both paths. What a sample before left unread (it gave up waiting for its result) is
/// drained first. The engine starts the microphone before it says Recording; a failed start or a
/// password field ends this sample, with an Esc should the engine record after all. "Still
/// working" means the engine is busy with a sample that gave up: this one fails, but only once
/// that one has ended, so the next sample starts on a free engine. Anything else (a late status
/// of that earlier sample) is not this sample's, and the timeout bounds the wait. Whatever the
/// earlier sample left in `seen` until Recording, its late transcript included, is forgotten.
async fn start(
    events: &mpsc::Sender<Event>,
    statuses: &mut mpsc::UnboundedReceiver<Status>,
    seen: &Shared,
) -> Result<(), String> {
    while statuses.try_recv().is_ok() {}
    events
        .send(Event::KeyDown)
        .await
        .map_err(|_| "the engine stopped".to_owned())?;
    let started = timeout(TO_RECORDING, async {
        loop {
            match statuses.recv().await {
                Some(Status::Recording) => return Started::Recording,
                Some(Status::Failed { message, .. }) => return Started::No(message),
                Some(Status::SecureInput) => return Started::No("secure input".to_owned()),
                Some(Status::StillWorking) => return Started::Busy,
                Some(_) => {}
                None => return Started::No("the engine stopped".to_owned()),
            }
        }
    })
    .await;
    match started {
        Ok(Started::Recording) => {
            forget_earlier(seen);
            Ok(())
        }
        Ok(Started::No(why)) => {
            // The Failed may be an earlier sample's: should the engine then record this key-down,
            // it cancels rather than record into the next sample (review of PR 801).
            let _ = events.send(Event::Esc).await;
            Err(why)
        }
        Ok(Started::Busy) => {
            let _ = timeout(AFTER_KEY_UP, async {
                while let Some(status) = statuses.recv().await {
                    if status == Status::Idle {
                        return;
                    }
                }
            })
            .await;
            forget_earlier(seen);
            Err("still working on the sample before".to_owned())
        }
        Err(_) => {
            // Should the engine start after all, it cancels rather than record into the next
            // sample's key-down (review of PR 801).
            let _ = events.send(Event::Esc).await;
            Err(format!(
                "no recording {} s after key-down",
                TO_RECORDING.as_secs()
            ))
        }
    }
}

/// One dictation: the key-down's [`start`], the audio in real time, key-up, then the engine's
/// statuses until it is idle again. Returns whether the raw transcript was pasted, or why
/// nothing was.
async fn dictate(
    events: &mpsc::Sender<Event>,
    statuses: &mut mpsc::UnboundedReceiver<Status>,
    pcm: &[i16],
    seen: &Shared,
) -> Result<bool, String> {
    let closed = |_| "the engine stopped".to_owned();
    start(events, statuses, seen).await?;
    let frame = frame_samples(SAMPLE_RATE);
    let mut tick = interval(Duration::from_millis(
        1000 * frame as u64 / u64::from(SAMPLE_RATE),
    ));
    tick.set_missed_tick_behavior(MissedTickBehavior::Burst);
    for chunk in pcm.chunks(frame) {
        tick.tick().await;
        events
            .send(Event::Audio(chunk.to_vec()))
            .await
            .map_err(closed)?;
    }
    if !pcm.is_empty() {
        tick.tick().await;
    }
    events.send(Event::KeyUp).await.map_err(closed)?;
    outcome(statuses).await
}

/// The engine's statuses after key-up until it is idle again: whether the raw transcript was
/// pasted, or why nothing was.
async fn outcome(statuses: &mut mpsc::UnboundedReceiver<Status>) -> Result<bool, String> {
    let mut ended: Option<Result<bool, String>> = None;
    let waited = timeout(AFTER_KEY_UP, async {
        while let Some(status) = statuses.recv().await {
            match status {
                Status::Done { raw, .. } | Status::Copied { raw } => ended = Some(Ok(raw)),
                Status::Failed { message, .. } => ended = Some(Err(message)),
                Status::NothingHeard => ended = Some(Err(NOTHING_HEARD.to_owned())),
                Status::Cancelled | Status::CancelledKept { .. } => {
                    ended = Some(Err(
                        "cancelled: shorter than the minimum hold, or past the maximum length"
                            .to_owned(),
                    ));
                }
                Status::SecureInput => ended = Some(Err("secure input".to_owned())),
                Status::Idle if ended.is_some() => return,
                _ => {}
            }
        }
    })
    .await;
    match (waited, ended) {
        (Ok(()), Some(result)) => result,
        (Ok(()), None) => Err("the engine stopped".to_owned()),
        (Err(_), _) => Err(format!(
            "no result {} s after key-up",
            AFTER_KEY_UP.as_secs()
        )),
    }
}

/// The replay microphone as the harness's input (spec 671 slice 1b). One engine serves every
/// sample, as in the app, so its microphone is a slot: before each sample the slot gets a fresh
/// capture policy over a replay backend whose air is that sample, prepared as at the app's launch.
#[cfg(any(test, feature = "input-delay"))]
mod late {
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
    use std::time::Duration;

    use hyperme_core::dictation::{Event, Status};
    use hyperme_core::traits::{Error, ErrorKind, Microphone};
    use hyperme_platform::microphone::clips::Clip;
    use hyperme_platform::microphone::replay::{Device, Late, ReplayBackend, Scenario};
    use hyperme_platform::microphone::{Capture, LastUsed, MicSettings};
    use tokio::sync::mpsc;
    use tokio::time::{MissedTickBehavior, interval};

    use super::{Shared, outcome, start};
    use crate::set::SAMPLE_RATE;

    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The made-up input's buffer, as a Mac delivers: 10 ms.
    const BUFFER: Duration = Duration::from_millis(10);
    /// The engine's frame (`frame_samples`): 20 ms.
    const FRAME: Duration = Duration::from_millis(20);
    type Slot = Arc<Mutex<Option<Capture<ReplayBackend>>>>;

    /// The engine's microphone: the current sample's capture policy.
    pub(super) struct LateMicrophone(Slot);

    impl Microphone for LateMicrophone {
        fn start(&mut self) -> Result<(), Error> {
            match lock(&self.0).as_mut() {
                Some(mic) => mic.start(),
                None => Err(Error {
                    kind: ErrorKind::Device,
                    message: "no replay input for this sample".to_owned(),
                }),
            }
        }

        fn stop(&mut self) {
            if let Some(mic) = lock(&self.0).as_mut() {
                mic.stop();
            }
        }
    }

    pub(super) struct LateInput {
        slot: Slot,
        delay: Duration,
    }

    impl LateInput {
        pub(super) fn new(delay: Duration) -> LateInput {
            LateInput {
                slot: Slot::default(),
                delay,
            }
        }

        pub(super) fn microphone(&self) -> LateMicrophone {
            LateMicrophone(self.slot.clone())
        }

        /// A headset whose audio starts `delay` after `play`, at the samples' rate. The only
        /// input listed, so the policy uses it.
        fn device(&self) -> Device {
            Device {
                rate: SAMPLE_RATE,
                buffer: SAMPLE_RATE * BUFFER.as_millis() as u32 / 1000,
                ..Device::bluetooth(Late::Silent, self.delay)
            }
        }

        /// One dictation of `pcm` through the replay microphone: key-down, the air on both clocks
        /// (the device's moved a buffer at a time, at the pace of real time) until a frame and a
        /// buffer past the sample's end, key-up, then the engine's statuses until it is idle.
        pub(super) async fn dictate(
            &self,
            events: &mpsc::Sender<Event>,
            statuses: &mut mpsc::UnboundedReceiver<Status>,
            pcm: &[i16],
            seen: &Shared,
        ) -> Result<bool, String> {
            let closed = |_| "the engine stopped".to_owned();
            let air = Clip::recorded(pcm, SAMPLE_RATE);
            let hold = Duration::from_millis(u64::from(air.key_up_ms)) + FRAME + BUFFER;
            let backend = ReplayBackend::new(Scenario::new(air, vec![self.device()]));
            let mic = Capture::with_backend(
                backend.clone(),
                events.clone(),
                SAMPLE_RATE,
                MicSettings::default(),
                LastUsed::default(),
            );
            if !mic.prepare(true) {
                return Err("the replay input did not prepare".to_owned());
            }
            // As at the app's launch: the stream is built well before the key goes down.
            backend.advance(Duration::from_secs(1));
            *lock(&self.slot) = Some(mic);

            backend.key_down();
            start(events, statuses, seen).await?;
            let mut tick = interval(BUFFER);
            tick.set_missed_tick_behavior(MissedTickBehavior::Burst);
            // To the hold exactly. The frame holding the sample's end ends at most a frame past
            // it, and is sent when the next buffer comes (the resampler keeps one sample back
            // even at equal rates, `hyperme_core::audio::Resampler`), so every frame with the
            // sample in it is sent, and at most a frame of zeros after it.
            while let Some(left) = hold
                .checked_sub(backend.since_key_down())
                .filter(|d| !d.is_zero())
            {
                tick.tick().await;
                backend.advance(left.min(BUFFER));
            }
            events.send(Event::KeyUp).await.map_err(closed)?;
            outcome(statuses).await
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use hyperme_core::audio::frame_samples;
    use hyperme_core::dictation::{Event, Settings, Status};
    use hyperme_core::traits::{CleanupProvider, Error, LiveSession, SpeechProvider, Transcript};

    use tokio::sync::mpsc;

    use super::{Input, MAX_INPUT_DELAY_MS, replay, replay_through, replay_with_input_delay};
    use crate::set::{SAMPLE_RATE, Sample};

    /// Keeps the frames each session is sent.
    #[derive(Default)]
    struct KeepFrames(Arc<Mutex<Vec<Vec<Vec<i16>>>>>);

    struct KeepFramesSession(Arc<Mutex<Vec<Vec<Vec<i16>>>>>);

    impl SpeechProvider for KeepFrames {
        type Session = KeepFramesSession;

        async fn open(&self) -> Result<KeepFramesSession, Error> {
            self.0.lock().unwrap().push(Vec::new());
            Ok(KeepFramesSession(self.0.clone()))
        }
    }

    impl LiveSession for KeepFramesSession {
        async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
            let mut sessions = self.0.lock().unwrap();
            sessions.last_mut().unwrap().push(pcm.to_vec());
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

    /// Returns the raw text as it is.
    struct Echo;

    impl CleanupProvider for Echo {
        async fn warm(&self) -> Result<(), Error> {
            Ok(())
        }

        async fn clean(
            &self,
            raw: &str,
            _app: Option<&str>,
            on_text: &mut (dyn FnMut(&str) + Send),
        ) -> Result<(), Error> {
            on_text(raw);
            Ok(())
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

    /// Two samples whose every value is its own place: a rising ramp of 1 s from 1, and a falling
    /// one of 0.7 s from -1, so any sample of audio received says where in which sample it was,
    /// and none is zero.
    fn samples() -> Vec<Sample> {
        let rising = (1..=24_000).map(|v| v as i16).collect();
        let falling = (1..=16_800).map(|v| -(v as i16)).collect();
        vec![
            Sample {
                name: "en-01".to_owned(),
                pcm: rising,
            },
            Sample {
                name: "es-01".to_owned(),
                pcm: falling,
            },
        ]
    }

    /// How many ms of `sample` the session `sent` never got: where its first value sits in the
    /// sample (every value of the test samples is its own place).
    fn lead_ms(sent: &[Vec<i16>], sample: &Sample) -> usize {
        let first = sent
            .concat()
            .into_iter()
            .find(|&v| v != 0)
            .expect("something heard");
        let lead = sample
            .pcm
            .iter()
            .position(|&v| v == first)
            .expect("a value of the sample");
        lead / (SAMPLE_RATE as usize / 1000)
    }

    /// Spec 671 AC-10, the verifier's finding on PR 801: `--input-delay-ms` builds the input,
    /// up to 10 s and no more; the replay through that input both feeds the engine and names
    /// itself for the report, from the same choice, so the report can never claim a late input
    /// the engine did not get, nor leave one out.
    #[tokio::test(start_paused = true)]
    async fn the_report_names_the_input_that_fed_the_engine() {
        assert_eq!(Input::from_option(None), Ok(Input::Frames));
        assert_eq!(
            Input::from_option(Some(MAX_INPUT_DELAY_MS)),
            Ok(Input::Late(Duration::from_secs(10)))
        );
        let refused = Input::from_option(Some(MAX_INPUT_DELAY_MS + 1)).unwrap_err();
        assert!(refused.contains("up to 10000"), "{refused}");

        let samples = &samples()[..1];
        let late = KeepFrames::default();
        let input = Input::from_option(Some(300)).unwrap();
        let (results, through) = replay_through(
            &late,
            &Echo,
            settings(),
            samples,
            &BTreeMap::new(),
            input,
            |_| {},
        )
        .await;
        assert!(results[0].outcome.is_ok(), "{results:?}");
        let lead = lead_ms(&late.0.lock().unwrap()[0], &samples[0]);
        assert!((300..320).contains(&lead), "the first {lead} ms lost");
        let through = through.expect("the report names the late input");
        assert!(
            through.contains("replay microphone") && through.contains("300 ms late"),
            "{through}"
        );

        let today = KeepFrames::default();
        let input = Input::from_option(None).unwrap();
        let (results, through) = replay_through(
            &today,
            &Echo,
            settings(),
            samples,
            &BTreeMap::new(),
            input,
            |_| {},
        )
        .await;
        assert!(results[0].outcome.is_ok(), "{results:?}");
        let frame = frame_samples(SAMPLE_RATE);
        let expected: Vec<Vec<i16>> = samples[0].pcm.chunks(frame).map(<[i16]>::to_vec).collect();
        assert!(today.0.lock().unwrap()[0] == expected, "the frames changed");
        assert_eq!(
            through, None,
            "a plain replay says nothing of a replay input"
        );
    }

    /// Opens sessions whose first one never finishes in time: 90 s, past the replay's minute
    /// after key-up.
    struct FirstHangs(Arc<Mutex<u32>>);

    struct MaybeHangs(bool);

    impl SpeechProvider for FirstHangs {
        type Session = MaybeHangs;

        async fn open(&self) -> Result<MaybeHangs, Error> {
            let mut opened = self.0.lock().unwrap();
            *opened += 1;
            Ok(MaybeHangs(*opened == 1))
        }
    }

    impl LiveSession for MaybeHangs {
        async fn send_audio(&mut self, _pcm: &[i16]) -> Result<(), Error> {
            Ok(())
        }

        async fn finish(self) -> Result<Transcript, Error> {
            if self.0 {
                tokio::time::sleep(Duration::from_secs(90)).await;
            }
            Ok(Transcript {
                text: "one two three four".to_owned(),
                language: None,
                via: None,
            })
        }
    }

    /// Spec 671 AC-10, review of PR 801: a sample the engine is still busy with when the next
    /// one starts fails that next one ("still working") once the engine is free again, and the
    /// run goes on: the sample after gets its result. Neither a wait for a recording that never
    /// comes (which would lose the whole run's results) nor every later sample failed at once.
    #[tokio::test(start_paused = true)]
    async fn a_busy_engine_fails_the_next_sample_and_the_run_ends() {
        let mut samples = samples();
        samples.push(Sample {
            name: "en-02".to_owned(),
            pcm: (1..=12_000).map(|v| v as i16).collect(),
        });
        let (speech, apps) = (FirstHangs(Arc::default()), BTreeMap::new());
        let run = replay_with_input_delay(
            &speech,
            &Echo,
            settings(),
            &samples,
            &apps,
            Duration::from_millis(300),
            |_| {},
        );
        let results = tokio::time::timeout(Duration::from_secs(600), run)
            .await
            .expect("the run ended");
        let first = results[0].outcome.as_ref().unwrap_err();
        assert!(first.contains("no result"), "{first}");
        let second = results[1].outcome.as_ref().unwrap_err();
        assert!(second.contains("still working"), "{second}");
        // What the earlier sample left once it ended late is not this sample's: a transcript
        // here would be scored against this sample's corrected text.
        assert_eq!(results[1].raw, None);
        assert!(results[2].outcome.is_ok(), "{:?}", results[2]);
    }

    /// Sessions named by their number: the first one ends `hang` after key-up, past the
    /// replay's minute.
    struct Numbered {
        opened: Arc<Mutex<u32>>,
        hang: Duration,
    }

    struct NumberedSession {
        n: u32,
        hang: Duration,
    }

    impl Numbered {
        fn new(hang: Duration) -> Numbered {
            Numbered {
                opened: Arc::default(),
                hang,
            }
        }
    }

    impl SpeechProvider for Numbered {
        type Session = NumberedSession;

        async fn open(&self) -> Result<NumberedSession, Error> {
            let mut opened = self.opened.lock().unwrap();
            *opened += 1;
            Ok(NumberedSession {
                n: *opened,
                hang: self.hang,
            })
        }
    }

    impl LiveSession for NumberedSession {
        async fn send_audio(&mut self, _pcm: &[i16]) -> Result<(), Error> {
            Ok(())
        }

        async fn finish(self) -> Result<Transcript, Error> {
            if self.n == 1 {
                tokio::time::sleep(self.hang).await;
            }
            Ok(Transcript {
                text: format!("words of session number {}", self.n),
                language: None,
                via: None,
            })
        }
    }

    fn three_samples() -> Vec<Sample> {
        let mut samples = samples();
        samples.push(Sample {
            name: "en-02".to_owned(),
            pcm: (1..=12_000).map(|v| v as i16).collect(),
        });
        samples
    }

    /// T-13 AC-1 (#808), the frames path: a sample the engine is still busy with when the next
    /// one starts fails that next one ("still working"), whose key-down the engine swallowed;
    /// the earlier dictation's paste, timings and raw transcript, which come once it ends, are
    /// never credited to it. The sample after gets its own result, from its own session.
    #[tokio::test(start_paused = true)]
    async fn a_busy_engine_fails_the_next_sample_through_frames() {
        let samples = three_samples();
        let (speech, apps) = (Numbered::new(Duration::from_secs(90)), BTreeMap::new());
        let run = replay(&speech, &Echo, settings(), &samples, &apps, |_| {});
        let results = tokio::time::timeout(Duration::from_secs(600), run)
            .await
            .expect("the run ended");
        let first = results[0].outcome.as_ref().unwrap_err();
        assert!(first.contains("no result"), "{first}");
        let second = results[1].outcome.as_ref().unwrap_err();
        assert!(second.contains("still working"), "{second}");
        assert_eq!(results[1].raw, None, "the earlier sample's transcript");
        // The busy engine opened no session for the second sample: the third has the second.
        let third = results[2]
            .outcome
            .as_ref()
            .expect("the third sample's paste");
        assert_eq!(third.text, "words of session number 2");
        assert_eq!(results[2].raw.as_deref(), Some("words of session number 2"));
    }

    /// A stand-in engine for [`super::start`]: on key-down it does `then` to the shared state
    /// and sends `statuses`, as an engine that ends an earlier dictation and then answers this
    /// key-down would; it keeps every event it gets.
    fn engine(
        seen: &super::Shared,
        then: fn(&mut super::Seen),
        statuses: Vec<Status>,
    ) -> (
        mpsc::Sender<Event>,
        mpsc::UnboundedReceiver<Status>,
        mpsc::UnboundedSender<Status>,
        tokio::task::JoinHandle<Vec<Event>>,
    ) {
        let (events, mut events_rx) = mpsc::channel(16);
        let (status_tx, status_rx) = mpsc::unbounded_channel();
        let (seen, tx) = (seen.clone(), status_tx.clone());
        let got = tokio::spawn(async move {
            let mut got = Vec::new();
            let mut statuses = Some(statuses);
            while let Some(event) = events_rx.recv().await {
                if event == Event::KeyDown
                    && let Some(statuses) = statuses.take()
                {
                    super::with(&seen, then);
                    for status in statuses {
                        let _ = tx.send(status);
                    }
                }
                got.push(event);
            }
            got
        });
        (events, status_rx, status_tx, got)
    }

    /// This sample's app and saved transcript, and what an earlier sample's late end left.
    fn seen_with_leftovers() -> super::Shared {
        let seen = super::Shared::default();
        super::with(&seen, |s| {
            s.app = Some("Mail".to_owned());
            s.saved = Some("this sample's saved transcript".to_owned());
        });
        seen
    }

    fn earlier_left(s: &mut super::Seen) {
        s.raw = Some("the earlier sample's transcript".to_owned());
        s.pasted = Some("The earlier sample's paste.".to_owned());
        s.error = Some("the earlier sample's cleanup error".to_owned());
    }

    fn assert_only_this_samples(seen: &super::Shared) {
        super::with(seen, |s| {
            assert_eq!(s.app.as_deref(), Some("Mail"));
            assert_eq!(s.saved.as_deref(), Some("this sample's saved transcript"));
            assert_eq!((&s.raw, &s.pasted, &s.error), (&None, &None, &None));
        });
    }

    /// T-13 AC-1 (#808, its second comment), both paths' start: the earlier sample's transcript
    /// lands just as this key-down goes out, so the engine ends that dictation (Done, Idle) and
    /// then records this one. What it left is forgotten at Recording, so it can never stand as
    /// this sample's raw text or paste; this sample's app and saved transcript stay.
    #[tokio::test(start_paused = true)]
    async fn at_recording_what_an_earlier_sample_left_is_forgotten() {
        let seen = seen_with_leftovers();
        let done = Status::Done {
            raw: false,
            via: None,
        };
        let (events, mut statuses, _keep, got) = engine(
            &seen,
            earlier_left,
            vec![done, Status::Idle, Status::Recording],
        );
        assert_eq!(super::start(&events, &mut statuses, &seen).await, Ok(()));
        assert_only_this_samples(&seen);
        drop(events);
        assert_eq!(got.await.unwrap(), [Event::KeyDown]);
    }

    /// T-13 AC-1 (#808), both paths' start: a busy engine swallows this key-down ("still
    /// working"). The sample fails only once the earlier dictation has ended, and what that one
    /// left is forgotten, so its paste and transcript are never this sample's.
    #[tokio::test(start_paused = true)]
    async fn still_working_fails_the_sample_once_the_engine_is_free() {
        let seen = seen_with_leftovers();
        let done = Status::Done {
            raw: false,
            via: None,
        };
        let (events, mut statuses, _keep, _got) = engine(
            &seen,
            earlier_left,
            vec![Status::StillWorking, done, Status::Idle],
        );
        let why = super::start(&events, &mut statuses, &seen)
            .await
            .unwrap_err();
        assert!(why.contains("still working"), "{why}");
        assert_only_this_samples(&seen);
        assert!(
            statuses.try_recv().is_err(),
            "returned before the engine was idle"
        );
    }

    /// T-13 AC-1 (#808, its third comment, item 1), both paths' start: a Failed that comes
    /// before Recording (it may be an earlier sample's) fails this sample, and an Esc follows,
    /// so an engine that records this key-down after all cancels rather than record into the
    /// next sample.
    #[tokio::test(start_paused = true)]
    async fn a_failure_before_recording_is_followed_by_esc() {
        let seen = seen_with_leftovers();
        let failed = Status::Failed {
            message: "Speech: the earlier session was lost".to_owned(),
            retry: true,
        };
        let (events, mut statuses, _keep, got) = engine(&seen, |_| {}, vec![failed]);
        let why = super::start(&events, &mut statuses, &seen)
            .await
            .unwrap_err();
        assert!(why.contains("earlier session was lost"), "{why}");
        drop(events);
        assert_eq!(got.await.unwrap(), [Event::KeyDown, Event::Esc]);
    }

    /// T-13 AC-1 (#808, its third comment, item 3), both paths' start: what an earlier sample
    /// left unread (it gave up waiting) is drained before key-down, so its late Failed is not
    /// taken for this sample's start.
    #[tokio::test(start_paused = true)]
    async fn statuses_left_unread_are_not_this_samples() {
        let seen = seen_with_leftovers();
        let (events, mut statuses, status_tx, _got) =
            engine(&seen, |_| {}, vec![Status::Recording]);
        let failed = Status::Failed {
            message: "Speech: the earlier session was lost".to_owned(),
            retry: true,
        };
        status_tx.send(failed).unwrap();
        status_tx.send(Status::Idle).unwrap();
        assert_eq!(super::start(&events, &mut statuses, &seen).await, Ok(()));
    }

    /// Spec 671 AC-10 (issue 753): without the option each sample goes to the engine as today, in
    /// frames of 20 ms, every one of them as it is. With `--input-delay-ms 300` each sample
    /// arrives less its first 300 ms (and the policy's few ms), within one frame: the rest of it
    /// whole, in order, to its last value, then at most a frame of zeros.
    #[tokio::test(start_paused = true)]
    async fn an_input_delay_cuts_the_lead() {
        let samples = samples();
        let frame = frame_samples(SAMPLE_RATE);

        let today = KeepFrames::default();
        let results = replay(
            &today,
            &Echo,
            settings(),
            &samples,
            &BTreeMap::new(),
            |_| {},
        )
        .await;
        assert!(results.iter().all(|r| r.outcome.is_ok()), "{results:?}");
        let sessions = today.0.lock().unwrap().clone();
        assert_eq!(sessions.len(), samples.len());
        for (sent, sample) in sessions.iter().zip(&samples) {
            let expected: Vec<Vec<i16>> = sample.pcm.chunks(frame).map(<[i16]>::to_vec).collect();
            assert!(sent == &expected, "{}: the frames changed", sample.name);
        }

        let late = KeepFrames::default();
        let start = tokio::time::Instant::now();
        let results = replay_with_input_delay(
            &late,
            &Echo,
            settings(),
            &samples,
            &BTreeMap::new(),
            Duration::from_millis(300),
            |_| {},
        )
        .await;
        assert!(results.iter().all(|r| r.outcome.is_ok()), "{results:?}");
        // Paced in real time on the engine's clock too: each sample's key is held its length and
        // a frame and a buffer (30 ms), less the policy's few ms charged to the device's clock
        // alone. A device clock that ran ahead of the engine's (a late start that blocks, or no
        // pacing) would hold it 300 ms less.
        let held = start.elapsed();
        let holds = Duration::from_millis(1_000 + 700 + 2 * 30);
        assert!(
            held + Duration::from_millis(20) >= holds && held <= holds + Duration::from_millis(50),
            "held {held:?} in all"
        );
        let sessions = late.0.lock().unwrap().clone();
        assert_eq!(sessions.len(), samples.len());
        let per_ms = SAMPLE_RATE as usize / 1000;
        for (sent, sample) in sessions.iter().zip(&samples) {
            let name = &sample.name;
            let audio: Vec<i16> = sent.concat();
            let sound = audio.iter().rposition(|&v| v != 0).map_or(0, |i| i + 1);
            let (heard, tail) = audio.split_at(sound);
            assert!(tail.len() <= frame, "{name}: {} zeros after", tail.len());
            let first = *heard
                .first()
                .unwrap_or_else(|| panic!("{name}: nothing heard"));
            let lead = sample
                .pcm
                .iter()
                .position(|&v| v == first)
                .expect("a value of the sample");
            let lead_ms = lead / per_ms;
            assert!(
                (300..300 + 20).contains(&lead_ms),
                "{name}: the first {lead_ms} ms lost"
            );
            assert!(
                heard == &sample.pcm[lead..],
                "{name}: not the rest of the sample, whole and in order"
            );
        }
    }

    /// #1043, AC-7: the harness's wrapper hands the dictionary's terms to the provider it
    /// wraps, so a replay runs with the same words to expect as the app.
    #[test]
    fn keep_raw_passes_the_terms_on() {
        #[derive(Default)]
        struct Terms(Mutex<Vec<String>>);

        impl SpeechProvider for Terms {
            type Session = KeepFramesSession;

            async fn open(&self) -> Result<KeepFramesSession, Error> {
                unreachable!("only the terms are set")
            }

            fn set_terms(&self, terms: &[String]) {
                *self.0.lock().unwrap() = terms.to_vec();
            }
        }

        let inner = Terms::default();
        let wrapper = super::KeepRaw {
            inner: &inner,
            seen: Default::default(),
        };
        wrapper.set_terms(&["Zentrix".to_owned()]);
        assert_eq!(*inner.0.lock().unwrap(), ["Zentrix"]);
    }
}
