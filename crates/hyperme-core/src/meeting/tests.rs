//! AC-2, AC-7 and AC-8 of specs/1293-meetings, the plain part. The readings come from the real
//! `Senses`, so both pieces are tried together.

use super::*;
use crate::call_sense::{Cause, ProcessUse, Senses};

const ZOOM: &str = "us.zoom.xos";
const CHROME: &str = "com.google.Chrome";
const TEAMS: &str = "com.microsoft.teams2";
/// Not on the call list: a noise filter, or a call app nobody listed.
const OFF_LIST: &str = "com.example.other";

fn s(seconds: u64) -> At {
    At::from_secs(seconds)
}

fn ms(ms: u64) -> At {
    At::from_millis(ms)
}

fn bundle(id: &str) -> AppKey {
    AppKey::Bundle(id.to_owned())
}

/// What `kept` ends at, and what is shown, as the app would have it.
struct Rig {
    meeting: Meeting,
    senses: Senses,
    apps: BTreeMap<&'static str, (bool, bool)>,
    now: At,
    card: Option<Card>,
    opened: usize,
    held_from: Option<At>,
    /// The end of the sound that stays, once closed.
    kept: Option<At>,
    why: Option<Why>,
    confirm: bool,
}

impl Rig {
    fn new() -> Self {
        Rig::with(Meeting::new(Hearing::Words))
    }

    fn with(meeting: Meeting) -> Self {
        let mut rig = Rig {
            meeting,
            senses: Senses::new(s(0)),
            apps: BTreeMap::new(),
            now: s(0),
            card: None,
            opened: 0,
            held_from: None,
            kept: None,
            why: None,
            confirm: false,
        };
        rig.read(s(0), Cause::ListChanged);
        rig
    }

    /// Sends an event, running every tick that comes before it.
    fn at(&mut self, now: At, event: Event) {
        while let Some(at) = self.meeting.next_at().filter(|at| *at < now) {
            assert!(
                at >= self.now,
                "a tick in the past: {at:?} at {:?}",
                self.now
            );
            self.raw(at, Event::Tick);
        }
        self.raw(now, event);
    }

    /// Sends an event with no tick before it, as after a loop that was blocked.
    fn raw(&mut self, now: At, event: Event) {
        self.now = now;
        for order in self.meeting.handle(now, event) {
            match order {
                Do::Show(card) => {
                    assert!(self.card.is_none(), "one card at a time");
                    self.card = Some(card);
                }
                Do::Hide(id) => assert_eq!(self.card.take().map(|c| c.id), Some(id)),
                Do::Open(consent) => {
                    let _ = consent.into_session();
                    self.opened += 1;
                    self.kept = None;
                }
                Do::Hold { from } => {
                    assert!(from <= now && self.held_from.is_none_or(|old| from < old));
                    self.held_from = Some(from);
                }
                Do::JoinHold => assert!(self.held_from.take().is_some()),
                Do::Close { cut_from, why, .. } => {
                    assert!(
                        cut_from <= self.held_from.or(cut_from),
                        "the hold is not kept"
                    );
                    assert!(cut_from.is_some() || self.held_from.is_none());
                    self.held_from = None;
                    self.kept = Some(cut_from.unwrap_or(now));
                    self.why = Some(why);
                }
                Do::ConfirmDelete(_) => {
                    assert!(self.why.is_some(), "only after the streams close");
                    self.confirm = true;
                }
            }
        }
        let next = self.meeting.next_at();
        assert!(
            next.is_none_or(|at| at > now),
            "nothing due is left: {next:?}"
        );
    }

    fn processes(&self) -> Vec<ProcessUse> {
        self.apps
            .iter()
            .map(|(id, (microphone, sound))| ProcessUse {
                pid: pid(id),
                bundle_id: Some((*id).to_owned()),
                ours: false,
                microphone: *microphone,
                sound: *sound,
            })
            .collect()
    }

    fn read(&mut self, now: At, cause: Cause) {
        // The ticks before it, on what was known then.
        self.at(now, Event::Tick);
        let processes = self.processes();
        self.senses.read(now, cause, Some(&processes));
        self.raw(now, Event::Sense(Arc::new(self.senses.reading().clone())));
    }

    fn cannot_read(&mut self, now: At) {
        self.at(now, Event::Tick);
        self.senses.read(now, Cause::Check, None);
        self.raw(now, Event::Sense(Arc::new(self.senses.reading().clone())));
    }

    /// The app changes, and its own notice says so. One that lets go was seen in use at that moment, by
    /// the check of every 2 seconds.
    fn app(&mut self, now: At, id: &'static str, microphone: bool, sound: bool) {
        if !microphone && self.apps.get(id).is_some_and(|(on, _)| *on) {
            self.read(now, Cause::Check);
        }
        self.noticed(now, id, microphone, sound);
    }

    /// The same, last seen at the reading before, whenever that was.
    fn noticed(&mut self, now: At, id: &'static str, microphone: bool, sound: bool) {
        self.apps.insert(id, (microphone, sound));
        self.read(now, Cause::Notice { pid: pid(id) });
    }

    /// Asks and answers yes, a second later, and somebody speaks at once: R-53 is over.
    fn yes(&mut self, now: At, app: Option<&str>, kind: Kind) {
        self.yes_in_silence(now, app, kind);
        let side = match kind {
            Kind::Call => Side::Me,
            Kind::Room => Side::Room,
        };
        self.raw(now, Event::Heard { side, until: now });
    }

    fn yes_in_silence(&mut self, now: At, app: Option<&str>, kind: Kind) {
        self.at(
            now - s(1),
            Event::Ask {
                app: app.map(bundle),
            },
        );
        let card = self.id();
        self.at(now, Event::Yes { card, kind });
    }

    /// In a Zoom call since 5 s, recording since 10 s, both sides talking.
    fn in_zoom() -> Self {
        let mut rig = Rig::new();
        rig.app(s(5), ZOOM, true, true);
        rig.yes(s(10), Some(ZOOM), Kind::Call);
        assert_eq!(rig.meeting.state(), State::Recording);
        rig
    }

    /// Both sides speak every minute up to `until`, and the sensor is read too.
    fn talk(&mut self, until: At) {
        let mut at = self.now;
        while at + s(60) <= until {
            at += s(60);
            self.read(at, Cause::Check);
            for side in [Side::Me, Side::Them] {
                self.at(at, Event::Heard { side, until: at });
            }
        }
    }

    fn id(&self) -> CardId {
        self.card.expect("a card is up").id
    }

    fn kind(&self) -> Option<CardKind> {
        self.card.map(|c| c.kind)
    }

    fn keep_going(&mut self, now: At) {
        // The ticks first: the card may change with them.
        self.at(now, Event::Tick);
        let id = self.id();
        self.raw(now, Event::KeepGoing(id));
    }

    /// #1588: it closed while a call still runs, so "Transcribe?" is up for that call. It records
    /// nothing, and holds no key.
    fn assert_closed_and_asks(&self, why: Why, kept: At) {
        assert_eq!(self.meeting.state(), State::Asked);
        assert_eq!((self.why, self.kept), (Some(why), Some(kept)));
        assert_eq!(self.kind(), Some(CardKind::Transcribe));
        assert!(!self.card.unwrap().takes_keys());
    }

    /// With nobody's answer, and the app still in the call: a room is of no app.
    fn assert_unanswered(&self, kind: Kind, kept: At) {
        match kind {
            Kind::Call => self.assert_closed_and_asks(Why::Unanswered, kept),
            Kind::Room => self.assert_closed(Why::Unanswered, kept),
        }
    }

    fn assert_closed(&self, why: Why, kept: At) {
        assert_eq!(self.meeting.state(), State::Closed(why));
        assert_eq!((self.why, self.kept), (Some(why), Some(kept)));
        assert_eq!(self.card, None);
        assert_eq!(self.meeting.next_at(), None);
    }
}

impl Rig {
    /// Five minutes more after the close, with everybody speaking and the apps as they are.
    fn assert_nothing_opens(&mut self) {
        let (opened, state) = (self.opened, self.meeting.state());
        assert!(matches!(state, State::Closed(_)));
        for _ in 0..5 {
            let until = self.now + s(60);
            self.read(until, Cause::Check);
            for side in [Side::Me, Side::Them, Side::Room] {
                self.raw(until, Event::Heard { side, until });
            }
            assert_eq!((self.opened, self.meeting.state()), (opened, state));
            assert_eq!(self.card, None);
        }
    }
}

fn pid(id: &str) -> u32 {
    match id {
        ZOOM => 1,
        CHROME => 2,
        TEAMS => 3,
        _ => 4,
    }
}

// --- The yes (AC-2) -----------------------------------------------------------------------

/// AC-2 (R-1, R-4): every order of up to six events. Capture is asked for only by a yes on the
/// card that is up, once for each.
#[test]
fn no_capture_without_a_yes() {
    fn go(app: &'static str, orders: &[u8]) {
        let mut rig = Rig::new();
        rig.app(s(1), app, true, true);
        let (mut now, mut last_card) = (s(2), None);
        for order in orders {
            now += s(3);
            rig.at(now, Event::Tick);
            let (opened, asked) = (rig.opened, rig.kind() == Some(CardKind::Transcribe));
            last_card = rig.card.map(|c| c.id).or(last_card);
            let card = last_card.unwrap_or(CardId(1));
            let mut may_open = false;
            match order {
                0 => rig.at(
                    now,
                    Event::Ask {
                        app: Some(bundle(app)),
                    },
                ),
                1 => {
                    rig.at(
                        now,
                        Event::Yes {
                            card,
                            kind: Kind::Call,
                        },
                    );
                    may_open = asked;
                }
                2 => rig.at(now, Event::No(card)),
                3 => {
                    let on = rig.apps[app].0;
                    rig.app(now, app, !on, !on);
                }
                4 => rig.app(now, TEAMS, true, true),
                5 => rig.at(now, Event::KeepGoing(card)),
                6 => rig.at(now, Event::Stop),
                _ => {
                    // A crash, and a new start.
                    let (opened, processes) = (rig.opened, rig.apps.clone());
                    rig = Rig::new();
                    rig.opened = opened;
                    rig.apps = processes;
                    rig.read(now, Cause::ListChanged);
                }
            }
            assert_eq!(rig.opened, opened + usize::from(may_open), "{orders:?}");
        }
    }
    for length in 1..=6u32 {
        for n in 0..8u32.pow(length) {
            let orders: Vec<u8> = (0..length).map(|i| (n / 8u32.pow(i) % 8) as u8).collect();
            // Shorter ones are the start of longer ones: only what has a yes is worth a run.
            if length < 6 || orders.contains(&1) {
                go(ZOOM, &orders);
                // Its card comes by itself too.
                go(CHROME, &orders);
            }
        }
    }
}

/// R-2, R-3: the card is dead after 20 s, after Esc and after the Mac is left.
#[test]
fn a_late_yes_starts_nothing() {
    for end in [None, Some(true), Some(false)] {
        let mut rig = Rig::new();
        rig.at(s(1), Event::Ask { app: None });
        let card = rig.id();
        assert!(rig.card.unwrap().takes_keys());
        match end {
            None => {}
            Some(true) => rig.at(s(2), Event::No(card)),
            Some(false) => rig.at(s(2), Event::MacLeft(Left::Locked)),
        }
        rig.at(
            s(21),
            Event::Yes {
                card,
                kind: Kind::Call,
            },
        );
        assert_eq!((rig.opened, rig.meeting.state()), (0, State::Idle));
        assert_eq!(rig.card, None);
    }
}

