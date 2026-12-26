//! Live text: what is said in a meeting, on the screen while it is recorded (specs/1293-meetings,
//! R-8, section 6.2b). Portable code.
//!
//! It reads the files that are being recorded, from their start, only while somebody looks, and one
//! task does all of it ([`LiveText::run`]). **The costly failures are recorded sound that is late
//! because somebody reads, and words of a call that are kept.** So the recorder only leaves what it
//! shows in a channel ([`LiveText::recorded`]); and the words are in this memory alone, forgotten when
//! the meeting closes: nothing here writes, logs or prints them.

use std::fmt;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use hyperme_core::meeting::{Side, State as Meeting};
use hyperme_core::meeting_reader::{RATE, ready};
use hyperme_core::meeting_recorder::Shown;
use hyperme_core::meeting_sign::Words;
use hyperme_core::meeting_steps::{Heard, MeetingReader, Pieces};
use hyperme_core::meeting_store::MeetingId;
use tokio::sync::{Notify, mpsc, watch};
use tokio::time::{Instant, sleep, timeout};

use crate::meeting_files::sound_path;
use crate::wav_file;

/// How long the page shows it after each time it asks.
const LEASE: Duration = Duration::from_secs(5);
/// From the click that opens the sign to the reading: most who open it want Stop.
const AFTER_CLICK: Duration = Duration::from_secs(1);
/// How often the end of a file is looked at.
const EACH: Duration = Duration::from_millis(200);
/// The most sound in one piece, a second.
const PIECE: usize = RATE as usize;
/// More than this still to read is behind the call.
const BEHIND: u64 = 5 * RATE as u64;
/// A side that has kept up with the call for this long has shown what was said before it.
const KEPT_UP: Duration = Duration::from_secs(60);
/// A recognizer that takes nothing for this long with sound waiting hangs.
const HANGS: Duration = Duration::from_secs(15);
/// One that has gone on for this long works again.
const WORKS: Duration = Duration::from_secs(10);
/// Before a side that failed is opened again; twice as long each time, up to the second.
const AGAIN: (Duration, Duration) = (Duration::from_secs(5), Duration::from_secs(60));
/// How long the reading after the call waits for these to be gone.
const GONE: Duration = Duration::from_secs(5);
/// The most of one line on the sign.
const ON_SIGN: usize = 70;

const NO_MODEL: &str =
    "The recognizer for this language is not on this Mac. The recording goes on.";
const STOPPED: &str = "Live text has stopped. The recording goes on.";
const NOT_ME: &str = "Your words are not shown for now.";
const NOT_THEM: &str = "The others' words are not shown for now.";
const CATCHING_UP: &str = "Catching up with the call…";
const LISTENING: &str = "Listening…";

/// Some words of one side, with their time from the start of the meeting.
#[derive(Clone, PartialEq, Eq)]
pub struct Line {
    pub side: Side,
    pub start_ms: i64,
    pub end_ms: i64,
    pub words: String,
}

/// Never the words: what is printed may be kept.
impl fmt::Debug for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} {}..{} ms", self.side, self.start_ms, self.end_ms)
    }
}

impl Line {
    /// Whether both have some of the same time; a word may have a start and no length.
    fn overlaps(&self, other: &Line) -> bool {
        let end = |line: &Line| line.end_ms.max(line.start_ms + 1);
        self.start_ms < end(other) && other.start_ms < end(self)
    }
}

/// What the page asks for: what it does not have yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Another one than the page has: `lines` are all there are, and those it has are no longer.
    pub epoch: u32,
    /// The settled ones, in the order they settled, which is not always that of their time.
    pub lines: Vec<Line>,
    /// Those that may still change, all of them each time.
    pub changing: Vec<Line>,
    /// What to say of the live text itself, or nothing.
    pub note: &'static str,
}

/// What it needs to know of what the recorder shows.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Recording {
    id: MeetingId,
    sides: Vec<Side>,
    /// The call seems over: what comes now is in other files (R-13).
    held: bool,
}

/// How far the reading of one side is, which its own thread of work writes.
#[derive(Debug, Default)]
struct Reach {
    /// The samples that were given to the recognizer.
    given: AtomicU64,
    /// Up to here every word that was said has shown, also when there was none.
    sure: AtomicU64,
    behind: AtomicBool,
}

#[derive(Debug, Default)]
struct State {
    recording: Option<Recording>,
    /// The sign is open.
    sign: bool,
    page_until: Option<Instant>,
    epoch: u32,
    lines: Vec<Line>,
    changing: Vec<Line>,
    /// The sides that fail now.
    fails: Vec<Side>,
    no_model: bool,
}

