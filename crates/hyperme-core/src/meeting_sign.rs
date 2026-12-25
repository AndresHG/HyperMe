//! What the red sign of a meeting says and offers (specs/1293-meetings, R-7, R-8, R-14, R-21), and
//! when "Transcribe?" may take the keys (R-3). Plain: the window only draws it.
//!
//! **The costly failure is something recorded with nothing red on the screen.** So [`sign`] reads
//! what the recorder shows and never a flag that says "recording": the only thing held beside it
//! that makes the sign red is the start that has not been answered yet.

use std::time::Duration;

use crate::call_sense::At;
use crate::meeting::{CardId, CardKind, Fault, Side, State, Why};
use crate::meeting_card::{
    Press, Question, call_ended, cannot_hear, elapsed, nobody_yet, still_there,
};
use crate::meeting_recorder::{Ended, Hears, Shown};
use crate::meeting_store::MeetingId;

/// Between the yes and the first sound.
pub const STARTING: &str = "Starting";
/// The meeting is over and its streams are being closed.
pub const STOPPING: &str = "Stopping";
/// They still are, after [`SLOW`].
pub const NOT_RELEASED: &str = "macOS has not released the sound yet. Nothing is being saved.";
/// The question of Stop and delete, as the page asks it.
pub const DELETE: &str = "Delete this meeting? Its sound is deleted, and this cannot be undone.";
/// The way out when nothing of the others is heard yet. macOS never says that it refused their
/// sound, so neither does this: perhaps nobody has spoken.
pub const NO_SOUND_YET: &str = "Perhaps nobody has spoken yet. If they are speaking, allow the Mac's sound for HyperMe in System Settings.";

/// How long the streams of a meeting that is over may take to close with nothing to say of it.
const SLOW: Duration = Duration::from_secs(3);
/// "Transcribe?" holds no key for this long after a dictation (R-3): the ↵ that comes then is for
/// the text that was dictated.
pub const AFTER_DICTATION: Duration = Duration::from_secs(30);

/// What HyperMe says of a recording that could not go on or could not start, as a title and a line;
/// `None` for one that ended as it should.
pub fn notice(ended: &Ended) -> Option<(&'static str, &'static str)> {
    let Why::Fault(fault) = ended.why else {
        return None;
    };
    let title = match ended.meeting {
        Some(_) => "Recording stopped",
        None => "Nothing was recorded",
    };
    let line = match fault {
        Fault::NoSign => "The red sign could not be shown.",
        Fault::DiskFull => "There is not enough room on the disk.",
        Fault::NotWritten => "The sound could not be saved.",
        Fault::StreamsRefused => "macOS did not give the sound.",
    };
    Some((title, line))
}

/// Whether "Transcribe?" may hold ↵ and Esc: never beside a dictation nor right after one, given
/// how long ago the last one ended.
pub fn may_hold_keys(dictating: bool, ended_ago: Option<Duration>) -> bool {
    !dictating && ended_ago.is_none_or(|ago| ago >= AFTER_DICTATION)
}

/// A button of the sign. It carries what it was drawn for, so a late click never acts on the next
/// question or the next meeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    KeepGoing(CardId),
    StopNow(CardId),
    Stop(MeetingId),
    StopAndDelete(MeetingId),
    OpenPage(MeetingId),
    /// The page of System Settings with the Mac's sound.
    AllowSound,
    Keep(MeetingId),
    Delete(MeetingId),
    Quit,
}

impl Act {
    pub fn label(&self) -> &'static str {
        match self {
            Act::KeepGoing(_) => Press::KeepGoing.label(),
            Act::StopNow(_) => Press::StopNow.label(),
            Act::Stop(_) => "Stop",
            Act::StopAndDelete(_) => "Stop and delete",
            Act::OpenPage(_) => "Open the page",
            Act::AllowSound => "Open System Settings",
            Act::Keep(_) => "Keep",
            Act::Delete(_) => "Delete meeting",
            Act::Quit => "Quit HyperMe",
        }
    }
}

