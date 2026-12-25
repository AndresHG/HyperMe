//! The streams of a meeting (specs/1293-meetings, R-7, R-16, 6.5): the microphone and the sound of
//! the other apps, each handed on as mono at [`RATE`] with the moment of its first sample.
//!
//! **The costly failure is a stream that stays open.** Three kinds of threads, so that no call of
//! the system's can keep one:
//! - **One owner for each stream** starts it, which may take 90 seconds, waits until nobody wants
//!   it, and closes it. Only owners call the system about streams, and never with the lock held.
//! - **One keeper**, while anything is open or being opened: it looks at the deadlines, takes the
//!   sound out of the queues and hands it on. It makes no call of the system's but the clock.
//! - The system's **audio thread** only writes numbers into a [`queue`] made beforehand.
//!
//! The system's calls sit behind [`Devices`], so tests run on a script; macOS's are in `macos`.

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use hyperme_core::audio::Resampler;
use hyperme_core::call_sense::At;
use hyperme_core::meeting::{MeetingNo, Session, Side};
use hyperme_core::meeting_reader::RATE;
use hyperme_core::meeting_recorder::{Lease, MeetingCapture, News, What, length_of, samples_in};

/// How often the keeper looks.
const EVERY: Duration = Duration::from_millis(100);
/// How much sound a queue holds: 20 times what waits in it when all is well.
const HELD: Duration = Duration::from_secs(2);
/// How many blocks it holds. The smallest that Core Audio gives are of some 64 frames.
const BLOCKS: usize = 4096;
/// Blocks further apart than this are not one piece. It is what the files allow too.
const SLACK: Duration = Duration::from_millis(50);
/// The user's own side is silent from this long before a dictation's key-down. It is also how long
/// that side waits in its queue, so that this much can still be made silent.
const LEAD: Duration = Duration::from_millis(200);
/// And until this long after its end: a microphone gives its sound late, a Bluetooth one more.
const TAIL: Duration = Duration::from_millis(300);
/// How long dropping the capture waits for its streams to close.
const TO_CLOSE: Duration = Duration::from_secs(2);

/// Says that a stream gives no more: its device went, or its rate changed. For any thread.
#[derive(Debug, Clone, Default)]
pub struct Ended(Arc<AtomicBool>);

impl Ended {
    pub fn set(&self) {
        self.0.store(true, Ordering::Release);
    }

    fn is_set(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// When a block came, and how many frames it has.
#[derive(Default)]
struct Block {
    came: AtomicU64,
    frames: AtomicUsize,
}

/// One writer, one reader, no lock. The counts only grow; a place is a count modulo the length.
struct Ring {
    samples: Vec<AtomicU32>,
    samples_in: AtomicUsize,
    samples_out: AtomicUsize,
    blocks: Vec<Block>,
    blocks_in: AtomicUsize,
    blocks_out: AtomicUsize,
    ended: Ended,
}

/// A queue for a stream of `rate` frames a second. When it is full the stream has [`Ended`]: what
/// it holds is handed on, the side is told as lost, and the hole is a gap like any other.
pub fn queue(rate: u32, ended: &Ended) -> (Feed, Ear) {
    let rate = rate.max(1);
    let samples = rate as usize * HELD.as_secs() as usize;
    let ring = Arc::new(Ring {
        samples: (0..samples).map(|_| AtomicU32::new(0)).collect(),
        samples_in: AtomicUsize::new(0),
        samples_out: AtomicUsize::new(0),
        blocks: (0..BLOCKS).map(|_| Block::default()).collect(),
        blocks_in: AtomicUsize::new(0),
        blocks_out: AtomicUsize::new(0),
        ended: ended.clone(),
    });
    let ear = Ear {
        ring: Arc::clone(&ring),
        rate,
        block: Vec::new(),
    };
    (Feed(ring), ear)
}

/// The audio thread's end of a [`queue`].
pub struct Feed(Arc<Ring>);

impl fmt::Debug for Feed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Feed")
    }
}

