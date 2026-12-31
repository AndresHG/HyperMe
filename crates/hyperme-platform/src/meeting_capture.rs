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
//! **What [`News`] cannot say**, for whoever writes the sign: that macOS's question about system
//! sound is on the screen, when nothing comes for up to 90 seconds and the side is told as lost
//! after 4; and that system sound was probably refused, when all that comes is zeros while the call
//! app plays. Both would be a new kind of news.
//!
//! The system's calls sit behind [`Devices`], so tests run on a script; macOS's are in `macos`.

mod dictating;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(feature = "rig")]
mod raw;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use hyperme_core::audio::Resampler;
use hyperme_core::call_sense::At;
use hyperme_core::meeting::{MeetingNo, Session, Side};
use hyperme_core::meeting_reader::RATE;
use hyperme_core::meeting_recorder::{Lease, MeetingCapture, News, What, length_of};

use dictating::LEAD;
pub use dictating::{Beside, Dictating, Heard};

/// How often the keeper looks.
const EVERY: Duration = Duration::from_millis(100);
/// How much sound a queue holds: 20 times what waits in it when all is well.
const HELD: Duration = Duration::from_secs(2);
/// How many blocks it holds. The smallest that Core Audio gives are of some 64 frames.
const BLOCKS: usize = 4096;
/// Blocks further apart than this are not one piece. It is what the files allow too.
const SLACK: Duration = Duration::from_millis(50);
/// A block said to be captured longer ago than this has no moment that can be believed.
const MOST_LATE: Duration = Duration::from_secs(2);
/// How long dropping the capture waits for its streams to close.
const TO_CLOSE: Duration = Duration::from_secs(2);
/// How often closing a stream is tried, and how many streams of a side may have a wrong rate.
const TO_TRY: usize = 3;
/// After those, how often one more stream of that side is tried.
const AGAIN: Duration = Duration::from_secs(60);
/// The frames of this long are held against the time they took to come.
const PACE: Duration = Duration::from_secs(2);
/// How far the two may be apart. The closest rates in use differ by 8%; a good stream with a block
/// that comes late, or some that never do, by less than this.
const OFF: f64 = 0.05;
/// How many [`PACE`]s in a row must be off, and in the same direction: a stall makes one so.
const IN_A_ROW: u32 = 3;
/// After so many right [`PACE`]s, a minute, the wrong rates of before are forgotten.
const RIGHT: u32 = 30;
/// A longer hole between two blocks of the call's side is a break, after which macOS may give only
/// zeros for good. This and the next two are from the logs of one virtual Mac, replayed
/// (29 December 2026): the shortest break that killed a stream there was of 12 ms.
const BREAK: Duration = Duration::from_millis(5);
/// Zeros that begin this long after a break, at most, and last as long, are of a dead stream.
const DEAD: Duration = Duration::from_millis(500);
/// How often a dead stream may be opened again.
const REOPEN: Duration = Duration::from_secs(2);
/// The call's sound is torn when so many crumbs of it come within [`TORN`]. A crumb is a piece of
/// sound shorter than [`CRUMB`] between two stretches of exact zeros of [`GAP`] or more. A virtual
/// Mac gave 1.4 to 4 ms of zeros in every block of 10.7 ms (30 December 2026). A syllable is no
/// crumb. Nor is a piece that nobody hears, with no sample of [`AUDIBLE`]: any sound that fades out
/// in 16 bits ends in such pieces, its last steps up and down with zeros between them.
const CRUMBS: usize = 5;
const TORN: Duration = Duration::from_secs(5);
const CRUMB: Duration = Duration::from_millis(50);
const GAP: Duration = Duration::from_millis(1);
/// About -60 dB.
const AUDIBLE: f32 = 0.001;
/// The most that a torn stream waits to be opened again, and how long none may be torn for the next
/// one to wait [`REOPEN`] again.
const CALM: Duration = Duration::from_secs(60);
/// With so many earlier streams of the call that have not closed, no other is opened.
const MOST_LEFT: usize = 2;

/// Whether a stream has begun to give sound, and whether it gives no more. For any thread.
#[derive(Debug, Clone, Default)]
pub struct Flow(Arc<Flags>);

#[derive(Debug, Default)]
struct Flags {
    begun: AtomicBool,
    ended: AtomicBool,
}

impl Flow {
    fn begin(&self) {
        self.0.begun.store(true, Ordering::Release);
    }

    fn has_begun(&self) -> bool {
        self.0.begun.load(Ordering::Acquire)
    }

