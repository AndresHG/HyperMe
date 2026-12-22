//! The replay backend (spec 671, R-12 to R-14; design.md 3.1 and 3.2): made-up inputs that hear
//! a generated clip, on a clock the test moves. Compiled only for tests and the `replay` feature,
//! never into a release (AC-6).
//!
//! One thread, the test's, and nothing moves by itself. `open`, `inputs`, `learn`, `play` and
//! `sleep` add their cost to the clock and deliver nothing; `spawn` queues the job. `advance`
//! moves the clock: at each moment it first runs the queued jobs in order, then delivers
//! everything due at that moment (buffers, a device going away, a change of default), then runs
//! the jobs those started. A watcher is told at once, as on the system's own thread. The policy
//! calls the backend while holding its own lock; that is safe here because those calls only add
//! to the clock, and `advance` is called with the lock free. Two runs of one scenario deliver the same samples (AC-5).

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use super::backend::{
    Clock, Format, Input, InputBackend, InputKind, InputStream, OnAudio, OnError, StreamError,
};
use super::clips::Clip;

/// One made-up input and what it does when started.
#[derive(Debug, Clone)]
pub struct Device {
    pub name: String,
    pub rate: u32,
    pub channels: u16,
    /// Frames per callback.
    pub buffer: u32,
    /// What `learn` finds.
    pub kind: InputKind,
    pub learn_takes: Duration,
    pub open_takes: Duration,
    /// Time `play` takes before it returns.
    pub play_blocks: Duration,
    /// After `play` returns, no callback for this long; that air is lost.
    pub silent_after_play: Duration,
    /// After `play` returns, callbacks carry zeros for this long.
    pub zeros_after_play: Duration,
    /// The first this many calls to `play` fail.
    pub play_fails: u32,
    /// Time a failing `play` takes before it returns its error.
    pub play_fail_takes: Duration,
    /// The first this many calls to `open` fail.
    pub open_fails: u32,
    /// No callbacks in these stretches (start, length from key-down); that air is lost.
    pub gaps: Vec<(Duration, Duration)>,
    /// From the first key-down: the device goes away, its streams get `Gone` and deliver no more.
    pub gone_at: Option<Duration>,
    /// After it went away, the device stays in the device list for this long, as on a Mac, where
    /// it lingers for a moment (#702 f2); opening or starting it fails meanwhile. Not measured:
    /// tests set it.
    pub listed_after_gone: Duration,
    /// A start less than this long after the device's last stop is on time: `play` neither
    /// blocks, nor goes silent, nor delivers zeros, as if the device were still running (#702 f3).
    /// A stop is a pause of one of its streams; a stream dropped without one records none, so
    /// the next start is late. Zero: late after any stop, even one in the same instant.
    pub stays_ready: Duration,
    /// From the first key-down: the device connects (a headset put on); not listed before.
    pub arrives_at: Option<Duration>,
    /// From the first key-down: the device's format becomes this rate and channel count, as
    /// when another app or a headset's profile changes it. Its streams get `Lost` and deliver no
    /// more; a stream opened after it is in the new format (#723 AC-10).
    pub format_change: Option<(Duration, u32, u16)>,
}

/// How a late start shows on a `bluetooth` input (spec 671, section 7.2). Which one a real
/// headset has is measured by slice 0 (AC-8); until that file exists every test of a late start
/// runs all three.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Late {
    /// `play` blocks for the delay.
    Blocks,
    /// `play` returns at once and no buffer comes for the delay.
    Silent,
    /// `play` returns at once and buffers of zeros come for the delay.
    Zeros,
}

impl Late {
    pub const ALL: [Late; 3] = [Late::Blocks, Late::Silent, Late::Zeros];
}

impl Device {
    /// The Mac's own microphone, with our measured costs: opening a stream 90 to 100 ms (#441),
    /// `play` 42 to 66 ms with the first sample as it returns
    /// (docs/results/2026-12-04-keydown-breakdown.md), 10 ms buffers at 48 kHz.
    pub fn built_in() -> Device {
        Device {
            name: "built-in".into(),
            rate: 48_000,
            channels: 1,
            buffer: 480,
            kind: InputKind::BuiltIn,
            // Not measured yet: slice 1's placeholder (design.md 3.1).
            learn_takes: Duration::from_millis(2),
            open_takes: Duration::from_millis(95),
            play_blocks: Duration::from_millis(45),
            silent_after_play: Duration::ZERO,
            zeros_after_play: Duration::ZERO,
            play_fails: 0,
            play_fail_takes: Duration::ZERO,
            open_fails: 0,
            gaps: Vec::new(),
            gone_at: None,
            listed_after_gone: Duration::ZERO,
            stays_ready: Duration::ZERO,
            arrives_at: None,
            format_change: None,
        }
    }

    /// The headset as measured on 8 December 2026 (docs/results/2026-12-08-headset-start.md,
    /// #645): `play` returns at once, the first buffer comes at about 280 ms, then about 550 ms
    /// of buffers of zeros before real sound, the "zeros" shape on every start. It does not stay
    /// ready after a stop: pauses of 3, 30 and 90 s gave the same late start (the same file).
    pub fn measured_headset() -> Device {
        Device {
            silent_after_play: Duration::from_millis(280),
            zeros_after_play: Duration::from_millis(280 + 550),
            stays_ready: Duration::ZERO,
            ..Device::bluetooth(Late::Zeros, Duration::ZERO)
        }
    }

    /// A Bluetooth headset whose real audio starts `late` after `play` is called, in `shape`:
    /// #645 measured 194 to 439 ms from key-down to recording. Opens as `built_in`; 16 kHz mono
    /// in 10 ms buffers. Slice 0 measured a real headset in the `Zeros` shape
    /// (docs/results/2026-12-08-headset-start.md); `measured_headset` is that headset, and this
    /// one stays for the tests that run every shape.
    pub fn bluetooth(shape: Late, late: Duration) -> Device {
        let mut device = Device {
            name: "headset".into(),
            rate: 16_000,
            buffer: 160,
            kind: InputKind::Bluetooth,
            play_blocks: Duration::ZERO,
            ..Device::built_in()
        };
        match shape {
            Late::Blocks => device.play_blocks = late,
            Late::Silent => device.silent_after_play = late,
            Late::Zeros => device.zeros_after_play = late,
        }
        device
    }
}

/// What a test sets up: the air every input hears, the inputs, and the default.
#[derive(Debug, Clone)]
pub struct Scenario {
    pub air: Clip,
    pub inputs: Vec<Device>,
    /// Index into `inputs`.
    pub default: usize,
    /// From the first key-down: the default becomes another input.
    pub default_changes: Vec<(Duration, usize)>,
    /// The cost of `inputs()` (2 to 8 ms, docs/results/2026-11-27-mic-choice-cost.md).
    pub list_takes: Duration,
    /// The lid is closed (clamshell on an external display): the built-in input is still
    /// listed, as on a Mac, but `lid_closed` says so (#645, AC-3).
    pub lid_closed: bool,
    /// From the first key-down: the lid read becomes closed (true) or open (false) (#723 AC-2).
    pub lid_changes: Vec<(Duration, bool)>,
}

impl Scenario {
    pub fn new(air: Clip, inputs: Vec<Device>) -> Scenario {
        Scenario {
            air,
            inputs,
            default: 0,
            default_changes: Vec::new(),
            list_takes: Duration::from_millis(5),
            lid_closed: false,
            lid_changes: Vec::new(),
        }
    }
}

/// A handle to one input: its index in the scenario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReplayDevice(pub usize);

/// One buffer as delivered, for a test to read where the first sample came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Delivery {
    pub device: usize,
    /// When the buffer arrived and when its first sample was heard, on the backend's clock.
    pub at_ns: u64,
    pub first_sample_ns: u64,
    /// Whether it carried only zeros.
    pub zeros: bool,
}

/// The made-up system's input. Clones share one world.
#[derive(Clone)]
pub struct ReplayBackend {
    world: Arc<World>,
}

impl fmt::Debug for ReplayBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReplayBackend")
            .field("now_ns", &self.now_ns())
            .finish()
    }
}

type Job = Box<dyn FnOnce() + Send>;

struct World {
    scenario: Scenario,
    now: AtomicU64,
    /// The last key-down on the clock, which the air and the gaps count from; `u64::MAX` before
    /// the first.
    origin: AtomicU64,
    /// The first key-down, which a device going away and a change of default count from.
    epoch: AtomicU64,
    gone: Mutex<Vec<bool>>,
    arrived: Mutex<Vec<bool>>,
    /// When each device was last stopped (a stream of it paused), for `stays_ready`.
    stopped: Mutex<Vec<Option<u64>>>,
    play_fails: Mutex<Vec<u32>>,
    open_fails: Mutex<Vec<u32>>,
    kinds: Mutex<HashMap<usize, InputKind>>,
    jobs: Mutex<VecDeque<Job>>,
    streams: Mutex<Vec<Weak<Slot>>>,
    deliveries: Mutex<Vec<Delivery>>,
    opens: AtomicU32,
    lists: AtomicU32,
    learns: AtomicU32,
    /// Jobs spawned so far, by name.
    spawned: Mutex<HashMap<&'static str, u32>>,
    /// What `watch` was given; told of each change of default and each device that goes away.
    watchers: Mutex<Vec<Arc<dyn Fn() + Send + Sync>>>,
    /// Which of the scenario's changes of default have happened.
    changed: Mutex<Vec<bool>>,
    /// Which inputs' format changes have happened.
    reformatted: Mutex<Vec<bool>>,
}

/// One open stream. The policy owns it through `ReplayStream`; the world only looks at it, so a
/// stream the policy dropped delivers nothing.
struct Slot {
    device: usize,
    on_audio: Mutex<OnAudio>,
    on_error: Mutex<OnError>,
    play: Mutex<Play>,
}

#[derive(Debug, Clone, Copy)]
enum Play {
    Paused,
    /// The next buffer starts at `next_ns` and is due a buffer later; before `zeros_until_ns`
    /// it carries zeros.
    Playing {
        next_ns: u64,
        zeros_until_ns: u64,
    },
    /// Its device went away.
    Dead,
}

/// A stream on a made-up input.
pub struct ReplayStream {
    slot: Arc<Slot>,
    world: Arc<World>,
}

