//! Records a meeting (specs/1293-meetings, R-1 to R-17, 6.1, 6.5): carries out what the rules of
//! [`crate::meeting`] order, on the streams, the files and the store.
//!
//! [`Recorder`] has no thread and no clock. Whoever owns it gives it each thing that happens with
//! the time, calls it again at [`Recorder::next_at`], and shows [`Recorder::shown`] after each
//! call. The sound comes the same way, so a piece never overtakes a click or an end, and the
//! orders of one call are done before the next: no start can wait behind an end.
//!
//! **The costly failures are sound recorded without a yes or after the end, and a sign that says
//! nothing is recorded while a stream is open.** So streams open only with a [`Session`], which
//! comes from a yes and is used up by closing; what a closed meeting still sends is dropped; and
//! the sign asks the streams themselves.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use crate::call_sense::{AppKey, At, CallSense, Reading};
use crate::meeting::{
    Card, CardId, CardKind, Consent, Do, Event, Fault, Hearing, Kind, Left, Meeting, MeetingNo,
    Session, Side, Sides, State, Why,
};
use crate::meeting_card::TranscribeCard;
use crate::meeting_reader::RATE;
use crate::meeting_steps::by_themselves;
use crate::meeting_store::{Gap, MeetingId, MeetingStore, NewMeeting, StartedBy, Step};
use crate::meeting_voices::{ListenNo, Said, Voice, VoiceNews, Voices};
use crate::traits::Error;

/// Free space to start with, and to go on (R-9).
pub const TO_START: u64 = 1_000_000_000;
pub const TO_GO_ON: u64 = 300_000_000;
/// The streams close by themselves when [`MeetingCapture::keep_open`] is not called for this long
/// (R-16).
pub const DEADLINE: Duration = Duration::from_secs(5);
/// How often that is called, and the disk and the sides are looked at.
const BEAT: Duration = Duration::from_secs(1);
/// A side with no frames for this long is lost, whether or not anybody said so, and is asked for
/// again (6.5). In the one run measured, sound came back 2 to 3 seconds after a device change.
pub const NO_FRAMES: Duration = Duration::from_secs(4);
/// A microphone that gives pure zeros for this long is told: a person who is silent does not give
/// them, one that is muted or broken does.
const ZEROS: Duration = Duration::from_secs(10);
/// How long after the voice detector failed it is tried again (6.5).
pub const LISTEN_AGAIN: Duration = Duration::from_secs(10);
/// How long the voice detector may take to answer a piece. Then it counts as one that failed, which
/// closes nothing. As much as may wait for it (`hyperme_platform::meeting_voices`).
pub const ANSWERS: Duration = Duration::from_secs(5);
/// A piece that begins this long after the one before leaves a gap that is written down, though its
/// side was never lost.
const HOLE: Duration = Duration::from_secs(1);

/// A yes opens nothing unless the sign was seen on the screen this short a time before (R-7).
pub const SIGN_FRESH: Duration = Duration::from_secs(2);
/// How long a recording goes on with no answer about the sign (R-7). A busy main thread leaves the
/// sign on the screen, drawn by the system, so no answer is not "neither shows".
pub const NO_ANSWER: Duration = Duration::from_secs(15);
/// Every answer for this long saying that neither shows ends the recording. Mission Control or a
/// slow change of Space may hide both for longer than a second.
pub const NEITHER: Duration = Duration::from_secs(5);

/// How many samples a time holds.
pub fn samples_in(time: Duration) -> u64 {
    u64::try_from(time.as_nanos() * u128::from(RATE) / 1_000_000_000).unwrap_or(u64::MAX)
}

/// How long so many samples last.
pub fn length_of(samples: u64) -> Duration {
    Duration::from_nanos(samples.saturating_mul(1_000_000_000 / u64::from(RATE)))
}

/// A time in a meeting as the store keeps it.
pub fn millis(time: Duration) -> i64 {
    i64::try_from(time.as_millis()).unwrap_or(i64::MAX / 2)
}

