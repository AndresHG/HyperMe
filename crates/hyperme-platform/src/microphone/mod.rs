//! Microphone capture: the chosen input device, mixed to mono, resampled to the
//! speech provider's rate and cut into 20 ms frames, each sent to the state machine as
//! `Event::Audio` (design.md, "Audio").
//!
//! The input stream is built on the first `start`, then resumed on each `start` and paused on
//! each `stop` (the owner's option B, 26 November 2026): resuming is faster than building, and a
//! paused stream does not hold the device, so the microphone is in use only while the user
//! dictates. The stream is rebuilt when the chosen device changes or the stream reports an
//! error. Start latency is in `docs/results/2026-11-26-mic-start-latency.md`.
//!
//! Which device (#221): the first of the user's preferred microphones that is connected, else
//! the system default (`hyperme_core::microphones::pick`). With no preference, start costs what
//! it did before: no device list is read. When the device in use goes away mid-dictation, the
//! stream's error callback starts a short-lived thread that moves capture to the next choice,
//! and the dictation goes on (AC-4). Nothing polls: idle CPU stays at zero.
//!
//! Spec 671 splits it along one seam (`backend`): this module is the capture policy over any
//! backend (which device, reuse or rebuild, the stream prepared at launch, the rescue); `cpal`
//! is the system's input, threads and clock; `replay` (tests and the `replay` feature only) is
//! made-up devices on a clock a test moves, with the clips of `clips`.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use hyperme_core::audio::{Framer, Resampler, frame_samples, mix_to_mono};
use hyperme_core::dictation::Event;
use hyperme_core::microphones::{Preference, pick};
use hyperme_core::traits::{Error, ErrorKind, Microphone};
use tokio::sync::mpsc;

pub mod backend;
#[cfg(any(test, feature = "replay"))]
pub mod clips;
mod cpal;
#[cfg(any(test, feature = "replay"))]
pub mod replay;

pub use self::backend::{
    Clock, Format, Input, InputBackend, InputKind, InputStream, OnAudio, OnError, StreamError,
};
pub use self::cpal::{CpalBackend, microphones, warm_up};

/// The capture policy over the system's input through `cpal`: the microphone the app uses.
pub type CpalMicrophone = Capture<CpalBackend>;

/// The chosen microphone, delivering frames at `rate` to the state machine.
pub struct Capture<B: InputBackend> {
    core: Arc<Core<B>>,
}

/// Shared with the stream's error callback, which moves a dictation to another device.
struct Core<B: InputBackend> {
    backend: B,
    clock: Clock,
    events: mpsc::Sender<Event>,
    rate: u32,
    preference: Preference,
    state: Mutex<State<B>>,
}

struct State<B: InputBackend> {
    /// Built on the first start, paused between dictations. Dropping it releases the device.
    stream: Option<Built<B>>,
    /// Between a start and a stop.
    recording: bool,
}

struct Built<B: InputBackend> {
    stream: B::Stream,
    /// The device it was built for, whose kind is learnt after a stop.
    device: B::Device,
    /// Its id, read once at the build, to notice when the choice changes.
    id: Option<B::Id>,
    /// Its name, which a preference names and a rescue skips.
    name: String,
    /// The device's sample rate, for the perf marks.
    device_rate: u32,
    shared: Arc<Shared>,
}

/// Flags shared with the audio callback.
#[derive(Debug, Default)]
struct Shared {
    /// Set on each start: the callback drops audio left from the last dictation.
    reset: AtomicBool,
    /// Set by the stream's error callback, for example when the device goes away.
    broken: AtomicBool,
    /// For the perf marks (#441): when the first callback after a start arrived, on the
    /// backend's clock, and how many device frames it carried; 0 until it has.
    first_at: AtomicU64,
    first_frames: AtomicU64,
}

/// Key-down timing marks (#441), written only when `HYPERME_PERF_LOG` is set (macOS).
mod perf {
    #[cfg(target_os = "macos")]
    pub fn mark_at(name: &str, ns: u64) {
        crate::perf_marks::mark_at(name, ns);
    }
    #[cfg(not(target_os = "macos"))]
    pub fn mark_at(_: &str, _: u64) {}
}