impl State {
    fn put(&mut self, line: Line, settled: bool) {
        self.changing
            .retain(|other| other.side != line.side || !other.overlaps(&line));
        if line.words.is_empty() {
            return;
        }
        match settled {
            true => self.lines.push(line),
            false => self.changing.push(line),
        }
    }

    /// Takes away what is said after the end of a side's sound, and all that could still change. It
    /// gives where the first of those began, to read it again if the call goes on.
    fn cut(&mut self, side: Side, end_ms: i64) -> Option<i64> {
        let settled = self
            .lines
            .extract_if(.., |line| line.side == side && line.end_ms > end_ms);
        let settled: Vec<i64> = settled.map(|line| line.start_ms).collect();
        if !settled.is_empty() {
            self.epoch = self.epoch.wrapping_add(1);
        }
        let changing = self.changing.extract_if(.., |line| line.side == side);
        changing.map(|line| line.start_ms).chain(settled).min()
    }

    /// The sample to read a side from, which is `sure` up to there: no word is lost (L-6).
    fn from(&self, side: Side, sure: u64) -> u64 {
        let of_side = |lines: &[Line], time: fn(&Line) -> i64| -> Vec<u64> {
            let lines = lines.iter().filter(|line| line.side == side);
            lines.map(|line| samples(time(line))).collect()
        };
        let changing = of_side(&self.changing, |line| line.start_ms);
        if let Some(first) = changing.into_iter().min() {
            return first;
        }
        let settled = of_side(&self.lines, |line| line.end_ms).into_iter().max();
        settled.unwrap_or(0).max(sure)
    }
}

fn samples(ms: i64) -> u64 {
    u64::try_from(ms).unwrap_or(0) * u64::from(RATE) / 1_000
}

fn millis(samples: u64) -> i64 {
    i64::try_from(samples * 1_000 / u64::from(RATE)).unwrap_or(i64::MAX)
}

type Language = Box<dyn Fn(&MeetingId) -> Option<String> + Send + Sync>;

/// The live text of the meeting that is recorded.
pub struct LiveText<R> {
    reader: R,
    /// The folder given to the store.
    root: PathBuf,
    /// The language of a meeting, as in `es-ES`.
    language: Language,
    recorder: watch::Sender<Option<Recording>>,
    state: Mutex<State>,
    /// Of the two sides, the user's first.
    reach: [Reach; 2],
    /// Somebody began to look, or stopped.
    looks: Notify,
    changed: watch::Sender<()>,
    /// The readings that go on.
    open: watch::Sender<usize>,
}

impl<R> fmt::Debug for LiveText<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveText").finish_non_exhaustive()
    }
}

/// Counts a reading for as long as it goes on.
struct Open<'a>(&'a watch::Sender<usize>);

impl<'a> Open<'a> {
    fn new(open: &'a watch::Sender<usize>) -> Self {
        open.send_modify(|open| *open += 1);
        Open(open)
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.0.send_modify(|open| *open -= 1);
    }
}

