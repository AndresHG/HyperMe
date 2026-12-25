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
//! it did before: no device list is read. With "With Bluetooth headphones, listen with the Mac's
//! microphone" on (#645, the default), a Bluetooth default gives way to the Mac's own microphone
//! when it is usable (`hyperme_core::microphones::choose`): a headset starts almost a second
//! late. The kinds of the inputs are learnt off key-down (at launch, when the system's inputs
//! change, after a stop), so a start decides from the cache. When the device in use goes away mid-dictation, the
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
use hyperme_core::microphones::{BuiltInWithBluetooth, Choice, Inputs, Preference, choose};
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
#[cfg(target_os = "macos")]
pub(crate) use self::cpal::open_timed;
pub use self::cpal::{CpalBackend, microphones, warm_up};
pub use hyperme_core::microphones::LastUsed;
use hyperme_core::microphones::{Moved, Silent};

/// The capture policy over the system's input through `cpal`: the microphone the app uses.
pub type CpalMicrophone = Capture<CpalBackend>;

/// What the capture policy reads from Settings, each at the next start: the preferred order
/// (#221) and the Bluetooth switch (#645). What it reports back, the microphone last used, is
/// a `LastUsed` of its own (#723 AC-6).
#[derive(Debug, Clone, Default)]
pub struct MicSettings {
    pub preference: Preference,
    pub bluetooth: BuiltInWithBluetooth,
}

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
    settings: MicSettings,
    /// The microphone each dictation records from, for Settings (#645, #723 AC-5).
    last_used: LastUsed,
    /// Whether `watch` was called (once per policy).
    watching: AtomicBool,
    /// A learning job is queued or running; `again` asks it for one more pass. So a burst of
    /// system notifications, a stop and a launch share one job at a time (#723 AC-6).
    learning: AtomicBool,
    again: AtomicBool,
    /// The input found to hear nothing in place of a Bluetooth default (#723 AC-2), and whether
    /// the lid read closed then. Skipped until the system's inputs change or the lid read does.
    deaf: Mutex<Option<(B::Id, bool)>>,
    /// The last choice passed over the deaf input, and whether a dictation has said so since
    /// the input was found deaf (#832: the first skip is told once).
    skipped: AtomicBool,
    skip_told: AtomicBool,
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
    /// Set on a start that redirected away from a Bluetooth default: the callback listens for
    /// a microphone that hears nothing (#723 AC-2), and `zeros` counts its device frames of
    /// digital zeros since the start.
    listen: AtomicBool,
    zeros: AtomicU64,
    /// For the perf marks (#441): when the first callback after a start arrived, on the
    /// backend's clock, and how many device frames it carried; 0 until it has.
    first_at: AtomicU64,
    first_frames: AtomicU64,
}

impl Shared {
    /// A new stream's flags. Its first callback is the first after a start, so it is stamped
    /// even when the stream was built during the start: a rebuild, a rescue, a redirect that
    /// fell back (#1224 review 1).
    fn fresh() -> Self {
        Shared {
            reset: AtomicBool::new(true),
            ..Shared::default()
        }
    }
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

/// A redirected microphone that gives only digital zeros for this long after its start hears
/// nothing (#723 AC-2): a working one always carries a noise floor, and a closed lid's gives
/// zeros. Well under what a headset loses at its start (about 830 ms).
const DEAF_AFTER_MS: u64 = 300;

impl CpalMicrophone {
    /// `rate` is the speech provider's sample rate; frames go to `events`. The system default
    /// microphone, as in the walkthrough's test.
    pub fn new(events: mpsc::Sender<Event>, rate: u32) -> Self {
        Self::with_preference(events, rate, Preference::default())
    }

    /// As `new`, with the user's preferred microphones, which Settings may change at any time.
    pub fn with_preference(events: mpsc::Sender<Event>, rate: u32, preference: Preference) -> Self {
        let settings = MicSettings {
            preference,
            ..MicSettings::default()
        };
        Self::with_settings(events, rate, settings, LastUsed::default())
    }