impl fmt::Debug for ReplayStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReplayStream")
            .field("device", &self.slot.device)
            .finish()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn ns(d: Duration) -> u64 {
    d.as_nanos() as u64
}

impl World {
    fn now(&self) -> u64 {
        self.now.load(Ordering::SeqCst)
    }

    fn spend(&self, d: Duration) {
        self.now.fetch_add(ns(d), Ordering::SeqCst);
    }

    fn origin(&self) -> Option<u64> {
        let origin = self.origin.load(Ordering::SeqCst);
        (origin != u64::MAX).then_some(origin)
    }

    fn epoch(&self) -> Option<u64> {
        let epoch = self.epoch.load(Ordering::SeqCst);
        (epoch != u64::MAX).then_some(epoch)
    }

    fn period_ns(&self, device: usize) -> u64 {
        let d = &self.scenario.inputs[device];
        u64::from(d.buffer) * 1_000_000_000 / u64::from(self.format(device).0)
    }

    fn in_gap(&self, device: usize, from_ns: u64, to_ns: u64) -> bool {
        let Some(origin) = self.origin() else {
            return false;
        };
        self.scenario.inputs[device]
            .gaps
            .iter()
            .any(|&(at, length)| {
                let (start, end) = (origin + ns(at), origin + ns(at) + ns(length));
                from_ns < end && to_ns > start
            })
    }

    /// Whether the device is in the list now: connected, and not gone, or gone so recently that
    /// it lingers.
    fn listed(&self, device: usize) -> bool {
        if !lock(&self.arrived)[device] {
            return false;
        }
        if !lock(&self.gone)[device] {
            return true;
        }
        let input = &self.scenario.inputs[device];
        match (self.epoch(), input.gone_at) {
            (Some(epoch), Some(at)) => self.now() < epoch + ns(at) + ns(input.listed_after_gone),
            _ => false,
        }
    }

    /// The device's rate and channel count now, after any format change.
    fn format(&self, device: usize) -> (u32, u16) {
        let input = &self.scenario.inputs[device];
        match input.format_change {
            Some((_, rate, channels)) if lock(&self.reformatted)[device] => (rate, channels),
            _ => (input.rate, input.channels),
        }
    }

    fn live(&self) -> Vec<Arc<Slot>> {
        let mut streams = lock(&self.streams);
        streams.retain(|s| s.strong_count() > 0);
        streams.iter().filter_map(Weak::upgrade).collect()
    }
}

/// What happens next in the world.
enum Due {
    Buffer(Arc<Slot>),
    Gone(usize),
    /// The scenario's change of default at this index happens.
    DefaultChange(usize),
    /// The input connects.
    Arrives(usize),
    /// The input's format changes.
    Reformat(usize),
}

impl ReplayBackend {
    pub fn new(scenario: Scenario) -> ReplayBackend {
        let count = scenario.inputs.len();
        let changes = scenario.default_changes.len();
        let arrived = scenario
            .inputs
            .iter()
            .map(|d| d.arrives_at.is_none())
            .collect();
        let play_fails = scenario.inputs.iter().map(|d| d.play_fails).collect();
        let open_fails = scenario.inputs.iter().map(|d| d.open_fails).collect();
        ReplayBackend {
            world: Arc::new(World {
                scenario,
                // Not zero: the policy reads a first-buffer time of 0 as "none yet".
                now: AtomicU64::new(1_000_000_000),
                origin: AtomicU64::new(u64::MAX),
                epoch: AtomicU64::new(u64::MAX),
                gone: Mutex::new(vec![false; count]),
                arrived: Mutex::new(arrived),
                stopped: Mutex::new(vec![None; count]),
                play_fails: Mutex::new(play_fails),
                open_fails: Mutex::new(open_fails),
                kinds: Mutex::default(),
                jobs: Mutex::default(),
                streams: Mutex::default(),
                deliveries: Mutex::default(),
                opens: AtomicU32::new(0),
                lists: AtomicU32::new(0),
                learns: AtomicU32::new(0),
                spawned: Mutex::default(),
                watchers: Mutex::default(),
                changed: Mutex::new(vec![false; changes]),
                reformatted: Mutex::new(vec![false; count]),
            }),
        }
    }

    pub fn now_ns(&self) -> u64 {
        self.world.now()
    }

    /// The key goes down now: the clip's air and the gaps count from here, and from the first
    /// key-down, a device going away and the changes of default.
    pub fn key_down(&self) {
        let now = self.world.now();
        self.world.origin.store(now, Ordering::SeqCst);
        let _ =
            self.world
                .epoch
                .compare_exchange(u64::MAX, now, Ordering::SeqCst, Ordering::SeqCst);
    }

    /// Time since key-down.
    pub fn since_key_down(&self) -> Duration {
        let origin = self.world.origin().expect("the key went down");
        Duration::from_nanos(self.world.now() - origin)
    }

    /// Streams opened, device lists read and kinds asked of the system, so far.
    pub fn opens(&self) -> u32 {
        self.world.opens.load(Ordering::SeqCst)
    }

    pub fn lists(&self) -> u32 {
        self.world.lists.load(Ordering::SeqCst)
    }

    /// Jobs spawned so far with this name (the policy names its jobs `hyperme-mic-…`).
    pub fn spawned(&self, name: &str) -> u32 {
        lock(&self.world.spawned).get(name).copied().unwrap_or(0)
    }

    pub fn learns(&self) -> u32 {
        self.world.learns.load(Ordering::SeqCst)
    }

    /// Streams the policy still holds, and jobs not yet run.
    pub fn live_streams(&self) -> usize {
        self.world.live().len()
    }

    /// Streams playing now, on any device.
    pub fn playing(&self) -> usize {
        self.world
            .live()
            .iter()
            .filter(|s| matches!(*lock(&s.play), Play::Playing { .. }))
            .count()
    }

    /// Streams on `device` that are playing now: while one is, a headset is held in its call
    /// profile and the user's music drops to call quality (#723 AC-11).
    pub fn playing_on(&self, device: usize) -> usize {
        self.world
            .live()
            .iter()
            .filter(|s| s.device == device && matches!(*lock(&s.play), Play::Playing { .. }))
            .count()
    }

    pub fn pending_jobs(&self) -> usize {
        lock(&self.world.jobs).len()
    }

    /// Every buffer delivered so far, in order.
    pub fn deliveries(&self) -> Vec<Delivery> {
        lock(&self.world.deliveries).clone()
    }

    /// Moves the clock forward by `by`, running jobs and delivering what falls due.
    pub fn advance(&self, by: Duration) {
        let end = self.world.now() + ns(by);
        loop {
            self.run_jobs();
            // Everything due at this moment is delivered before the jobs it started run, as
            // the system's notifications of one change come together (#723 AC-6).
            while let Some((at, due)) = self.next_due() {
                if at > self.world.now() {
                    break;
                }
                self.fire(due);
                while let Some((at, due)) = self.next_due() {
                    if at > self.world.now() {
                        break;
                    }
                    self.fire(due);
                }
                self.run_jobs();
            }
            let now = self.world.now();
            if now >= end {
                return;
            }
            let next = self.next_due().map_or(end, |(at, _)| at.min(end));
            self.world.now.store(next.max(now), Ordering::SeqCst);
        }
    }

    fn run_jobs(&self) {
        loop {
            let job = lock(&self.world.jobs).pop_front();
            match job {
                Some(job) => job(),
                None => return,
            }
        }
    }

    /// The earliest thing due, and when.
    fn next_due(&self) -> Option<(u64, Due)> {
        let world = &self.world;
        let mut best: Option<(u64, Due)> = None;
        let mut consider = |at: u64, due: Due| {
            if best.as_ref().is_none_or(|(b, _)| at < *b) {
                best = Some((at, due));
            }
        };
        if let Some(origin) = world.epoch() {
            let gone = lock(&world.gone);
            for (i, d) in world.scenario.inputs.iter().enumerate() {
                if let (Some(at), false) = (d.gone_at, gone[i]) {
                    consider(origin + ns(at), Due::Gone(i));
                }
            }
            let arrived = lock(&world.arrived);
            for (i, d) in world.scenario.inputs.iter().enumerate() {
                if let (Some(at), false) = (d.arrives_at, arrived[i]) {
                    consider(origin + ns(at), Due::Arrives(i));
                }
            }
            let reformatted = lock(&world.reformatted);
            for (i, d) in world.scenario.inputs.iter().enumerate() {
                if let (Some((at, _, _)), false) = (d.format_change, reformatted[i]) {
                    consider(origin + ns(at), Due::Reformat(i));
                }
            }
            let changed = lock(&world.changed);
            for (i, &(at, _)) in world.scenario.default_changes.iter().enumerate() {
                if !changed[i] {
                    consider(origin + ns(at), Due::DefaultChange(i));
                }
            }
        }
        for slot in world.live() {
            if let Play::Playing { next_ns, .. } = *lock(&slot.play) {
                consider(
                    next_ns + world.period_ns(slot.device),
                    Due::Buffer(slot.clone()),
                );
            }
        }
        best
    }

    fn fire(&self, due: Due) {
        let world = &self.world;
        match due {
            Due::Gone(device) => {
                lock(&world.gone)[device] = true;
                for slot in world.live().into_iter().filter(|s| s.device == device) {
                    *lock(&slot.play) = Play::Dead;
                    (lock(&slot.on_error))(StreamError::Gone);
                }
                self.tell_watchers();
            }
            Due::DefaultChange(index) => {
                lock(&world.changed)[index] = true;
                self.tell_watchers();
            }
            Due::Arrives(device) => {
                lock(&world.arrived)[device] = true;
                self.tell_watchers();
            }
            Due::Reformat(device) => {
                lock(&world.reformatted)[device] = true;
                for slot in world.live().into_iter().filter(|s| s.device == device) {
                    *lock(&slot.play) = Play::Dead;
                    (lock(&slot.on_error))(StreamError::Lost);
                }
            }
            Due::Buffer(slot) => {
                let period = world.period_ns(slot.device);
                let Play::Playing {
                    next_ns,
                    zeros_until_ns,
                } = *lock(&slot.play)
                else {
                    return;
                };
                if let Play::Playing { next_ns: n, .. } = &mut *lock(&slot.play) {
                    *n = next_ns + period;
                }
                if world.in_gap(slot.device, next_ns, next_ns + period) {
                    return;
                }
                let zeros = next_ns < zeros_until_ns;
                let samples = self.air(slot.device, next_ns, zeros);
                lock(&world.deliveries).push(Delivery {
                    device: slot.device,
                    at_ns: next_ns + period,
                    first_sample_ns: next_ns,
                    zeros,
                });
                (lock(&slot.on_audio))(&samples);
            }
        }
    }