/// R-4: a yes meant for an old card is not a yes to the one that is up.
#[test]
fn a_yes_to_an_old_card() {
    let mut rig = Rig::new();
    rig.at(s(1), Event::Ask { app: None });
    let card = rig.id();
    rig.at(s(2), Event::No(card));
    rig.at(s(3), Event::Ask { app: None });
    rig.at(
        s(4),
        Event::Yes {
            card,
            kind: Kind::Call,
        },
    );
    assert_eq!((rig.opened, rig.meeting.state()), (0, State::Asked));
}

/// R-6: a room opens the microphone only.
#[test]
fn a_room_is_the_microphone_only() {
    for (kind, sides) in [(Kind::Room, Sides::Microphone), (Kind::Call, Sides::Both)] {
        let mut meeting = Meeting::new(Hearing::Words);
        let Some(Do::Show(card)) = meeting.handle(s(1), Event::Ask { app: None }).pop() else {
            panic!("a card")
        };
        let orders = meeting.handle(
            s(2),
            Event::Yes {
                card: card.id,
                kind,
            },
        );
        let consent = orders.into_iter().find_map(|order| match order {
            Do::Open(consent) => Some(consent),
            _ => None,
        });
        assert_eq!(consent.unwrap().into_session().sides(), sides);
    }
}

// --- The table (AC-7) ---------------------------------------------------------------------

/// AC-7: each row of R-12's table, with nobody answering.
#[test]
fn closing_table() {
    // The bound app lets go, and still plays sound.
    let mut rig = Rig::in_zoom();
    rig.app(s(100), ZOOM, false, true);
    assert_eq!((rig.held_from, rig.kind()), (Some(s(100)), None));
    assert_eq!(rig.meeting.state(), State::Closing);
    rig.at(s(102), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));
    assert_eq!(rig.card.unwrap().until, s(130));
    assert!(!rig.card.unwrap().takes_keys());
    rig.at(s(131), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(100));

    // Nobody has spoken for 10 minutes.
    let mut rig = Rig::in_zoom();
    rig.at(
        s(20),
        Event::Heard {
            side: Side::Me,
            until: s(18),
        },
    );
    rig.read(s(600), Cause::Check);
    rig.at(s(617), Event::Tick);
    assert_eq!(rig.card, None);
    rig.at(s(618), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));
    rig.at(s(649), Event::Tick);
    rig.assert_closed_and_asks(Why::Unanswered, s(618));

    // The other side has been silent for 15 minutes, although the user speaks.
    let mut rig = Rig::in_zoom();
    for at in (60..=900).step_by(60) {
        rig.read(s(at), Cause::Check);
        rig.at(
            s(at),
            Event::Heard {
                side: Side::Me,
                until: s(at),
            },
        );
    }
    rig.at(s(909), Event::Tick);
    assert_eq!(rig.card, None);
    rig.at(s(910), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));

    rig.keep_going(s(920));
    for at in (960..=1_800).step_by(60) {
        rig.read(s(at), Cause::Check);
        rig.at(
            s(at),
            Event::Heard {
                side: Side::Me,
                until: s(at),
            },
        );
    }
    assert_eq!(rig.card, None);
    rig.at(s(1_841), Event::Tick);
    rig.assert_closed_and_asks(Why::Unanswered, s(1_810));

    // Started by hand and bound to no app: every 10 minutes.
    let mut rig = Rig::new();
    rig.yes(s(10), None, Kind::Call);
    rig.at(
        s(600),
        Event::Heard {
            side: Side::Them,
            until: s(600),
        },
    );
    rig.at(s(610), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::StillThere));
    rig.at(s(641), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(610));

    // Any meeting, after 2 hours and each hour after: the first with no answer closes it.
    for last in [7_210, 10_810, 14_410] {
        let mut rig = Rig::in_zoom();
        for at in (7_210..=last).step_by(3_600) {
            rig.talk(s(at));
            rig.at(s(at), Event::Tick);
            assert_eq!(rig.kind(), Some(CardKind::StillThere), "{at}");
            if at < last {
                rig.keep_going(s(at + 20));
            }
        }
        rig.at(s(last + 31), Event::Tick);
        rig.assert_closed_and_asks(Why::Unanswered, s(last));
    }

    // Another call: at once, and only its own seconds go.
    let mut rig = Rig::in_zoom();
    rig.app(s(100), TEAMS, true, true);
    rig.at(s(104), Event::Tick);
    assert_eq!(rig.meeting.state(), State::Recording);
    rig.at(s(105), Event::Tick);
    rig.assert_closed_and_asks(Why::AnotherCall, s(100));

    // Stop, and Stop and delete.
    let mut rig = Rig::in_zoom();
    rig.at(s(50), Event::Stop);
    rig.assert_closed(Why::Stopped, s(50));
    assert!(!rig.confirm);
    let mut rig = Rig::in_zoom();
    rig.at(s(50), Event::StopAndDelete);
    rig.assert_closed(Why::Stopped, s(50));
    assert!(rig.confirm);
}

/// AC-8 (R-12), and the faults: closed at once, with or without a hold, and never again without
/// a new yes.
#[test]
fn sleep_closes() {
    use Left::{Asleep, Locked, LoggedOut, OtherUser, Quit};
    let left =
        [Asleep, Locked, LoggedOut, OtherUser, Quit].map(|l| (Event::MacLeft(l), Why::MacLeft(l)));
    let faults = [Fault::NoSign, Fault::DiskFull, Fault::StreamsRefused]
        .map(|f| (Event::MustStop(f), Why::Fault(f)));
    for (event, why) in left.into_iter().chain(faults) {
        let mut rig = Rig::in_zoom();
        rig.at(s(60), event.clone());
        rig.assert_closed(why, s(60));

        // At second 20 of the 30, the hold goes.
        let mut rig = Rig::in_zoom();
        rig.app(s(100), ZOOM, false, false);
        rig.at(s(120), event);
        rig.assert_closed(why, s(100));

        rig.app(s(130), ZOOM, true, true);
        rig.at(s(9_000), Event::Tick);
        assert_eq!((rig.opened, rig.card), (1, None));
    }
}

// --- The hold (R-13, R-14, R-15) ------------------------------------------------------------

/// R-13: every end but "Keep going" and the return in 2 s deletes what was held.
#[test]
fn only_keep_going_joins_the_hold() {
    let held = || {
        let mut rig = Rig::in_zoom();
        rig.app(s(100), ZOOM, false, false);
        rig.at(s(105), Event::Tick);
        rig
    };
    let mut rig = held();
    let id = rig.id();
    rig.at(s(110), Event::StopNow(id));
    rig.assert_closed(Why::Stopped, s(100));

    let mut rig = held();
    rig.at(s(110), Event::Stop);
    rig.assert_closed(Why::Stopped, s(100));

    let mut rig = held();
    rig.app(s(106), TEAMS, true, true);
    rig.at(s(112), Event::Tick);
    rig.assert_closed_and_asks(Why::AnotherCall, s(100));

    let mut rig = held();
    rig.keep_going(s(110));
    assert_eq!(
        (rig.held_from, rig.meeting.state()),
        (None, State::Recording)
    );
}

/// R-12: a click when the 30 seconds are up is late, and so is one after a loop was blocked.
#[test]
fn a_click_at_thirty_seconds_is_late() {
    for (now, goes_on) in [(ms(129_999), true), (s(130), false), (s(400), false)] {
        let mut rig = Rig::in_zoom();
        rig.app(s(100), ZOOM, false, false);
        rig.at(s(103), Event::Tick);
        let id = rig.id();
        rig.raw(now, Event::KeepGoing(id));
        if goes_on {
            assert_eq!(rig.meeting.state(), State::Recording);
        } else {
            rig.assert_closed(Why::Unanswered, s(100));
        }
    }
}

/// R-14: back within 2 s is the same call, with no card; later the card stays although the app
/// is there.
#[test]
fn back_within_two_seconds_is_the_same_call() {
    let mut rig = Rig::in_zoom();
    rig.app(s(100), ZOOM, false, false);
    rig.app(ms(101_900), ZOOM, true, true);
    assert_eq!((rig.held_from, rig.card), (None, None));
    assert_eq!(rig.meeting.state(), State::Recording);

    let mut rig = Rig::in_zoom();
    rig.app(s(100), ZOOM, false, false);
    rig.app(s(103), ZOOM, true, true);
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));
    rig.at(s(131), Event::Tick);
    rig.assert_closed_and_asks(Why::Unanswered, s(100));
}

/// R-13, R-14: the app's own notice does not say when it let go. The cut is at the last reading that saw
/// the microphone in use; the 2 seconds and the card count from the notice.
#[test]
fn a_notice_is_cut_back_and_the_card_is_not_sooner() {
    for late in [500, 1_900] {
        let mut rig = Rig::in_zoom();
        rig.read(s(100), Cause::Check);
        let known = ms(100_000 + late);
        rig.noticed(known, ZOOM, false, false);
        rig.at(known + ms(1_900), Event::Tick);
        assert_eq!((rig.held_from, rig.kind()), (Some(s(100)), None));
        rig.at(known + s(2), Event::Tick);
        assert_eq!(rig.kind(), Some(CardKind::CallEnded));
        rig.at(known + ms(29_900), Event::Tick);
        assert_eq!(rig.meeting.state(), State::Closing);
        rig.at(known + s(30), Event::Tick);
        rig.assert_closed(Why::Unanswered, s(100));
    }
}

/// R-13: an end seen by the 2-second reading, or through another app's notice, goes back to the
/// last reading that saw the microphone in use.
#[test]
fn an_end_seen_late_is_cut_back() {
    for cause in [Cause::Check, Cause::Notice { pid: pid(TEAMS) }] {
        let mut rig = Rig::in_zoom();
        rig.read(s(100), Cause::Check);
        rig.apps.insert(ZOOM, (false, false));
        rig.read(s(102), cause);
        assert_eq!(
            (rig.held_from, rig.kind()),
            (Some(s(100)), Some(CardKind::CallEnded))
        );
        rig.at(s(131), Event::Tick);
        rig.assert_closed(Why::Unanswered, s(100));
    }
}

/// R-14: let go and taken again between two readings: the same call when it was short, a
/// question when nobody knows.
#[test]
fn a_release_nobody_saw() {
    for (last, back, asks) in [(100, 101, false), (100, 104, true)] {
        let mut rig = Rig::in_zoom();
        rig.read(s(last), Cause::Check);
        // The meeting missed the reading in between.
        rig.apps.insert(ZOOM, (false, false));
        let processes = rig.processes();
        rig.senses
            .read(s(last) + ms(500), Cause::Check, Some(&processes));
        rig.app(s(back), ZOOM, true, true);
        assert_eq!(rig.kind().is_some(), asks);
        assert_eq!(rig.held_from, asks.then_some(s(last)));
    }
}