/// How long the streams of one meeting may stay open (R-16). The capture renews it in
/// [`MeetingCapture::open`] and [`MeetingCapture::keep_open`] and ends it in
/// [`MeetingCapture::close`]. It asks it from a thread of its own, for the streams that are open
/// and before it keeps one that macOS has just answered with.
///
/// Two rules for that thread:
/// - It asks and keeps the stream under the lock that [`MeetingCapture::close`] takes. Else the
///   close comes between the two, and the stream stays on.
/// - Each start has a number, and an answer to any but the side's last one is closed. Else a side
///   asked for again after a hang has two streams, and the close knows of one.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lease {
    until: Option<At>,
}

impl Lease {
    pub fn renew(&mut self, now: At) {
        self.until = Some(now + DEADLINE);
    }

    pub fn end(&mut self) {
        self.until = None;
    }

    pub fn holds(&self, now: At) -> bool {
        self.until.is_some_and(|until| now <= until)
    }
}

/// The streams of a meeting. No call waits for macOS: what comes of it arrives as [`News`].
/// Dropping it closes them.
pub trait MeetingCapture {
    /// Opens one side, or opens it again: a stream that is there but gives no sound is replaced.
    /// Does nothing while that side is still being opened. macOS may answer after
    /// [`MeetingCapture::close`]: that stream is closed at once, before a frame is kept (R-16).
    fn open(&mut self, session: &Session, side: Side);
    /// Closes every stream, and stops waiting for those still being opened.
    fn close(&mut self, session: Session);
    /// The recorder is alive and records this meeting. Without it for [`DEADLINE`], the streams of
    /// that meeting close by themselves, from a thread of their own, and each side is told as
    /// [`What::Lost`]. Each meeting has its own [`Lease`]: one never keeps another's stream open.
    fn keep_open(&mut self, session: &Session);
    /// Whether any stream is open or being opened now. The truth, not what was asked for (R-7).
    fn is_open(&self) -> bool;
}

/// The app gives the real streams in a box, so that it can also say that there are none.
impl<C: MeetingCapture + ?Sized> MeetingCapture for Box<C> {
    fn open(&mut self, session: &Session, side: Side) {
        (**self).open(session, side);
    }
    fn close(&mut self, session: Session) {
        (**self).close(session);
    }
    fn keep_open(&mut self, session: &Session) {
        (**self).keep_open(session);
    }
    fn is_open(&self) -> bool {
        (**self).is_open()
    }
}

/// What the streams say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct News {
    pub meeting: MeetingNo,
    pub side: Side,
    pub what: What,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    /// Mono at [`RATE`]; `from` is the moment of its first sample.
    Sound { from: At, pcm: Vec<i16> },
    /// The user dictated for so many samples: they are written as silence (R-23), and say nothing
    /// of the microphone.
    Dictated { from: At, samples: usize },
    /// This side has stopped. The recorder asks for it again.
    Lost,
    /// macOS refuses the microphone: there is nothing to record.
    Refused,
}

/// Where the sound of the open meeting goes. Every time is counted from the start of the meeting.
pub trait MeetingFiles {
    /// Free bytes on the disk; `None` when nobody can tell.
    fn free(&self) -> Option<u64>;
    fn begin(&mut self, id: &MeetingId, sides: &[Side]) -> Result<(), Error>;
    /// Adds a piece at its own time, silence before it if there is a gap. It is on its way to the
    /// disk when this returns.
    fn write(&mut self, side: Side, from: Duration, pcm: &[i16]) -> Result<(), Error>;
    /// From `from` on, a moment that may have passed, the sound is apart, marked as held. A second
    /// one, with an earlier `from`, takes more (R-13).
    fn hold(&mut self, from: Duration) -> Result<(), Error>;
    /// The held sound joins the rest.
    fn join_hold(&mut self) -> Result<(), Error>;
    /// Deletes the held sound and everything from `cut_from` on, and closes the files. After an
    /// error the meeting stays with no end in the store, and the next launch cuts it there.
    fn close(&mut self, cut_from: Option<Duration>) -> Result<(), Error>;
}

/// What somebody who looked at the screen saw of the red sign and the red icon (R-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignSeen {
    /// When they looked, not when it is told.
    pub at: At,
    pub sign: bool,
    pub icon: bool,
    /// The screens are asleep, so nothing can show on them and nobody looks. It is not a reason to
    /// stop, and never one to start.
    pub dark: bool,
}

