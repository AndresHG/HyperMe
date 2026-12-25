//! When a meeting may be recorded, and every way its recording ends (specs/1293-meetings, R-1 to
//! R-4, R-12 to R-15, R-52 and R-53). These rules live here and nowhere else.
//!
//! [`Meeting`] is given events and the time, and answers with what to do and when to call it
//! again. It opens nothing: no stream, no file, no thread, no clock. Where the spec leaves room,
//! the more careful reading is taken (specs/1293-meetings/tasks.md, "How the rules are read").
//!
//! **The costly failure is recording without a yes, or going on after the call.** So a
//! [`Consent`] is made in one place, by the card's own ↵ or button, and starting uses it up.
//! Nobody else can make one:
//!
//! ```compile_fail
//! use hyperme_core::meeting::{Consent, MeetingNo, Sides};
//! fn forged(meeting: MeetingNo, sides: Sides) -> Consent {
//!     Consent { meeting, sides }
//! }
//! ```
//!
//! and one cannot be used twice:
//!
//! ```compile_fail
//! fn twice(consent: hyperme_core::meeting::Consent) {
//!     consent.into_session();
//!     consent.into_session();
//! }
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use crate::call_sense::{AppKey, AppUse, At, Reading};

mod start;
pub use start::{NOBODY_ENDS, NOBODY_NOTICE, NOTICE_KEEPS_GOING};
use start::{ONLY_ZEROS_CLOSE, Start};

const fn minutes(n: u64) -> Duration {
    Duration::from_secs(n * 60)
}

/// "Transcribe?" closes by itself after this (R-2).
pub const ASKED: Duration = Duration::from_secs(20);
/// From the end of the call to the end of the recording (R-12).
pub const HOLD: Duration = Duration::from_secs(30);
/// An app back within this is in the same call, with no question (R-14).
pub const BACK: Duration = Duration::from_secs(2);
/// Nobody has spoken for this long (R-12). Also what a meeting may go on after its app's end
/// with one "Keep going" (R-15), and between two questions when nobody can tell if a call is on.
pub const TEN_MINUTES: Duration = minutes(10);
/// The other side has been silent for this long (R-12).
pub const THEM_SILENT: Duration = minutes(15);
/// Any meeting is asked about after this, and then each hour (R-12).
pub const LONG: Duration = minutes(120);
/// Another app's microphone and sound together for this long are another call (R-12).
pub const ANOTHER_CALL: Duration = Duration::from_secs(5);
/// A gap in its sound up to this does not start those seconds again: Firefox's stops for up to
/// 2.4 s when its microphone changes.
pub const SOUND_GAP: Duration = Duration::from_secs(3);
/// A recognizer that fails and comes back again and again hides a silence for this long (6.5).
pub const UNSURE: Duration = minutes(20);
/// Words still being recognized hold back a question about silence at most this long (6.2).
pub const PENDING: Duration = minutes(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MeetingNo(u64);

/// A card on the screen. A click carries the id of the card it was meant for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CardId(u64);

#[cfg(test)]
impl CardId {
    pub(crate) fn for_tests(id: u64) -> CardId {
        CardId(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Call,
    /// One microphone for everybody (R-6).
    Room,
}

/// What may be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sides {
    Both,
    Microphone,
}

/// Who spoke.
pub use crate::meeting_store::TurnSide as Side;

const EVERYBODY: [Side; 3] = [Side::Me, Side::Them, Side::Room];

/// What can be heard while a meeting is recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hearing {
    /// Nobody can tell a silence, so no row that needs one runs. It is not a hearing that failed
    /// (6.5), so nothing asks for it either (spec, 12.1).
    Nothing,
    /// Whether somebody speaks, on each side, without words. Enough for the start with nobody
    /// (R-53), and used for nothing after the first voice: one that misses soft voices must not
    /// end a real meeting later.
    Voices,
    /// A recognizer: every row about silence runs (R-12).
    Words,
}

/// The user's yes to one meeting. Only [`Meeting`] makes it, and it cannot be copied.
#[derive(Debug, PartialEq, Eq)]
pub struct Consent {
    meeting: MeetingNo,
    sides: Sides,
}

/// A recording that was started with a yes. Only its owner can open a lost side again.
#[derive(Debug, PartialEq, Eq)]
pub struct Session {
    meeting: MeetingNo,
    sides: Sides,
}

impl Consent {
    /// Starting uses the yes up.
    pub fn into_session(self) -> Session {
        Session {
            meeting: self.meeting,
            sides: self.sides,
        }
    }
}

impl Session {
    pub fn meeting(&self) -> MeetingNo {
        self.meeting
    }

    pub fn sides(&self) -> Sides {
        self.sides
    }
}

/// The Mac was left (R-12): the recording closes at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    Asleep,
    Locked,
    LoggedOut,
    OtherUser,
    Quit,
}

