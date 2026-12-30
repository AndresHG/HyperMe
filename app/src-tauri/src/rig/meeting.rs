//! Spec 1293, section 9 (row 1b-3): a scenario with `meetings = true` runs whole meetings with no
//! microphone, no system sound, no permission and no recognizer. The streams are
//! [`FakeCapture`]'s and the recognizer is [`FakeReader`]; the recorder, the rules, the store, the
//! steps and the page are the app's own.
//!
//! **A rig build records a meeting from the real microphone and system sound only on a GitHub-hosted
//! Mac**, and only when its scenario says `real_streams = true` as well (#1630): `wiring::capture` answers [`capture`] or nothing, and
//! macOS's own streams are behind [`OnlyHosted`], which asks where it is at every opening. In a
//! release this file is not compiled.
//!
//! The routes ([`request`]) stand for what a runner does not have, a call app and voices. **None
//! gives a yes**: that is the card's own button. Stop, Delete and the rest are pressed too.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, OnceLock};
use std::time::Duration;

use hyperme_core::meeting::{Session, Side};
use hyperme_core::meeting_recorder::{Input, MeetingCapture, News, What};
use hyperme_core::meeting_steps::{Heard, MeetingReader, Pieces};
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_platform::fake_capture::{Act, FakeCapture};
use hyperme_platform::fake_reader::{FakeReader, Reads};
use hyperme_platform::meeting_capture::Dictating;
use hyperme_platform::meeting_loop::Inbox;
use hyperme_platform::meeting_reader::macos::AppleReader;
use serde_json::{Value, json};
use tauri::AppHandle;

use crate::call_sense::now;

/// The call app of the script: one on the list of call apps, which no runner has.
const APP: &str = "us.zoom.xos";

/// The app a route names in its body, or [`APP`], whose calls bring no card by themselves.
fn call_app(body: &str) -> &str {
    match body.trim() {
        "" => APP,
        app => app,
    }
}

/// How much sound the streams give at a time.
const STEP: Duration = Duration::from_millis(100);

/// The recognizer, and the sound that stands for each phrase it knew from the start.
static TAUGHT: LazyLock<(FakeReader, HashMap<&'static str, i16>)> = LazyLock::new(|| {
    let reader = FakeReader::default();
    let known = phrases()
        .iter()
        .filter_map(|words| Some((words.as_str(), reader.learn(words)?)))
        .collect();
    (reader, known)
});
static READER: LazyLock<FakeReader> = LazyLock::new(|| TAUGHT.0.clone());
static RUN: OnceLock<Run> = OnceLock::new();
static SIGN_FAILS: AtomicBool = AtomicBool::new(false);
static LOOP: LoopHold = LoopHold::new(Duration::from_secs(12));

/// AC-9 (#1630): the recorder's loop stands still, once in a run, the next time it would tell the real
/// streams to stay open, for longer than their own deadline of 5 s. That deadline is not on this loop:
/// the streams' keeper, a thread of `meeting_capture.rs`, looks at it, and nothing here reaches it.
struct LoopHold {
    asked: AtomicBool,
    held: AtomicBool,
    length: Duration,
}

impl LoopHold {
    const fn new(length: Duration) -> Self {
        LoopHold {
            asked: AtomicBool::new(false),
            held: AtomicBool::new(false),
            length,
        }
    }

    fn ask(&self) -> Result<(), Error> {
        match self.asked.swap(true, Ordering::Relaxed) {
            false => Ok(()),
            true => Err(failed("the meeting's loop is held once in a run")),
        }
    }

    /// On the recorder's loop.
    fn stand_still(&self) {
        if self.asked.load(Ordering::Relaxed) && !self.held.swap(true, Ordering::Relaxed) {
            std::thread::sleep(self.length);
        }
    }
}

/// What the routes act on.
struct Run {
    inbox: Inbox,
    /// `None` when they are macOS's own, of which nothing is known here.
    made_up: Option<FakeCapture>,
    dictating: Dictating,
}

type Streams = Box<dyn MeetingCapture + Send>;