/// What happens outside.
#[derive(Debug)]
pub enum Input {
    Ask {
        app: Option<AppKey>,
    },
    /// ↵ or the button of "Transcribe?", with what that card said.
    Yes {
        card: CardId,
        start: NewMeeting,
        steps: Vec<Step>,
    },
    No(CardId),
    Sense(Arc<Reading>),
    KeepGoing(CardId),
    StopNow(CardId),
    Stop(MeetingId),
    StopAndDelete(MeetingId),
    /// `at` is when it happened, and the meeting ends there. One from before this meeting's card
    /// does not end it. To be given before anything else that waits: after a sleep, a tick would
    /// find the hours that passed.
    MacLeft {
        left: Left,
        at: At,
    },
    /// To be given before a yes, and every second while anything is recorded (R-7).
    Sign(SignSeen),
    Capture(News),
    /// What the voice detector says (R-53).
    Voice(VoiceNews),
    /// The time [`Recorder::next_at`] gave has come.
    Tick,
}

impl Input {
    /// The yes to `card`, on the screen as `id`. What the card said is what is kept and what runs
    /// by itself after the call: no setting is read again (R-55).
    pub fn yes(id: CardId, card: &TranscribeCard, started_ms: i64, utc_offset_min: i32) -> Self {
        Input::Yes {
            card: id,
            start: card.starts(started_ms, utc_offset_min),
            steps: by_themselves(|after| match after.step {
                Step::Notes => card.notes_by_themselves(),
                _ => false,
            }),
        }
    }
}

/// What is told once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    Closed(Ended),
    /// Ask whether to delete this meeting, now closed (R-21).
    AskDelete(MeetingId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// `None` when it could not start and left nothing. When its files could not be closed it has
    /// no end in the store, and no step runs before the next launch closes it.
    pub meeting: Option<MeetingId>,
    pub why: Why,
}

/// What is to be seen now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub state: State,
    /// The red sign and the red icon (R-7). It stays while any stream is open, also when no
    /// meeting is.
    pub recording: bool,
    pub meeting: Option<Recorded>,
    pub card: Option<Card>,
}

/// The meeting that is being recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub id: MeetingId,
    pub since: At,
    pub sides: Vec<(Side, Hears)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hears {
    /// Only zeros so far, or since it was lost: it may be refused, or nobody has made a sound yet
    /// (6.5).
    NothingYet,
    /// A microphone that has given nothing but zeros for the last 10 seconds, or more.
    OnlyZeros,
    Sound,
    Lost,
}

struct Track {
    side: Side,
    /// Since it was last lost.
    heard: bool,
    /// The end of its last sound that was not zero, or when it began.
    sounded: At,
    lost: bool,
    /// The end of its last piece.
    until: At,
    /// When its stream was last asked for: a new one needs time to speak.
    asked: At,
}

impl Track {
    fn hears(&self) -> Hears {
        let zeros = self.until.saturating_sub(self.sounded);
        if self.lost {
            Hears::Lost
        } else if self.side != Side::Them && zeros >= ZEROS {
            Hears::OnlyZeros
        } else if self.heard {
            Hears::Sound
        } else {
            Hears::NothingYet
        }
    }
}

/// The meeting whose streams are open.
struct Open {
    session: Session,
    id: MeetingId,
    start: At,
    /// The same moment by the wall clock.
    started_ms: i64,
    tracks: Vec<Track>,
    gaps: Vec<Gap>,
    /// Any side has given a sound that was not zero.
    any_sound: bool,
    /// The recorder was not called for a while and came back now: until then a missing piece says
    /// nothing of its side.
    awake: At,
    /// Until when the answers that waited for a recorder that was away may still come. Given once,
    /// until one comes in time: a recorder that is late again and again does not go on for ever.
    grace: Option<At>,
    /// The sensor looks every 2 seconds while this is kept (R-11).
    _often: Box<dyn Send + Sync>,
}

impl Open {
    fn lost(&self) -> bool {
        self.tracks.iter().any(|t| t.lost)
    }
}