impl<B: InputBackend> fmt::Debug for Capture<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Capture")
            .field("rate", &self.core.rate)
            .field("built", &self.core.lock().stream.is_some())
            .finish()
    }
}

/// Tries to find another microphone after one goes away: macOS changes its default input a
/// moment after the old device reports itself gone.
const RESCUE_TRIES: u32 = 6;
const RESCUE_WAIT: Duration = Duration::from_millis(50);

impl CpalMicrophone {
    /// `rate` is the speech provider's sample rate; frames go to `events`. The system default
    /// microphone, as in the walkthrough's test.
    pub fn new(events: mpsc::Sender<Event>, rate: u32) -> Self {
        Self::with_preference(events, rate, Preference::default())
    }

    /// As `new`, with the user's preferred microphones, which Settings may change at any time.
    pub fn with_preference(events: mpsc::Sender<Event>, rate: u32, preference: Preference) -> Self {
        Capture::with_backend(CpalBackend::default(), events, rate, preference)
    }
}

impl<B: InputBackend> Capture<B> {
    /// The policy over `backend`; as `CpalMicrophone::with_preference` otherwise.
    pub fn with_backend(
        backend: B,
        events: mpsc::Sender<Event>,
        rate: u32,
        preference: Preference,
    ) -> Self {
        Capture {
            core: Arc::new(Core {
                clock: backend.clock(),
                backend,
                events,
                rate,
                preference,
                state: Mutex::new(State {
                    stream: None,
                    recording: false,
                }),
            }),
        }
    }

    /// Builds the stream for the current choice on a short-lived thread and leaves it paused,
    /// so the first dictation after launch does not pay for the build on key-down (90 to
    /// 100 ms, #441; the owner's yes, 4 December 2026). Only when `granted` (the microphone
    /// permission, read without prompting): opening the device before that would bring up
    /// macOS's prompt at launch. Building initialises the audio unit and never starts it, so
    /// the microphone indicator stays off. Returns whether it began.
    pub fn prepare(&self, granted: bool) -> bool {
        if !granted {
            return false;
        }
        let core = self.core.clone();
        self.core.backend.spawn(
            "hyperme-mic-prepare",
            Box::new(move || {
                // Under the lock, so a key-down meanwhile waits for this build and reuses it.
                let mut state = core.lock();
                if state.stream.is_some() || state.recording {
                    return;
                }
                let built = core
                    .choose(&core.preference.get(), None)
                    .and_then(|d| core.build(&d));
                let prepared = match built {
                    Ok(built) => {
                        let device = (built.device.clone(), built.id.clone());
                        state.stream = Some(built);
                        Some(device)
                    }
                    // The first start tries again and reports it.
                    Err(e) => {
                        tracing::warn!("microphone: not prepared: {}", e.message);
                        None
                    }
                };
                drop(state);
                // Spec 671: the kind of the prepared input, learnt here, holding no lock, so a
                // start never asks the system for it.
                if let Some((device, Some(id))) = prepared
                    && core.backend.kind(&id).is_none()
                {
                    core.backend.learn(&device);
                }
            }),
        )
    }

    /// The kind of the input the stream is built on, from the backend's cache only: `None`
    /// before a stream is built and until its kind has been learnt (spec 671, AC-2).
    pub fn kind(&self) -> Option<InputKind> {
        let state = self.core.lock();
        let id = state.stream.as_ref()?.id.as_ref()?;
        self.core.backend.kind(id)
    }
}