/// R-12: an app that hung up before the yes gives no notice after it.
#[test]
fn the_call_was_over_at_the_yes() {
    let mut rig = Rig::new();
    rig.app(s(1), ZOOM, true, true);
    rig.at(
        s(5),
        Event::Ask {
            app: Some(bundle(ZOOM)),
        },
    );
    rig.app(s(8), ZOOM, false, false);
    let card = rig.id();
    rig.at(
        s(10),
        Event::Yes {
            card,
            kind: Kind::Call,
        },
    );
    assert_eq!(rig.held_from, Some(s(10)));
    rig.at(s(41), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(10));
}

/// R-15: with the app gone, never more than 10 minutes on one "Keep going".
#[test]
fn ten_minutes_past_the_end_at_most() {
    let mut rig = Rig::in_zoom();
    rig.app(s(100), ZOOM, false, false);
    rig.keep_going(s(125));
    for hold in [700, 1_300] {
        rig.at(
            s(hold - 1),
            Event::Heard {
                side: Side::Them,
                until: s(hold - 1),
            },
        );
        assert_eq!(rig.card, None);
        rig.at(s(hold), Event::Tick);
        assert_eq!(
            (rig.kind(), rig.held_from),
            (Some(CardKind::CallEnded), Some(s(hold)))
        );
        rig.keep_going(s(hold + 25));
    }
    rig.at(s(1_931), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(1_900));
}

/// R-15: after "Keep going", the app that comes back may be in another call: a click decides.
#[test]
fn the_app_back_after_keep_going_asks() {
    let mut rig = Rig::in_zoom();
    rig.app(s(100), ZOOM, false, false);
    rig.keep_going(s(110));
    rig.app(s(200), ZOOM, true, true);
    assert_eq!(
        (rig.kind(), rig.held_from),
        (Some(CardKind::CallEnded), Some(s(200)))
    );
    rig.keep_going(s(210));
    // Bound to it again.
    rig.app(s(300), ZOOM, false, false);
    rig.at(s(331), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(300));
}

/// A release while "Still in the meeting?" is up changes the card, not its end, and a click
/// meant for the old one does nothing.
#[test]
fn a_release_changes_the_card() {
    let mut rig = Rig::in_zoom();
    rig.talk(s(7_210));
    rig.at(s(7_210), Event::Tick);
    let old = rig.card.unwrap();
    assert_eq!(old.kind, CardKind::StillThere);
    rig.app(s(7_220), ZOOM, false, false);
    let new = rig.card.unwrap();
    assert_eq!((new.kind, new.until), (CardKind::CallEnded, old.until));
    rig.at(s(7_221), Event::KeepGoing(old.id));
    assert_eq!(rig.meeting.state(), State::Closing);
    rig.at(s(7_241), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(7_210));
}

/// A hold that opened before a release that turns out older takes the older moment.
#[test]
fn an_older_release_takes_more() {
    let mut rig = Rig::in_zoom();
    rig.talk(s(7_190));
    rig.read(s(7_209), Cause::Check);
    rig.at(s(7_210), Event::Tick);
    rig.apps.insert(ZOOM, (false, false));
    rig.read(s(7_211), Cause::Check);
    assert_eq!(rig.held_from, Some(s(7_209)));
}

/// A loop blocked for 5 minutes: on its return the call that ended is closed at its end.
#[test]
fn a_late_tick_closes_at_the_end() {
    let mut rig = Rig::in_zoom();
    rig.app(s(100), ZOOM, false, false);
    rig.raw(s(400), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(100));
}

// --- What a meeting is bound to (R-12) ------------------------------------------------------

