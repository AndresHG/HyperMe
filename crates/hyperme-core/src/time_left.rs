//! How long a card that leaves by itself still has (issue 1361; spec 1276, R-30 to R-34). Pure: the
//! app asks once a second while such a card is up, and says what is true then.

use std::time::{Duration, Instant};

/// How long the card of a to-do changed by voice offers Undo. Proposed on 24 December 2026; the
/// owner has not answered yet.
pub const UNDO_FOR: Duration = Duration::from_secs(10);
/// However long the pointer stays on it, a card leaves after this long (AC-4b).
pub const AT_MOST: Duration = Duration::from_secs(60);
/// The line moves once a second, and the card asks as often.
const STEP: Duration = Duration::from_secs(1);
/// During a dictation, so the card is soon out of the way of what waits for its end.
const STEP_DICTATING: Duration = Duration::from_millis(250);

/// What is true when the card asks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Now {
    pub at: Instant,
    pub dictating: bool,
    /// Something waits for the card's place: the dictation's own message, a parked Draft.
    pub awaited: bool,
    /// Where the pointer is, when it is over the card.
    pub pointer: Option<(f64, f64)>,
}

/// What the card does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Ask again after this long.
    Wait(Duration),
    Leave,
}

/// The line along the card's bottom, full when nothing is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub left: Duration,
    pub total: Duration,
    pub running: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    pub next: Next,
    /// The card's keys belong to the app in front from now on. Said once.
    pub let_keys_go: bool,
    /// Only when it stops, goes on or starts again: in between the page moves it by itself.
    pub line: Option<Line>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Running,
    /// The pointer is on the card.
    Held,
    Dictating,
}

#[derive(Debug)]
pub struct TimeLeft {
    total: Duration,
    /// The time the line has run.
    used: Duration,
    /// The time the card has been up since it was shown or a dictation ended, the pointer's included.
    up: Duration,
    asked: Instant,
    state: State,
    /// Where the pointer was when the card appeared under it, until it moves.
    still: Option<(f64, f64)>,
    keys: bool,
}

impl TimeLeft {
    /// A card shown at `now`, and its line. It is never shown during a dictation.
    pub fn new(total: Duration, now: Now) -> (Self, Line) {
        let left = Self {
            total,
            used: Duration::ZERO,
            up: Duration::ZERO,
            asked: now.at,
            state: State::Running,
            still: now.pointer,
            keys: true,
        };
        let line = left.line();
        (left, line)
    }

    pub fn ask(&mut self, now: Now) -> Answer {
        self.count(now.at);
        let was = self.state;
        self.state = self.state_at(now);
        let over = was == State::Dictating && self.state != State::Dictating;
        if over {
            self.used = Duration::ZERO;
            self.up = Duration::ZERO;
        }
        let keys = self.keys;
        self.keys &= self.state != State::Dictating && self.up < self.total;
        Answer {
            next: self.next(over && now.awaited),
            let_keys_go: keys && !self.keys,
            line: (self.state != was).then(|| self.line()),
        }
    }

    /// The time since the last question goes to what was true then.
    fn count(&mut self, at: Instant) {
        let passed = at.saturating_duration_since(self.asked);
        self.asked = at;
        self.up += passed;
        if self.state == State::Running {
            self.used += passed;
        }
    }

    fn state_at(&mut self, now: Now) -> State {
        if now.pointer != self.still {
            self.still = None;
        }
        if now.dictating {
            State::Dictating
        } else if now.pointer.is_some() && self.still.is_none() {
            State::Held
        } else {
            State::Running
        }
    }

    fn next(&self, awaited: bool) -> Next {
        if self.state == State::Dictating {
            return Next::Wait(STEP_DICTATING);
        }
        // Used up in the same second the pointer came: someone is going for the card.
        let used_up = self.state == State::Running && self.used >= self.total;
        if awaited || used_up || self.up >= AT_MOST {
            return Next::Leave;
        }
        let mut wait = STEP.min(AT_MOST - self.up);
        if self.state == State::Running {
            wait = wait.min(self.total - self.used);
        }
        if self.keys {
            wait = wait.min(self.total - self.up);
        }
        Next::Wait(wait)
    }

