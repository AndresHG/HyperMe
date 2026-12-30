//! Spec 1293: the recorder on real files and the real store, with streams that follow a script.
//! AC-2, AC-6 to AC-9, AC-16, AC-17 and AC-36, their plain part. Every sample says when it was made.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use hyperme_core::call_sense::{AppKey, At, CallSense, Cause, ProcessUse, Reading, Senses};
use hyperme_core::config::{Config, ResolvedTask};
use hyperme_core::lang::Lang;
use hyperme_core::llm::{Event, LanguageModel, Request};
use hyperme_core::meeting::{CardId, CardKind, Fault, Hearing, Left, Session, State, Why};
use hyperme_core::meeting_card::TranscribeCard;
use hyperme_core::meeting_keep::{KeepSound, delete_old_sound};
use hyperme_core::meeting_recorder::{
    Ended, Hears, Input, MeetingCapture, NEITHER, NO_ANSWER, News, Recorder, SIGN_FRESH, Shown,
    SignSeen, TO_GO_ON, TO_START, Told, What,
};
use hyperme_core::meeting_steps::{Heard, MeetingReader, Pieces, Steps, StepsHost};
use hyperme_core::meeting_store::{
    Had, MeetingCleanup, NewMeeting, ReadSide, Sound, StartedBy, Step, StepState,
};
use tokio::sync::watch;

use super::*;
use crate::fake_capture::{Act, FakeCapture, said_at};
use crate::fake_reader::FakeReader;
use crate::meeting_capture::Dictating;
use crate::meeting_loop::{Awake, Inbox, inbox};
use crate::meeting_store::SqliteMeetingStore;
use crate::task_store::SqliteTaskStore;

const CHROME: &str = "com.google.Chrome";
const TEAMS: &str = "com.microsoft.teams2";
const STARTED_MS: i64 = 1_000_000;
const STEP: u64 = 100;
const CUT: u64 = 50;

/// What the test says of the disk.
#[derive(Default)]
struct Health {
    free: AtomicU64,
    cannot_write: AtomicBool,
    cannot_close: AtomicBool,
}

/// The real files, on a disk that fails when the test says so.
struct Disk {
    files: SoundFiles,
    health: Arc<Health>,
}

impl Disk {
    fn writes(&self) -> Result<(), Error> {
        match self.health.cannot_write.load(Ordering::SeqCst) {
            true => Err(failed("the test says so")),
            false => Ok(()),
        }
    }
}

impl MeetingFiles for Disk {
    fn free(&self) -> Option<u64> {
        Some(self.health.free.load(Ordering::SeqCst))
    }
    fn begin(&mut self, id: &MeetingId, sides: &[Side]) -> Result<(), Error> {
        self.files.begin(id, sides)
    }
    fn write(&mut self, side: Side, from: Duration, pcm: &[i16]) -> Result<(), Error> {
        self.writes()?;
        self.files.write(side, from, pcm)
    }
    fn hold(&mut self, from: Duration) -> Result<(), Error> {
        self.files.hold(from)
    }
    fn join_hold(&mut self) -> Result<(), Error> {
        self.writes()?;
        self.files.join_hold()
    }
    fn close(&mut self, cut_from: Option<Duration>) -> Result<(), Error> {
        self.files.cannot_close = self.health.cannot_close.load(Ordering::SeqCst);
        self.files.close(cut_from)
    }
}

/// Counts who keeps it reading every 2 seconds.
struct Sense(Arc<()>);

impl CallSense for Sense {
    fn subscribe(&self) -> watch::Receiver<Arc<Reading>> {
        watch::channel(Arc::new(Reading::Unreadable { since: At::ZERO })).1
    }
    fn check_often(&self) -> Box<dyn Send + Sync> {
        Box::new(self.0.clone())
    }
}