/// AC-7, by name: which app a meeting started by hand belongs to. Apps are (id, microphone,
/// sound) at the yes.
#[test]
fn bound_to_the_only_app_that_fits() {
    type Uses<'a> = &'a [(&'a str, bool, bool)];
    let cases: &[(Uses<'_>, Option<&str>)] = &[
        // A noise filter that holds the microphone all day beside a Zoom meeting, also when
        // nobody is speaking.
        (&[(OFF_LIST, true, false), (ZOOM, true, true)], Some(ZOOM)),
        (&[(OFF_LIST, true, false), (ZOOM, true, false)], Some(ZOOM)),
        // An app off the list, alone.
        (&[(OFF_LIST, true, true)], Some(OFF_LIST)),
        (&[(OFF_LIST, true, false)], None),
        // A silent tab with the microphone beside a call in an app off the list.
        (&[(OFF_LIST, true, true), (CHROME, true, false)], None),
        // Two listed calls with sound, beside a third in silence.
        (
            &[
                (CHROME, true, true),
                (ZOOM, true, true),
                (TEAMS, true, false),
            ],
            None,
        ),
        (&[(CHROME, true, false), (ZOOM, true, false)], None),
        // Music alone is no call.
        (&[(CHROME, false, true)], None),
    ];
    for (apps, bound) in cases {
        let mut rig = Rig::new();
        for (id, microphone, sound) in *apps {
            let id = [ZOOM, CHROME, TEAMS, OFF_LIST]
                .into_iter()
                .find(|i| i == id)
                .unwrap();
            rig.apps.insert(id, (*microphone, *sound));
        }
        // Asked by hand before Chrome's own card is due.
        rig.read(s(6), Cause::ListChanged);
        rig.yes(s(10), None, Kind::Call);
        // Each app hangs up in turn: only the bound one starts the hold.
        let mut now = s(20);
        for (id, ..) in *apps {
            let id = [ZOOM, CHROME, TEAMS, OFF_LIST]
                .into_iter()
                .find(|i| i == id)
                .unwrap();
            now += s(10);
            let kept = rig.apps[id];
            rig.app(now, id, false, false);
            assert_eq!(rig.held_from.is_some(), Some(id) == *bound, "{apps:?} {id}");
            rig.app(now + s(1), id, kept.0, kept.1);
        }
    }
}

/// AC-7: a tab that had the microphone before the yes neither closes nor binds a meeting by
/// playing a video.
#[test]
fn an_older_microphone_is_not_another_call() {
    let mut rig = Rig::new();
    rig.app(s(1), CHROME, true, false);
    rig.app(s(5), ZOOM, true, true);
    rig.yes(s(10), Some(ZOOM), Kind::Call);
    rig.app(s(50), CHROME, true, true);
    rig.at(s(100), Event::Tick);
    assert_eq!((rig.meeting.state(), rig.card), (State::Recording, None));

    // Beside a call in an app off the list: bound to none, also later.
    let mut rig = Rig::new();
    rig.app(s(1), CHROME, true, false);
    rig.app(s(5), OFF_LIST, true, true);
    rig.yes(s(10), None, Kind::Call);
    rig.app(s(50), CHROME, true, true);
    rig.app(s(100), CHROME, false, false);
    assert_eq!((rig.meeting.state(), rig.card), (State::Recording, None));
}

/// AC-7: a meeting started before joining is bound on joining, once, and goes on.
#[test]
fn bound_on_joining() {
    let mut rig = Rig::new();
    rig.yes(s(10), None, Kind::Call);
    rig.app(s(60), ZOOM, true, true);
    rig.at(s(70), Event::Tick);
    assert_eq!((rig.meeting.state(), rig.card), (State::Recording, None));
    // Bound: it no longer asks every 10 minutes, and its end counts.
    rig.talk(s(1_200));
    assert_eq!(rig.card, None);
    rig.app(s(1_210), ZOOM, false, false);
    assert_eq!(rig.held_from, Some(s(1_210)));
}

/// R-12: joining after the first "Keep going" binds nothing: it is another call.
#[test]
fn not_bound_after_keep_going() {
    let mut rig = Rig::new();
    rig.yes(s(10), None, Kind::Call);
    rig.at(
        s(600),
        Event::Heard {
            side: Side::Them,
            until: s(600),
        },
    );
    rig.keep_going(s(615));
    rig.app(s(700), ZOOM, true, true);
    rig.at(s(706), Event::Tick);
    rig.assert_closed_and_asks(Why::AnotherCall, s(700));
}

/// Of two apps that fit at once, the earlier is bound and the other is another call.
#[test]
fn two_calls_after_the_yes() {
    let mut rig = Rig::new();
    rig.yes(s(10), None, Kind::Call);
    rig.app(s(60), ZOOM, true, true);
    rig.app(s(61), TEAMS, true, true);
    rig.at(s(65), Event::Tick);
    assert_eq!(rig.meeting.state(), State::Recording);
    rig.at(s(66), Event::Tick);
    rig.assert_closed_and_asks(Why::AnotherCall, s(61));
}

/// The same when both are told at once, late: the time counts, not the name.
#[test]
fn two_calls_told_at_once() {
    let mut rig = Rig::new();
    rig.yes(s(10), None, Kind::Call);
    let mut senses = Senses::new(s(0));
    senses.read(s(0), Cause::ListChanged, Some(&[]));
    rig.apps.insert(ZOOM, (true, true));
    senses.read(s(60), Cause::Check, Some(&rig.processes()));
    rig.apps.insert(TEAMS, (true, true));
    senses.read(s(63), Cause::Check, Some(&rig.processes()));
    rig.raw(s(70), Event::Sense(Arc::new(senses.reading().clone())));
    rig.assert_closed_and_asks(Why::AnotherCall, s(63));
}

// --- Another call (R-12) --------------------------------------------------------------------

/// AC-7: a voice note takes the microphone and plays nothing: it closes nothing, in a call or in
/// a room.
#[test]
fn a_voice_note_closes_nothing() {
    for kind in [Kind::Call, Kind::Room] {
        let mut rig = Rig::new();
        rig.app(s(5), ZOOM, true, true);
        rig.yes(s(10), Some(ZOOM), kind);
        rig.app(s(20), TEAMS, true, false);
        rig.app(s(60), TEAMS, false, false);
        // Played back, with the microphone free.
        rig.app(s(61), TEAMS, false, true);
        rig.at(s(90), Event::Tick);
        assert_eq!((rig.meeting.state(), rig.card), (State::Recording, None));
    }
}

/// AC-7: in a room the question comes back each hour, and closes it when nobody answers.
#[test]
fn a_room_asks_each_hour() {
    let mut rig = Rig::new();
    rig.yes(s(10), None, Kind::Room);
    for hold in [7_210, 10_810] {
        while rig.now + s(60) < s(hold) {
            let until = rig.now + s(60);
            rig.at(
                until,
                Event::Heard {
                    side: Side::Room,
                    until,
                },
            );
            assert_eq!(rig.card, None, "{until:?}");
        }
        rig.at(s(hold), Event::Tick);
        assert_eq!(rig.kind(), Some(CardKind::StillThere));
        if hold == 7_210 {
            rig.keep_going(s(hold + 5));
        }
    }
    rig.at(s(10_841), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(10_810));
}

/// AC-7: a listed app's call closes a meeting bound to an app off the list, and a room's; an app
/// off the list closes nothing. The new call is not recorded without a new yes.
#[test]
fn another_listed_call_closes_any_meeting() {
    for (kind, app) in [(Kind::Call, Some(OFF_LIST)), (Kind::Room, None)] {
        let mut rig = Rig::new();
        rig.app(s(5), OFF_LIST, true, true);
        rig.yes(s(10), app, kind);
        rig.app(s(20), ZOOM, true, true);
        rig.at(s(26), Event::Tick);
        rig.assert_closed_and_asks(Why::AnotherCall, s(20));
        // It asks for itself, and a question with no answer opens nothing.
        rig.at(s(25) + ASKED, Event::Tick);
        assert_eq!((rig.opened, rig.meeting.state()), (1, State::Idle));
        rig.yes(rig.now + s(2), Some(ZOOM), Kind::Call);
        assert_eq!((rig.opened, rig.meeting.state()), (2, State::Recording));
    }
    let mut rig = Rig::in_zoom();
    rig.app(s(20), OFF_LIST, true, true);
    rig.at(s(60), Event::Tick);
    assert_eq!(rig.meeting.state(), State::Recording);
}

/// The 5 seconds go on over a short gap in the sound, and the cut takes the first of them.
#[test]
fn a_gap_in_the_sound_hides_no_call() {
    for (gap, cut) in [(2_400, 100_000), (3_500, 106_500)] {
        let mut rig = Rig::in_zoom();
        rig.app(s(100), CHROME, true, true);
        rig.app(s(103), CHROME, true, false);
        rig.app(s(103) + ms(gap), CHROME, true, true);
        rig.at(s(120), Event::Tick);
        rig.assert_closed_and_asks(Why::AnotherCall, ms(cut));
    }
}

/// Another call that began inside a hold is cut from its first moment, also after "Keep going"
/// joined that part.
#[test]
fn another_call_inside_a_joined_hold() {
    let mut rig = Rig::in_zoom();
    rig.app(s(100), ZOOM, false, false);
    rig.app(s(106), TEAMS, true, true);
    rig.keep_going(s(108));
    rig.at(s(112), Event::Tick);
    rig.assert_closed_and_asks(Why::AnotherCall, s(106));
}

/// AC-7: a second call in the same browser, with music in another tab: during the hold and after
/// "Keep going", only a click goes on.
#[test]
fn a_second_call_in_the_same_browser() {
    let mut rig = Rig::new();
    rig.app(s(5), CHROME, true, true);
    rig.yes(s(10), Some(CHROME), Kind::Call);
    rig.app(s(100), CHROME, false, true);
    rig.app(s(110), CHROME, true, true);
    assert_eq!(
        (rig.held_from, rig.kind()),
        (Some(s(100)), Some(CardKind::CallEnded))
    );
    rig.keep_going(s(115));
    rig.app(s(200), CHROME, false, true);
    rig.keep_going(s(205));
    rig.app(s(300), CHROME, true, true);
    rig.at(s(331), Event::Tick);
    rig.assert_closed_and_asks(Why::Unanswered, s(300));
}

/// Google Meet in Brave, as recorded with the owner (docs/results/2026-12-26-meet-in-brave.md): when,
/// microphone, sound. Up to 45.1 s it is the page before the call; between 115 and 140 s he was
/// muted for 10 seconds, and nothing changed.
const MEET: &[(u64, bool, bool)] = &[
    (40_200, false, true),
    (43_700, true, true),
    (44_600, false, true),
    (44_800, true, true),
    (44_900, false, true),
    (45_100, true, true),
    // He hangs up, and joins again.
    (144_200, false, true),
    (145_200, false, false),
    (145_300, false, true),
    (145_400, false, false),
    (150_600, false, true),
    (151_200, true, true),
    // He hangs up for good.
    (163_100, false, true),
    (164_100, false, false),
];
const HUNG_UP: At = Duration::from_millis(144_200);
const HUNG_UP_AGAIN: At = Duration::from_millis(163_100);

impl Rig {
    /// What Brave did after now and up to `until`, with the readings every 2 seconds between.
    fn meet(&mut self, until: At) {
        let from = self.now;
        for (at, microphone, sound) in MEET.iter().map(|m| (ms(m.0), m.1, m.2)) {
            if at > from && at <= until {
                self.checks(at);
                self.app(at, "com.brave.Browser.helper", microphone, sound);
            }
        }
        self.checks(until);
        self.at(until, Event::Tick);
    }

    fn checks(&mut self, until: At) {
        while self.now + s(2) < until {
            self.read(self.now + s(2), Cause::Check);
        }
    }
}

/// #1588 AC-1, R-12 to R-15: that call, with the yes before the page opened, while its microphone
/// comes and goes, and once in the call. The page and the mute bring no card, end nothing and make
/// no second meeting; the hang-up brings "Call ended", also after he joined again.
#[test]
fn a_real_meet_call_ends_when_he_hangs_up() {
    for yes in [30_000, 44_000, 44_700, 44_850, 45_000, 60_000] {
        let begun = || {
            let mut rig = Rig::with(Meeting::new(Hearing::Nothing));
            rig.meet(ms(yes) - s(1));
            rig.at(ms(yes) - s(1), Event::Ask { app: None });
            let card = rig.id();
            // What the page did while the card was up.
            rig.meet(ms(yes));
            rig.at(
                ms(yes),
                Event::Yes {
                    card,
                    kind: Kind::Call,
                },
            );
            rig.meet(HUNG_UP - ms(100));
            assert_eq!(rig.meeting.state(), State::Recording, "{yes}");
            assert_eq!(
                (rig.card, rig.held_from, rig.opened),
                (None, None, 1),
                "{yes}"
            );
            rig.meet(HUNG_UP + s(3));
            assert_eq!(rig.kind(), Some(CardKind::CallEnded), "{yes}");
            assert_eq!(rig.held_from, Some(HUNG_UP), "{yes}");
            rig
        };
        // Joining again 7 s later is not a yes: with no click it still ends.
        let mut rig = begun();
        rig.meet(HUNG_UP_AGAIN - ms(100));
        assert_eq!(rig.kind(), Some(CardKind::CallEnded), "{yes}");
        rig.meet(HUNG_UP + s(31));
        rig.assert_closed(Why::Unanswered, HUNG_UP);

        let mut rig = begun();
        rig.meet(s(155));
        rig.keep_going(s(155));
        rig.meet(HUNG_UP_AGAIN - ms(100));
        assert_eq!(
            (rig.card, rig.held_from, rig.opened),
            (None, None, 1),
            "{yes}"
        );
        rig.meet(HUNG_UP_AGAIN + s(3));
        assert_eq!(rig.kind(), Some(CardKind::CallEnded), "{yes}");
        rig.meet(HUNG_UP_AGAIN + s(31));
        rig.assert_closed(Why::Unanswered, HUNG_UP_AGAIN);
    }
}

/// #1588: the same call, but he stays in it after joining again and never answers "Call ended". As
/// that recording closes, the call is asked about as a new one, once. A yes records the rest, up to
/// his hang-up; with none nothing is recorded.
#[test]
fn a_call_still_running_at_the_close_is_asked_about() {
    let closed = || {
        let mut rig = Rig::with(Meeting::new(Hearing::Nothing));
        rig.meet(s(60));
        rig.yes(s(60), None, Kind::Call);
        rig.meet(HUNG_UP_AGAIN - ms(100));
        assert_eq!(rig.kind(), Some(CardKind::CallEnded));
        rig.checks(HUNG_UP + HOLD);
        rig.at(HUNG_UP + HOLD, Event::Tick);
        rig.assert_closed_and_asks(Why::Unanswered, HUNG_UP);
        rig
    };
    let mut rig = closed();
    let card = rig.id();
    rig.at(
        s(180),
        Event::Yes {
            card,
            kind: Kind::Call,
        },
    );
    assert_eq!((rig.opened, rig.meeting.state()), (2, State::Recording));
    rig.checks(s(300));
    assert_eq!(rig.card, None);
    rig.app(s(300), "com.brave.Browser.helper", false, true);
    rig.at(s(331), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(300));

    let mut rig = closed();
    rig.checks(s(400));
    assert_eq!((rig.opened, rig.meeting.state()), (1, State::Idle));
    assert_eq!(rig.card, None);

    // Whoever stops it himself is not asked.
    let mut rig = Rig::in_zoom();
    rig.at(s(60), Event::Stop);
    rig.assert_closed(Why::Stopped, s(60));
}

// --- "Transcribe?" by itself (R-46, R-47) -----------------------------------------------------

const BRAVE: &str = "com.brave.Browser";

impl Rig {
    /// A card that nobody asked for is up, for a call in `app`: it holds no key, and nothing is open
    /// for it.
    fn assert_asks(&self, app: &str) {
        assert_eq!(self.meeting.state(), State::Asked);
        assert_eq!(self.kind(), Some(CardKind::Transcribe));
        assert!(!self.card.unwrap().takes_keys());
        assert_eq!(self.meeting.asked_for(), Some(&bundle(app)));
    }

    /// The readings of every 2 seconds up to `until` bring no card and open nothing.
    fn assert_silent(&mut self, until: At) {
        let opened = self.opened;
        while self.now + s(2) <= until {
            self.read(self.now + s(2), Cause::Check);
            assert_eq!((self.card, self.opened), (None, opened), "{:?}", self.now);
        }
    }
}

/// AC-28: Meet in Brave as recorded. The card comes 5 s after the page has the microphone and the
/// sound, for 20 s; and not again for that call, not after he hung up and joined again 7 s later
/// either. Nothing is opened. The next call brings it again.
#[test]
fn the_card_comes_once_for_a_call() {
    let mut rig = Rig::with(Meeting::new(Hearing::Nothing));
    rig.meet(ms(48_600));
    assert_eq!((rig.card, rig.meeting.state()), (None, State::Idle));
    rig.meet(ms(48_700));
    rig.assert_asks(BRAVE);
    assert_eq!(rig.card.unwrap().until, ms(68_700));
    rig.meet(ms(68_700));
    assert_eq!((rig.card, rig.meeting.state()), (None, State::Idle));
    for at in 69..=175 {
        rig.meet(s(at));
        assert_eq!((rig.card, rig.opened), (None, 0), "{at}");
    }
    // As its page did both times: the sound first, and the microphone 3.5 s later.
    rig.app(ms(176_500), "com.brave.Browser.helper", false, true);
    rig.app(s(180), "com.brave.Browser.helper", true, true);
    rig.at(s(185), Event::Tick);
    rig.assert_asks(BRAVE);

    // Its yes records that call, and only until it ends.
    let card = rig.id();
    rig.at(
        s(190),
        Event::Yes {
            card,
            kind: Kind::Call,
        },
    );
    assert_eq!((rig.opened, rig.meeting.state()), (1, State::Recording));
    rig.app(s(250), "com.brave.Browser.helper", false, false);
    rig.at(s(281), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(250));
}

/// AC-28: after a no it does not come back in that call, also when its microphone comes and goes, as
/// a mute may do, while the others go on. Ten minutes without it are another call.
#[test]
fn a_no_is_for_the_whole_call() {
    let mut rig = Rig::new();
    rig.app(s(5), CHROME, true, true);
    rig.at(s(12), Event::Tick);
    rig.assert_asks(CHROME);
    let card = rig.id();
    rig.at(s(12), Event::No(card));
    let muted = [(20, 21), (60, 90), (120, 600)];
    for (off, on) in muted {
        rig.assert_silent(s(off - 1));
        rig.app(s(off), CHROME, false, true);
        rig.assert_silent(s(on - 1));
        rig.app(s(on), CHROME, true, true);
    }
    rig.assert_silent(s(700));
    rig.app(s(701), CHROME, false, true);
    rig.assert_silent(s(1_300));
    rig.app(s(1_301), CHROME, true, true);
    rig.at(s(1_306), Event::Tick);
    rig.assert_asks(CHROME);
}

/// AC-28: less than 5 s, the microphone alone (a voice note), the sound alone (a video), and an app
/// whose calls nobody measured bring nothing.
#[test]
fn what_is_no_call_brings_no_card() {
    for (app, microphone, sound, seconds) in [
        (CHROME, true, true, 4),
        (CHROME, true, false, 600),
        (CHROME, false, true, 600),
        (ZOOM, true, true, 600),
        (OFF_LIST, true, true, 600),
    ] {
        let mut rig = Rig::new();
        rig.app(s(5), app, microphone, sound);
        rig.assert_silent(s(5 + seconds));
        rig.app(ms(5_900 + seconds * 1_000), app, false, false);
        rig.assert_silent(s(1_300));
    }
}

/// A meeting he started himself is asked about by nobody: not when he stops it with the call still
/// on. The next call is.
#[test]
fn a_call_he_recorded_brings_no_card() {
    let mut rig = Rig::new();
    rig.app(s(5), CHROME, true, true);
    rig.yes(s(8), None, Kind::Call);
    rig.at(s(60), Event::Stop);
    rig.assert_closed(Why::Stopped, s(60));
    rig.assert_silent(s(200));
    rig.app(s(200), CHROME, false, false);
    rig.assert_silent(s(210));
    rig.app(s(211), CHROME, true, true);
    rig.at(s(216), Event::Tick);
    rig.assert_asks(CHROME);
}

/// The next call begins while "Call ended" is up. "Stop now" is for the one that ended, so the new
/// one brings its card; "Keep going" takes it into the meeting, and then Stop is for it too.
#[test]
fn a_call_that_begins_under_call_ended() {
    let next = || {
        let mut rig = Rig::new();
        rig.app(s(5), CHROME, true, true);
        rig.yes(s(8), None, Kind::Call);
        rig.app(s(100), CHROME, false, false);
        rig.at(s(112), Event::Tick);
        rig.app(s(113), CHROME, true, true);
        assert_eq!(rig.kind(), Some(CardKind::CallEnded));
        rig
    };
    let mut rig = next();
    let card = rig.id();
    rig.at(s(115), Event::StopNow(card));
    rig.assert_closed_until(Why::Stopped, s(100), s(118));
    rig.at(s(118), Event::Tick);
    rig.assert_asks(CHROME);
    assert_eq!(rig.opened, 1);

    let mut rig = next();
    rig.keep_going(s(115));
    rig.at(s(130), Event::Stop);
    rig.assert_silent(s(200));
}

impl Rig {
    /// Closed, and `next` is when a call is asked about.
    fn assert_closed_until(&self, why: Why, kept: At, next: At) {
        assert_eq!(self.meeting.state(), State::Closed(why));
        assert_eq!((self.kept, self.card), (Some(kept), None));
        assert_eq!(self.meeting.next_at(), Some(next));
    }
}

/// R-47: with its place taken the card tries again each second, for 2 minutes in all, and lasts its
/// 20 s from when it shows. A call that ended meanwhile is asked about no more, and "Start meeting"
/// works all that time.
#[test]
fn a_card_waits_for_its_place() {
    let refused = |rig: &mut Rig, from: u64, until: u64| {
        for at in from..=until {
            rig.at(s(at), Event::Tick);
            rig.assert_asks(CHROME);
            let card = rig.id();
            rig.at(s(at), Event::NotNow(card));
            assert_eq!((rig.card, rig.meeting.state()), (None, State::Idle));
        }
    };
    let begun = || {
        let mut rig = Rig::new();
        rig.app(s(5), CHROME, true, true);
        rig
    };
    let mut rig = begun();
    refused(&mut rig, 10, 60);
    rig.at(s(61), Event::Tick);
    assert_eq!(rig.card.unwrap().until, s(81));
    rig.at(s(81), Event::Tick);
    rig.assert_silent(s(300));

    let mut rig = begun();
    refused(&mut rig, 10, 130);
    rig.assert_silent(s(300));

    let mut rig = begun();
    refused(&mut rig, 10, 60);
    rig.app(ms(60_500), CHROME, false, false);
    rig.assert_silent(s(300));

    let mut rig = begun();
    refused(&mut rig, 10, 60);
    rig.at(ms(60_500), Event::Ask { app: None });
    assert!(rig.card.unwrap().takes_keys());
    rig.at(ms(80_500), Event::Tick);
    rig.assert_silent(s(300));
}

/// While nobody can tell who is in a call nothing asks. A tick that comes hours late, as after a
/// sleep, does not use the card up, and a call that is over by then has none.
#[test]
fn a_card_that_comes_late() {
    let mut rig = Rig::new();
    rig.app(s(5), CHROME, true, true);
    rig.cannot_read(s(8));
    rig.at(s(60), Event::Tick);
    assert_eq!((rig.card, rig.meeting.next_at()), (None, None));
    rig.read(s(61), Cause::Check);
    rig.assert_asks(CHROME);

    let mut rig = Rig::new();
    rig.app(s(5), CHROME, true, true);
    rig.raw(s(9_000), Event::Tick);
    assert_eq!(rig.card.unwrap().until, s(9_020));

    let mut rig = Rig::new();
    rig.app(s(5), CHROME, true, true);
    rig.apps.clear();
    let processes = rig.processes();
    rig.senses.read(s(9_000), Cause::Check, Some(&processes));
    let reading = Arc::new(rig.senses.reading().clone());
    rig.raw(s(9_000), Event::Sense(reading));
    assert_eq!((rig.card, rig.meeting.next_at()), (None, None));
}

// --- Silence (R-12, 6.2) --------------------------------------------------------------------

/// AC-7: a lobby or a tab that keeps the microphone brings the card by silence, and again 10
/// minutes after "Keep going". The same where no recognizer can hear anybody.
#[test]
fn silence_asks_again() {
    let mut rig = Rig::in_zoom();
    rig.keep_going_through(&[610, 1_210, 1_810]);
}

impl Rig {
    /// The card comes at each of these, and is answered 25 s later.
    fn keep_going_through(&mut self, holds: &[u64]) {
        for hold in holds {
            self.at(s(hold - 1), Event::Tick);
            assert_eq!(self.card, None, "{hold}");
            self.at(s(*hold), Event::Tick);
            assert!(self.card.is_some(), "{hold}");
            self.keep_going(s(hold + 25));
        }
    }
}

/// 6.2: words still being recognized are not silence, for 2 minutes at most, so a song that
/// never ends its guesses closes too.
#[test]
fn pending_words_wait_two_minutes() {
    let mut rig = Rig::in_zoom();
    rig.at(
        s(500),
        Event::Pending {
            side: Side::Them,
            from: Some(s(495)),
        },
    );
    rig.read(s(600), Cause::Check);
    rig.at(s(729), Event::Tick);
    assert_eq!(rig.card, None);
    rig.at(s(730), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));
    rig.at(s(761), Event::Tick);
    rig.assert_closed_and_asks(Why::Unanswered, s(730));

    // They turn out to be speech: no question.
    let mut rig = Rig::in_zoom();
    rig.at(
        s(500),
        Event::Pending {
            side: Side::Them,
            from: Some(s(495)),
        },
    );
    rig.read(s(600), Cause::Check);
    rig.at(
        s(640),
        Event::Heard {
            side: Side::Them,
            until: s(638),
        },
    );
    rig.at(
        s(640),
        Event::Pending {
            side: Side::Them,
            from: None,
        },
    );
    rig.at(s(700), Event::Tick);
    assert_eq!(rig.card, None);

    // They turn out to be nothing: at once.
    let mut rig = Rig::in_zoom();
    rig.at(
        s(500),
        Event::Pending {
            side: Side::Them,
            from: Some(s(495)),
        },
    );
    rig.read(s(600), Cause::Check);
    rig.at(
        s(640),
        Event::Pending {
            side: Side::Them,
            from: None,
        },
    );
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));
}