/// The recording cannot go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// Neither the sign nor the red icon can be shown (R-7).
    NoSign,
    DiskFull,
    /// The store or the files failed, with room on the disk.
    NotWritten,
    StreamsRefused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Stopped,
    /// The question had no answer in time.
    Unanswered,
    /// Nobody was heard in the first minutes (R-53).
    NobodyHeard,
    AnotherCall,
    MacLeft(Left),
    Fault(Fault),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CardKind {
    /// "Transcribe?"
    Transcribe,
    /// "Call ended. Stopping in 30 s"
    CallEnded,
    /// "Still in the meeting?"
    StillThere,
    /// "I haven't heard anyone yet. I'll stop in 3 minutes": not a hold (R-53).
    NobodyYet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Card {
    pub id: CardId,
    pub kind: CardKind,
    /// When it goes by itself: "Transcribe?" starts nothing, the others stop the recording.
    pub until: At,
}

impl Card {
    /// Only "Transcribe?" may take ↵ and Esc (R-52); R-3 says when.
    pub fn takes_keys(&self) -> bool {
        self.kind == CardKind::Transcribe
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Asked,
    Recording,
    /// Still recording, in separate files that only "Keep going" joins to the meeting (R-13).
    Closing,
    Closed(Why),
}

#[derive(Debug, Clone)]
pub enum Event {
    /// Show "Transcribe?". `app`: the one the card names, if a call brought it.
    Ask {
        app: Option<AppKey>,
    },
    Yes {
        card: CardId,
        kind: Kind,
    },
    /// Esc on "Transcribe?".
    No(CardId),
    Sense(Arc<Reading>),
    /// Speech, up to the moment it was said, however late its text came. With
    /// [`Hearing::Voices`], a voice.
    Heard {
        side: Side,
        until: At,
    },
    /// The start of the words that are still being recognized, or of a voice that a detector has
    /// not confirmed yet; `None`: there are none. To be told,
    /// like [`Event::CannotHear`], before the tick of the same moment: these rules cannot wait for
    /// what they have not been told.
    Pending {
        side: Side,
        from: Option<At>,
    },
    /// Whether a recognizer, a voice detector or a side is down (6.5). A meeting starts as if none
    /// were: said again after each [`Do::Open`] when one is.
    CannotHear(bool),
    /// The others' side gave a sound that is not zero. Until then nobody knows whether macOS lets
    /// it be heard (6.5). Only the first of a meeting counts.
    TheySound,
    KeepGoing(CardId),
    StopNow(CardId),
    Stop,
    StopAndDelete,
    MacLeft(Left),
    MustStop(Fault),
    /// The time [`Meeting::next_at`] gave has come.
    Tick,
}

/// What to do, in the order given.
#[derive(Debug, PartialEq, Eq)]
pub enum Do {
    Show(Card),
    Hide(CardId),
    /// Open the streams. The only place a [`Consent`] comes out of.
    Open(Consent),
    /// From `from` on, a moment that may have passed, the sound goes to files marked as held. A
    /// second one before the end of the first has an earlier `from` and takes more.
    Hold {
        from: At,
    },
    /// The held files join the meeting.
    JoinHold,
    /// Close the streams, delete the held files and everything from `cut_from` on.
    Close {
        meeting: MeetingNo,
        cut_from: Option<At>,
        why: Why,
    },
    /// Ask whether to delete the meeting, now that its streams are closed (R-21).
    ConfirmDelete(MeetingNo),
}

/// The app a meeting belongs to (R-12).
#[derive(Debug)]
struct Bound {
    app: AppKey,
    /// Since when it uses the microphone; `None`: it let go.
    since: Option<At>,
    /// The last moment it was known to use it.
    seen: At,
}

/// What came after the end, or after a question, until somebody answers (R-13).
#[derive(Debug)]
struct Hold {
    from: At,
    /// None in the first 2 seconds after a release (R-14).
    card: Option<Card>,
}

/// A listed app that took the microphone after the yes: another call, or the first one of a meeting
/// bound to none.
#[derive(Debug)]
struct Run {
    first: At,
    /// The microphone and the sound are both on.
    on: bool,
    /// When they stopped being so.
    off_at: At,
}

#[derive(Debug)]
struct Recording {
    meeting: MeetingNo,
    kind: Kind,
    hearing: Hearing,
    yes: At,
    bound: Option<Bound>,
    hold: Option<Hold>,
    start: Start,
    /// The apps that have held the microphone since the yes or before: none of them is a new call.
    /// `None` until something could be read.
    older: Option<BTreeSet<AppKey>>,
    runs: BTreeMap<AppKey, Run>,
    /// Nothing can be read since a moment: the runs stand, and none comes due.
    blind: bool,
    /// From when the last "Keep going" counts: the start of the hold it joined.
    kept: Option<At>,
    /// When it was pressed. Nothing before it is deleted for an end that is found later.
    clicked: At,
    /// The next question by the clock alone.
    long: At,
    heard: BTreeMap<Side, At>,
    pending: BTreeMap<Side, At>,
    /// Since when a recognizer, a voice detector or a side is down.
    deaf: Option<At>,
    /// When the last one was back, or the notice was answered: silence counts from there.
    hears: At,
    /// The others' side has given a sound that is not zero.
    they_sound: bool,
}

/// What comes due, the first first when several do at once.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Row {
    AnotherCall(AppKey),
    HoldEnds,
    /// The app did not come back: show the card.
    Released,
    /// R-53's end, and its notice.
    Nobody,
    /// Until when it stays up.
    Notice(At),
    Ask(CardKind),
}

#[derive(Debug)]
enum Phase {
    Idle,
    Asked { card: Card, app: Option<AppKey> },
    Recording(Box<Recording>),
    Closed(Why),
}

/// The rules of one user's meetings, one at a time.
#[derive(Debug)]
pub struct Meeting {
    hearing: Hearing,
    now: At,
    reading: Arc<Reading>,
    phase: Phase,
    cards: u64,
    meetings: u64,
}

impl Meeting {
    /// `hearing`: what will run during the meetings, and tell what it hears.
    pub fn new(hearing: Hearing) -> Self {
        Meeting {
            hearing,
            now: At::ZERO,
            reading: Arc::new(Reading::Unreadable { since: At::ZERO }),
            phase: Phase::Idle,
            cards: 0,
            meetings: 0,
        }
    }

    pub fn state(&self) -> State {
        match &self.phase {
            Phase::Idle => State::Idle,
            Phase::Asked { .. } => State::Asked,
            Phase::Recording(r) if r.hold.is_some() => State::Closing,
            Phase::Recording(_) => State::Recording,
            Phase::Closed(why) => State::Closed(*why),
        }
    }

    /// Whether something that hears voices and no words is still of use: until the first voice, or
    /// "Keep going", and never after it in the same meeting (12.1).
    pub fn waits_for_a_voice(&self) -> bool {
        matches!(&self.phase, Phase::Recording(r)
            if r.hearing == Hearing::Voices && !matches!(r.start, Start::Over))
    }

    /// When to send [`Event::Tick`], if nothing comes before.
    pub fn next_at(&self) -> Option<At> {
        match &self.phase {
            Phase::Asked { card, .. } => Some(card.until),
            Phase::Recording(r) => r.next(self.now).map(|(at, _)| at),
            Phase::Idle | Phase::Closed(_) => None,
        }
    }

    /// Takes an event at `now`. What was due by then happens first, so a click that comes when
    /// the time is up is late.
    pub fn handle(&mut self, now: At, event: Event) -> Vec<Do> {
        let now = now.max(self.now);
        let mut out = Vec::new();
        self.run_due(now, &mut out);
        self.now = now;
        self.take(event, &mut out);
        self.run_due(now, &mut out);
        out
    }

    fn card(&mut self, kind: CardKind, until: At) -> Card {
        self.cards += 1;
        Card {
            id: CardId(self.cards),
            kind,
            until,
        }
    }

    /// Everything due by `now`, each thing at its own time, also when this comes late.
    fn run_due(&mut self, now: At, out: &mut Vec<Do>) {
        while let Some(at) = self.next_at().filter(|at| *at <= now) {
            self.now = self.now.max(at);
            match &self.phase {
                Phase::Asked { card, .. } => {
                    out.push(Do::Hide(card.id));
                    self.phase = Phase::Idle;
                }
                Phase::Recording(r) => {
                    if let Some((_, row)) = r.next(self.now) {
                        self.fire(row, out);
                    }
                }
                Phase::Idle | Phase::Closed(_) => {}
            }
        }
    }

    fn fire(&mut self, row: Row, out: &mut Vec<Do>) {
        let now = self.now;
        let Phase::Recording(r) = &mut self.phase else {
            return;
        };
        match row {
            Row::AnotherCall(app) => {
                // The first call joined after a yes given with no call is this meeting's (R-12).
                let microphone = self.reading.app(&app).and_then(|a| a.microphone);
                if r.can_bind() {
                    r.runs.remove(&app);
                    r.bound = Some(Bound {
                        app,
                        since: microphone.map(|m| m.at),
                        seen: now,
                    });
                    r.hide_notice(out);
                    r.start.restart(now);
                } else {
                    let first = r.runs.get(&app).map(|run| run.first);
                    self.close(Why::AnotherCall, first, out);
                }
            }
            Row::HoldEnds => self.close(Why::Unanswered, None, out),
            // Counted from when it is known: an end found late leaves the same time to answer.
            Row::Released => self.show(CardKind::CallEnded, now + (HOLD - BACK), out),
            Row::Nobody => self.close(Why::NobodyHeard, None, out),
            Row::Notice(until) => {
                let card = self.card(CardKind::NobodyYet, until);
                if let Phase::Recording(r) = &mut self.phase {
                    r.start.set_notice(card);
                    out.push(Do::Show(card));
                }
            }
            Row::Ask(kind) => self.ask(now, kind, out),
        }
    }

    /// Opens a hold with its card.
    fn ask(&mut self, from: At, kind: CardKind, out: &mut Vec<Do>) {
        if let Phase::Recording(r) = &mut self.phase {
            r.hold_from(from, out);
        }
        self.show(kind, self.now + HOLD, out);
    }

    /// Shows the hold's card, in the place of the one it has.
    fn show(&mut self, kind: CardKind, until: At, out: &mut Vec<Do>) {
        let card = self.card(kind, until);
        if let Phase::Recording(r) = &mut self.phase
            && let Some(hold) = &mut r.hold
        {
            out.extend(hold.card.replace(card).map(|old| Do::Hide(old.id)));
            out.push(Do::Show(card));
        }
    }

    /// Every end of a recording comes through here. The hold is never kept.
    fn close(&mut self, why: Why, from: Option<At>, out: &mut Vec<Do>) {
        let Phase::Recording(r) = &mut self.phase else {
            return;
        };
        r.hide_notice(out);
        let held = r.hold.as_ref().map(|h| h.from);
        if let Some(card) = r.hold.as_ref().and_then(|h| h.card) {
            out.push(Do::Hide(card.id));
        }
        out.push(Do::Close {
            meeting: r.meeting,
            cut_from: held.into_iter().chain(from).min(),
            why,
        });
        self.phase = Phase::Closed(why);
    }

    fn take(&mut self, event: Event, out: &mut Vec<Do>) {
        match event {
            Event::Ask { app } => {
                if matches!(self.phase, Phase::Idle | Phase::Closed(_)) {
                    let card = self.card(CardKind::Transcribe, self.now + ASKED);
                    out.push(Do::Show(card));
                    self.phase = Phase::Asked { card, app };
                }
            }
            Event::Yes { card: id, kind } => self.yes(id, kind, out),
            Event::No(id) => {
                if matches!(&self.phase, Phase::Asked { card, .. } if card.id == id) {
                    self.leave(None, out);
                }
            }
            Event::Sense(reading) => {
                self.reading = reading;
                self.sense(out);
            }
            Event::Heard { side, until } => {
                if let Phase::Recording(r) = &mut self.phase {
                    let until = until.min(self.now);
                    let last = r.heard.entry(side).or_insert(until);
                    *last = until.max(*last);
                    if until >= r.yes {
                        r.hide_notice(out);
                        r.start = Start::Over;
                    }
                }
            }
            Event::Pending { side, from } => {
                if let Phase::Recording(r) = &mut self.phase {
                    match from {
                        // Older words are of the meeting before.
                        Some(from) if from < r.yes => None,
                        Some(from) => r.pending.insert(side, from),
                        None => r.pending.remove(&side),
                    };
                }
            }
            Event::CannotHear(true) => {
                if let Phase::Recording(r) = &mut self.phase {
                    r.hide_notice(out);
                    r.start.fail();
                    r.pending.clear();
                    r.deaf.get_or_insert(self.now);
                }
            }
            Event::CannotHear(false) => {
                if let Phase::Recording(r) = &mut self.phase
                    && r.deaf.take().is_some()
                {
                    r.hears = self.now;
                }
            }
            Event::TheySound => {
                if let Phase::Recording(r) = &mut self.phase
                    && !std::mem::replace(&mut r.they_sound, true)
                    && !ONLY_ZEROS_CLOSE
                {
                    // Nothing was counted before, so nothing is due at once.
                    r.start.restart(self.now);
                }
            }
            Event::KeepGoing(id) => self.keep_going(id, out),
            Event::StopNow(id) => {
                if self.hold_card() == Some(id) || self.notice() == Some(id) {
                    self.close(Why::Stopped, None, out);
                }
            }
            Event::Stop => self.close(Why::Stopped, None, out),
            Event::StopAndDelete => {
                self.close(Why::Stopped, None, out);
                // Also when it had just closed by itself: somebody asked for it.
                if self.meetings > 0 {
                    out.push(Do::ConfirmDelete(MeetingNo(self.meetings)));
                }
            }
            Event::MacLeft(left) => self.leave(Some(Why::MacLeft(left)), out),
            Event::MustStop(fault) => self.leave(Some(Why::Fault(fault)), out),
            Event::Tick => {}
        }
    }

    /// Ends what is there: the question, or the recording for this reason.
    fn leave(&mut self, why: Option<Why>, out: &mut Vec<Do>) {
        if let Phase::Asked { card, .. } = &self.phase {
            out.push(Do::Hide(card.id));
            self.phase = Phase::Idle;
        } else if let Some(why) = why {
            self.close(why, None, out);
        }
    }

    /// The one place where a [`Consent`] is made (R-1).
    fn yes(&mut self, id: CardId, kind: Kind, out: &mut Vec<Do>) {
        let app = match &mut self.phase {
            Phase::Asked { card, app } if card.id == id => app.take(),
            _ => return,
        };
        let now = self.now;
        self.meetings += 1;
        let meeting = MeetingNo(self.meetings);
        let app = match kind {
            Kind::Room => None,
            Kind::Call => app.or_else(|| match &*self.reading {
                Reading::Apps(apps) => only_app(apps.iter()),
                Reading::Unreadable { .. } => None,
            }),
        };
        out.push(Do::Hide(id));
        out.push(Do::Open(Consent {
            meeting,
            sides: match kind {
                Kind::Call => Sides::Both,
                Kind::Room => Sides::Microphone,
            },
        }));
        self.phase = Phase::Recording(Box::new(Recording {
            meeting,
            kind,
            hearing: self.hearing,
            yes: now,
            // As if it were in use at the yes: if it is not, its end is the yes.
            bound: app.map(|app| Bound {
                app,
                since: Some(now),
                seen: now,
            }),
            hold: None,
            start: Start::new(self.hearing, now),
            older: None,
            runs: BTreeMap::new(),
            blind: false,
            kept: None,
            clicked: now,
            long: now + LONG,
            heard: BTreeMap::new(),
            pending: BTreeMap::new(),
            deaf: None,
            hears: now,
            they_sound: false,
        }));
        self.sense(out);
    }

    fn hold_card(&self) -> Option<CardId> {
        match &self.phase {
            Phase::Recording(r) => r.hold.as_ref()?.card.map(|c| c.id),
            _ => None,
        }
    }

    fn notice(&self) -> Option<CardId> {
        match &self.phase {
            Phase::Recording(r) => r.start.notice().map(|c| c.id),
            _ => None,
        }
    }

    fn keep_going(&mut self, id: CardId, out: &mut Vec<Do>) {
        if NOTICE_KEEPS_GOING
            && self.notice() == Some(id)
            && let Phase::Recording(r) = &mut self.phase
        {
            // Not `kept`: there is no hold to join, and a call may still be joined after it (R-12).
            r.hide_notice(out);
            r.start.keep_going();
            r.hears = self.now;
            r.clicked = self.now;
            return;
        }
        if self.hold_card() != Some(id) {
            return;
        }
        if let Phase::Recording(r) = &mut self.phase
            && let Some(hold) = r.hold.take()
        {
            out.push(Do::Hide(id));
            out.push(Do::JoinHold);
            r.start.keep_going();
            // It answers every row that was due. A hold found late began long ago, and the next
            // question is not due for that.
            r.kept = Some(hold.from.max(self.now.saturating_sub(HOLD)));
            r.clicked = self.now;
            while r.long <= self.now {
                r.long += minutes(60);
            }
        }
    }

    /// Compares the meeting with what the sensor says now: the state counts, not the notice.
    fn sense(&mut self, out: &mut Vec<Do>) {
        let now = self.now;
        let Phase::Recording(r) = &mut self.phase else {
            return;
        };
        let Reading::Apps(apps) = &*self.reading else {
            r.blind = true;
            return;
        };
        r.other_calls(apps, now);

        let Some(bound) = &mut r.bound else { return };
        let line = apps.iter().find(|a| a.app == bound.app);
        let Some(microphone) = line.and_then(|a| a.microphone) else {
            if bound.since.take().is_some() {
                let from = line.and_then(|a| a.released).unwrap_or(bound.seen);
                self.release(from.min(now), out);
            }
            return;
        };
        let (before, last) = (bound.since.replace(microphone.at), bound.seen);
        // The reading's own time, however late it comes.
        let seen = line.and_then(|a| a.microphone_last_seen).unwrap_or(last);
        bound.seen = seen.min(now).max(last);
        match before {
            // It let go and took it again between two readings, or nothing could be read. Longer
            // than R-14's 2 seconds, nobody knows if it is the same call.
            Some(since) if since != microphone.at => {
                if microphone.at > last + BACK {
                    self.release(last, out);
                }
            }
            Some(_) => {}
            None => match &r.hold {
                // The same call (R-14): the card had not come yet.
                Some(Hold { card: None, .. }) => {
                    r.hold = None;
                    out.push(Do::JoinHold);
                }
                Some(_) => {}
                // Back after "Keep going": it may be another call (R-15).
                None => {
                    let from = microphone.at.max(r.clicked).min(now);
                    self.ask(from, CardKind::CallEnded, out);
                }
            },
        }
    }

    /// The bound app let go at `end`. What a click kept stays: then nobody knows how long the app
    /// has been gone, so the card does not wait for R-14's 2 seconds.
    fn release(&mut self, end: At, out: &mut Vec<Do>) {
        let Phase::Recording(r) = &mut self.phase else {
            return;
        };
        let before_click = end < r.clicked;
        r.hold_from(end.max(r.clicked), out);
        match r.hold.as_ref().and_then(|h| h.card) {
            // A question that was up becomes this one, and ends when it was going to.
            Some(card) if card.kind == CardKind::StillThere => {
                self.show(CardKind::CallEnded, card.until, out);
            }
            None if before_click => self.show(CardKind::CallEnded, self.now + HOLD, out),
            _ => {}
        }
    }
}

impl Recording {
    /// Whether the first call that comes is this meeting's (R-12).
    fn can_bind(&self) -> bool {
        self.kind == Kind::Call && self.bound.is_none() && self.kept.is_none()
    }

    fn hide_notice(&mut self, out: &mut Vec<Do>) {
        let notice = self.start.take_notice();
        out.extend(notice.map(|card| Do::Hide(card.id)));
    }

    /// Opens the hold, or makes the open one begin earlier.
    fn hold_from(&mut self, from: At, out: &mut Vec<Do>) {
        match &mut self.hold {
            Some(hold) if hold.from <= from => return,
            Some(hold) => hold.from = from,
            None => self.hold = Some(Hold { from, card: None }),
        }
        self.hide_notice(out);
        out.push(Do::Hold { from });
    }

    /// Follows the listed apps that took the microphone after the yes (R-12).
    fn other_calls(&mut self, apps: &[AppUse], now: At) {
        // An app is older until it is read without the microphone, or its new start is seen. One
        // that took it just before the yes can be told just after.
        let yes = self.yes;
        let known = |app: &AppKey| self.older.as_ref().is_none_or(|older| older.contains(app));
        let older: BTreeSet<AppKey> = apps
            .iter()
            .filter(|a| {
                a.microphone.is_some_and(|m| match m.seen {
                    true => m.at <= yes,
                    false => known(&a.app),
                })
            })
            .map(|a| a.app.clone())
            .collect();
        if self.can_bind() && self.older.is_some() && !older.iter().all(known) {
            // It was there at the yes: that rule, not the later one.
            self.bound =
                only_app(apps.iter().filter(|a| older.contains(&a.app))).map(|app| Bound {
                    app,
                    since: Some(yes),
                    seen: yes,
                });
        }
        let bound = self.bound.as_ref().map(|b| &b.app);
        let calls: BTreeMap<&AppKey, At> = apps
            .iter()
            .filter(|a| a.app.is_call_app() && Some(&a.app) != bound && !older.contains(&a.app))
            .filter_map(|a| Some((&a.app, a.microphone?.at.max(a.sound?.at))))
            .collect();
        let was_blind = std::mem::take(&mut self.blind);
        if was_blind {
            // One that is over by now may have ended long ago: a new one is not joined to it.
            self.runs
                .retain(|app, run| !run.on || calls.contains_key(app));
        }
        for (app, run) in &mut self.runs {
            if !calls.contains_key(app) {
                if run.on {
                    run.on = false;
                    run.off_at = now;
                }
            } else if was_blind && run.on {
                // Nobody saw it stop, so its first moment stands, but for what a click kept, and
                // for 10 minutes at most: a real meeting may lie in between.
                let longest = now.saturating_sub(TEN_MINUTES);
                run.first = run.first.max(self.clicked).max(longest);
            }
        }
        for (app, from) in calls {
            let run = self.runs.entry(app.clone()).or_insert(Run {
                first: from,
                on: true,
                off_at: from,
            });
            if !run.on {
                if from > run.off_at + SOUND_GAP {
                    run.first = from;
                }
                run.on = true;
            }
        }
        self.older = Some(older);
    }

    /// The last moment that answers a question about silence.
    fn quiet_since(&self, sides: &[Side]) -> At {
        self.last_sign(sides).max(self.hears)
    }

    /// The last speech or "Keep going"; the yes, if there was none.
    fn last_sign(&self, sides: &[Side]) -> At {
        let heard = sides.iter().filter_map(|side| self.heard.get(side));
        let last = heard.copied().chain(self.kept).max();
        last.unwrap_or(self.yes).max(self.yes)
    }

    /// When a silence of this length is a question. Words said within it that are still being
    /// recognized put it off, for 2 minutes at most.
    fn silent_at(&self, sides: &[Side], length: Duration) -> At {
        self.unless_pending(sides, self.quiet_since(sides) + length)
    }

    fn unless_pending(&self, sides: &[Side], due: At) -> At {
        let waits = sides
            .iter()
            .any(|side| self.pending.get(side).is_some_and(|from| *from < due));
        if waits { due + PENDING } else { due }
    }

    /// The next thing due, never before `now`.
    fn next(&self, now: At) -> Option<(At, Row)> {
        let mut rows = Vec::new();
        let due = |run: &Run| run.on && !self.blind;
        for (app, run) in self.runs.iter().filter(|(_, run)| due(run)) {
            rows.push((run.first + ANOTHER_CALL, Row::AnotherCall(app.clone())));
        }
        match &self.hold {
            Some(Hold {
                card: Some(card), ..
            }) => rows.push((card.until, Row::HoldEnds)),
            Some(hold) => rows.push((hold.from + BACK, Row::Released)),
            None => self.questions(&mut rows),
        }
        rows.into_iter().min().map(|(at, row)| (at.max(now), row))
    }

    /// The rows of R-12 that ask, with no hold open.
    fn questions(&self, rows: &mut Vec<(At, Row)>) {
        use CardKind::{CallEnded, StillThere};
        rows.push((self.long, Row::Ask(StillThere)));
        let words = self.hearing == Hearing::Words;
        match &self.start {
            Start::Waiting { .. } if self.only_zeros() && !ONLY_ZEROS_CLOSE => self.unsure(rows),
            Start::Waiting { from, notice } => self.nobody(*from, notice.is_none(), rows),
            Start::Unknown => self.unsure(rows),
            Start::Over if words => self.unsure(rows),
            Start::Over => {}
        }
        if words && self.deaf.is_none() {
            self.silences(rows);
        }
        if self.kind == Kind::Room {
            return;
        }
        // Nobody can tell that a call is on: the app is gone, no app is bound, or no reading has
        // come that saw it. The checks every 2 seconds keep putting this off.
        let (known, kind) = match &self.bound {
            None => (self.yes, StillThere),
            Some(bound) if bound.since.is_some() => (bound.seen, StillThere),
            Some(bound) => (bound.seen, CallEnded),
        };
        let from = self.kept.map_or(known, |kept| kept.max(known));
        rows.push((from + TEN_MINUTES, Row::Ask(kind)));
    }

    /// The others may be speaking, and macOS keeps their sound from us.
    fn only_zeros(&self) -> bool {
        self.kind == Kind::Call && !self.they_sound
    }

    /// Nobody has been heard since `from` (R-53).
    fn nobody(&self, from: At, no_notice: bool, rows: &mut Vec<(At, Row)>) {
        let ends = self.unless_pending(&EVERYBODY, from + NOBODY_ENDS);
        // A call that is being joined is waited for: its 5 seconds are already running.
        let joining = self.runs.values().filter(|run| run.on && self.can_bind());
        let joined = joining.map(|run| run.first + ANOTHER_CALL).max();
        rows.push((ends.max(joined.unwrap_or(ends)), Row::Nobody));
        if no_notice {
            rows.push((from + NOBODY_NOTICE, Row::Notice(from + NOBODY_ENDS)));
        }
    }

    /// The hearing is down, or comes and goes: what it says of a silence is not enough (6.5).
    fn unsure(&self, rows: &mut Vec<(At, Row)>) {
        if let Some(since) = self.deaf {
            let from = self.kept.map_or(since, |kept| kept.max(since));
            rows.push((from + TEN_MINUTES, Row::Ask(CardKind::StillThere)));
        }
        let sure = self.last_sign(&EVERYBODY);
        rows.push((sure + UNSURE, Row::Ask(CardKind::StillThere)));
    }

    /// The rows of a recognizer that works (R-12).
    fn silences(&self, rows: &mut Vec<(At, Row)>) {
        let mut ask = |sides: &[Side], length| {
            rows.push((self.silent_at(sides, length), Row::Ask(CardKind::CallEnded)));
        };
        if !matches!(self.start, Start::Waiting { .. }) {
            ask(&EVERYBODY, TEN_MINUTES);
        }
        if self.kind == Kind::Call {
            ask(&[Side::Them], THEM_SILENT);
        }
    }
}

/// The app a meeting is bound to when its card named none: the first of these that is exactly one
/// app (R-12).
fn only_app<'a>(apps: impl Iterator<Item = &'a AppUse>) -> Option<AppKey> {
    let apps: Vec<&AppUse> = apps.collect();
    let using = |listed: bool, sound: bool| {
        apps.iter().copied().filter(move |a| {
            a.microphone.is_some() && a.app.is_call_app() == listed && a.sound.is_some() == sound
        })
    };
    let only = |apps: Vec<&AppUse>| match apps.as_slice() {
        [app] => Some(app.app.clone()),
        _ => None,
    };
    let any_sound = using(true, true).chain(using(false, true)).next().is_some();
    let any_listed = using(true, true).chain(using(true, false)).next().is_some();
    only(using(true, true).collect())
        .or_else(|| only(using(true, false).collect()).filter(|_| !any_sound))
        .or_else(|| only(using(false, true).collect()).filter(|_| !any_listed))
}

#[cfg(test)]
mod tests;