    /// The stream cannot go on as it was opened: its device went, or its rate changed.
    pub fn end(&self) {
        self.0.ended.store(true, Ordering::Release);
    }

    fn has_ended(&self) -> bool {
        self.0.ended.load(Ordering::Acquire)
    }
}

/// How long so many frames last.
fn lasting(frames: usize, rate: u32) -> Duration {
    Duration::from_nanos(frames as u64 * 1_000_000_000 / u64::from(rate))
}

/// A block that waits in a queue.
#[derive(Default)]
struct Block {
    /// When its last frame was captured, or when it came if the system does not say (`timed`).
    came: AtomicU64,
    timed: AtomicBool,
    frames: AtomicUsize,
}

/// One writer, one reader, no lock. The counts only grow; a place is a count modulo the length.
struct Ring {
    rate: u32,
    samples: Vec<AtomicU32>,
    samples_in: AtomicUsize,
    samples_out: AtomicUsize,
    blocks: Vec<Block>,
    blocks_in: AtomicUsize,
    blocks_out: AtomicUsize,
    flow: Flow,
}

/// A queue for a stream of `rate` frames a second. When it is full the stream has ended: what
/// it holds is handed on, the side is told as lost, and the hole is a gap like any other.
pub fn queue(rate: u32, flow: &Flow) -> (Feed, Ear) {
    let rate = rate.max(1);
    let samples = rate as usize * HELD.as_secs() as usize;
    let ring = Arc::new(Ring {
        rate,
        samples: (0..samples).map(|_| AtomicU32::new(0)).collect(),
        samples_in: AtomicUsize::new(0),
        samples_out: AtomicUsize::new(0),
        blocks: (0..BLOCKS).map(|_| Block::default()).collect(),
        blocks_in: AtomicUsize::new(0),
        blocks_out: AtomicUsize::new(0),
        flow: flow.clone(),
    });
    let ear = Ear {
        ring: Arc::clone(&ring),
        rate,
        block: Vec::new(),
        came: At::ZERO,
        timed: false,
        #[cfg(feature = "rig")]
        raw: None,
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
    /// Takes a block that comes `now`, `channels` samples to a frame. `captured` is the moment of
    /// its first frame, if the system says it: a Bluetooth microphone gives its sound late. For
    /// the audio thread: it allocates nothing and waits for nothing. One thread at a time.
    pub fn put(&self, now: At, captured: Option<At>, data: &[f32], channels: usize) {
        let ring = &*self.0;
        // First, and also for a block that is not kept: the stream runs.
        ring.flow.begin();
        let channels = channels.max(1);
        let frames = data.len() / channels;
        if frames == 0 || ring.flow.has_ended() {
            return;
        }
        let samples_in = ring.samples_in.load(Ordering::Relaxed);
        let blocks_in = ring.blocks_in.load(Ordering::Relaxed);
        let waiting = samples_in.wrapping_sub(ring.samples_out.load(Ordering::Acquire));
        let blocks = blocks_in.wrapping_sub(ring.blocks_out.load(Ordering::Acquire));
        if waiting + frames > ring.samples.len() || blocks == ring.blocks.len() {
            ring.flow.end();
            return;
        }
        for (i, frame) in data.chunks_exact(channels).enumerate() {
            let mono = frame.iter().sum::<f32>() / channels as f32;
            ring.samples[(samples_in + i) % ring.samples.len()]
                .store(mono.to_bits(), Ordering::Relaxed);
        }
        let block = &ring.blocks[blocks_in % ring.blocks.len()];
        let captured = captured
            .map(|first| (first + lasting(frames, ring.rate)).min(now))
            .filter(|last| now.saturating_sub(*last) <= MOST_LATE);
        let came = captured.unwrap_or(now);
        block.came.store(came.as_nanos() as u64, Ordering::Relaxed);
        block.timed.store(captured.is_some(), Ordering::Relaxed);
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
    /// The last block taken out, and its [`Block::came`] and [`Block::timed`].
    block: Vec<f32>,
    came: At,
    timed: bool,
    #[cfg(feature = "rig")]
    raw: Option<raw::Raw>,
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
        let timed = block.timed.load(Ordering::Relaxed);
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
        self.came = came;
        self.timed = timed;
        #[cfg(feature = "rig")]
        if let Some(raw) = &self.raw {
            raw.keep(came, timed, &self.block);
        }
        Some(came.saturating_sub(lasting(frames, self.rate)))
    }
}

/// Asks the system whether a stream that was let go has ended.
pub struct IsOver(pub Box<dyn Fn() -> bool + Send>);

impl fmt::Debug for IsOver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("IsOver")
    }
}

