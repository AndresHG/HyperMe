//! What the red sign of a meeting says and offers (specs/1293-meetings, R-7, R-8, R-14, R-21), and
//! when "Transcribe?" may take the keys (R-3). Plain: the window only draws it.
//!
//! **The costly failure is something recorded with nothing red on the screen.** So [`sign`] reads
//! what the recorder shows and never a flag that says "recording": the only thing held beside it
//! that makes the sign red is the start that has not been answered yet.

use std::fmt;
use std::time::Duration;

use crate::call_sense::At;
use crate::meeting::{CardId, CardKind, Fault, Side, State, Why};
use crate::meeting_ask::AskIn;
use crate::meeting_card::{
    Press, Question, TranscribeCard, call_ended, cannot_hear, elapsed, nobody_yet, still_there,
};
use crate::meeting_recorder::{Ended, Hears, Shown};
use crate::meeting_store::MeetingId;

/// Between the yes and the first sound.
pub const STARTING: &str = "Starting";
/// The meeting is over and its streams are being closed.
pub const STOPPING: &str = "Stopping";
/// They still are, after [`SLOW`].
pub const NOT_RELEASED: &str = "macOS has not released the sound yet. Nothing is being saved.";
/// Above the question of Stop and delete, for the last meeting and for one before it.
const STOPPED: &str = "Stopped";
const STOPPED_EARLIER: &str = "Stopped · an earlier meeting";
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

/// No press counts for this long after "Transcribe?" or the question of Stop and delete shows, nor
/// one on Keep going after its question does: it was meant for what was there before.
pub const SETTLE: Duration = Duration::from_millis(500);

/// "Transcribe?" while it is on the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Up {
    /// Of the page and the keys.
    pub serial: u64,
    /// Of the recorder.
    pub id: CardId,
    pub card: TranscribeCard,
    /// The app it can stop asking for, on a card that came by itself (R-46).
    pub ask_in: Option<&'static AskIn>,
    /// Whether it holds ↵ and Esc.
    pub keys: bool,
    /// When it was shown.
    pub since: At,
}

/// The one "Transcribe?" there may be, and what may be done with it. **The costly failure is a yes
/// that nobody gave, or to something else than what the card says.** So whoever answers takes the
/// card out, and what is kept here is always what was painted.
#[derive(Debug, Default)]
pub struct Asking {
    up: Option<Up>,
}

impl Asking {
    pub fn show(&mut self, up: Up) {
        self.up = Some(up);
    }

    pub fn up(&self) -> Option<&Up> {
        self.up.as_ref()
    }

    /// The recorder no longer asks.
    pub fn take(&mut self) -> Option<Up> {
        self.up.take()
    }

    /// The yes to the card with this serial: only one, and none before [`SETTLE`].
    pub fn yes(&mut self, serial: u64, now: At) -> Option<Up> {
        self.up
            .take_if(|up| up.serial == serial && now >= up.since + SETTLE)
    }

    /// The yes of a ↵ the card took. Its first half second was held by the keys already
    /// (`card_keys::LOOK_FIRST`), from a moment of their own: held here again, a ↵ kept from the app
    /// in front could be refused, and nobody would have it.
    pub fn yes_by_key(&mut self, serial: u64) -> Option<Up> {
        self.up.take_if(|up| up.serial == serial)
    }

    /// "Don't ask in …" on the card with this serial, settled as a yes is: a no, and the app.
    pub fn never(&mut self, serial: u64, now: At) -> Option<(CardId, &'static AskIn)> {
        let ask = self.settled(serial, now)?.ask_in?;
        Some((self.gone(serial)?, ask))
    }

    /// The card with this serial left the panel with no answer, which is a no to what this gives.
    pub fn gone(&mut self, serial: u64) -> Option<CardId> {
        self.up.take_if(|up| up.serial == serial).map(|up| up.id)
    }

    /// The other language, if `paint` put it on the screen. It is refused while a dictation goes on,
    /// and then the card stays as it is, and so do its yes and its message.
    pub fn change_language(&mut self, serial: u64, now: At, paint: impl FnOnce(&Up) -> bool) {
        let Some(up) = self.settled(serial, now) else {
            return;
        };
        let mut changed = up.clone();
        changed.card.change_language();
        if paint(&changed) {
            self.up = Some(changed);
        }
    }