/// macOS's own streams, which open nothing unless `hosted` says so at that moment.
struct OnlyHosted<C> {
    streams: C,
    hosted: fn() -> bool,
}

impl<C> OnlyHosted<C> {
    /// Behind the real question.
    fn new(streams: C) -> Self {
        OnlyHosted {
            streams,
            hosted: super::on_this_hosted_runner,
        }
    }
}

impl<C: MeetingCapture> MeetingCapture for OnlyHosted<C> {
    fn open(&mut self, session: &Session, side: Side) {
        if (self.hosted)() {
            self.streams.open(session, side);
        } else {
            eprintln!("rig: no real stream is opened outside a GitHub-hosted Mac");
        }
    }
    fn close(&mut self, session: Session) {
        self.streams.close(session);
    }
    fn keep_open(&mut self, session: &Session) {
        LOOP.stand_still();
        self.streams.keep_open(session);
    }
    fn is_open(&self) -> bool {
        self.streams.is_open()
    }
}

/// macOS's own streams (#1630); none in a test, wherever it runs.
fn macs_own(dictating: &Dictating, inbox: &Inbox) -> Option<OnlyHosted<Streams>> {
    if cfg!(test) {
        return None;
    }
    let news = inbox.clone();
    let streams =
        hyperme_platform::meeting_capture::macos::capture(dictating.clone(), move |heard| {
            let _ = news.give(Input::Capture(heard));
        });
    streams.map(OnlyHosted::new)
}

/// Whether this run's meetings are made up.
fn on() -> bool {
    super::scenario().is_some_and(|scenario| scenario.meetings)
}

/// What the recognizer knows from the start.
fn phrases() -> &'static [String] {
    super::scenario().map_or(&[], |scenario| &scenario.meeting_phrases)
}

/// Whether they are recorded from macOS's own streams.
fn real_streams() -> bool {
    on() && super::scenario().is_some_and(|scenario| scenario.real_streams)
}

/// Whether the red sign is to fail, as if macOS did not show it: `meetings::sign` asks.
pub fn sign_fails() -> bool {
    SIGN_FAILS.load(Ordering::Relaxed)
}

/// What a side says, without what is dictated meanwhile, as the real streams leave it out (R-23).
fn kept(dictating: &Dictating, side: Side, what: What) -> Vec<What> {
    match what {
        What::Sound { from, pcm } if side != Side::Them => dictating.leave_out(from, true, pcm),
        what => vec![what],
    }
}

/// What records in a rig build: made-up streams that give their sound to `inbox` as time goes on,
/// both sides quiet; macOS's own where the scenario asks for them; or nothing at all.
pub fn capture(dictating: Dictating, inbox: &Inbox) -> Option<Streams> {
    if !on() {
        return None;
    }
    if real_streams() {
        let streams = macs_own(&dictating, inbox)?;
        let run = Run {
            inbox: inbox.clone(),
            made_up: None,
            dictating,
        };
        RUN.set(run).ok()?;
        return Some(Box::new(streams));
    }
    let streams = FakeCapture::default();
    for side in [Side::Me, Side::Them, Side::Room] {
        streams.act(Act::Quiet(side));
    }
    let mut at = now();
    // Nothing is open yet: this only sets their clock.
    streams.pass(at);
    let run = Run {
        inbox: inbox.clone(),
        made_up: Some(streams.clone()),
        dictating: dictating.clone(),
    };
    RUN.set(run).ok()?;
    let (sound, inbox) = (streams.clone(), inbox.clone());
    let play = move || {
        loop {
            std::thread::sleep(STEP);
            let end = now();
            while at < end {
                at = end.min(at + STEP);
                for News {
                    meeting,
                    side,
                    what,
                } in sound.pass(at)
                {
                    for what in kept(&dictating, side, what) {
                        let news = News {
                            meeting,
                            side,
                            what,
                        };
                        if inbox.give(Input::Capture(news)).is_err() {
                            return;
                        }
                    }
                }
            }
        }
    };
    std::thread::Builder::new()
        .name("rig-meeting".into())
        .spawn(play)
        .ok()?;
    Some(Box::new(streams))
}