    /// As `new`, with everything Settings may change at any time, and where to report the
    /// microphone each dictation records from.
    pub fn with_settings(
        events: mpsc::Sender<Event>,
        rate: u32,
        settings: MicSettings,
        last_used: LastUsed,
    ) -> Self {
        Capture::with_backend(CpalBackend::default(), events, rate, settings, last_used)
    }
}

impl<B: InputBackend> Capture<B> {
    /// The policy over `backend`; as `CpalMicrophone::with_preference` otherwise.
    pub fn with_backend(
        backend: B,
        events: mpsc::Sender<Event>,
        rate: u32,
        settings: MicSettings,
        last_used: LastUsed,
    ) -> Self {
        Capture {
            core: Arc::new(Core {
                clock: backend.clock(),
                backend,
                events,
                rate,
                settings,
                last_used,
                watching: AtomicBool::new(false),
                learning: AtomicBool::new(false),
                again: AtomicBool::new(false),
                deaf: Mutex::new(None),
                skipped: AtomicBool::new(false),
                skip_told: AtomicBool::new(true),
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
                // #645: the kinds first, holding no lock, so the choice below and every start
                // decide from the cache; then the system tells of new inputs.
                core.learn_unknown();
                core.watch();
                // Under the lock, so a key-down meanwhile waits for this build and reuses it.
                let mut state = core.lock();
                if state.stream.is_some() || state.recording {
                    return;
                }
                let built = core
                    .choose(&core.settings.preference.get(), None, None)
                    .and_then(|(d, _)| core.build(&d));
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

    /// The state if it is free now: a start or stop holding it at the first frame means no
    /// number for the trace, never a later frame (#1224).
    fn try_lock(&self) -> Option<MutexGuard<'_, State<B>>> {
        match self.state.try_lock() {
            Ok(state) => Some(state),
            Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    }

    /// The device a dictation uses (`hyperme_core::microphones::choose`), and whether it is the
    /// Mac's own microphone in place of a Bluetooth default. `failed` is a device that just went
    /// away and may still be listed for a moment; `current` is the healthy stream a start may
    /// reuse, so a start on the built-in microphone needs no device list to find it again.
    fn choose(
        &self,
        preferred: &[String],
        failed: Option<&str>,
        current: Option<&Built<B>>,
    ) -> Result<(B::Device, bool), Error> {
        let deaf = self
            .deaf
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let mut facts = Facts {
            backend: &self.backend,
            listed: None,
            default: None,
            lid: None,
            deaf: deaf.clone(),
            skipped_deaf: false,
            current: current.and_then(|built| {
                let kind = self.kind_of(built.id.as_ref())?;
                matches!(kind, InputKind::BuiltIn | InputKind::Display)
                    .then(|| (built.name.clone(), built.device.clone(), kind))
            }),
        };
        let on = self.settings.bluetooth.is_on();
        let choice = choose(preferred, failed, on, &mut facts);
        self.skipped.store(facts.skipped_deaf, Ordering::SeqCst);
        // #723 AC-2: the lid read changed since an input was found deaf: try it again.
        if let (Some(now), Some((_, then))) = (facts.lid, deaf)
            && now != then
        {
            *self.deaf.lock().unwrap_or_else(PoisonError::into_inner) = None;
        }
        match choice {
            Choice::Listed(index) => Ok((
                facts
                    .list()
                    .get(index)
                    .expect("index from the same list")
                    .device
                    .clone(),
                false,
            )),
            Choice::Redirect(device) => Ok((device, true)),
            Choice::Default => Ok((self.default(&mut facts, failed)?, false)),
        }
    }

    /// The system default; in a rescue (`failed`, a device that just went away), the default
    /// unless it is still the failed device, else any other input, and never the closed lid's
    /// microphone while another input is listed (#723 AC-3).
    fn default(&self, facts: &mut Facts<'_, B>, failed: Option<&str>) -> Result<B::Device, Error> {
        let default = facts
            .default()
            .ok_or_else(|| device_error("no microphone found"))?;
        let Some(failed) = failed else {
            return Ok(default);
        };
        let default = (self.backend.name(&default) != failed).then_some(default);
        let others: Vec<B::Device> = facts
            .list()
            .iter()
            .filter(|input| input.name != failed)
            .map(|input| input.device.clone())
            .collect();
        let mut candidates = default.iter().chain(others.iter());
        let usable = candidates
            .clone()
            .find(|device| !(facts.is(device, InputKind::BuiltIn) && facts.lid()));
        usable
            .or_else(|| candidates.next())
            .cloned()
            .ok_or_else(|| device_error("no other microphone found"))
    }

    /// A stream on the system default, for a dictation whose built-in microphone failed.
    fn build_default(self: &Arc<Self>) -> Result<Built<B>, Error> {
        let mut facts = Facts {
            backend: &self.backend,
            listed: None,
            default: None,
            lid: None,
            deaf: None,
            skipped_deaf: false,
            current: None,
        };
        let device = self.default(&mut facts, None)?;
        self.build(&device)
    }

    fn kind_of(&self, id: Option<&B::Id>) -> Option<InputKind> {
        id.and_then(|id| self.backend.kind(id))
    }

    /// Asks the system for the kind of every input not learnt yet. Off key-down only, holding no
    /// lock of the policy's (spec 671: a start never asks).
    fn learn_unknown(&self) {
        for input in self.backend.inputs() {
            if self
                .backend
                .id(&input.device)
                .is_some_and(|id| self.backend.kind(&id).is_none())
            {
                self.backend.learn(&input.device);
            }
        }
    }

    /// From now on, a change of the system's inputs learns the new ones' kinds, so a headset
    /// that connects between dictations is known at the next start (#645, AC-7), and an input
    /// found deaf is tried again (#723 AC-2). Once. The watcher returns at once: it may run on
    /// the system's own notification thread.
    fn watch(self: &Arc<Self>) {
        if self.watching.swap(true, Ordering::SeqCst) {
            return;
        }
        let core = Arc::downgrade(self);
        self.backend.watch(Arc::new(move || {
            if let Some(core) = core.upgrade() {
                *core.deaf.lock().unwrap_or_else(PoisonError::into_inner) = None;
                core.learn_soon();
            }
        }));
    }

    /// Learns the kinds not known yet, and starts the watch, on one job at a time: a request
    /// while a job is queued or running asks it for one more pass instead of a second job
    /// (#723 AC-6). Off key-down; the job holds no lock of the policy's.
    fn learn_soon(self: &Arc<Self>) {
        self.again.store(true, Ordering::SeqCst);
        if self.learning.swap(true, Ordering::SeqCst) {
            return;
        }
        let core = self.clone();
        let started = self.backend.spawn(
            "hyperme-mic-learn",
            Box::new(move || {
                loop {
                    while core.again.swap(false, Ordering::SeqCst) {
                        core.learn_unknown();
                    }
                    core.watch();
                    core.learning.store(false, Ordering::SeqCst);
                    // A request between the last pass and the store above found the job still
                    // running; take it here unless a new job already did.
                    if !core.again.load(Ordering::SeqCst)
                        || core.learning.swap(true, Ordering::SeqCst)
                    {
                        return;
                    }
                }
            }),
        );
        if !started {
            self.learning.store(false, Ordering::SeqCst);
        }
    }

    fn build(self: &Arc<Self>, device: &B::Device) -> Result<Built<B>, Error> {
        let shared = Arc::new(Shared::fresh());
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
                            Box::new(move || {
                                rescuer.rescue(&shared, gone);
                            }),
                        );
                    }
                }
            })
        };
        let on_deaf: OnDeaf = {
            let core = Arc::downgrade(self);
            let shared = shared.clone();
            Box::new(move || {
                // Not on the audio thread: leaving takes locks and builds a stream.
                if let Some(core) = core.upgrade() {
                    let (leaver, shared) = (core.clone(), shared.clone());
                    core.backend.spawn(
                        "hyperme-mic-deaf",
                        Box::new(move || leaver.leave_deaf(&shared)),
                    );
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
                        .clocked(clock)
                        .on_deaf(on_deaf);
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

    /// #723 AC-2: the redirected input behind `shared` hears nothing. It is remembered as deaf
    /// and this dictation moves to the next choice (a display's microphone, else the default)
    /// as a rescue would, so the later words arrive.
    fn leave_deaf(self: &Arc<Self>, shared: &Arc<Shared>) {
        let lid = self.backend.lid_closed();
        let from = {
            let state = self.lock();
            let Some(built) = state
                .stream
                .as_ref()
                .filter(|built| state.recording && Arc::ptr_eq(&built.shared, shared))
            else {
                return;
            };
            // Device names are not dictation content, so they are safe to log.
            tracing::warn!("microphone: {} hears nothing; leaving it", built.name);
            // Only an input with an id is ever redirected to (its kind is learnt by id), so a
            // listened-to stream always has one.
            if let Some(id) = built.id.clone() {
                *self.deaf.lock().unwrap_or_else(PoisonError::into_inner) = Some((id, lid));
            }
            // This dictation says it moved; the first later one that skips it says so once.
            self.skip_told.store(false, Ordering::SeqCst);
            self.silent(built.id.as_ref())
        };
        shared.broken.store(true, Ordering::SeqCst);
        // The owner's answer on #832: the dictation's closing line says it moved, and where.
        if let (Some(to), Some(from)) = (self.rescue(shared, false), from) {
            self.last_used.tell_moved(Moved {
                from,
                to,
                skipped: false,
            });
        }
    }

    /// Which of the Mac's own microphones `id` is, if it is one a redirect takes.
    fn silent(&self, id: Option<&B::Id>) -> Option<Silent> {
        match self.kind_of(id)? {
            InputKind::BuiltIn => Some(Silent::Mac),
            InputKind::Display => Some(Silent::Display),
            _ => None,
        }
    }

    /// AC-4: the stream behind `shared` broke. If it is the one a dictation is using, capture
    /// moves to the next choice, skipping the device when it went away (`gone`); a device that
    /// is still there (its sample rate changed, say) is opened again. Between dictations nothing
    /// happens: the next start rebuilds.
    /// Gives the name of the input it moved to, if it moved.
    fn rescue(self: &Arc<Self>, shared: &Arc<Shared>, gone: bool) -> Option<String> {
        let mut failed: Option<String> = None;
        for _ in 0..RESCUE_TRIES {
            let mut state = self.lock();
            if !state.recording {
                return None;
            }
            match &state.stream {
                Some(built) if Arc::ptr_eq(&built.shared, shared) => {
                    failed = Some(built.name.clone());
                    // Release the device that went away.
                    state.stream = None;
                }
                // Another stream took over (a stop and a start meanwhile).
                Some(_) => return None,
                None => {}
            }
            let old = failed.as_deref()?;
            let next = self
                .choose(&self.settings.preference.get(), gone.then_some(old), None)
                .and_then(|(device, _)| self.build(&device))
                .and_then(|built| match built.stream.play() {
                    Ok(()) => Ok(built),
                    Err(e) => Err(device_error(format!("could not start the microphone: {e}"))),
                });
            match next {
                Ok(built) => {
                    // Device names are not dictation content, so they are safe to log.
                    tracing::warn!("microphone: {old} stopped; recording from {}", built.name);
                    let name = built.name.clone();
                    state.stream = Some(built);
                    // Outside the lock: the report may tell Settings (review 2 of PR 824).
                    drop(state);
                    self.last_used.set(name.clone());
                    return Some(name);
                }
                Err(e) => {
                    drop(state);
                    tracing::warn!("microphone: no replacement yet: {}", e.message);
                    self.backend.sleep(RESCUE_WAIT);
                }
            }
        }
        None
    }
}

/// What `choose` asks of the system, each read at most once per choice.
struct Facts<'a, B: InputBackend> {
    backend: &'a B,
    listed: Option<Vec<Input<B::Device>>>,
    default: Option<Option<B::Device>>,
    /// Whether the lid read closed (or unknown), once read.
    lid: Option<bool>,
    /// The input found deaf, and the lid read then (#723 AC-2).
    deaf: Option<(B::Id, bool)>,
    /// Whether this choice passed over the deaf input.
    skipped_deaf: bool,
    /// The stream a start may reuse, when it is on a wired microphone of the Mac or its
    /// display: its name, device and kind.
    current: Option<(String, B::Device, InputKind)>,
}

impl<B: InputBackend> Facts<'_, B> {
    fn list(&mut self) -> &[Input<B::Device>] {
        self.listed.get_or_insert_with(|| self.backend.inputs())
    }

    fn default(&mut self) -> Option<B::Device> {
        self.default
            .get_or_insert_with(|| self.backend.default_input())
            .clone()
    }

    fn is(&self, device: &B::Device, kind: InputKind) -> bool {
        self.backend
            .id(device)
            .is_some_and(|id| self.backend.kind(&id) == Some(kind))
    }

    /// Whether the lid reads closed or unknown; read once per choice.
    fn lid(&mut self) -> bool {
        *self.lid.get_or_insert_with(|| self.backend.lid_closed())
    }

    /// Whether `device` was found deaf, with the lid read as it was then.
    fn is_deaf(&mut self, device: &B::Device) -> bool {
        let Some((id, then)) = self.deaf.clone() else {
            return false;
        };
        self.lid() == then && self.backend.id(device).as_ref() == Some(&id)
    }

    /// A listed input of `kind` other than `except` and not deaf, known by its learnt kind: the
    /// stream in use when it is on one, so no device list is read.
    fn wired(&mut self, kind: InputKind, except: Option<&str>) -> Option<B::Device> {
        if let Some((name, device, current)) = self.current.clone()
            && current == kind
            && Some(name.as_str()) != except
            && !self.is_deaf(&device)
        {
            return Some(device);
        }
        let found = self
            .list()
            .iter()
            .filter(|input| Some(input.name.as_str()) != except)
            .map(|input| input.device.clone())
            .collect::<Vec<_>>();
        for device in found {
            if !self.is(&device, kind) {
                continue;
            }
            if self.is_deaf(&device) {
                self.skipped_deaf = true;
                continue;
            }
            return Some(device);
        }
        None
    }
}

impl<B: InputBackend> Inputs for Facts<'_, B> {
    type Device = B::Device;

    fn names(&mut self) -> Vec<String> {
        self.list().iter().map(|input| input.name.clone()).collect()
    }

    fn default_is_bluetooth(&mut self) -> bool {
        self.default()
            .is_some_and(|device| self.is(&device, InputKind::Bluetooth))
    }

    fn lid_closed(&mut self) -> bool {
        self.lid()
    }

    fn built_in(&mut self, except: Option<&str>) -> Option<B::Device> {
        self.wired(InputKind::BuiltIn, except)
    }

    fn display(&mut self, except: Option<&str>) -> Option<B::Device> {
        self.wired(InputKind::Display, except)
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

/// #1224: how long before `now` the first sample since the last start was captured, on the
/// backend's clock: `now` less the first callback's arrival less its length. Only reads, so the
/// stamp stays for [`first_buffer_times`] at stop. `None` before a callback, or when the clock
/// tells nothing (0 off macOS) or reads before the sample.
fn first_sample_ago(shared: &Shared, device_rate: u32, now: u64) -> Option<Duration> {
    let at = shared.first_at.load(Ordering::SeqCst);
    if at == 0 || device_rate == 0 || now == 0 {
        return None;
    }
    let frames = shared.first_frames.load(Ordering::SeqCst);
    let sampled = at.saturating_sub(frames * 1_000_000_000 / u64::from(device_rate));
    now.checked_sub(sampled).map(Duration::from_nanos)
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
        let preferred = core.settings.preference.get();
        // A move told belongs to its own dictation (#832).
        core.last_used.take_moved();
        core.skipped.store(false, Ordering::SeqCst);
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
        // #645: the Mac's own microphone in place of a Bluetooth default. If it cannot start,
        // this dictation falls back to the default: late, but never silent.
        let mut redirected = false;
        if !on_first {
            let (device, built_in) =
                core.choose(&preferred, None, state.stream.as_ref().filter(healthy))?;
            redirected = built_in;
            let reusable =
                state.stream.as_ref().filter(healthy).is_some_and(|built| {
                    built.id.is_some() && built.id == core.backend.id(&device)
                });
            if !reusable {
                state.stream = None;
                state.stream = Some(match core.build(&device) {
                    Ok(built) => built,
                    Err(e) if redirected => {
                        tracing::warn!("microphone: the Mac's own did not open: {}", e.message);
                        redirected = false;
                        core.build_default()?
                    }
                    Err(e) => return Err(e),
                });
                fresh = true;
            }
        }
        if let Some(built) = &state.stream {
            built.shared.first_at.store(0, Ordering::SeqCst);
            built.shared.reset.store(true, Ordering::SeqCst);
        }
        let playing = (core.clock)();
        // A rebuild makes its own choice: only a redirect is listened to for silence, never the
        // headset a rebuild may land on (review 1 of PR 824).
        let mut rebuilt_redirect = None;
        let mut result = play_or_rebuild(&mut state.stream, fresh, || {
            core.choose(&preferred, None, None)
                .and_then(|(device, redirect)| {
                    rebuilt_redirect = Some(redirect);
                    core.build(&device)
                })
        });
        if let Some(redirect) = rebuilt_redirect {
            redirected = redirect;
        }
        if let (Err(e), true) = (&result, redirected) {
            tracing::warn!("microphone: the Mac's own did not start: {}", e.message);
            redirected = false;
            state.stream = None;
            result = core.build_default().and_then(|built| {
                let slot = &mut state.stream;
                *slot = Some(built);
                play_or_rebuild(slot, true, || Err(device_error("not rebuilt")))
            });
        }
        let started = (core.clock)();
        let mut used = None;
        if result.is_ok() {
            state.recording = true;
            if let Some(built) = &state.stream {
                used = Some(built.name.clone());
                // #723 AC-2: a redirected microphone is listened to for digital silence.
                built.shared.zeros.store(0, Ordering::SeqCst);
                built.shared.listen.store(redirected, Ordering::SeqCst);
            }
        }
        drop(state);
        if let Some(name) = used {
            // #832: the first dictation after a move that passes over the deaf input says so.
            if core.skipped.load(Ordering::SeqCst) && !core.skip_told.swap(true, Ordering::SeqCst) {
                let deaf = core
                    .deaf
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                if let Some(from) = deaf.and_then(|(id, _)| core.silent(Some(&id))) {
                    core.last_used.tell_moved(Moved {
                        from,
                        to: name.clone(),
                        skipped: true,
                    });
                }
            }
            core.last_used.set(name);
        }
        perf::mark_at("mic start", entered);
        perf::mark_at("mic play", playing);
        perf::mark_at("mic started", started);
        result
    }

    /// #1224 AC-1: never waits ([`Core::try_lock`]).
    fn first_sample_ago(&self) -> Option<Duration> {
        let core = &self.core;
        let state = core.try_lock()?;
        let built = state.stream.as_ref()?;
        first_sample_ago(&built.shared, built.device_rate, (core.clock)())
    }

    /// #1224 AC-8: from the backend's cache only, and never waits for a start or stop
    /// ([`Core::try_lock`]). The cache has a lock of its own, held for a map read or insert and
    /// never across a system call; `start` takes it too.
    fn input_kind(&self) -> Option<&'static str> {
        let state = self.core.try_lock()?;
        let kind = self.core.kind_of(state.stream.as_ref()?.id.as_ref())?;
        Some(kind.trace_name())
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
        if let Some(built) = &state.stream {
            built.shared.listen.store(false, Ordering::SeqCst);
            if built.stream.pause().is_err() {
                state.stream = None;
            }
        }
        // Spec 671: an input whose kind is not known yet is asked about once, by a job that
        // holds no lock, so neither this stop nor the next start waits for the system. With it,
        // the other inputs' kinds, and the watch if launch did not start it (#645).
        let unknown = state.stream.as_ref().is_some_and(|built| {
            built
                .id
                .as_ref()
                .is_some_and(|id| core.backend.kind(id).is_none())
        }) || !core.watching.load(Ordering::SeqCst);
        drop(state);
        // After the pause and outside the lock (review of #459).
        if let Some((arrived, sampled)) = first {
            perf::mark_at("first buffer", arrived);
            perf::mark_at("first sample", sampled);
        }
        if unknown {
            core.learn_soon();
        }
    }
}

/// Told once when a listened-to microphone hears nothing (#723 AC-2), on the audio thread.
type OnDeaf = Box<dyn FnMut() + Send>;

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
    on_deaf: Option<OnDeaf>,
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
            on_deaf: None,
        }
    }

    /// What to tell when a listened-to microphone hears nothing.
    fn on_deaf(mut self, on_deaf: OnDeaf) -> Self {
        self.on_deaf = Some(on_deaf);
        self
    }

    /// #723 AC-2: while the start listens, counts device frames of digital zeros; the first
    /// sound ends the listening, and `DEAF_AFTER_MS` of zeros tells `on_deaf` once.
    fn listen(&mut self, interleaved: &[f32]) {
        if !self.shared.listen.load(Ordering::Relaxed) {
            return;
        }
        if interleaved.iter().any(|&s| s != 0.0) {
            self.shared.listen.store(false, Ordering::Relaxed);
            return;
        }
        let frames = (interleaved.len() / self.channels.max(1)) as u64;
        let zeros = self.shared.zeros.fetch_add(frames, Ordering::Relaxed) + frames;
        if zeros * 1000 >= DEAF_AFTER_MS * u64::from(self.device_rate)
            && self.shared.listen.swap(false, Ordering::Relaxed)
            && let Some(on_deaf) = self.on_deaf.as_mut()
        {
            on_deaf();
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
        self.listen(interleaved);
        self.resampled.clear();
        self.resampler.push(
            &mix_to_mono(interleaved, self.channels),
            &mut self.resampled,
        );
        let events = &self.events;
        self.framer.push(&self.resampled, |frame| {
            // #1485: the queue is shared with the keys, and its last 1/64 is left to them. Sound
            // that finds no other place means the state machine is far behind; dropping it is
            // better than blocking the audio thread.
            if events.capacity() > events.max_capacity() / 64 {
                let _ = events.try_send(Event::Audio(frame));
            }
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

    /// #1224 AC-1, AC-5: the first sample's age is the clock now less the first callback's
    /// arrival less its length, and reading it leaves the stamp for the perf marks at stop.
    #[test]
    fn the_first_sample_age_leaves_the_stamp_for_the_marks() {
        let shared = Shared::default();
        assert_eq!(first_sample_ago(&shared, 48_000, 2_000_000_000), None);
        shared.first_at.store(1_000_000_000, Ordering::SeqCst);
        shared.first_frames.store(512, Ordering::SeqCst);
        // 512 frames at 48 kHz is 10.666 ms; the frame came 10.666 ms after that arrival.
        let ago = first_sample_ago(&shared, 48_000, 1_010_666_666).unwrap();
        assert_eq!(ago.as_micros(), 21_333);
        // A clock that reads 0 (no perf clock off macOS) or reads before the sample tells
        // nothing.
        assert_eq!(first_sample_ago(&shared, 48_000, 0), None);
        assert_eq!(first_sample_ago(&shared, 48_000, 900_000_000), None);
        // A device that reports no rate tells nothing either (#1230 mutants).
        assert_eq!(first_sample_ago(&shared, 0, 1_010_666_666), None);
        // Last, since this takes the stamp: after it every read above would be `None` anyway.
        assert_eq!(
            first_buffer_times(&shared, 48_000),
            Some((1_000_000_000, 989_333_334))
        );
    }

    /// #1224 review 1: a stream built during a start (a rebuild or a rescue) stamps its first
    /// callback too, so that dictation still has a first sample.
    #[test]
    fn a_new_stream_stamps_its_first_callback() {
        let (tx, _rx) = mpsc::channel(16);
        let shared = Arc::new(Shared::fresh());
        let mut pipeline = Pipeline::new(48_000, 24_000, 1, tx, shared.clone())
            .clocked(Arc::new(|| 5_000_000_000));
        pipeline.push(&vec![0.1f32; 512]);
        assert_eq!(
            first_buffer_times(&shared, 48_000),
            Some((5_000_000_000, 4_989_333_334))
        );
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

    /// #1485 AC-1: sound never takes the queue's last places, so a release and an Esc that come
    /// while nobody reads it still get in, after the sound that came before them.
    #[test]
    fn a_queue_full_of_sound_still_takes_the_keys() {
        let (tx, mut rx) = mpsc::channel(256);
        let mut pipeline = Pipeline::new(24_000, 24_000, 1, tx.clone(), Arc::default());
        pipeline.push(&vec![0.5f32; 480 * 300]);
        tx.try_send(Event::KeyUp).expect("the release is dropped");
        tx.try_send(Event::Esc).expect("Esc is dropped");
        let sound = std::iter::from_fn(|| rx.try_recv().ok())
            .take_while(|event| matches!(event, Event::Audio(_)))
            .count();
        assert_eq!(sound, 252);
        assert_eq!(rx.try_recv(), Ok(Event::Esc));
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