    /// What Copy message copies (R-20).
    pub fn message(&self, serial: u64, now: At) -> Option<String> {
        self.settled(serial, now).map(|up| up.card.message())
    }

    fn settled(&self, serial: u64, now: At) -> Option<&Up> {
        self.up()
            .filter(|up| up.serial == serial && now >= up.since + SETTLE)
    }
}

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

/// What live text says on the open sign (6.2b).
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Words {
    /// Of the live text itself: that it catches up, or stopped.
    note: &'static str,
    /// The last lines, with who said them.
    said: String,
}

impl Words {
    pub fn new(note: &'static str, said: String) -> Self {
        Words { note, said }
    }

    fn text(&self) -> String {
        let both = [self.note, &self.said];
        let there = both.into_iter().filter(|part| !part.is_empty());
        there.collect::<Vec<_>>().join("\n")
    }
}

/// Never what people said: what is printed may be kept.
impl fmt::Debug for Words {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Words({:?}, {} bytes)", self.note, self.said.len())
    }
}

/// What the sign shows now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sign {
    /// Red: something is recorded, about to be, or not closed yet.
    pub red: bool,
    /// Above other apps' full-screen windows and slide shows, which would cover it: while it is red,
    /// but not while macOS asks about the microphone, whose question it must not cover.
    pub above: bool,
    /// The small line that is always there.
    pub line: String,
    /// A question or an explanation under it; empty when there is none.
    pub text: String,
    /// It has a box of one size, whatever is in it, so that new words never move a button (L-10).
    pub boxed: bool,
    /// What is in the box when there is no `text`.
    pub live: Words,
    pub acts: Vec<Act>,
}

impl Sign {
    /// The live words to draw; none when something else is in the box.
    pub fn words(&self) -> String {
        match self.boxed && self.text.is_empty() {
            true => self.live.text(),
            false => String::new(),
        }
    }
}

/// What the sign needs to know that the recorder does not show.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Held {
    /// A yes was pressed and the recorder has not answered it.
    pub starting: bool,
    /// macOS's question about the microphone has no answer yet.
    pub asking: bool,
    /// What live text says now.
    pub words: Words,
    /// The user opened it with a click.
    open: bool,
    /// Open System Settings was among its buttons since it was opened, so it stays (L-10).
    allow: bool,
    /// Stop and delete was pressed on the sign, and nobody answered its question yet; the newest
    /// last. Each keeps its question until it has its own answer.
    asks: Vec<MeetingId>,
    /// The meeting whose question is on the sign, and since when.
    asked: Option<(MeetingId, At)>,
    /// The recorder's card, and since when.
    card: Option<(CardId, At)>,
    /// The meeting that is recorded.
    meeting: Option<MeetingId>,
    /// The meeting recorded last, whose question needs no other name.
    last: Option<MeetingId>,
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
            self.last = meeting.or(self.last.as_ref()).cloned();
            self.open = false;
            self.allow = false;
        }
        self.allow = self.open && (self.allow || shown.is_some_and(no_sound_yet));
        let over = shown.is_some_and(|shown| shown.recording && shown.meeting.is_none());
        self.over = over.then(|| self.over.unwrap_or(now));
        // Answered on the page, or left there: one question, whichever place answers it.
        self.asks.retain(|id| waits(id));
        self.asked = since(self.asked.take(), self.question(shown).cloned(), now);
        let card = shown.and_then(|shown| shown.card).map(|card| card.id);
        self.card = since(self.card.take(), card, now);
    }

    /// Whether the user opened the sign of a meeting that is recorded.
    pub fn is_open(&self) -> bool {
        self.open && self.meeting.is_some()
    }

    /// The meeting whose Stop and delete the sign asks about: none while it is red.
    fn question(&self, shown: Option<&Shown>) -> Option<&MeetingId> {
        let red = self.starting || shown.is_some_and(|shown| shown.recording);
        self.asks.last().filter(|_| !red)
    }

    /// Whether a press on this button counts: Keep, Delete and Keep going only for the question on the
    /// sign, and not before [`SETTLE`], since it may come up under a pointer that presses Stop or Stop
    /// and delete. Stop now counts at once: it means the same as Stop.
    pub fn counts(&self, act: &Act, now: At) -> bool {
        match act {
            Act::Keep(id) | Act::Delete(id) => settled(self.asked.as_ref(), id, now),
            Act::KeepGoing(id) => settled(self.card.as_ref(), id, now),
            _ => true,
        }
    }

    /// A click on the words of the sign. It opens or closes the sign of a meeting; on a question that
    /// may be answered it gives the meeting left with no answer, which is never a Delete.
    pub fn clicked(&mut self, now: At) -> Option<MeetingId> {
        if self.meeting.is_some() {
            self.open = !self.open;
            return None;
        }
        let (id, _) = self.asked.take_if(|(_, since)| now >= *since + SETTLE)?;
        self.asks.retain(|other| *other != id);
        Some(id)
    }

    /// Stop and delete was pressed on the sign.
    pub fn ask(&mut self, id: MeetingId) {
        self.asks.retain(|other| *other != id);
        self.asks.push(id);
    }
}