/// What the voice detector has had of a side, and not answered.
#[derive(Default)]
struct Ear {
    /// When each piece without an answer began, and when it was handed on.
    waiting: VecDeque<(At, At)>,
    /// The end of the last piece, handed on or dictated.
    until: At,
    /// Since when something may be a voice.
    perhaps: Option<At>,
}

impl Ear {
    /// Up to here nobody spoke. A voice may have begun after it, also in a piece that is still on
    /// its way from the stream.
    fn nobody_until(&self) -> At {
        let heard = self.waiting.front().map_or(self.until, |(from, _)| *from);
        self.perhaps.map_or(heard, |from| from.min(heard))
    }
}

/// The voice detector's part of the open meeting: until the first voice, and no longer (12.1).
#[derive(Default)]
struct Listening {
    ears: BTreeMap<Side, Ear>,
    /// Of the last time of listening.
    no: u64,
    on: bool,
    /// It failed, and nothing has come of it since. When it is tried again.
    down: Option<At>,
}

/// Records one meeting at a time.
pub struct Recorder<C, F> {
    rules: Meeting,
    capture: C,
    files: F,
    store: Arc<dyn MeetingStore>,
    sense: Arc<dyn CallSense>,
    now: At,
    beat: At,
    card: Option<Card>,
    /// What the card of the yes being handled said.
    yes: Option<(NewMeeting, Vec<Step>)>,
    /// When the last "Transcribe?" was shown.
    asked: At,
    /// When the Mac was left, while that is being handled.
    left: Option<At>,
    open: Option<Open>,
    /// The last meeting that was written down.
    last: Option<MeetingId>,
    /// The last answer about the sign, and since when all of them say that neither shows.
    sign: Option<SignSeen>,
    neither: Option<At>,
    voices: Option<Box<dyn Voices + Send>>,
    listening: Listening,
}

impl<C, F> fmt::Debug for Recorder<C, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Recorder")
            .field("rules", &self.rules)
            .finish_non_exhaustive()
    }
}

impl<C: MeetingCapture, F: MeetingFiles> Recorder<C, F> {
    pub fn new(
        hearing: Hearing,
        capture: C,
        files: F,
        store: Arc<dyn MeetingStore>,
        sense: Arc<dyn CallSense>,
    ) -> Self {
        Recorder {
            rules: Meeting::new(hearing),
            capture,
            files,
            store,
            sense,
            now: At::ZERO,
            beat: At::ZERO,
            card: None,
            yes: None,
            asked: At::ZERO,
            left: None,
            open: None,
            last: None,
            sign: None,
            neither: None,
            voices: None,
            listening: Listening::default(),
        }
    }

    /// Before the first meeting: `voices` tells whether somebody speaks, and nothing else does. So
    /// the start with nobody (R-53) runs, and no other row about silence ([`Hearing::Voices`]).
    ///
    /// **Not to be called by the app before the owner answers OPEN 3 and OPEN 5** (spec 6.2): on both
    /// the rules hold a proposal, and not the text he approved (R-53).
    pub fn with_voices(mut self, voices: Box<dyn Voices + Send>) -> Self {
        self.rules = Meeting::new(Hearing::Voices);
        self.voices = Some(voices);
        self
    }

    pub fn shown(&self) -> Shown {
        Shown {
            state: self.rules.state(),
            recording: self.recording(),
            meeting: self.open.as_ref().map(|open| Recorded {
                id: open.id.clone(),
                since: open.start,
                sides: open.tracks.iter().map(|t| (t.side, t.hears())).collect(),
            }),
            card: self.card,
        }
    }

    /// When to send [`Input::Tick`], if nothing comes before.
    pub fn next_at(&self) -> Option<At> {
        let beat = self.recording().then_some(self.beat);
        self.rules.next_at().into_iter().chain(beat).min()
    }