impl<B: InputBackend> Core<B> {
    fn lock(&self) -> MutexGuard<'_, State<B>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The device a dictation uses: the first connected preference, else the system default.
    /// `failed` is a device that just went away and may still be listed for a moment.
    fn choose(&self, preferred: &[String], failed: Option<&str>) -> Result<B::Device, Error> {
        let mut listed: Option<Vec<Input<B::Device>>> = None;
        if !preferred.is_empty() || failed.is_some() {
            let inputs = self.backend.inputs();
            let names: Vec<String> = inputs.iter().map(|input| input.name.clone()).collect();
            if let Some(index) = pick(preferred, &names, failed) {
                return Ok(inputs
                    .into_iter()
                    .nth(index)
                    .expect("index from the same list")
                    .device);
            }
            listed = Some(inputs);
        }
        let default = self
            .backend
            .default_input()
            .ok_or_else(|| device_error("no microphone found"))?;
        match failed {
            Some(failed) if self.backend.name(&default) == failed => {
                // The default has not moved off the device that went away yet: any other input.
                listed
                    .unwrap_or_default()
                    .into_iter()
                    .find(|input| input.name != failed)
                    .map(|input| input.device)
                    .ok_or_else(|| device_error("no other microphone found"))
            }
            _ => Ok(default),
        }
    }

    fn build(self: &Arc<Self>, device: &B::Device) -> Result<Built<B>, Error> {
        let shared = Arc::new(Shared::default());
        let on_error = {
            let core = Arc::downgrade(self);
            let shared = shared.clone();
            Box::new(move |error: StreamError| {
                if error != StreamError::Passing && !shared.broken.swap(true, Ordering::SeqCst) {
                    // Not on the audio thread: the rescue takes locks and builds a stream.
                    if let Some(core) = core.upgrade() {
                        let shared = shared.clone();
                        let gone = error == StreamError::Gone;
                        let rescuer = core.clone();
                        core.backend.spawn(
                            "hyperme-mic-rescue",
                            Box::new(move || rescuer.rescue(&shared, gone)),
                        );
                    }
                }
            })
        };
        let pipeline = {
            let (events, rate, shared, clock) = (
                self.events.clone(),
                self.rate,
                shared.clone(),
                self.clock.clone(),
            );
            move |format: Format| -> OnAudio {
                let mut pipeline =
                    Pipeline::new(format.rate, rate, format.channels, events, shared)
                        .clocked(clock);
                Box::new(move |samples: &[f32]| pipeline.push(samples))
            }
        };
        let (stream, format) = self
            .backend
            .open(device, pipeline, on_error)
            .map_err(device_error)?;
        Ok(Built {
            stream,
            device: device.clone(),
            id: self.backend.id(device),
            name: self.backend.name(device),
            device_rate: format.rate,
            shared,
        })
    }

    /// AC-4: the stream behind `shared` broke. If it is the one a dictation is using, capture
    /// moves to the next choice, skipping the device when it went away (`gone`); a device that
    /// is still there (its sample rate changed, say) is opened again. Between dictations nothing
    /// happens: the next start rebuilds.
    fn rescue(self: &Arc<Self>, shared: &Arc<Shared>, gone: bool) {
        let mut failed: Option<String> = None;
        for _ in 0..RESCUE_TRIES {
            let mut state = self.lock();
            if !state.recording {
                return;
            }
            match &state.stream {
                Some(built) if Arc::ptr_eq(&built.shared, shared) => {
                    failed = Some(built.name.clone());
                    // Release the device that went away.
                    state.stream = None;
                }
                // Another stream took over (a stop and a start meanwhile).
                Some(_) => return,
                None => {}
            }
            let Some(old) = failed.as_deref() else { return };
            let next = self
                .choose(&self.preference.get(), gone.then_some(old))
                .and_then(|device| self.build(&device))
                .and_then(|built| match built.stream.play() {
                    Ok(()) => Ok(built),
                    Err(e) => Err(device_error(format!("could not start the microphone: {e}"))),
                });
            match next {
                Ok(built) => {
                    // Device names are not dictation content, so they are safe to log.
                    tracing::warn!("microphone: {old} stopped; recording from {}", built.name);
                    state.stream = Some(built);
                    return;
                }
                Err(e) => {
                    drop(state);
                    tracing::warn!("microphone: no replacement yet: {}", e.message);
                    self.backend.sleep(RESCUE_WAIT);
                }
            }
        }
    }
}

impl<B: InputBackend> InputStream for Built<B> {
    fn play(&self) -> Result<(), String> {
        self.stream.play()
    }

    fn pause(&self) -> Result<(), String> {
        self.stream.pause()
    }
}

