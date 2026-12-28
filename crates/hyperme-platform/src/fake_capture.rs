//! The streams of a meeting, made up (specs/1293-meetings, section 9): a [`MeetingCapture`] that
//! follows a script, on the time a test or the rig gives it. It keeps the trait's promises, its
//! deadline among them, unless the script says otherwise.
//!
//! Each piece says when it was made ([`said_at`]), so a file shows which moments it holds. In the
//! rig a side is quiet instead, and each phrase is one value ([`Act::Says`]), which
//! [`crate::fake_reader`] turns back into its words.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hyperme_core::call_sense::At;
use hyperme_core::meeting::{MeetingNo, Session, Side};
use hyperme_core::meeting_recorder::{Lease, MeetingCapture, News, What, samples_in};

/// One line of the script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// The side gives only zeros, as system sound does when macOS refuses it.
    Zeros(Side),
    Sounds(Side),
    /// A sound that is not a voice: there, and nearly nothing.
    Quiet(Side),
    /// This value for [`PHRASE`], and then as before.
    Says(Side, i16),
    /// The user dictates: what this side gives is left out, until [`Act::Sounds`].
    Dictates(Side),
    /// Its frames stop, and nobody says so.
    Stuck(Side),
    /// It stops and says so.
    Lose(Side),
    /// What is asked for from now on does not open until [`Act::Answer`].
    Wait,
    Answer,
    /// macOS refuses the microphone.
    Refuse,
    /// Closing does nothing: only the deadline closes the streams.
    Cling,
    /// What is asked for from now on gives its first frames after 2 seconds.
    Slow,
}

/// How long a phrase takes.
pub const PHRASE: At = At::from_secs(1);

/// The streams of one meeting.
#[derive(Debug, Default)]
struct Call {
    /// Since when each gives frames.
    open: BTreeMap<Side, At>,
    /// Asked for, with no answer yet. macOS may still give one after the end.
    opening: BTreeSet<Side>,
    stuck: BTreeSet<Side>,
    lease: Lease,
}

impl Call {
    fn close(&mut self) {
        self.open.clear();
        self.stuck.clear();
        self.lease.end();
    }

    fn is_open(&self, now: At) -> bool {
        !self.open.is_empty() || (self.lease.holds(now) && !self.opening.is_empty())
    }
}

#[derive(Debug, Default)]
struct Streams {
    now: At,
    calls: BTreeMap<MeetingNo, Call>,
    /// The last meeting that asked for a stream.
    last: Option<MeetingNo>,
    /// The value of every sample of a side that does not say when it was made.
    flat: BTreeMap<Side, i16>,
    /// The phrase a side says, since when and until when.
    phrases: BTreeMap<Side, (i16, At, At)>,
    dictates: BTreeSet<Side>,
    waits: bool,
    clings: bool,
    slow: bool,
    asked: usize,
    answered_late: usize,
    expired: usize,
    news: Vec<News>,
}

impl Streams {
    /// The last meeting's streams, and where they say things.
    fn last(&mut self) -> Option<(MeetingNo, &mut Call, &mut Vec<News>)> {
        let meeting = self.last?;
        let call = self.calls.get_mut(&meeting)?;
        Some((meeting, call, &mut self.news))
    }
}

/// Clones share the same streams: one goes to the recorder, the other follows the script.
#[derive(Debug, Clone, Default)]
pub struct FakeCapture(Arc<Mutex<Streams>>);

/// The value of every sample made in the 100 ms that begin at `at`; the other side's is negative.
pub fn said_at(side: Side, at: At) -> i16 {
    let value = i16::try_from(at.as_millis() / 100 + 1).unwrap_or(i16::MAX);
    if side == Side::Them { -value } else { value }
}

impl FakeCapture {
    fn streams(&self) -> MutexGuard<'_, Streams> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is done to a side is done to the last meeting's.
    pub fn act(&self, act: Act) {
        let mut streams = self.streams();
        let s = &mut *streams;
        let now = s.now;
        match act {
            Act::Zeros(side) => {
                s.flat.insert(side, 0);
            }
            Act::Quiet(side) => {
                s.flat.insert(side, 1);
            }
            Act::Sounds(side) => {
                s.flat.remove(&side);
                s.dictates.remove(&side);
            }
            Act::Says(side, value) => {
                s.phrases.insert(side, (value, now, now + PHRASE));
            }
            Act::Dictates(side) => {
                s.dictates.insert(side);
            }
            Act::Wait => s.waits = true,
            Act::Cling => s.clings = true,
            Act::Slow => s.slow = true,
            Act::Answer => {
                s.waits = false;
                for call in s.calls.values_mut() {
                    let answered = std::mem::take(&mut call.opening);
                    if call.lease.holds(now) {
                        call.open
                            .extend(answered.into_iter().map(|side| (side, now)));
                    } else {
                        s.answered_late += answered.len();
                    }
                }
            }
            Act::Stuck(side) => {
                if let Some((_, call, _)) = s.last() {
                    call.stuck.insert(side);
                }
            }
            Act::Lose(side) => {
                if let Some((meeting, call, news)) = s.last() {
                    call.open.remove(&side);
                    news.push(News {
                        meeting,
                        side,
                        what: What::Lost,
                    });
                }
            }
            Act::Refuse => {
                if let Some((meeting, call, news)) = s.last() {
                    call.close();
                    call.opening.clear();
                    news.push(News {
                        meeting,
                        side: Side::Me,
                        what: What::Refused,
                    });
                }
            }
        }
    }

