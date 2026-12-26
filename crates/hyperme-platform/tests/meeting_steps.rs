//! Spec 1293, AC-16, AC-20, AC-21 and AC-38: the steps after a meeting, on the real store, with a reader
//! and a model that answer from a script. All words are invented.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::config::{Config, DEFAULT_CONFIG, ReasoningWire, ResolvedTask, Task};
use hyperme_core::llm::{End, Event, LanguageModel, Message, Output, Request};
use hyperme_core::meeting_access::{Button, MayRead, buttons, who_may_read};
use hyperme_core::meeting_steps::{
    Heard, MeetingReader, Pieces, Pressed, Steps, StepsHost, by_themselves,
};
use hyperme_core::meeting_store::{
    Had, MeetingCleanup, MeetingId, MeetingStore, NewMeeting, NewTurn, Saved, Service, StartedBy,
    Step, StepState, TurnSide,
};
use hyperme_core::trace::{self, FinishedTrace, TraceSink};
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_core::warnings::{LineSink, WarningsLayer};
use hyperme_platform::meeting_reader::{self, Recognizer};
use hyperme_platform::meeting_store::SqliteMeetingStore;
use hyperme_platform::task_store::SqliteTaskStore;
use tokio::sync::{Notify, mpsc};
use tracing::Instrument;

const REPORT: &str = "I will send the report on Friday";
const GROQ: &str = "https://api.groq.com/openai/v1";
const LOCAL: &str = "[models.meeting_notes]\nprovider = \"local\"\nmodel = \"tiny\"\n";

/// A model of the catalogue that is not marked as one that can hold to a form.
const UNMARKED: &str =
    "[models.meeting_notes]\nprovider = \"gemini\"\nmodel = \"gemini-3.5-flash-lite\"\n";

/// Notes that quote [`REPORT`].
const GOOD: &str = r#"{"title": "The report", "summary": [], "decisions": [], "open": [
    {"what": "Send the report", "owner": "me", "quote": "I will send the report", "at": "00:00"}]}"#;
/// Notes with a quote nobody said, so that a second request is made.
const LOST: &str = r#"{"title": "The report", "summary": [], "decisions": [], "open": [
    {"what": "Send the report", "owner": "me", "quote": "I will send the report", "at": "00:00"},
    {"what": "Paint it", "owner": "me", "quote": "I will paint the wall", "at": "00:00"}]}"#;

fn broken() -> Error {
    Error {
        kind: ErrorKind::Network,
        message: "gone".into(),
    }
}

/// A piece of sound that is an error of its source.
const CUT: &str = "!";

/// Fifteen seconds of a sound that is not silence and has no words.
const NOISE: &str = "~";
const NOISE_LEVEL: i16 = 2_000;

/// A second of silence.
const HUSH: &str = "_";

/// What one piece of fake sound says: its samples are the bytes of the words.
fn piece(words: &str) -> Vec<i16> {
    if words == NOISE {
        return vec![NOISE_LEVEL; 15 * 16_000];
    }
    if words == HUSH {
        return vec![0; 16_000];
    }
    words.bytes().map(i16::from).collect()
}

#[derive(Default)]
struct Reader {
    no_model: AtomicBool,
    /// It cannot say whether it is ready.
    broken: AtomicBool,
    fails: AtomicBool,
    hangs: AtomicBool,
    /// The language of each side it was given.
    languages: Mutex<Vec<String>>,
    /// Runs while it is asked whether it is ready.
    asked: Mutex<Option<Meanwhile>>,
    /// What Apple's recognizer says of the next side, through the code that listens to it.
    apple: Mutex<Vec<meeting_reader::Event>>,
}

/// Says its script at the end of the sound.
struct Apple {
    to: mpsc::UnboundedSender<meeting_reader::Event>,
    says: Mutex<Vec<meeting_reader::Event>>,
}

impl Recognizer for Apple {
    fn feed(&self, _: &[i16]) {
        self.to.send(meeting_reader::Event::Taken).unwrap();
    }

    fn end(&self) {
        for event in self.says.lock().unwrap().drain(..) {
            self.to.send(event).unwrap();
        }
    }
}

impl MeetingReader for Reader {
    fn provider(&self) -> &str {
        "fake"
    }

    fn model(&self) -> &str {
        "script"
    }

    async fn ready(&self, _: &str) -> Result<bool, Error> {
        let meanwhile = self.asked.lock().unwrap().take();
        if let Some(meanwhile) = meanwhile {
            meanwhile();
        }
        if self.broken.load(Ordering::SeqCst) {
            return Err(broken());
        }
        Ok(!self.no_model.load(Ordering::SeqCst))
    }

    async fn read(
        &self,
        language: &str,
        mut sound: Pieces,
        on_heard: &mut (dyn FnMut(Heard) + Send),
    ) -> Result<(), Error> {
        self.languages.lock().unwrap().push(language.to_owned());
        let says = std::mem::take(&mut *self.apple.lock().unwrap());
        if !says.is_empty() {
            let (to, mut events) = mpsc::unbounded_channel();
            let says = Mutex::new(says);
            let apple = Apple { to, says };
            let ended = meeting_reader::listen(&apple, &mut events, sound, on_heard).await?;
            return ended.whole();
        }
        let mut at = 0;
        while let Some(piece) = sound.recv().await {
            if self.fails.load(Ordering::SeqCst) {
                return Err(broken());
            }
            if self.hangs.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            let piece = piece?;
            if matches!(piece.first(), Some(&(NOISE_LEVEL | 0))) {
                continue;
            }
            let words: String = piece.iter().map(|s| *s as u8 as char).collect();
            for (settled, words) in [(false, "so far".to_owned()), (true, words)] {
                on_heard(Heard {
                    start_ms: at,
                    end_ms: at + 1_000,
                    words,
                    settled,
                });
            }
            at += 1_000;
        }
        Ok(())
    }
}

/// Runs in the middle of a request.
type Meanwhile = Box<dyn FnOnce() + Send>;

/// What the app would give, and what the services were sent.
struct App {
    config: Mutex<Arc<Config>>,
    sound: Mutex<HashMap<TurnSide, Vec<&'static str>>>,
    answer: Mutex<Result<&'static str, Error>>,
    /// Answers the request that asks for quotes again, in place of `answer`.
    again: Mutex<Option<Error>>,
    /// The provider of each request, and all it was sent.
    asked: Mutex<Vec<(String, String)>>,
    /// Whether each request asked for a form.
    forms: Mutex<Vec<bool>>,
    /// What each request said of thinking.
    thinking: Mutex<Vec<ReasoningWire>>,
    meanwhile: Mutex<Option<Meanwhile>>,
    /// Holds each answer back until it is told.
    gate: Mutex<Option<Arc<Notify>>>,
    /// Where a page would read when it is told that something changed.
    page: Mutex<Option<Arc<SqliteMeetingStore>>>,
    /// The state of the reading and of the notes each time it was told.
    shown: Mutex<Vec<[Option<StepState>; 2]>>,
    /// Runs the next time it is told that something changed.
    told: Mutex<Option<Meanwhile>>,
    /// The user is asked whether to delete the meeting.
    waits: AtomicBool,
}

struct Host(Arc<App>);

impl StepsHost for Host {
    type Model = Model;

    fn config(&self) -> Result<Arc<Config>, Error> {
        Ok(self.0.config.lock().unwrap().clone())
    }

    fn model(&self, task: &ResolvedTask) -> Result<Model, Error> {
        Ok(Model(self.0.clone(), task.clone()))
    }

    fn me(&self) -> String {
        "Alex".into()
    }

    fn sound(&self, _: &MeetingId, side: TurnSide) -> Result<Option<Pieces>, Error> {
        Ok(self.0.sound.lock().unwrap().get(&side).map(|all| {
            let (to, pieces) = mpsc::channel(8);
            for words in all {
                let next = if *words == CUT {
                    Err(broken())
                } else {
                    Ok(piece(words))
                };
                to.try_send(next).unwrap();
            }
            pieces
        }))
    }