/// Starts the stream in `slot`. A reused one (prepared at launch or kept from the last
/// dictation; `fresh` is false) that fails, as after sleep and wake or a Bluetooth reconnect,
/// is dropped and `rebuild` runs once, so that dictation still starts (reviews of #466). A
/// stream that fails to start is never kept.
fn play_or_rebuild<S: InputStream>(
    slot: &mut Option<S>,
    fresh: bool,
    rebuild: impl FnOnce() -> Result<S, Error>,
) -> Result<(), Error> {
    let failed = |e: String| device_error(format!("could not start the microphone: {e}"));
    let Some(stream) = slot.as_ref() else {
        return Err(device_error("the microphone stream is missing"));
    };
    let Err(e) = stream.play() else {
        return Ok(());
    };
    *slot = None;
    if fresh {
        return Err(failed(e));
    }
    tracing::warn!("microphone: the kept stream did not start ({e}); building a new one");
    let stream = rebuild()?;
    stream.play().map_err(failed)?;
    *slot = Some(stream);
    Ok(())
}

/// The times of a dictation's first buffer (#441), once it has stopped: when the first callback
/// arrived, and its first sample, which is the arrival less the buffer's length. Taken once:
/// `None` until a callback has come, and after they were taken.
fn first_buffer_times(shared: &Shared, device_rate: u32) -> Option<(u64, u64)> {
    let at = shared.first_at.swap(0, Ordering::SeqCst);
    if at == 0 || device_rate == 0 {
        return None;
    }
    let frames = shared.first_frames.load(Ordering::SeqCst);
    let length = frames * 1_000_000_000 / u64::from(device_rate);
    Some((at, at.saturating_sub(length)))
}

fn device_error(what: impl fmt::Display) -> Error {
    Error {
        kind: ErrorKind::Device,
        message: what.to_string(),
    }
}

impl<B: InputBackend> Microphone for Capture<B> {
    fn start(&mut self) -> Result<(), Error> {
        // The marks' times are taken here and written once the lock is released: file work
        // under the lock would delay the start it measures (review of #459).
        let core = &self.core;
        let entered = (core.clock)();
        let preferred = core.preference.get();
        let mut state = core.lock();
        let healthy = |built: &&Built<B>| !built.shared.broken.load(Ordering::SeqCst);
        // Listing the devices costs 2 to 8 ms (docs/results/2026-11-27-mic-choice-cost.md), so
        // a stream on the first preference, which nothing can beat, is reused without it.
        let on_first = state
            .stream
            .as_ref()
            .filter(healthy)
            .is_some_and(|built| preferred.first() == Some(&built.name));
        let mut fresh = false;
        if !on_first {
            let device = core.choose(&preferred, None)?;
            let reusable =
                state.stream.as_ref().filter(healthy).is_some_and(|built| {
                    built.id.is_some() && built.id == core.backend.id(&device)
                });
            if !reusable {
                state.stream = None;
                state.stream = Some(core.build(&device)?);
                fresh = true;
            }
        }
        if let Some(built) = &state.stream {
            built.shared.first_at.store(0, Ordering::SeqCst);
            built.shared.reset.store(true, Ordering::SeqCst);
        }
        let playing = (core.clock)();
        let result = play_or_rebuild(&mut state.stream, fresh, || {
            core.choose(&preferred, None)
                .and_then(|device| core.build(&device))
        });
        let started = (core.clock)();
        if result.is_ok() {
            state.recording = true;
        }
        drop(state);
        perf::mark_at("mic start", entered);
        perf::mark_at("mic play", playing);
        perf::mark_at("mic started", started);
        result
    }