/// What the sign shows now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sign {
    /// Red: something is recorded, about to be, or not closed yet.
    pub red: bool,
    /// The small line that is always there.
    pub line: String,
    /// A question or an explanation under it; empty when there is none.
    pub text: String,
    pub acts: Vec<Act>,
}

/// What the sign needs to know that the recorder does not show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Held {
    /// A yes was pressed and the recorder has not answered it.
    pub starting: bool,
    /// The user opened it with a click.
    open: bool,
    /// Stop and delete was pressed on the sign, and nobody answered its question yet.
    asks: Option<MeetingId>,
    /// The meeting shown last.
    meeting: Option<MeetingId>,
    /// Since when a stream is open with no meeting.
    over: Option<At>,
}

impl Held {
    /// What the recorder shows changed; `waits` says whether the question of Stop and delete of a
    /// meeting is still open, wherever it was asked.
    pub fn seen(&mut self, shown: Option<&Shown>, now: At, waits: impl Fn(&MeetingId) -> bool) {
        if shown.is_none_or(|shown| shown.state != State::Asked) {
            self.starting = false;
        }
        let meeting = shown
            .and_then(|shown| shown.meeting.as_ref())
            .map(|m| &m.id);
        if meeting != self.meeting.as_ref() {
            self.meeting = meeting.cloned();
            self.open = false;
        }
        let over = shown.is_some_and(|shown| shown.recording && shown.meeting.is_none());
        self.over = over.then(|| self.over.unwrap_or(now));
        // Answered on the page, or left there: one question, whichever place answers it.
        self.asks.take_if(|id| !waits(id));
    }

    /// A click on the sign. Of an open question of Stop and delete, answers the meeting that was
    /// left with no answer, which is never a Delete.
    pub fn clicked(&mut self) -> Option<MeetingId> {
        if self.meeting.is_some() {
            self.open = !self.open;
            return None;
        }
        self.asks.take()
    }

    /// Stop and delete was pressed on the sign.
    pub fn ask(&mut self, id: MeetingId) {
        self.asks = Some(id);
    }

    pub fn asks(&self) -> Option<&MeetingId> {
        self.asks.as_ref()
    }
}