impl Feed {
    /// Takes a block that has just come, `channels` samples to a frame. For the audio thread: it
    /// allocates nothing and waits for nothing. One thread at a time.
    pub fn put(&self, came: At, data: &[f32], channels: usize) {
        let ring = &*self.0;
        let channels = channels.max(1);
        let frames = data.len() / channels;
        if frames == 0 || ring.ended.is_set() {
            return;
        }
        let samples_in = ring.samples_in.load(Ordering::Relaxed);
        let blocks_in = ring.blocks_in.load(Ordering::Relaxed);
        let waiting = samples_in.wrapping_sub(ring.samples_out.load(Ordering::Acquire));
        let blocks = blocks_in.wrapping_sub(ring.blocks_out.load(Ordering::Acquire));
        if waiting + frames > ring.samples.len() || blocks == ring.blocks.len() {
            ring.ended.set();
            return;
        }
        for (i, frame) in data.chunks_exact(channels).enumerate() {
            let mono = frame.iter().sum::<f32>() / channels as f32;
            ring.samples[(samples_in + i) % ring.samples.len()]
                .store(mono.to_bits(), Ordering::Relaxed);
        }
        let block = &ring.blocks[blocks_in % ring.blocks.len()];
        block.came.store(came.as_nanos() as u64, Ordering::Relaxed);
        block.frames.store(frames, Ordering::Relaxed);
        ring.samples_in
            .store(samples_in + frames, Ordering::Relaxed);
        // Last: whoever sees this block sees all that is written above.
        ring.blocks_in.store(blocks_in + 1, Ordering::Release);
    }
}

/// The keeper's end of a [`queue`].
pub struct Ear {
    ring: Arc<Ring>,
    rate: u32,
    block: Vec<f32>,
}

impl fmt::Debug for Ear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ear")
            .field("rate", &self.rate)
            .finish_non_exhaustive()
    }
}

impl Ear {
    /// Puts the next block that came by `until` in `self.block`, and says when it began.
    fn next(&mut self, until: Option<At>) -> Option<At> {
        let ring = &*self.ring;
        let blocks_out = ring.blocks_out.load(Ordering::Relaxed);
        if blocks_out == ring.blocks_in.load(Ordering::Acquire) {
            return None;
        }
        let block = &ring.blocks[blocks_out % ring.blocks.len()];
        let came = At::from_nanos(block.came.load(Ordering::Relaxed));
        if until.is_some_and(|until| came > until) {
            return None;
        }
        let frames = block.frames.load(Ordering::Relaxed);
        let samples_out = ring.samples_out.load(Ordering::Relaxed);
        self.block.clear();
        self.block.extend((0..frames).map(|i| {
            let sample = &ring.samples[(samples_out + i) % ring.samples.len()];
            f32::from_bits(sample.load(Ordering::Relaxed))
        }));
        ring.samples_out
            .store(samples_out + frames, Ordering::Release);
        ring.blocks_out.store(blocks_out + 1, Ordering::Release);
        let length = frames as u64 * 1_000_000_000 / u64::from(self.rate);
        Some(came.saturating_sub(Duration::from_nanos(length)))
    }
}

/// When the user dictates (R-23). The dictation holds one clone and the capture another; both
/// calls only write down a moment of the capture's clock.
#[derive(Debug, Clone, Default)]
pub struct Dictating(Arc<Mutex<Vec<(At, Option<At>)>>>);

impl Dictating {
    fn times(&self) -> MutexGuard<'_, Vec<(At, Option<At>)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Key-down.
    pub fn start(&self, at: At) {
        let mut times = self.times();
        // Nothing waits in a queue for this long.
        times.retain(|(_, end)| end.is_none_or(|end| end + Duration::from_secs(60) > at));
        if times.last().is_none_or(|(_, end)| end.is_some()) {
            times.push((at, None));
        }
    }

    pub fn end(&self, at: At) {
        if let Some((_, end @ None)) = self.times().last_mut() {
            *end = Some(at);
        }
    }