/// The recognizer of a rig build.
#[derive(Debug)]
pub enum Reader {
    Scripted(FakeReader),
    /// With no scripted meetings, as any test copy.
    Apple(AppleReader),
}

pub fn reader() -> Reader {
    match on() {
        true => Reader::Scripted(READER.clone()),
        false => Reader::Apple(AppleReader::default()),
    }
}

/// The one of live text (spec 1293, 6.2b), with the same script.
pub fn live_reader() -> Reader {
    match on() {
        true => Reader::Scripted(READER.live()),
        false => Reader::Apple(AppleReader::live()),
    }
}

impl MeetingReader for Reader {
    fn provider(&self) -> &str {
        match self {
            Reader::Scripted(reader) => reader.provider(),
            Reader::Apple(reader) => reader.provider(),
        }
    }

    fn model(&self) -> &str {
        match self {
            Reader::Scripted(reader) => reader.model(),
            Reader::Apple(reader) => reader.model(),
        }
    }

    async fn ready(&self, language: &str) -> Result<bool, Error> {
        match self {
            Reader::Scripted(reader) => reader.ready(language).await,
            Reader::Apple(reader) => reader.ready(language).await,
        }
    }

    async fn read(
        &self,
        language: &str,
        sound: Pieces,
        on_heard: &mut (dyn FnMut(Heard) + Send),
    ) -> Result<(), Error> {
        match self {
            Reader::Scripted(reader) => reader.read(language, sound, on_heard).await,
            Reader::Apple(reader) => reader.read(language, sound, on_heard).await,
        }
    }
}

fn failed(why: &str) -> Error {
    Error {
        kind: ErrorKind::Other,
        message: why.to_owned(),
    }
}

/// Takes the menu-bar icon away from macOS, or puts it back.
fn icon(app: Option<&AppHandle>, shows: bool) -> Result<(), Error> {
    let icon = app.and_then(|app| app.tray_by_id("hyperme"));
    let icon = icon.ok_or_else(|| failed("no menu-bar icon"))?;
    icon.set_visible(shows).map_err(|e| failed(&e.to_string()))
}

impl Run {
    /// What the app shows, and what the streams and the recognizer say of themselves.
    fn state(&self) -> Value {
        let shown = self.inbox.shown();
        let shown = shown.as_ref();
        let up = crate::meetings::ask::card_up();
        let made_up = self.made_up.as_ref();
        json!({
            "state": shown.map(|s| format!("{:?}", s.state)),
            "recording": shown.is_some_and(|s| s.recording),
            "card": shown.and_then(|s| s.card).map(|card| format!("{:?}", card.kind)),
            "serial": up.map(|(serial, _)| serial),
            "keys": up.map(|(_, keys)| keys),
            "meeting": shown.and_then(|s| s.meeting.as_ref()).map(|m| m.id.0.clone()),
            "open": made_up.map(MeetingCapture::is_open),
            "asked": made_up.map(FakeCapture::asked),
            "answered_late": made_up.map(FakeCapture::answered_late),
            // After `open`: a deadline that closed a stream is counted by the time it reads closed.
            "expired": made_up.map(FakeCapture::expired),
            "readings": READER.readings(),
            "dictating": self.dictating.ended_ago(now()) == Some(Duration::ZERO),
        })
    }