/// The others gave no sound yet, so it may be that macOS does not allow it.
fn no_sound_yet(shown: &Shown) -> bool {
    let sides = shown.meeting.iter().flat_map(|meeting| &meeting.sides);
    sides
        .into_iter()
        .any(|side| *side == (Side::Them, Hears::NothingYet))
}

/// What shows now, and since when: `before` keeps its time while it is the same.
fn since<T: PartialEq>(before: Option<(T, At)>, shows: Option<T>, now: At) -> Option<(T, At)> {
    let shows = shows?;
    let same = before.filter(|(before, _)| *before == shows);
    Some(same.unwrap_or((shows, now)))
}

/// Whether this is what shows, and has for [`SETTLE`].
fn settled<T: PartialEq>(shows: Option<&(T, At)>, id: &T, now: At) -> bool {
    shows.is_some_and(|(shows, since)| shows == id && now >= *since + SETTLE)
}

/// The sign for what the recorder shows; `None` when there is nothing to show.
pub fn sign(shown: Option<&Shown>, held: &Held, now: At) -> Option<Sign> {
    let red = |line: &str| Sign {
        red: true,
        above: !held.asking,
        line: line.to_owned(),
        ..Sign::default()
    };
    let Some(shown) = shown.filter(|shown| shown.recording) else {
        if held.starting {
            return Some(red(STARTING));
        }
        let id = held.question(shown)?;
        let line = match held.last.as_ref().is_none_or(|last| last == id) {
            true => STOPPED,
            false => STOPPED_EARLIER,
        };
        return Some(Sign {
            line: line.to_owned(),
            text: DELETE.to_owned(),
            // Keep in the place that Stop and delete had.
            acts: vec![Act::Delete(id.clone()), Act::Keep(id.clone())],
            ..Sign::default()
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
    let unheard = cannot_hear(&meeting.sides, held.asking);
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
        sign.boxed = true;
        sign.live = held.words.clone();
        let id = || meeting.id.clone();
        sign.acts.extend([
            Act::Stop(id()),
            Act::StopAndDelete(id()),
            Act::OpenPage(id()),
        ]);
        // A question goes before it, and so do words: his own may be there already.
        let explains = no_sound_yet(shown);
        if explains && sign.text.is_empty() && held.words.said.is_empty() {
            sign.text = NO_SOUND_YET.to_owned();
        }
        // It stays when they are heard, or Stop would move as they say hello.
        if explains || held.allow {
            sign.acts.push(Act::AllowSound);
        }
    }
    Some(sign)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::lang::Lang;
    use crate::meeting::Card;
    use crate::meeting_recorder::{Input, Recorded};
    use crate::meeting_store::StartedBy;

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
            call: None,
        }
    }

    fn closed(recording: bool) -> Shown {
        Shown {
            state: State::Closed(Why::Stopped),
            recording,
            meeting: None,
            card: None,
            call: None,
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
        assert_eq!(held.clicked(s(11)), None);
        let acts = sign(Some(&shown), &held, s(11)).unwrap().acts;
        let labels: Vec<_> = acts.iter().map(Act::label).collect();
        assert_eq!(labels, ["Stop", "Stop and delete", "Open the page"]);
        let mut next = shown.clone();
        next.meeting.as_mut().unwrap().id = id("b");
        let mut after = held.clone();
        after.seen(Some(&next), s(12), |_| true);
        assert!(sign(Some(&next), &after, s(12)).unwrap().acts.is_empty());
        held.clicked(s(12));
        assert!(sign(Some(&shown), &held, s(12)).unwrap().acts.is_empty());
    }

    /// AC-36, 6.5: until the first sound of the others, a click gives the way to System Settings, and
    /// nothing says that macOS refused it. With that sound the way is gone.
    #[test]
    fn the_way_to_allow_the_sound_of_the_others() {
        let opened = |them| {
            let shown = recorded(them);
            let mut held = held(&shown, s(10));
            held.clicked(s(20));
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
            by_itself: true,
        });
        let now = sign(Some(&shown), &held(&shown, s(10)), s(21)).unwrap();
        assert!(now.red);
        assert_eq!(now.text, "Call ended. Stopping in 29 s");
        assert_eq!(now.acts, [Act::StopNow(card), Act::KeepGoing(card)]);
    }

    /// AC-6, R-14: the sign is open and somebody presses Stop as a question comes up. Stop now has its
    /// place and counts at once; Keep going counts only once the question has been there 500 ms.
    #[test]
    fn a_click_meant_for_stop_never_goes_on() {
        let mut shown = recorded(Hears::Sound);
        let mut held = held(&shown, s(10));
        held.clicked(s(11));
        let first =
            |shown: &Shown, held: &Held| sign(Some(shown), held, s(20)).unwrap().acts[0].clone();
        assert_eq!(first(&shown, &held), Act::Stop(id("a")));
        let settled = s(20) + SETTLE;
        let early = settled - Duration::from_millis(1);
        for (number, kind) in [(7, CardKind::CallEnded), (8, CardKind::StillThere)] {
            let card = CardId::for_tests(number);
            shown.card = Some(Card {
                id: card,
                kind,
                until: s(50),
                by_itself: true,
            });
            held.seen(Some(&shown), s(20), |_| true);
            assert_eq!(first(&shown, &held), Act::StopNow(card));
            assert!(held.counts(&Act::StopNow(card), s(20)));
            // The countdown is drawn again, and it is the same question.
            held.seen(Some(&shown), early, |_| true);
            assert!(!held.counts(&Act::KeepGoing(card), early));
            assert!(held.counts(&Act::KeepGoing(card), settled));
        }
        let gone = Act::KeepGoing(CardId::for_tests(7));
        assert!(!held.counts(&gone, s(30)));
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
        assert_eq!(now.acts, [Act::Delete(id("a")), Act::Keep(id("a"))]);

        let mut answered = asked.clone();
        answered.seen(Some(&shown), s(2), |_| false);
        assert_eq!(sign(Some(&shown), &answered, s(2)), None);
        assert_eq!(asked.clicked(s(2)), Some(id("a")));
        assert_eq!(asked.clicked(s(2)), None);
        assert_eq!(sign(Some(&shown), &asked, s(2)), None);
    }

    /// AC-38, R-21: the question comes up under the pointer that pressed Stop and delete, so the
    /// second click of a double-click answers nothing, wherever it lands. Nor does a click while the
    /// sign says Stopping or Starting, with a question that waits behind it.
    #[test]
    fn a_double_click_answers_no_question() {
        let mut now = held(&recorded(Hears::Sound), s(10));
        now.ask(id("a"));
        now.seen(Some(&closed(true)), s(20), |_| true);
        assert_eq!(now.clicked(s(25)), None);

        let over = closed(false);
        let answers = |of| [Act::Keep(id(of)), Act::Delete(id(of))];
        let counts = |held: &Held, of, at| answers(of).map(|act| held.counts(&act, at));
        now.seen(Some(&over), s(30), |_| true);
        let settled = s(30) + SETTLE;
        let early = settled - Duration::from_millis(1);
        // Drawn again while it is up, it is not a new question.
        now.seen(Some(&over), early, |_| true);
        assert_eq!(counts(&now, "a", early), [false, false]);
        assert_eq!(now.clicked(early), None);
        assert_eq!(counts(&now, "a", settled), [true, true]);
        assert_eq!(counts(&now, "b", settled), [false, false]);

        let mut starting = now.clone();
        starting.starting = true;
        let asked = Shown {
            state: State::Asked,
            ..closed(false)
        };
        starting.seen(Some(&asked), s(40), |_| true);
        assert_eq!(starting.clicked(s(45)), None);
        assert_eq!(counts(&starting, "a", s(45)), [false, false]);
        assert_eq!(now.clicked(settled), Some(id("a")));
    }

    /// AC-30 (6.2b, L-10): the open sign has one box for a question, for the last words and for why the
    /// others are not heard, in that order; closed it has no words; and they are never printed.
    #[test]
    fn the_open_sign_has_one_box() {
        let mut shown = recorded(Hears::NothingYet);
        let mut held = held(&shown, s(10));
        held.words = Words::new("Listening…", String::new());
        let drawn = |shown: &Shown, held: &Held| {
            let sign = sign(Some(shown), held, s(12)).unwrap();
            (sign.boxed, sign.text.clone(), sign.words())
        };
        let nothing = String::new;
        assert_eq!(drawn(&shown, &held), (false, nothing(), nothing()));
        assert!(!held.is_open());
        held.clicked(s(11));
        assert!(held.is_open());
        assert_eq!(drawn(&shown, &held), (true, NO_SOUND_YET.into(), nothing()));
        held.words = Words::new("", "Me: hello".into());
        assert_eq!(drawn(&shown, &held), (true, nothing(), "Me: hello".into()));
        assert!(!format!("{:?}", sign(Some(&shown), &held, s(12))).contains("hello"));
        shown.card = Some(Card {
            id: CardId::for_tests(3),
            kind: CardKind::CallEnded,
            until: s(40),
            by_itself: true,
        });
        let (boxed, question, words) = drawn(&shown, &held);
        assert!(boxed && question.starts_with("Call ended.") && words.is_empty());
    }

    /// AC-30 (6.2b, L-10): the others' first sound changes no button of the open sign, or another would
    /// come under the pointer; opened again it has only those it needs.
    #[test]
    fn the_first_words_of_the_others_change_no_button() {
        let shown = recorded(Hears::NothingYet);
        let mut held = held(&shown, s(10));
        held.clicked(s(11));
        held.seen(Some(&shown), s(11), |_| true);
        let acts = |shown: &Shown, held: &Held| sign(Some(shown), held, s(12)).unwrap().acts;
        let before = acts(&shown, &held);
        assert_eq!(before.last(), Some(&Act::AllowSound));
        let heard = recorded(Hears::Sound);
        held.seen(Some(&heard), s(12), |_| true);
        assert_eq!(acts(&heard, &held), before);
        for _ in 0..2 {
            held.clicked(s(13));
            held.seen(Some(&heard), s(13), |_| true);
        }
        assert_eq!(acts(&heard, &held), before[..3]);
    }

    /// AC-38, R-21: Stop and delete of a second meeting, with the first still not answered. Each
    /// keeps its question, one at a time, and an earlier meeting is never taken for the last one,
    /// also when the last one was not asked about.
    #[test]
    fn each_stop_and_delete_keeps_its_question() {
        let mut now = held(&recorded(Hears::Sound), s(10));
        now.ask(id("a"));
        let mut second = recorded(Hears::Sound);
        second.meeting.as_mut().unwrap().id = id("b");
        now.seen(Some(&second), s(20), |_| true);
        let mut not_asked = now.clone();
        let over = closed(false);
        let shown = |held: &mut Held| {
            held.seen(Some(&over), s(30), |_| true);
            let sign = sign(Some(&over), held, s(30)).unwrap();
            (sign.line, sign.acts)
        };
        let of = |name| vec![Act::Delete(id(name)), Act::Keep(id(name))];
        let earlier = (STOPPED_EARLIER.to_owned(), of("a"));
        assert_eq!(shown(&mut not_asked), earlier);

        now.ask(id("b"));
        assert_eq!(shown(&mut now), (STOPPED.to_owned(), of("b")));
        now.seen(Some(&over), s(31), |asked| *asked != id("b"));
        assert_eq!(shown(&mut now), earlier);
        assert_eq!(now.clicked(s(32)), Some(id("a")));
        assert_eq!(sign(Some(&over), &now, s(32)), None);
    }

    /// AC-5, AC-36: the sign is above full-screen windows for as long as it is red, but under macOS's
    /// question about the microphone, and then it says that macOS asks, not that something is broken.
    #[test]
    fn it_gives_way_to_the_question_of_macos() {
        let mut shown = recorded(Hears::NothingYet);
        let mut held = held(&shown, s(10));
        assert!(sign(Some(&shown), &held, s(15)).unwrap().above);
        shown.meeting.as_mut().unwrap().sides[0].1 = Hears::Lost;
        held.asking = true;
        let now = sign(Some(&shown), &held, s(15)).unwrap();
        assert!(now.red && !now.above);
        assert_eq!(now.line, "0:05 · macOS is asking about the microphone");

        let mut asked = Held::default();
        asked.ask(id("a"));
        assert!(!sign(None, &asked, s(1)).unwrap().above);
    }

    /// "Transcribe?" for a call, in Spanish, shown at second 10 with the serial 1.
    fn up() -> (Asking, CardId) {
        let id = CardId::for_tests(7);
        let config = Config::default();
        let mut asking = Asking::default();
        asking.show(Up {
            serial: 1,
            id,
            card: TranscribeCard::new(StartedBy::Hand, None, Lang::Es, &config),
            ask_in: None,
            keys: true,
            since: s(10),
        });
        (asking, id)
    }

    /// AC-2, R-1: a double press gives one yes, and nothing in the card's first 500 ms gives any, so
    /// neither does the second click of a double-click on "Start meeting".
    #[test]
    fn a_double_press_is_one_yes() {
        let (mut asking, id) = up();
        let early = s(10) + Duration::from_millis(499);
        assert_eq!(asking.yes(1, early), None);
        assert_eq!(asking.message(1, early), None);
        asking.change_language(1, early, |_| panic!("too early to paint"));
        let settled = s(10) + SETTLE;
        assert_eq!(asking.yes(2, settled), None);
        assert_eq!(asking.yes(1, settled).map(|up| up.id), Some(id));
        assert_eq!(asking.yes(1, settled), None);
        assert_eq!(asking.gone(1), None, "a yes is not a no as well");
    }

    /// A ↵ that the card's keys took is a yes whenever it comes, for that card only and once: what
    /// they took no longer reaches the app in front.
    #[test]
    fn an_enter_the_card_took_is_never_refused() {
        let (mut asking, id) = up();
        assert_eq!(asking.yes(1, s(10)), None, "a click so soon is");
        assert_eq!(asking.yes_by_key(2), None);
        assert_eq!(asking.yes_by_key(1).map(|up| up.id), Some(id));
        assert_eq!(asking.yes_by_key(1), None);
    }

    /// AC-2, R-1: a card that was closed or replaced is a no, once, and no press gives a yes after it.
    #[test]
    fn a_card_that_is_gone_is_a_no() {
        let (mut asking, id) = up();
        assert_eq!(asking.gone(2), None);
        assert_eq!(asking.gone(1), Some(id));
        assert_eq!(asking.gone(1), None);
        assert_eq!(asking.yes(1, s(20)), None);
    }

    /// AC-2, R-18, R-20: what the card shows, what Copy message copies and what the yes carries are
    /// the same, also when a change of language could not be painted, as during a dictation.
    #[test]
    fn the_yes_is_what_the_card_shows() {
        for paints in [false, true] {
            let (mut asking, id) = up();
            let mut painted = asking.up().unwrap().card.clone();
            asking.change_language(1, s(11), |up| {
                if paints {
                    painted = up.card.clone();
                }
                paints
            });
            let language = if paints { "en" } else { "es" };
            assert_eq!(asking.message(1, s(11)), Some(painted.message()));
            let up = asking.yes(1, s(12)).unwrap();
            assert_eq!(up.card, painted);
            let Input::Yes { card, start, .. } = Input::yes(up.id, &up.card, 0, 0) else {
                panic!("not a yes");
            };
            assert_eq!(card, id);
            assert!(start.language.starts_with(language), "{}", start.language);
        }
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