    /// Makes what was said in a dictation silent, in a piece that begins at `from`.
    fn silence(&self, from: At, pcm: &mut [i16]) {
        let place = |at: At| {
            let samples = samples_in(at.saturating_sub(from));
            usize::try_from(samples).map_or(pcm.len(), |samples| samples.min(pcm.len()))
        };
        let silent: Vec<_> = self
            .times()
            .iter()
            .map(|&(start, end)| {
                let to = end.map_or(pcm.len(), |end| place(end + TAIL));
                place(start.saturating_sub(LEAD)).min(to)..to
            })
            .collect();
        for range in silent {
            pcm[range].fill(0);
        }
    }
}

/// Why a stream did not open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoStream {
    /// The system refuses the microphone.
    Refused,
    Failed(String),
}

/// The system's calls about streams.
pub trait Devices: Send + Sync + 'static {
    /// Closes the stream when dropped, on the thread that started it.
    type Stream;

    /// The clock of the whole meeting. It must not wait.
    fn now(&self) -> At;
    /// Opens the stream of a side and starts it. This may take as long as it wants. `ended` is to
    /// be set once the stream cannot go on as it was opened.
    fn start(&self, side: Side, ended: &Ended) -> Result<(Self::Stream, Ear), NoStream>;
}

/// A stream that is open.
struct Listening {
    ear: Ear,
    ended: Ended,
    resampler: Resampler,
}

impl Listening {
    /// What came by `until`, or all of it, in as few pieces as it has no holes.
    fn pieces(&mut self, until: Option<At>) -> Vec<(At, Vec<i16>)> {
        let mut pieces: Vec<(At, Vec<i16>)> = Vec::new();
        while let Some(from) = self.ear.next(until) {
            let joins = pieces
                .last()
                .is_some_and(|(at, pcm)| from.abs_diff(*at + length_of(pcm.len() as u64)) <= SLACK);
            if !joins {
                pieces.push((from, Vec::new()));
            }
            if let Some((_, pcm)) = pieces.last_mut() {
                self.resampler.push(&self.ear.block, pcm);
            }
        }
        pieces.retain(|(_, pcm)| !pcm.is_empty());
        pieces
    }
}

/// The last start of a side.
struct Start {
    number: u64,
    /// `None` until the system answers.
    listening: Option<Listening>,
}

#[derive(Default)]
struct Call {
    lease: Lease,
    sides: BTreeMap<Side, Start>,
}

impl Call {
    fn has(&self, side: Side, number: u64) -> bool {
        self.sides.get(&side).is_some_and(|s| s.number == number)
    }
}

#[derive(Default)]
struct State {
    calls: BTreeMap<MeetingNo, Call>,
    /// The starts whose stream may be running: a microphone's from before it is asked for, system
    /// sound's from the answer on, since until then nothing is heard. Each until it has closed.
    running: BTreeSet<u64>,
    last: u64,
    keeper: bool,
}

struct Shared<D> {
    devices: D,
    dictating: Dictating,
    /// Called with the lock held, so that nothing is said after a close. It must not wait, nor
    /// call the capture.
    tell: Box<dyn Fn(News) + Send + Sync>,
    every: Duration,
    state: Mutex<State>,
    /// A side is no longer wanted, or a stream has closed.
    changed: Condvar,
}

impl<D: Devices> Shared<D> {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, meeting: MeetingNo, side: Side, what: What) {
        (self.tell)(News {
            meeting,
            side,
            what,
        });
    }

    /// The recorder was not heard of in time (R-16).
    fn lapse(&self, meeting: MeetingNo, call: &mut Call) {
        call.lease.end();
        for side in std::mem::take(&mut call.sides).into_keys() {
            self.tell(meeting, side, What::Lost);
        }
        self.changed.notify_all();
    }

    /// One look of the keeper's. False when nothing is open or being opened.
    fn look(&self, state: &mut State) -> bool {
        let now = self.devices.now();
        for (&meeting, call) in &mut state.calls {
            if call.sides.is_empty() {
                continue;
            }
            if !call.lease.holds(now) {
                self.lapse(meeting, call);
                continue;
            }
            call.sides.retain(|&side, start| {
                let Some(listening) = &mut start.listening else {
                    return true;
                };
                // Read first: what came before it is then in the queue.
                let ended = listening.ended.is_set();
                let own = side != Side::Them;
                let until = (own && !ended).then(|| now.saturating_sub(LEAD));
                for (from, mut pcm) in listening.pieces(until) {
                    if own {
                        self.dictating.silence(from, &mut pcm);
                    }
                    self.tell(meeting, side, What::Sound { from, pcm });
                }
                if ended {
                    tracing::warn!("meeting: the stream of {side:?} ended, or its queue was full");
                    self.tell(meeting, side, What::Lost);
                    self.changed.notify_all();
                }
                !ended
            });
        }
        state.calls.values().any(|call| !call.sides.is_empty())
    }
}