    /// Takes what happened at `now`, on the clock of [`At`]. What was due by then happens first.
    pub fn handle(&mut self, now: At, input: Input) -> Vec<Told> {
        // The Mac was left then, however late it is told.
        let now = match &input {
            Input::MacLeft { at, .. } => now.min(*at),
            _ => now,
        };
        self.now = now.max(self.now);
        let mut told = Vec::new();
        self.rule(Event::Tick, &mut told);
        self.look(&mut told);
        let event = match input {
            Input::Ask { app } => Event::Ask { app },
            Input::Yes { card, start, steps } => {
                let kind = match start.started_by {
                    StartedBy::Card | StartedBy::Hand => Kind::Call,
                    StartedBy::Room => Kind::Room,
                };
                self.yes = Some((start, steps));
                Event::Yes { card, kind }
            }
            Input::No(card) => Event::No(card),
            Input::Sense(reading) => Event::Sense(reading),
            Input::KeepGoing(card) => Event::KeepGoing(card),
            Input::StopNow(card) => Event::StopNow(card),
            Input::Stop(id) if self.is_open(&id) => Event::Stop,
            Input::StopAndDelete(id) if self.is_open(&id) => Event::StopAndDelete,
            Input::StopAndDelete(id) => {
                // It had just closed by itself: somebody asked for it all the same.
                told.push(Told::AskDelete(id));
                return told;
            }
            // Not the start, which is when the yes was handled: the Mac may be left before that.
            Input::MacLeft { left, at } if self.open.is_none() || self.asked <= at => {
                self.left = Some(at);
                Event::MacLeft(left)
            }
            Input::Sign(seen) => {
                self.sign_seen(seen, &mut told);
                return told;
            }
            Input::Capture(news) => {
                self.news(news, &mut told);
                return told;
            }
            Input::Voice(news) => {
                self.voice(news, &mut told);
                return told;
            }
            Input::Stop(_) | Input::MacLeft { .. } | Input::Tick => return told,
        };
        self.rule(event, &mut told);
        self.yes = None;
        self.left = None;
        told
    }

    fn recording(&self) -> bool {
        self.open.is_some() || self.capture.is_open()
    }

    fn is_open(&self, id: &MeetingId) -> bool {
        self.open.as_ref().is_some_and(|open| open.id == *id)
    }

    /// Gives the rules an event and carries out all they order. What cannot be done ends the
    /// recording.
    fn rule(&mut self, event: Event, told: &mut Vec<Told>) {
        let mut next = Some(event);
        while let Some(event) = next {
            let mut done = Ok(());
            for order in self.rules.handle(self.now, event) {
                done = done.and(self.carry_out(order, told));
            }
            next = done.err().map(Event::MustStop);
        }
        self.keep_listening(told);
    }

    /// Listens for a voice for as long as the rules wait for one. Every change of theirs comes
    /// through here, so the detector goes at the first voice and with the end of the meeting.
    fn keep_listening(&mut self, told: &mut Vec<Told>) {
        let Some(voices) = &mut self.voices else {
            return;
        };
        let waits = self.rules.waits_for_a_voice();
        let Some(open) = self.open.as_ref().filter(|_| waits) else {
            if std::mem::take(&mut self.listening.on) {
                voices.stop();
            }
            self.listening.down = None;
            return;
        };
        if self.listening.on || self.listening.down.is_some_and(|again| self.now < again) {
            return;
        }
        self.listening.no += 1;
        self.listening.on = true;
        let sides: Vec<Side> = open.tracks.iter().map(|track| track.side).collect();
        let ears = sides.iter().map(|side| (*side, Ear::default()));
        self.listening.ears = ears.collect();
        if let Err(e) = voices.listen(ListenNo(self.listening.no), &sides) {
            self.voices_failed(&e.message, told);
        }
    }

    /// The recording goes on, and R-53 ends for this meeting (6.5).
    fn voices_failed(&mut self, why: &str, told: &mut Vec<Told>) {
        tracing::warn!("a meeting has nothing that hears voices: {why}");
        if let Some(voices) = &mut self.voices {
            voices.stop();
        }
        self.listening.on = false;
        self.listening.down = Some(self.now + LISTEN_AGAIN);
        self.rule(Event::CannotHear(true), told);
    }

