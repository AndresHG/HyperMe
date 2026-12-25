//! Spec 1293, section 9 (row 1b-3): a scenario with `meetings = true` runs whole meetings with no
//! microphone, no system sound, no permission and no recognizer. The streams are
//! [`FakeCapture`]'s and the recognizer is [`FakeReader`]; the recorder, the rules, the store, the
//! steps and the page are the app's own.
//!
//! **A rig build has no other streams**: `wiring::capture` answers [`capture`] or nothing, so none
//! can open the real microphone, with a scenario or without one. In a release this file is not
//! compiled.
//!
//! The routes ([`request`]) stand for what has no window yet, the card, and for what a runner does
//! not have, a call app and voices. Stop, Delete and the rest are the page's own buttons.

use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use hyperme_core::call_sense::{AppKey, Cause, ProcessUse, Senses};
use hyperme_core::config::Config;
use hyperme_core::lang::Lang;
use hyperme_core::meeting::{CardId, CardKind, Side};
use hyperme_core::meeting_card::TranscribeCard;
use hyperme_core::meeting_recorder::{Input, MeetingCapture};
use hyperme_core::meeting_steps::{Heard, MeetingReader, Pieces};
use hyperme_core::meeting_store::StartedBy;
use hyperme_core::schedule::Zone;
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_platform::call_sense::macos::now;
use hyperme_platform::fake_capture::{Act, FakeCapture};
use hyperme_platform::fake_reader::{FakeReader, Reads};
use hyperme_platform::meeting_loop::Inbox;
use hyperme_platform::meeting_reader::macos::AppleReader;
use hyperme_platform::presence::MacClock;
use serde_json::{Value, json};
use time::UtcDateTime;

/// The call app of the script: one on the list of call apps, which no runner has.
const APP: &str = "us.zoom.xos";
const NAME: &str = "Zoom";
/// Above the highest process number of macOS, so it is nobody's.
const PID: u32 = 1_000_000;

/// How much sound the streams give at a time.
const STEP: Duration = Duration::from_millis(100);

static READER: LazyLock<FakeReader> = LazyLock::new(FakeReader::default);
static RUN: OnceLock<Run> = OnceLock::new();

/// What the routes act on.
struct Run {
    inbox: Inbox,
    streams: FakeCapture,
    call: Mutex<Call>,
}

struct Call {
    senses: Senses,
    /// The last "Transcribe?" asked, also once it is gone: a late yes to it must do nothing.
    asked: Option<(CardId, TranscribeCard)>,
}

/// Whether this run's meetings are made up.
fn on() -> bool {
    super::scenario().is_some_and(|scenario| scenario.meetings)
}