    fn stop(&mut self) {
        let core = &self.core;
        let mut state = core.lock();
        state.recording = false;
        let first = state
            .stream
            .as_ref()
            .and_then(|built| first_buffer_times(&built.shared, built.device_rate));
        // Up to 20 ms of audio still in the framer is dropped by the next start's reset.
        // A stream that cannot pause would keep the microphone in use: release it.
        if let Some(built) = &state.stream
            && built.stream.pause().is_err()
        {
            state.stream = None;
        }
        // Spec 671: an input whose kind is not known yet is asked about once, by a job that
        // holds no lock, so neither this stop nor the next start waits for the system.
        let unknown = state
            .stream
            .as_ref()
            .filter(|built| {
                built
                    .id
                    .as_ref()
                    .is_some_and(|id| core.backend.kind(id).is_none())
            })
            .map(|built| built.device.clone());
        drop(state);
        // After the pause and outside the lock (review of #459).
        if let Some((arrived, sampled)) = first {
            perf::mark_at("first buffer", arrived);
            perf::mark_at("first sample", sampled);
        }
        if let Some(device) = unknown {
            let learner = core.clone();
            core.backend.spawn(
                "hyperme-mic-learn",
                Box::new(move || learner.backend.learn(&device)),
            );
        }
    }
}

/// Runs in the audio callback: mono, resample, frame, send. Never blocks.
struct Pipeline {
    channels: usize,
    resampler: Resampler,
    framer: Framer,
    resampled: Vec<i16>,
    events: mpsc::Sender<Event>,
    shared: Arc<Shared>,
    device_rate: u32,
    rate: u32,
    /// The backend's clock, for the first buffer's time.
    clock: Clock,
}

impl Pipeline {
    fn new(
        device_rate: u32,
        rate: u32,
        channels: u16,
        events: mpsc::Sender<Event>,
        shared: Arc<Shared>,
    ) -> Self {
        Pipeline {
            channels: usize::from(channels),
            resampler: Resampler::new(device_rate, rate),
            framer: Framer::new(frame_samples(rate)),
            resampled: Vec::new(),
            events,
            shared,
            device_rate,
            rate,
            clock: Arc::new(|| 0),
        }
    }