/// Why a stream did not open.
#[derive(Debug)]
pub enum NoStream {
    Failed(String),
    /// It failed, and what it had begun could not be stopped.
    StillRuns(String, IsOver),
}

/// Whether the system lets a side be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Allowed,
    Refused,
    /// The user has not answered the system's question, or will be asked by the next start.
    Asked,
    /// The system does not say. What the side gives is handed on as it is.
    NotKnown,
}

/// The system's calls about streams.
pub trait Devices: Send + Sync + 'static {
    /// Everything is done with it on the thread that started it.
    type Stream;

    /// The clock of the whole meeting. It must not wait.
    fn now(&self) -> At;
    /// It asks the user nothing.
    fn access(&self, side: Side) -> Access;
    /// Opens the stream of a side and starts it. This may take as long as it wants. `flow`
    /// is for its [`queue`], and to be told once the stream cannot go on as it was opened.
    fn start(&self, side: Side, flow: &Flow) -> Result<(Self::Stream, Ear), NoStream>;
    /// Stops the stream. False when it may still run; then it is called again.
    fn close(&self, stream: &mut Self::Stream) -> bool;
    /// Drops a stream that could not be stopped, which may end it after all.
    fn let_go(&self, stream: Self::Stream) -> IsOver;
}

/// Holds the frames of a stream against their moments.
#[derive(Default)]
struct Pace {
    /// The block that is counted from, and the frames after it.
    since: Option<At>,
    frames: usize,
    last: At,
    /// How many times in this stream it was right.
    right: u32,
    /// How many times in a row it was off, and whether it was too fast.
    wrong: (u32, bool),
}

impl Pace {
    /// Takes a block. How many frames a second the stream really gives, once it is known not to
    /// be `rate`.
    fn take(&mut self, came: At, frames: usize, rate: u32) -> Option<f64> {
        let apart = came.saturating_sub(std::mem::replace(&mut self.last, came));
        // A hole says nothing of the rate.
        let whole = apart <= lasting(frames, rate) + SLACK;
        let Some(since) = self.since.filter(|_| whole) else {
            self.since = Some(came);
            self.frames = 0;
            return None;
        };
        self.frames += frames;
        let time = came.saturating_sub(since);
        if time < PACE {
            return None;
        }
        let gives = self.frames as f64 / time.as_secs_f64();
        self.since = Some(came);
        self.frames = 0;
        let off = gives / f64::from(rate) - 1.0;
        if off.abs() <= OFF {
            self.right += 1;
            self.wrong.0 = 0;
            return None;
        }
        let fast = off > 0.0;
        let (times, before) = self.wrong;
        self.wrong = (if before == fast { times + 1 } else { 1 }, fast);
        (self.wrong.0 >= IN_A_ROW).then_some(gives)
    }
}

/// Finds out that the stream of the call has died (6.5). macOS does not say it: after a break the
/// blocks go on and hold only zeros. Neither a break nor zeros alone mean it.
#[derive(Default)]
struct Watch {
    /// The latest end of a block so far.
    end: Option<At>,
    /// The last block followed on from the one before. When none does it is the rate that is wrong.
    follows: bool,
    doubt: Option<Doubt>,
    tear: Tear,
    /// [`Call::place`], until this stream gives sound.
    place: Option<(At, Duration)>,
}

/// A break after which the stream may have died.
struct Doubt {
    /// When the sound broke off, and when it went on.
    broke: (At, At),
    /// How long the zeros are that are kept, once they have begun.
    zeros: Option<Duration>,
    /// It is dead and waits for [`REOPEN`], and the log says so.
    waits: bool,
}

/// Looks for crumbs of sound ([`CRUMBS`]): macOS may put zeros into every block for good, with no
/// break in time.
#[derive(Default)]
struct Tear {
    /// How many zeros there are since the last sound.
    zeros: usize,
    /// The frames since the last stretch of zeros. `None` before the first.
    frames: Option<usize>,
    /// The loudest sample since then.
    peak: f32,
    /// When the last crumbs came, the oldest first.
    crumbs: [Option<At>; CRUMBS],
}