    /// Carries out one route. `Ok(None)` when it is none of them.
    fn act(&self, what: &str, body: &str, app: Option<&AppHandle>) -> Result<Option<Value>, Error> {
        match what {
            // As the menu's own event does it; the card and its yes are then the app's.
            "start" => {
                let app = app.ok_or_else(|| failed("no app yet"))?;
                crate::runtime::menu_action(app, "start-meeting");
            }
            "call" => super::call::talk(call_app(body), true),
            "hang-up" => {
                super::call::talk(call_app(body), false);
                eprintln!("rig: hung up by {} ms", now().as_millis());
            }
            "say/me" => self.say(Side::Me, body)?,
            "say/them" => self.say(Side::Them, body)?,
            "lose/me" => self.made_up()?.act(Act::Lose(Side::Me)),
            "lose/them" => self.made_up()?.act(Act::Lose(Side::Them)),
            "silent/them" => self.made_up()?.act(Act::Zeros(Side::Them)),
            "quiet/them" => self.made_up()?.act(Act::Quiet(Side::Them)),
            "stuck/me" => self.made_up()?.act(Act::Stuck(Side::Me)),
            "starts/late" => self.made_up()?.act(Act::Wait),
            "starts/now" => self.made_up()?.act(Act::Answer),
            "loop/holds" => match self.made_up {
                None => LOOP.ask()?,
                Some(_) => return Err(failed("only with macOS's own streams")),
            },
            "sign/fails" => SIGN_FAILS.store(true, Ordering::Relaxed),
            "sign/shows" => SIGN_FAILS.store(false, Ordering::Relaxed),
            "icon/gone" => icon(app, false)?,
            "icon/shows" => icon(app, true)?,
            "reader/well" => READER.reads(Reads::Well),
            "reader/fails" => READER.reads(Reads::Fails),
            "reader/no-model" => READER.reads(Reads::NoModel),
            _ => return Ok(None),
        }
        Ok(Some(self.state()))
    }

    /// The streams that do as a route says.
    fn made_up(&self) -> Result<&FakeCapture, Error> {
        let made_up = self.made_up.as_ref();
        made_up.ok_or_else(|| failed("the streams are macOS's own"))
    }

    fn say(&self, side: Side, words: &str) -> Result<(), Error> {
        let streams = self.made_up()?;
        let words = words.trim();
        if words.is_empty() {
            return Err(failed("no words to say"));
        }
        let known = TAUGHT.1.get(words).copied();
        let value = known.or_else(|| READER.learn(words));
        let value = value.ok_or_else(|| failed("too many phrases"))?;
        let at = now();
        let (streams_at, stamp) = streams.says_at(side, value, at);
        // So that a red about what was kept can be read from the log, since no sound of a run is kept.
        // By its number and never its words: the tests look for those in this log too.
        eprintln!(
            "rig: {side:?} says phrase {value} at {} ms, stamped {} ms, the streams at {} ms",
            at.as_millis(),
            stamp.as_millis(),
            streams_at.as_millis()
        );
        Ok(())
    }
}