    /// Stamps the first buffer after a start on `clock`.
    fn clocked(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    fn push(&mut self, interleaved: &[f32]) {
        if self.shared.reset.swap(false, Ordering::SeqCst) {
            // A clock read and two stores: no file work on the audio thread (#441).
            let frames = (interleaved.len() / self.channels.max(1)) as u64;
            self.shared.first_frames.store(frames, Ordering::SeqCst);
            self.shared.first_at.store((self.clock)(), Ordering::SeqCst);
            self.resampler = Resampler::new(self.device_rate, self.rate);
            self.framer = Framer::new(frame_samples(self.rate));
        }
        self.resampled.clear();
        self.resampler.push(
            &mix_to_mono(interleaved, self.channels),
            &mut self.resampled,
        );
        let events = &self.events;
        self.framer.push(&self.resampled, |frame| {
            // A full channel means the state machine is seconds behind; dropping a frame is
            // better than blocking the audio thread.
            let _ = events.try_send(Event::Audio(frame));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine requires `Microphone + Send` so the app can spawn it.
    #[test]
    fn microphone_is_send() {
        fn send<T: Send>() {}
        send::<CpalMicrophone>();
    }

    /// Review of #459: the first buffer's times are read under the lock and written to the file
    /// after it, so the arrival and the first sample come back as numbers, once per dictation.
    #[test]
    fn first_buffer_times_are_taken_once() {
        let shared = Shared::default();
        assert_eq!(first_buffer_times(&shared, 48_000), None);
        shared.first_at.store(1_000_000_000, Ordering::SeqCst);
        // 480 frames at 48 kHz is 10 ms.
        shared.first_frames.store(480, Ordering::SeqCst);
        assert_eq!(
            first_buffer_times(&shared, 48_000),
            Some((1_000_000_000, 990_000_000))
        );
        assert_eq!(first_buffer_times(&shared, 48_000), None);
    }

    /// A stream that plays or fails, for `play_or_rebuild`.
    struct FakeStream {
        fails: bool,
    }

    impl InputStream for FakeStream {
        fn play(&self) -> Result<(), String> {
            if self.fails {
                Err("the device is gone".into())
            } else {
                Ok(())
            }
        }

        fn pause(&self) -> Result<(), String> {
            Ok(())
        }
    }

    /// Reviews of #466: a reused stream (prepared at launch, or kept from the last dictation)
    /// may fail to start after sleep and wake or a Bluetooth reconnect. It is dropped, a new
    /// one is built once and started, and the dictation goes on.
    #[test]
    fn a_reused_stream_that_fails_is_rebuilt_once() {
        let mut slot = Some(FakeStream { fails: true });
        let mut builds = 0;
        let started = play_or_rebuild(&mut slot, false, || {
            builds += 1;
            Ok(FakeStream { fails: false })
        });
        assert!(started.is_ok());
        assert_eq!(builds, 1);
        assert!(slot.is_some_and(|s| !s.fails));
    }

    /// A stream built for this very start that fails is not built again: the device is the
    /// trouble, and the error goes to the user at once.
    #[test]
    fn a_fresh_stream_that_fails_is_not_rebuilt() {
        let mut slot = Some(FakeStream { fails: true });
        let mut builds = 0;
        let started = play_or_rebuild(&mut slot, true, || {
            builds += 1;
            Ok(FakeStream { fails: false })
        });
        assert!(started.is_err());
        assert_eq!(builds, 0);
        assert!(slot.is_none());
    }

    /// One retry only: when the rebuilt stream fails too, the error comes back and no stream
    /// is kept.
    #[test]
    fn a_rebuilt_stream_that_fails_too_gives_the_error() {
        let mut slot = Some(FakeStream { fails: true });
        let mut builds = 0;
        let started = play_or_rebuild(&mut slot, false, || {
            builds += 1;
            Ok(FakeStream { fails: true })
        });
        assert!(started.is_err());
        assert_eq!(builds, 1);
        assert!(slot.is_none());
    }

    /// #441: without the microphone permission, preparing touches no device, so a launch never
    /// brings up macOS's prompt.
    #[test]
    fn without_permission_prepare_opens_nothing() {
        let (tx, _rx) = mpsc::channel(1);
        let mic = CpalMicrophone::new(tx, 24_000);
        assert!(!mic.prepare(false));
        assert!(mic.core.lock().stream.is_none());
    }

    #[test]
    fn pipeline_sends_20_ms_frames_at_the_provider_rate() {
        let (tx, mut rx) = mpsc::channel(16);
        // 48 kHz stereo in, 24 kHz mono out: 40 ms of input is two 480-sample frames.
        let mut pipeline = Pipeline::new(48_000, 24_000, 2, tx, Arc::default());
        pipeline.push(&vec![0.5f32; 48 * 40 * 2]);
        let mut frames = Vec::new();
        while let Ok(Event::Audio(frame)) = rx.try_recv() {
            frames.push(frame);
        }
        assert_eq!(frames.len(), 2);
        assert!(
            frames
                .iter()
                .all(|f| f.len() == 480 && f.iter().all(|&s| (s - 16_383).abs() <= 1))
        );
    }

    /// Option B: the stream is paused between dictations, not rebuilt, so audio left in the
    /// resampler and framer from the last dictation must not leak into the next one.
    #[test]
    fn a_reset_drops_audio_left_from_the_last_dictation() {
        let (tx, mut rx) = mpsc::channel(16);
        let shared = Arc::new(Shared::default());
        let mut pipeline = Pipeline::new(24_000, 24_000, 1, tx, shared.clone());
        pipeline.push(&vec![0.25f32; 300]);
        assert!(rx.try_recv().is_err(), "300 samples are less than a frame");
        shared.reset.store(true, Ordering::SeqCst);
        // The resampler holds back one sample at an equal rate, so send a little more.
        pipeline.push(&vec![0.5f32; 600]);
        let Ok(Event::Audio(frame)) = rx.try_recv() else {
            panic!("one full frame after the reset");
        };
        assert!(
            frame.iter().all(|&s| (s - 16_383).abs() <= 1),
            "old audio leaked into the frame"
        );
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn a_full_channel_drops_frames_instead_of_blocking() {
        let (tx, mut rx) = mpsc::channel(1);
        let mut pipeline = Pipeline::new(24_000, 24_000, 1, tx, Arc::default());
        pipeline.push(&vec![0.0f32; 480 * 5]);
        assert!(rx.try_recv().is_ok());
        assert!(rx.try_recv().is_err());
    }
}