/// The keeper's thread. However it ends, no stream is left without one.
struct Keeper<D: Devices> {
    shared: Arc<Shared<D>>,
    done: bool,
}

impl<D: Devices> Keeper<D> {
    fn run(mut self) {
        let mut state = self.shared.state();
        while self.shared.look(&mut state) {
            state = self
                .shared
                .changed
                .wait_timeout(state, self.shared.every)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        // Under the same lock as the last look: an `open` after this starts another.
        state.keeper = false;
        self.done = true;
    }
}

impl<D: Devices> Drop for Keeper<D> {
    /// It did not start, or it panicked. Nobody is told, since telling may be what failed: the
    /// recorder finds a side with no frames and asks again.
    fn drop(&mut self) {
        if self.done {
            return;
        }
        let mut state = self.shared.state();
        state.keeper = false;
        for call in state.calls.values_mut() {
            call.lease.end();
            call.sides.clear();
        }
        self.shared.changed.notify_all();
    }
}

/// The thread that owns one stream. However it ends, the stream is no longer counted as running,
/// and nobody goes on waiting for it.
struct Owner<D: Devices> {
    shared: Arc<Shared<D>>,
    meeting: MeetingNo,
    side: Side,
    number: u64,
}

impl<D: Devices> Owner<D> {
    fn run(self) {
        let shared = &*self.shared;
        // Closed before this thread began.
        if !self.is_wanted(&shared.state()) {
            return;
        }
        let ended = Ended::default();
        let (stream, ear) = match shared.devices.start(self.side, &ended) {
            Ok(started) => started,
            Err(why) => {
                tracing::warn!("meeting: no stream of {:?}: {why:?}", self.side);
                if why == NoStream::Refused {
                    self.refused();
                }
                return;
            }
        };
        let mut state = shared.state();
        state.running.insert(self.number);
        // Looked at and kept under the lock that `close` takes: an answer that comes late, or to
        // a start that is no longer the side's last, is closed with nothing read from it.
        let now = shared.devices.now();
        let mine = state
            .calls
            .get_mut(&self.meeting)
            .filter(|call| call.lease.holds(now))
            .and_then(|call| call.sides.get_mut(&self.side))
            .filter(|start| start.number == self.number);
        if let Some(start) = mine {
            let resampler = Resampler::new(ear.rate, RATE);
            start.listening = Some(Listening {
                ear,
                ended,
                resampler,
            });
            while self.is_wanted(&state) {
                state = shared
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }
        drop(state);
        drop(stream);
    }

    fn is_wanted(&self, state: &State) -> bool {
        let call = state.calls.get(&self.meeting);
        call.is_some_and(|call| call.has(self.side, self.number))
    }

    fn refused(&self) {
        let mut state = self.shared.state();
        if self.is_wanted(&state)
            && let Some(call) = state.calls.get_mut(&self.meeting)
        {
            call.sides.remove(&self.side);
            self.shared.tell(self.meeting, self.side, What::Refused);
        }
    }
}

impl<D: Devices> Drop for Owner<D> {
    fn drop(&mut self) {
        let mut state = self.shared.state();
        state.running.remove(&self.number);
        let wanted = self.is_wanted(&state);
        let closed = match state.calls.get_mut(&self.meeting) {
            Some(call) if wanted => {
                call.sides.remove(&self.side);
                false
            }
            Some(_) => false,
            None => true,
        };
        // After a close it is only a call to look again: the sign goes once nothing is open (R-7).
        if wanted || closed {
            self.shared.tell(self.meeting, self.side, What::Lost);
        }
        self.shared.changed.notify_all();
    }
}

/// The streams of the meetings, on the system's `D`.
pub struct Capture<D: Devices>(Arc<Shared<D>>);

impl<D: Devices> fmt::Debug for Capture<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Capture")
    }
}