    /// Tells each watcher at once, as the system's notification does on its own thread: a
    /// watcher returns at once and leaves its work to a job (`InputBackend::watch`).
    fn tell_watchers(&self) {
        let watchers = lock(&self.world.watchers).clone();
        for watcher in watchers {
            watcher();
        }
    }

    /// One buffer of the air from `from_ns`, at the device's rate, copied to its channels.
    fn air(&self, index: usize, from_ns: u64, zeros: bool) -> Vec<f32> {
        let device = &self.world.scenario.inputs[index];
        let (rate, channels) = self.world.format(index);
        let origin = self.world.origin().unwrap_or(u64::MAX);
        let channels = usize::from(channels);
        let mut out = Vec::with_capacity(device.buffer as usize * channels);
        for k in 0..u64::from(device.buffer) {
            let t = from_ns + k * 1_000_000_000 / u64::from(rate);
            let value = if zeros {
                0.0
            } else {
                let since = t as f64 - origin as f64;
                self.world.scenario.air.at(since / 1e9)
            };
            out.extend(std::iter::repeat_n(value, channels));
        }
        out
    }

    fn default_now(&self) -> usize {
        let scenario = &self.world.scenario;
        let mut default = scenario.default;
        if let Some(origin) = self.world.epoch() {
            let now = self.world.now();
            for &(at, input) in &scenario.default_changes {
                if origin + ns(at) <= now {
                    default = input;
                }
            }
        }
        default
    }
}

impl InputBackend for ReplayBackend {
    type Device = ReplayDevice;
    type Id = usize;
    type Stream = ReplayStream;

    fn inputs(&self) -> Vec<Input<ReplayDevice>> {
        let world = &self.world;
        world.lists.fetch_add(1, Ordering::SeqCst);
        world.spend(world.scenario.list_takes);
        world
            .scenario
            .inputs
            .iter()
            .enumerate()
            .filter(|&(i, _)| world.listed(i))
            .map(|(i, d)| Input {
                name: d.name.clone(),
                device: ReplayDevice(i),
            })
            .collect()
    }

    /// As on a Mac: a device that went away stays the default while it is still listed; once
    /// it is not, the system's default moves to another listed input, or there is none (#723
    /// AC-9).
    fn default_input(&self) -> Option<ReplayDevice> {
        let default = self.default_now();
        let n = self.world.scenario.inputs.len();
        std::iter::once(default)
            .chain(0..n)
            .find(|&i| self.world.listed(i))
            .map(ReplayDevice)
    }

    fn name(&self, device: &ReplayDevice) -> String {
        self.world.scenario.inputs[device.0].name.clone()
    }

    fn id(&self, device: &ReplayDevice) -> Option<usize> {
        Some(device.0)
    }

    fn kind(&self, id: &usize) -> Option<InputKind> {
        lock(&self.world.kinds).get(id).copied()
    }

    fn learn(&self, device: &ReplayDevice) {
        let world = &self.world;
        world.learns.fetch_add(1, Ordering::SeqCst);
        let input = &world.scenario.inputs[device.0];
        world.spend(input.learn_takes);
        lock(&world.kinds).insert(device.0, input.kind);
    }

    fn open<F>(
        &self,
        device: &ReplayDevice,
        on_audio: F,
        on_error: OnError,
    ) -> Result<(ReplayStream, Format), String>
    where
        F: FnOnce(Format) -> OnAudio,
    {
        let world = &self.world;
        world.opens.fetch_add(1, Ordering::SeqCst);
        let input = &world.scenario.inputs[device.0];
        world.spend(input.open_takes);
        if lock(&world.gone)[device.0] {
            return Err("could not open the microphone: it went away".into());
        }
        {
            let mut fails = lock(&world.open_fails);
            if fails[device.0] > 0 {
                fails[device.0] -= 1;
                return Err("could not open the microphone".into());
            }
        }
        let (rate, channels) = world.format(device.0);
        let format = Format { rate, channels };
        let slot = Arc::new(Slot {
            device: device.0,
            on_audio: Mutex::new(on_audio(format)),
            on_error: Mutex::new(on_error),
            play: Mutex::new(Play::Paused),
        });
        lock(&world.streams).push(Arc::downgrade(&slot));
        let stream = ReplayStream {
            slot,
            world: world.clone(),
        };
        Ok((stream, format))
    }

    fn lid_closed(&self) -> bool {
        let scenario = &self.world.scenario;
        let mut closed = scenario.lid_closed;
        if let Some(origin) = self.world.epoch() {
            let now = self.world.now();
            for &(at, read) in &scenario.lid_changes {
                if origin + ns(at) <= now {
                    closed = read;
                }
            }
        }
        closed
    }

    fn watch(&self, changed: Arc<dyn Fn() + Send + Sync>) {
        lock(&self.world.watchers).push(changed);
    }

    fn clock(&self) -> Clock {
        let world = self.world.clone();
        Arc::new(move || world.now())
    }

    fn spawn(&self, name: &'static str, job: Box<dyn FnOnce() + Send>) -> bool {
        *lock(&self.world.spawned).entry(name).or_default() += 1;
        lock(&self.world.jobs).push_back(job);
        true
    }

    fn sleep(&self, wait: Duration) {
        self.world.spend(wait);
    }
}

impl InputStream for ReplayStream {
    fn play(&self) -> Result<(), String> {
        let world = &self.world;
        let input = &world.scenario.inputs[self.slot.device];
        if lock(&world.gone)[self.slot.device] {
            return Err("the device is gone".into());
        }
        {
            let mut fails = lock(&world.play_fails);
            if fails[self.slot.device] > 0 {
                fails[self.slot.device] -= 1;
                world.spend(input.play_fail_takes);
                return Err("the device did not start".into());
            }
        }
        let ready = lock(&world.stopped)[self.slot.device]
            .is_some_and(|stopped| world.now() - stopped < ns(input.stays_ready));
        let late = |d: Duration| if ready { 0 } else { ns(d) };
        world.spend(Duration::from_nanos(late(input.play_blocks)));
        let returned = world.now();
        *lock(&self.slot.play) = Play::Playing {
            next_ns: returned + late(input.silent_after_play),
            zeros_until_ns: returned + late(input.zeros_after_play),
        };
        Ok(())
    }