impl Tear {
    fn take(&mut self, ear: &Ear) {
        let [gap, crumb] =
            [GAP, CRUMB].map(|long| long.as_millis() as usize * ear.rate as usize / 1000);
        for sample in &ear.block {
            self.frames = self.frames.map(|frames| frames + 1);
            if *sample != 0.0 {
                self.peak = self.peak.max(sample.abs());
                self.zeros = 0;
                continue;
            }
            self.zeros += 1;
            if self.zeros < gap {
                continue;
            }
            if self.zeros == gap
                && self.peak >= AUDIBLE
                && self.frames.is_some_and(|frames| frames - gap < crumb)
            {
                self.crumbs.rotate_left(1);
                self.crumbs[CRUMBS - 1] = Some(ear.came);
            }
            self.frames = Some(0);
            self.peak = 0.0;
        }
    }
}

impl Watch {
    /// Takes the block that began at `from`. True when it is to be kept back: zeros that may be of
    /// a dead stream.
    fn take(&mut self, from: At, ear: &Ear) -> bool {
        self.tear.take(ear);
        let long = lasting(ear.block.len(), ear.rate);
        let silent = ear.block.iter().all(|sample| *sample == 0.0);
        if !silent && self.place.take().is_some() {
            // A break before this sound is judged as any other.
            self.doubt = None;
        }
        let Some(end) = self.end else {
            self.end = Some(ear.came);
            self.doubt = self.place.map(|(after, _)| Doubt {
                broke: (after.min(from), from),
                zeros: Some(long),
                waits: false,
            });
            return false;
        };
        let apart = ear.timed && from > end + BREAK;
        self.end = Some(if ear.timed {
            end.max(ear.came)
        } else {
            end + long
        });
        let followed = std::mem::replace(&mut self.follows, !apart);
        let runs = self.doubt.as_ref().is_some_and(|d| d.zeros.is_some());
        if apart && followed && !runs {
            self.doubt = Some(Doubt {
                broke: (end, from),
                zeros: None,
                waits: false,
            });
        }
        if !silent {
            // Zeros may still begin after this sound, but not go on.
            self.doubt.take_if(|doubt| doubt.zeros.is_some());
            return false;
        }
        let Some(doubt) = &mut self.doubt else {
            return false;
        };
        if doubt.zeros.is_none() && from > doubt.broke.1 + DEAD {
            return false;
        }
        *doubt.zeros.get_or_insert_default() += long;
        // One in a place may wait for long, and the recorder takes a side with no frames for lost.
        self.place.is_none()
    }

    /// The break that the stream died after, if it is dead.
    fn died(&mut self) -> Option<&mut Doubt> {
        let doubt = self.doubt.as_mut();
        doubt.filter(|d| d.zeros.is_some_and(|long| long >= DEAD))
    }

    /// Since when the sound is torn, if it still is.
    fn torn(&self) -> Option<At> {
        let since = self.tear.crumbs[0]?;
        (self.end?.saturating_sub(since) <= TORN).then_some(since)
    }
}

impl Doubt {
    /// What the log says when a dead stream is opened again. The live checks look for these words.
    fn line(&self, now: At) -> String {
        let (from, to) = self.broke;
        format!(
            "meeting: the others' recording went silent after a break of {} ms at {}, opening it \
             again at {}, {} ms not heard so far",
            to.saturating_sub(from).as_millis(),
            from.as_millis(),
            now.as_millis(),
            now.saturating_sub(from).as_millis()
        )
    }
}

/// Sound with no holes.
struct Piece {
    from: At,
    pcm: Vec<i16>,
    /// Whether `from` is when it was captured, or only when it came.
    timed: bool,
}

/// A stream that is open.
struct Listening {
    ear: Ear,
    flow: Flow,
    resampler: Resampler,
    pace: Pace,
    /// The rate it really has, once it is known not to be the one it says.
    off: Option<f64>,
    /// Only the call's stream dies without a word.
    watch: Option<Watch>,
    /// The zeros that the watch keeps back.
    kept: Vec<Piece>,
}

impl Listening {
    fn new(ear: Ear, flow: Flow, side: Side) -> Self {
        let resampler = Resampler::new(ear.rate, RATE);
        Listening {
            ear,
            flow,
            resampler,
            pace: Pace::default(),
            off: None,
            watch: (side == Side::Them).then(Watch::default),
            kept: Vec::new(),
        }
    }