impl<D: Devices> Capture<D> {
    /// Opens nothing. `tell` gets what the streams say, on threads of this module; it must not
    /// wait, nor call the capture.
    pub fn new(
        devices: D,
        dictating: Dictating,
        tell: impl Fn(News) + Send + Sync + 'static,
    ) -> Self {
        Self::looking_every(EVERY, devices, dictating, tell)
    }

    fn looking_every(
        every: Duration,
        devices: D,
        dictating: Dictating,
        tell: impl Fn(News) + Send + Sync + 'static,
    ) -> Self {
        Capture(Arc::new(Shared {
            devices,
            dictating,
            tell: Box::new(tell),
            every,
            state: Mutex::default(),
            changed: Condvar::new(),
        }))
    }
}

impl<D: Devices> MeetingCapture for Capture<D> {
    fn open(&mut self, session: &Session, side: Side) {
        let shared = &self.0;
        let meeting = session.meeting();
        let now = shared.devices.now();
        let mut guard = shared.state();
        let state = &mut *guard;
        let call = state.calls.entry(meeting).or_default();
        if !call.lease.holds(now) {
            // The keeper has not looked yet. This side is not told as lost: it opens now.
            call.sides.remove(&side);
            shared.lapse(meeting, call);
        }
        call.lease.renew(now);
        if call.sides.get(&side).is_some_and(|s| s.listening.is_none()) {
            return;
        }
        state.last += 1;
        let number = state.last;
        let start = Start {
            number,
            listening: None,
        };
        call.sides.insert(side, start);
        if side != Side::Them {
            state.running.insert(number);
        }
        let keeper = !std::mem::replace(&mut state.keeper, true);
        drop(guard);
        // The stream that was there is let go.
        shared.changed.notify_all();
        // A thread that cannot start drops what it was given, which puts things right.
        if keeper {
            let keeper = Keeper {
                shared: Arc::clone(shared),
                done: false,
            };
            spawn("hyperme-meeting-keeper", move || keeper.run());
        }
        let owner = Owner {
            shared: Arc::clone(shared),
            meeting,
            side,
            number,
        };
        spawn("hyperme-meeting-stream", move || owner.run());
    }

    fn close(&mut self, session: Session) {
        self.0.state().calls.remove(&session.meeting());
        self.0.changed.notify_all();
    }

    fn keep_open(&mut self, session: &Session) {
        let now = self.0.devices.now();
        let mut state = self.0.state();
        let meeting = session.meeting();
        if let Some(call) = state.calls.get_mut(&meeting) {
            if call.lease.holds(now) {
                call.lease.renew(now);
            } else {
                self.0.lapse(meeting, call);
            }
        }
    }

    fn is_open(&self) -> bool {
        let now = self.0.devices.now();
        let state = self.0.state();
        !state.running.is_empty()
            || state.calls.values().any(|call| {
                call.lease.holds(now) && call.sides.values().any(|s| s.listening.is_none())
            })
    }
}

impl<D: Devices> Drop for Capture<D> {
    fn drop(&mut self) {
        let mut state = self.0.state();
        state.calls.clear();
        self.0.changed.notify_all();
        let running = |state: &mut State| !state.running.is_empty();
        let closed = self.0.changed.wait_timeout_while(state, TO_CLOSE, running);
        drop(closed);
    }
}

fn spawn(name: &str, run: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new().name(name.into());
    if let Err(e) = thread.spawn(run) {
        tracing::error!("meeting: no thread for a stream: {e}");
    }
}