    fn changed(&self, id: &MeetingId) {
        if let Some(store) = &*self.0.page.lock().unwrap() {
            let lines = store.steps(id).unwrap();
            let state = |step: Step| lines.iter().find(|l| l.step == step).map(|l| l.state);
            let shown = [Step::Read, Step::Notes].map(state);
            self.0.shown.lock().unwrap().push(shown);
        }
        let told = self.0.told.lock().unwrap().take();
        if let Some(told) = told {
            told();
        }
    }

    fn waits(&self, _: &MeetingId) -> bool {
        self.0.waits.load(Ordering::SeqCst)
    }
}

struct Model(Arc<App>, ResolvedTask);

impl LanguageModel for Model {
    fn provider(&self) -> &str {
        &self.1.provider
    }

    fn model(&self) -> &str {
        &self.1.model
    }

    async fn stream(
        &self,
        request: &Request<'_>,
        on_event: &mut (dyn FnMut(Event) + Send),
    ) -> Result<(), Error> {
        let sent = request.messages.iter().map(|message| match message {
            Message::User(text) | Message::Assistant(text) => text.as_str(),
            _ => panic!("no tools"),
        });
        let sent = (self.1.provider.clone(), sent.collect());
        self.0.asked.lock().unwrap().push(sent);
        let form = matches!(request.output, Output::Json { .. });
        self.0.forms.lock().unwrap().push(form);
        let thinking = request.reasoning.clone();
        self.0.thinking.lock().unwrap().push(thinking);
        let gate = self.0.gate.lock().unwrap().clone();
        if let Some(gate) = gate {
            gate.notified().await;
        }
        let meanwhile = self.0.meanwhile.lock().unwrap().take();
        if let Some(meanwhile) = meanwhile {
            meanwhile();
        }
        if request.messages.len() > 1
            && let Some(refused) = self.0.again.lock().unwrap().clone()
        {
            return Err(refused);
        }
        let answer = self.0.answer.lock().unwrap().clone()?;
        on_event(Event::Text(answer.into()));
        on_event(Event::End(End::Stop));
        Ok(())
    }

    fn forces_call(&self, _: &Request<'_>) -> bool {
        false
    }

    async fn warm(&self) -> Result<(), Error> {
        Ok(())
    }

    async fn check(&self) -> Result<(), Error> {
        Ok(())
    }
}

fn config(cleanup: MeetingCleanup, more: &str) -> Arc<Config> {
    let word = match cleanup {
        MeetingCleanup::Off => "off",
        MeetingCleanup::ThisMac => "this-mac",
        MeetingCleanup::Cloud => "cloud",
    };
    let text = format!("{DEFAULT_CONFIG}\n[meetings]\ncleanup = \"{word}\"\n{more}");
    Arc::new(Config::parse(&text, Path::new("config.toml")).unwrap())
}

struct Place {
    dir: PathBuf,
    store: Arc<SqliteMeetingStore>,
    reader: Arc<Reader>,
    app: Arc<App>,
    steps: Steps<SqliteMeetingStore, Reader, Host>,
}

fn open(dir: &Path) -> Arc<SqliteMeetingStore> {
    let tasks = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
    Arc::new(SqliteMeetingStore::open(Arc::new(tasks), dir.join("meetings")).unwrap())
}