    fn line(&self) -> Line {
        Line {
            left: self.total.saturating_sub(self.used),
            total: self.total,
            running: self.state == State::Running,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Option<(f64, f64)> = Some((10.0, 20.0));
    const MOVED: Option<(f64, f64)> = Some((11.0, 20.0));

    /// A card of 10 s shown at second 0, asked at the seconds a test names.
    struct Card {
        shown: Instant,
        left: TimeLeft,
    }

    impl Card {
        fn shown(pointer: Option<(f64, f64)>) -> Self {
            let shown = Instant::now();
            let (left, line) = TimeLeft::new(secs(10.0), at(shown, 0.0, pointer));
            assert_eq!(line, running(10.0));
            Self { shown, left }
        }

        fn ask(&mut self, s: f64, pointer: Option<(f64, f64)>) -> Answer {
            self.left.ask(at(self.shown, s, pointer))
        }

        fn dictating(&mut self, s: f64) -> Answer {
            self.left.ask(Now {
                dictating: true,
                ..at(self.shown, s, None)
            })
        }

        /// Asks when each answer says, with the pointer still where it is, until the card leaves.
        /// The second it leaves at, and the one its keys went at.
        fn leaves(&mut self, mut s: f64, pointer: Option<(f64, f64)>) -> (f64, Option<f64>) {
            let mut keys = None;
            for _ in 0..200 {
                let answer = self.ask(s, pointer);
                if answer.let_keys_go {
                    assert_eq!(keys, None, "the keys go once");
                    keys = Some(s);
                }
                match answer.next {
                    Next::Leave => return (s, keys),
                    Next::Wait(wait) => {
                        assert!(wait > Duration::ZERO && wait <= STEP, "{wait:?}");
                        s += wait.as_secs_f64();
                    }
                }
            }
            panic!("the card never leaves");
        }
    }

    fn secs(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }

    fn at(shown: Instant, s: f64, pointer: Option<(f64, f64)>) -> Now {
        Now {
            at: shown + secs(s),
            dictating: false,
            awaited: false,
            pointer,
        }
    }

    fn running(left: f64) -> Line {
        Line {
            left: secs(left),
            total: secs(10.0),
            running: true,
        }
    }

    fn stopped(left: f64) -> Line {
        Line {
            running: false,
            ..running(left)
        }
    }

    // AC-1, AC-3
    #[test]
    fn a_card_left_alone_leaves_with_its_keys_when_its_time_is_used() {
        assert_eq!(Card::shown(None).leaves(0.0, None), (10.0, Some(10.0)));
    }

    // AC-2
    #[test]
    fn the_line_is_told_only_when_it_stops_or_goes_on() {
        let mut card = Card::shown(None);
        assert_eq!(card.ask(3.0, None).line, None);
        assert_eq!(card.ask(4.0, ON).line, Some(stopped(6.0)));
        assert_eq!(card.ask(5.0, ON).line, None);
        assert_eq!(card.ask(6.0, None).line, Some(running(6.0)));
    }

    // AC-3, AC-4
    #[test]
    fn the_pointer_stops_the_time_and_not_the_keys() {
        let mut card = Card::shown(None);
        card.ask(3.5, ON);
        assert_eq!(
            card.leaves(3.5, ON),
            (60.0, Some(10.0)),
            "asked in time for the keys"
        );

        let mut card = Card::shown(None);
        card.ask(3.5, ON);
        card.ask(20.0, None);
        assert_eq!(
            card.leaves(20.0, None),
            (26.5, None),
            "asked in time to leave"
        );
    }

    // AC-4
    #[test]
    fn a_pointer_that_comes_in_the_last_second_keeps_the_card() {
        let mut card = Card::shown(None);
        card.ask(9.0, None);
        let answer = card.ask(10.0, ON);
        assert_eq!(answer.next, Next::Wait(STEP));
        assert_eq!(answer.line, Some(stopped(0.0)));
        assert_eq!(card.ask(15.0, None).next, Next::Leave);
    }

    // AC-4a
    #[test]
    fn a_pointer_the_card_appeared_under_counts_once_it_moves() {
        assert_eq!(Card::shown(ON).leaves(0.0, ON).0, 10.0);
        let mut card = Card::shown(ON);
        assert_eq!(card.ask(4.0, MOVED).line, Some(stopped(6.0)));
        assert_eq!(card.ask(5.0, ON).line, None, "back on the same spot");
    }

    // AC-4b
    #[test]
    fn a_pointer_that_never_leaves_does_not_keep_the_card() {
        let mut card = Card::shown(None);
        card.ask(1.0, ON);
        assert_eq!(card.leaves(1.0, ON).0, 60.0);
    }

    // AC-3, AC-5
    #[test]
    fn after_a_dictation_the_time_starts_again_without_the_keys() {
        let mut card = Card::shown(None);
        let answer = card.dictating(4.0);
        assert!(answer.let_keys_go);
        assert_eq!(answer.line, Some(stopped(6.0)));
        assert_eq!(answer.next, Next::Wait(STEP_DICTATING));
        assert_eq!(card.dictating(300.0).next, Next::Wait(STEP_DICTATING));
        assert_eq!(card.ask(301.0, None).line, Some(running(10.0)));
        assert_eq!(card.leaves(301.0, None), (311.0, None));
    }

    // AC-5
    #[test]
    fn a_card_in_the_way_leaves_when_the_dictation_is_over() {
        let mut card = Card::shown(None);
        let early = Now {
            awaited: true,
            ..at(card.shown, 3.0, None)
        };
        assert_eq!(card.left.ask(early).next, Next::Wait(STEP), "no dictation");
        card.dictating(4.0);
        let awaited = |dictating, s| Now {
            awaited: true,
            dictating,
            ..at(card.shown, s, None)
        };
        let (during, after) = (awaited(true, 5.0), awaited(false, 6.0));
        assert_eq!(card.left.ask(during).next, Next::Wait(STEP_DICTATING));
        assert_eq!(card.left.ask(after).next, Next::Leave);
    }
}