    /// What came by `until`, or all of it, in as few pieces as it has no holes. Zeros that may be of
    /// a dead stream are left in `kept`, and given with the sound that shows that they are not.
    fn pieces(&mut self, until: Option<At>) -> Vec<Piece> {
        let mut pieces: Vec<Piece> = Vec::new();
        while let Some(from) = self.ear.next(until) {
            let ear = &self.ear;
            self.off = self.pace.take(ear.came, ear.block.len(), ear.rate);
            if self.off.is_some() {
                break;
            }
            let timed = ear.timed;
            let keep = self.watch.as_mut().is_some_and(|w| w.take(from, ear));
            let pieces = if keep {
                &mut self.kept
            } else {
                pieces.append(&mut self.kept);
                &mut pieces
            };
            let joins = pieces.last().is_some_and(|piece| {
                let end = piece.from + length_of(piece.pcm.len() as u64);
                piece.timed == timed && from.abs_diff(end) <= SLACK
            });
            if !joins {
                let pcm = Vec::new();
                pieces.push(Piece { from, pcm, timed });
            }
            if let Some(piece) = pieces.last_mut() {
                self.resampler.push(&self.ear.block, &mut piece.pcm);
            }
        }
        pieces.retain(|piece| !piece.pcm.is_empty());
        pieces
    }
}

/// A start that has its number, for the thread that will own its stream.
struct New {
    meeting: MeetingNo,
    side: Side,
    number: u64,
    flow: Flow,
}

/// The last start of a side.
struct Start {
    number: u64,
    /// `None` until the system answers.
    listening: Option<Listening>,
    /// The streams before it had a wrong rate: nothing of this one is handed on, and the side stays
    /// lost, until its rate is known to be right.
    on_trial: bool,
}

/// The streams of a side that had a wrong rate.
#[derive(Default)]
struct Wrong {
    times: usize,
    /// When there are [`TO_TRY`], no other is opened before this.
    again: At,
}

/// The torn streams of a call. One still gives most of its sound, and the next may be torn too: so
/// each waits twice as long as the one before.
#[derive(Default)]
struct Torn {
    seen: Option<At>,
    wait: Duration,
}

impl Torn {
    /// One is torn `now`. How long after the last opening it may be opened again.
    fn waits(&mut self, now: At) -> Duration {
        if self.seen.is_none_or(|at| now > at + CALM) {
            self.wait = REOPEN;
        }
        self.seen = Some(now);
        self.wait
    }
}

#[derive(Default)]
struct Call {
    lease: Lease,
    sides: BTreeMap<Side, Start>,
    wrong: BTreeMap<Side, Wrong>,
    /// When the call's side was last opened again because its stream had died or was torn.
    reopened: Option<At>,
    torn: Torn,
    /// Set when the call's stream was opened in the place of a torn one: when that one ended, and how
    /// long after the last opening the new one is opened again if it gives only zeros from its first
    /// block. It is dead, or nobody speaks: so the next in its place waits twice as long.
    place: Option<(At, Duration)>,
}

impl Call {
    fn has(&self, side: Side, number: u64) -> bool {
        self.sides.get(&side).is_some_and(|s| s.number == number)
    }
}

/// A stream from when it is asked for until it has closed, whoever still wants it.
struct Stream {
    meeting: MeetingNo,
    side: Side,
    /// It counts as open from when this has begun: a microphone's before it is asked for, system
    /// sound's with its first block, which may come before its start returns, or with the answer.
    flow: Flow,
    /// The keeper need not look any more whether it begins.
    seen: bool,
}

#[derive(Default)]
struct State {
    calls: BTreeMap<MeetingNo, Call>,
    /// By the number of their start.
    streams: BTreeMap<u64, Stream>,
    last: u64,
    keeper: bool,
}

impl State {
    fn is_running(&self) -> bool {
        self.streams.values().any(|s| s.flow.has_begun())
    }

    /// Gives a side a new start. The stream that was there is no longer wanted.
    fn begin(&mut self, meeting: MeetingNo, side: Side, on_trial: bool) -> New {
        self.last += 1;
        let number = self.last;
        let start = Start {
            number,
            listening: None,
            on_trial,
        };
        let call = self.calls.entry(meeting).or_default();
        call.sides.insert(side, start);
        let flow = Flow::default();
        if side != Side::Them {
            flow.begin();
        }
        let stream = Stream {
            meeting,
            side,
            flow: flow.clone(),
            seen: false,
        };
        self.streams.insert(number, stream);
        New {
            meeting,
            side,
            number,
            flow,
        }
    }
}