struct Rig {
    dir: PathBuf,
    store: Arc<SqliteMeetingStore>,
    health: Arc<Health>,
    often: Arc<()>,
    capture: FakeCapture,
    recorder: Recorder<FakeCapture, Disk>,
    senses: Senses,
    /// The apps in a call.
    calls: Vec<&'static str>,
    /// In milliseconds.
    now: u64,
    told: Vec<Told>,
    /// Whether the sign and the icon show, told every second; `None`: nobody answers.
    sign: Option<(bool, bool)>,
    /// The screens are asleep.
    dark: bool,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn ms(ms: u64) -> At {
    At::from_millis(ms)
}

fn pid(app: &str) -> u32 {
    if app == CHROME { 7 } else { 8 }
}

fn recorder(
    hearing: Hearing,
    dir: &Path,
    store: &Arc<SqliteMeetingStore>,
    health: &Arc<Health>,
    often: &Arc<()>,
    capture: &FakeCapture,
) -> Recorder<FakeCapture, Disk> {
    let disk = Disk {
        files: SoundFiles::new(dir.join("meetings")).unwrap(),
        health: health.clone(),
    };
    Recorder::new(
        hearing,
        capture.clone(),
        disk,
        store.clone(),
        Arc::new(Sense(often.clone())),
    )
}

impl Rig {
    /// Chrome has been in a call for 10 seconds, and nobody has said yes.
    fn new(name: &str) -> Rig {
        let dir =
            std::env::temp_dir().join(format!("hyperme-recorder-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tasks = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
        let store = SqliteMeetingStore::open(Arc::new(tasks), dir.join("meetings")).unwrap();
        let store = Arc::new(store);
        let health = Arc::new(Health::default());
        health.free.store(2 * TO_START, Ordering::SeqCst);
        let often = Arc::new(());
        let capture = FakeCapture::default();
        let mut rig = Rig {
            recorder: recorder(Hearing::Nothing, &dir, &store, &health, &often, &capture),
            dir,
            store,
            health,
            often,
            capture,
            senses: Senses::new(At::ZERO),
            calls: vec![],
            now: 0,
            told: vec![],
            sign: None,
            dark: false,
        };
        rig.read(Cause::ListChanged);
        rig.calls(&[CHROME]);
        rig.run(10_000);
        rig.sign = Some((true, true));
        rig
    }

    /// In a meeting that has just begun.
    fn recording(name: &str) -> (Rig, MeetingId) {
        let mut rig = Rig::new(name);
        let id = rig.yes().unwrap();
        (rig, id)
    }

    /// In a meeting where a voice would be told, and none is.
    fn with_nobody(name: &str) -> (Rig, MeetingId) {
        let mut rig = Rig::new(name);
        rig.recorder = recorder(
            Hearing::Voices,
            &rig.dir,
            &rig.store,
            &rig.health,
            &rig.often,
            &rig.capture,
        );
        rig.run(2_000);
        let id = rig.yes().unwrap();
        (rig, id)
    }

    fn send(&mut self, input: Input) {
        let now = ms(self.now);
        self.told.extend(self.recorder.handle(now, input));
        if self.shown().recording {
            let next = self.recorder.next_at().unwrap();
            assert!(next <= now + ms(1_000), "the deadline is renewed in time");
            assert!(next > now, "it rests until then");
        }
    }

    /// Somebody looks at the screen now, if anybody answers.
    fn look(&mut self) {
        if let Some((sign, icon)) = self.sign {
            let at = ms(self.now);
            self.send(Input::Sign(SignSeen {
                at,
                sign,
                icon,
                dark: self.dark,
            }));
        }
    }

    fn read(&mut self, cause: Cause) {
        let processes: Vec<ProcessUse> = self
            .calls
            .iter()
            .map(|app| ProcessUse {
                pid: pid(app),
                bundle_id: Some((*app).to_owned()),
                ours: false,
                microphone: true,
                sound: true,
            })
            .collect();
        self.senses.read(ms(self.now), cause, Some(&processes));
        self.send(Input::Sense(Arc::new(self.senses.reading().clone())));
    }

    /// These apps are in a call from now on, and macOS says so at once. The check of every 2 seconds
    /// was right before.
    fn calls(&mut self, apps: &[&'static str]) {
        self.read(Cause::Check);
        self.noticed(apps);
    }

    /// The same, long after the last check.
    fn noticed(&mut self, apps: &[&'static str]) {
        self.calls = apps.to_vec();
        self.read(Cause::Notice { pid: pid(CHROME) });
    }

    /// The streams go on for this long, with nobody taking what they say.
    fn blocked(&mut self, length: u64) -> Vec<News> {
        let mut news = vec![];
        for _ in 0..length / STEP {
            self.now += STEP;
            news.extend(self.capture.pass(ms(self.now)));
        }
        news
    }

    fn run(&mut self, length: u64) {
        for _ in 0..length / STEP {
            for news in self.blocked(STEP) {
                self.send(Input::Capture(news));
            }
            self.send(Input::Tick);
            if self.now.is_multiple_of(1_000) {
                self.look();
            }
            if self.now.is_multiple_of(2_000) {
                self.read(Cause::Check);
            }
        }
    }

    fn shown(&self) -> Shown {
        self.recorder.shown()
    }

    fn ask(&mut self) -> CardId {
        self.send(Input::Ask {
            app: Some(AppKey::Bundle(CHROME.to_owned())),
        });
        self.shown().card.unwrap().id
    }

    fn yes(&mut self) -> Option<MeetingId> {
        let card = self.ask();
        self.yes_to(card)
    }

    fn yes_to(&mut self, card: CardId) -> Option<MeetingId> {
        self.look();
        self.send(Input::Yes {
            card,
            start: NewMeeting {
                started_ms: STARTED_MS,
                utc_offset_min: 60,
                started_by: StartedBy::Card,
                language: "es-ES".into(),
                cleanup: MeetingCleanup::Off,
                named: None,
            },
            steps: vec![Step::Read],
        });
        self.shown().meeting.map(|meeting| meeting.id)
    }

    fn keep_going(&mut self) {
        let card = self.shown().card.unwrap().id;
        self.send(Input::KeepGoing(card));
    }

    fn left(&mut self, left: Left) {
        let at = ms(self.now);
        self.send(Input::MacLeft { left, at });
    }

    /// HyperMe is killed and started again.
    fn crash(&mut self) {
        self.capture = FakeCapture::default();
        self.recorder = recorder(
            Hearing::Nothing,
            &self.dir,
            &self.store,
            &self.health,
            &self.often,
            &self.capture,
        );
        close_left_open(&self.dir.join("meetings"), &*self.store).unwrap();
    }

    fn sound(&self, id: &MeetingId, side: Side) -> Vec<i16> {
        let path = sound_path(&self.dir.join("meetings"), id, side);
        wav_file::samples(&std::fs::read(path).unwrap())
    }

    /// The names in the folder of a meeting.
    fn files(&self, id: &MeetingId) -> Vec<String> {
        let folder = std::fs::read_dir(self.dir.join("meetings").join(&id.0)).unwrap();
        let mut names: Vec<String> = folder
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn folders(&self) -> usize {
        std::fs::read_dir(self.dir.join("meetings"))
            .unwrap()
            .count()
    }

    /// When the store says it ended, from its start.
    fn ended(&self, id: &MeetingId) -> Option<i64> {
        let meeting = self.store.meeting(id).unwrap().unwrap();
        meeting.ended_ms.map(|ended| ended - STARTED_MS)
    }

    fn gaps(&self, id: &MeetingId) -> Vec<Gap> {
        self.store.meeting(id).unwrap().unwrap().gaps
    }

    /// Both files hold the sound of these moments, all of it and nothing else, and are closed.
    fn assert_kept(&self, id: &MeetingId, from: u64, to: u64) {
        assert_eq!(self.files(id), ["me.wav", "them.wav"]);
        for side in [Side::Me, Side::Them] {
            assert!(
                self.sound(id, side) == said(side, from, to),
                "{side:?} does not hold {from} to {to}"
            );
            let bytes = std::fs::read(sound_path(&self.dir.join("meetings"), id, side)).unwrap();
            let size = u32::from_le_bytes(bytes[40..44].try_into().unwrap());
            assert_eq!(size as usize, bytes.len() - 44);
        }
    }

    /// Nothing is open, nothing is shown as open, and why.
    /// After another call, "Transcribe?" is up for that one (#1588).
    fn assert_closed(&self, why: Why) {
        let shown = self.shown();
        let card = shown.card.map(|card| card.kind);
        if why == Why::AnotherCall {
            assert_eq!(self.last_ended().why, why);
            assert_eq!(
                (shown.state, card),
                (State::Asked, Some(CardKind::Transcribe))
            );
        } else {
            assert_eq!((shown.state, card), (State::Closed(why), None));
        }
        assert!(!shown.recording && shown.meeting.is_none());
        assert_eq!(Arc::strong_count(&self.often), 2, "the sensor rests");
    }

    fn last_ended(&self) -> &Ended {
        let ended = self.told.iter().rev().find_map(|told| match told {
            Told::Closed(ended) => Some(ended),
            Told::AskDelete(_) => None,
        });
        ended.unwrap()
    }
}

/// What one side said in these moments, in milliseconds.
fn said(side: Side, from: u64, to: u64) -> Vec<i16> {
    (from * 16..to * 16)
        .map(|sample| said_at(side, ms(sample / 16)))
        .collect()
}

/// AC-2, R-2: with no yes no stream is asked for, nothing is left on the disk, and nothing is waited
/// for.
#[test]
fn nothing_without_a_yes() {
    let mut rig = Rig::new("no-yes");
    let card = rig.ask();
    rig.send(Input::No(card));
    let old = rig.ask();
    rig.run(21_000);
    assert_eq!(rig.shown().card, None);
    // Late: the card is gone.
    assert_eq!(rig.yes_to(old), None);
    rig.run(1_000);
    assert_eq!((rig.capture.asked(), rig.folders()), (0, 0));
    assert!(!rig.shown().recording);
    assert_eq!(rig.recorder.next_at(), None);
}

/// R-9: the sound of both sides is on the disk while the meeting goes on, from the yes.
#[test]
fn sound_goes_to_disk_as_it_arrives() {
    let (mut rig, id) = Rig::recording("arrives");
    rig.run(3_000);
    assert!(rig.shown().recording);
    assert_eq!(rig.ended(&id), None);
    for side in [Side::Me, Side::Them] {
        assert!(rig.sound(&id, side) == said(side, 10_000, 13_000));
    }
    rig.send(Input::Stop(id.clone()));
    rig.run(1_000);
    rig.assert_closed(Why::Stopped);
    rig.assert_kept(&id, 10_000, 13_000);
    assert_eq!(rig.ended(&id), Some(3_000));
}

/// AC-6: nobody answers after the hang-up. What was said after it is in no file, not even while
/// the card is up, also when the hang-up was seen late, by the check of every 2 seconds.
#[test]
fn words_after_the_hang_up_are_gone() {
    for noticed in [true, false] {
        let (mut rig, id) = Rig::recording("hang-up");
        rig.run(20_500);
        // The last reading that saw the call was at 30.0 s.
        let end = if noticed {
            rig.calls(&[]);
            30_500
        } else {
            rig.calls.clear();
            rig.run(1_500);
            30_000
        };
        assert_eq!(rig.shown().state, State::Closing);
        for side in [Side::Me, Side::Them] {
            assert!(rig.sound(&id, side) == said(side, 10_000, end - CUT));
        }
        rig.run(30_100);
        rig.assert_closed(Why::Unanswered);
        rig.assert_kept(&id, 10_000, end - CUT);
        assert_eq!(rig.ended(&id), Some(end as i64 - 10_000));
    }
}

/// AC-6, AC-8, R-13: 20 seconds into the hold, every end deletes it, a crash too.
#[test]
fn every_end_deletes_the_hold() {
    for end in ["stop", "now", "sleep", "lock", "quit", "crash"] {
        let (mut rig, id) = Rig::recording("hold");
        rig.run(5_000);
        rig.calls(&[]);
        rig.run(20_000);
        assert_eq!(
            rig.files(&id),
            ["held-me.wav", "held-them.wav", "me.wav", "them.wav"]
        );
        let card = rig.shown().card.unwrap().id;
        match end {
            "stop" => rig.send(Input::Stop(id.clone())),
            "now" => rig.send(Input::StopNow(card)),
            "sleep" => rig.left(Left::Asleep),
            "lock" => rig.left(Left::Locked),
            "quit" => rig.left(Left::Quit),
            _ => rig.crash(),
        }
        assert!(!rig.shown().recording, "{end}");
        rig.assert_kept(&id, 10_000, 15_000 - CUT);
        assert!(rig.ended(&id).is_some(), "{end}");
    }
}

/// AC-7, R-13: "Keep going" joins the held part, and not a sample is missing or twice.
#[test]
fn keep_going_joins_the_hold() {
    let (mut rig, id) = Rig::recording("join");
    rig.run(5_000);
    rig.calls(&[]);
    rig.run(20_000);
    rig.keep_going();
    rig.run(5_000);
    rig.send(Input::Stop(id.clone()));
    rig.assert_kept(&id, 10_000, 40_000);
}

/// AC-7, R-12: another call begins. Its 5 seconds go, and nothing before them.
#[test]
fn another_call_is_cut_out() {
    let (mut rig, id) = Rig::recording("another");
    rig.run(20_000);
    rig.calls(&[CHROME, TEAMS]);
    rig.run(5_000);
    rig.assert_closed(Why::AnotherCall);
    rig.assert_kept(&id, 10_000, 30_000 - CUT);
}

/// R-13: a hold that turns out to begin earlier takes more, a piece that comes late goes to its
/// side of the cut, and joined again all is in its place.
#[test]
fn a_hold_can_begin_earlier() {
    let rig = Rig::new("earlier");
    let id = MeetingId("0123456789".into());
    let mut files = SoundFiles::new(rig.dir.join("meetings")).unwrap();
    files.begin(&id, &[Side::Room]).unwrap();
    let write = |files: &mut SoundFiles, from, to| {
        files
            .write(Side::Room, ms(from), &said(Side::Room, from, to))
            .unwrap();
    };
    write(&mut files, 0, 5_000);
    files.hold(ms(6_000)).unwrap();
    write(&mut files, 5_000, 7_000);
    assert!(rig.sound(&id, Side::Room) == said(Side::Room, 0, 6_000 - CUT));
    files.hold(ms(3_000)).unwrap();
    assert!(rig.sound(&id, Side::Room) == said(Side::Room, 0, 3_000 - CUT));
    write(&mut files, 7_000, 8_000);
    files.join_hold().unwrap();
    files.close(None).unwrap();
    assert!(rig.sound(&id, Side::Room) == said(Side::Room, 0, 8_000));
    assert_eq!(rig.files(&id), ["room.wav"]);
}

/// AC-7: a piece that repeats sound the file already has adds only what is new.
#[test]
fn sound_that_comes_twice_is_kept_once() {
    let rig = Rig::new("twice");
    let id = MeetingId("0123456789".into());
    let mut files = SoundFiles::new(rig.dir.join("meetings")).unwrap();
    files.begin(&id, &[Side::Me]).unwrap();
    for (from, to) in [(0, 3_000), (2_000, 4_000)] {
        let pcm = said(Side::Me, from, to);
        files.write(Side::Me, ms(from), &pcm).unwrap();
    }
    files.close(None).unwrap();
    assert!(rig.sound(&id, Side::Me) == said(Side::Me, 0, 4_000));
}

/// AC-8, R-4: the Mac is left: it closes at once, and nothing starts again by itself. What is told
/// late, from before the next meeting, does not end that one.
#[test]
fn leaving_the_mac_closes() {
    let (mut rig, id) = Rig::recording("left");
    rig.run(4_000);
    rig.left(Left::Asleep);
    rig.assert_closed(Why::MacLeft(Left::Asleep));
    rig.assert_kept(&id, 10_000, 14_000);
    let (asked, slept) = (rig.capture.asked(), ms(rig.now));
    rig.run(60_000);
    assert_eq!(rig.capture.asked(), asked);

    rig.yes().unwrap();
    rig.run(1_000);
    rig.send(Input::MacLeft {
        left: Left::Asleep,
        at: slept,
    });
    rig.send(Input::Stop(id));
    assert_eq!(rig.shown().state, State::Recording);
}

/// AC-5, R-7: a yes opens nothing unless the sign itself was just seen on the screen, and it leaves
/// no file and no row. The red icon alone is not enough to begin.
#[test]
fn no_sign_no_start() {
    let looked = |at, sign| SignSeen {
        at: ms(at),
        sign,
        icon: true,
        dark: false,
    };
    let old = 10_000 - SIGN_FRESH.as_millis() as u64 - 1;
    for seen in [None, Some(looked(10_000, false)), Some(looked(old, true))] {
        let mut rig = Rig::new("no-sign");
        rig.sign = None;
        if let Some(seen) = seen {
            rig.send(Input::Sign(seen));
        }
        assert_eq!(rig.yes(), None, "{seen:?}");
        rig.assert_closed(Why::Fault(Fault::NoSign));
        assert_eq!(rig.last_ended().meeting, None);
        assert_eq!((rig.capture.asked(), rig.folders()), (0, 0));
        assert!(rig.store.all().unwrap().is_empty());
    }
}

/// AC-5, R-7: either the sign or the red icon keeps it going, and so do answers that see neither for
/// less than 5 seconds, as while Mission Control is open. 5 seconds of them without a break close
/// it, with its sound.
#[test]
fn neither_for_five_seconds_ends_it() {
    let (mut rig, id) = Rig::recording("neither");
    let just_under = NEITHER.as_millis() as u64;
    for (seen, length) in [
        ((false, false), just_under),
        ((true, false), 1_000),
        ((false, false), just_under),
        ((false, true), 1_000),
        // The first answer comes after a second, so this is 4 seconds of them.
        ((false, false), just_under),
    ] {
        rig.sign = Some(seen);
        rig.run(length);
        assert_eq!(rig.shown().state, State::Recording, "{seen:?}");
    }
    rig.run(1_000);
    rig.assert_closed(Why::Fault(Fault::NoSign));
    rig.assert_kept(&id, 10_000, 28_000);
}

/// AC-5, R-7: with the screens asleep nothing shows, and the recording goes on. A start is refused
/// all the same, and once they are awake the sign must be there again.
#[test]
fn a_dark_screen_ends_nothing_and_starts_nothing() {
    let (mut rig, _) = Rig::recording("dark");
    (rig.sign, rig.dark) = (Some((false, false)), true);
    rig.run(60_000);
    assert_eq!(rig.shown().state, State::Recording);
    rig.dark = false;
    rig.run(6_000);
    rig.assert_closed(Why::Fault(Fault::NoSign));

    let mut rig = Rig::new("dark-start");
    (rig.sign, rig.dark) = (Some((false, false)), true);
    assert_eq!(rig.yes(), None);
    rig.assert_closed(Why::Fault(Fault::NoSign));
    assert_eq!((rig.capture.asked(), rig.folders()), (0, 0));
}

/// AC-5, R-7: with nobody to answer it goes on for a while, since the sign stays on the screen, and
/// then closes with its sound. A late answer that comes before that counts from when they looked.
#[test]
fn no_answer_ends_it_later() {
    let wait = NO_ANSWER.as_millis() as u64;
    let (mut rig, id) = Rig::recording("no-answer");
    rig.sign = None;
    rig.run(wait - 5_000);
    rig.send(Input::Sign(SignSeen {
        at: ms(12_000),
        sign: true,
        icon: true,
        dark: false,
    }));
    rig.run(7_000);
    assert_eq!(rig.shown().state, State::Recording);
    rig.run(1_000);
    rig.assert_closed(Why::Fault(Fault::NoSign));
    assert_eq!(rig.files(&id), ["me.wav", "them.wav"]);
    assert_eq!(rig.ended(&id), Some(wait as i64 + 3_000));
}

/// R-7, R-16: the recorder was away longer than that, with the answers waiting for it. It goes on.
#[test]
fn a_recorder_that_was_away_reads_its_answers_first() {
    let (mut rig, _) = Rig::recording("away");
    rig.run(1_000);
    rig.blocked(NO_ANSWER.as_millis() as u64 + 2_000);
    rig.send(Input::Tick);
    assert_eq!(rig.shown().state, State::Recording);
    rig.run(3_000);
    assert_eq!(rig.shown().state, State::Recording);
}

/// AC-5, R-7: a recorder that comes back 2 seconds late each time, with nobody to say that the sign
/// shows, still ends the recording.
#[test]
fn a_recorder_that_is_always_late_does_not_go_on_for_ever() {
    let (mut rig, id) = Rig::recording("always-late");
    rig.sign = None;
    let wait = NO_ANSWER.as_millis() as u64;
    for _ in 0..(wait + 10_000) / 2_000 {
        rig.blocked(2_000);
        rig.send(Input::Tick);
    }
    rig.assert_closed(Why::Fault(Fault::NoSign));
    assert!(rig.ended(&id).is_some());
}

/// AC-9, AC-16: killed in the middle, the next launch finds the meeting closed at its last sound,
/// with its reading still to do.
#[test]
fn a_crash_loses_nothing_on_the_disk() {
    let (mut rig, id) = Rig::recording("crash");
    rig.run(7_000);
    assert!(rig.store.left_to_do().unwrap().is_empty());
    rig.crash();
    rig.assert_kept(&id, 10_000, 17_000);
    assert_eq!(rig.ended(&id), Some(7_000));
    assert_eq!(rig.store.left_to_do().unwrap(), [id]);
}

/// AC-9: what the streams of a closed meeting still say is not given to the next one.
#[test]
fn a_closed_meeting_says_nothing_to_the_next() {
    let (mut rig, first) = Rig::recording("late");
    rig.run(1_000);
    let meeting = rig.capture.meeting().unwrap();
    rig.send(Input::Stop(first.clone()));
    let second = rig.yes().unwrap();
    let from = ms(rig.now);
    for what in [
        What::Sound {
            from,
            pcm: vec![9; 1_600],
        },
        What::Lost,
        What::Refused,
    ] {
        rig.send(Input::Capture(News {
            meeting,
            side: Side::Me,
            what,
        }));
    }
    rig.run(1_000);
    assert_eq!(rig.shown().state, State::Recording);
    rig.send(Input::Stop(second.clone()));
    rig.assert_kept(&first, 10_000, 11_000);
    rig.assert_kept(&second, 11_000, 12_000);
}

/// AC-9, R-16: the question about system sound is left open, and macOS answers the start once the
/// meeting has closed. That stream is closed at once, and nothing of the meeting changes.
#[test]
fn a_late_start_is_closed() {
    for end in ["stop", "lock", "hold"] {
        let (mut rig, id) = Rig::recording("late-start");
        rig.run(1_000);
        rig.capture.act(Act::Wait);
        rig.capture.act(Act::Lose(Side::Them));
        rig.run(3_000);
        let why = match end {
            "stop" => {
                rig.send(Input::Stop(id.clone()));
                Why::Stopped
            }
            "lock" => {
                rig.left(Left::Locked);
                Why::MacLeft(Left::Locked)
            }
            _ => {
                rig.calls(&[]);
                rig.run(30_100);
                Why::Unanswered
            }
        };
        rig.assert_closed(why);
        let kept = |rig: &Rig| {
            let sound = [Side::Me, Side::Them].map(|side| rig.sound(&id, side));
            (rig.files(&id), sound, rig.ended(&id), rig.capture.asked())
        };
        let before = kept(&rig);

        rig.capture.act(Act::Answer);
        assert_eq!(rig.capture.answered_late(), 1, "{end}");
        rig.assert_closed(why);
        rig.run(10_000);
        rig.assert_closed(why);
        assert!(kept(&rig) == before, "{end}");
    }
}

/// R-7: a stream that does not close keeps the sign red, nothing of it is kept, and its deadline
/// closes it.
#[test]
fn the_sign_follows_the_streams() {
    let (mut rig, id) = Rig::recording("sign");
    rig.run(2_000);
    rig.capture.act(Act::Cling);
    rig.send(Input::Stop(id.clone()));
    assert_eq!(rig.shown().state, State::Closed(Why::Stopped));
    rig.run(3_000);
    assert!(rig.shown().recording);
    rig.run(4_000);
    rig.assert_closed(Why::Stopped);
    assert_eq!(rig.capture.expired(), 1);
    rig.assert_kept(&id, 10_000, 12_000);
}

/// AC-9, R-16: the loop hangs for 7 seconds. The streams close by themselves after 5, and open
/// again when it is back, with everything in its place.
#[test]
fn a_hung_loop_closes_the_streams() {
    let (mut rig, id) = Rig::recording("hung");
    rig.run(2_000);
    let mut news = rig.blocked(4_900);
    assert!(rig.capture.is_open());
    news.extend(rig.blocked(2_100));
    assert!(!rig.capture.is_open());
    for news in news {
        rig.send(Input::Capture(news));
    }
    rig.run(2_000);
    rig.send(Input::Stop(id.clone()));
    let me = rig.sound(&id, Side::Me);
    assert_eq!(me.len(), 11_000 * 16);
    assert!(me[9_000 * 16..] == said(Side::Me, 19_000, 21_000));
    assert_eq!(rig.gaps(&id).len(), 2);
}

/// AC-36, R-30: a side that sends no frames is shown as lost within 10 seconds and asked for
/// again, and its gap is told, with the rest of the call in its place. One that gives only zeros
/// is not heard yet, and not lost.
#[test]
fn a_lost_side_comes_back() {
    let (mut rig, id) = Rig::recording("lost");
    let them = |rig: &Rig| rig.shown().meeting.unwrap().sides[1].1;
    rig.capture.act(Act::Zeros(Side::Them));
    rig.run(8_000);
    assert_eq!(them(&rig), Hears::NothingYet);
    rig.capture.act(Act::Sounds(Side::Them));
    rig.run(2_000);
    assert_eq!(them(&rig), Hears::Sound);

    rig.capture.act(Act::Wait);
    rig.capture.act(Act::Stuck(Side::Them));
    rig.run(5_000);
    assert_eq!(them(&rig), Hears::Lost);
    assert_eq!(rig.shown().state, State::Recording);
    rig.capture.act(Act::Answer);
    rig.run(1_000);
    assert_eq!(them(&rig), Hears::Sound);
    rig.send(Input::Stop(id.clone()));

    assert_eq!(
        rig.gaps(&id),
        [Gap {
            side: Side::Them,
            from_ms: 10_000,
            to_ms: 15_000,
        }]
    );
    assert!(rig.sound(&id, Side::Me) == said(Side::Me, 10_000, 26_000));
    let mut heard = vec![0; 8_000 * 16];
    heard.extend(said(Side::Them, 18_000, 20_000));
    heard.extend(vec![0; 5_000 * 16]);
    heard.extend(said(Side::Them, 25_000, 26_000));
    assert!(rig.sound(&id, Side::Them) == heard);
}

/// AC-36, 6.5: a microphone that gives only zeros for 10 seconds is told, at any moment of the
/// call; one that comes back from a loss with only zeros is not taken for one that is heard.
#[test]
fn a_microphone_with_only_zeros_is_told() {
    let (mut rig, _) = Rig::recording("zeros");
    let me = |rig: &Rig| rig.shown().meeting.unwrap().sides[0].1;
    rig.run(2_000);
    assert_eq!(me(&rig), Hears::Sound);
    rig.capture.act(Act::Zeros(Side::Me));
    rig.run(9_000);
    assert_eq!(me(&rig), Hears::Sound);
    rig.run(2_000);
    assert_eq!(me(&rig), Hears::OnlyZeros);

    rig.capture.act(Act::Sounds(Side::Me));
    rig.run(1_000);
    assert_eq!(me(&rig), Hears::Sound);
    rig.capture.act(Act::Zeros(Side::Me));
    rig.capture.act(Act::Lose(Side::Me));
    rig.run(1_000);
    assert_eq!(me(&rig), Hears::NothingYet);
    rig.run(10_000);
    assert_eq!(me(&rig), Hears::OnlyZeros);
}

/// AC-14, AC-36, R-23, R-30: a dictation of any length says nothing of the microphone: neither that
/// it gives only zeros, nor that it was heard. Its time does not count for the 10 seconds, and it
/// is silence in the file, with no gap.
#[test]
fn a_long_dictation_says_nothing_of_the_microphone() {
    let mut rig = Rig::new("dictation");
    rig.capture.act(Act::Dictates(Side::Me));
    let id = rig.yes().unwrap();
    let me = |rig: &Rig| rig.shown().meeting.unwrap().sides[0].1;
    rig.run(30_000);
    assert_eq!(me(&rig), Hears::NothingYet);

    rig.capture.act(Act::Sounds(Side::Me));
    rig.run(1_000);
    assert_eq!(me(&rig), Hears::Sound);
    rig.capture.act(Act::Zeros(Side::Me));
    rig.run(8_000);
    rig.capture.act(Act::Dictates(Side::Me));
    rig.run(30_000);
    assert_eq!(me(&rig), Hears::Sound);
    // Zeros again, and still dead: 8 seconds before and 3 after.
    rig.capture.act(Act::Sounds(Side::Me));
    rig.capture.act(Act::Zeros(Side::Me));
    rig.run(3_000);
    assert_eq!(me(&rig), Hears::OnlyZeros);

    rig.send(Input::Stop(id.clone()));
    let mut heard = vec![0; 30_000 * 16];
    heard.extend(said(Side::Me, 40_000, 41_000));
    heard.extend(vec![0; 41_000 * 16]);
    assert!(rig.sound(&id, Side::Me) == heard);
    assert!(rig.gaps(&id).is_empty());
}

/// AC-36, R-30: sound that was missing for a second or more is a gap, though the side came back
/// before it was lost.
#[test]
fn a_hole_is_written_down() {
    let (mut rig, id) = Rig::recording("hole");
    rig.run(2_000);
    rig.capture.act(Act::Stuck(Side::Them));
    let say = |rig: &mut Rig| {
        let news = News {
            meeting: rig.capture.meeting().unwrap(),
            side: Side::Them,
            what: What::Sound {
                from: ms(rig.now - 100),
                pcm: vec![7; 1600],
            },
        };
        rig.send(Input::Capture(news));
    };
    rig.run(1_000);
    say(&mut rig);
    rig.run(2_000);
    say(&mut rig);
    assert_eq!(rig.shown().meeting.unwrap().sides[1].1, Hears::Sound);
    rig.send(Input::Stop(id.clone()));
    let hole = Gap {
        side: Side::Them,
        from_ms: 3_000,
        to_ms: 4_900,
    };
    assert_eq!(rig.gaps(&id), [hole]);
}

/// AC-36, R-30: a gap ends where the meeting does, also when the side came back in the part that was
/// cut, and a side lost at the very end misses nothing.
#[test]
fn a_gap_ends_with_the_meeting() {
    let (mut rig, id) = Rig::recording("gap-cut");
    rig.run(4_000);
    rig.capture.act(Act::Wait);
    rig.capture.act(Act::Stuck(Side::Them));
    rig.run(1_000);
    rig.calls(&[]);
    rig.run(5_000);
    rig.capture.act(Act::Answer);
    rig.run(1_000);
    assert_eq!(rig.shown().meeting.unwrap().sides[1].1, Hears::Sound);
    rig.run(25_000);
    rig.assert_closed(Why::Unanswered);
    assert_eq!(rig.ended(&id), Some(5_000));
    assert_eq!(
        rig.gaps(&id),
        [Gap {
            side: Side::Them,
            from_ms: 4_000,
            to_ms: 5_000,
        }]
    );

    let (mut rig, id) = Rig::recording("gap-none");
    rig.run(2_000);
    rig.send(Input::Capture(News {
        meeting: rig.capture.meeting().unwrap(),
        side: Side::Them,
        what: What::Lost,
    }));
    rig.send(Input::Stop(id.clone()));
    assert_eq!(rig.ended(&id), Some(2_000));
    assert!(rig.gaps(&id).is_empty());
}

/// AC-37, R-53, 6.5: with nobody heard the notice comes at 2 minutes and the end at 5. A side that
/// failed, even if it came back at once, ends that rule: nobody knows what was missed.
#[test]
fn a_side_that_failed_ends_the_start_with_nobody() {
    let (mut rig, _) = Rig::with_nobody("nobody");
    rig.run(119_000);
    assert_eq!(rig.shown().card, None);
    rig.run(2_000);
    assert_eq!(rig.shown().card.unwrap().kind, CardKind::NobodyYet);
    rig.run(180_000);
    rig.assert_closed(Why::NobodyHeard);

    let (mut rig, _) = Rig::with_nobody("nobody-failed");
    rig.run(60_500);
    rig.capture.act(Act::Stuck(Side::Them));
    rig.run(270_000);
    let shown = rig.shown();
    assert_eq!((shown.state, shown.card), (State::Recording, None));
    assert_eq!(shown.meeting.unwrap().sides[1].1, Hears::Sound);
}

/// AC-36, AC-37, 6.5: both sides are lost and one comes back. The other still fails, so the question
/// comes 10 minutes after they failed, and it is asked for again all that time, a few seconds apart.
#[test]
fn one_side_back_is_not_both() {
    let (mut rig, _) = Rig::with_nobody("one-back");
    rig.run(60_500);
    rig.capture.act(Act::Wait);
    rig.capture.act(Act::Stuck(Side::Me));
    rig.capture.act(Act::Stuck(Side::Them));
    rig.run(5_500);
    let sides = |rig: &Rig| rig.shown().meeting.unwrap().sides;
    let lost = Hears::Lost;
    assert_eq!(sides(&rig), [(Side::Me, lost), (Side::Them, lost)]);
    rig.capture.act(Act::Answer);
    rig.capture.act(Act::Stuck(Side::Them));
    rig.capture.act(Act::Wait);
    rig.run(1_000);
    assert_eq!(sides(&rig), [(Side::Me, Hears::Sound), (Side::Them, lost)]);

    let before = rig.capture.asked();
    rig.run(60_000);
    let asked = rig.capture.asked() - before;
    assert!((10..=15).contains(&asked), "asked for {asked} times");

    // They failed about 65 seconds after the yes.
    rig.run(530_000);
    assert_eq!(rig.shown().card, None);
    rig.run(15_000);
    assert_eq!(rig.shown().card.unwrap().kind, CardKind::StillThere);
}

/// AC-36, R-9: nothing starts on a nearly full disk, and one that fills up stops the meeting and
/// keeps what there is.
#[test]
fn a_full_disk() {
    let mut rig = Rig::new("disk");
    rig.health.free.store(TO_START - 1, Ordering::SeqCst);
    assert_eq!(rig.yes(), None);
    rig.assert_closed(Why::Fault(Fault::DiskFull));
    assert_eq!(rig.last_ended().meeting, None);
    assert_eq!((rig.capture.asked(), rig.folders()), (0, 0));

    rig.health.free.store(TO_START, Ordering::SeqCst);
    let id = rig.yes().unwrap();
    rig.run(3_000);
    rig.health.free.store(TO_GO_ON - 1, Ordering::SeqCst);
    rig.run(1_000);
    rig.assert_closed(Why::Fault(Fault::DiskFull));
    // The disk is looked at before the piece of that moment.
    rig.assert_kept(&id, 10_000, 13_900);
}

/// AC-36, R-9: the real disk says what is free. With no answer, nothing would stop a meeting on a
/// full one.
#[cfg(unix)]
#[test]
fn the_real_disk_says_what_is_free() {
    let rig = Rig::new("free");
    let files = SoundFiles::new(rig.dir.join("meetings")).unwrap();
    assert!(files.free().is_some_and(|free| free > 1_000_000));
}

/// 6.5: with the microphone refused it does not start, and leaves nothing.
#[test]
fn a_refused_microphone_leaves_nothing() {
    let mut rig = Rig::new("refused");
    rig.capture.act(Act::Wait);
    rig.yes().unwrap();
    rig.capture.act(Act::Refuse);
    rig.run(100);
    rig.assert_closed(Why::Fault(Fault::StreamsRefused));
    assert_eq!(rig.last_ended().meeting, None);
    assert_eq!(rig.folders(), 0);
}

/// 6.5: a No to macOS's question about the microphone comes while the meeting is open. With only
/// zeros until then it leaves nothing either; what the others had said is kept.
#[test]
fn a_no_to_the_microphone_keeps_only_what_was_heard() {
    for (name, they_speak) in [("live-no", false), ("live-no-heard", true)] {
        let (mut rig, id) = Rig::recording(name);
        rig.capture.act(Act::Zeros(Side::Me));
        if !they_speak {
            rig.capture.act(Act::Zeros(Side::Them));
        }
        rig.run(3_000);
        rig.capture.act(Act::Refuse);
        rig.run(100);
        rig.assert_closed(Why::Fault(Fault::StreamsRefused));
        assert_eq!(rig.last_ended().meeting, they_speak.then_some(id), "{name}");
        assert_eq!(rig.folders(), usize::from(they_speak));
    }
}

/// AC-36, 6.5: system sound that is refused gives zeros, which is all that is known: the side is
/// not heard yet. While macOS's question waits nothing comes, and it is lost until the answer.
#[test]
fn refused_system_sound_is_not_heard_yet() {
    let them = |rig: &Rig| rig.shown().meeting.unwrap().sides[1].1;
    let mut rig = Rig::new("system-no");
    rig.capture.act(Act::Zeros(Side::Them));
    rig.capture.act(Act::Wait);
    rig.yes().unwrap();
    assert_eq!(them(&rig), Hears::NothingYet);
    rig.run(6_000);
    assert_eq!(them(&rig), Hears::Lost);
    rig.capture.act(Act::Answer);
    rig.run(8_000);
    assert_eq!(them(&rig), Hears::NothingYet);
    assert_eq!(rig.shown().state, State::Recording);
}

/// R-21: Stop and delete closes first and then asks, also when it had just closed by itself, and
/// then a meeting that has begun since goes on.
#[test]
fn stop_and_delete_asks_once_closed() {
    let (mut rig, id) = Rig::recording("delete");
    rig.run(1_000);
    rig.send(Input::StopAndDelete(id.clone()));
    rig.assert_closed(Why::Stopped);
    assert!(matches!(
        rig.told.as_slice(),
        [Told::Closed(_), Told::AskDelete(asked)] if *asked == id
    ));
    rig.told.clear();
    rig.send(Input::StopAndDelete(id.clone()));
    assert_eq!(rig.told, [Told::AskDelete(id.clone())]);

    let next = rig.yes().unwrap();
    rig.run(1_000);
    rig.told.clear();
    rig.send(Input::StopAndDelete(id.clone()));
    assert_eq!(rig.told, [Told::AskDelete(id)]);
    assert_eq!(rig.shown().state, State::Recording);
    assert_eq!(rig.shown().meeting.unwrap().id, next);
}

/// AC-8: the lock comes after the ↵, and a slow loop handles both later: it is this meeting's.
#[test]
fn a_lock_right_after_the_yes_counts() {
    let mut rig = Rig::new("lock-after-yes");
    let card = rig.ask();
    rig.blocked(2_000);
    let id = rig.yes_to(card).unwrap();
    rig.send(Input::MacLeft {
        left: Left::Locked,
        at: ms(11_000),
    });
    rig.assert_closed(Why::MacLeft(Left::Locked));
    rig.assert_kept(&id, 10_000, 10_000);
}

/// AC-8, R-12: told late, the Mac was left when it was left. What came after is cut, and the hours
/// asleep are not part of the meeting.
#[test]
fn the_mac_was_left_earlier() {
    let (mut rig, id) = Rig::recording("left-sound");
    rig.run(5_000);
    let left = Input::MacLeft {
        left: Left::Asleep,
        at: ms(14_000),
    };
    rig.send(left);
    rig.assert_closed(Why::MacLeft(Left::Asleep));
    rig.assert_kept(&id, 10_000, 14_000 - CUT);
    assert_eq!(rig.ended(&id), Some(4_000));

    let (mut rig, id) = Rig::recording("left-asleep");
    rig.run(4_000);
    rig.now += 8 * 3_600_000;
    rig.send(Input::MacLeft {
        left: Left::Asleep,
        at: ms(14_000),
    });
    rig.assert_closed(Why::MacLeft(Left::Asleep));
    rig.assert_kept(&id, 10_000, 14_000);
    assert_eq!(rig.ended(&id), Some(4_000));
}

/// AC-36: a stream opened again that needs 2 seconds to speak is given them.
#[test]
fn a_slow_side_is_asked_for_once() {
    let (mut rig, _) = Rig::recording("slow");
    rig.run(2_000);
    rig.capture.act(Act::Slow);
    rig.capture.act(Act::Lose(Side::Them));
    rig.run(1_000);
    assert_eq!(rig.shown().meeting.unwrap().sides[1].1, Hears::Lost);
    rig.run(3_000);
    assert_eq!(rig.shown().meeting.unwrap().sides[1].1, Hears::Sound);
    assert_eq!(rig.capture.asked(), 3);
}

/// AC-6, R-13: the files could not be cut. The meeting has no end, so nobody reads it, until the
/// next launch cuts it where the rules said.
#[test]
fn a_cut_that_fails_is_made_at_the_next_launch() {
    let (mut rig, id) = Rig::recording("no-cut");
    rig.run(20_000);
    rig.health.cannot_close.store(true, Ordering::SeqCst);
    rig.calls(&[CHROME, TEAMS]);
    rig.run(5_000);
    rig.assert_closed(Why::AnotherCall);
    assert_eq!(rig.ended(&id), None);
    assert!(rig.store.left_to_do().unwrap().is_empty());

    rig.crash();
    rig.assert_kept(&id, 10_000, 30_000 - CUT);
    assert_eq!(rig.ended(&id), Some(20_000));
    assert_eq!(rig.store.left_to_do().unwrap(), [id]);
}

/// AC-6, R-13: closing failed for real, as a held file was not where it should be. Where to cut stays
/// written down, and the next launch ends the meeting there.
#[test]
fn a_close_that_fails_keeps_where_to_cut() {
    let (mut rig, id) = Rig::recording("close-fails");
    rig.run(5_000);
    rig.calls(&[]);
    rig.run(1_000);
    std::fs::remove_file(rig.dir.join("meetings").join(&id.0).join("held-me.wav")).unwrap();
    rig.run(30_000);
    rig.assert_closed(Why::Unanswered);
    assert_eq!(rig.ended(&id), None);

    rig.crash();
    rig.assert_kept(&id, 10_000, 15_000 - CUT);
    assert_eq!(rig.ended(&id), Some(5_000));
}

/// 6.5: sound that cannot be written, or a hold that cannot be joined, stops the meeting, which
/// keeps what it has.
#[test]
fn files_that_fail_stop_the_meeting() {
    let (mut rig, id) = Rig::recording("no-write");
    rig.run(3_000);
    rig.health.cannot_write.store(true, Ordering::SeqCst);
    rig.run(1_000);
    rig.assert_closed(Why::Fault(Fault::NotWritten));
    rig.assert_kept(&id, 10_000, 13_000);

    let (mut rig, id) = Rig::recording("no-join");
    rig.run(5_000);
    rig.calls(&[]);
    rig.run(20_000);
    rig.health.cannot_write.store(true, Ordering::SeqCst);
    rig.keep_going();
    rig.assert_closed(Why::Fault(Fault::NotWritten));
    rig.assert_kept(&id, 10_000, 15_000 - CUT);
}

/// R-16: a meeting does not keep the stream of the one before it alive.
#[test]
fn each_meeting_has_its_own_deadline() {
    let (mut rig, first) = Rig::recording("deadlines");
    rig.run(1_000);
    let old = rig.capture.meeting().unwrap();
    rig.capture.act(Act::Cling);
    rig.send(Input::Stop(first.clone()));
    let second = rig.yes().unwrap();
    assert!(rig.capture.is_open_for(old));
    rig.run(7_000);
    assert!(!rig.capture.is_open_for(old));
    assert!(rig.capture.is_open_for(rig.capture.meeting().unwrap()));
    rig.assert_kept(&first, 10_000, 11_000);
    assert!(rig.sound(&second, Side::Me) == said(Side::Me, 11_000, 18_000));
}

/// R-13: a held file that could not be deleted goes when the next meeting begins.
#[test]
fn a_held_file_left_goes_at_the_next_start() {
    let (mut rig, id) = Rig::recording("held-left");
    rig.run(1_000);
    rig.calls(&[]);
    rig.run(1_000);
    rig.health.cannot_close.store(true, Ordering::SeqCst);
    rig.send(Input::Stop(id.clone()));
    assert!(rig.files(&id).contains(&"held-me.wav".to_owned()));
    rig.yes().unwrap();
    assert!(!rig.files(&id).iter().any(|name| name.starts_with(HELD)));
}

/// AC-9: killed between the row and its folder, the meeting is closed all the same.
#[test]
fn a_row_with_no_folder_is_closed() {
    let (mut rig, id) = Rig::recording("no-folder");
    std::fs::remove_dir_all(rig.dir.join("meetings").join(&id.0)).unwrap();
    rig.crash();
    assert_eq!(rig.ended(&id), Some(0));
    assert!(rig.store.left_open().unwrap().is_empty());
}

/// AC-9: the first launch of all, with no folder yet, has nothing to close and no error.
#[test]
fn a_launch_with_no_folder_is_no_error() {
    let rig = Rig::new("first-launch");
    let root = rig.dir.join("none");
    assert_eq!(close_left_open(&root, &*rig.store), Ok(()));
}

/// AC-6, AC-9: a file that is there and cannot be read is not a file that is missing. The meeting
/// gets no end, and is closed whole at a launch that can read it. A folder in its place fails so.
#[test]
fn a_file_that_cannot_be_read_waits_for_the_next_launch() {
    for name in [CUT_FROM, "them.wav"] {
        let (mut rig, id) = Rig::recording("unreadable");
        rig.run(3_000);
        let root = rig.dir.join("meetings");
        let (file, aside) = (root.join(&id.0).join(name), rig.dir.join("aside"));
        let there = file.exists();
        if there {
            std::fs::rename(&file, &aside).unwrap();
        }
        std::fs::create_dir(&file).unwrap();
        assert!(close_left_open(&root, &*rig.store).is_err(), "{name}");
        assert_eq!(rig.ended(&id), None, "{name}");

        std::fs::remove_dir(&file).unwrap();
        if there {
            std::fs::rename(&aside, &file).unwrap();
        }
        rig.crash();
        rig.assert_kept(&id, 10_000, 13_000);
        assert_eq!(rig.ended(&id), Some(3_000), "{name}");
    }
}

/// AC-6, AC-9: held sound that cannot be deleted is told, and the meeting is closed all the same.
#[test]
fn a_held_file_that_stays_is_told() {
    let (mut rig, id) = Rig::recording("held-stays");
    rig.run(2_000);
    let root = rig.dir.join("meetings");
    std::fs::create_dir(root.join(&id.0).join("held-me.wav")).unwrap();
    assert!(close_left_open(&root, &*rig.store).is_err());
    assert_eq!(rig.ended(&id), Some(2_000));
}

/// AC-9, AC-36: killed while a side was lost, the meeting says from when.
#[test]
fn a_crash_tells_the_side_that_was_lost() {
    let (mut rig, id) = Rig::recording("crash-lost");
    rig.run(2_000);
    rig.capture.act(Act::Wait);
    rig.capture.act(Act::Stuck(Side::Them));
    rig.run(6_000);
    rig.crash();
    assert_eq!(
        rig.gaps(&id),
        [Gap {
            side: Side::Them,
            from_ms: 2_000,
            to_ms: 8_000,
        }]
    );
}

/// Says the first sample of each second that is not silence, so its words show which sound it got.
struct Reader;

impl MeetingReader for Reader {
    fn provider(&self) -> &str {
        "test"
    }

    fn model(&self) -> &str {
        "script"
    }

    async fn ready(&self, _: &str) -> Result<bool, Error> {
        Ok(true)
    }

    async fn read(
        &self,
        _: &str,
        mut sound: Pieces,
        on_heard: &mut (dyn FnMut(Heard) + Send),
    ) -> Result<(), Error> {
        let mut start_ms = 0;
        while let Some(piece) = sound.recv().await {
            let piece = piece?;
            let end_ms = start_ms + piece.len() as i64 / 16;
            if piece[0] != 0 {
                on_heard(Heard {
                    start_ms,
                    end_ms,
                    words: piece[0].to_string(),
                    settled: true,
                });
            }
            start_ms = end_ms;
        }
        Ok(())
    }
}

/// Nobody makes notes here.
enum NoModel {}

impl LanguageModel for NoModel {
    fn provider(&self) -> &str {
        match *self {}
    }

    fn model(&self) -> &str {
        match *self {}
    }

    async fn stream(
        &self,
        _: &Request<'_>,
        _: &mut (dyn FnMut(Event) + Send),
    ) -> Result<(), Error> {
        match *self {}
    }

    fn forces_call(&self, _: &Request<'_>) -> bool {
        match *self {}
    }

    async fn warm(&self) -> Result<(), Error> {
        match *self {}
    }

    async fn check(&self) -> Result<(), Error> {
        match *self {}
    }
}

/// The folder given to the store.
struct Host(PathBuf);

impl StepsHost for Host {
    type Model = NoModel;

    fn config(&self) -> Result<Arc<Config>, Error> {
        Ok(Arc::new(Config::default()))
    }

    fn model(&self, _: &ResolvedTask) -> Result<NoModel, Error> {
        Err(failed("no notes here"))
    }

    fn me(&self) -> String {
        "Alex".into()
    }

    fn sound(&self, id: &MeetingId, side: Side) -> Result<Option<Pieces>, Error> {
        crate::meeting_reader::sound(&sound_path(&self.0, id, side))
    }

    fn changed(&self, _: &MeetingId) {}
}

/// AC-9, AC-16: at launch the meeting left open is closed before anybody gets the files to record
/// with; then it is read; and the sound goes last.
#[tokio::test]
async fn the_order_at_launch() {
    let (mut rig, id) = Rig::recording("launch");
    rig.run(3_000);
    // The last run is over, and wrote no end.
    drop(taken(&mut rig));
    let root = rig.dir.join("meetings");
    let steps = Steps::new(rig.store.clone(), Arc::new(Reader), Host(root.clone()));
    let read = || rig.store.steps(&id).unwrap()[0].state;
    let done = std::cell::RefCell::new(vec![]);
    launch(
        &root,
        &*rig.store,
        &steps,
        |_files| {
            assert_eq!(rig.ended(&id), Some(3_000));
            assert_eq!(read(), StepState::Waiting);
            done.borrow_mut().push("record");
        },
        || {
            assert_eq!(read(), StepState::Done);
            done.borrow_mut().push("delete");
        },
    )
    .await;
    assert_eq!(*done.borrow(), ["record", "delete"]);
}

/// AC-17, AC-38 (R-21): Delete was pressed and not done, on a meeting whose recorder hangs or on a
/// closed one, and HyperMe crashes. Until then nothing hides it or takes its sound; the next launch
/// deletes both before anything is closed or read.
#[tokio::test]
async fn a_delete_written_down_is_done_at_launch() {
    for closed in [false, true] {
        let (mut rig, id) = Rig::recording(if closed { "gone-closed" } else { "gone-open" });
        rig.run(3_000);
        let root = rig.dir.join("meetings");
        rig.store.to_delete(&id, STARTED_MS + 3_000).unwrap();
        if closed {
            rig.store.end(&id, STARTED_MS + 3_000, &[]).unwrap();
        }
        if !closed {
            let late = STARTED_MS + 100 * 86_400_000;
            let swept = delete_old_sound(&*rig.store, KeepSound::ThirtyDays, late).unwrap();
            assert!(swept.is_empty(), "it is recorded");
        }
        assert_eq!(rig.store.all().unwrap(), std::slice::from_ref(&id));
        assert!(root.join(&id.0).exists());
        drop(taken(&mut rig));

        let tasks = SqliteTaskStore::open(&rig.dir.join("hyperme.sqlite3")).unwrap();
        let store = Arc::new(SqliteMeetingStore::open(Arc::new(tasks), root.clone()).unwrap());
        let gone = || !root.join(&id.0).exists() && store.all().unwrap().is_empty();
        assert!(gone() && store.left_open().unwrap().is_empty());
        assert!(store.left_to_do().unwrap().is_empty());
        let steps = Steps::new(store.clone(), Arc::new(Reader), Host(root.clone()));
        launch(&root, &*store, &steps, |_files| assert!(gone()), || {}).await;
        assert!(gone() && store.steps(&id).unwrap().is_empty());
    }
}

/// AC-17, AC-38 (R-21): Delete, then Keep, then a crash. The next launch still has the meeting, and
/// reads it. Once its deletion has begun, Keep says that it cannot.
#[tokio::test]
async fn a_kept_meeting_is_read_at_launch() {
    let (mut rig, id) = Rig::recording("kept");
    rig.run(3_000);
    rig.store.to_delete(&id, STARTED_MS + 3_000).unwrap();
    rig.store.keep(&id).unwrap();
    drop(taken(&mut rig));

    let root = rig.dir.join("meetings");
    let tasks = SqliteTaskStore::open(&rig.dir.join("hyperme.sqlite3")).unwrap();
    let store = Arc::new(SqliteMeetingStore::open(Arc::new(tasks), root.clone()).unwrap());
    let steps = Steps::new(store.clone(), Arc::new(Reader), Host(root.clone()));
    launch(&root, &*store, &steps, |_files| {}, || {}).await;
    assert!(store.meeting(&id).unwrap().is_some() && root.join(&id.0).exists());
    assert_eq!(store.steps(&id).unwrap()[0].state, StepState::Done);

    store.delete(&id, STARTED_MS + 4_000).unwrap();
    assert!(store.keep(&id).is_err());
}

/// Takes the recorder out of the rig, for the loop to own.
fn taken(rig: &mut Rig) -> Recorder<FakeCapture, Disk> {
    let other = recorder(
        Hearing::Nothing,
        &rig.dir,
        &rig.store,
        &rig.health,
        &rig.often,
        &rig.capture,
    );
    std::mem::replace(&mut rig.recorder, other)
}

/// AC-8: the Mac sleeps with "Call ended" on the screen. The notice is handed over before the tick
/// that waited with it and finds three hours gone, so the meeting ends because the Mac was left,
/// and not because nobody answered.
#[test]
fn a_mac_that_was_left_goes_before_a_tick() {
    let (mut rig, id) = Rig::recording("loop-left");
    rig.run(3_000);
    rig.calls(&[]);
    rig.run(1_000);
    let (inbox, waiting) = inbox();
    inbox.give(Input::Tick).unwrap();
    let left = Left::Asleep;
    let at = ms(rig.now);
    inbox.give(Input::MacLeft { left, at }).unwrap();
    drop(inbox);
    let mut all = vec![];
    let recorder = taken(&mut rig);
    waiting.run(
        recorder,
        Dictating::default(),
        || ms(3 * 60 * 60 * 1_000),
        |_, told| all.extend(told),
    );
    let ended = Ended {
        meeting: Some(id.clone()),
        why: Why::MacLeft(left),
    };
    assert_eq!(all, [Told::Closed(ended)]);
    assert!(rig.ended(&id).is_some());
}

/// AC-2: with nothing in the inbox the loop calls the recorder when it asked to be: the question
/// goes by itself, and nothing was recorded.
#[test]
fn the_loop_keeps_the_time() {
    let mut rig = Rig::new("loop-time");
    rig.ask();
    // The question has been there for longer than its 20 seconds.
    let now = ms(rig.now + 25_000);
    let (inbox, waiting) = inbox();
    let mut open = Some(inbox);
    let recorder = taken(&mut rig);
    waiting.run(
        recorder,
        Dictating::default(),
        || now,
        |shown, _| {
            if shown.is_some_and(|shown| shown.card.is_none()) {
                open = None;
            }
        },
    );
    assert!(open.is_none());
    assert_eq!(rig.folders(), 0);
}

/// AC-38: Stop comes back once the streams are closed and the end is written down.
#[test]
fn stop_waits_for_the_end() {
    let (mut rig, id) = Rig::recording("loop-stop");
    rig.run(3_000);
    let (inbox, waiting) = inbox();
    let now = ms(rig.now);
    let recorder = taken(&mut rig);
    waiting
        .start(recorder, Dictating::default(), move || now, |_, _| {})
        .unwrap();
    inbox.give(Input::Tick).unwrap();
    inbox.give_and_wait(Input::Stop(id.clone())).unwrap();
    assert_eq!(rig.ended(&id), Some(3_000));
    assert!(!inbox.shown().unwrap().recording);
}

/// R-1: when the recorder's thread dies while it records, nothing goes on saying that it does.
#[test]
fn a_recorder_that_dies_shows_nothing() {
    let (mut rig, _) = Rig::recording("loop-dies");
    let (inbox, waiting) = inbox();
    inbox.give(Input::Tick).unwrap();
    let now = ms(rig.now);
    let recorder = taken(&mut rig);
    let thread = std::thread::spawn(move || {
        let dies = |shown: Option<&Shown>, _| {
            assert!(
                !shown.is_some_and(|shown| shown.recording),
                "the test says so"
            );
        };
        waiting.run(recorder, Dictating::default(), || now, dies);
    });
    assert!(thread.join().is_err(), "it was recording, and died");
    assert_eq!(inbox.shown(), None);
}

/// AC-14, R-22: the loop itself says to the dictation that a meeting is recorded, and that it is
/// over: at Stop, and when the recorder is gone in the middle of it.
#[test]
fn a_dictation_knows_of_the_meeting() {
    for (name, stops, said) in [
        ("loop-heard-stop", true, vec![true, false, false]),
        ("loop-heard-gone", false, vec![true, false]),
    ] {
        let (mut rig, id) = Rig::recording(name);
        let (inbox, waiting) = inbox();
        inbox.give(Input::Tick).unwrap();
        if stops {
            inbox.give(Input::Stop(id)).unwrap();
        }
        drop(inbox);
        let now = ms(rig.now);
        let recorder = taken(&mut rig);
        let dictating = Dictating::default();
        let mut recorded = vec![];
        waiting.run(
            recorder,
            dictating.clone(),
            || now,
            |_, _| recorded.push(dictating.is_recorded()),
        );
        assert_eq!(recorded, said, "{name}");
    }
}

/// Something to hold, which counts how often it was taken.
fn awake() -> (Awake<Arc<()>>, Arc<()>, Arc<AtomicU64>) {
    let (one, taken) = (Arc::new(()), Arc::new(AtomicU64::new(0)));
    let (given, count) = (one.clone(), taken.clone());
    let awake = Awake::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
        Some(given.clone())
    });
    (awake, one, taken)
}

/// AC-8 (R-17): the Mac is kept awake from the opening of the streams, once, and let go at the end,
/// after a fault and when the recorder's thread ends. A start that is refused keeps nothing.
#[test]
fn the_mac_is_kept_awake_while_it_records() {
    let refused = |rig: &Rig| {
        Input::Capture(News {
            meeting: rig.capture.meeting().unwrap(),
            side: Side::Me,
            what: What::Refused,
        })
    };
    for (name, kept) in [
        ("awake-stop", vec![true, false, false]),
        ("awake-fault", vec![true, false, false]),
        ("awake-gone", vec![true, false]),
        ("awake-refused", vec![false, false]),
    ] {
        let (inbox, waiting) = inbox();
        let mut rig = Rig::new(name);
        if name == "awake-refused" {
            let card = TranscribeCard::new(StartedBy::Card, None, Lang::En, &Config::default());
            // Nobody has seen the sign.
            let yes = Input::yes(rig.ask(), &card, STARTED_MS, 60);
            inbox.give(yes).unwrap();
        } else {
            let id = rig.yes().unwrap();
            inbox.give(Input::Tick).unwrap();
            match name {
                "awake-stop" => inbox.give(Input::Stop(id)).unwrap(),
                "awake-fault" => inbox.give(refused(&rig)).unwrap(),
                _ => {}
            }
        }
        drop(inbox);
        let now = ms(rig.now);
        let recorder = taken(&mut rig);
        let (mut awake, one, times) = awake();
        let mut held = vec![];
        waiting.run(
            recorder,
            Dictating::default(),
            || now,
            |shown, _| {
                awake.seen(shown);
                // The test's, the one to give, and the one that is held.
                held.push(Arc::strong_count(&one) == 3);
            },
        );
        assert_eq!(held, kept, "{name}");
        let once = u64::from(kept[0]);
        assert_eq!(times.load(Ordering::SeqCst), once, "{name}");
    }
}

/// AC-8 (R-17): the recorder's thread panics while it records, and the Mac may sleep again.
#[test]
fn a_recorder_that_dies_lets_the_mac_sleep() {
    let (mut rig, _) = Rig::recording("awake-dies");
    let (inbox, waiting) = inbox();
    inbox.give(Input::Tick).unwrap();
    let now = ms(rig.now);
    let recorder = taken(&mut rig);
    let (mut awake, one, times) = awake();
    let thread = std::thread::spawn(move || {
        let dies = |shown: Option<&Shown>, _| {
            awake.seen(shown);
            assert!(shown.is_none(), "the test says so");
        };
        waiting.run(recorder, Dictating::default(), || now, dies);
    });
    assert!(thread.join().is_err());
    assert_eq!(times.load(Ordering::SeqCst), 1);
    assert_eq!(Arc::strong_count(&one), 1);
}

/// Streams that note when they are dropped, and whether something was still to be seen then.
struct Noted {
    streams: FakeCapture,
    inbox: Inbox,
    notes: Arc<Mutex<Vec<(&'static str, bool)>>>,
    /// Letting go of the streams panics.
    dies: bool,
}

impl MeetingCapture for Noted {
    fn open(&mut self, session: &Session, side: Side) {
        self.streams.open(session, side);
    }
    fn close(&mut self, session: Session) {
        self.streams.close(session);
    }
    fn keep_open(&mut self, session: &Session) {
        self.streams.keep_open(session);
    }
    fn is_open(&self) -> bool {
        self.streams.is_open()
    }
}

impl Drop for Noted {
    fn drop(&mut self) {
        let seen = self.inbox.shown().is_some();
        self.notes.lock().unwrap().push(("streams gone", seen));
        assert!(!self.dies, "the test says so");
    }
}

/// R-7: a recorder that dies lets go of its streams first; only then is nothing to be seen, and
/// then an open page is told, also when letting go of them panics.
#[test]
fn the_sign_outlives_the_streams() {
    for (name, dies) in [("loop-order", false), ("loop-drop", true)] {
        let rig = Rig::new(name);
        let (inbox, waiting) = inbox();
        inbox.give(Input::Tick).unwrap();
        let notes = Arc::new(Mutex::new(vec![]));
        let streams = Noted {
            streams: rig.capture.clone(),
            inbox: inbox.clone(),
            notes: notes.clone(),
            dies,
        };
        let files = SoundFiles::new(rig.dir.join("meetings")).unwrap();
        let sense = Arc::new(Sense(rig.often.clone()));
        let recorder = Recorder::new(Hearing::Nothing, streams, files, rig.store.clone(), sense);
        let (now, told) = (ms(rig.now), notes.clone());
        let thread = std::thread::spawn(move || {
            waiting.run(
                recorder,
                Dictating::default(),
                || now,
                |shown, _| {
                    assert!(shown.is_none(), "the test says so");
                    let seen = inbox.shown().is_some();
                    told.lock().unwrap().push(("told", seen));
                },
            );
        });
        assert!(thread.join().is_err());
        assert_eq!(
            *notes.lock().unwrap(),
            [("streams gone", true), ("told", false)]
        );
    }
}

/// R-7: where nothing can record, a yes is refused, no row is written, and there is nothing for a
/// sign to show.
#[test]
fn a_yes_with_no_recorder_is_refused() {
    let mut rig = Rig::new("loop-none");
    let id = rig.ask();
    let config = Config::default();
    let card = TranscribeCard::new(StartedBy::Card, None, Lang::En, &config);
    let (inbox, waiting) = inbox();
    drop(waiting);
    let refused = inbox.give(Input::yes(id, &card, STARTED_MS, 60));
    assert_eq!(refused.unwrap_err().message, "Recording is not ready yet.");
    assert_eq!(inbox.shown(), None);
    assert!(rig.store.all().unwrap().is_empty());
}

/// AC-38 (R-55): `[meetings] make_notes` decides, through the card, whether the notes are made by
/// themselves after the call.
#[test]
fn the_notes_setting_reaches_the_yes() {
    let mut rig = Rig::new("make-notes");
    let id = rig.ask();
    for (make_notes, runs) in [
        (true, vec![Step::Read, Step::Notes]),
        (false, vec![Step::Read]),
    ] {
        let mut config = Config::default();
        config.meetings.cleanup = MeetingCleanup::Cloud;
        config.meetings.make_notes = make_notes;
        let card = TranscribeCard::new(StartedBy::Card, None, Lang::En, &config);
        let Input::Yes { steps, .. } = Input::yes(id, &card, STARTED_MS, 60) else {
            panic!("not a yes");
        };
        assert_eq!(steps, runs);
    }
}

/// AC-16, AC-17, AC-36: a call from the streams to the end of its sound. What was recorded is what
/// is read, each side at its own time; after 30 days the sound is gone, and the text and the gap
/// stay.
#[tokio::test]
async fn a_call_is_recorded_read_and_its_sound_deleted() {
    const DAYS_30: i64 = 30 * 24 * 60 * 60 * 1000;
    let (mut rig, id) = Rig::recording("whole-way");
    rig.run(3_000);
    rig.capture.act(Act::Wait);
    rig.capture.act(Act::Stuck(Side::Them));
    rig.run(5_000);
    rig.capture.act(Act::Answer);
    rig.run(2_000);
    rig.send(Input::Stop(id.clone()));

    let root = rig.dir.join("meetings");
    let steps = Steps::new(rig.store.clone(), Arc::new(Reader), Host(root.clone()));
    steps.after(&id).await.unwrap();
    assert_eq!(rig.store.steps(&id).unwrap()[0].state, StepState::Done);
    let turns = rig.store.turns(&id).unwrap();
    let heard = |side: Side| -> Vec<(i64, &str)> {
        let own = turns.iter().filter(|turn| turn.side == side);
        own.map(|turn| (turn.start_ms / 1_000, turn.raw.as_str()))
            .collect()
    };
    // The meeting began at 10 seconds, and a sample says its tenth of a second (`said_at`).
    let me = heard(Side::Me);
    assert_eq!((me.len(), me[0], me[9]), (10, (0, "101"), (9, "191")));
    assert_eq!(
        heard(Side::Them),
        [
            (0, "-101"),
            (1, "-111"),
            (2, "-121"),
            (8, "-181"),
            (9, "-191")
        ]
    );
    let read = rig.store.meeting(&id).unwrap().unwrap();
    let words = [Side::Me, Side::Them].map(|side| ReadSide {
        side,
        had: Had::Words,
    });
    assert_eq!(read.sides, words);
    let lost = Gap {
        side: Side::Them,
        from_ms: 3_000,
        to_ms: 8_000,
    };
    assert_eq!(read.gaps, [lost]);

    let due = STARTED_MS + 10_000 + DAYS_30;
    let sweep = |now_ms| delete_old_sound(&*rig.store, KeepSound::ThirtyDays, now_ms).unwrap();
    assert!(sweep(due - 1).is_empty());
    assert!(sound_path(&root, &id, Side::Them).exists());
    assert_eq!(sweep(due), std::slice::from_ref(&id));
    assert!(!root.join(&id.0).exists());
    let mut after = rig.store.meeting(&id).unwrap().unwrap();
    assert_eq!(after.sound, Sound::Gone);
    after.sound = Sound::Kept;
    assert_eq!(after, read);
    assert_eq!(rig.store.turns(&id).unwrap(), turns);
}

/// Section 9 (row 1b-3): the made-up streams give their script and nothing else, a phrase for its
/// second and quiet around it, and the made-up recognizer reads its words back from the file. A
/// phrase said after the hang-up is in neither.
#[tokio::test]
async fn the_fakes_follow_their_script() {
    let (mut rig, id) = Rig::recording("fakes");
    let reader = FakeReader::default();
    for side in [Side::Me, Side::Them] {
        rig.capture.act(Act::Quiet(side));
    }
    rig.run(1_000);
    let hello = reader.learn("Hello, can you hear me?").unwrap();
    rig.capture.act(Act::Says(Side::Me, hello));
    rig.run(2_000);
    rig.calls(&[]);
    let late = reader.learn("Are they gone?").unwrap();
    rig.capture.act(Act::Says(Side::Them, late));
    rig.run(30_100);
    rig.assert_closed(Why::Unanswered);
    rig.run(6_000);
    assert_eq!(rig.capture.expired(), 0);

    let kept = (3_000 - CUT as usize) * 16;
    let mut me = vec![1; kept];
    me[16_000..32_000].fill(hello);
    assert!(rig.sound(&id, Side::Me) == me);
    assert!(rig.sound(&id, Side::Them) == vec![1; kept]);

    let host = Host(rig.dir.join("meetings"));
    let steps = Steps::new(rig.store.clone(), Arc::new(reader.clone()), host);
    steps.after(&id).await.unwrap();
    let turns = rig.store.turns(&id).unwrap();
    let words: Vec<&str> = turns.iter().map(|turn| turn.raw.as_str()).collect();
    assert_eq!(words, ["Hello, can you hear me?"]);
    assert_eq!((turns[0].side, turns[0].start_ms), (Side::Me, 1_000));
    assert_eq!(reader.readings(), 2);
}

/// Issue 1429: the made-up streams were 500 ms behind the clock at the hang-up. What is said after it
/// is stamped after it, so none of it is kept; at the streams' own time it would be.
#[test]
fn a_phrase_after_the_hang_up_is_after_it_with_the_streams_behind() {
    let (mut rig, id) = Rig::recording("streams-behind");
    for side in [Side::Me, Side::Them] {
        rig.capture.act(Act::Quiet(side));
    }
    rig.run(2_000);
    let behind = ms(rig.now);
    rig.now += 500;
    rig.calls(&[]);
    rig.capture.says_at(Side::Them, 1_000, ms(rig.now));
    let mut at = behind;
    while at < ms(rig.now) {
        at += ms(STEP);
        for news in rig.capture.pass(at) {
            rig.send(Input::Capture(news));
        }
    }
    rig.run(2_000);
    rig.send(Input::Stop(id.clone()));
    rig.assert_closed(Why::Stopped);
    let them = rig.sound(&id, Side::Them);
    assert!(!them.is_empty() && them.iter().all(|sample| *sample == 1));
}

/// R-14: the app takes the microphone back within 2 seconds, long after the last check: the same call,
/// with no question, no hole and nothing twice.
#[test]
fn a_short_change_of_headset_loses_nothing() {
    let (mut rig, id) = Rig::recording("headset");
    rig.run(3_900);
    rig.noticed(&[]);
    rig.run(1_500);
    rig.noticed(&[CHROME]);
    rig.run(4_600);
    assert_eq!(rig.shown().card, None);
    rig.send(Input::Stop(id.clone()));
    rig.assert_kept(&id, 10_000, 20_000);
}

/// R-14: it is back with the card up, so only the click goes on; then all of the sound is there.
#[test]
fn back_with_the_card_up_the_click_joins_all_of_it() {
    let (mut rig, id) = Rig::recording("back-late");
    rig.run(3_900);
    rig.noticed(&[]);
    rig.run(2_500);
    assert_eq!(rig.shown().card.unwrap().kind, CardKind::CallEnded);
    rig.noticed(&[CHROME]);
    rig.run(1_600);
    assert_eq!(rig.shown().state, State::Closing);
    rig.keep_going();
    rig.run(2_000);
    rig.send(Input::Stop(id.clone()));
    rig.assert_kept(&id, 10_000, 20_000);
}

/// AC-6, R-13: macOS's notice of the hang-up comes 0.5 s or 2 s after it, or after the check has found it.
/// Every time the cut is where the call was last seen, which is before the hang-up.
#[test]
fn a_late_notice_keeps_nothing_said_after_the_hang_up() {
    for late in [500, 2_000, 2_300] {
        for end in ["stop", "nobody answers", "crash"] {
            let (mut rig, id) = Rig::recording("late-notice");
            rig.run(4_000);
            // Seen at 14.0 s, and it hangs up right then.
            rig.calls.clear();
            if late == 2_000 {
                // The notice first, and the check of that moment after it.
                rig.run(late - STEP);
                for news in rig.blocked(STEP) {
                    rig.send(Input::Capture(news));
                }
            } else {
                rig.run(late);
            }
            rig.noticed(&[]);
            assert_eq!(rig.shown().state, State::Closing, "{late}");
            rig.run(5_000);
            match end {
                "stop" => {
                    rig.send(Input::Stop(id.clone()));
                    rig.assert_closed(Why::Stopped);
                }
                "crash" => rig.crash(),
                _ => {
                    rig.run(30_000);
                    rig.assert_closed(Why::Unanswered);
                }
            }
            rig.assert_kept(&id, 10_000, 14_000 - CUT);
            assert!(rig.ended(&id).is_some(), "{late} {end}");
        }
    }
}