impl Place {
    /// Cleanup in the cloud, one side each with a phrase, and a model that answers well.
    fn new(name: &str) -> Place {
        let dir = std::env::temp_dir().join(format!("hyperme-steps-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (store, reader) = (open(&dir), Arc::new(Reader::default()));
        let app = Arc::new(App {
            config: Mutex::new(config(MeetingCleanup::Cloud, "")),
            sound: Mutex::new(HashMap::from([
                (TurnSide::Me, vec![REPORT]),
                (TurnSide::Them, vec!["Good, thank you", "See you"]),
            ])),
            answer: Mutex::new(Ok(GOOD)),
            again: Mutex::default(),
            asked: Mutex::default(),
            forms: Mutex::default(),
            thinking: Mutex::default(),
            meanwhile: Mutex::default(),
            gate: Mutex::default(),
            page: Mutex::default(),
            shown: Mutex::default(),
            told: Mutex::default(),
            waits: AtomicBool::default(),
        });
        let steps = Steps::new(store.clone(), reader.clone(), Host(app.clone()));
        Place {
            dir,
            store,
            reader,
            app,
            steps,
        }
    }

    /// As after HyperMe was killed and started again.
    fn relaunch(&mut self) {
        self.store = open(&self.dir);
        self.steps = Steps::new(
            self.store.clone(),
            self.reader.clone(),
            Host(self.app.clone()),
        );
    }

    /// A closed meeting, whose card named Groq.
    fn meeting(&self, cleanup: MeetingCleanup, by_themselves: &[Step]) -> MeetingId {
        let id = self.recorded(cleanup, by_themselves);
        self.store.end(&id, 8_000, &[]).unwrap();
        id
    }

    /// One that is still recorded.
    fn recorded(&self, cleanup: MeetingCleanup, by_themselves: &[Step]) -> MeetingId {
        self.started(StartedBy::Card, cleanup, by_themselves)
    }

    fn started(
        &self,
        started_by: StartedBy,
        cleanup: MeetingCleanup,
        by_themselves: &[Step],
    ) -> MeetingId {
        let start = NewMeeting {
            started_ms: 1_000,
            utc_offset_min: 60,
            started_by,
            language: "en-US".into(),
            cleanup,
            named: Some(Service {
                provider: "groq".into(),
                endpoint: GROQ.into(),
            }),
        };
        self.store.create(&start, by_themselves).unwrap()
    }

    fn whole(&self) -> MeetingId {
        self.meeting(MeetingCleanup::Cloud, &by_themselves(|_| true))
    }

    fn set(&self, cleanup: MeetingCleanup, more: &str) {
        *self.app.config.lock().unwrap() = config(cleanup, more);
    }

    fn meanwhile(&self, what: impl FnOnce() + Send + 'static) {
        *self.app.meanwhile.lock().unwrap() = Some(Box::new(what));
    }

    fn state(&self, id: &MeetingId, step: Step) -> Option<StepState> {
        let lines = self.store.steps(id).unwrap();
        lines.iter().find(|l| l.step == step).map(|l| l.state)
    }

    /// The providers that were asked, in order.
    fn asked(&self) -> Vec<String> {
        let asked = self.app.asked.lock().unwrap();
        asked.iter().map(|(provider, _)| provider.clone()).collect()
    }

    fn button(&self, id: &MeetingId) -> Button {
        let start = self.store.meeting(id).unwrap().unwrap().start;
        match who_may_read(&start, &self.app.config.lock().unwrap(), false) {
            MayRead::IfPressed(button) => button,
            other => panic!("no button: {other:?}"),
        }
    }

    fn sides(&self, id: &MeetingId) -> Vec<(TurnSide, Had)> {
        let meeting = self.store.meeting(id).unwrap().unwrap();
        meeting.sides.iter().map(|s| (s.side, s.had)).collect()
    }

    /// What the last try found when it gave no reading.
    fn tried(&self, id: &MeetingId) -> Vec<(TurnSide, Had)> {
        let meeting = self.store.meeting(id).unwrap().unwrap();
        meeting.tried.iter().map(|s| (s.side, s.had)).collect()
    }

    fn sound(&self, sides: &[(TurnSide, Vec<&'static str>)]) {
        *self.app.sound.lock().unwrap() = sides.iter().cloned().collect();
    }

    fn not_read(&self, id: &MeetingId) -> Option<String> {
        self.store.meeting(id).unwrap().unwrap().not_read
    }

    fn words(&self, id: &MeetingId) -> Vec<(TurnSide, String)> {
        let turns = self.store.turns(id).unwrap();
        turns.into_iter().map(|t| (t.side, t.raw)).collect()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

use MeetingCleanup::{Cloud, Off, ThisMac};
use StepState::{Done, Empty, Failed, Running, Waiting};

/// AC-16: a reading that fails is written down, the notes wait for it, and it runs again alone;
/// then the notes that waited are made.
#[tokio::test]
async fn a_failed_reading_runs_again() {
    let place = Place::new("read-again");
    let id = place.whole();
    place.reader.fails.store(true, Ordering::SeqCst);
    assert_eq!(place.steps.after(&id).await, Err(broken()));
    assert_eq!(place.state(&id, Step::Read), Some(Failed));
    assert_eq!(place.state(&id, Step::Notes), Some(Waiting));
    let button = place.button(&id);
    let pressed = place.steps.make_notes(&id, &button).await;
    assert_eq!(pressed, Ok(Pressed::NothingToRead));
    assert!(place.asked().is_empty());

    place.reader.fails.store(false, Ordering::SeqCst);
    assert_eq!(place.steps.read_again(&id).await, Ok(Pressed::Ran));
    assert_eq!(
        place.words(&id),
        [
            (TurnSide::Me, REPORT.to_owned()),
            (TurnSide::Them, "Good, thank you".to_owned()),
            (TurnSide::Them, "See you".to_owned()),
        ]
    );
    assert_eq!(place.state(&id, Step::Read), Some(Done));
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
}

/// AC-19 (R-54): an open page is told as each step begins and as it ends, so the text shows while
/// the notes are still being made, and a step that fails shows at once.
#[tokio::test]
async fn the_page_hears_of_every_step() {
    let place = Place::new("page-hears");
    *place.app.page.lock().unwrap() = Some(place.store.clone());
    let shown = || -> Vec<[StepState; 2]> {
        let shown = std::mem::take(&mut *place.app.shown.lock().unwrap());
        shown.into_iter().map(|s| s.map(Option::unwrap)).collect()
    };
    place.steps.after(&place.whole()).await.unwrap();
    assert_eq!(
        shown(),
        [
            [Running, Waiting],
            [Done, Waiting],
            [Done, Running],
            [Done, Done]
        ]
    );
    place.reader.fails.store(true, Ordering::SeqCst);
    assert_eq!(place.steps.after(&place.whole()).await, Err(broken()));
    assert_eq!(shown(), [[Running, Waiting], [Failed, Waiting]]);
}

/// AC-12 (R-19): after a change of language the sound is read again in the new one, and the notes
/// that run by themselves are made again.
#[tokio::test]
async fn another_language_reads_and_notes_again() {
    let place = Place::new("language");
    let id = place.whole();
    place.steps.after(&id).await.unwrap();
    assert!(place.store.set_language(&id, "es-ES").unwrap());
    assert_eq!(place.steps.read_again(&id).await, Ok(Pressed::Ran));
    let languages = place.reader.languages.lock().unwrap().clone();
    assert_eq!(languages, ["en-US", "en-US", "es-ES", "es-ES"]);
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
    assert_eq!(place.asked().len(), 2);
}

/// AC-12 (R-19): a language changed while the recognizer says if it is ready is the one read, and
/// the one the reading is kept with.
#[tokio::test]
async fn a_language_changed_as_the_reading_begins() {
    let place = Place::new("language-late");
    let id = place.whole();
    let (store, changed) = (place.store.clone(), id.clone());
    *place.reader.asked.lock().unwrap() = Some(Box::new(move || {
        assert!(store.set_language(&changed, "es-ES").unwrap());
    }));
    place.steps.after(&id).await.unwrap();
    let languages = place.reader.languages.lock().unwrap().clone();
    assert_eq!(languages, ["es-ES", "es-ES"]);
    assert_eq!(place.state(&id, Step::Read), Some(Done));
}

/// AC-17: the user deleted a meeting whose steps were all to do, and the deletion failed half way.
/// The next launch runs none of them, so its sound is not read and its text goes to nobody.
#[tokio::test]
async fn a_meeting_that_was_to_be_deleted_runs_no_step() {
    let mut place = Place::new("to-delete");
    let id = place.whole();
    let db = rusqlite::Connection::open(place.dir.join("hyperme.sqlite3")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER stays BEFORE DELETE ON meeting
         BEGIN SELECT raise(ABORT, 'the test says so'); END",
    )
    .unwrap();
    drop(db);
    assert!(place.store.delete(&id, 9_000).is_err());
    place.relaunch();
    place.steps.left().await.unwrap();
    place.steps.after(&id).await.unwrap();
    let pressed = place.steps.read_again(&id).await;
    assert_eq!(pressed, Ok(Pressed::NothingToRead));
    assert!(place.reader.languages.lock().unwrap().is_empty());
    assert!(place.asked().is_empty());
}

/// AC-38 (R-21): the question of Stop and delete opens while the sound is being read. The reading
/// ends and nothing is sent; when the user keeps the meeting its notes are made.
#[tokio::test]
async fn the_question_holds_the_steps_that_run() {
    let place = Place::new("asked-reading");
    let id = place.whole();
    let app = place.app.clone();
    // The first change is that the reading began.
    *place.app.told.lock().unwrap() = Some(Box::new(move || {
        app.waits.store(true, Ordering::SeqCst);
    }));
    place.steps.after(&id).await.unwrap();
    assert_eq!(place.state(&id, Step::Read), Some(Done));
    assert_eq!(place.state(&id, Step::Notes), Some(Waiting));
    assert!(place.asked().is_empty());

    place.app.waits.store(false, Ordering::SeqCst);
    place.steps.after(&id).await.unwrap();
    assert_eq!(place.asked().len(), 1);
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
}

/// AC-38 (R-21): the question opens during the first request of the notes. The second is not made,
/// and the notes are neither failed nor half made: they are made if the user keeps the meeting.
#[tokio::test]
async fn the_question_holds_the_second_request() {
    let place = Place::new("asked-notes");
    *place.app.answer.lock().unwrap() = Ok(LOST);
    let app = place.app.clone();
    place.meanwhile(move || app.waits.store(true, Ordering::SeqCst));
    let id = place.whole();
    place.steps.after(&id).await.unwrap();
    assert_eq!(place.asked().len(), 1);
    assert_eq!(place.state(&id, Step::Notes), Some(Waiting));
    assert!(place.store.items(&id).unwrap().is_empty());

    *place.app.answer.lock().unwrap() = Ok(GOOD);
    place.app.waits.store(false, Ordering::SeqCst);
    place.steps.after(&id).await.unwrap();
    assert_eq!(place.asked().len(), 2);
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
}

/// AC-16: a store that fails as the reading has just begun leaves it as failed, with its button,
/// and not as running until the next launch.
#[tokio::test]
async fn a_store_that_fails_as_the_reading_begins() {
    let place = Place::new("begin-fails");
    let id = place.whole();
    let db = rusqlite::Connection::open(place.dir.join("hyperme.sqlite3")).unwrap();
    *place.app.told.lock().unwrap() = Some(Box::new(move || {
        // From here on the meeting cannot be read, and its steps can.
        let broke = db.execute("UPDATE meeting SET started_ms = 'no number'", []);
        assert_eq!(broke.unwrap(), 1);
    }));
    assert!(place.steps.after(&id).await.is_err());
    assert_eq!(place.state(&id, Step::Read), Some(Failed));
    assert!(place.reader.languages.lock().unwrap().is_empty());
}

/// AC-12, AC-19 (R-19, R-30): another language that gives no words leaves the text, the notes and
/// the language of before, and the sound can be read again in either.
#[tokio::test]
async fn another_language_with_no_words_changes_nothing() {
    use TurnSide::{Me, Them};
    let place = Place::new("language-no-words");
    let id = place.whole();
    place.steps.after(&id).await.unwrap();
    let (words, items) = (place.words(&id), place.store.items(&id).unwrap());
    let languages = || {
        let meeting = place.store.meeting(&id).unwrap().unwrap();
        (meeting.start.language, meeting.tried_language)
    };
    let quiet = [(Me, vec![HUSH]), (Them, vec![HUSH])];
    place.sound(&quiet);
    assert!(place.store.set_language(&id, "es-ES").unwrap());
    assert!(place.steps.read_again(&id).await.is_err());
    assert_eq!(languages(), ("en-US".into(), Some("es-ES".into())));
    assert_eq!(place.words(&id), words);
    assert_eq!(place.store.items(&id).unwrap(), items);

    let read = || std::mem::take(&mut *place.reader.languages.lock().unwrap());
    let _ = read();
    place.sound(&[(Me, vec![REPORT]), (Them, vec![HUSH])]);
    assert_eq!(place.steps.read_again(&id).await, Ok(Pressed::Ran));
    assert_eq!(read(), ["en-US", "en-US"]);
    assert_eq!(languages(), ("en-US".into(), None));
    assert!(place.store.set_language(&id, "es-ES").unwrap());
    assert_eq!(place.steps.read_again(&id).await, Ok(Pressed::Ran));
    assert_eq!(read(), ["es-ES", "es-ES"]);
    assert_eq!(languages(), ("es-ES".into(), None));
}

/// AC-16: with no language model the sound waits, and is read when the model arrives. The same when
/// the recognizer cannot say if it is ready. Until then the meeting says why.
#[tokio::test]
async fn the_sound_waits_for_the_recognizer() {
    let place = Place::new("no-model");
    let id = place.whole();
    place.reader.no_model.store(true, Ordering::SeqCst);
    place.steps.after(&id).await.unwrap();
    assert_eq!(place.state(&id, Step::Read), Some(Waiting));
    assert!(place.not_read(&id).unwrap().contains("model"));
    place.reader.broken.store(true, Ordering::SeqCst);
    assert_eq!(place.steps.after(&id).await, Err(broken()));
    assert_eq!(place.state(&id, Step::Read), Some(Waiting));
    assert_eq!(place.not_read(&id), Some(broken().message));
    place.reader.broken.store(false, Ordering::SeqCst);
    place.reader.no_model.store(false, Ordering::SeqCst);
    place.steps.left().await.unwrap();
    assert_eq!(place.not_read(&id), None);
    assert_eq!(place.state(&id, Step::Read), Some(Done));
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
}

/// AC-16: a side with no file or no words does not take the other's; a sound that breaks off and no
/// file at all are failures, and silence is not. With no words nobody is asked for notes.
#[tokio::test]
async fn a_side_missing_or_silent() {
    let place = Place::new("sides");
    let sound = |sides: &[(TurnSide, Vec<&'static str>)]| {
        *place.app.sound.lock().unwrap() = sides.iter().cloned().collect();
    };
    sound(&[(TurnSide::Them, vec!["Hello"])]);
    let one = place.meeting(Cloud, &[Step::Read]);
    place.steps.after(&one).await.unwrap();
    assert_eq!(place.words(&one), [(TurnSide::Them, "Hello".to_owned())]);
    assert_eq!(
        place.sides(&one),
        [(TurnSide::Me, Had::NoFile), (TurnSide::Them, Had::Words)]
    );

    // A file where nothing was recorded is as no file.
    sound(&[(TurnSide::Me, vec![]), (TurnSide::Them, vec!["Hello"])]);
    let nothing = place.meeting(Cloud, &[Step::Read]);
    place.steps.after(&nothing).await.unwrap();
    assert_eq!(place.sides(&nothing), place.sides(&one));

    sound(&[(TurnSide::Me, vec![HUSH]), (TurnSide::Them, vec!["Hello"])]);
    let quiet = place.meeting(Cloud, &[Step::Read]);
    place.steps.after(&quiet).await.unwrap();
    assert_eq!(place.words(&quiet), [(TurnSide::Them, "Hello".to_owned())]);
    assert_eq!(
        place.sides(&quiet),
        [(TurnSide::Me, Had::Silence), (TurnSide::Them, Had::Words)]
    );
    assert_eq!(place.state(&quiet, Step::Read), Some(Done));

    sound(&[(TurnSide::Me, vec![REPORT, CUT])]);
    let cut = place.whole();
    assert_eq!(place.steps.after(&cut).await, Err(broken()));
    assert_eq!(place.state(&cut, Step::Read), Some(Failed));
    assert!(place.words(&cut).is_empty(), "half is not shown as whole");
    assert_eq!(place.not_read(&cut), Some(broken().message));

    // A room has one side, and lacks no other.
    sound(&[(TurnSide::Room, vec!["Hello"])]);
    let room = place.started(StartedBy::Room, Cloud, &[Step::Read]);
    place.store.end(&room, 8_000, &[]).unwrap();
    place.steps.after(&room).await.unwrap();
    assert_eq!(place.sides(&room), [(TurnSide::Room, Had::Words)]);

    sound(&[]);
    let none = place.whole();
    assert!(place.steps.after(&none).await.is_err());
    assert_eq!(place.state(&none, Step::Read), Some(Failed));

    // One side silent and the other not there: nobody can say that nobody spoke.
    for half in [
        vec![(TurnSide::Me, vec![HUSH])],
        vec![(TurnSide::Me, vec![HUSH]), (TurnSide::Them, vec![])],
    ] {
        sound(&half);
        let half = place.whole();
        assert!(place.steps.after(&half).await.is_err());
        assert_eq!(place.state(&half, Step::Read), Some(Failed));
        assert!(place.not_read(&half).is_some());
    }

    // Both silent, or both with nothing in them, as when it was stopped at once.
    for all in [vec![HUSH], vec![]] {
        sound(&[(TurnSide::Me, all.clone()), (TurnSide::Them, all)]);
        let silent = place.whole();
        place.steps.after(&silent).await.unwrap();
        assert_eq!(place.state(&silent, Step::Read), Some(Empty));
        assert_eq!(place.state(&silent, Step::Notes), Some(Empty));
    }
    assert!(place.asked().is_empty());
}

/// AC-16: sound with no words on any side, as speech read in another language gives, is a failure
/// and not "nobody spoke". Somebody who only listened, with a noisy room, keeps the text.
#[tokio::test]
async fn sound_with_no_words() {
    let place = Place::new("noise");
    for (them, state) in [(NOISE, Failed), ("Hello", Done)] {
        *place.app.sound.lock().unwrap() =
            HashMap::from([(TurnSide::Me, vec![NOISE]), (TurnSide::Them, vec![them])]);
        let id = place.meeting(Cloud, &[Step::Read]);
        assert_eq!(place.steps.after(&id).await.is_err(), state == Failed);
        assert_eq!(place.state(&id, Step::Read), Some(state));
        assert_eq!(place.not_read(&id).is_some(), state == Failed);
        if state == Done {
            assert_eq!(
                place.sides(&id),
                [
                    (TurnSide::Me, Had::SoundNoWords),
                    (TurnSide::Them, Had::Words)
                ]
            );
        }
    }
}

/// AC-19 (R-30): a reading that failed keeps what each side had, so that the page can say which one
/// gave no words or has no sound.
#[tokio::test]
async fn a_failed_reading_says_what_each_side_had() {
    use Had::{NoFile, Silence, SoundNoWords};
    use TurnSide::{Me, Them};
    let place = Place::new("tried");
    for (sound, tried) in [
        (vec![(Me, vec![NOISE])], [SoundNoWords, NoFile]),
        (
            vec![(Me, vec![HUSH]), (Them, vec![NOISE])],
            [Silence, SoundNoWords],
        ),
        (vec![(Me, vec![HUSH]), (Them, vec![])], [Silence, NoFile]),
        (vec![], [NoFile, NoFile]),
    ] {
        place.sound(&sound);
        let id = place.meeting(Cloud, &[Step::Read]);
        assert!(place.steps.after(&id).await.is_err());
        assert_eq!(place.state(&id, Step::Read), Some(Failed));
        assert!(place.not_read(&id).is_some());
        assert_eq!(place.tried(&id), [(Me, tried[0]), (Them, tried[1])]);
        assert!(place.sides(&id).is_empty(), "it is no reading");
    }
}

/// AC-19 (R-30): the sides of a failed reading are of that try alone. The text of before stays with
/// its own, and they are gone after a failure that knows nothing of the sides, when the recognizer
/// is not ready, and after a reading.
#[tokio::test]
async fn the_sides_of_a_failed_reading_are_of_that_try() {
    use TurnSide::{Me, Them};
    let place = Place::new("tries");
    let whole = [(Me, vec![REPORT]), (Them, vec!["Hello"])];
    place.sound(&whole);
    let id = place.meeting(Cloud, &[Step::Read]);
    place.steps.after(&id).await.unwrap();
    let (words, sides) = (place.words(&id), place.sides(&id));
    let noise = [(Me, Had::SoundNoWords), (Them, Had::SoundNoWords)];
    let fail = async || {
        place.sound(&[(Me, vec![NOISE]), (Them, vec![NOISE])]);
        assert!(place.steps.read_again(&id).await.is_err());
        assert_eq!(place.tried(&id), noise);
        assert_eq!(
            (place.words(&id), place.sides(&id)),
            (words.clone(), sides.clone())
        );
    };

    fail().await;
    place.reader.fails.store(true, Ordering::SeqCst);
    assert_eq!(place.steps.read_again(&id).await, Err(broken()));
    assert_eq!(
        (place.tried(&id), place.sides(&id)),
        (vec![], sides.clone())
    );
    place.reader.fails.store(false, Ordering::SeqCst);

    fail().await;
    place.reader.no_model.store(true, Ordering::SeqCst);
    let pressed = place.steps.read_again(&id).await;
    assert_eq!(pressed, Ok(Pressed::NoRecognizer));
    assert!(place.tried(&id).is_empty());
    place.reader.no_model.store(false, Ordering::SeqCst);

    fail().await;
    place.sound(&whole);
    assert_eq!(place.steps.read_again(&id).await, Ok(Pressed::Ran));
    assert_eq!((place.tried(&id), place.not_read(&id)), (vec![], None));
    assert_eq!(place.words(&id), words);
}

/// AC-19 (R-30, R-42): a reading with no words never hides a text there was, nor its notes: it
/// fails, and the next one that finds words is shown. With no text before, nobody spoke.
#[tokio::test]
async fn a_reading_with_no_words_hides_no_text() {
    use TurnSide::{Me, Them};
    let place = Place::new("hides");
    let id = place.whole();
    place.steps.after(&id).await.unwrap();
    let (words, items) = (place.words(&id), place.store.items(&id).unwrap());
    assert!(!words.is_empty() && !items.is_empty());

    place.sound(&[(Me, vec![HUSH]), (Them, vec![HUSH])]);
    assert!(place.steps.read_again(&id).await.is_err());
    assert_eq!(place.state(&id, Step::Read), Some(Failed));
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
    assert_eq!(place.words(&id), words);
    assert_eq!(place.store.items(&id).unwrap(), items);
    assert_eq!(place.tried(&id), [(Me, Had::Silence), (Them, Had::Silence)]);

    place.sound(&[(Me, vec![REPORT]), (Them, vec![HUSH])]);
    assert_eq!(place.steps.read_again(&id).await, Ok(Pressed::Ran));
    assert_eq!(place.words(&id), [(Me, REPORT.to_owned())]);
    assert!(place.tried(&id).is_empty());
}

/// AC-19 (R-30, R-42): files with nothing in them are an empty meeting only when it is known to
/// have lasted under 20 seconds. One that ends where it starts was closed after a crash, and
/// nobody knows how long it was.
#[tokio::test]
async fn a_long_call_with_no_sound_is_not_empty() {
    use TurnSide::{Me, Room, Them};
    let place = Place::new("no-sound");
    place.sound(&[(Me, vec![]), (Them, vec![])]);
    let none = [(Me, Had::NoFile), (Them, Had::NoFile)];
    for (lasted, state) in [
        (1, Empty),
        (19_999, Empty),
        (20_000, Failed),
        (3_600_000, Failed),
        (0, Failed),
    ] {
        let id = place.recorded(Cloud, &[Step::Read]);
        place.store.end(&id, 1_000 + lasted, &[]).unwrap();
        assert_eq!(place.steps.after(&id).await.is_err(), state == Failed);
        assert_eq!(place.state(&id, Step::Read), Some(state), "{lasted} ms");
        if state == Failed {
            assert_eq!(place.tried(&id), none);
        }
    }

    place.sound(&[(Room, vec![])]);
    let room = place.started(StartedBy::Room, Cloud, &[Step::Read]);
    place.store.end(&room, 3_600_000, &[]).unwrap();
    assert!(place.steps.after(&room).await.is_err());
    assert_eq!(place.tried(&room), [(Room, Had::NoFile)]);
}

/// All that HyperMe would write in its log or print, and its traces.
#[derive(Default)]
struct Written(Mutex<Vec<String>>);

impl LineSink for Written {
    fn write_line(&self, line: &str) {
        self.0.lock().unwrap().push(line.to_owned());
    }
}

impl TraceSink for Written {
    fn finished(&self, trace: &FinishedTrace) {
        self.0.lock().unwrap().push(format!("{trace:?}"));
    }
}

/// AC-20: a reading that fails after words were heard, or with an error that holds some, leaves
/// none of them in the reason that is kept, in the log or in a trace.
#[tokio::test]
async fn a_failed_reading_tells_no_words() {
    const MARKER: &str = "zanzibar";
    let written = Arc::new(Written::default());
    let log = WarningsLayer::new(written.clone(), None).echo(written.clone());
    let traces: Arc<dyn TraceSink> = written.clone();
    let subscriber = trace::subscriber_with(vec![traces], log);
    let _default = tracing::dispatcher::set_default(&subscriber);

    let place = Place::new("marker");
    *place.app.sound.lock().unwrap() = HashMap::from([(TurnSide::Me, vec![HUSH, HUSH])]);
    // As SpeechReader.swift sends them: an error (5), or an end before the sound's (4).
    for (kind, text) in [
        (5, "cannot read zanzibar"),
        (5, "zanzibar 7"),
        (5, "zanzibar"),
        (4, ""),
    ] {
        let event = |kind, end, text: &str| {
            meeting_reader::Event::from_raw(kind, 0, end, text.as_bytes()).unwrap()
        };
        *place.reader.apple.lock().unwrap() = vec![
            event(2, 900, MARKER),
            event(3, 900, ""),
            event(2, 950, MARKER),
            event(kind, 0, text),
        ];
        let id = place.whole();
        let left = place.steps.left();
        left.instrument(trace::typed_command()).await.unwrap();
        assert_eq!(place.state(&id, Step::Read), Some(Failed));
        assert!(place.words(&id).is_empty());
        let why = place.not_read(&id).unwrap();
        assert!(
            why.contains("the recognizer") && !why.contains(MARKER),
            "{why}"
        );
    }
    let written = written.0.lock().unwrap().join("\n");
    assert!(written.contains("a step of a meeting failed"), "{written}");
    assert!(written.contains("FinishedTrace"), "{written}");
    assert!(!written.contains(MARKER), "{written}");
}

/// AC-16: a recognizer that hangs fails its meeting, and the next one is read.
#[tokio::test(start_paused = true)]
async fn a_recognizer_that_hangs_blocks_nobody() {
    let place = Place::new("hangs");
    let id = place.whole();
    place.reader.hangs.store(true, Ordering::SeqCst);
    let hour = Duration::from_secs(3_600);
    let ended = tokio::time::timeout(hour, place.steps.after(&id)).await;
    assert!(ended.expect("it ends by itself").is_err());
    assert_eq!(place.state(&id, Step::Read), Some(Failed));

    place.reader.hangs.store(false, Ordering::SeqCst);
    let next = place.whole();
    place.steps.left().await.unwrap();
    assert_eq!(place.state(&next, Step::Read), Some(Done));
}

/// AC-21: who gets the text when the meeting closes and who at the press, for the settings of when
/// it was recorded and of now. A cleaning that waits does not stop the notes.
#[tokio::test]
async fn the_text_goes_only_where_chosen() {
    for (n, (then, now, more, by_itself, pressed)) in [
        (Cloud, Cloud, "", Some("groq"), Some("groq")),
        (Off, Off, "", None, Some("groq")),
        (Off, Cloud, "", None, Some("groq")),
        (Cloud, Off, "", None, Some("groq")),
        (Cloud, Cloud, LOCAL, None, Some("local")),
        (ThisMac, Cloud, "", None, None),
        (Cloud, ThisMac, "", None, None),
    ]
    .into_iter()
    .enumerate()
    {
        let place = Place::new(&format!("where-{n}"));
        place.set(now, more);
        let id = place.meeting(then, &[Step::Read, Step::Clean, Step::Notes]);
        place.steps.after(&id).await.unwrap();
        assert_eq!(place.asked(), Vec::from_iter(by_itself), "row {n}");
        assert_eq!(place.state(&id, Step::Read), Some(Done), "row {n}");

        place.app.asked.lock().unwrap().clear();
        let start = place.store.meeting(&id).unwrap().unwrap().start;
        let button = who_may_read(&start, &config(now, more), false);
        if let MayRead::IfPressed(button) = button {
            let press = place.steps.make_notes(&id, &button).await;
            assert_eq!(press, Ok(Pressed::Ran), "row {n}");
            assert_eq!(place.state(&id, Step::Notes), Some(Done), "row {n}");
        }
        assert_eq!(place.asked(), Vec::from_iter(pressed), "row {n}");
    }
}

/// 2-1c: the notes ask for the form only of a model whose entry says that it can hold to one.
#[tokio::test]
async fn the_form_is_asked_of_a_model_that_can() {
    for (name, more, form) in [("can", "", true), ("cannot", UNMARKED, false)] {
        let place = Place::new(&format!("form-{name}"));
        place.set(Cloud, more);
        let config = config(Cloud, more);
        let task = config.task(Task::MeetingNotes);
        let listed = config.listed_model(&task.provider, &task.model);
        assert!(listed.is_some(), "{name}: {}", task.model);
        let id = place.meeting(Cloud, &[Step::Read]);
        place.steps.after(&id).await.unwrap();
        let press = place.steps.make_notes(&id, &place.button(&id)).await;
        assert_eq!(press, Ok(Pressed::Ran), "{name}");
        assert_eq!(place.app.forms.lock().unwrap()[..], [form], "{name}");
    }
}

/// AC-21: once the service may not read by itself, putting the setting back sends nothing old.
#[tokio::test]
async fn a_setting_put_back_sends_nothing_old() {
    let place = Place::new("put-back");
    let id = place.whole();
    place.set(Off, "");
    place.steps.after(&id).await.unwrap();
    place.set(Cloud, "");
    place.steps.left().await.unwrap();
    assert_eq!(place.steps.read_again(&id).await, Ok(Pressed::Ran));
    assert!(place.asked().is_empty());
}

/// AC-21: the rule is asked before the second request too. What was checked of the first stays,
/// and the page knows that the rest was not asked for.
#[tokio::test]
async fn cleanup_turned_off_between_the_two_requests() {
    let place = Place::new("between");
    *place.app.answer.lock().unwrap() = Ok(LOST);
    let app = place.app.clone();
    place.meanwhile(move || *app.config.lock().unwrap() = config(ThisMac, ""));
    let id = place.whole();
    place.steps.after(&id).await.unwrap();
    assert_eq!(place.asked().len(), 1);
    assert_eq!(place.state(&id, Step::Notes), Some(StepState::Unmended));
    assert_eq!(place.store.items(&id).unwrap().len(), 1);
}

/// AC-21 (R-27, R-28): the setting names another service while the first request is answered, of notes
/// made by themselves or by a press. Nothing more goes to the old one, and nothing to the new one
/// before the press that names it. What was checked of the first stays.
#[tokio::test]
async fn another_service_between_the_two_requests() {
    for (name, cleanup) in [("by-itself", Cloud), ("pressed", Off)] {
        let place = Place::new(&format!("other-service-{name}"));
        place.set(cleanup, "");
        *place.app.answer.lock().unwrap() = Ok(LOST);
        let app = place.app.clone();
        place.meanwhile(move || *app.config.lock().unwrap() = config(cleanup, LOCAL));
        let id = place.meeting(cleanup, &by_themselves(|_| true));
        place.steps.after(&id).await.unwrap();
        if cleanup == Off {
            assert!(place.asked().is_empty());
            let pressed = place.steps.make_notes(&id, &place.button(&id)).await;
            assert_eq!(pressed, Ok(Pressed::Ran));
        }
        assert_eq!(place.asked(), ["groq"], "{name}");
        let state = place.state(&id, Step::Notes);
        assert_eq!(state, Some(StepState::Unmended), "{name}");
        assert_eq!(place.store.items(&id).unwrap().len(), 1, "{name}");
        place.steps.left().await.unwrap();
        assert_eq!(place.asked(), ["groq"], "{name}");

        *place.app.answer.lock().unwrap() = Ok(GOOD);
        let pressed = place.steps.make_notes(&id, &place.button(&id)).await;
        assert_eq!(pressed, Ok(Pressed::Ran), "{name}");
        assert_eq!(place.asked(), ["groq", "local"], "{name}");
    }
}

/// AC-21 (R-25): a step that is done says which service and model made it, also when another one
/// makes it again.
#[tokio::test]
async fn a_done_step_says_who_made_it() {
    let place = Place::new("who-made-it");
    let id = place.whole();
    let groq = place.button(&id).names().model.clone();
    assert!(!groq.is_empty());
    let made_by = |step: Step| {
        let lines = place.store.steps(&id).unwrap();
        let line = lines.into_iter().find(|l| l.step == step).unwrap();
        assert_eq!(line.state, Done);
        (line.service, line.model)
    };
    let by = |service: &str, model: &str| (service.to_owned(), model.to_owned());
    place.steps.after(&id).await.unwrap();
    assert_eq!(made_by(Step::Read), by("fake", "script"));
    assert_eq!(made_by(Step::Notes), by("groq", &groq));

    place.set(Cloud, LOCAL);
    let pressed = place.steps.make_notes(&id, &place.button(&id)).await;
    assert_eq!(pressed, Ok(Pressed::Ran));
    assert_eq!(made_by(Step::Read), by("fake", "script"));
    assert_eq!(made_by(Step::Notes), by("local", "tiny"));
}

/// AC-21: words forgotten while the model answers are in no request after that.
#[tokio::test]
async fn forgotten_words_are_not_sent_again() {
    let place = Place::new("forgotten");
    *place.app.answer.lock().unwrap() = Ok(LOST);
    let id = place.whole();
    let (store, of) = (place.store.clone(), id.clone());
    place.meanwhile(move || {
        let turns = store.turns(&of).unwrap();
        store.erase(&[turns[0].id]).unwrap();
    });
    place.steps.after(&id).await.unwrap();
    let asked = place.app.asked.lock().unwrap();
    assert!(asked[0].1.contains(REPORT));
    assert!(asked.len() > 1, "the notes are made again without them");
    assert!(asked[1..].iter().all(|(_, sent)| !sent.contains(REPORT)));
}

/// AC-21: a press on a page that shows the service of before sends nothing.
#[tokio::test]
async fn an_old_button_sends_nothing() {
    let place = Place::new("old-button");
    let id = place.meeting(Off, &[Step::Read]);
    place.steps.after(&id).await.unwrap();
    let button = place.button(&id);
    place.set(Off, LOCAL);
    let pressed = place.steps.make_notes(&id, &button).await;
    assert_eq!(pressed, Ok(Pressed::OtherButton));
    assert!(place.asked().is_empty());
    assert_eq!(place.state(&id, Step::Notes), None);
}

/// AC-21: notes that failed say so and are made by a press; notes made again leave alone what the
/// user removed.
#[tokio::test]
async fn failed_notes_and_notes_made_again() {
    let place = Place::new("notes-again");
    let id = place.whole();
    *place.app.answer.lock().unwrap() = Err(broken());
    assert_eq!(place.steps.after(&id).await, Err(broken()));
    assert_eq!(place.state(&id, Step::Notes), Some(Failed));
    place.steps.left().await.unwrap();
    assert_eq!(place.asked().len(), 1, "a failure waits for the press");

    *place.app.answer.lock().unwrap() = Ok(GOOD);
    let button = place.button(&id);
    let press = || place.steps.make_notes(&id, &button);
    assert_eq!(press().await, Ok(Pressed::Ran));
    let items = place.store.items(&id).unwrap();
    assert!(place.store.remove_item(items[0].id).unwrap());
    let removed = place.store.items(&id).unwrap();
    assert_eq!(press().await, Ok(Pressed::Ran));
    assert_eq!(place.store.items(&id).unwrap(), removed);
}

/// 1618 AC-2 to AC-4: a text too long for the service that was pressed is not an error of the press
/// and starts nothing by itself. It is known after a restart, and the text stays. Each press sends to
/// its own service alone, with what that task says of thinking.
#[tokio::test]
async fn a_text_too_long_for_one_service() {
    let mut place = Place::new("too-long");
    let claude = "[models.commands]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n";
    let id = place.meeting(Off, &[Step::Read]);
    place.set(Off, claude);
    place.steps.after(&id).await.unwrap();
    let config = place.app.config.lock().unwrap().clone();
    let start = place.store.meeting(&id).unwrap().unwrap().start;
    let [groq, anthropic] = &buttons(&start, &config)[..] else {
        panic!("two services")
    };
    let words = place.words(&id);

    *place.app.answer.lock().unwrap() = Err(Error {
        kind: ErrorKind::TooLong,
        message: "too much".into(),
    });
    assert_eq!(place.steps.make_notes(&id, groq).await, Ok(Pressed::Ran));
    place.relaunch();
    place.steps.left().await.unwrap();
    assert_eq!(place.state(&id, Step::Notes), Some(StepState::TooLong));
    assert_eq!(place.words(&id), words);

    *place.app.answer.lock().unwrap() = Ok(GOOD);
    let pressed = place.steps.make_notes(&id, anthropic).await;
    assert_eq!(pressed, Ok(Pressed::Ran));
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
    assert_eq!(place.asked(), ["groq", "anthropic"]);
    let [notes, commands] = [Task::MeetingNotes, Task::Commands].map(|t| config.task_wire(t));
    assert_ne!(notes, commands);
    let thinking = place.app.thinking.lock().unwrap().clone();
    assert_eq!(thinking, [notes, commands]);
}

/// 1618 AC-3, AC-4: notes made by themselves, as they are by default, end the same way. That is said
/// of the text of now: a correction ends it, with nothing sent, and a press that is refused again
/// says it again.
#[tokio::test]
async fn a_text_too_long_is_of_the_text_of_now() {
    let place = Place::new("too-long-now");
    let id = place.whole();
    *place.app.answer.lock().unwrap() = Err(Error {
        kind: ErrorKind::TooLong,
        message: "too much".into(),
    });
    place.steps.after(&id).await.unwrap();
    assert_eq!(place.state(&id, Step::Notes), Some(StepState::TooLong));

    let turns = place.store.turns(&id).unwrap();
    assert!(place.store.correct(turns[0].id, Some("Shorter.")).unwrap());
    place.steps.left().await.unwrap();
    assert_eq!(place.state(&id, Step::Notes), Some(Failed));
    assert_eq!(place.asked(), ["groq"]);

    let button = place.button(&id);
    let pressed = place.steps.make_notes(&id, &button).await;
    assert_eq!(pressed, Ok(Pressed::Ran));
    assert_eq!(place.state(&id, Step::Notes), Some(StepState::TooLong));
}

/// R-33: when the service refuses the second request, as at a limit by the minute, the notes that were
/// checked are kept, it is known after a restart that the rest was not asked for again, nothing runs by
/// itself, and a press makes them whole.
#[tokio::test]
async fn a_refused_second_request_is_known_and_made_again() {
    let mut place = Place::new("unmended");
    let id = place.whole();
    *place.app.answer.lock().unwrap() = Ok(LOST);
    *place.app.again.lock().unwrap() = Some(Error {
        kind: ErrorKind::Limited,
        message: "too many".into(),
    });
    place.steps.after(&id).await.unwrap();
    place.relaunch();
    place.steps.left().await.unwrap();
    assert_eq!(place.asked().len(), 2);
    let steps = place.store.steps(&id).unwrap();
    let notes = steps.iter().find(|l| l.step == Step::Notes).unwrap();
    assert_eq!((notes.state, notes.left_out), (StepState::Unmended, 1));
    assert_eq!(place.store.items(&id).unwrap().len(), 1);

    *place.app.answer.lock().unwrap() = Ok(GOOD);
    let button = place.button(&id);
    let pressed = place.steps.make_notes(&id, &button).await;
    assert_eq!(pressed, Ok(Pressed::Ran));
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
    assert_eq!(place.store.items(&id).unwrap().len(), 1);
}

/// Open items: so many with a quote that was said, and so many with one that was not.
fn items(said: usize, lost: usize) -> &'static str {
    let item = |what: String, quote: &str| {
        format!(r#"{{"what": "{what}", "owner": "me", "quote": "{quote}", "at": "00:00"}}"#)
    };
    let said = (0..said).map(|n| item(format!("Said {n}"), "I will send the report"));
    let lost = (0..lost).map(|n| item(format!("Lost {n}"), "I will paint the wall"));
    let all: Vec<_> = said.chain(lost).collect();
    let all = all.join(",");
    format!(r#"{{"title": "The report", "summary": [], "decisions": [], "open": [{all}]}}"#).leak()
}

/// R-33: a press to get one line back, answered with worse notes whose second request is refused too,
/// takes no to-do away and says that the notes of before stay.
#[tokio::test]
async fn worse_notes_do_not_take_the_place_of_better_ones() {
    let place = Place::new("worse");
    let id = place.whole();
    *place.app.answer.lock().unwrap() = Ok(items(6, 1));
    *place.app.again.lock().unwrap() = Some(Error {
        kind: ErrorKind::Limited,
        message: "too many".into(),
    });
    place.steps.after(&id).await.unwrap();
    let before = place.store.items(&id).unwrap();
    assert_eq!(before.len(), 6);

    *place.app.answer.lock().unwrap() = Ok(items(4, 3));
    let pressed = place.steps.make_notes(&id, &place.button(&id)).await;
    assert_eq!(pressed, Ok(Pressed::KeptNotes));
    assert_eq!(place.asked().len(), 4);
    assert_eq!(place.store.items(&id).unwrap(), before);
    let steps = place.store.steps(&id).unwrap();
    let notes = steps.iter().find(|l| l.step == Step::Notes).unwrap();
    assert_eq!((notes.state, notes.left_out), (StepState::Unmended, 1));
}

/// AC-21: the notes of one meeting are never written twice at once, by itself or by a press.
#[tokio::test]
async fn one_run_at_a_time() {
    let place = Place::new("at-once");
    let id = place.whole();
    let gate = Arc::new(Notify::new());
    *place.app.gate.lock().unwrap() = Some(gate.clone());
    let button = place.button(&id);
    let (first, ()) = tokio::join!(place.steps.after(&id), async {
        while place.asked().is_empty() {
            tokio::task::yield_now().await;
        }
        place.steps.after(&id).await.unwrap();
        let pressed = place.steps.make_notes(&id, &button).await;
        assert_eq!(pressed, Ok(Pressed::AlreadyRunning));
        gate.notify_one();
    });
    first.unwrap();
    assert_eq!(place.asked().len(), 1);
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
}

/// AC-21: a second press of Make notes while the first runs sends nothing.
#[tokio::test]
async fn a_second_press_sends_nothing() {
    let place = Place::new("two-presses");
    let id = place.meeting(Cloud, &by_themselves(|_| false));
    place.steps.after(&id).await.unwrap();
    let gate = Arc::new(Notify::new());
    *place.app.gate.lock().unwrap() = Some(gate.clone());
    let button = place.button(&id);
    let (first, ()) = tokio::join!(place.steps.make_notes(&id, &button), async {
        while place.asked().is_empty() {
            tokio::task::yield_now().await;
        }
        let second = place.steps.make_notes(&id, &button).await;
        assert_eq!(second, Ok(Pressed::AlreadyRunning));
        gate.notify_one();
    });
    assert_eq!(first, Ok(Pressed::Ran));
    assert_eq!(place.asked().len(), 1);
}

/// AC-38: with the setting or the switch off the meeting is read and nothing is sent, also after a
/// launch, until the press; turned on for one meeting, only that one's notes are made.
#[tokio::test]
async fn with_the_switch_off_nothing_is_sent() {
    let mut place = Place::new("switch");
    let turned_off = place.recorded(Cloud, &by_themselves(|_| true));
    let switch = |id: &MeetingId, on| place.store.set_by_itself(id, Step::Notes, on).unwrap();
    assert!(switch(&turned_off, false));
    let setting_off = place.recorded(Cloud, &by_themselves(|_| false));
    let turned_on = place.recorded(Cloud, &by_themselves(|_| false));
    assert!(switch(&turned_on, true));
    let all = [&turned_off, &setting_off, &turned_on];
    for id in all {
        place.store.end(id, 8_000, &[]).unwrap();
        place.steps.after(id).await.unwrap();
    }
    place.relaunch();
    place.steps.left().await.unwrap();
    for id in all {
        assert_eq!(place.state(id, Step::Read), Some(Done));
    }
    assert_eq!(place.state(&turned_on, Step::Notes), Some(Done));
    assert_eq!(place.asked().len(), 1);

    for (n, id) in [&turned_off, &setting_off].into_iter().enumerate() {
        assert_eq!(place.state(id, Step::Notes), None);
        let pressed = place.steps.make_notes(id, &place.button(id)).await;
        assert_eq!(pressed, Ok(Pressed::Ran));
        assert_eq!(place.state(id, Step::Notes), Some(Done));
        assert_eq!(place.asked().len(), 2 + n);
    }
}

/// AC-38: at the launch after a crash, what ran by itself goes on; what came from a press has
/// failed and waits for another one.
#[tokio::test]
async fn after_a_crash() {
    let mut place = Place::new("crash");
    let reading = place.whole();
    let begin = |id: &MeetingId, step, by_itself| {
        let run = place.store.begin(id, step, "s", "m", by_itself, 1);
        let _cut = run.unwrap().unwrap();
    };
    begin(&reading, Step::Read, true);
    let pressed = place.meeting(Cloud, &[Step::Read]);
    place.steps.after(&pressed).await.unwrap();
    begin(&pressed, Step::Notes, false);

    place.relaunch();
    place.steps.left().await.unwrap();
    assert_eq!(place.state(&reading, Step::Read), Some(Done));
    assert_eq!(place.state(&reading, Step::Notes), Some(Done));
    assert_eq!(place.state(&pressed, Step::Notes), Some(Failed));
    assert_eq!(place.asked().len(), 1);
}

/// AC-38: a correction while the notes are written makes them again from the new words when they
/// run by themselves, and ends them as failed when they came from a press.
#[tokio::test]
async fn a_correction_in_the_middle() {
    let place = Place::new("correction");
    let correct = |id: &MeetingId| {
        let (store, id) = (place.store.clone(), id.clone());
        place.meanwhile(move || {
            let turns = store.turns(&id).unwrap();
            let words = Some("I will send the report on Monday");
            assert!(store.correct(turns[0].id, words).unwrap());
        });
    };
    let id = place.whole();
    correct(&id);
    place.steps.after(&id).await.unwrap();
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
    assert_eq!(place.asked().len(), 2);
    assert!(place.app.asked.lock().unwrap()[1].1.contains("Monday"));

    let id = place.meeting(Off, &[Step::Read]);
    place.steps.after(&id).await.unwrap();
    correct(&id);
    let pressed = place.steps.make_notes(&id, &place.button(&id)).await;
    assert_eq!(pressed, Ok(Pressed::Ran));
    assert_eq!(place.state(&id, Step::Notes), Some(Failed));
    place.steps.left().await.unwrap();
    assert_eq!(place.asked().len(), 3);
}

/// AC-21 (R-25): a service that never answers is waited for 10 minutes and no longer. Then the notes
/// have failed, and can be asked for again.
#[tokio::test(start_paused = true)]
async fn a_service_that_never_answers() {
    let place = Place::new("no-answer");
    let id = place.whole();
    *place.app.gate.lock().unwrap() = Some(Arc::new(Notify::new()));
    let mut run = std::pin::pin!(place.steps.after(&id));
    let just_before = Duration::from_secs(10 * 60 - 1);
    let early = tokio::time::timeout(just_before, run.as_mut()).await;
    assert!(early.is_err(), "it still waits");
    assert_eq!(place.asked(), ["groq"]);
    assert_eq!(place.state(&id, Step::Notes), Some(Running));
    let ended = tokio::time::timeout(Duration::from_secs(2), run).await;
    let error = ended.expect("it ends by itself").unwrap_err();
    assert_eq!(error.message, "groq did not answer in time");
    assert_eq!(place.asked(), ["groq"]);
    assert_eq!(place.state(&id, Step::Notes), Some(Failed));

    *place.app.gate.lock().unwrap() = None;
    let pressed = place.steps.make_notes(&id, &place.button(&id)).await;
    assert_eq!(pressed, Ok(Pressed::Ran));
    assert_eq!(place.state(&id, Step::Notes), Some(Done));
}

/// AC-38: notes that ran by themselves and were cut, by a crash or because their run was dropped
/// in a HyperMe that goes on, are made.
#[tokio::test(start_paused = true)]
async fn notes_that_were_cut_are_made() {
    for crash in [true, false] {
        let mut place = Place::new(&format!("cut-{crash}"));
        let id = place.whole();
        *place.app.gate.lock().unwrap() = Some(Arc::new(Notify::new()));
        let second = Duration::from_secs(1);
        let cut = tokio::time::timeout(second, place.steps.after(&id)).await;
        assert!(cut.is_err(), "it was still running");
        *place.app.gate.lock().unwrap() = None;
        if crash {
            place.relaunch();
        }
        place.steps.left().await.unwrap();
        assert_eq!(place.state(&id, Step::Notes), Some(Done), "crash: {crash}");
        assert_eq!(place.asked().len(), 2);
    }
}

/// AC-21: a second reading that fails or is cut does not lock the notes out when the first one has
/// the words. By themselves they wait while the sound is there to be read again; the press does not.
#[tokio::test]
async fn the_first_reading_is_enough_when_no_other_can_come() {
    for cut in [false, true] {
        let mut place = Place::new(&format!("first-{cut}"));
        let by_itself = place.whole();
        let pressed = place.meeting(Cloud, &[Step::Read]);
        place.reader.fails.store(true, Ordering::SeqCst);
        for id in [&by_itself, &pressed] {
            let begin = || {
                let run = place.store.begin(id, Step::Read, "s", "m", true, 1);
                run.unwrap().unwrap()
            };
            let first = [NewTurn {
                side: TurnSide::Me,
                start_ms: 0,
                end_ms: 1_000,
                words: REPORT.into(),
            }];
            let saved = place.store.save_reading(&begin(), "en-US", &[], &first);
            assert_eq!(saved, Ok(Saved::Yes));
            if cut {
                let _cut = begin();
            } else {
                assert_eq!(place.steps.read_again(id).await, Err(broken()));
            }
        }
        if cut {
            place.relaunch();
        }
        let button = place.button(&pressed);
        let press = place.steps.make_notes(&pressed, &button).await;
        assert_eq!(press, Ok(Pressed::Ran), "cut: {cut}");
        assert_eq!(place.asked().len(), 1);

        if !cut {
            place.steps.left().await.unwrap();
            assert_eq!(place.asked().len(), 1, "a reading can still be done");
        }
        assert!(place.store.remove_sound(&by_itself).unwrap());
        assert_eq!(place.state(&by_itself, Step::Read), Some(Failed));
        place.steps.left().await.unwrap();
        let state = place.state(&by_itself, Step::Notes);
        assert_eq!(state, Some(Done), "cut: {cut}");
        assert_eq!(place.asked().len(), 2);
    }
}

/// 1356 AC-3: sound that goes before anybody read it leaves nothing waiting for ever.
#[tokio::test]
async fn nothing_waits_for_sound_that_is_gone() {
    let place = Place::new("no-sound");
    let id = place.whole();
    assert!(place.store.remove_sound(&id).unwrap());
    place.steps.left().await.unwrap();
    for step in [Step::Read, Step::Notes] {
        assert_eq!(place.state(&id, step), Some(Failed), "{step:?}");
    }
    // One that was asking for the recognizer meanwhile does not say something else.
    place.store.say_not_read(&id, "no model").unwrap();
    assert!(place.not_read(&id).unwrap().contains("deleted"));
    assert_eq!(
        place.steps.read_again(&id).await,
        Ok(Pressed::NothingToRead)
    );
    assert!(place.store.left_to_do().unwrap().is_empty());
    assert!(place.asked().is_empty());
}

/// AC-21: a meeting deleted while its notes are written is in no other request, and nothing of it
/// comes back.
#[tokio::test]
async fn a_deletion_in_the_middle() {
    let place = Place::new("deleted");
    *place.app.answer.lock().unwrap() = Ok(LOST);
    let id = place.whole();
    let (store, of) = (place.store.clone(), id.clone());
    place.meanwhile(move || store.delete(&of, 9_000).unwrap());
    place.steps.after(&id).await.unwrap();
    assert_eq!(place.asked().len(), 1);
    assert_eq!(place.store.meeting(&id), Ok(None));
    assert!(place.store.items(&id).unwrap().is_empty());
    assert!(place.store.steps(&id).unwrap().is_empty());
}