    /// Takes what the detector says, unless it is of a time of listening that is over.
    fn voice(&mut self, news: VoiceNews, told: &mut Vec<Told>) {
        if !self.listening.on || news.no != ListenNo(self.listening.no) {
            return;
        }
        let (side, voice) = match news.said {
            Said::Voice(side, voice) => (side, voice),
            Said::Failed => return self.voices_failed("the detector failed", told),
        };
        let Some(ear) = self.listening.ears.get_mut(&side) else {
            return;
        };
        ear.waiting.pop_front();
        ear.perhaps = match voice {
            Voice::Perhaps { from } => Some(from),
            Voice::No | Voice::Yes { .. } => None,
        };
        let from = Some(ear.nobody_until());
        let event = match voice {
            Voice::Yes { until } => Event::Heard { side, until },
            Voice::No | Voice::Perhaps { .. } => Event::Pending { side, from },
        };
        let was_down = self.listening.down.take().is_some();
        if was_down && !self.open.as_ref().is_some_and(Open::lost) {
            self.rule(Event::CannotHear(false), told);
        }
        self.rule(event, told);
    }

    /// Hands a piece of a side to the voice detector, but for what was dictated (R-23). From the
    /// first one on the rules know up to where nobody spoke, so that a voice that began before the 5
    /// minutes and is told after them still counts (R-53).
    fn listen(&mut self, side: Side, from: At, pcm: &[i16], dictated: bool, told: &mut Vec<Told>) {
        // Nor what is held after the end (R-13).
        if !self.listening.on || self.rules.state() != State::Recording {
            return;
        }
        let (Some(voices), Some(ear)) = (&mut self.voices, self.listening.ears.get_mut(&side))
        else {
            return;
        };
        if !dictated {
            if let Err(e) = voices.hear(side, from, pcm) {
                return self.voices_failed(&e.message, told);
            }
            ear.waiting.push_back((from, self.now));
        }
        ear.until = ear.until.max(from + length_of(pcm.len() as u64));
        let from = Some(ear.nobody_until());
        self.rule(Event::Pending { side, from }, told);
    }

    fn carry_out(&mut self, order: Do, told: &mut Vec<Told>) -> Result<(), Fault> {
        match order {
            Do::Show(card) => {
                self.card = Some(card);
                if card.kind == CardKind::Transcribe {
                    self.asked = self.now;
                }
            }
            Do::Hide(id) => self.card = self.card.filter(|card| card.id != id),
            Do::Open(consent) => return self.open(consent),
            Do::Hold { from } => {
                return self.on_files(|files, start| files.hold(from.saturating_sub(start)));
            }
            Do::JoinHold => return self.on_files(|files, _| files.join_hold()),
            Do::Close {
                meeting,
                cut_from,
                why,
            } => told.push(Told::Closed(self.close(meeting, cut_from, why))),
            Do::ConfirmDelete(_) => told.extend(self.last.clone().map(Told::AskDelete)),
        }
        Ok(())
    }

    fn on_files(
        &mut self,
        work: impl FnOnce(&mut F, At) -> Result<(), Error>,
    ) -> Result<(), Fault> {
        let Some(start) = self.open.as_ref().map(|open| open.start) else {
            return Ok(());
        };
        work(&mut self.files, start).map_err(|e| self.not_written(&e))
    }

    fn not_written(&self, e: &Error) -> Fault {
        tracing::warn!("a meeting could not be written down: {e}");
        match self.less_than(TO_GO_ON) {
            true => Fault::DiskFull,
            false => Fault::NotWritten,
        }
    }

    fn less_than(&self, bytes: u64) -> bool {
        self.files.free().is_some_and(|free| free < bytes)
    }

    /// Either of the two is enough to go on (R-7), and so is a dark screen.
    fn sign_seen(&mut self, seen: SignSeen, told: &mut Vec<Told>) {
        let at = seen.at.min(self.now);
        if self.sign.is_some_and(|last| at < last.at) {
            return;
        }
        self.sign = Some(SignSeen { at, ..seen });
        self.neither = match seen.sign || seen.icon || seen.dark {
            true => None,
            false => self.neither.or(Some(at)),
        };
        if self.open.is_some() && self.neither.is_some_and(|since| at >= since + NEITHER) {
            self.rule(Event::MustStop(Fault::NoSign), told);
        }
    }