/// 6.2: pending words hold back no other end.
#[test]
fn pending_words_do_not_hold_a_hang_up() {
    let mut rig = Rig::in_zoom();
    rig.at(
        s(50),
        Event::Pending {
            side: Side::Them,
            from: Some(s(49)),
        },
    );
    rig.app(s(100), ZOOM, false, false);
    rig.at(s(131), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(100));
}

/// Speech that comes with the card up does not take it away.
#[test]
fn speech_does_not_answer_the_card() {
    let mut rig = Rig::in_zoom();
    rig.at(s(610), Event::Tick);
    rig.at(
        s(615),
        Event::Heard {
            side: Side::Them,
            until: s(609),
        },
    );
    rig.at(s(641), Event::Tick);
    rig.assert_closed_and_asks(Why::Unanswered, s(610));
}

/// R-15: of the rows that ask, a room has only the 10 minutes of silence and the 2 hours.
#[test]
fn what_a_room_asks() {
    let mut rig = Rig::new();
    rig.cannot_read(s(1));
    rig.yes(s(10), None, Kind::Room);
    for at in (60..=7_200).step_by(60) {
        rig.at(
            s(at),
            Event::Heard {
                side: Side::Room,
                until: s(at),
            },
        );
        assert_eq!(rig.card, None, "{at}");
    }
    rig.at(s(7_210), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::StillThere));
    rig.keep_going(s(7_215));
    // Silence since 7,210, where the hold began.
    rig.at(s(7_809), Event::Tick);
    assert_eq!(rig.card, None);
    rig.at(s(7_810), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));
}

// --- A sensor that cannot read (R-12, 6.5) ----------------------------------------------------

/// It asks every 10 minutes. When it can read again, nobody knows what came in between: it asks,
/// from the last moment the call was known to be there, whether the app is there or not.
#[test]
fn a_sensor_that_cannot_read() {
    let gap = || {
        let mut rig = Rig::in_zoom();
        rig.talk(s(70));
        rig.cannot_read(s(80));
        rig
    };
    let mut rig = gap();
    rig.at(
        s(600),
        Event::Heard {
            side: Side::Them,
            until: s(600),
        },
    );
    rig.at(s(669), Event::Tick);
    assert_eq!(rig.card, None);
    rig.at(s(670), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::StillThere));
    rig.at(s(701), Event::Tick);
    rig.assert_closed(Why::Unanswered, s(670));

    for there in [true, false] {
        let mut rig = gap();
        rig.apps.insert(ZOOM, (there, there));
        rig.read(s(200), Cause::Check);
        assert_eq!(
            (rig.kind(), rig.held_from),
            (Some(CardKind::CallEnded), Some(s(70)))
        );
        // He has time to answer, although the hold began long ago.
        assert_eq!(rig.card.unwrap().until, s(228));
    }
}

/// Readings that stop coming are the same as a sensor that cannot read.
#[test]
fn readings_that_stop() {
    let mut rig = Rig::in_zoom();
    rig.talk(s(70));
    rig.at(
        s(600),
        Event::Heard {
            side: Side::Them,
            until: s(600),
        },
    );
    rig.at(s(670), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::StillThere));
}