/// How many streams of a side, other than that of its start `last`, have not closed.
fn left_open(
    streams: &BTreeMap<u64, Stream>,
    meeting: MeetingNo,
    side: Side,
    last: Option<u64>,
) -> usize {
    let of_side = streams
        .iter()
        .filter(|(_, stream)| stream.meeting == meeting && stream.side == side);
    of_side.filter(|(number, _)| Some(**number) != last).count()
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

    /// One look of the keeper's. The starts that it made need their owners, once the lock is let
    /// go. `None` when nothing is open or may still open.
    fn look(&self, state: &mut State) -> Option<Vec<New>> {
        let now = self.devices.now();
        let mut dead = Vec::new();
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
                let mut ended = listening.flow.has_ended();
                let own = side != Side::Them;
                let until = (own && !ended).then(|| now.saturating_sub(LEAD));
                let mut pieces = listening.pieces(until);
                if ended || listening.off.is_some() {
                    pieces.append(&mut listening.kept);
                }
                if start.on_trial && listening.pace.right > 0 {
                    start.on_trial = false;
                    call.wrong.remove(&side);
                }
                for piece in pieces {
                    if start.on_trial {
                        break;
                    }
                    let Piece { from, pcm, timed } = piece;
                    if !own {
                        self.tell(meeting, side, What::Sound { from, pcm });
                        continue;
                    }
                    for part in self.dictating.leave_out(from, timed, pcm) {
                        self.tell(meeting, side, part);
                    }
                }
                let watch = listening.watch.as_ref();
                let (end, place) = watch.map_or((None, None), |w| (w.end, w.place));
                if let Some(gives) = listening.off {
                    ended = true;
                    let wrong = call.wrong.entry(side).or_default();
                    if listening.pace.right >= RIGHT {
                        wrong.times = 0;
                    }
                    wrong.times += 1;
                    wrong.again = now + AGAIN;
                    let (says, times) = (listening.ear.rate, wrong.times);
                    tracing::warn!(
                        "meeting: {side:?} gives {gives:.0} frames a second and says {says}, \
                         stream {times}"
                    );
                } else if ended {
                    tracing::warn!("meeting: the stream of {side:?} ended, or its queue was full");
                } else if !start.on_trial
                    && let Some(doubt) = listening.watch.as_mut().and_then(Watch::died)
                {
                    let open = left_open(&state.streams, meeting, side, Some(start.number)) > 0;
                    // One in a place may only be quiet: it is not lost at once while the torn one closes.
                    let wait = place.map_or(REOPEN, |(_, wait)| if open { CALM } else { wait });
                    if call.reopened.is_some_and(|at| now < at + wait) {
                        if !std::mem::replace(&mut doubt.waits, true) {
                            tracing::warn!("meeting: the stream of {side:?} died again, and waits");
                        }
                    } else if open {
                        tracing::warn!("meeting: the stream of {side:?} died, one is still open");
                        ended = true;
                    } else {
                        call.reopened = Some(now);
                        call.place = place.and(end).map(|end| (end, (2 * wait).min(CALM)));
                        tracing::warn!("{}", doubt.line(now));
                        dead.push((meeting, side));
                    }
                } else if !start.on_trial
                    && let Some(since) = listening.watch.as_ref().and_then(Watch::torn)
                {
                    let wait = call.torn.waits(now);
                    // While it may not, the torn one stays: it is better than none.
                    if call.reopened.is_none_or(|at| now >= at + wait)
                        && left_open(&state.streams, meeting, side, Some(start.number)) == 0
                    {
                        call.torn.wait = (2 * wait).min(CALM);
                        call.place = end.map(|end| (end, REOPEN));
                        call.reopened = Some(now);
                        // The live checks look for these words. `since` is the oldest of the last
                        // crumbs at this look: 100 ms or more after the first of the tear.
                        tracing::warn!(
                            "meeting: the others' recording is torn since {}, opening it again at {}",
                            since.as_millis(),
                            now.as_millis()
                        );
                        dead.push((meeting, side));
                    }
                }
                if ended {
                    self.tell(meeting, side, What::Lost);
                    self.changed.notify_all();
                }
                !ended
            });
        }
        for stream in state.streams.values_mut() {
            if !stream.seen && stream.flow.has_begun() {
                stream.seen = true;
                // It began after the end. The recorder has to look, for the sign (R-7); the owner
                // closes it as soon as the system lets go of the start.
                if !state.calls.contains_key(&stream.meeting) {
                    self.tell(stream.meeting, stream.side, What::Lost);
                }
            }
        }
        // Last, so that no start is left without an owner if telling fails.
        let new: Vec<New> = dead
            .into_iter()
            .map(|(meeting, side)| state.begin(meeting, side, false))
            .collect();
        let goes_on = state.calls.values().any(|call| !call.sides.is_empty())
            || state.streams.values().any(|stream| !stream.seen);
        goes_on.then_some(new)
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
        while let Some(new) = self.shared.look(&mut state) {
            if !new.is_empty() {
                // Never with the lock held: a thread that cannot start drops its owner, which
                // takes it, and the keeper would wait for ever.
                drop(state);
                self.shared.changed.notify_all();
                for start in new {
                    own(&self.shared, start);
                }
                state = self.shared.state();
            }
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
    /// recorder finds a side with no frames and asks again, and with that, or with a close, comes
    /// another keeper for the starts that still wait.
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

/// The thread that owns one stream. However it ends, nobody goes on waiting for the stream, and it
/// is no longer counted. So it goes on for as long as its stream may run.
struct Owner<D: Devices> {
    shared: Arc<Shared<D>>,
    meeting: MeetingNo,
    side: Side,
    number: u64,
    flow: Flow,
}

impl<D: Devices> Owner<D> {
    fn run(self) {
        let shared = &*self.shared;
        // Closed before this thread began.
        if !self.is_wanted(&shared.state()) {
            return;
        }
        let access = shared.devices.access(self.side);
        if access == Access::Refused {
            self.is_not_wanted_for(What::Refused);
            return;
        }
        let (mut stream, mut ear) = match shared.devices.start(self.side, &self.flow) {
            Ok(started) => started,
            Err(why) => {
                tracing::warn!("meeting: no stream of {:?}: {why:?}", self.side);
                match why {
                    // The owner tells it as lost when it ends, which is now.
                    NoStream::Failed(_) => {}
                    NoStream::StillRuns(_, is_over) => {
                        // Counted first, so that whoever is told sees it.
                        self.flow.begin();
                        self.is_not_wanted_for(What::Lost);
                        self.outlast(&is_over);
                    }
                }
                return;
            }
        };
        #[cfg(feature = "rig")]
        if self.side == Side::Them {
            ear.raw = raw::Raw::asked_for(self.number, ear.rate);
        }
        let mut state = shared.state();
        self.flow.begin();
        if let Some(stream) = state.streams.get_mut(&self.number) {
            stream.seen = true;
        }
        let mut may_be_heard = true;
        if access == Access::Asked {
            drop(state);
            may_be_heard = self.wait_for_sound(&mut ear);
            state = shared.state();
        }
        // Looked at and kept under the lock that `close` takes: an answer that comes late, or to
        // a start that is no longer the side's last, is closed with nothing read from it.
        let now = shared.devices.now();
        let mine = state
            .calls
            .get_mut(&self.meeting)
            .filter(|call| call.lease.holds(now))
            .and_then(|call| Some((call.place, call.sides.get_mut(&self.side)?)))
            .filter(|(_, start)| start.number == self.number && may_be_heard);
        if let Some((place, start)) = mine {
            let mut listening = Listening::new(ear, self.flow.clone(), self.side);
            if let Some(watch) = &mut listening.watch {
                watch.place = place;
            }
            start.listening = Some(listening);
            while self.is_wanted(&state) {
                state = shared
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }
        drop(state);
        let closed = (0..TO_TRY).any(|before| {
            if before > 0 {
                std::thread::sleep(shared.every);
            }
            shared.devices.close(&mut stream)
        });
        if closed {
            drop(stream);
        } else {
            self.outlast(&shared.devices.let_go(stream));
        }
    }

    /// The system's question is on the screen, and nothing the stream gives is sound yet. After a
    /// No the side is told as refused. After a yes this stream ends too, since one that began with
    /// no permission may go on giving nothing: the side is lost, and the recorder asks again.
    ///
    /// True when it is to be listened to all the same: the system gives a sample that is not zero
    /// only after a yes, whatever it still says of the question.
    fn wait_for_sound(&self, ear: &mut Ear) -> bool {
        let shared = &*self.shared;
        loop {
            match shared.devices.access(self.side) {
                Access::Asked => {}
                Access::Refused => {
                    self.is_not_wanted_for(What::Refused);
                    return false;
                }
                Access::Allowed | Access::NotKnown => return false,
            }
            while ear.next(None).is_some() {
                if ear.block.iter().any(|sample| *sample != 0.0) {
                    return true;
                }
            }
            let state = shared.state();
            if !self.is_wanted(&state) {
                return false;
            }
            drop(shared.changed.wait_timeout(state, shared.every));
        }
    }

    /// Waits until a stream that did not stop has ended: until then it counts as open (R-7).
    fn outlast(&self, is_over: &IsOver) {
        if is_over.0() {
            return;
        }
        tracing::error!("meeting: a stream of {:?} did not stop", self.side);
        while !is_over.0() {
            std::thread::sleep(10 * self.shared.every);
        }
        tracing::warn!("meeting: the stream of {:?} has stopped", self.side);
    }

    fn is_wanted(&self, state: &State) -> bool {
        let call = state.calls.get(&self.meeting);
        call.is_some_and(|call| call.has(self.side, self.number))
    }

    /// Nobody is to wait for this start any more. Whoever does is told why.
    fn is_not_wanted_for(&self, why: What) {
        let mut state = self.shared.state();
        if self.is_wanted(&state)
            && let Some(call) = state.calls.get_mut(&self.meeting)
        {
            call.sides.remove(&self.side);
            self.shared.tell(self.meeting, self.side, why);
        }
    }
}

impl<D: Devices> Drop for Owner<D> {
    fn drop(&mut self) {
        self.shared.state().streams.remove(&self.number);
        self.is_not_wanted_for(What::Lost);
        // After a close it is only a call to look again: the sign goes once nothing is open (R-7).
        let state = self.shared.state();
        if !state.calls.contains_key(&self.meeting) {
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
        let last = call.sides.get(&side).map(|s| s.number);
        if side == Side::Them && left_open(&state.streams, meeting, side, last) >= MOST_LEFT {
            return;
        }
        let mut on_trial = false;
        if let Some(wrong) = call.wrong.get_mut(&side).filter(|w| w.times >= TO_TRY) {
            if now < wrong.again {
                return;
            }
            wrong.again = now + AGAIN;
            on_trial = true;
        }
        if side == Side::Them {
            call.place = None;
        }
        let new = state.begin(meeting, side, on_trial);
        let keeper = !std::mem::replace(&mut state.keeper, true);
        drop(guard);
        // The stream that was there is let go.
        shared.changed.notify_all();
        // A thread that cannot start drops what it was given, which puts things right.
        if keeper {
            keep(shared);
        }
        own(shared, new);
    }

    fn close(&mut self, session: Session) {
        let mut state = self.0.state();
        state.calls.remove(&session.meeting());
        // The last one may have panicked, and a start that still waits may yet begin.
        let waits = state.streams.values().any(|stream| !stream.seen);
        let keeper = waits && !std::mem::replace(&mut state.keeper, true);
        drop(state);
        self.0.changed.notify_all();
        if keeper {
            keep(&self.0);
        }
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
        state.is_running()
            || state.calls.values().any(|call| {
                call.lease.holds(now) && call.sides.values().any(|s| s.listening.is_none())
            })
    }
}

impl<D: Devices> Drop for Capture<D> {
    /// It waits [`TO_CLOSE`] at most, since the system may hold a call for longer. What is true of
    /// a stream still open then: nothing it gives is read, its owner goes on and closes it as soon
    /// as the system lets it, and it ends with the process at the latest. But nobody can ask
    /// [`MeetingCapture::is_open`] any more, so no sign shows it.
    fn drop(&mut self) {
        let mut state = self.0.state();
        state.calls.clear();
        self.0.changed.notify_all();
        let running = |state: &mut State| state.is_running();
        let closed = self.0.changed.wait_timeout_while(state, TO_CLOSE, running);
        drop(closed);
    }
}

fn keep<D: Devices>(shared: &Arc<Shared<D>>) {
    let keeper = Keeper {
        shared: Arc::clone(shared),
        done: false,
    };
    spawn("hyperme-meeting-keeper", move || keeper.run());
}

/// Not with the lock held: if the thread cannot start, the owner is dropped here and takes it.
fn own<D: Devices>(shared: &Arc<Shared<D>>, new: New) {
    let owner = Owner {
        shared: Arc::clone(shared),
        meeting: new.meeting,
        side: new.side,
        number: new.number,
        flow: new.flow,
    };
    spawn("hyperme-meeting-stream", move || owner.run());
}

fn spawn(name: &str, run: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new().name(name.into());
    if let Err(e) = thread.spawn(run) {
        tracing::error!("meeting: no thread for a stream: {e}");
    }
}