/// The routes of a scripted meeting, on the cleanup stand-in's port with the rig's others:
///
/// - `GET /rig/meeting`: what the app shows (`state`, `recording`, `card`, `meeting`) and what the
///   made-up streams and recognizer say of themselves; of "Transcribe?" on the panel its number and
///   whether it takes keys, `serial` and `keys`. Then: `open`, whether a stream is open or being
///   opened; `asked`, how often one was asked for; `answered_late`, how many starts came after
///   their meeting had closed; `expired`, how often the streams' deadline closed them because the
///   app had not; `readings`, how often a side was read; `dictating`, whether the dictation's
///   microphone is on. With macOS's own streams (`real_streams`) the four about the streams are
///   null, and the routes that move them are refused. Each `POST` answers the same, 200, once it was carried out.
/// - `POST /rig/meeting/start`: "Start meeting", as the menu's event gives it. Its card comes later.
/// - `POST /rig/meeting/call`: a call app, by its bundle id in the body or else Zoom, takes the
///   microphone and plays sound, on the app's one sensor
///   (`rig/call.rs`), so the alerts hear of it too. Only the sensor is moved: the app itself tells
///   the recorder, a moment after the answer.
/// - `POST /rig/meeting/say/<me|them>`, the words in the body: that side makes for a second the
///   sound that stands for them, whether anybody records or not.
/// - `POST /rig/meeting/lose/<me|them>`: that side's stream ends by itself.
/// - `POST /rig/meeting/<silent|quiet>/them`: that side gives only zeros, as when macOS refuses the
///   Mac's sound; or the near silence it begins with.
/// - `POST /rig/meeting/stuck/me`: the microphone's stream gives nothing more, and nobody says so.
/// - `POST /rig/meeting/starts/<late|now>`: macOS does not answer the starts from now on; or it
///   answers all that wait.
/// - `POST /rig/meeting/hang-up`: that call app, named as for `call`, lets both go.
/// - `POST /rig/meeting/loop/holds`: with macOS's own streams only, the recorder's loop stands still
///   once for 12 s, longer than their own deadline (AC-9).
/// - `POST /rig/meeting/sign/<fails|shows>`: the red sign cannot be put on the screen; or it can.
/// - `POST /rig/meeting/icon/<gone|shows>`: the menu-bar icon is taken away; or put back.
/// - `POST /rig/meeting/reader/<well|fails|no-model>`: how the recognizer does from now on.
///
/// 404 for any other; 503 when no meeting can be scripted, when there was nothing to do it to (no
/// app, no words), or with the app's own reason when it refused. `None` when the
/// request is not for a meeting.
pub fn request(request: &str, app: Option<&AppHandle>) -> Option<(&'static str, String)> {
    let line = request.lines().next().unwrap_or("");
    let state = line.starts_with("GET /rig/meeting ");
    let what = line.strip_prefix("POST /rig/meeting/");
    if !state && what.is_none() {
        return None;
    }
    let refused = |why: &str| {
        let body = json!({ "why": why }).to_string();
        Some(("503 Service Unavailable", body))
    };
    let Some(run) = RUN.get() else {
        return refused("this scenario has no meetings");
    };
    let Some(what) = what.and_then(|rest| rest.split(' ').next()) else {
        return Some(("200 OK", run.state().to_string()));
    };
    let body = request.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    match run.act(what, body, app) {
        Ok(Some(answer)) => Some(("200 OK", answer.to_string())),
        Ok(None) => Some(("404 Not Found", json!({ "why": what }).to_string())),
        Err(e) => refused(&e.message),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use hyperme_core::call_sense::{AppKey, At};
    use hyperme_core::config::Config;
    use hyperme_core::config_file::ConfigFile;
    use hyperme_core::lang::Lang;
    use hyperme_core::meeting::{Do, Event, Hearing, Kind, Left, Meeting};
    use hyperme_core::meeting_card::TranscribeCard;
    use hyperme_core::meeting_recorder::{Hears, SignSeen};
    use hyperme_core::meeting_store::StartedBy;
    use hyperme_platform::meeting_loop::inbox;
    use hyperme_platform::task_store::SqliteTaskStore;
    use tauri::Manager;

    use super::super::{Scenario, forced};
    use super::*;
    use crate::meetings::{inbox_of, open_beside};

    fn parsed(meetings: bool) -> Scenario {
        let text = format!(
            "data_dir = \"/tmp/none\"\nlogs_dir = \"/tmp/none\"\nmeetings = {meetings}\n\
             [speech]\ntranscript = \"\"\n[cleanup]\ntext = \"\"\n"
        );
        toml::from_str(&text).unwrap()
    }

    fn scenario(meetings: bool) -> forced::Guard {
        forced::scenario(parsed(meetings))
    }

    /// #1630: with `meetings` alone the streams are the made-up ones; macOS's own only with the key.
    #[test]
    fn the_real_streams_only_when_the_scenario_asks() {
        let with = |meetings: bool, real: bool| {
            let mut asked = parsed(meetings);
            asked.real_streams = real;
            let _scenario = forced::scenario(asked);
            real_streams()
        };
        assert!(!real_streams(), "with no scenario");
        assert!(!with(true, false), "without the key");
        assert!(!with(false, true), "without meetings");
        assert!(with(true, true));
    }

    /// A yes to "Transcribe?": there is no other way to a session.
    fn a_yes() -> Session {
        let at = At::from_secs;
        let mut meeting = Meeting::new(Hearing::Words);
        let Some(Do::Show(card)) = meeting.handle(at(1), Event::Ask { app: None }).pop() else {
            panic!("a card")
        };
        let yes = Event::Yes {
            card: card.id,
            kind: Kind::Call,
        };
        let consent = meeting
            .handle(at(2), yes)
            .into_iter()
            .find_map(|order| match order {
                Do::Open(consent) => Some(consent),
                _ => None,
            });
        consent.expect("a consent").into_session()
    }

    /// #1630: outside a GitHub-hosted Mac nothing is opened, whatever built the streams.
    #[test]
    fn a_real_stream_opens_only_on_a_hosted_mac() {
        let opened = |hosted: Option<fn() -> bool>| {
            let streams = FakeCapture::default();
            let mut guarded = OnlyHosted::new(streams.clone());
            guarded.hosted = hosted.unwrap_or(guarded.hosted);
            let session = a_yes();
            guarded.open(&session, Side::Me);
            guarded.open(&session, Side::Them);
            (streams.asked(), guarded.is_open())
        };
        assert_eq!(opened(Some(|| false)), (0, false));
        assert_eq!(opened(Some(|| true)), (2, true));
        // The question the app asks: on a person's Mac no, also where this test runs on a hosted one.
        let asked = forced::on_a("MacBookPro18,3", || opened(None));
        assert_eq!(asked, (0, false));
        let here = super::super::on_this_hosted_runner();
        assert_eq!(opened(None), if here { (2, true) } else { (0, false) });
    }

    /// #1630, AC-9: the loop is held once in a run, when asked, and no second time. The streams' deadline
    /// runs on their keeper's thread (`meeting_capture.rs`), which this does not hold.
    #[test]
    fn the_loop_is_held_once() {
        let hold = LoopHold::new(Duration::from_millis(200));
        let takes = || {
            let start = std::time::Instant::now();
            hold.stand_still();
            start.elapsed()
        };
        assert!(takes() < hold.length, "held with nobody asking");
        hold.ask().unwrap();
        assert!(takes() >= hold.length);
        assert!(takes() < hold.length, "held again");
        hold.ask().unwrap_err();
        assert!(takes() < hold.length, "held at a second request");
    }

    fn ask(line: &str, body: &str) -> (&'static str, Value) {
        let sent = format!("{line} HTTP/1.1\r\n\r\n{body}");
        let (status, answer) = request(&sent, None).unwrap();
        (status, serde_json::from_str(&answer).unwrap())
    }

    fn done(route: &str, body: &str) -> Value {
        let (status, answer) = ask(&format!("POST /rig/meeting/{route}"), body);
        assert_eq!(status, "200 OK", "{route}: {answer}");
        answer
    }

    /// Spec 1293, section 9: a rig build has streams only when its scenario asks for meetings, and
    /// then they are the made-up ones.
    #[test]
    fn no_streams_unless_the_scenario_asks() {
        let (news, _waiting) = inbox();
        assert!(capture(Dictating::default(), &news).is_none());
        assert!(matches!(reader(), Reader::Apple(_)));
        let _scenario = scenario(false);
        assert!(capture(Dictating::default(), &news).is_none());
        assert!(matches!(reader(), Reader::Apple(_)));
    }

    /// Spec 1293, AC-14 (R-23): what is dictated is left out of the user's own side alone.
    #[test]
    fn dictated_sound_is_left_out_of_my_side() {
        let dictating = Dictating::default();
        dictating.start(At::from_secs(5), Duration::from_secs(10));
        let sound = What::Sound {
            from: At::from_secs(6),
            pcm: vec![7; 1_600],
        };
        let left = kept(&dictating, Side::Me, sound.clone());
        let silence = What::Dictated {
            from: At::from_secs(6),
            samples: 1_600,
        };
        assert_eq!(left, vec![silence]);
        assert_eq!(kept(&dictating, Side::Them, sound.clone()), vec![sound]);
    }

    /// Spec 1293, section 9 (row 1b-3): the routes run a meeting on the app's recorder, and none of
    /// them gives a yes. AC-6 (#1588): the app's own wiring tells the recorder of the hang-up.
    #[test]
    fn the_routes_run_a_meeting() {
        let clock = &crate::rig::clock::MOVING;
        let _still = clock.lock().unwrap_or_else(|p| p.into_inner());
        let _scenario = scenario(true);
        let dir = std::env::temp_dir().join(format!("hyperme-rig-meeting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sound = dir.join("meetings");
        std::fs::create_dir_all(&sound).unwrap();
        let tasks = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
        let app = tauri::test::mock_app();
        crate::bindings::events().mount_events(app.handle());
        app.manage(ConfigFile::new(dir.join("config.toml")));
        let sense = crate::call_sense::make();
        let readings = sense.subscribe();
        app.manage(sense);
        let in_a_call = || {
            let app = AppKey::Bundle(APP.to_owned());
            let uses = readings.borrow().app(&app).and_then(|a| a.microphone);
            uses.is_some()
        };
        // The app's own wiring: what tells the recorder of a hang-up is in it (#1630).
        let dictating = Some(Dictating::default());
        let launch = open_beside(app.handle(), Arc::new(tasks), sound, dictating);
        launch.expect("the store opened").join().unwrap();
        let news = inbox_of(app.handle());
        // The reading from before the call is in, as it is in the app long before a yes.
        let ready = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            news.shown().is_some()
        });
        assert!(ready, "the recorder has no reading");

        // Without the app there is no menu, there are never words to say in no body, and the loop is held
        // beside macOS's own streams only.
        for route in ["start", "say/me", "icon/gone", "loop/holds"] {
            let line = format!("POST /rig/meeting/{route}");
            assert_eq!(ask(&line, "").0, "503 Service Unavailable");
        }
        for route in ["yes", "ask", "sing"] {
            let line = format!("POST /rig/meeting/{route}");
            assert_eq!(ask(&line, "").0, "404 Not Found");
        }
        done("silent/them", "");
        done("call", "");
        assert!(in_a_call(), "the app's sensor does not name it");
        // What the sign and the card do in the app.
        news.give_and_wait(Input::Ask { app: None }).unwrap();
        let id = news.shown().unwrap().card.unwrap().id;
        let seen = SignSeen {
            at: now(),
            sign: true,
            icon: true,
            dark: false,
        };
        news.give_and_wait(Input::Sign(seen)).unwrap();
        let card = TranscribeCard::new(StartedBy::Hand, None, Lang::En, &Config::default());
        news.give_and_wait(Input::yes(id, &card, 0, 0)).unwrap();
        let (_, begun) = ask("GET /rig/meeting", "");
        assert_eq!(begun["asked"], 2, "{begun}");
        assert_eq!(
            (&begun["open"], &begun["state"]),
            (&json!(true), &json!("Recording"))
        );
        // AC-36: what the sign goes by. A silent side is not heard until it sounds; a stream that
        // gives nothing more is lost by itself, after 4 seconds.
        let is = |side: Side, hears: Hears| {
            let meeting = news.shown().unwrap().meeting.unwrap();
            meeting.sides.contains(&(side, hears))
        };
        let gets = |side: Side, hears: Hears| {
            (0..200).any(|_| {
                std::thread::sleep(Duration::from_millis(50));
                is(side, hears)
            })
        };
        assert!(gets(Side::Me, Hears::Sound));
        assert!(is(Side::Them, Hears::NothingYet));
        done("quiet/them", "");
        assert!(gets(Side::Them, Hears::Sound));
        done("starts/late", "");
        done("stuck/me", "");
        assert!(gets(Side::Me, Hears::Lost));
        done("starts/now", "");
        assert!(gets(Side::Me, Hears::Sound));
        done("say/them", "We start on Monday");
        done("hang-up", "");
        assert!(!in_a_call());
        // The sensor alone tells the recorder (#1588). Its card comes after 2 seconds.
        let closing = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            ask("GET /rig/meeting", "").1["state"] == "Closing"
        });
        assert!(closing, "the hang-up did not reach the recorder");
        // The rig's lock ends it, as macOS's own does (AC-6): the app's observers never hear the rig's.
        crate::meetings::rig_left(app.handle(), Left::Locked);
        news.give_and_wait(Input::Tick).unwrap();
        let (_, closed) = ask("GET /rig/meeting", "");
        assert_eq!(closed["state"], "Closed(MacLeft(Locked))", "{closed}");
        assert_eq!(
            (&closed["open"], &closed["meeting"], &closed["expired"]),
            (&json!(false), &Value::Null, &json!(0))
        );

        assert!(request("GET /rig/marks HTTP/1.1\r\n\r\n", None).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