/// What a click kept is never deleted by an end that is found later, and one click is enough.
#[test]
fn a_click_is_never_undone() {
    let mut rig = Rig::in_zoom();
    rig.talk(s(70));
    rig.cannot_read(s(80));
    for hold in [670, 1_270, 1_870] {
        rig.at(
            s(hold - 1),
            Event::Heard {
                side: Side::Them,
                until: s(hold - 1),
            },
        );
        rig.at(s(hold), Event::Tick);
        rig.keep_going(s(hold + 20));
    }
    rig.apps.insert(ZOOM, (false, false));
    rig.read(s(1_900), Cause::Check);
    assert_eq!(rig.held_from, Some(s(1_890)));

    // The end is found while a question is up, 10 minutes later.
    let mut rig = Rig::in_zoom();
    rig.talk(s(70));
    rig.cannot_read(s(80));
    rig.at(
        s(600),
        Event::Heard {
            side: Side::Them,
            until: s(600),
        },
    );
    rig.at(s(670), Event::Tick);
    rig.apps.insert(ZOOM, (false, false));
    rig.read(s(680), Cause::Check);
    rig.keep_going(s(685));
    rig.at(s(1_200), Event::Tick);
    assert_eq!((rig.meeting.state(), rig.card), (State::Recording, None));
}

/// AC-7: an older tab is no other call after a reading that failed either, also when it lets go
/// and takes the microphone again: then the call is new, and only its own seconds go.
#[test]
fn an_older_tab_after_a_failed_reading() {
    let mut rig = Rig::new();
    rig.app(s(1), CHROME, true, true);
    rig.app(s(5), ZOOM, true, true);
    // A no to its own card.
    rig.at(s(6), Event::Tick);
    rig.at(s(7), Event::No(rig.id()));
    rig.yes(s(10), Some(ZOOM), Kind::Call);
    rig.read(s(79), Cause::Check);
    rig.cannot_read(s(80));
    rig.read(s(81), Cause::Check);
    rig.talk(s(3_681));
    assert_eq!((rig.meeting.state(), rig.card), (State::Recording, None));
    rig.app(s(3_700), CHROME, false, true);
    rig.app(s(3_701), CHROME, true, true);
    rig.at(s(3_706), Event::Tick);
    rig.assert_closed_and_asks(Why::AnotherCall, s(3_701));
}

/// Another call is not forgotten because one reading failed, nor when it began while nothing could
/// be read: whoever had no microphone at the yes is new. In a room too.
#[test]
fn another_call_across_a_failed_reading() {
    for kind in [Kind::Call, Kind::Room] {
        let mut rig = Rig::new();
        rig.app(s(5), ZOOM, true, true);
        rig.yes(s(10), Some(ZOOM), kind);
        rig.read(s(98), Cause::Check);
        rig.app(s(100), TEAMS, true, true);
        rig.read(ms(101_500), Cause::Check);
        rig.cannot_read(s(102));
        rig.read(s(103), Cause::Check);
        rig.at(s(106), Event::Tick);
        rig.assert_closed_and_asks(Why::AnotherCall, s(100));
    }
    let mut rig = Rig::new();
    rig.yes(s(10), None, Kind::Room);
    rig.cannot_read(s(80));
    rig.apps.insert(TEAMS, (true, true));
    rig.read(s(90), Cause::Check);
    rig.at(s(95), Event::Tick);
    rig.assert_closed_and_asks(Why::AnotherCall, s(90));
}

/// Nobody saw the other call stop: its seconds and its first moment stand, however few the
/// readings are. A click made meanwhile keeps what came before it.
#[test]
fn another_call_with_few_readings() {
    let room = || {
        let mut rig = Rig::new();
        rig.yes(s(10), None, Kind::Room);
        rig.app(s(100), TEAMS, true, true);
        rig.cannot_read(s(102));
        rig
    };
    let mut rig = room();
    rig.at(s(105), Event::Tick);
    assert_eq!(rig.meeting.state(), State::Recording);
    rig.read(s(106), Cause::Check);
    rig.assert_closed_and_asks(Why::AnotherCall, s(100));

    // It had stopped: no call.
    let mut rig = room();
    rig.apps.insert(TEAMS, (false, false));
    rig.read(s(106), Cause::Check);
    rig.at(s(120), Event::Tick);
    assert_eq!(rig.meeting.state(), State::Recording);

    let mut rig = room();
    rig.at(s(610), Event::Tick);
    rig.keep_going(s(620));
    rig.read(s(700), Cause::Check);
    rig.assert_closed_and_asks(Why::AnotherCall, s(620));
}

/// A microphone taken just before the yes and told just after it is not another call, but it can
/// be this one.
#[test]
fn a_start_told_after_the_yes() {
    for (app, there) in [(Some(ZOOM), true), (None, false)] {
        let mut rig = Rig::new();
        rig.app(s(5), ZOOM, there, there);
        rig.at(
            s(9),
            Event::Ask {
                app: app.map(bundle),
            },
        );
        rig.apps.insert(CHROME, (true, true));
        let processes = rig.processes();
        rig.senses.read(
            ms(9_950),
            Cause::Notice { pid: pid(CHROME) },
            Some(&processes),
        );
        let card = rig.id();
        rig.at(
            s(10),
            Event::Yes {
                card,
                kind: Kind::Call,
            },
        );
        rig.raw(
            ms(10_050),
            Event::Sense(Arc::new(rig.senses.reading().clone())),
        );
        rig.at(s(30), Event::Tick);
        assert_eq!(rig.meeting.state(), State::Recording);
        rig.app(s(40), CHROME, false, false);
        assert_eq!(rig.held_from, (!there).then_some(s(40)));
    }
}

/// The same microphone later: a video after a failed reading is no call, a new start is one.
#[test]
fn a_start_told_after_the_yes_stays_older() {
    let rig = || {
        let mut rig = Rig::new();
        rig.app(s(5), ZOOM, true, true);
        rig.at(
            s(9),
            Event::Ask {
                app: Some(bundle(ZOOM)),
            },
        );
        rig.apps.insert(CHROME, (true, false));
        let processes = rig.processes();
        rig.senses.read(
            ms(9_950),
            Cause::Notice { pid: pid(CHROME) },
            Some(&processes),
        );
        let card = rig.id();
        rig.at(
            s(10),
            Event::Yes {
                card,
                kind: Kind::Call,
            },
        );
        rig.raw(
            ms(10_050),
            Event::Sense(Arc::new(rig.senses.reading().clone())),
        );
        rig.read(s(100), Cause::Check);
        let side = Side::Me;
        rig.raw(
            s(100),
            Event::Heard {
                side,
                until: s(100),
            },
        );
        rig
    };
    let mut video = rig();
    video.cannot_read(s(101));
    video.read(s(102), Cause::Check);
    video.app(s(200), CHROME, true, true);
    video.at(s(300), Event::Tick);
    assert_eq!(
        (video.meeting.state(), video.card),
        (State::Recording, None)
    );

    // It let go and took it again, and only the last reading was told.
    let mut call = rig();
    call.apps.insert(CHROME, (false, false));
    let processes = call.processes();
    call.senses
        .read(ms(100_200), Cause::Check, Some(&processes));
    call.app(ms(100_600), CHROME, true, true);
    call.at(s(106), Event::Tick);
    call.assert_closed_and_asks(Why::AnotherCall, ms(100_600));
}

/// When nothing could be read for very long, 10 minutes at most go with the other call.
#[test]
fn a_long_blind_time_deletes_ten_minutes_at_most() {
    let mut rig = Rig::new();
    rig.yes(s(10), None, Kind::Room);
    rig.app(s(100), TEAMS, true, true);
    rig.cannot_read(s(101));
    while rig.now < s(3_600) {
        let until = rig.now + s(60);
        rig.at(
            until,
            Event::Heard {
                side: Side::Room,
                until,
            },
        );
    }
    rig.read(s(3_700), Cause::Check);
    assert_eq!(rig.meeting.state(), State::Closed(Why::AnotherCall));
    // Nobody saw that call for an hour, so its card counts 5 s from now.
    rig.at(s(3_705), Event::Tick);
    rig.assert_closed_and_asks(Why::AnotherCall, s(3_100));
}

/// A call that was over when readings came back is over: a new one a moment later starts there.
#[test]
fn a_call_that_ended_unseen_is_not_joined_to_the_next() {
    let mut rig = Rig::new();
    rig.yes(s(10), None, Kind::Room);
    rig.app(s(100), TEAMS, true, true);
    rig.cannot_read(s(101));
    while rig.now < s(3_540) {
        let until = rig.now + s(60);
        rig.at(
            until,
            Event::Heard {
                side: Side::Room,
                until,
            },
        );
    }
    rig.noticed(s(3_600), TEAMS, false, false);
    rig.app(s(3_602), TEAMS, true, true);
    rig.at(s(3_604), Event::Tick);
    assert_eq!(rig.meeting.state(), State::Recording);
    rig.at(s(3_607), Event::Tick);
    rig.assert_closed_and_asks(Why::AnotherCall, s(3_602));
}

/// R-21: "Stop and delete" pressed as the meeting closes by itself still asks to delete it.
#[test]
fn stop_and_delete_comes_late() {
    let mut rig = Rig::in_zoom();
    rig.app(s(100), ZOOM, false, false);
    rig.at(s(130), Event::StopAndDelete);
    rig.assert_closed(Why::Unanswered, s(100));
    assert!(rig.confirm);

    // And with the next call's card already up.
    let mut rig = Rig::in_zoom();
    rig.app(s(100), TEAMS, true, true);
    rig.at(
        s(105),
        Event::Ask {
            app: Some(bundle(TEAMS)),
        },
    );
    rig.at(s(106), Event::StopAndDelete);
    assert!(rig.confirm && rig.meeting.state() == State::Asked);

    // With no meeting before there is nothing to delete.
    let mut rig = Rig::new();
    rig.at(s(1), Event::StopAndDelete);
    assert!(!rig.confirm);
}

/// What was being recognized for the meeting before is not this one's.
#[test]
fn pending_words_of_the_meeting_before() {
    let mut rig = Rig::in_zoom();
    rig.at(s(50), Event::Stop);
    rig.why = None;
    rig.yes(s(60), Some(ZOOM), Kind::Call);
    rig.at(
        s(61),
        Event::Pending {
            side: Side::Me,
            from: Some(s(48)),
        },
    );
    rig.read(s(600), Cause::Check);
    rig.at(s(660), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));
}

/// The app was already gone at a click made with nothing to read: when it comes back, the 2 seconds
/// of R-14 are not known, so the card is there at once.
#[test]
fn gone_before_a_blind_click_asks_at_once() {
    let mut rig = Rig::in_zoom();
    rig.talk(s(70));
    rig.cannot_read(s(80));
    rig.at(
        s(600),
        Event::Heard {
            side: Side::Them,
            until: s(600),
        },
    );
    rig.keep_going(s(690));
    rig.apps.insert(ZOOM, (false, false));
    rig.read(ms(690_500), Cause::Check);
    assert_eq!(
        (rig.kind(), rig.held_from),
        (Some(CardKind::CallEnded), Some(s(690)))
    );
    rig.app(ms(691_500), ZOOM, true, true);
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));
}

/// R-14: the app lets go in the very instant of "Keep going". That is known from the click on, not from
/// before it, so its 2 seconds are waited: a call that comes back in them is the same one, with no card.
#[test]
fn gone_in_the_instant_of_a_click_waits_the_two_seconds() {
    let mut rig = Rig::in_zoom();
    rig.read(s(600), Cause::Check);
    rig.keep_going(s(630));
    rig.app(s(630), ZOOM, false, false);
    assert_eq!((rig.kind(), rig.held_from), (None, Some(s(630))));
    rig.app(s(631), ZOOM, true, true);
    assert_eq!((rig.kind(), rig.held_from), (None, None));

    // The same without the call back: its card comes after the 2 seconds.
    rig.app(s(700), ZOOM, false, false);
    rig.at(s(703), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));
}

