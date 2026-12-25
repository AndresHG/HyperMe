//! The start with nobody (R-53): how long a recording waits to hear the first person. It needs to
//! be told that somebody speaks, and not what they say, so it works without a recognizer.

use super::{At, Card, Duration, Hearing, minutes};

/// Nobody has been heard since the start: the notice, and the end (R-53).
pub const NOBODY_NOTICE: Duration = minutes(2);
pub const NOBODY_ENDS: Duration = minutes(5);

#[derive(Debug)]
pub(super) enum Start {
    /// Nobody has been heard yet.
    Waiting {
        /// The yes, or the binding when it came later.
        from: At,
        notice: Option<Card>,
    },
    /// The hearing failed before anybody was heard: nothing closes by itself, and 6.5 asks.
    Unknown,
    /// Somebody was heard or answered, or nothing can hear.
    Over,
}

impl Start {
    pub(super) fn new(hearing: Hearing, from: At) -> Self {
        match hearing {
            Hearing::Nothing => Start::Over,
            Hearing::Voices | Hearing::Words => Start::Waiting { from, notice: None },
        }
    }

    pub(super) fn notice(&self) -> Option<Card> {
        match self {
            Start::Waiting { notice, .. } => *notice,
            Start::Unknown | Start::Over => None,
        }
    }

    /// Takes the notice away; it comes back if nobody is heard.
    pub(super) fn take_notice(&mut self) -> Option<Card> {
        match self {
            Start::Waiting { notice, .. } => notice.take(),
            Start::Unknown | Start::Over => None,
        }
    }

    pub(super) fn set_notice(&mut self, card: Card) {
        if let Start::Waiting { notice, .. } = self {
            *notice = Some(card);
        }
    }

    /// The meeting was bound now: the minutes count from here.
    pub(super) fn restart(&mut self, now: At) {
        if let Start::Waiting { from, .. } = self {
            *from = now;
        }
    }

    /// The hearing failed. Nobody can say any more that the call is empty.
    pub(super) fn fail(&mut self) {
        if let Start::Waiting { .. } = self {
            *self = Start::Unknown;
        }
    }

    /// "Keep going" ends the wait. The question of a hearing that failed comes again (6.5).
    pub(super) fn keep_going(&mut self) {
        if let Start::Waiting { .. } = self {
            *self = Start::Over;
        }
    }
}