    /// As [`Act::Says`], at `at` and not at the streams' own time, which may be behind the clock: then
    /// what is said after a hang-up would count as said before it. Answers the streams' own time, and
    /// the stamp of the phrase's first sound.
    pub fn says_at(&self, side: Side, value: i16, at: At) -> (At, At) {
        let mut s = self.streams();
        let since = at.max(s.now);
        s.phrases.insert(side, (value, since, since + PHRASE));
        (s.now, since)
    }

    /// Time goes on to `to`, 100 ms at most: what the streams say of it.
    pub fn pass(&self, to: At) -> Vec<News> {
        let mut streams = self.streams();
        let s = &mut *streams;
        let from = std::mem::replace(&mut s.now, to);
        for (&meeting, call) in &mut s.calls {
            for (&side, since) in &call.open {
                if from < *since || call.stuck.contains(&side) {
                    continue;
                }
                let value = match (s.phrases.get(&side), s.flat.get(&side)) {
                    (Some((phrase, since, until)), _) if (*since..*until).contains(&from) => {
                        *phrase
                    }
                    (_, Some(flat)) => *flat,
                    _ => said_at(side, from),
                };
                let samples = samples_in(to - from) as usize;
                let what = if s.dictates.contains(&side) {
                    What::Dictated { from, samples }
                } else {
                    let pcm = vec![value; samples];
                    What::Sound { from, pcm }
                };
                s.news.push(News {
                    meeting,
                    side,
                    what,
                });
            }
            if call.is_open(from) && !call.lease.holds(to) {
                let sides = call.open.keys().chain(&call.opening);
                s.news.extend(sides.map(|&side| News {
                    meeting,
                    side,
                    what: What::Lost,
                }));
                call.close();
                s.expired += 1;
            }
        }
        std::mem::take(&mut s.news)
    }

    /// The last meeting that asked for a stream.
    pub fn meeting(&self) -> Option<MeetingNo> {
        self.streams().last
    }

    /// Whether this meeting has a stream open or being opened.
    pub fn is_open_for(&self, meeting: MeetingNo) -> bool {
        let s = self.streams();
        s.calls
            .get(&meeting)
            .is_some_and(|call| call.is_open(s.now))
    }

    /// How many starts macOS answered after their meeting had closed. Each was closed at once.
    pub fn answered_late(&self) -> usize {
        self.streams().answered_late
    }

    /// How many times the deadline closed the streams of a meeting, and not the recorder.
    pub fn expired(&self) -> usize {
        self.streams().expired
    }

    /// How many times a stream was asked for.
    pub fn asked(&self) -> usize {
        self.streams().asked
    }
}

impl MeetingCapture for FakeCapture {
    fn open(&mut self, session: &Session, side: Side) {
        let mut streams = self.streams();
        let s = &mut *streams;
        s.asked += 1;
        s.last = Some(session.meeting());
        let call = s.calls.entry(session.meeting()).or_default();
        call.lease.renew(s.now);
        call.open.remove(&side);
        call.opening.remove(&side);
        call.stuck.remove(&side);
        if s.waits {
            call.opening.insert(side);
        } else {
            let wait = if s.slow { 2 } else { 0 };
            call.open.insert(side, s.now + At::from_secs(wait));
        }
    }

    fn close(&mut self, session: Session) {
        let mut s = self.streams();
        if !s.clings
            && let Some(call) = s.calls.get_mut(&session.meeting())
        {
            call.close();
        }
    }

    fn keep_open(&mut self, session: &Session) {
        let mut s = self.streams();
        let now = s.now;
        if let Some(call) = s.calls.get_mut(&session.meeting()) {
            call.lease.renew(now);
        }
    }

    fn is_open(&self) -> bool {
        let s = self.streams();
        s.calls.values().any(|call| call.is_open(s.now))
    }
}