    fn pause(&self) -> Result<(), String> {
        let mut play = lock(&self.slot.play);
        if matches!(*play, Play::Playing { .. }) {
            lock(&self.world.stopped)[self.slot.device] = Some(self.world.now());
        }
        if !matches!(*play, Play::Dead) {
            *play = Play::Paused;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use hyperme_core::dictation::Event;
    use hyperme_core::microphones::{Moved, Preference, Silent};
    use hyperme_core::traits::Microphone;
    use tokio::sync::mpsc;

    use super::super::clips::{Clip, heard, heard_for, lost_lead, repeats};
    use super::super::{Capture, LastUsed, MicSettings};
    use super::*;

    const RATE: u32 = 24_000;
    const MS: Duration = Duration::from_millis(1);

    struct Rig {
        backend: ReplayBackend,
        mic: Capture<ReplayBackend>,
        events: mpsc::Receiver<Event>,
        air: Clip,
        /// What Settings shares with the microphone (#645).
        settings: MicSettings,
        /// What the microphone reports to Settings (#723 AC-6).
        last_used: LastUsed,
    }

    /// What one dictation delivered to the engine's channel.
    struct Dictation {
        pcm: Vec<i16>,
        /// When the first frame was sent, from key-down.
        first_frame: Option<Duration>,
        /// What the microphone said, as the first frame came, of its first sample's age (#1224).
        first_sample_ago: Option<Duration>,
        /// The kind it gave the trace at that same moment (#1224 AC-7).
        input_kind: Option<&'static str>,
    }

    impl Rig {
        fn new(scenario: Scenario) -> Rig {
            Rig::with_preference(scenario, Vec::new())
        }

        fn with_preference(scenario: Scenario, preferred: Vec<String>) -> Rig {
            let (tx, events) = mpsc::channel(1024);
            let air = scenario.air.clone();
            let backend = ReplayBackend::new(scenario);
            let settings = MicSettings {
                preference: Preference::new(preferred),
                ..MicSettings::default()
            };
            let last_used = LastUsed::default();
            let mic = Capture::with_backend(
                backend.clone(),
                tx,
                RATE,
                settings.clone(),
                last_used.clone(),
            );
            Rig {
                backend,
                mic,
                events,
                air,
                settings,
                last_used,
            }
        }

        /// As the app at launch: the stream built on its short-lived job, then a quiet second.
        fn prepared(scenario: Scenario) -> Rig {
            let rig = Rig::new(scenario);
            assert!(rig.mic.prepare(true));
            rig.backend.advance(Duration::from_secs(1));
            rig
        }

        /// Key-down, the clip's air until key-up, key-up.
        fn dictate(&mut self) -> Dictation {
            self.backend.key_down();
            self.mic.start().expect("the dictation starts");
            let mut pcm = Vec::new();
            let mut first_frame = None;
            let mut first_sample_ago = None;
            let mut input_kind = None;
            let key_up = Duration::from_millis(u64::from(self.air.key_up_ms));
            while self.backend.since_key_down() < key_up {
                self.backend.advance(MS);
                while let Ok(Event::Audio(frame)) = self.events.try_recv() {
                    if first_frame.is_none() {
                        first_frame = Some(self.backend.since_key_down());
                        input_kind = self.mic.input_kind();
                        first_sample_ago = self.mic.first_sample_ago();
                    }
                    pcm.extend(frame);
                }
            }
            self.mic.stop();
            while let Ok(Event::Audio(frame)) = self.events.try_recv() {
                pcm.extend(frame);
            }
            Dictation {
                pcm,
                first_frame,
                first_sample_ago,
                input_kind,
            }
        }

        /// When the first buffer of this dictation was heard, from key-down.
        fn first_sample(&self) -> Duration {
            let origin = self.backend.now_ns() - ns(self.backend.since_key_down());
            let first = self
                .backend
                .deliveries()
                .into_iter()
                .find(|d| d.first_sample_ns >= origin)
                .expect("a buffer came");
            Duration::from_nanos(first.first_sample_ns - origin)
        }
    }

    fn ms(d: Duration) -> u64 {
        d.as_millis() as u64
    }

    /// #645 AC-2 (this test pinned the fault for spec 671 AC-1; the fix changes it, under this
    /// name, to #645's criterion): the measured headset is the system's default and the Mac's
    /// own microphone is listed. The dictation records from the built-in microphone, whose first
    /// sound comes within the built-in budget (under 150 ms from key-down), so word 1 arrives
    /// whole even when it is spoken as the key goes down. The headset is never opened.
    #[test]
    fn late_start_first_words() {
        for clip in [Clip::name_first(), Clip::name_at_once()] {
            let mut scenario =
                Scenario::new(clip, vec![Device::built_in(), Device::measured_headset()]);
            scenario.default = 1;
            let mut rig = Rig::prepared(scenario);
            let dictation = rig.dictate();
            let lead = lost_lead(&dictation.pcm, RATE, &rig.air).expect("placed on the air");
            assert!(lead < Duration::from_millis(150), "first sound at {lead:?}");
            let word = rig.air.word(1).unwrap();
            // All of word 1 but the part spoken before the first sound, within the detector's
            // 20 ms window.
            let heard = ms(heard_for(&dictation.pcm, RATE, 1));
            let cut = ms(lead).saturating_sub(u64::from(word.start_ms));
            assert!(
                heard + 20 >= u64::from(word.length_ms) - cut,
                "word 1: {heard} of {} ms",
                word.length_ms
            );
            assert!(
                rig.backend.deliveries().iter().all(|d| d.device == 0),
                "the headset was opened"
            );
            assert_eq!(rig.backend.opens(), 1, "the headset was opened");
            assert_eq!(repeats(&dictation.pcm, RATE, &rig.air), Duration::ZERO);
        }
    }

    /// #645 AC-3: with no other microphone (a Mac mini or a desktop with only the headset), the
    /// headset is used as before: never silence. Its late start still costs the first words
    /// (spec 671's pin of the fault, kept for this case): with each shape 300 ms late, word 1 of
    /// `name-first` reaches the engine for less than half its length, word 1 of `name-at-once`
    /// for none of it, and the later words arrive.
    #[test]
    fn only_a_headset_records_with_its_late_start() {
        for shape in Late::ALL {
            let late = Device::bluetooth(shape, Duration::from_millis(300));
            let mut rig = Rig::prepared(Scenario::new(Clip::name_first(), vec![late.clone()]));
            let heard = heard_for(&rig.dictate().pcm, RATE, 1);
            assert!(heard < Duration::from_millis(150), "{shape:?}: {heard:?}");

            let mut rig = Rig::prepared(Scenario::new(Clip::name_at_once(), vec![late]));
            let dictation = rig.dictate();
            assert_eq!(
                heard_for(&dictation.pcm, RATE, 1),
                Duration::ZERO,
                "{shape:?}"
            );
            // The later words still arrive: the rig sees the loss, not a dead input.
            let third = ms(heard_for(&dictation.pcm, RATE, 3));
            assert!(third.abs_diff(300) <= 10, "{shape:?}: word 3 {third} ms");
        }
    }

    /// AC-2: with the built-in microphone prepared at launch, `start` opens no stream and reads
    /// no device list; the lost lead is the device's own 45 ms plus at most one 10 ms buffer,
    /// and the first frame is sent at most 20 ms after the first sample. Every word arrives,
    /// whole and at its level (design.md 2.4: sample conversion).
    #[test]
    fn a_prepared_start_adds_one_buffer_at_most() {
        let mut rig = Rig::prepared(Scenario::new(Clip::name_first(), vec![Device::built_in()]));
        let (opens, lists) = (rig.backend.opens(), rig.backend.lists());
        let dictation = rig.dictate();
        assert_eq!(
            (rig.backend.opens(), rig.backend.lists()),
            (opens, lists),
            "start opened a stream or read the device list"
        );
        let lead = lost_lead(&dictation.pcm, RATE, &rig.air).expect("placed on the air");
        assert!(ms(lead) <= 55, "lost lead {lead:?}");
        let after = dictation.first_frame.unwrap() - rig.first_sample();
        assert!(
            after <= Duration::from_millis(20),
            "first frame {after:?} after the sample"
        );
        for word in 1..=4 {
            let expected = rig.air.word(word).unwrap().length_ms;
            let got = ms(heard_for(&dictation.pcm, RATE, word));
            assert!(
                got.abs_diff(u64::from(expected)) <= 10,
                "word {word}: {got} ms"
            );
        }
        let peak = dictation
            .pcm
            .iter()
            .map(|s| s.unsigned_abs())
            .max()
            .unwrap();
        assert!((16_000..=16_800).contains(&peak), "level changed: {peak}");
        assert_eq!(repeats(&dictation.pcm, RATE, &rig.air), Duration::ZERO);
    }

    /// #1224 AC-4: the first sample the microphone reports at the first frame, on its own
    /// clock, lands on the rig's own first sample within 1 ms; the first frame comes 20 ms or
    /// more after it, so the frame's time overstates the start. Also when the prepared stream
    /// fails at key-down and the start builds another (review 1).
    #[test]
    fn the_reported_first_sample_matches_the_rig() {
        for play_fails in [0, 1] {
            let mut scenario = Scenario::new(Clip::name_first(), vec![Device::built_in()]);
            scenario.inputs[0].play_fails = play_fails;
            let mut rig = Rig::prepared(scenario);
            let dictation = rig.dictate();
            let frame = dictation.first_frame.expect("a frame came");
            let ago = dictation.first_sample_ago.unwrap_or_else(|| {
                panic!("no first sample was known, play fails {play_fails}");
            });
            let reported = frame - ago;
            let truth = rig.first_sample();
            assert!(
                reported.abs_diff(truth) <= Duration::from_millis(1),
                "reported {reported:?}, the rig {truth:?}, play fails {play_fails}"
            );
            assert!(
                frame - truth >= Duration::from_millis(20),
                "first frame {:?} after the sample, play fails {play_fails}",
                frame - truth
            );
        }
    }

    /// AC-2 and AC-3: the kind of a prepared input is learnt at launch, off key-down, and known
    /// at `start` from the cache; `start` never asks the system for it, prepared or not. An
    /// input first seen at key-down has no kind at that start; it is learnt once after the stop,
    /// by a job, and known at the next start.
    #[test]
    fn the_kind_is_read_off_key_down() {
        let mut rig = Rig::prepared(Scenario::new(Clip::name_first(), vec![Device::built_in()]));
        assert_eq!(rig.backend.learns(), 1);
        rig.backend.key_down();
        rig.mic.start().unwrap();
        assert_eq!(rig.backend.learns(), 1, "start asked the system");
        assert_eq!(rig.mic.kind(), Some(InputKind::BuiltIn));
        rig.mic.stop();

        let headset = Device::bluetooth(Late::Blocks, Duration::from_millis(300));
        let mut rig = Rig::new(Scenario::new(Clip::name_first(), vec![headset]));
        rig.backend.key_down();
        rig.mic.start().unwrap();
        assert_eq!(rig.backend.learns(), 0, "start asked the system");
        assert_eq!(rig.mic.kind(), None);
        rig.mic.stop();
        assert_eq!(
            rig.backend.learns(),
            0,
            "stop asked the system on its own thread"
        );
        rig.backend.advance(MS);
        assert_eq!(rig.backend.learns(), 1);
        rig.mic.start().unwrap();
        assert_eq!(rig.mic.kind(), Some(InputKind::Bluetooth));
        rig.mic.stop();
        rig.backend.advance(MS);
        assert_eq!(rig.backend.learns(), 1, "asked twice about one input");
    }

    /// #1224 AC-7 and AC-8: at the first frame the microphone gives the trace one of five words
    /// for its kind, from the cache: giving it opens nothing, reads no device list and asks the
    /// system for no kind. An input first seen at key-down gives none, and its word at the next
    /// dictation.
    #[test]
    fn the_trace_gets_the_kind_with_no_new_query() {
        let asked = |rig: &Rig| {
            let backend = &rig.backend;
            (backend.opens(), backend.lists(), backend.learns())
        };
        for (kind, word) in [
            (InputKind::BuiltIn, "built_in"),
            (InputKind::Display, "usb"),
            (InputKind::Usb, "usb"),
            (InputKind::Bluetooth, "bluetooth"),
            (InputKind::Virtual, "virtual"),
            (InputKind::Other, "other"),
        ] {
            let device = Device {
                kind,
                ..Device::built_in()
            };
            let mut rig = Rig::prepared(Scenario::new(Clip::name_first(), vec![device]));
            assert_eq!(rig.dictate().input_kind, Some(word), "{kind:?}");
            let before = asked(&rig);
            assert_eq!(rig.mic.input_kind(), Some(word));
            assert_eq!(asked(&rig), before, "{kind:?}: the kind asked the system");
        }

        let mut rig = Rig::new(Scenario::new(Clip::name_first(), vec![Device::built_in()]));
        assert_eq!(rig.dictate().input_kind, None);
        assert_eq!(rig.backend.learns(), 0, "the dictation asked the system");
        rig.backend.advance(MS);
        assert_eq!(rig.dictate().input_kind, Some("built_in"));
    }

    /// #1224 AC-7: the kind is the recording microphone's, not the system default's: with a
    /// headset as the default and the Mac's own microphone in its place, it is the Mac's.
    #[test]
    fn the_trace_gets_the_kind_of_the_microphone_that_records() {
        let mut rig = Rig::prepared(macbook_with_headset());
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(devices, [0], "the Mac's own microphone records");
        assert_eq!(dictation.input_kind, Some("built_in"));
    }

    /// #1224 AC-8: a start or stop holding the lock as the first frame comes means no kind,
    /// never a wait. A wait would hang this test.
    #[test]
    fn the_kind_never_waits_for_the_lock() {
        let rig = Rig::prepared(Scenario::new(Clip::name_first(), vec![Device::built_in()]));
        let held = rig.mic.core.lock();
        assert_eq!(rig.mic.input_kind(), None);
        drop(held);
        assert_eq!(rig.mic.input_kind(), Some("built_in"));
    }

    /// AC-3: with no prepared stream, `start` opens exactly one stream and pays for it: the lost
    /// lead is the device's 95 ms to open plus 45 ms to start, within one buffer.
    #[test]
    fn an_unprepared_start_pays_for_the_build() {
        let mut rig = Rig::new(Scenario::new(Clip::name_first(), vec![Device::built_in()]));
        let dictation = rig.dictate();
        assert_eq!(rig.backend.opens(), 1);
        let lead = ms(lost_lead(&dictation.pcm, RATE, &rig.air).unwrap());
        assert!((140..=150).contains(&lead), "lost lead {lead} ms");
    }

    /// AC-3: a launch-time build and a `start` open one stream between them, in either order.
    #[test]
    fn prepare_and_start_open_one_stream() {
        let scenario = Scenario::new(Clip::name_first(), vec![Device::built_in()]);
        let mut rig = Rig::prepared(scenario.clone());
        rig.dictate();
        assert_eq!(rig.backend.opens(), 1, "the build ran first");

        let mut rig = Rig::new(scenario);
        assert!(rig.mic.prepare(true));
        rig.dictate();
        assert_eq!(rig.backend.opens(), 1, "the start ran first");
    }

    /// AC-4: a drop-out loses its own stretch only; the words on both sides arrive, each once.
    #[test]
    fn a_gap_keeps_both_sides() {
        let device = Device {
            gaps: vec![(Duration::from_millis(600), Duration::from_millis(300))],
            ..Device::built_in()
        };
        let mut rig = Rig::prepared(Scenario::new(Clip::gap(), vec![device]));
        let dictation = rig.dictate();
        let words: Vec<usize> = heard(&dictation.pcm, RATE).iter().map(|h| h.word).collect();
        assert_eq!(words, vec![1, 2, 3]);
        assert_eq!(repeats(&dictation.pcm, RATE, &rig.air), Duration::ZERO);
    }

    /// AC-4: the first input goes away at 700 ms and the built-in becomes the default 120 ms
    /// later; capture goes on from it after at least one failed try, and no word that starts
    /// more than 300 ms after the first input went away is cut.
    /// #702 f2: the first input stays listed for a moment after it went away, as on a Mac, or
    /// leaves the list at once; the hand-over is the same either way.
    #[test]
    fn a_lost_device_hands_over() {
        for lingers in [Duration::ZERO, Duration::from_millis(500)] {
            let desk = Device {
                name: "desk".into(),
                kind: InputKind::Usb,
                gone_at: Some(Duration::from_millis(700)),
                listed_after_gone: lingers,
                ..Device::built_in()
            };
            let built_in = Device {
                play_fails: 1,
                ..Device::built_in()
            };
            let mut scenario = Scenario::new(Clip::switch(), vec![desk, built_in]);
            scenario.default_changes = vec![(Duration::from_millis(820), 1)];
            let mut rig = Rig::prepared(scenario);
            let dictation = rig.dictate();
            // The prepared stream, the failed try and the one that took over.
            assert_eq!(rig.backend.opens(), 3, "lingers {lingers:?}");
            assert!(rig.backend.deliveries().iter().any(|d| d.device == 1));
            let word = rig.air.word(4).unwrap();
            assert!(word.start_ms > 700 + 300);
            let got = ms(heard_for(&dictation.pcm, RATE, 4));
            assert!(
                got.abs_diff(u64::from(word.length_ms)) <= 10,
                "word 4: {got} ms, lingers {lingers:?}"
            );
            assert_eq!(repeats(&dictation.pcm, RATE, &rig.air), Duration::ZERO);
        }
    }

    /// #702 f2: the lost input is first in the user's order, still listed and still the default
    /// (the path a Mac takes for a moment after a device goes away). Capture moves to the other
    /// input, the lost one is not opened again, and the later words arrive whole, once.
    #[test]
    fn a_lost_device_that_lingers_is_not_chosen_again() {
        let desk = Device {
            name: "desk".into(),
            kind: InputKind::Usb,
            gone_at: Some(Duration::from_millis(700)),
            listed_after_gone: Duration::from_secs(5),
            ..Device::built_in()
        };
        let scenario = Scenario::new(Clip::switch(), vec![desk, Device::built_in()]);
        let mut rig = Rig::with_preference(scenario, vec!["desk".into()]);
        assert!(rig.mic.prepare(true));
        rig.backend.advance(Duration::from_secs(1));
        let dictation = rig.dictate();
        assert!(
            rig.backend
                .inputs()
                .iter()
                .any(|input| input.name == "desk"),
            "the lost input left the list"
        );
        // The prepared stream on the desk input, then the built-in one; the desk is not reopened.
        assert_eq!(rig.backend.opens(), 2);
        assert_eq!(rig.backend.deliveries().last().unwrap().device, 1);
        let word = rig.air.word(4).unwrap();
        let got = ms(heard_for(&dictation.pcm, RATE, 4));
        assert!(
            got.abs_diff(u64::from(word.length_ms)) <= 10,
            "word 4: {got} ms"
        );
        assert_eq!(repeats(&dictation.pcm, RATE, &rig.air), Duration::ZERO);
    }

    /// AC-5: two runs of one scenario deliver the same samples in the same order, on a made-up
    /// clock with no thread of its own.
    #[test]
    fn runs_are_identical() {
        let run = |lingers: Duration| {
            let desk = Device {
                gone_at: Some(Duration::from_millis(700)),
                listed_after_gone: lingers,
                ..Device::bluetooth(Late::Silent, Duration::from_millis(300))
            };
            let mut scenario = Scenario::new(Clip::switch(), vec![desk, Device::built_in()]);
            scenario.default_changes = vec![(Duration::from_millis(820), 1)];
            let mut rig = Rig::prepared(scenario);
            (rig.dictate().pcm, rig.backend.deliveries())
        };
        for lingers in [Duration::ZERO, Duration::from_millis(500)] {
            let (first, second) = (run(lingers), run(lingers));
            assert!(!first.0.is_empty());
            assert_eq!(first, second, "lingers {lingers:?}");
        }
    }

    /// Design.md 2.4: once the microphone is dropped the backend holds no stream and no job, so
    /// a stream cannot outlive it through its error callback.
    #[test]
    fn a_dropped_microphone_leaves_no_stream_or_job() {
        let device = Device {
            gone_at: Some(Duration::from_millis(100)),
            ..Device::built_in()
        };
        let mut rig = Rig::prepared(Scenario::new(Clip::name_first(), vec![device]));
        rig.backend.key_down();
        rig.mic.start().unwrap();
        let Rig { backend, mic, .. } = rig;
        drop(mic);
        backend.advance(Duration::from_millis(200));
        assert_eq!((backend.live_streams(), backend.pending_jobs()), (0, 0));
    }

    /// #221: a stream on the first preference is reused without reading the device list; when
    /// the default changes, a start with no preference builds on the new default.
    #[test]
    fn reuse_follows_the_choice() {
        let other = Device {
            name: "other".into(),
            ..Device::built_in()
        };
        let scenario = Scenario::new(Clip::name_first(), vec![Device::built_in(), other]);
        let mut rig = Rig::with_preference(scenario.clone(), vec!["other".into()]);
        assert!(rig.mic.prepare(true));
        rig.backend.advance(Duration::from_secs(1));
        let lists = rig.backend.lists();
        rig.dictate();
        assert_eq!((rig.backend.opens(), rig.backend.lists()), (1, lists));
        assert!(rig.backend.deliveries().iter().all(|d| d.device == 1));

        let mut scenario = scenario;
        scenario.default_changes = vec![(Duration::from_millis(10), 1)];
        let mut rig = Rig::prepared(scenario);
        rig.dictate();
        assert_eq!(rig.backend.opens(), 1);
        rig.backend.advance(Duration::from_millis(100));
        rig.dictate();
        assert_eq!(rig.backend.opens(), 2, "the new default was not built");
        assert_eq!(rig.backend.deliveries().last().unwrap().device, 1);
    }

    /// The inputs one dictation recorded from, in order of first buffer.
    fn recorded_from(rig: &mut Rig) -> (Dictation, Vec<usize>) {
        let before = rig.backend.deliveries().len();
        let dictation = rig.dictate();
        let mut devices: Vec<usize> = Vec::new();
        for d in &rig.backend.deliveries()[before..] {
            if !devices.contains(&d.device) {
                devices.push(d.device);
            }
        }
        (dictation, devices)
    }

    /// The Mac's own microphone (0) and the measured headset (1), the headset the default.
    fn macbook_with_headset() -> Scenario {
        let mut scenario = Scenario::new(
            Clip::name_first(),
            vec![Device::built_in(), Device::measured_headset()],
        );
        scenario.default = 1;
        scenario
    }

    /// #645 AC-3: with the lid closed (clamshell on an external display) the built-in input is
    /// still listed but never chosen: the headset records, late but not silent, and the later
    /// words arrive.
    #[test]
    fn a_closed_lid_records_from_the_headset() {
        let mut scenario = macbook_with_headset();
        scenario.lid_closed = true;
        let mut rig = Rig::prepared(scenario);
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(devices, vec![1]);
        let third = ms(heard_for(&dictation.pcm, RATE, 3));
        assert!(third.abs_diff(300) <= 10, "word 3 {third} ms");
        assert_eq!(rig.last_used.get().as_deref(), Some("headset"));
    }

    /// #645 AC-3, never silent (reviews of PR 720): when the Mac's own microphone does not
    /// start, kept from the last dictation and again once rebuilt, the dictation falls back to
    /// the headset: late, but the later words arrive, and Settings names the headset.
    #[test]
    fn a_built_in_microphone_that_does_not_start_falls_back_to_the_headset() {
        let mut scenario = macbook_with_headset();
        scenario.inputs[0].play_fails = 2;
        let mut rig = Rig::prepared(scenario);
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(devices, vec![1]);
        // The failed tries and the headset's own late start cost more of the lead; the last word
        // arrives whole.
        let last = ms(heard_for(&dictation.pcm, RATE, 4));
        assert!(
            last.abs_diff(u64::from(rig.air.word(4).unwrap().length_ms)) <= 10,
            "word 4 {last} ms"
        );
        assert_eq!(rig.last_used.get().as_deref(), Some("headset"));
    }

    /// #645 AC-3, never silent: a built-in microphone that does not open, or that opens fresh
    /// for this start and does not start, gives the headset for that dictation, and the next
    /// dictation tries the Mac's own microphone again.
    #[test]
    fn a_fresh_built_in_microphone_that_fails_falls_back_to_the_headset() {
        for (open_fails, play_fails) in [(1, 0), (0, 1)] {
            let mut scenario = macbook_with_headset();
            scenario.inputs[0].open_fails = open_fails;
            scenario.inputs[0].play_fails = play_fails;
            // Prepared on the headset with the switch off, so the start builds the built-in
            // microphone fresh once the switch is on.
            let mut rig = Rig::new(scenario);
            rig.settings.bluetooth.set(false);
            assert!(rig.mic.prepare(true));
            rig.backend.advance(Duration::from_secs(1));
            rig.settings.bluetooth.set(true);
            let (dictation, devices) = recorded_from(&mut rig);
            assert_eq!(
                devices,
                vec![1],
                "open fails {open_fails}, play fails {play_fails}"
            );
            assert!(
                !heard(&dictation.pcm, RATE).is_empty(),
                "a silent dictation"
            );
            assert_eq!(recorded_from(&mut rig).1, vec![0]);
        }
    }

    /// #645 AC-6: turning the switch off gives today's behaviour from the next dictation, with
    /// no restart, and on again gives the Mac's own microphone back. Settings is told which
    /// microphone each dictation used.
    #[test]
    fn the_switch_applies_from_the_next_dictation() {
        let mut rig = Rig::prepared(macbook_with_headset());
        assert_eq!(recorded_from(&mut rig).1, vec![0]);
        assert_eq!(rig.last_used.get().as_deref(), Some("built-in"));
        rig.settings.bluetooth.set(false);
        assert_eq!(recorded_from(&mut rig).1, vec![1]);
        assert_eq!(rig.last_used.get().as_deref(), Some("headset"));
        rig.settings.bluetooth.set(true);
        assert_eq!(recorded_from(&mut rig).1, vec![0]);
    }

    /// #645 AC-5 at the policy: a headset the user put first in the order is used, the switch
    /// on.
    #[test]
    fn a_preferred_headset_is_used() {
        let mut rig = Rig::with_preference(macbook_with_headset(), vec!["headset".into()]);
        assert!(rig.mic.prepare(true));
        rig.backend.advance(Duration::from_secs(1));
        assert_eq!(recorded_from(&mut rig).1, vec![1]);
    }

    /// #645 AC-7 and spec 671: a start never asks the system for a kind, so a headset whose
    /// kind is not learnt yet is used as before (late, never silent). Without the launch-time
    /// build nothing is learnt before the first start; the stop learns every input's kind and
    /// starts the watch, and the next dictation is on the Mac's own microphone.
    #[test]
    fn a_headset_of_unknown_kind_is_used_until_it_is_learnt() {
        let mut rig = Rig::new(macbook_with_headset());
        let learns = rig.backend.learns();
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(devices, vec![1]);
        assert_eq!(rig.backend.learns(), learns, "the start asked the system");
        assert!(
            !heard(&dictation.pcm, RATE).is_empty(),
            "a silent dictation"
        );
        rig.backend.advance(MS);
        assert_eq!(recorded_from(&mut rig).1, vec![0]);
    }

    /// #645 AC-7: a headset that connects between dictations, and becomes the default, is known
    /// by the next start through the watch, so that start is on the Mac's own microphone; when
    /// it drops, the next start follows the default back. With the switch off it is followed
    /// as the default, as before.
    #[test]
    fn a_headset_that_connects_between_dictations_is_followed() {
        for on in [true, false] {
            let mut headset = Device::measured_headset();
            headset.arrives_at = Some(Duration::from_millis(2_000));
            headset.gone_at = Some(Duration::from_millis(6_000));
            let mut scenario = Scenario::new(Clip::name_first(), vec![Device::built_in(), headset]);
            scenario.default_changes = vec![
                (Duration::from_millis(2_000), 1),
                (Duration::from_millis(6_000), 0),
            ];
            let mut rig = Rig::prepared(scenario);
            rig.settings.bluetooth.set(on);
            assert_eq!(recorded_from(&mut rig).1, vec![0], "before");
            // The headset connects at 2 s, while no dictation runs.
            rig.backend.advance(Duration::from_secs(1));
            let (dictation, devices) = recorded_from(&mut rig);
            assert_eq!(devices, vec![if on { 0 } else { 1 }], "switch on: {on}");
            if on {
                let lead = lost_lead(&dictation.pcm, RATE, &rig.air).unwrap();
                assert!(lead < Duration::from_millis(150), "first sound at {lead:?}");
            }
            // It drops at 6 s.
            rig.backend.advance(Duration::from_secs(3));
            assert_eq!(recorded_from(&mut rig).1, vec![0], "after, switch on: {on}");
        }
    }

    /// #645 AC-7: a dictation in progress is not switched mid-way. The headset connects and
    /// becomes the default at 500 ms, inside the dictation; the dictation stays on the Mac's own
    /// microphone, and with the switch off the next one is on the headset.
    #[test]
    fn a_dictation_is_not_switched_mid_way() {
        let mut headset = Device::measured_headset();
        headset.arrives_at = Some(Duration::from_millis(500));
        let mut scenario = Scenario::new(Clip::name_first(), vec![Device::built_in(), headset]);
        scenario.default_changes = vec![(Duration::from_millis(500), 1)];
        let mut rig = Rig::prepared(scenario);
        rig.settings.bluetooth.set(false);
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(devices, vec![0]);
        let words: Vec<usize> = heard(&dictation.pcm, RATE).iter().map(|h| h.word).collect();
        assert_eq!(words, vec![1, 2, 3, 4]);
        assert_eq!(recorded_from(&mut rig).1, vec![1]);
    }

    /// #702 f3: the measured headset does not stay ready after a stop
    /// (docs/results/2026-12-08-headset-start.md: pauses of 3, 30 and 90 s made no difference),
    /// so every start after any pause is late, a quick re-press too (none and 100 ms): about
    /// 830 ms of air lost, word 1 never heard.
    #[test]
    fn the_measured_headset_is_late_after_any_pause() {
        let mut rig = Rig::prepared(Scenario::new(
            Clip::name_first(),
            vec![Device::measured_headset()],
        ));
        for pause in [0, 100, 3_000, 30_000, 90_000] {
            rig.backend.advance(Duration::from_millis(pause));
            let dictation = rig.dictate();
            let lead = ms(lost_lead(&dictation.pcm, RATE, &rig.air).expect("placed on the air"));
            assert!(
                (830..=850).contains(&lead),
                "after {pause} ms: lost lead {lead} ms"
            );
            assert_eq!(heard_for(&dictation.pcm, RATE, 1), Duration::ZERO);
        }
    }

    /// #702 f3, the model: a device that stays ready for 10 s starts on time when the next
    /// start comes within 10 s of the last stop, and late after that. The first start is late.
    #[test]
    fn a_device_that_stays_ready_starts_on_time() {
        for shape in Late::ALL {
            let device = Device {
                stays_ready: Duration::from_secs(10),
                ..Device::bluetooth(shape, Duration::from_millis(300))
            };
            let mut rig = Rig::prepared(Scenario::new(Clip::name_first(), vec![device]));
            let lead = |rig: &mut Rig| {
                let dictation = rig.dictate();
                ms(lost_lead(&dictation.pcm, RATE, &rig.air).expect("placed on the air"))
            };
            let first = lead(&mut rig);
            assert!(
                (300..=310).contains(&first),
                "{shape:?}: first start {first} ms"
            );
            rig.backend.advance(Duration::from_secs(3));
            let ready = lead(&mut rig);
            assert!(ready <= 10, "{shape:?}: within 10 s, lost lead {ready} ms");
            rig.backend.advance(Duration::from_secs(30));
            let late = lead(&mut rig);
            assert!(
                (300..=310).contains(&late),
                "{shape:?}: after 30 s {late} ms"
            );
        }
    }

    /// A clip long enough to hear the headset after a fallback: word 5 ends at 2.1 s.
    fn long_clip() -> Clip {
        Clip::words(&[
            (1, 80, 300),
            (2, 480, 300),
            (3, 880, 300),
            (4, 1400, 300),
            (5, 1800, 300),
        ])
    }

    /// A built-in input that delivers only digital zeros: it hears nothing, as a closed lid's
    /// microphone does on recent Macs.
    fn deaf_built_in() -> Device {
        Device {
            zeros_after_play: Duration::from_secs(3_600),
            ..Device::built_in()
        }
    }

    /// #723 AC-2: the Mac's own microphone, chosen in place of the headset, hears nothing. The
    /// dictation leaves it for the headset within the same dictation, so the later words arrive,
    /// and the next dictation goes straight to the headset. When the system's inputs change, it
    /// is tried again.
    #[test]
    fn a_built_in_microphone_that_hears_nothing_is_left_for_the_headset() {
        let mut usb = Device::built_in();
        usb.name = "usb".into();
        usb.kind = InputKind::Usb;
        usb.arrives_at = Some(Duration::from_secs(10));
        let mut scenario = Scenario::new(
            long_clip(),
            vec![deaf_built_in(), Device::measured_headset(), usb],
        );
        scenario.default = 1;
        let mut rig = Rig::prepared(scenario);
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(devices, vec![0, 1], "left for the headset");
        let last = ms(heard_for(&dictation.pcm, RATE, 5));
        assert!(last.abs_diff(300) <= 10, "word 5 {last} ms");
        assert_eq!(rig.last_used.get().as_deref(), Some("headset"));
        rig.backend.advance(Duration::from_secs(1));
        assert_eq!(
            recorded_from(&mut rig).1,
            vec![1],
            "tried the deaf one again"
        );
        // A USB microphone connects at 10 s: the inputs changed, so the Mac's own is tried again.
        rig.backend.advance(Duration::from_secs(8));
        assert_eq!(recorded_from(&mut rig).1, vec![0, 1]);
    }

    /// #723 AC-2: a working built-in microphone, even in a quiet room, is never left: its noise
    /// floor is never digital zeros. The first word comes at 600 ms, so the first 300 ms after
    /// the start hear only the clip's quiet room (peak 0.01).
    #[test]
    fn a_quiet_room_is_not_taken_for_a_deaf_microphone() {
        let mut scenario = macbook_with_headset();
        scenario.air = Clip::words(&[(1, 600, 300), (2, 1_000, 300)]);
        let mut rig = Rig::prepared(scenario);
        for _ in 0..3 {
            assert_eq!(recorded_from(&mut rig).1, vec![0]);
        }
    }

    /// #723 AC-3: the headset in use goes away mid-dictation with the lid closed. The rescue
    /// moves to another input, never to the closed lid's microphone, which hears nothing.
    #[test]
    fn a_rescue_with_the_lid_closed_skips_the_closed_lids_microphone() {
        let mut headset = Device::measured_headset();
        headset.gone_at = Some(Duration::from_millis(1_400));
        headset.listed_after_gone = Duration::from_millis(500);
        let mut usb = Device::built_in();
        usb.name = "usb".into();
        usb.kind = InputKind::Usb;
        let mut scenario = Scenario::new(long_clip(), vec![Device::built_in(), headset, usb]);
        scenario.default = 1;
        scenario.lid_closed = true;
        let mut rig = Rig::prepared(scenario);
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(
            devices,
            vec![1, 2],
            "the rescue took the closed lid's microphone"
        );
        let last = ms(heard_for(&dictation.pcm, RATE, 5));
        assert!(last.abs_diff(300) <= 10, "word 5 {last} ms");
    }

    /// #723 AC-4 at the policy: in clamshell with a display that has a microphone, the display's
    /// microphone records in place of the headset, on time.
    #[test]
    fn a_closed_lid_with_a_display_records_from_the_display() {
        let mut display = Device::built_in();
        display.name = "display".into();
        display.kind = InputKind::Display;
        let mut scenario = macbook_with_headset();
        scenario.inputs.push(display);
        scenario.lid_closed = true;
        let mut rig = Rig::prepared(scenario);
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(devices, vec![2]);
        let lead = lost_lead(&dictation.pcm, RATE, &rig.air).unwrap();
        assert!(lead < Duration::from_millis(150), "first sound at {lead:?}");
    }

    /// #723 AC-9: the only microphone goes away mid-dictation. The capture neither panics nor
    /// hangs: the rescue gives up after its tries, holds no stream and leaves no job, and the
    /// next start reports the trouble instead of recording nothing.
    #[test]
    fn when_the_only_microphone_vanishes_the_rescue_gives_up() {
        let mut headset = Device::measured_headset();
        headset.gone_at = Some(Duration::from_millis(1_000));
        let mut rig = Rig::prepared(Scenario::new(long_clip(), vec![headset]));
        rig.dictate();
        rig.backend.advance(Duration::from_secs(2));
        assert_eq!(rig.backend.pending_jobs(), 0);
        assert_eq!(rig.backend.live_streams(), 0);
        rig.backend.key_down();
        let error = rig.mic.start().expect_err("a start with no microphone");
        assert_eq!(error.message, "no microphone found");
        rig.mic.stop();
        rig.backend.advance(Duration::from_secs(1));
        assert_eq!(rig.backend.pending_jobs(), 0);
    }

    /// #723 AC-10: the microphone's format changes mid-recording (48 kHz mono to 44.1 kHz
    /// stereo, as when another app changes it). The stream is opened again in the new format,
    /// and the later words arrive at their own length: no speed-up, no slow-down.
    #[test]
    fn a_format_change_mid_recording_reopens_in_the_new_format() {
        let mut built_in = Device::built_in();
        built_in.format_change = Some((Duration::from_millis(1_250), 44_100, 2));
        let mut rig = Rig::prepared(Scenario::new(long_clip(), vec![built_in]));
        let opens = rig.backend.opens();
        let dictation = rig.dictate();
        assert_eq!(rig.backend.opens(), opens + 1, "not opened again");
        for word in [4, 5] {
            let heard = ms(heard_for(&dictation.pcm, RATE, word));
            assert!(heard.abs_diff(300) <= 10, "word {word}: {heard} ms");
        }
        let words: Vec<usize> = heard(&dictation.pcm, RATE).iter().map(|h| h.word).collect();
        assert_eq!(words, vec![1, 2, 3, 4, 5]);
    }

    /// #723 AC-11: HyperMe never holds a headset in its call profile between dictations. With
    /// the redirect the headset is never started; with the switch off it plays only while the
    /// user dictates.
    #[test]
    fn no_headset_is_held_in_its_call_profile_between_dictations() {
        let mut rig = Rig::prepared(macbook_with_headset());
        for on in [true, false, true] {
            rig.settings.bluetooth.set(on);
            rig.backend.key_down();
            rig.mic.start().unwrap();
            rig.backend.advance(Duration::from_millis(500));
            assert_eq!(
                rig.backend.playing_on(1),
                usize::from(!on),
                "switch on: {on}"
            );
            rig.mic.stop();
            assert_eq!(
                rig.backend.playing_on(1),
                0,
                "after the stop, switch on: {on}"
            );
            rig.backend.advance(Duration::from_secs(5));
            assert_eq!(rig.backend.playing_on(1), 0, "between, switch on: {on}");
        }
    }

    /// #723 AC-11 (costly failure 3): after the stop nothing plays, so no headset is held in
    /// its call profile, in each case that builds a stream mid-dictation: a move away from a
    /// deaf microphone, a rescue with the lid closed, a format change; and a start stopped at
    /// once. Each fails if the stop skips its pause.
    #[test]
    fn nothing_plays_after_the_stop_in_any_bluetooth_case() {
        let deaf_move = {
            let mut scenario = Scenario::new(
                long_clip(),
                vec![deaf_built_in(), Device::measured_headset()],
            );
            scenario.default = 1;
            scenario
        };
        let lid_rescue = {
            let mut headset = Device::measured_headset();
            headset.gone_at = Some(Duration::from_millis(1_400));
            headset.listed_after_gone = Duration::from_millis(500);
            let mut usb = Device::built_in();
            usb.name = "usb".into();
            usb.kind = InputKind::Usb;
            let mut scenario = Scenario::new(long_clip(), vec![Device::built_in(), headset, usb]);
            scenario.default = 1;
            scenario.lid_closed = true;
            scenario
        };
        let format_change = {
            let mut built_in = Device::built_in();
            built_in.format_change = Some((Duration::from_millis(1_250), 44_100, 2));
            Scenario::new(long_clip(), vec![built_in])
        };
        let mut playing = Vec::new();
        for (case, scenario, devices) in [
            ("deaf move", deaf_move, vec![0, 1]),
            ("lid-closed rescue", lid_rescue, vec![1, 2]),
            ("format change", format_change, vec![0]),
        ] {
            let mut rig = Rig::prepared(scenario);
            assert_eq!(recorded_from(&mut rig).1, devices, "{case}");
            let after = rig.backend.playing();
            rig.backend.advance(Duration::from_secs(5));
            if (after, rig.backend.playing()) != (0, 0) {
                playing.push(case);
            }
        }
        let mut rig = Rig::prepared(macbook_with_headset());
        rig.settings.bluetooth.set(false);
        rig.backend.key_down();
        rig.mic.start().unwrap();
        assert_eq!(rig.backend.playing_on(1), 1, "the headset records");
        rig.mic.stop();
        let after = rig.backend.playing();
        rig.backend.advance(Duration::from_secs(5));
        if (after, rig.backend.playing()) != (0, 0) {
            playing.push("a start stopped at once");
        }
        assert!(
            playing.is_empty(),
            "still playing after the stop: {playing:?}"
        );
    }

    /// #723 AC-2: a microphone the user picked by name is never left, even when it gives only
    /// digital zeros, and never skipped on a later dictation: the silence check is only for a
    /// microphone HyperMe chose in place of the headset.
    #[test]
    fn a_microphone_picked_by_name_is_never_left_for_silence() {
        // First preference (its kept stream is reused), and second behind one that is not
        // connected (it goes through the choice of a listed input).
        for preferred in [vec!["built-in"], vec!["desk", "built-in"]] {
            let mut scenario = Scenario::new(
                long_clip(),
                vec![deaf_built_in(), Device::measured_headset()],
            );
            scenario.default = 1;
            let preferred: Vec<String> = preferred.into_iter().map(String::from).collect();
            let mut rig = Rig::with_preference(scenario, preferred.clone());
            assert!(rig.mic.prepare(true));
            rig.backend.advance(Duration::from_secs(1));
            let opens = rig.backend.opens();
            for dictation in 1..=3 {
                assert_eq!(
                    recorded_from(&mut rig).1,
                    vec![0],
                    "{preferred:?}, dictation {dictation}"
                );
            }
            assert_eq!(
                rig.last_used.take_moved(),
                None,
                "{preferred:?}: told of a move"
            );
            // Never listened to: a move would reopen it by name, so the device alone cannot
            // tell.
            assert_eq!(rig.backend.spawned("hyperme-mic-deaf"), 0, "{preferred:?}");
            assert_eq!(rig.backend.opens(), opens, "{preferred:?}: opened again");
        }
    }

    /// #723 AC-2, the rule's false positives written down (the owner's decision is #832): a
    /// chosen microphone whose input volume is at 0 gives digital zeros, and is left for the
    /// headset as a deaf one is.
    #[test]
    fn a_microphone_at_input_volume_zero_is_left_as_deaf() {
        let mut at_zero = Device::built_in();
        at_zero.zeros_after_play = Duration::from_secs(3_600);
        let mut scenario = Scenario::new(long_clip(), vec![at_zero, Device::measured_headset()]);
        scenario.default = 1;
        let mut rig = Rig::prepared(scenario);
        assert_eq!(recorded_from(&mut rig).1, vec![0, 1]);
        assert_eq!(recorded_from(&mut rig).1, vec![1], "skipped after");
    }

    /// #723 AC-2, the window's edge: a chosen microphone that starts with digital zeros (a
    /// display's microphone opening, say) keeps the dictation when sound comes inside the
    /// 300 ms window (290 ms of zeros), and is left when the zeros fill it (300 ms).
    #[test]
    fn leading_zeros_inside_the_window_keep_the_microphone() {
        for (zeros_ms, devices) in [(290, vec![0]), (300, vec![0, 1])] {
            let mut starts_late = Device::built_in();
            starts_late.zeros_after_play = Duration::from_millis(zeros_ms);
            let mut scenario =
                Scenario::new(long_clip(), vec![starts_late, Device::measured_headset()]);
            scenario.default = 1;
            let mut rig = Rig::prepared(scenario);
            assert_eq!(recorded_from(&mut rig).1, devices, "{zeros_ms} ms of zeros");
        }
    }

    /// #723 AC-6: a burst of system notifications (a headset connects and becomes the default in
    /// the same moment) runs one learning pass, not one per notification.
    #[test]
    fn a_burst_of_changes_learns_once() {
        let mut headset = Device::measured_headset();
        headset.arrives_at = Some(Duration::from_millis(2_000));
        let mut scenario = Scenario::new(Clip::name_first(), vec![Device::built_in(), headset]);
        scenario.default_changes = vec![(Duration::from_millis(2_000), 1)];
        let mut rig = Rig::prepared(scenario);
        rig.dictate();
        rig.backend.advance(Duration::from_millis(100));
        let (lists, jobs) = (
            rig.backend.lists(),
            rig.backend.spawned("hyperme-mic-learn"),
        );
        rig.backend.advance(Duration::from_secs(1));
        assert_eq!(
            rig.backend.lists() - lists,
            1,
            "one device list for the whole burst"
        );
        assert_eq!(
            rig.backend.spawned("hyperme-mic-learn") - jobs,
            1,
            "one learning job for the whole burst"
        );
        assert_eq!(recorded_from(&mut rig).1, vec![0]);
    }

    /// #723 AC-12: key-down to recording (the start returns) and to the first sound heard, for
    /// each Bluetooth case, on the rig's modelled costs (opening 95 ms, `play` 45 ms on the Mac's
    /// own microphone, the measured headset's 830 ms late start, a 5 ms device list). The numbers
    /// in docs/results/2026-12-10-bluetooth-cases-keydown.md are this test's output
    /// (`cargo test -p hyperme-platform key_down_to_recording_in_each_bluetooth_case -- --nocapture`).
    #[test]
    fn key_down_to_recording_in_each_bluetooth_case() {
        let display = || Device {
            name: "display".into(),
            kind: InputKind::Display,
            ..Device::built_in()
        };
        let cases: Vec<(&str, Scenario, bool, u64, u64)> = vec![
            (
                "redirect, stream kept",
                macbook_with_headset(),
                true,
                45,
                45,
            ),
            (
                "redirect, first start",
                macbook_with_headset(),
                false,
                145,
                145,
            ),
            (
                "display in clamshell",
                {
                    let mut s = macbook_with_headset();
                    s.inputs.push(display());
                    s.lid_closed = true;
                    s
                },
                true,
                45,
                45,
            ),
            (
                "headset in clamshell",
                {
                    let mut s = macbook_with_headset();
                    s.lid_closed = true;
                    s
                },
                true,
                5,
                835,
            ),
            (
                "deaf built-in, then headset",
                {
                    let mut s = macbook_with_headset();
                    s.air = long_clip();
                    s.inputs[0] = deaf_built_in();
                    s
                },
                true,
                45,
                1_275,
            ),
        ];
        println!("case | key-down to recording (ms) | key-down to first sound (ms)");
        for (name, scenario, prepared, recording, sound) in cases {
            let mut rig = if prepared {
                Rig::prepared(scenario)
            } else {
                // Kinds learnt, as after launch, but no stream built yet.
                let rig = Rig::new(scenario);
                for i in 0..2 {
                    rig.backend.learn(&ReplayDevice(i));
                }
                rig
            };
            rig.backend.key_down();
            let origin = rig.backend.now_ns();
            rig.mic.start().expect("the dictation starts");
            let started = ms(rig.backend.since_key_down());
            rig.backend.advance(Duration::from_millis(2_300));
            rig.mic.stop();
            // The first buffer that carried sound, as heard, from key-down.
            let first = rig
                .backend
                .deliveries()
                .into_iter()
                .find(|d| d.first_sample_ns >= origin && !d.zeros)
                .expect("a sound came");
            let first = ms(Duration::from_nanos(first.first_sample_ns - origin));
            println!("{name} | {started} | {first}");
            assert!(
                started.abs_diff(recording) <= 10,
                "{name}: recording at {started} ms"
            );
            assert!(
                first.abs_diff(sound) <= 30,
                "{name}: first sound at {first} ms"
            );
        }
    }

    /// #723 AC-2: a microphone found deaf is tried again once the lid read changes (here the
    /// lid is closed and opened again between dictations), not only when the inputs change.
    #[test]
    fn a_deaf_microphone_is_tried_again_after_the_lid_changes() {
        let mut scenario = macbook_with_headset();
        scenario.air = long_clip();
        scenario.inputs[0] = deaf_built_in();
        scenario.lid_changes = vec![
            (Duration::from_secs(4), true),
            (Duration::from_secs(8), false),
        ];
        let mut rig = Rig::prepared(scenario);
        assert_eq!(recorded_from(&mut rig).1, vec![0, 1]);
        rig.backend.advance(Duration::from_millis(500));
        assert_eq!(recorded_from(&mut rig).1, vec![1], "the deaf one again");
        // The lid closes at 4 s: the headset, as with any closed lid.
        rig.backend.advance(Duration::from_millis(1_500));
        assert_eq!(recorded_from(&mut rig).1, vec![1]);
        // It opens at 8 s: the Mac's own microphone is tried again.
        rig.backend.advance(Duration::from_secs(2));
        assert_eq!(recorded_from(&mut rig).1, vec![0, 1]);
    }

    /// Review 1 of PR 824: the Mac's own microphone, kept from launch, fails to start; by the
    /// time it has failed the lid has closed, so the rebuild lands on the headset. The headset is
    /// not a redirect, so it is not listened to for silence: its own zeros at the start must not
    /// send the dictation to a second headset stream (#723 AC-2).
    #[test]
    fn a_rebuild_onto_the_headset_is_not_listened_to() {
        let mut scenario = macbook_with_headset();
        scenario.air = long_clip();
        scenario.inputs[0].play_fails = 1;
        scenario.inputs[0].play_fail_takes = Duration::from_millis(200);
        scenario.lid_changes = vec![(Duration::from_millis(100), true)];
        let mut rig = Rig::prepared(scenario);
        let opens = rig.backend.opens();
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(devices, vec![1]);
        assert_eq!(
            rig.backend.spawned("hyperme-mic-deaf"),
            0,
            "the headset was listened to"
        );
        assert_eq!(
            rig.backend.opens(),
            opens + 1,
            "the headset was opened twice"
        );
        let last = ms(heard_for(&dictation.pcm, RATE, 5));
        assert!(last.abs_diff(300) <= 10, "word 5 {last} ms");
    }

    /// #723 AC-3, its second half (review 2 of PR 824): the headset goes away mid-dictation with
    /// the lid read closed, and the closed lid's microphone is the only input left. The rescue
    /// takes it rather than nothing: a lid read that is wrong (unknown counts as closed) must
    /// not cost the rest of the dictation.
    #[test]
    fn a_rescue_with_only_the_closed_lids_microphone_left_takes_it() {
        let mut headset = Device::measured_headset();
        headset.gone_at = Some(Duration::from_millis(1_400));
        headset.listed_after_gone = Duration::from_millis(500);
        let mut scenario = Scenario::new(long_clip(), vec![Device::built_in(), headset]);
        scenario.default = 1;
        scenario.lid_closed = true;
        let mut rig = Rig::prepared(scenario);
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(devices, vec![1, 0]);
        let last = ms(heard_for(&dictation.pcm, RATE, 5));
        assert!(last.abs_diff(300) <= 10, "word 5 {last} ms");
    }

    /// #723 AC-4, its "or deaf" leg: the Mac's own microphone hears nothing and a display has
    /// one: the dictation moves to the display, on time, not to the headset.
    #[test]
    fn a_deaf_built_in_microphone_gives_way_to_the_display() {
        let display = Device {
            name: "display".into(),
            kind: InputKind::Display,
            ..Device::built_in()
        };
        let mut scenario = macbook_with_headset();
        scenario.air = long_clip();
        scenario.inputs[0] = deaf_built_in();
        scenario.inputs.push(display);
        let mut rig = Rig::prepared(scenario);
        let (dictation, devices) = recorded_from(&mut rig);
        assert_eq!(devices, vec![0, 2]);
        let words: Vec<usize> = heard(&dictation.pcm, RATE).iter().map(|h| h.word).collect();
        assert_eq!(words, vec![2, 3, 4, 5]);
        assert_eq!(
            rig.last_used.take_moved(),
            Some(Moved {
                from: Silent::Mac,
                to: "display".into(),
                skipped: false
            })
        );
        assert_eq!(recorded_from(&mut rig).1, vec![2]);
    }

    /// #723, #832: after a move, a dictation that never passes over the silent microphone says
    /// nothing, however the next choice is made: a microphone the user picked by name, or the
    /// switch off. The line is true only when this dictation moved or skipped.
    #[test]
    fn after_a_move_a_choice_that_skips_nothing_says_nothing() {
        for case in ["picked by name", "switch off"] {
            let mut scenario = macbook_with_headset();
            scenario.air = long_clip();
            scenario.inputs[0] = deaf_built_in();
            let mut rig = Rig::prepared(scenario);
            recorded_from(&mut rig);
            assert!(rig.last_used.take_moved().is_some(), "{case}: the move");
            match case {
                "picked by name" => rig.settings.preference.set(vec!["headset".into()]),
                _ => rig.settings.bluetooth.set(false),
            }
            assert_eq!(recorded_from(&mut rig).1, vec![1], "{case}");
            assert_eq!(rig.last_used.take_moved(), None, "{case}: told a skip");
        }
    }

    /// #723, the owner's answer on #832: a dictation that moved away from a silent microphone
    /// says so once on its closing line; the first later dictation that skips it says so once
    /// more; then nothing. A normal dictation says nothing.
    #[test]
    fn a_move_away_from_silence_is_told_once_and_the_first_skip_once() {
        let mut scenario = macbook_with_headset();
        scenario.air = long_clip();
        scenario.inputs[0] = deaf_built_in();
        let mut rig = Rig::prepared(scenario);
        let told = |rig: &mut Rig| {
            recorded_from(rig);
            rig.last_used.take_moved()
        };
        let moved = |skipped| {
            Some(Moved {
                from: Silent::Mac,
                to: "headset".into(),
                skipped,
            })
        };
        assert_eq!(told(&mut rig), moved(false), "the move");
        assert_eq!(told(&mut rig), moved(true), "the first skip");
        assert_eq!(told(&mut rig), None, "a later skip");
        let mut normal = Rig::prepared(macbook_with_headset());
        assert_eq!(told(&mut normal), None, "a normal dictation");
    }
}
