//! The streams of a meeting, made up (specs/1293-meetings, section 9): a [`MeetingCapture`] that
//! follows a script, on the time a test or the rig gives it. It keeps the trait's promises, its
//! deadline among them, unless the script says otherwise.
//!
//! Each piece says when it was made ([`said_at`]), so a file shows which moments it holds.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use hyperme_core::call_sense::At;
use hyperme_core::meeting::{MeetingNo, Session, Side};
use hyperme_core::meeting_recorder::{DEADLINE, MeetingCapture, News, What, samples_in};

/// One line of the script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// The side gives only zeros, as system sound does when macOS refuses it.
    Zeros(Side),
    Sounds(Side),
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
}

#[derive(Debug, Default)]
struct Streams {
    now: At,
    meeting: Option<MeetingNo>,
    open: BTreeSet<Side>,
    /// Asked for, with no answer yet.
    opening: BTreeSet<Side>,
    stuck: BTreeSet<Side>,
    zeros: BTreeSet<Side>,
    waits: bool,
    clings: bool,
    alive: At,
    asked: usize,
    news: Vec<News>,
}

impl Streams {
    fn say(&mut self, side: Side, what: What) {
        if let Some(meeting) = self.meeting {
            self.news.push(News {
                meeting,
                side,
                what,
            });
        }
    }

    fn close(&mut self) {
        self.open.clear();
        self.opening.clear();
        self.stuck.clear();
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

    pub fn act(&self, act: Act) {
        let mut s = self.streams();
        match act {
            Act::Zeros(side) => {
                s.zeros.insert(side);
            }
            Act::Sounds(side) => {
                s.zeros.remove(&side);
            }
            Act::Stuck(side) => {
                s.stuck.insert(side);
            }
            Act::Lose(side) => {
                s.open.remove(&side);
                s.say(side, What::Lost);
            }
            Act::Wait => s.waits = true,
            Act::Answer => {
                s.waits = false;
                let mut answered = std::mem::take(&mut s.opening);
                s.open.append(&mut answered);
            }
            Act::Refuse => {
                s.close();
                s.say(Side::Me, What::Refused);
            }
            Act::Cling => s.clings = true,
        }
    }

    /// Time goes on to `to`, 100 ms at most: what the streams say of it.
    pub fn pass(&self, to: At) -> Vec<News> {
        let mut s = self.streams();
        let from = std::mem::replace(&mut s.now, to);
        for side in s.open.clone() {
            if s.stuck.contains(&side) {
                continue;
            }
            let value = match s.zeros.contains(&side) {
                true => 0,
                false => said_at(side, from),
            };
            let pcm = vec![value; samples_in(to - from) as usize];
            s.say(side, What::Sound { from, pcm });
        }
        if to > s.alive + DEADLINE {
            let closed: Vec<Side> = s.open.union(&s.opening).copied().collect();
            s.close();
            for side in closed {
                s.say(side, What::Lost);
            }
        }
        std::mem::take(&mut s.news)
    }

    /// The last meeting that asked for a stream.
    pub fn meeting(&self) -> Option<MeetingNo> {
        self.streams().meeting
    }

    /// How many times a stream was asked for.
    pub fn asked(&self) -> usize {
        self.streams().asked
    }
}

impl MeetingCapture for FakeCapture {
    fn open(&mut self, session: &Session, side: Side) {
        let mut s = self.streams();
        s.asked += 1;
        s.meeting = Some(session.meeting());
        s.open.remove(&side);
        s.stuck.remove(&side);
        if s.waits {
            s.opening.insert(side);
        } else {
            s.open.insert(side);
        }
    }

    fn close(&mut self, _: Session) {
        let mut s = self.streams();
        if !s.clings {
            s.close();
        }
    }

    fn keep_open(&mut self) {
        let mut s = self.streams();
        s.alive = s.now;
    }

    fn is_open(&self) -> bool {
        let s = self.streams();
        !(s.open.is_empty() && s.opening.is_empty())
    }
}