/// The sign for what the recorder shows; `None` when there is nothing to show.
pub fn sign(shown: Option<&Shown>, held: &Held, now: At) -> Option<Sign> {
    let red = |line: &str| Sign {
        red: true,
        line: line.to_owned(),
        ..Sign::default()
    };
    let Some(shown) = shown.filter(|shown| shown.recording) else {
        if held.starting {
            return Some(red(STARTING));
        }
        let id = held.asks.as_ref()?;
        return Some(Sign {
            red: false,
            line: "Stopped".to_owned(),
            text: DELETE.to_owned(),
            acts: vec![Act::Keep(id.clone()), Act::Delete(id.clone())],
        });
    };
    let Some(meeting) = &shown.meeting else {
        let since = held.over.unwrap_or(now);
        if now.saturating_sub(since) < SLOW {
            return Some(red(STOPPING));
        }
        return Some(Sign {
            text: NOT_RELEASED.to_owned(),
            acts: vec![Act::Quit],
            ..red("Not recording")
        });
    };
    let mut sign = red(&elapsed(now.saturating_sub(meeting.since)));
    let unheard = cannot_hear(&meeting.sides);
    if !unheard.is_empty() {
        sign.line = format!("{} · {unheard}", sign.line);
    }
    if let Some(card) = shown.card {
        let left = card.until.saturating_sub(now);
        let question = match card.kind {
            CardKind::CallEnded => Some(call_ended(left)),
            CardKind::StillThere => Some(still_there(left)),
            CardKind::NobodyYet => Some(nobody_yet(left)),
            CardKind::Transcribe => None,
        };
        if let Some(Question { text, buttons }) = question {
            sign.text = text;
            sign.acts.extend(buttons.iter().map(|press| match press {
                Press::KeepGoing => Act::KeepGoing(card.id),
                Press::StopNow => Act::StopNow(card.id),
            }));
        }
    }
    if held.open {
        let id = || meeting.id.clone();
        sign.acts.extend([
            Act::Stop(id()),
            Act::StopAndDelete(id()),
            Act::OpenPage(id()),
        ]);
        if meeting.sides.contains(&(Side::Them, Hears::NothingYet)) {
            // A question goes before it.
            if sign.text.is_empty() {
                sign.text = NO_SOUND_YET.to_owned();
            }
            sign.acts.push(Act::AllowSound);
        }
    }
    Some(sign)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meeting::Card;
    use crate::meeting_recorder::Recorded;

    fn s(seconds: u64) -> At {
        At::from_secs(seconds)
    }

    fn id(name: &str) -> MeetingId {
        MeetingId(name.into())
    }

    /// The meeting "a", recorded since second 10.
    fn recorded(them: Hears) -> Shown {
        Shown {
            state: State::Recording,
            recording: true,
            meeting: Some(Recorded {
                id: id("a"),
                since: s(10),
                sides: vec![(Side::Me, Hears::Sound), (Side::Them, them)],
            }),
            card: None,
        }
    }

    fn closed(recording: bool) -> Shown {
        Shown {
            state: State::Closed(Why::Stopped),
            recording,
            meeting: None,
            card: None,
        }
    }

    fn held(shown: &Shown, now: At) -> Held {
        let mut held = Held::default();
        held.seen(Some(shown), now, |_| true);
        held
    }

    /// AC-5, R-7: whenever something is recorded there is a red sign, with the time and what cannot
    /// be heard; with nothing recorded there is none.
    #[test]
    fn the_sign_is_red_while_anything_is_recorded() {
        let shown = recorded(Hears::NothingYet);
        let now = sign(Some(&shown), &held(&shown, s(10)), s(17)).unwrap();
        assert!(now.red && now.acts.is_empty());
        assert_eq!(now.line, "0:07 · I can't hear the others yet");
        let shown = recorded(Hears::Sound);
        let now = sign(Some(&shown), &held(&shown, s(10)), s(3_732)).unwrap();
        assert_eq!((now.red, now.line.as_str()), (true, "1:02:02"));

        assert_eq!(sign(None, &Held::default(), s(1)), None);
        let over = closed(false);
        assert_eq!(sign(Some(&over), &held(&over, s(1)), s(1)), None);
    }

    /// R-7: the meeting is over and a stream is still open. It is red, says that nothing is saved,
    /// and shows no time that would look like another recording.
    #[test]
    fn a_stream_left_open_is_not_a_new_recording() {
        let shown = closed(true);
        let mut held = held(&shown, s(20));
        let now = sign(Some(&shown), &held, s(21)).unwrap();
        assert_eq!((now.red, now.line.as_str()), (true, STOPPING));
        held.seen(Some(&shown), s(22), |_| true);
        let now = sign(Some(&shown), &held, s(23)).unwrap();
        assert!(now.red && !now.line.contains(':'));
        assert_eq!(
            (now.text.as_str(), now.acts),
            (NOT_RELEASED, vec![Act::Quit])
        );
    }

    /// AC-5, R-7: the sign is there before the recorder gets the yes, and goes when it refuses.
    #[test]
    fn it_shows_before_the_start() {
        let mut held = Held {
            starting: true,
            ..Held::default()
        };
        let asked = Shown {
            state: State::Asked,
            ..closed(false)
        };
        held.seen(Some(&asked), s(1), |_| true);
        let now = sign(Some(&asked), &held, s(1)).unwrap();
        assert_eq!((now.red, now.line.as_str()), (true, STARTING));
        held.seen(Some(&closed(false)), s(2), |_| true);
        assert_eq!(sign(Some(&closed(false)), &held, s(2)), None);
    }

    /// AC-5, R-8: a click opens the three, another closes them, and the next meeting starts closed.
    #[test]
    fn a_click_opens_and_closes_it() {
        let shown = recorded(Hears::Sound);
        let mut held = held(&shown, s(10));
        assert_eq!(held.clicked(), None);
        let acts = sign(Some(&shown), &held, s(11)).unwrap().acts;
        let labels: Vec<_> = acts.iter().map(Act::label).collect();
        assert_eq!(labels, ["Stop", "Stop and delete", "Open the page"]);
        let mut next = shown.clone();
        next.meeting.as_mut().unwrap().id = id("b");
        let mut after = held.clone();
        after.seen(Some(&next), s(12), |_| true);
        assert!(sign(Some(&next), &after, s(12)).unwrap().acts.is_empty());
        held.clicked();
        assert!(sign(Some(&shown), &held, s(12)).unwrap().acts.is_empty());
    }

    /// AC-36, 6.5: until the first sound of the others, a click gives the way to System Settings, and
    /// nothing says that macOS refused it. With that sound the way is gone.
    #[test]
    fn the_way_to_allow_the_sound_of_the_others() {
        let opened = |them| {
            let shown = recorded(them);
            let mut held = held(&shown, s(10));
            held.clicked();
            sign(Some(&shown), &held, s(20)).unwrap()
        };
        let now = opened(Hears::NothingYet);
        assert_eq!(now.text, NO_SOUND_YET);
        assert_eq!(now.acts.last(), Some(&Act::AllowSound));
        assert!(!now.text.contains("refused") && !now.text.contains("denied"));
        let now = opened(Hears::Sound);
        assert!(now.text.is_empty() && !now.acts.contains(&Act::AllowSound));
    }

    /// AC-6, R-13, R-14: "Call ended" with its countdown, whose buttons are for that card only. The
    /// red line stays above it.
    #[test]
    fn the_question_carries_its_card() {
        let mut shown = recorded(Hears::Sound);
        let card = CardId::for_tests(7);
        shown.card = Some(Card {
            id: card,
            kind: CardKind::CallEnded,
            until: s(50),
        });
        let now = sign(Some(&shown), &held(&shown, s(10)), s(21)).unwrap();
        assert!(now.red);
        assert_eq!(now.text, "Call ended. Stopping in 29 s");
        assert_eq!(now.acts, [Act::KeepGoing(card), Act::StopNow(card)]);
    }

    /// AC-38, R-21: Stop and delete asks once the recording is over. An answer on the page takes the
    /// question away here, and a click that leaves it is never a Delete.
    #[test]
    fn the_question_of_delete_is_one() {
        let shown = closed(false);
        let mut asked = Held::default();
        asked.ask(id("a"));
        asked.seen(Some(&shown), s(1), |_| true);
        let now = sign(Some(&shown), &asked, s(1)).unwrap();
        assert!(!now.red);
        assert_eq!(now.acts, [Act::Keep(id("a")), Act::Delete(id("a"))]);

        let mut answered = asked.clone();
        answered.seen(Some(&shown), s(2), |_| false);
        assert_eq!(sign(Some(&shown), &answered, s(2)), None);
        assert_eq!(asked.clicked(), Some(id("a")));
        assert_eq!(sign(Some(&shown), &asked, s(2)), None);
    }

    /// AC-5, R-7: a recording that nobody could be shown says why it stopped, and one that did not
    /// start says that nothing was recorded; one that was stopped says nothing.
    #[test]
    fn a_fault_is_told() {
        let ended = |meeting: Option<&str>, why| Ended {
            meeting: meeting.map(id),
            why,
        };
        let no_sign = Why::Fault(Fault::NoSign);
        let line = "The red sign could not be shown.";
        let stopped = notice(&ended(Some("a"), no_sign));
        assert_eq!(stopped, Some(("Recording stopped", line)));
        let not_begun = notice(&ended(None, no_sign));
        assert_eq!(not_begun, Some(("Nothing was recorded", line)));
        assert_eq!(notice(&ended(Some("a"), Why::Stopped)), None);
    }

    /// AC-4, R-3: no key is held while the user dictates, nor for 30 seconds after.
    #[test]
    fn no_key_beside_a_dictation() {
        assert!(may_hold_keys(false, None));
        assert!(may_hold_keys(false, Some(s(30))));
        assert!(!may_hold_keys(false, Some(s(29))));
        assert!(!may_hold_keys(true, None));
    }
}