/// A reading is dated by when it was made, not by when it comes.
#[test]
fn a_reading_that_comes_late() {
    let mut rig = Rig::in_zoom();
    rig.read(s(100), Cause::Check);
    rig.raw(s(108), Event::Sense(Arc::new(rig.senses.reading().clone())));
    rig.cannot_read(s(109));
    rig.apps.insert(ZOOM, (false, false));
    rig.read(s(111), Cause::Check);
    assert_eq!(rig.held_from, Some(s(100)));
}

/// Speech cannot have been said later than now.
#[test]
fn speech_from_the_future() {
    let mut rig = Rig::in_zoom();
    rig.at(
        s(20),
        Event::Heard {
            side: Side::Them,
            until: s(5_000),
        },
    );
    rig.read(s(600), Cause::Check);
    rig.at(s(620), Event::Tick);
    assert_eq!(rig.kind(), Some(CardKind::CallEnded));
}

// --- Every order ----------------------------------------------------------------------------

/// R-15 over every order of five steps (six passed too, on 24 December 2026, in 18 s): what stays never goes more than 10 minutes past the end
/// of the call, or past the last "Keep going", and never less than that click kept. And a call that ends with nobody there is closed
/// within 10 minutes and a half. Half of the starts are with nobody heard (R-53), which closes only a meeting where nobody spoke
/// or clicked and nothing failed.
#[test]
fn never_long_after_the_end() {
    const STEPS: u32 = 10;
    for (n, silent) in (0..STEPS.pow(5)).flat_map(|n| [(n, false), (n, true)]) {
        let mut rig = if silent {
            Rig::nobody(Kind::Call)
        } else {
            Rig::in_zoom()
        };
        let (mut over, mut deaf) = (!silent, false);
        let (mut now, mut there_until, mut clicked) = (s(10), s(10), s(10));
        for i in 0..5 {
            let step = n / STEPS.pow(i) % STEPS;
            now += match step {
                0 => s(1),
                1 => s(29),
                2 => s(400),
                _ => ms(1_500),
            };
            let on = rig.apps[ZOOM].0;
            if on && rig.why.is_none() {
                there_until = now;
            }
            match step {
                0..=2 => rig.read(now, Cause::Check),
                3 => rig.app(now, ZOOM, !on, !on),
                4 => {
                    // It changes and only the next check will tell.
                    rig.apps.insert(ZOOM, (!on, !on));
                }
                5 => rig.cannot_read(now),
                6 => {
                    rig.at(now, Event::Tick);
                    if let Some(card) = rig
                        .card
                        .filter(|c| !matches!(c.kind, CardKind::NobodyYet | CardKind::Transcribe))
                    {
                        rig.raw(now, Event::KeepGoing(card.id));
                        over = true;
                        there_until = now;
                        clicked = now;
                    }
                }
                7 => {
                    let side = Side::Them;
                    rig.at(now, Event::Heard { side, until: now });
                    over |= rig.why.is_none();
                }
                8 => {
                    deaf = !deaf;
                    rig.at(now, Event::CannotHear(deaf));
                    over |= rig.why.is_none();
                }
                _ => rig.at(
                    now,
                    Event::Pending {
                        side: Side::Me,
                        from: Some(now),
                    },
                ),
            }
        }
        if rig.why.is_none() {
            // Nobody is there any more.
            if rig.apps[ZOOM].0 {
                there_until = now;
            }
            rig.apps.insert(ZOOM, (false, false));
            // The check of every 2 seconds tells.
            rig.read(now + s(2), Cause::Check);
            rig.at(now + minutes(10) + s(31), Event::Tick);
        }
        let kept = rig
            .kept
            .unwrap_or_else(|| panic!("{n}: still open at {:?}", rig.now));
        assert!(
            kept <= there_until + minutes(10),
            "{n}: {kept:?} after {there_until:?}"
        );
        assert!(!over || rig.why != Some(Why::NobodyHeard), "{n}");
        assert!(kept >= clicked, "{n}: {kept:?} undoes {clicked:?}");
    }
}

// --- A start with nobody (R-53, AC-37) ----------------------------------------------------

impl Rig {
    /// Recording since 10 s with nobody heard: in a Zoom call, or in a room.
    fn nobody(kind: Kind) -> Self {
        Rig::nobody_with(Hearing::Words, kind)
    }

    fn nobody_with(hearing: Hearing, kind: Kind) -> Self {
        let mut rig = Rig::with(Meeting::new(hearing));
        if kind == Kind::Call {
            rig.app(s(5), ZOOM, true, true);
        }
        rig.yes_in_silence(s(10), (kind == Kind::Call).then_some(ZOOM), kind);
        rig
    }

    /// The sensor goes on reading every 2 seconds, as in the app.
    fn quiet(&mut self, until: At) {
        while self.now + s(2) <= until {
            self.read(self.now + s(2), Cause::Check);
        }
        self.at(until, Event::Tick);
    }
}

/// AC-37: the notice at 2 minutes, the end at 5, and nothing is cut. Whoever speaks after it opens
/// nothing, also with the app still on the microphone.
#[test]
fn a_start_with_nobody() {
    for kind in [Kind::Call, Kind::Room] {
        let mut rig = Rig::nobody(kind);
        rig.quiet(s(129));
        assert_eq!(rig.card, None);
        rig.quiet(s(130));
        let card = rig.card.expect("the notice");
        assert_eq!((card.kind, card.until), (CardKind::NobodyYet, s(310)));
        assert!(!card.takes_keys());
        // It is not a hold, and has no "Keep going" yet (6.2, OPEN 3).
        assert_eq!(
            (rig.meeting.state(), rig.held_from),
            (State::Recording, None)
        );
        rig.raw(s(131), Event::KeepGoing(card.id));
        rig.quiet(s(309));
        assert_eq!(rig.kind(), Some(CardKind::NobodyYet));
        rig.quiet(s(310));
        rig.assert_closed(Why::NobodyHeard, s(310));
        assert_eq!(rig.opened, 1);
        rig.assert_nothing_opens();
    }

    let mut rig = Rig::nobody(Kind::Call);
    rig.quiet(s(140));
    rig.at(s(141), Event::StopNow(rig.id()));
    rig.assert_closed(Why::Stopped, s(141));
}

/// AC-37: the first speech ends the rule, also when its text comes late.
#[test]
fn the_first_speech_ends_the_rule() {
    for side in [Side::Me, Side::Them] {
        for said in [s(110), s(290)] {
            let mut rig = Rig::nobody(Kind::Call);
            rig.quiet(said);
            rig.raw(said, Event::Heard { side, until: said });
            assert_eq!(rig.card, None);
            // From here on, the 10 minutes.
            rig.quiet(said + minutes(10) - s(1));
            assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
            rig.quiet(said + minutes(10));
            assert_eq!(rig.kind(), Some(CardKind::CallEnded));
        }
    }

    // Begun at 4:50, and its text comes 50 seconds later.
    let them = Side::Them;
    let mut rig = Rig::nobody(Kind::Call);
    rig.quiet(s(300));
    rig.raw(
        s(300),
        Event::Pending {
            side: them,
            from: Some(s(300)),
        },
    );
    rig.quiet(s(350));
    assert_eq!(rig.meeting.state(), State::Recording);
    rig.raw(
        s(350),
        Event::Heard {
            side: them,
            until: s(349),
        },
    );
    assert_eq!(rig.card, None);

    // It was nothing: 2 minutes more at most.
    let mut rig = Rig::nobody(Kind::Call);
    rig.quiet(s(300));
    rig.raw(
        s(300),
        Event::Pending {
            side: them,
            from: Some(s(300)),
        },
    );
    rig.quiet(s(430));
    rig.assert_closed(Why::NobodyHeard, s(430));

    // Words of before the yes are of nobody in this meeting.
    let mut rig = Rig::nobody(Kind::Call);
    rig.raw(
        s(11),
        Event::Heard {
            side: them,
            until: s(9),
        },
    );
    rig.quiet(s(310));
    rig.assert_closed(Why::NobodyHeard, s(310));
}

/// AC-37: started early and joined later, the minutes count from the binding.
#[test]
fn nobody_counts_from_the_binding() {
    let mut rig = Rig::new();
    rig.yes_in_silence(s(10), None, Kind::Call);
    rig.quiet(s(294));
    assert_eq!(rig.kind(), Some(CardKind::NobodyYet));
    rig.app(s(295), ZOOM, true, true);
    rig.quiet(s(300));
    assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
    rig.quiet(s(419));
    assert_eq!(rig.card, None);
    rig.quiet(s(420));
    assert_eq!(rig.kind(), Some(CardKind::NobodyYet));
    rig.quiet(s(600));
    rig.assert_closed(Why::NobodyHeard, s(600));
}

/// AC-37: a hold hides the notice and decides, also past the 5 minutes.
#[test]
fn a_hang_up_with_nobody_has_its_own_time() {
    let hang_up = || {
        let mut rig = Rig::nobody(Kind::Call);
        rig.quiet(s(300));
        rig.app(s(300), ZOOM, false, false);
        rig.quiet(s(312));
        assert_eq!(rig.kind(), Some(CardKind::CallEnded));
        rig
    };
    let mut rig = hang_up();
    rig.quiet(s(330));
    rig.assert_closed(Why::Unanswered, s(300));

    let mut rig = hang_up();
    rig.keep_going(s(320));
    rig.quiet(s(600));
    assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));

    // A headset change is no answer: the notice comes back.
    let mut rig = Rig::nobody(Kind::Call);
    rig.quiet(s(140));
    rig.app(s(140), ZOOM, false, false);
    assert_eq!(rig.card, None);
    rig.app(s(141), ZOOM, true, true);
    assert_eq!(rig.kind(), Some(CardKind::NobodyYet));
    rig.quiet(s(310));
    rig.assert_closed(Why::NobodyHeard, s(310));
}

/// AC-37 (6.5): while a recognizer or a side is down, nothing is silence. Back again, silence
/// counts from there, and R-53 is over.
#[test]
fn a_recognizer_that_fails_closes_nothing() {
    for kind in [Kind::Call, Kind::Room] {
        let mut rig = Rig::nobody(kind);
        rig.quiet(s(140));
        // What was being recognized is lost, and puts nothing off later.
        let side = Side::Me;
        rig.raw(
            s(140),
            Event::Pending {
                side,
                from: Some(s(139)),
            },
        );
        rig.raw(s(140), Event::CannotHear(true));
        assert_eq!(rig.card, None);
        rig.quiet(s(360));
        rig.raw(s(360), Event::CannotHear(false));
        rig.quiet(s(959));
        assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
        rig.quiet(s(960));
        assert_eq!(rig.kind(), Some(CardKind::CallEnded), "{kind:?}");

        // It stays down: a question 10 minutes after, and 10 after each answer. Told again
        // it is the same failure.
        let mut rig = Rig::nobody(kind);
        rig.quiet(s(70));
        let side = Side::Me;
        rig.raw(
            s(70),
            Event::Pending {
                side,
                from: Some(s(69)),
            },
        );
        rig.raw(s(70), Event::CannotHear(true));
        rig.quiet(s(400));
        rig.raw(s(400), Event::CannotHear(true));
        rig.quiet(s(669));
        assert_eq!(rig.card, None);
        rig.quiet(s(670));
        assert_eq!(rig.kind(), Some(CardKind::StillThere), "{kind:?}");
        rig.keep_going(s(680));
        rig.quiet(s(1269));
        assert_eq!(rig.card, None);
        rig.quiet(s(1270));
        assert_eq!(rig.kind(), Some(CardKind::StillThere));
        rig.quiet(s(1300));
        rig.assert_unanswered(kind, s(1270));
    }
}