/// What records in a rig build: made-up streams that give their sound to `inbox` as time goes on,
/// both sides quiet, or nothing at all.
pub fn capture(inbox: &Inbox) -> Option<Box<dyn MeetingCapture + Send>> {
    if !on() {
        return None;
    }
    let streams = FakeCapture::default();
    for side in [Side::Me, Side::Them, Side::Room] {
        streams.act(Act::Quiet(side));
    }
    let mut at = now();
    // Nothing is open yet: this only sets their clock.
    streams.pass(at);
    let mut senses = Senses::new(at);
    senses.read(at, Cause::ListChanged, Some(&[]));
    let run = Run {
        inbox: inbox.clone(),
        streams: streams.clone(),
        call: Mutex::new(Call {
            senses,
            asked: None,
        }),
    };
    RUN.set(run).ok()?;
    let (sound, inbox) = (streams.clone(), inbox.clone());
    let play = move || {
        loop {
            std::thread::sleep(STEP);
            let end = now();
            while at < end {
                at = end.min(at + STEP);
                for news in sound.pass(at) {
                    if inbox.give(Input::Capture(news)).is_err() {
                        return;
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
        false => Reader::Apple(AppleReader),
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

fn not_asked() -> Error {
    failed("no card was asked for")
}

impl Run {
    fn call(&self) -> MutexGuard<'_, Call> {
        self.call.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The call app takes the microphone, or lets it go, and says so at once.
    fn microphone(&self, call: &mut Call, in_use: bool) -> Result<(), Error> {
        let process = ProcessUse {
            pid: PID,
            bundle_id: Some(APP.to_owned()),
            ours: false,
            microphone: in_use,
            sound: in_use,
        };
        call.senses
            .read(now(), Cause::Notice { pid: PID }, Some(&[process]));
        let reading = Arc::new(call.senses.reading().clone());
        self.inbox.give_and_wait(Input::Sense(reading))
    }

    /// What the app shows, and what the streams and the recognizer say of themselves.
    fn state(&self) -> Value {
        let shown = self.inbox.shown();
        let shown = shown.as_ref();
        json!({
            "state": shown.map(|s| format!("{:?}", s.state)),
            "recording": shown.is_some_and(|s| s.recording),
            "card": shown.and_then(|s| s.card).map(|card| format!("{:?}", card.kind)),
            "meeting": shown.and_then(|s| s.meeting.as_ref()).map(|m| m.id.0.clone()),
            "open": self.streams.is_open(),
            "asked": self.streams.asked(),
            "answered_late": self.streams.answered_late(),
            // After `open`: a deadline that closed a stream is counted by the time it reads closed.
            "expired": self.streams.expired(),
            "readings": READER.readings(),
        })
    }

    /// Carries out one route. `Ok(None)` when it is none of them.
    fn act(&self, what: &str, body: &str, config: &Config) -> Result<Option<Value>, Error> {
        match what {
            "ask" => {
                let mut call = self.call();
                self.microphone(&mut call, true)?;
                call.asked = None;
                let app = Some(AppKey::Bundle(APP.to_owned()));
                self.inbox.give_and_wait(Input::Ask { app })?;
                let shown = self.inbox.shown().and_then(|shown| shown.card);
                let shown = shown.filter(|shown| shown.kind == CardKind::Transcribe);
                let shown = shown.ok_or_else(|| failed("the app shows no card"))?;
                let card = TranscribeCard::new(StartedBy::Card, Some(NAME), Lang::En, config);
                let says = json!({
                    "title": card.title(),
                    "language": card.language(),
                    "who_reads": card.who_reads(),
                    "message": card.message(),
                });
                call.asked = Some((shown.id, card));
                return Ok(Some(says));
            }
            "yes" => {
                let call = self.call();
                let (id, card) = call.asked.as_ref().ok_or_else(not_asked)?;
                let at = UtcDateTime::now();
                let started_ms = (at - UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64;
                let offset = i32::from(MacClock.offset_at(at).whole_minutes());
                let yes = Input::yes(*id, card, started_ms, offset);
                self.inbox.give_and_wait(yes)?;
            }
            "no" => {
                let call = self.call();
                let (id, _) = call.asked.as_ref().ok_or_else(not_asked)?;
                self.inbox.give_and_wait(Input::No(*id))?;
            }
            "hang-up" => self.microphone(&mut self.call(), false)?,
            "say/me" => self.say(Side::Me, body)?,
            "say/them" => self.say(Side::Them, body)?,
            "lose/me" => self.streams.act(Act::Lose(Side::Me)),
            "lose/them" => self.streams.act(Act::Lose(Side::Them)),
            "starts/late" => self.streams.act(Act::Wait),
            "starts/now" => self.streams.act(Act::Answer),
            "reader/well" => READER.reads(Reads::Well),
            "reader/fails" => READER.reads(Reads::Fails),
            "reader/no-model" => READER.reads(Reads::NoModel),
            _ => return Ok(None),
        }
        Ok(Some(self.state()))
    }

    fn say(&self, side: Side, words: &str) -> Result<(), Error> {
        let words = words.trim();
        if words.is_empty() {
            return Err(failed("no words to say"));
        }
        let value = READER.learn(words);
        let value = value.ok_or_else(|| failed("too many phrases"))?;
        self.streams.act(Act::Says(side, value));
        Ok(())
    }
}

/// The routes of a scripted meeting, on the cleanup stand-in's port with the rig's others:
///
/// - `GET /rig/meeting`: what the app shows (`state`, `recording`, `card`, `meeting`) and what the
///   made-up streams and recognizer say of themselves: `open`, whether a stream is open or being
///   opened; `asked`, how often one was asked for; `answered_late`, how many starts came after
///   their meeting had closed; `expired`, how often the streams' deadline closed them because the
///   app had not; `readings`, how often a side was read. Each `POST` but `ask` answers
///   the same, 200, once it was carried out.
/// - `POST /rig/meeting/ask`: a call app takes the microphone and the app is asked for its card.
///   Answers with the card's words.
/// - `POST /rig/meeting/yes` and `no`: the answer to the last card asked. The app gets it also when
///   the card is gone: refusing it is the app's work.
/// - `POST /rig/meeting/say/<me|them>`, the words in the body: that side makes for a second the
///   sound that stands for them, whether anybody records or not.
/// - `POST /rig/meeting/lose/<me|them>`: that side's stream ends by itself.
/// - `POST /rig/meeting/starts/<late|now>`: macOS does not answer the starts from now on; or it
///   answers all that wait.
/// - `POST /rig/meeting/hang-up`: the call app lets the microphone go.
/// - `POST /rig/meeting/reader/<well|fails|no-model>`: how the recognizer does from now on.
///
/// 404 for any other; 503 when no meeting can be scripted, when there was nothing to do it to (no
/// card shown or asked, no words), or with the app's own reason when it refused. `None` when the
/// request is not for a meeting.
pub fn request(
    request: &str,
    config: impl FnOnce() -> Option<Arc<Config>>,
) -> Option<(&'static str, String)> {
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
    let Some(config) = config() else {
        return refused("no settings yet");
    };
    let body = request.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    match run.act(what, body, &config) {
        Ok(Some(answer)) => Some(("200 OK", answer.to_string())),
        Ok(None) => Some(("404 Not Found", json!({ "why": what }).to_string())),
        Err(e) => refused(&e.message),
    }
}

#[cfg(test)]
mod tests {
    use hyperme_core::meeting::Hearing;
    use hyperme_core::meeting_recorder::Recorder;
    use hyperme_core::meeting_store::MeetingId;
    use hyperme_platform::call_sense::macos::MacCallSense;
    use hyperme_platform::meeting_files::SoundFiles;
    use hyperme_platform::meeting_loop::inbox;
    use hyperme_platform::meeting_store::SqliteMeetingStore;
    use hyperme_platform::task_store::SqliteTaskStore;

    use super::super::{Scenario, forced};
    use super::*;

    fn scenario(meetings: bool) -> forced::Guard {
        let text = format!(
            "data_dir = \"/tmp/none\"\nlogs_dir = \"/tmp/none\"\nmeetings = {meetings}\n\
             [speech]\ntranscript = \"\"\n[cleanup]\ntext = \"\"\n"
        );
        forced::scenario(toml::from_str::<Scenario>(&text).unwrap())
    }

    fn ask(line: &str, body: &str) -> (&'static str, Value) {
        let sent = format!("{line} HTTP/1.1\r\n\r\n{body}");
        let (status, answer) = request(&sent, || Some(Arc::default())).unwrap();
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
        assert!(capture(&news).is_none());
        assert!(matches!(reader(), Reader::Apple(_)));
        let _scenario = scenario(false);
        assert!(capture(&news).is_none());
        assert!(matches!(reader(), Reader::Apple(_)));
    }

    /// Spec 1293, section 9 (row 1b-3): the routes run a meeting on the app's recorder. A yes to a
    /// card that is gone opens nothing.
    #[test]
    fn the_routes_run_a_meeting() {
        let _scenario = scenario(true);
        let dir = std::env::temp_dir().join(format!("hyperme-rig-meeting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sound = dir.join("meetings");
        std::fs::create_dir_all(&sound).unwrap();
        let tasks = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
        let store = SqliteMeetingStore::open(Arc::new(tasks), sound.clone()).unwrap();
        let store = Arc::new(store);
        let files = SoundFiles::after_the_last_run(sound, &*store).unwrap();
        let (news, waiting) = inbox();
        let streams = capture(&news).expect("the made-up streams");
        let sense = Arc::new(MacCallSense::of_this_mac());
        let recorder = Recorder::new(Hearing::Nothing, streams, files, store, sense);
        waiting.start(recorder, now, |_, _| {}).unwrap();

        assert_eq!(
            ask("POST /rig/meeting/yes", "").0,
            "503 Service Unavailable"
        );
        assert_eq!(
            ask("POST /rig/meeting/say/me", "").0,
            "503 Service Unavailable"
        );
        assert_eq!(done("ask", "")["title"], "In a call in Zoom. Transcribe?");
        done("no", "");
        let late = done("yes", "");
        assert_eq!((&late["asked"], &late["open"]), (&json!(0), &json!(false)));

        done("ask", "");
        let begun = done("yes", "");
        assert_eq!(begun["asked"], 2);
        assert_eq!(
            (&begun["open"], &begun["state"]),
            (&json!(true), &json!("Recording"))
        );
        done("say/them", "We start on Monday");
        // Its card comes after 2 seconds.
        assert_eq!(done("hang-up", "")["state"], "Closing");
        let id = MeetingId(begun["meeting"].as_str().unwrap().to_owned());
        news.give_and_wait(Input::Stop(id)).unwrap();
        let (_, closed) = ask("GET /rig/meeting", "");
        assert_eq!(
            (&closed["open"], &closed["meeting"], &closed["expired"]),
            (&json!(false), &Value::Null, &json!(0))
        );

        assert_eq!(ask("POST /rig/meeting/sing", "").0, "404 Not Found");
        assert!(request("GET /rig/marks HTTP/1.1\r\n\r\n", || None).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