    /// The sign first: with none on the screen nothing opens. Then the row and the files: a stream
    /// never opens with nowhere to write.
    fn open(&mut self, consent: Consent) -> Result<(), Fault> {
        self.last = None;
        let (start, steps) = self.yes.take().ok_or(Fault::NotWritten)?;
        let fresh = |seen: SignSeen| seen.sign && self.now <= seen.at + SIGN_FRESH;
        if !self.sign.is_some_and(fresh) {
            return Err(Fault::NoSign);
        }
        if self.less_than(TO_START) {
            return Err(Fault::DiskFull);
        }
        let id = self
            .store
            .create(&start, &steps)
            .map_err(|e| self.not_written(&e))?;
        let session = consent.into_session();
        let sides: &[Side] = match session.sides() {
            Sides::Both => &[Side::Me, Side::Them],
            Sides::Microphone => &[Side::Room],
        };
        if let Err(e) = self.files.begin(&id, sides) {
            let fault = self.not_written(&e);
            self.delete(&id, start.started_ms);
            return Err(fault);
        }
        for side in sides {
            self.capture.open(&session, *side);
        }
        self.capture.keep_open(&session);
        self.beat = self.now + BEAT;
        self.last = Some(id.clone());
        self.open = Some(Open {
            session,
            id,
            start: self.now,
            started_ms: start.started_ms,
            tracks: sides
                .iter()
                .map(|side| Track {
                    side: *side,
                    heard: false,
                    sounded: self.now,
                    lost: false,
                    until: self.now,
                    asked: self.now,
                })
                .collect(),
            gaps: Vec::new(),
            any_sound: false,
            awake: self.now,
            grace: None,
            _often: self.sense.check_often(),
        });
        Ok(())
    }

    /// The streams first, whatever happens to the rest. A meeting that could not be written down
    /// as ended is closed at the next launch.
    fn close(&mut self, meeting: MeetingNo, cut_from: Option<At>, why: Why) -> Ended {
        let mut ended = Ended { meeting: None, why };
        let Some(open) = self.open.take_if(|o| o.session.meeting() == meeting) else {
            return ended;
        };
        self.capture.close(open.session);
        // What came after the Mac was left and before this was told.
        let left = self.left.filter(|at| *at < self.now);
        let cut_from = cut_from.into_iter().chain(left).min();
        let since_start = |at: At| at.saturating_sub(open.start);
        let closed = self.files.close(cut_from.map(since_start));
        let end = millis(since_start(cut_from.unwrap_or(self.now)));
        let ended_ms = open.started_ms + end;
        // Zeros may have come while macOS's question was on the screen.
        if why == Why::Fault(Fault::StreamsRefused) && !open.any_sound {
            self.delete(&open.id, ended_ms);
            self.last = None;
            return ended;
        }
        let lost = open.tracks.iter().filter(|t| t.lost).map(|t| Gap {
            side: t.side,
            from_ms: millis(since_start(t.until)),
            to_ms: end,
        });
        let gaps: Vec<Gap> = open
            .gaps
            .iter()
            .copied()
            .chain(lost)
            .filter(|gap| gap.from_ms < end)
            .map(|gap| Gap {
                to_ms: gap.to_ms.min(end),
                ..gap
            })
            .collect();
        // With an end in the store its sound would be read, and it may still hold what had to go.
        if let Err(e) = closed.and_then(|()| self.store.end(&open.id, ended_ms, &gaps)) {
            tracing::warn!("a meeting was not closed well, and waits for the next launch: {e}");
        }
        ended.meeting = Some(open.id);
        ended
    }

    /// A meeting that never began leaves nothing.
    fn delete(&self, id: &MeetingId, now_ms: i64) {
        if let Err(e) = self.store.delete(id, now_ms) {
            tracing::warn!("a meeting that did not start was not deleted: {e}");
        }
    }