/// 6.5: the other side's 15 minutes do not run either while a recognizer is down.
#[test]
fn a_recognizer_that_fails_in_the_middle() {
    let mut rig = Rig::in_zoom();
    let side = Side::Me;
    while rig.now < s(610) {
        rig.quiet(rig.now + s(60));
        rig.raw(
            rig.now,
            Event::Heard {
                side,
                until: rig.now,
            },
        );
    }
    rig.raw(s(610), Event::CannotHear(true));
    rig.quiet(s(1209));
    assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
    rig.quiet(s(1210));
    assert_eq!(rig.kind(), Some(CardKind::StillThere));
}

/// 6.5: one that fails and comes back again and again hides no silence for more than 20 minutes.
#[test]
fn a_recognizer_that_comes_and_goes() {
    for kind in [Kind::Call, Kind::Room] {
        let mut rig = Rig::nobody(kind);
        let flap = |rig: &mut Rig, until: At| {
            while rig.now + s(540) <= until {
                rig.quiet(rig.now + s(100));
                rig.raw(rig.now, Event::CannotHear(true));
                rig.quiet(rig.now + s(2));
                rig.raw(rig.now, Event::CannotHear(false));
                rig.quiet(rig.now + s(438));
            }
            rig.quiet(until);
        };
        flap(&mut rig, s(1209));
        assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
        rig.quiet(s(1210));
        assert_eq!(rig.kind(), Some(CardKind::StillThere), "{kind:?}");
        // It answers for 20 minutes more.
        rig.keep_going(s(1220));
        flap(&mut rig, s(2409));
        assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
        rig.quiet(s(2410));
        assert_eq!(rig.kind(), Some(CardKind::StillThere), "{kind:?}");
    }
}

/// AC-37: a call that is being joined as the 5 minutes end is waited for, 5 seconds at most.
#[test]
fn a_call_joined_as_the_time_ends() {
    let join = |at| {
        let mut rig = Rig::new();
        rig.yes_in_silence(s(10), None, Kind::Call);
        rig.quiet(at);
        rig.app(at, ZOOM, true, true);
        rig
    };
    for at in [s(306), s(308)] {
        let mut rig = join(at);
        rig.quiet(at + s(6));
        assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
        rig.quiet(at + s(305));
        rig.assert_closed(Why::NobodyHeard, at + s(305));
    }
    // It did not stay.
    let mut rig = join(s(308));
    rig.app(s(309), ZOOM, false, false);
    rig.quiet(s(310));
    rig.assert_closed(Why::NobodyHeard, s(310));
}

/// The notice comes on time, so that its "3 minutes" is true; words take it away.
#[test]
fn the_notice_does_not_wait_for_pending_words() {
    let mut rig = Rig::nobody(Kind::Call);
    rig.quiet(s(120));
    let side = Side::Them;
    rig.raw(
        s(120),
        Event::Pending {
            side,
            from: Some(s(119)),
        },
    );
    rig.quiet(s(130));
    assert_eq!(rig.kind(), Some(CardKind::NobodyYet));
    rig.raw(
        s(135),
        Event::Heard {
            side,
            until: s(134),
        },
    );
    assert_eq!(rig.card, None);
}

/// Spec 12.1: with no recognizer during the call, nobody can tell a silence. A call that is seen
/// is asked about at 2 hours and never before; one that is not seen, or whose sensor cannot read,
/// every 10 minutes; a room at 2 hours; and the hang-up ends it as always.
#[test]
fn with_nobody_listening_only_the_clock_and_the_call_ask() {
    let mut rig = Rig::with(Meeting::new(Hearing::Nothing));
    rig.app(s(5), CHROME, true, true);
    rig.yes_in_silence(s(10), Some(CHROME), Kind::Call);
    let yes = rig.now;
    rig.quiet(yes + LONG - s(1));
    assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
    rig.quiet(yes + LONG);
    assert_eq!(rig.kind(), Some(CardKind::StillThere));
    rig.at(rig.now + s(1), Event::KeepGoing(rig.id()));
    let end = rig.now + s(60);
    rig.quiet(end);
    rig.app(end, CHROME, false, false);
    rig.at(end + HOLD, Event::Tick);
    rig.assert_closed(Why::Unanswered, end);

    let mut rig = Rig::with(Meeting::new(Hearing::Nothing));
    rig.yes_in_silence(s(10), None, Kind::Call);
    let yes = rig.now;
    rig.quiet(yes + TEN_MINUTES - s(1));
    assert_eq!(rig.card, None);
    rig.quiet(yes + TEN_MINUTES);
    assert_eq!(rig.kind(), Some(CardKind::StillThere));

    let mut rig = Rig::with(Meeting::new(Hearing::Nothing));
    rig.yes_in_silence(s(10), None, Kind::Room);
    let yes = rig.now;
    rig.quiet(yes + LONG - s(1));
    assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
    rig.quiet(yes + LONG);
    assert_eq!(rig.kind(), Some(CardKind::StillThere));
    rig.quiet(yes + LONG + HOLD);
    rig.assert_closed(Why::Unanswered, yes + LONG);

    // The sensor cannot read any more after the yes.
    let mut rig = Rig::with(Meeting::new(Hearing::Nothing));
    rig.app(s(5), CHROME, true, true);
    rig.yes_in_silence(s(10), Some(CHROME), Kind::Call);
    let blind = |rig: &mut Rig, until: At| {
        while rig.now + s(2) <= until {
            rig.cannot_read(rig.now + s(2));
        }
    };
    blind(&mut rig, s(608));
    assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
    blind(&mut rig, s(610));
    assert_eq!(rig.kind(), Some(CardKind::StillThere));
    rig.keep_going(s(620));
    blind(&mut rig, s(1_208));
    assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
    blind(&mut rig, s(1_210));
    assert_eq!(rig.kind(), Some(CardKind::StillThere));
    blind(&mut rig, s(1_240));
    rig.assert_closed(Why::Unanswered, s(1_210));
}

// --- Voices without words (R-53 with no recognizer) ---------------------------------------

/// AC-37 with voices only: the notice at 2 minutes, the end at 5. A voice begun before the end and
/// not yet confirmed is waited for, 2 minutes at most.
#[test]
fn voices_alone_close_a_start_with_nobody() {
    let side = Side::Me;
    for kind in [Kind::Call, Kind::Room] {
        let mut rig = Rig::nobody_with(Hearing::Voices, kind);
        rig.quiet(s(129));
        assert_eq!(rig.card, None);
        rig.quiet(s(130));
        assert_eq!(rig.kind(), Some(CardKind::NobodyYet), "{kind:?}");
        rig.quiet(s(309));
        assert_eq!(rig.meeting.state(), State::Recording);
        rig.quiet(s(310));
        rig.assert_closed(Why::NobodyHeard, s(310));

        let begun = || {
            let mut rig = Rig::nobody_with(Hearing::Voices, kind);
            rig.quiet(s(308));
            let from = Some(s(308));
            rig.raw(s(308), Event::Pending { side, from });
            rig.quiet(s(312));
            assert_eq!(rig.meeting.state(), State::Recording, "{kind:?}");
            rig
        };
        let mut rig = begun();
        let until = s(312);
        rig.raw(until, Event::Heard { side, until });
        rig.quiet(s(440));
        assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));

        let mut rig = begun();
        rig.quiet(s(429));
        assert_eq!(rig.meeting.state(), State::Recording);
        rig.quiet(s(430));
        rig.assert_closed(Why::NobodyHeard, s(430));
    }
}

/// AC-37 with voices only: one voice, on either side, is enough for the whole meeting. A detector
/// that misses soft voices, or fails, after it asks nothing: only the 2 hours do.
#[test]
fn one_voice_is_enough() {
    for (kind, side) in [
        (Kind::Call, Side::Me),
        (Kind::Call, Side::Them),
        (Kind::Room, Side::Room),
    ] {
        for fails in [false, true] {
            let mut rig = Rig::nobody_with(Hearing::Voices, kind);
            rig.quiet(s(290));
            rig.raw(
                s(290),
                Event::Heard {
                    side,
                    until: s(290),
                },
            );
            assert_eq!(rig.card, None);
            if fails {
                rig.raw(s(291), Event::CannotHear(true));
            }
            rig.quiet(s(10) + LONG - s(1));
            assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
            rig.quiet(s(10) + LONG);
            assert_eq!(rig.kind(), Some(CardKind::StillThere), "{side:?}");
        }
    }
}

/// AC-37 (6.5) with voices only: one that fails before anybody was heard closes nothing by itself,
/// but an empty call is still asked about, until a voice is heard.
#[test]
fn a_voice_detector_that_fails_asks() {
    for kind in [Kind::Call, Kind::Room] {
        // It stays down: 10 minutes after, and 10 after each answer.
        let mut rig = Rig::nobody_with(Hearing::Voices, kind);
        rig.quiet(s(140));
        rig.raw(s(140), Event::CannotHear(true));
        assert_eq!(rig.card, None);
        rig.quiet(s(739));
        assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
        rig.quiet(s(740));
        assert_eq!(rig.kind(), Some(CardKind::StillThere), "{kind:?}");
        rig.keep_going(s(750));
        rig.quiet(s(1339));
        assert_eq!(rig.card, None);
        rig.quiet(s(1340));
        assert_eq!(rig.kind(), Some(CardKind::StillThere));
        rig.quiet(s(1370));
        rig.assert_unanswered(kind, s(1340));

        // It is back: 20 minutes after the yes, and not 10 after it came back.
        let back = || {
            let mut rig = Rig::nobody_with(Hearing::Voices, kind);
            rig.quiet(s(70));
            rig.raw(s(70), Event::CannotHear(true));
            rig.quiet(s(100));
            rig.raw(s(100), Event::CannotHear(false));
            rig.quiet(s(1209));
            assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
            rig
        };
        let mut rig = back();
        rig.quiet(s(1210));
        assert_eq!(rig.kind(), Some(CardKind::StillThere), "{kind:?}");

        let mut rig = back();
        let side = Side::Me;
        rig.raw(
            s(1209),
            Event::Heard {
                side,
                until: s(1209),
            },
        );
        rig.quiet(s(10) + LONG - s(1));
        assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
    }
}

/// AC-37 with voices only: "Keep going" ends the rule, and nothing about silence comes after it.
#[test]
fn keep_going_ends_the_wait_for_a_voice() {
    let mut rig = Rig::nobody_with(Hearing::Voices, Kind::Call);
    rig.quiet(s(300));
    rig.app(s(300), ZOOM, false, false);
    rig.quiet(s(303));
    rig.keep_going(s(304));
    // Back in the call, which asks once (R-15).
    rig.app(s(310), ZOOM, true, true);
    rig.keep_going(s(312));
    rig.quiet(s(10) + LONG - s(1));
    assert_eq!((rig.card, rig.meeting.state()), (None, State::Recording));
}