impl<R: MeetingReader> LiveText<R> {
    pub fn new(
        reader: R,
        root: PathBuf,
        language: impl Fn(&MeetingId) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        LiveText {
            reader,
            root,
            language: Box::new(language),
            recorder: watch::Sender::new(None),
            state: Mutex::default(),
            reach: Default::default(),
            looks: Notify::new(),
            changed: watch::Sender::new(()),
            open: watch::Sender::new(0),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn reach(&self, side: Side) -> &Reach {
        &self.reach[usize::from(side != Side::Me)]
    }

    /// What the recorder shows now; `None` when it is gone. **On the recorder's own thread**, so it
    /// takes no lock of this text and does nothing: [`LiveText::run`] does.
    pub fn recorded(&self, shown: Option<&Shown>) {
        let now = shown.and_then(|shown| {
            let meeting = shown.meeting.as_ref()?;
            Some(Recording {
                id: meeting.id.clone(),
                sides: meeting.sides.iter().map(|(side, _)| *side).collect(),
                held: shown.state == Meeting::Closing,
            })
        });
        self.recorder.send_if_modified(|last| {
            let changed = *last != now;
            if changed {
                *last = now;
            }
            changed
        });
    }

    /// Whether the sign is open.
    pub fn sign(&self, open: bool) {
        let mut state = self.state();
        if open {
            self.opens(&state);
        }
        let was = std::mem::replace(&mut state.sign, open);
        drop(state);
        if was != open {
            self.looks.notify_one();
        }
    }

    /// Somebody looks. If nobody did, what there is may be old: it catches up until its files say that
    /// it has, so the last words of ten minutes ago are not shown as if they were just said.
    fn opens(&self, state: &State) {
        if left(state).is_zero() {
            for reach in &self.reach {
                reach.behind.store(true, Ordering::Relaxed);
            }
        }
    }

    /// The page of this meeting shows it, and has this many settled lines of this epoch. `None` when
    /// that meeting is not recorded.
    pub fn page(&self, id: &MeetingId, epoch: u32, has: usize) -> Option<Page> {
        let mut state = self.state();
        if state.recording.as_ref().is_none_or(|now| now.id != *id) {
            return None;
        }
        self.opens(&state);
        let until = state.page_until.replace(Instant::now() + LEASE);
        if until.is_none_or(|until| until <= Instant::now()) {
            self.looks.notify_one();
        }
        let has = if epoch == state.epoch { has } else { 0 };
        Some(Page {
            epoch: state.epoch,
            lines: state.lines.get(has..).unwrap_or_default().to_vec(),
            changing: state.changing.clone(),
            note: self.note(&state),
        })
    }

    /// What the open sign says.
    pub fn words(&self) -> Words {
        let state = self.state();
        let note = self.note(&state);
        if note == CATCHING_UP {
            return Words::new(note, String::new());
        }
        let mut last: Vec<&Line> = state.lines.iter().chain(&state.changing).collect();
        last.sort_by_key(|line| line.start_ms);
        // The box has room for two that wrap, and a note takes the place of one.
        let room = if note.is_empty() { 2 } else { 1 };
        let last = last.split_off(last.len().saturating_sub(room));
        let line = |line: &&Line| {
            let who = match line.side {
                Side::Me => "Me",
                Side::Them => "Others",
                Side::Room => "Room",
            };
            format!("{who}: {}", end_of(&line.words, ON_SIGN))
        };
        Words::new(note, last.iter().map(line).collect::<Vec<_>>().join("\n"))
    }

    fn note(&self, state: &State) -> &'static str {
        let sides = state.recording.as_ref().map(|now| &now.sides[..]);
        let sides = sides.unwrap_or_default();
        let behind = |side: &Side| {
            !state.fails.contains(side) && self.reach(*side).behind.load(Ordering::Relaxed)
        };
        if state.no_model {
            NO_MODEL
        } else if !state.fails.is_empty() && state.fails.len() >= sides.len() {
            STOPPED
        } else if sides.iter().any(behind) {
            CATCHING_UP
        } else if state.fails.contains(&Side::Me) {
            NOT_ME
        } else if !state.fails.is_empty() {
            NOT_THEM
        } else if state.lines.is_empty() && state.changing.is_empty() {
            LISTENING
        } else {
            ""
        }
    }

    /// Hears of each change of what is shown.
    pub fn changes(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    /// Comes back when no reading of live text goes on, or after 5 s: macOS refuses too many
    /// recognizers at once, and the reading after the call must not be the one (L-9).
    pub async fn gone(&self) {
        let mut open = self.open.subscribe();
        let _ = timeout(GONE, open.wait_for(|open| *open == 0)).await;
    }

    /// Reads while it is shown, for the life of the app. Only one may run.
    pub async fn run(&self) {
        let mut recorder = self.recorder.subscribe();
        loop {
            let now = recorder.borrow_and_update().clone();
            let held = now.as_ref().is_some_and(|now| now.held);
            self.take(now).await;
            let reading = self.wanted();
            // Whichever comes first, the readings are dropped, which stops them.
            tokio::select! {
                // The sender is in `self`.
                _ = recorder.changed() => {}
                () = self.looks.notified(), if reading.is_none() => {}
                () = self.nobody_looks(), if reading.is_some() => {}
                () = self.read(reading.as_ref()), if reading.is_some() => {}
                // A second hold may reach further back with nothing new to show.
                () = sleep(Duration::from_secs(1)), if held => {}
            }
        }
    }

    /// Takes in what the recorder shows. No reading goes on.
    async fn take(&self, now: Option<Recording>) {
        // The hold has cut the files by now, and what was said after it is in none of them.
        let mut ends = vec![];
        if let Some(now) = now.as_ref().filter(|now| now.held) {
            for side in &now.sides {
                let path = sound_path(&self.root, &now.id, *side);
                let end = tokio::task::spawn_blocking(move || length(&path)).await;
                // One that cannot be looked at may have been cut anywhere.
                ends.push((*side, end.ok().and_then(Result::ok).unwrap_or(0)));
            }
        }
        let mut state = self.state();
        let id = |recording: &Option<Recording>| recording.as_ref().map(|now| now.id.clone());
        if id(&state.recording) != id(&now) {
            // The sign says again whether it is open each time it is drawn.
            *state = State {
                epoch: state.epoch.wrapping_add(1),
                ..State::default()
            };
            for reach in &self.reach {
                reach.given.store(0, Ordering::Relaxed);
                reach.sure.store(0, Ordering::Relaxed);
                reach.behind.store(false, Ordering::Relaxed);
            }
        }
        state.recording = now;
        for (side, end) in ends {
            let first = state.cut(side, millis(end)).map_or(end, samples);
            let reach = self.reach(side);
            reach.given.fetch_min(end, Ordering::Relaxed);
            reach.sure.fetch_min(end.min(first), Ordering::Relaxed);
            reach.behind.store(false, Ordering::Relaxed);
        }
        drop(state);
        self.changed.send_replace(());
    }

    /// The meeting to read now, if somebody looks.
    fn wanted(&self) -> Option<Recording> {
        let state = self.state();
        let now = state.recording.as_ref().filter(|now| !now.held)?;
        (!left(&state).is_zero()).then(|| now.clone())
    }

    /// Comes back when neither the sign nor the page shows it.
    async fn nobody_looks(&self) {
        loop {
            let left = left(&self.state());
            if left.is_zero() {
                return;
            }
            let _ = timeout(left, self.looks.notified()).await;
        }
    }

    /// Reads both sides. It never ends by itself.
    async fn read(&self, reading: Option<&Recording>) {
        let Some(now) = reading else { return };
        if self
            .state()
            .page_until
            .is_none_or(|until| until <= Instant::now())
        {
            sleep(AFTER_CLICK).await;
        }
        let language = (self.language)(&now.id).unwrap_or_default();
        let (mut wait, longest) = AGAIN;
        let there = loop {
            let can = ready(&self.reader, &language).await;
            {
                let mut state = self.state();
                state.no_model = can == Ok(false);
                state.fails = if can.is_err() {
                    now.sides.clone()
                } else {
                    vec![]
                };
            }
            self.changed.send_replace(());
            if let Ok(there) = can {
                break there;
            }
            sleep(wait).await;
            wait = (wait * 2).min(longest);
        };
        // With no model it is tried again when it is opened again.
        if there {
            let language = &*language;
            let side = |n: usize| async move {
                if let Some(side) = now.sides.get(n) {
                    self.read_side(&now.id, *side, language).await;
                }
            };
            tokio::join!(side(0), side(1));
        }
        std::future::pending::<()>().await;
    }

    /// Reads one side again and again: each reading ends only by a fault.
    async fn read_side(&self, id: &MeetingId, side: Side, language: &str) {
        let path = sound_path(&self.root, id, side);
        let (first, longest) = AGAIN;
        let mut wait = first;
        loop {
            let from = {
                let mut state = self.state();
                let from = state.from(side, self.reach(side).sure.load(Ordering::Relaxed));
                state.changing.retain(|line| line.side != side);
                // Those words are remembered nowhere else until this reading says them.
                self.reach(side).sure.fetch_min(from, Ordering::Relaxed);
                from
            };
            let mut settled = false;
            let why = tokio::select! {
                why = self.read_from(&path, side, from, language, &mut settled) => why,
                () = self.hangs(&path, side) => "it hangs",
            };
            tracing::warn!("live text: a side is not read: {why}");
            {
                let mut state = self.state();
                if !state.fails.contains(&side) {
                    state.fails.push(side);
                }
            }
            self.changed.send_replace(());
            if settled {
                wait = first;
            }
            sleep(wait).await;
            wait = (wait * 2).min(longest);
        }
    }

    /// Reads one side from this sample on, until something fails.
    async fn read_from(
        &self,
        path: &Path,
        side: Side,
        from: u64,
        language: &str,
        settled: &mut bool,
    ) -> &'static str {
        let from_ms = millis(from);
        let (to, sound): (_, Pieces) = mpsc::channel(1);
        let _open = Open::new(&self.open);
        let mut heard = |heard: Heard| {
            let line = Line {
                side,
                start_ms: heard.start_ms + from_ms,
                end_ms: heard.end_ms + from_ms,
                words: heard.words,
            };
            *settled |= heard.settled;
            let mut state = self.state();
            state.fails.retain(|other| *other != side);
            state.put(line, heard.settled);
            drop(state);
            self.changed.send_replace(());
        };
        tokio::select! {
            _ = self.follow(path, from, side, to) => "its sound",
            // Its error is a name and no words, but nobody needs it.
            _ = self.reader.read(language, sound, &mut heard) => "the recognizer",
        }
    }

    /// Gives a file that is being recorded, from this sample on, and goes on as it grows. It ends when
    /// the file cannot be read or nobody takes the pieces.
    async fn follow(
        &self,
        path: &Path,
        mut place: u64,
        side: Side,
        to: mpsc::Sender<Result<Vec<i16>, hyperme_core::traits::Error>>,
    ) -> io::Result<()> {
        let reach = self.reach(side);
        let opened = path.to_owned();
        let open = move || wav_file::open(&opened, RATE)?.ok_or(io::ErrorKind::NotFound.into());
        let mut file = blocking(open).await?;
        // Since when it keeps up, and where it was then.
        let mut keeps_up: Option<(Instant, u64)> = None;
        loop {
            let (piece, end);
            (file, piece, end) = blocking(move || next(file, place)).await?;
            let behind = end.saturating_sub(place) > BEHIND;
            if reach.behind.swap(behind, Ordering::Relaxed) != behind {
                self.changed.send_replace(());
            }
            if behind {
                keeps_up = None;
            }
            let (since, then) = *keeps_up.get_or_insert((Instant::now(), place));
            if since.elapsed() >= KEPT_UP {
                reach.sure.fetch_max(then, Ordering::Relaxed);
                keeps_up = Some((Instant::now(), place));
            }
            let count = piece.len();
            if count > 0 {
                if to.send(Ok(piece)).await.is_err() {
                    return Ok(());
                }
                place += count as u64;
                reach.given.store(place, Ordering::Relaxed);
            }
            if count < PIECE {
                sleep(EACH).await;
            }
        }
    }

    /// Comes back when the recognizer takes nothing though there is sound (L-8).
    async fn hangs(&self, path: &Path, side: Side) {
        let given = || self.reach(side).given.load(Ordering::Relaxed);
        let began = Instant::now();
        let (mut last, mut since) = (given(), began);
        loop {
            sleep(Duration::from_secs(1)).await;
            let path = path.to_owned();
            let end = blocking(move || length(&path)).await.unwrap_or(0);
            let now = given();
            if now != last || end.saturating_sub(now) <= BEHIND {
                (last, since) = (now, Instant::now());
            }
            if since.elapsed() >= HANGS {
                return;
            }
            // It may be that nobody speaks.
            if began.elapsed() >= WORKS && since.elapsed() < Duration::from_secs(2) {
                let mut state = self.state();
                let failed = state.fails.len();
                state.fails.retain(|other| *other != side);
                let changed = state.fails.len() != failed;
                drop(state);
                if changed {
                    self.changed.send_replace(());
                }
            }
        }
    }
}

/// How long somebody will still look with nothing new: nothing when nobody does.
fn left(state: &State) -> Duration {
    if state.sign {
        return Duration::from_secs(3_600);
    }
    let page = state.page_until;
    page.map_or(Duration::ZERO, |until| {
        until.saturating_duration_since(Instant::now())
    })
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> io::Result<T> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|_| Err(io::ErrorKind::Other.into()))
}

fn length(path: &Path) -> io::Result<u64> {
    Ok(wav_file::length(&std::fs::metadata(path)?))
}

/// The next piece from this place on, and where the file ends now.
fn next(mut file: File, place: u64) -> io::Result<(File, Vec<i16>, u64)> {
    let piece = wav_file::next_at(&mut file, place, PIECE)?;
    let end = wav_file::length(&file.metadata()?);
    Ok((file, piece, end))
}

/// The last whole words of a text, in at most this many characters: by characters, since a panic
/// for a byte in the middle of one would print the text (L-5).
fn end_of(text: &str, most: usize) -> String {
    let count = text.chars().count();
    if count <= most {
        return text.to_owned();
    }
    let end: String = text.chars().skip(count - most).collect();
    let end = end.split_once(' ').map_or(&*end, |(_, words)| words);
    format!("…{end}")
}

#[cfg(test)]
mod tests;