    /// Once a second: says that it is alive, asks again for a side that is lost, and looks at the
    /// disk and at when the sign was last seen. With no meeting it says nothing, so a stream left
    /// open closes at its deadline.
    fn look(&mut self, told: &mut Vec<Told>) {
        if self.now < self.beat {
            return;
        }
        let late = self.now >= self.beat + BEAT;
        self.beat = self.now + BEAT;
        let Some(open) = &mut self.open else { return };
        self.capture.keep_open(&open.session);
        if late {
            open.awake = self.now;
        }
        let answered = self.sign.map_or(open.start, |seen| seen.at);
        let mut unseen = self.now > answered + NO_ANSWER;
        if !unseen {
            open.grace = None;
        } else if late || open.grace.is_some() {
            // It was away, and an answer may wait behind this.
            let until = *open.grace.get_or_insert(self.now + SIGN_FRESH);
            unseen = self.now > until;
        }
        let waiting = self
            .listening
            .ears
            .values()
            .filter_map(|e| e.waiting.front());
        let oldest = waiting.map(|(_, given)| *given).min();
        let silent = oldest.is_some_and(|given| self.now > given.max(open.awake) + ANSWERS);
        let before = open.lost();
        for track in &mut open.tracks {
            if self.now > track.until.max(track.asked).max(open.awake) + NO_FRAMES {
                track.lost = true;
                track.asked = self.now;
                self.capture.open(&open.session, track.side);
            }
        }
        if open.lost() && !before {
            self.rule(Event::CannotHear(true), told);
        }
        if self.listening.on && silent {
            self.voices_failed("it does not answer", told);
        }
        if self.less_than(TO_GO_ON) {
            self.rule(Event::MustStop(Fault::DiskFull), told);
        }
        if unseen {
            self.rule(Event::MustStop(Fault::NoSign), told);
        }
    }

    /// Takes what the streams say, unless it is of a meeting that has closed.
    fn news(&mut self, news: News, told: &mut Vec<Told>) {
        let Some(open) = &mut self.open else { return };
        if open.session.meeting() != news.meeting {
            return;
        }
        let Some(track) = open.tracks.iter_mut().find(|t| t.side == news.side) else {
            return;
        };
        let (from, pcm, dictated) = match news.what {
            What::Refused => {
                return self.rule(Event::MustStop(Fault::StreamsRefused), told);
            }
            What::Lost => {
                // One that is lost again before it spoke waits for its turn.
                if !std::mem::replace(&mut track.lost, true) {
                    track.asked = self.now;
                    self.capture.open(&open.session, news.side);
                }
                return self.rule(Event::CannotHear(true), told);
            }
            What::Sound { from, pcm } => (from.min(self.now), pcm, false),
            What::Dictated { from, samples } => (from.min(self.now), vec![0; samples], true),
        };
        // Nothing from before the yes (R-2).
        let early = samples_in(open.start.saturating_sub(from));
        let early = usize::try_from(early).unwrap_or(usize::MAX);
        let Some(pcm) = pcm.get(early..).filter(|pcm| !pcm.is_empty()) else {
            return;
        };
        let from = from.max(open.start);
        let was_lost = std::mem::take(&mut track.lost);
        if was_lost {
            track.heard = false;
            track.sounded = from;
        }
        if was_lost || from.saturating_sub(track.until) >= HOLE {
            open.gaps.push(Gap {
                side: news.side,
                from_ms: millis(track.until - open.start),
                to_ms: millis(from.max(track.until) - open.start),
            });
        }
        track.until = track.until.max(from + length_of(pcm.len() as u64));
        let mut they_sound = false;
        if dictated {
            // As if this time had not passed.
            track.sounded += length_of(pcm.len() as u64);
        } else if let Some(last) = pcm.iter().rposition(|sample| *sample != 0) {
            they_sound = !track.heard && news.side == Side::Them;
            track.heard = true;
            open.any_sound = true;
            track.sounded = from + length_of(last as u64 + 1);
        }
        let back = was_lost && !open.lost() && self.listening.down.is_none();
        let written = self.on_files(|files, start| files.write(news.side, from - start, pcm));
        if back {
            self.rule(Event::CannotHear(false), told);
        }
        if they_sound {
            self.rule(Event::TheySound, told);
        }
        self.listen(news.side, from, pcm, dictated, told);
        if let Err(fault) = written {
            self.rule(Event::MustStop(fault), told);
        }
    }
}
