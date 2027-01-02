//! The card of Forget (spec 12, `forget.md`, section 7, AC-91 to AC-99): what it says before the yes, and
//! what is true after it. On a real history, folder, samples and to-dos. All invented.

mod kb_home;
mod kb_mac;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use hyperme_core::config::{FromQuestions, Retention};
use hyperme_core::samples::{SampleFacts, Samples};
use hyperme_core::schedule::Zone;
use hyperme_core::tasks::{NewTask, Source, TaskStore};
use hyperme_core::traits::{EditRecord, Error, History};
use hyperme_platform::forgetting::card::{self, Card, End, Part};
use hyperme_platform::forgetting::everywhere::{Item, Open, Places};
use hyperme_platform::history::{CommandOutcome, NewCommand, SqliteHistory};
use hyperme_platform::knowledge_page::{Held, Say, What, answer, open, take_back};
use hyperme_platform::learning::Home;
use hyperme_platform::questions::{self, look};
use hyperme_platform::sample_store::SampleStore;
use hyperme_platform::task_store::SqliteTaskStore;
use hyperme_platform::trace_store::{TraceSettings, TraceStore};
use kb_home::{files, no_byte_of};
use kb_mac::{Mac, mac};
use serde_json::{Value, json};
use time::macros::date;
use time::{UtcDateTime, UtcOffset};

const ANA: &str = "people/Ana Ruiz.md";
const ACME: &str = "organisations/Acme.md";
const FACT: &str = "runs the support team";
const ASKED: &str = "Now that Ana Ruiz has moved to support, who sells?";
const QUOTE: &str = "Ana Ruiz has moved to support";

/// The Mac and all that the app adds for Forget.
struct Desk {
    mac: Mac,
    /// In the file of History, which has a write-ahead log for it.
    _traces: TraceStore,
    samples: Mutex<SampleStore>,
    tasks: SqliteTaskStore,
    last: Mutex<Option<String>>,
    /// A command's card is on screen.
    command: AtomicBool,
    /// A command that comes after the first time it is asked.
    comes_late: AtomicBool,
    deep: AtomicBool,
    /// Before which look at History from now a dictation comes, what it says, and whether that was
    /// before the last one in memory went.
    spoken_in: AtomicI32,
    speaks: Mutex<String>,
    spoken_early: AtomicBool,
    /// How often the other places were opened, and what was said to be gone.
    opened: AtomicU32,
    took: Mutex<Vec<Duration>>,
    samples_took: Mutex<Vec<Duration>>,
    erased: Mutex<Vec<Item>>,
    /// What the cards and panels that are open say.
    says: Mutex<Vec<String>>,
    stopped: AtomicU32,
    /// No answer is being written and none begins.
    quiet: Arc<AtomicBool>,
    /// An answer does not end, and what comes while the others do.
    goes_on: AtomicBool,
    while_they_end: Mutex<Option<fn(&Desk)>>,
    /// How often the other places were opened with no answer about.
    opened_quiet: AtomicU32,
    /// What somebody else does in the folder once, just before the other places are open.
    meanwhile: Mutex<Option<fn(&Desk)>>,
}

impl Zone for Desk {
    fn offset_at(&self, at: UtcDateTime) -> UtcOffset {
        self.mac.offset_at(at)
    }
}

impl questions::App for Desk {
    type Model = Mac;
    fn on(&self) -> Option<FromQuestions> {
        self.mac.on()
    }
    fn model(&self, on: &FromQuestions) -> Option<Mac> {
        self.mac.model(on)
    }
    fn home(&self) -> Option<Home<'_>> {
        self.mac.home()
    }
    fn history<T>(
        &self,
        read: impl FnOnce(&SqliteHistory) -> Result<T, Error>,
    ) -> Result<T, String> {
        self.mac.history(read)
    }
    fn busy(&self) -> bool {
        self.mac.busy()
    }
    fn now(&self) -> UtcDateTime {
        self.mac.now()
    }
}

impl Open for Desk {
    fn places<T>(&self, work: impl FnOnce(&mut Places<'_>) -> T) -> Result<T, String> {
        self.opened.fetch_add(1, Relaxed);
        if self.quiet.load(Relaxed) {
            self.opened_quiet.fetch_add(1, Relaxed);
        }
        let does = self.meanwhile.lock().unwrap().take();
        if let Some(does) = does {
            does(self);
        }
        // Whoever is at the folder comes first (R-131).
        assert!(self.mac.0.turn.try_lock().is_err());
        assert!(self.mac.0.history.try_lock().is_ok());
        let mut samples = self.samples.lock().unwrap();
        let start = Instant::now();
        let done = work(&mut Places {
            samples: &mut samples,
            tasks: &self.tasks,
        });
        self.samples_took.lock().unwrap().push(start.elapsed());
        Ok(done)
    }

    fn history_and_last<T>(
        &self,
        work: impl FnOnce(&mut SqliteHistory, &mut Option<String>) -> T,
    ) -> Result<T, String> {
        if self.spoken_in.fetch_sub(1, Relaxed) == 1 {
            let says = self.speaks.lock().unwrap().clone();
            self.dictated(&says, 0);
            let early = self.last.lock().unwrap().is_some();
            self.spoken_early.store(early, Relaxed);
        }
        let mut history = self.mac.0.history.lock().unwrap();
        let start = Instant::now();
        let done = work(&mut history, &mut self.last.lock().unwrap());
        self.took.lock().unwrap().push(start.elapsed());
        Ok(done)
    }
}

impl card::App for Desk {
    fn in_the_way(&self) -> Option<&'static str> {
        let is = self.command.load(Relaxed);
        self.command
            .fetch_or(self.comes_late.load(Relaxed), Relaxed);
        is.then_some("Close the card of your last command first")
    }
    fn deep_projects(&self) -> bool {
        self.deep.load(Relaxed)
    }
    type Quiet = Quiet;
    fn no_answers(&self) -> Option<Quiet> {
        self.stopped.fetch_add(1, Relaxed);
        // What a dictation uses is free, however long the answers take (R-131).
        assert!(self.mac.0.history.try_lock().is_ok());
        assert!(self.samples.try_lock().is_ok());
        let does = self.while_they_end.lock().unwrap().take();
        if let Some(does) = does {
            does(self);
        }
        if self.goes_on.load(Relaxed) {
            return None;
        }
        self.quiet.store(true, Relaxed);
        Some(Quiet(self.quiet.clone()))
    }
    fn erased(&self, all: &[Item], has: &dyn Fn(&str) -> bool) {
        // What is on screen could be asked again.
        assert!(self.quiet.load(Relaxed));
        // It takes History's lock itself, so none is held.
        assert!(self.mac.0.history.try_lock().is_ok());
        self.says.lock().unwrap().retain(|said| !has(said));
        self.erased.lock().unwrap().extend_from_slice(all);
    }
}

struct Quiet(Arc<AtomicBool>);

impl Drop for Quiet {
    fn drop(&mut self) {
        self.0.store(false, Relaxed);
    }
}

fn desk() -> Desk {
    let mac = mac();
    let root = &mac.0.home.0;
    let settings = TraceSettings {
        keep: true,
        history: true,
        retention: Retention::Unlimited,
    };
    let history = root.join("history/history.sqlite3");
    Desk {
        _traces: TraceStore::open(&history, settings).unwrap(),
        samples: Mutex::new(SampleStore::open(&root.join("samples")).unwrap()),
        tasks: SqliteTaskStore::open(&root.join("hyperme.sqlite3")).unwrap(),
        last: Mutex::default(),
        command: AtomicBool::new(false),
        comes_late: AtomicBool::new(false),
        deep: AtomicBool::new(false),
        spoken_in: AtomicI32::new(0),
        speaks: Mutex::new(format!("so Ana {FACT}")),
        spoken_early: AtomicBool::new(false),
        opened: AtomicU32::new(0),
        took: Mutex::default(),
        samples_took: Mutex::default(),
        erased: Mutex::default(),
        says: Mutex::default(),
        stopped: AtomicU32::new(0),
        quiet: Arc::default(),
        goes_on: AtomicBool::new(false),
        while_they_end: Mutex::default(),
        opened_quiet: AtomicU32::new(0),
        meanwhile: Mutex::default(),
        mac,
    }
}

impl Desk {
    /// The longest that nobody could dictate, since it was asked last.
    fn longest(&self) -> Option<Duration> {
        std::mem::take(&mut *self.took.lock().unwrap())
            .into_iter()
            .max()
    }

    fn path(&self, page: &str) -> PathBuf {
        self.mac.0.home.0.join("kb").join(page)
    }

    fn add(&self, page: &str, text: &str) {
        let was = std::fs::read_to_string(self.path(page)).unwrap();
        std::fs::write(self.path(page), was + text).unwrap();
    }

    /// The user asks, the model writes these down, and the user keeps the first. Its id, and the
    /// question's.
    async fn learns(&self, held: &mut Held, facts: Vec<Value>) -> (String, i64) {
        self.learns_that(held, facts, FACT).await
    }

    async fn learns_that(&self, held: &mut Held, facts: Vec<Value>, words: &str) -> (String, i64) {
        *self.mac.0.says.lock().unwrap() = facts;
        let (_, question) = self.mac.asks(ASKED);
        look(&self.mac).await.unwrap();
        let page = open(&self.mac).unwrap();
        let row = page.waiting.iter().find(|row| row.seen.words == words);
        let did = answer(&self.mac, held, &row.unwrap().seen, &Say::Keep).unwrap();
        assert_eq!(did.what, What::Done);
        let learned = open(&self.mac).unwrap().learned;
        let row = learned.into_iter().find(|one| one.row.words == words);
        (row.unwrap().row.fact, question)
    }

    fn dictated(&self, text: &str, seconds: usize) -> i64 {
        let mut history = self.mac.0.history.lock().unwrap();
        let id = history.begin(Some("Notes")).unwrap();
        history.append(id, &vec![7; 24_000 * seconds]).unwrap();
        history.done(id, text, text, Some("en")).unwrap();
        id
    }

    fn command(&self, said: &str, field: &str) -> i64 {
        let command = NewCommand {
            history_id: None,
            said: Some(said.to_owned()),
            tool: "add_tasks".to_owned(),
            label: "Label".to_owned(),
            field: Some(field.to_owned()),
            fields: None,
            steps: None,
            class: "local".to_owned(),
            outcome: CommandOutcome::Done,
            link: None,
            undo: None,
            trace_key: None,
            retry_of: None,
            account: None,
        };
        self.mac.chats(|h| h.log_command(command))
    }

    async fn todo(&self, title: &str) -> i64 {
        let task = NewTask {
            title: title.to_owned(),
            notes: None,
            day: None,
            due: None,
            source: Source::HyperMe,
            blocked_by: Vec::new(),
            created_at: kb_mac::START,
            arrived_day: date!(2026 - 03 - 03),
            check_date: false,
        };
        self.tasks.add(task).await.unwrap()
    }

    /// Every file, by a number made of its bytes. Not SQLite's index of its log (`-shm`), where
    /// reading leaves a mark and no words are. The log of History is emptied first: its own thread does
    /// that some time after the start, and it must not fall between two looks.
    fn all(&self) -> std::collections::BTreeMap<String, u64> {
        let history = self.mac.0.home.0.join("history/history.sqlite3");
        let db = rusqlite::Connection::open(history).unwrap();
        let in_use = || {
            db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap()
                != 0
        };
        while in_use() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let all = files(&self.mac.0.home.0).into_iter();
        all.filter(|(path, _)| !path.ends_with("-shm"))
            .map(|(path, bytes)| {
                let mut number = DefaultHasher::new();
                bytes.hash(&mut number);
                (path, number.finish())
            })
            .collect()
    }
}

fn runs_support(more: Value) -> Value {
    let mut fact = json!({
        "sentence": FACT, "names": [], "sensitive": false, "piece": 1, "quote": QUOTE,
        "about": {"said": "Ana Ruiz", "whole": "Ana Ruiz", "other": ""},
    });
    let Value::Object(more) = more else { panic!() };
    fact.as_object_mut().unwrap().extend(more);
    fact
}

fn whats(parts: &[Part]) -> Vec<&str> {
    parts.iter().map(|part| &*part.what).collect()
}

#[track_caller]
fn part<'a>(parts: &'a [Part], what: &str) -> &'a Part {
    let part = parts.iter().find(|part| part.what == what);
    part.unwrap_or_else(|| panic!("no {what} in {:?}", whats(parts)))
}

fn choices(card: &Card) -> Vec<&str> {
    let all = card.choices.iter();
    all.map(|choice| &*choice.part.what).collect()
}

#[track_caller]
fn number_of(card: &Card, what: &str) -> usize {
    let mut all = card.choices.iter();
    all.position(|choice| choice.part.what == what).unwrap()
}

fn mode(path: &std::path::Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// AC-91 (R-123): something in every place, each with its words, its day, its sound and all that a tick
/// deletes. Making the card changes nothing, and it is made with the other places open once.
#[tokio::test]
async fn names_every_place() {
    let desk = desk();
    let sells = "- runs sales #role (2026-01-05) ^role000001\n";
    desk.add(ANA, sells);
    let mut held = Held::default();
    let more = json!({"kind": "role", "replaces": "role000001"});
    let (fact, _) = desk.learns(&mut held, vec![runs_support(more)]).await;
    let long = format!("{} Ana {FACT} {}", "one two ".repeat(60), "six ".repeat(60));
    let note = desk.dictated(&long, 120);
    let facts = SampleFacts {
        history_id: note,
        dictated_ms: kb_mac::START,
        ..SampleFacts::default()
    };
    let sound = std::fs::read(desk.mac.0.home.0.join(format!("history/audio/{note}.wav")));
    let gold = format!("Ana {FACT}");
    let sound = sound.unwrap();
    let saved = desk.samples.lock().unwrap().save(&facts, &sound, &gold);
    saved.unwrap();
    desk.command("add that", &format!("Tell Lee that Ana {FACT}"));
    desk.todo(&format!("Tell Lee that Ana {FACT}")).await;
    desk.add(
        ACME,
        "\n## Notes\n\nAna runs the support team, see the plan\n",
    );
    std::fs::write(desk.path("shopping.txt"), "oat milk").unwrap();
    std::fs::write(desk.path("people/photo.png"), "oat milk").unwrap();

    let before = desk.all();
    desk.opened.store(0, Relaxed);
    let card = card::open(&desk, &mut held, &fact).unwrap();
    assert_eq!(desk.opened.load(Relaxed), 1);
    assert_eq!(desk.all(), before);
    assert_eq!(
        (&*card.words, &*card.page, card.again),
        (FACT, "Ana Ruiz", false)
    );
    assert_eq!(whats(&card.goes), ["On the page of Ana Ruiz"]);
    assert_eq!(card.goes[0].words, [FACT]);
    let mut all = choices(&card);
    all.sort_unstable();
    assert_eq!(
        all,
        [
            "The whole dictation, 2 min, with its sound",
            "The whole question and its answer",
            "The whole sample of ground truth, 2 min, with its sound",
            "To-do",
            "What you said to a command, and what it did",
        ]
    );
    for choice in &card.choices {
        assert_eq!(choice.part.day.as_deref(), Some("2026-03-03"));
        assert!(!choice.part.words.is_empty());
    }
    let dictation = &card.choices[number_of(&card, "The whole dictation, 2 min, with its sound")];
    let extract = &dictation.part.words[0];
    assert!(extract.starts_with("… ") && extract.ends_with(" …") && extract.contains(FACT));
    assert!(extract.len() < 160, "{extract}");
    assert_eq!(dictation.all.as_deref(), Some(&*long));
    assert_eq!(card.choices[number_of(&card, "To-do")].all, None);

    let own = part(&card.stays, "On the page of Acme");
    assert_eq!(own.words, ["Ana runs the support team, see the plan"]);
    let replaced = part(&card.stays, "What it replaced, in History");
    assert_eq!(replaced.words, ["runs sales"]);
    let others = part(&card.stays, "Files HyperMe did not look in");
    assert_eq!(others.words, ["people/photo.png", "shopping.txt"]);
    // Its chat is one of the choices, so it is not said to stay.
    assert!(!whats(&card.stays).contains(&"The chat it came from"));
}

/// AC-91: the chat it came from is named when it stays, and not once it is gone.
#[tokio::test]
async fn names_its_source() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, question) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let chat = desk.mac.chats(|h| h.threads(None, 1))[0].id;
    let (_, other) = desk.mac.ask(Some(chat), "What is a good first week?");
    desk.mac.chats(|h| h.delete_turn(question));
    let card = card::open(&desk, &mut held, &fact).unwrap();
    assert!(card.choices.is_empty());
    let source = part(&card.stays, "The chat it came from");
    assert_eq!(source.day.as_deref(), Some("2026-03-03"));
    desk.mac.chats(|h| h.delete_turn(other));
    let card = card::open(&desk, &mut held, &fact).unwrap();
    assert!(!whats(&card.stays).contains(&"The chat it came from"));
}

/// AC-91: of an edit by voice, "Show all" has the text before it and what was asked, which go too.
#[tokio::test]
async fn an_edit_is_shown_whole() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let result = format!("Ana {FACT}");
    let edit = EditRecord {
        result: &result,
        transcript: "make it short",
        language: Some("en"),
        instruction: "make it short",
        original: "Ana has been with us for long",
    };
    let mut history = desk.mac.0.history.lock().unwrap();
    let id = history.begin(Some("Notes")).unwrap();
    history.edited(id, &edit).unwrap();
    drop(history);
    let card = card::open(&desk, &mut held, &fact).unwrap();
    let edit = &card.choices[number_of(&card, "The whole dictation, with its sound")];
    let all = edit.all.as_deref().unwrap();
    assert_eq!(
        all,
        format!("{result}\n\nmake it short\n\nAna has been with us for long")
    );
}

/// AC-92 (R-124).
#[tokio::test]
async fn claude_code_threads() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let card = card::open(&desk, &mut held, &fact).unwrap();
    assert_eq!(card.out_of_reach.len(), 1);
    assert!(card.out_of_reach[0].ends_with("may have left in Claude Code."));
    desk.deep.store(true, Relaxed);
    let card = card::open(&desk, &mut held, &fact).unwrap();
    assert!(card.out_of_reach[0].ends_with("old copies of a sync service."));
    assert!(card.out_of_reach[1].starts_with("Threads of your deep tasks that Claude Code kept."));
}

/// AC-93 (R-126).
#[tokio::test]
async fn only_what_was_shown() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let first = card::open(&desk, &mut held, &fact).unwrap();
    desk.dictated(&format!("so Ana {FACT}"), 1);
    let before = desk.all();
    let End::Again(second) = card::yes(&desk, &mut held, first.number, &[0]).unwrap() else {
        panic!("it was not as shown");
    };
    assert!(second.again && second.number != first.number);
    assert_eq!(second.choices.len(), first.choices.len() + 1);
    // The number of the card before, and one that was never offered.
    card::yes(&desk, &mut held, first.number, &[]).unwrap_err();
    card::yes(&desk, &mut held, second.number, &[9]).unwrap_err();
    let third = card::open(&desk, &mut held, &fact).unwrap();
    card::close(&mut held);
    card::yes(&desk, &mut held, third.number, &[]).unwrap_err();
    let fourth = card::open(&desk, &mut held, &fact).unwrap();
    held.clear();
    card::yes(&desk, &mut held, fourth.number, &[]).unwrap_err();
    assert_eq!(desk.all(), before);
    assert!(desk.erased.lock().unwrap().is_empty());
}

/// AC-95 (R-127, R-128): a page that cannot be written, and then the line taken away by hand.
#[tokio::test]
async fn what_a_stop_left() {
    for by_hand in [false, true] {
        let desk = desk();
        let mut held = Held::default();
        let (fact, question) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
        desk.mac.chats(|h| h.delete_turn(question));
        let card = card::open(&desk, &mut held, &fact).unwrap();
        assert!(card.choices.is_empty());
        mode(&desk.path("people"), 0o500);
        let end = card::yes(&desk, &mut held, card.number, &[]).unwrap();
        let still = open(&desk.mac).unwrap().not_gone;
        mode(&desk.path("people"), 0o700);
        let End::NotAll {
            pages,
            again,
            still: also,
            may,
        } = end
        else {
            panic!("the page could not be written");
        };
        // Its own line there is said once, and the log was rightly not cut.
        assert!(whats(&also).is_empty(), "{also:?}");
        assert!(may.is_empty(), "{may:?}");
        assert_eq!(whats(&pages), ["The page of Ana Ruiz"]);
        assert_eq!((&*pages[0].words, again), (&[FACT.to_owned()][..], true));
        assert_eq!(still.len(), 1);
        assert_eq!(
            (still[0].page.as_deref(), still[0].again),
            (Some("Ana Ruiz"), true)
        );

        if by_hand {
            let text = std::fs::read_to_string(desk.path(ANA)).unwrap();
            let left = text.lines().filter(|line| !line.contains(FACT));
            let left: String = left.map(|line| format!("{line}\n")).collect();
            std::fs::write(desk.path(ANA), left).unwrap();
        } else {
            let card = card::open(&desk, &mut held, &fact).unwrap();
            let end = card::yes(&desk, &mut held, card.number, &[]).unwrap();
            assert!(end == End::Forgotten, "{end:?}");
        }
        assert!(open(&desk.mac).unwrap().not_gone.is_empty());
        no_byte_of(&desk.mac.0.home, FACT);
        no_byte_of(&desk.mac.0.home, QUOTE);
    }
}

/// AC-95: a page that cannot be read may have it, so the log is not cut and the user is told.
#[tokio::test]
async fn a_page_that_cannot_be_read_later() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let card = card::open(&desk, &mut held, &fact).unwrap();
    mode(&desk.path("people"), 0o500);
    card::yes(&desk, &mut held, card.number, &[]).unwrap();
    mode(&desk.path("people"), 0o700);
    mode(&desk.path(ANA), 0o000);
    let still = open(&desk.mac).unwrap().not_gone;
    mode(&desk.path(ANA), 0o600);
    assert_eq!(still.len(), 1);
    assert_eq!(still[0].page.as_deref(), Some("Ana Ruiz"));
}

/// AC-97 (R-130): nothing the page or the app holds in memory brings it back.
#[tokio::test]
async fn no_way_back() {
    let desk = desk();
    let mut held = Held::default();
    let facts = vec![runs_support(json!({}))];
    let (fact, _) = desk.learns(&mut held, facts.clone()).await;
    // The same again, waiting, and discarded.
    desk.mac.0.home.store();
    let other = json!({"sentence": "works from Leeds", "quote": QUOTE});
    *desk.mac.0.says.lock().unwrap() = vec![runs_support(other)];
    desk.mac.asks(ASKED);
    look(&desk.mac).await.unwrap();
    let page = open(&desk.mac).unwrap();
    let undo = answer(&desk.mac, &mut held, &page.waiting[0].seen, &Say::Discard);
    let undo = undo.unwrap().undo.unwrap();
    let spoken = format!("Hyper, remember that Ana {FACT}");
    *desk.last.lock().unwrap() = Some(spoken.clone());
    // On screen: the question, its answer, and one that has nothing of it.
    let says = [
        ASKED.to_owned(),
        format!("Ana {FACT}."),
        "Who sells?".into(),
    ];
    *desk.says.lock().unwrap() = says.to_vec();

    let card = card::open(&desk, &mut held, &fact).unwrap();
    desk.command.store(true, Relaxed);
    let before = desk.all();
    let no = card::yes(&desk, &mut held, card.number, &[]).unwrap_err();
    assert_eq!(no.why, "Close the card of your last command first");
    assert_eq!(desk.all(), before);
    assert_eq!(desk.last.lock().unwrap().as_deref(), Some(&*spoken));
    assert_eq!(*desk.says.lock().unwrap(), says);

    // So it is when the command comes while the yes waits for its turn.
    desk.command.store(false, Relaxed);
    desk.comes_late.store(true, Relaxed);
    let no = card::yes(&desk, &mut held, card.number, &[]).unwrap_err();
    assert_eq!(no.why, "Close the card of your last command first");
    assert_eq!(desk.all(), before);

    // The same card, once the other one is closed.
    desk.comes_late.store(false, Relaxed);
    desk.command.store(false, Relaxed);
    let all: Vec<_> = (0..card.choices.len()).collect();
    let end = card::yes(&desk, &mut held, card.number, &all).unwrap();
    assert!(end == End::Forgotten, "{end:?}");
    assert_eq!(*desk.last.lock().unwrap(), None);
    assert_eq!(*desk.says.lock().unwrap(), says[2..]);
    assert_eq!(desk.stopped.load(Relaxed), 1);
    assert_eq!(desk.erased.lock().unwrap().len(), card.choices.len());
    let back = take_back(&desk.mac, &mut held, undo);
    assert!(back.is_err() || back.unwrap().what != What::Done);
    no_byte_of(&desk.mac.0.home, FACT);
    no_byte_of(&desk.mac.0.home, QUOTE);
    assert!(open(&desk.mac).unwrap().waiting.is_empty());
}

/// AC-93 and AC-99: History is let go of between its rows, and a dictation with the words that comes at
/// any moment of the look is seen before anything goes.
#[tokio::test]
async fn a_dictation_in_the_middle() {
    let (mut early, mut late) = (0, 0);
    for n in 1.. {
        let desk = desk();
        let mut held = Held::default();
        let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
        *desk.last.lock().unwrap() = Some(format!("Ana {FACT}"));
        let card = card::open(&desk, &mut held, &fact).unwrap();
        desk.spoken_in.store(n, Relaxed);
        let all: Vec<_> = (0..card.choices.len()).collect();
        let end = card::yes(&desk, &mut held, card.number, &all).unwrap();
        if desk.spoken_in.load(Relaxed) > 0 {
            break;
        }
        if desk.spoken_early.load(Relaxed) {
            early += 1;
            let End::Again(new) = end else {
                panic!("{n}: it went on");
            };
            assert_eq!(new.choices.len(), card.choices.len() + 1);
            assert!(desk.last.lock().unwrap().is_some());
            assert!(
                std::fs::read_to_string(desk.path(ANA))
                    .unwrap()
                    .contains(FACT)
            );
            assert!(desk.erased.lock().unwrap().is_empty());
        } else {
            late += 1;
            assert!(end == End::Forgotten, "{n}: {end:?}");
        }
    }
    assert!(early > 2 && late > 0, "{early} {late}");

    // One without the words does not stop it: it looks again.
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    *desk.last.lock().unwrap() = Some(format!("Ana {FACT}"));
    let card = card::open(&desk, &mut held, &fact).unwrap();
    "Buy oat milk".clone_into(&mut desk.speaks.lock().unwrap());
    desk.spoken_in.store(3, Relaxed);
    let all: Vec<_> = (0..card.choices.len()).collect();
    let end = card::yes(&desk, &mut held, card.number, &all).unwrap();
    assert!(desk.spoken_early.load(Relaxed));
    assert!(end == End::Forgotten, "{end:?}");
    // Two looks, after the card's, and the log of the to-dos.
    assert_eq!(desk.opened.load(Relaxed), 4);
}

/// AC-96: what was deleted is in the log of History's file while someone reads it. Then it is not
/// finished, the fact is still there, and it can be asked for again.
#[tokio::test]
async fn a_log_that_is_in_use() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    desk.dictated(&format!("so Ana {FACT}"), 1);
    let reader =
        rusqlite::Connection::open(desk.mac.0.home.0.join("history/history.sqlite3")).unwrap();
    reader
        .execute_batch("BEGIN; SELECT count(*) FROM dictations;")
        .unwrap();
    let card = card::open(&desk, &mut held, &fact).unwrap();
    let all: Vec<_> = (0..card.choices.len()).collect();
    let end = card::yes(&desk, &mut held, card.number, &all).unwrap();
    let End::Halfway {
        why, gone, learned, ..
    } = end
    else {
        panic!("{end:?}");
    };
    assert!(why.contains("old copies"), "{why}");
    // They are not gone for good yet.
    assert_eq!((gone.len(), learned), (0, Some(true)));
    assert_eq!(desk.erased.lock().unwrap().len(), all.len());

    reader.execute_batch("COMMIT").unwrap();
    let card = card::open(&desk, &mut held, &fact).unwrap();
    assert!(card.choices.is_empty());
    let end = card::yes(&desk, &mut held, card.number, &[]).unwrap();
    assert!(end == End::Forgotten, "{end:?}");
    no_byte_of(&desk.mac.0.home, FACT);
    no_byte_of(&desk.mac.0.home, QUOTE);
}

/// AC-97 (R-130): an answer that is being written is stopped, whatever was ticked.
#[tokio::test]
async fn an_answer_in_any_chat_stops() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let card = card::open(&desk, &mut held, &fact).unwrap();
    assert_eq!(desk.stopped.load(Relaxed), 0);
    let before = desk.opened.load(Relaxed);
    card::yes(&desk, &mut held, card.number, &[]).unwrap();
    assert_eq!(desk.stopped.load(Relaxed), 1);
    // None came back while it looked and erased, and then Chat answers again.
    let opened = desk.opened.load(Relaxed) - before;
    assert!(opened > 0);
    assert_eq!(desk.opened_quiet.load(Relaxed), opened);
    assert!(!desk.quiet.load(Relaxed));
}

/// AC-97 (R-130): a command's card that comes while the answers end is seen, and nothing goes.
#[tokio::test]
async fn a_command_while_the_answers_end() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let card = card::open(&desk, &mut held, &fact).unwrap();
    let before = desk.all();
    *desk.while_they_end.lock().unwrap() = Some(|desk| desk.command.store(true, Relaxed));
    let no = card::yes(&desk, &mut held, card.number, &[]).unwrap_err();
    assert_eq!(no.why, "Close the card of your last command first");
    assert_eq!(desk.all(), before);
    assert!(!desk.quiet.load(Relaxed));

    desk.command.store(false, Relaxed);
    let end = card::yes(&desk, &mut held, card.number, &[]).unwrap();
    assert!(matches!(end, End::Still { .. }), "{end:?}");
}

/// AC-97 (R-130): with an answer that does not end nothing goes, and the same card can be pressed again.
#[tokio::test]
async fn an_answer_that_does_not_end() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let card = card::open(&desk, &mut held, &fact).unwrap();
    let (before, opened) = (desk.all(), desk.opened.load(Relaxed));
    desk.goes_on.store(true, Relaxed);
    let no = card::yes(&desk, &mut held, card.number, &[]).unwrap_err();
    assert_eq!(
        no.why,
        "Your knowledge is changing right now. Try again in a moment."
    );
    assert!(!no.by_hand);
    assert_eq!(desk.all(), before);
    assert_eq!(desk.opened.load(Relaxed), opened);

    desk.goes_on.store(false, Relaxed);
    let all: Vec<_> = (0..card.choices.len()).collect();
    let end = card::yes(&desk, &mut held, card.number, &all).unwrap();
    assert!(end == End::Forgotten, "{end:?}");
}

/// AC-99 (R-131): a dictation that comes and ends while the answers do is kept, and seen before anything
/// goes.
#[tokio::test]
async fn a_dictation_while_the_answers_end() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let card = card::open(&desk, &mut held, &fact).unwrap();
    *desk.while_they_end.lock().unwrap() = Some(|desk| {
        desk.dictated(&format!("so Ana {FACT}"), 0);
    });
    let all: Vec<_> = (0..card.choices.len()).collect();
    let end = card::yes(&desk, &mut held, card.number, &all).unwrap();
    let End::Again(new) = end else {
        panic!("it went on: {end:?}");
    };
    assert_eq!(new.choices.len(), card.choices.len() + 1);
    assert!(!desk.quiet.load(Relaxed));
}

/// AC-98 (R-127): a box left empty, and one of three that cannot be deleted.
#[tokio::test]
async fn says_what_is_left() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let note = desk.dictated(&format!("so Ana {FACT}"), 1);
    desk.todo(&format!("Tell Lee that Ana {FACT}")).await;
    let card = card::open(&desk, &mut held, &fact).unwrap();
    let chat = number_of(&card, "The whole question and its answer");
    let dictation = number_of(&card, "The whole dictation, 1 s, with its sound");
    let todo = number_of(&card, "To-do");
    assert!(chat < dictation && dictation < todo);

    let audio = desk.mac.0.home.0.join("history/audio");
    mode(&audio, 0o500);
    let end = card::yes(&desk, &mut held, card.number, &[chat, dictation, todo]);
    mode(&audio, 0o700);
    let End::Halfway {
        gone,
        left,
        learned,
        ..
    } = end.unwrap()
    else {
        panic!("a sound could not be deleted");
    };
    assert_eq!(whats(&gone), ["1 chat"]);
    let question = desk.mac.0.home.0.join("history/history.sqlite3-wal");
    assert_eq!(std::fs::metadata(question).unwrap().len(), 0);
    assert_eq!(whats(&left), ["1 dictation with its sound", "1 to-do"]);
    assert_eq!(learned, Some(true));
    assert_eq!(desk.erased.lock().unwrap().len(), 1);

    let card = card::open(&desk, &mut held, &fact).unwrap();
    let todo = number_of(&card, "To-do");
    let end = card::yes(&desk, &mut held, card.number, &[todo, todo]).unwrap();
    let End::Still { parts, may, short } = end else {
        panic!("{end:?}");
    };
    assert_eq!(whats(&parts), ["1 dictation with its sound"]);
    assert!(may.is_empty(), "{may:?}");
    assert_eq!(
        (parts[0].day.as_deref(), short),
        (Some("2026-03-03"), false)
    );
    assert!(desk.mac.chats(|h| h.item(note)).is_some());
}

/// R-129: a page in the way is named, and there is no card.
#[tokio::test]
async fn a_page_in_the_way() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    mode(&desk.path(ACME), 0o000);
    let no = card::open(&desk, &mut held, &fact).unwrap_err();
    mode(&desk.path(ACME), 0o600);
    assert_eq!(no.why, "Not forgotten: Acme cannot be read");
    assert!(no.by_hand);
    let no = card::open(&desk, &mut held, "nobody0000").unwrap_err();
    assert!(!no.by_hand);
}

/// AC-99 (R-131), measured: how long the other places are open, and so nobody can dictate, with 2,000
/// pages and a full History. By hand: it says its times and holds none.
#[tokio::test]
#[ignore = "a measurement"]
async fn history_is_free() {
    const RUNS: usize = 20;
    let desk = desk();
    let mut held = Held::default();
    // A heavy user's: 10,000 dictations, 2,000 commands, 1,000 questions, 300 samples and the traces,
    // 50,000 spans, all from before learning was on.
    let line = "some words of the day ".repeat(20);
    let history = desk.mac.0.home.0.join("history/history.sqlite3");
    let sql = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10000)
        INSERT INTO dictations (started_ms, finished_ms, app, language, text, transcript, first_text, state)
        SELECT ?2 + i, ?2 + i, 'Notes', 'en', i || ' ' || ?1, i || ' ' || ?1, i || ' ' || ?1, 'done' FROM n;
        WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
        INSERT INTO command_log (started_ms, said, tool, label, field, class, outcome, fields, search)
        SELECT ?2 + i, i || ' ' || ?1, 'add_tasks', 'Task', ?1, 'local', 'done', ?1, ?1 FROM n;
        WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000)
        INSERT INTO chat_turns (thread_id, asked_ms, question, answer, state)
        SELECT 900000 + i, ?2 + i, i || ' ' || ?1, ?1 || ?1 || ?1 || ?1, 'answered' FROM n;";
    let db = rusqlite::Connection::open(&history).unwrap();
    db.execute_batch(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000)
         INSERT INTO trace (id, kind, started_ms, duration_us, outcome) SELECT i, 'dictation', i, 1, 'ok' FROM n;
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10)
         INSERT INTO span (trace_id, idx, name, start_us, duration_us, fields, events)
         SELECT id, i, 'cleanup', 1, 1, '{\"model\":\"invented\",\"ms\":120}', '[]' FROM trace, n;",
    )
    .unwrap();
    for one in sql
        .split_inclusive(';')
        .filter(|one| !one.trim().is_empty())
    {
        db.execute(one, rusqlite::params![line, kb_mac::START - kb_mac::DAY])
            .unwrap();
    }
    for n in 0..300 {
        let facts = SampleFacts {
            history_id: n,
            dictated_ms: kb_mac::START + n,
            ..SampleFacts::default()
        };
        let mut samples = desk.samples.lock().unwrap();
        samples
            .save(&facts, &[7; 48_000], &format!("{n} {line}"))
            .unwrap();
    }

    let (mut looks, mut yeses) = (Vec::new(), Vec::new());
    for n in 0..RUNS {
        // Another each time: what was forgotten is not learned again.
        let team = char::from(b'a' + u8::try_from(n).unwrap())
            .to_string()
            .repeat(6);
        let words = format!("runs the {team} team");
        let facts = vec![runs_support(json!({ "sentence": words }))];
        let (fact, _) = desk.learns_that(&mut held, facts, &words).await;
        desk.dictated(&format!("Ana {words}"), 10);
        let card = card::open(&desk, &mut held, &fact).unwrap();
        looks.extend(desk.longest());
        let all: Vec<_> = (0..card.choices.len()).collect();
        let start = Instant::now();
        let end = card::yes(&desk, &mut held, card.number, &all).unwrap();
        // All of it, which a question typed meanwhile waits for.
        let whole = start.elapsed();
        assert!(matches!(end, End::Forgotten | End::Still { .. }), "{end:?}");
        yeses.extend(desk.longest());
        println!(
            "{n}: {:?} {:?}, the whole yes {whole:?}",
            looks[n], yeses[n]
        );
    }
    let there: i64 = db
        .query_row("SELECT count(*) FROM dictations", [], |row| row.get(0))
        .unwrap();
    println!("{there} dictations in History");
    let spans: i64 = db
        .query_row("SELECT count(*) FROM span", [], |row| row.get(0))
        .unwrap();
    println!("{spans} spans");
    let samples = std::mem::take(&mut *desk.samples_took.lock().unwrap());
    println!("the samples: at most {:?}", samples.iter().max());
    for (what, mut took) in [("card", looks), ("yes", yeses)] {
        assert_eq!(took.len(), RUNS);
        took.sort_unstable();
        let (middle, most) = (took[RUNS / 2], took[RUNS * 9 / 10 - 1]);
        println!(
            "{what}: median {middle:?}, 90th {most:?}, longest {:?}",
            took[RUNS - 1]
        );
    }
}

fn parts_of(end: End) -> Vec<Part> {
    match end {
        End::Still { parts, .. } => parts,
        other => panic!("{other:?}"),
    }
}

/// AC-8, R-18: a page named with the words, and the name of such a page in the log's list of what could not
/// be written, are said to stay, before the yes and after it.
#[tokio::test]
async fn a_name_with_the_words() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let page = "---\nid: who\ntype: context\n---\n# Who\n";
    std::fs::write(desk.path(&format!("contexts/Ana {FACT}.md")), page).unwrap();
    desk.add(
        ".hyperme/log.jsonl",
        "{\"done\":\"c0\",\"left\":[\"contexts/Who runs the support team now.md\"]}\n",
    );
    let card = card::open(&desk, &mut held, &fact).unwrap();
    let named = format!("Ana {FACT}");
    assert_eq!(
        part(&card.stays, &format!("On the page of {named}")).words,
        [&*named]
    );
    let log = part(&card.stays, "HyperMe’s own log");
    assert_eq!(log.words, ["Who runs the support team now"]);
    let parts = parts_of(card::yes(&desk, &mut held, card.number, &[]).unwrap());
    part(&parts, &format!("The page of {named}"));
    part(&parts, "HyperMe’s own log");
}

/// AC-8, R-18: words that come to a page or to the log after the last look and before the erasing are said
/// to stay. A page that cannot be read by then may have them, and is never said to have them (R-127).
#[tokio::test]
async fn words_that_come_during_the_yes() {
    type Comes = fn(&Desk);
    let all: [(&str, Comes); 3] = [
        ("The page of Acme", |desk| {
            desk.add(ACME, "\nAna runs the support team, they say\n");
        }),
        ("HyperMe’s own log", |desk| {
            let said = json!({ "fact": "another001", "said": format!("Ana {FACT}") });
            let change = json!({ "change": { "id": "c9", "at": "2026", "details": [said] } });
            desk.add(
                ".hyperme/log.jsonl",
                &format!("{change}\n{{\"done\":\"c9\",\"left\":[]}}\n"),
            );
        }),
        ("The page of New", |desk| {
            std::fs::write(desk.path("people/New.md"), b"\xff\xfe").unwrap();
        }),
    ];
    for (what, comes) in all {
        let desk = desk();
        let mut held = Held::default();
        let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
        let card = card::open(&desk, &mut held, &fact).unwrap();
        assert!(!whats(&card.stays).contains(&what.replace("The", "On the").as_str()));
        *desk.meanwhile.lock().unwrap() = Some(comes);
        let end = card::yes(&desk, &mut held, card.number, &[]).unwrap();
        let (known, may) = match &end {
            End::Still { parts, may, .. } => (whats(parts), whats(may)),
            End::NotAll {
                pages, still, may, ..
            } => ([whats(pages), whats(still)].concat(), whats(may)),
            _ => panic!("{what}: {end:?}"),
        };
        let unread = what == "The page of New";
        assert_eq!(known.contains(&what), !unread, "{what}: {end:?}");
        assert_eq!(may.contains(&what), unread, "{what}: {end:?}");
    }
}

/// R-127: two pages that cannot be read by the time of the erasing. The card said that one had a copy of the
/// fact, so it still has it. Nobody knows of the other, so it only may.
#[tokio::test]
async fn a_page_that_had_a_copy_and_one_that_nobody_read() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let ana = std::fs::read_to_string(desk.path(ANA)).unwrap();
    let line = ana.lines().find(|line| line.contains(FACT)).unwrap();
    desk.add(ACME, &format!("\n### From other pages\n\n{line}\n"));
    let card = card::open(&desk, &mut held, &fact).unwrap();
    part(&card.goes, "On the page of Acme");
    *desk.meanwhile.lock().unwrap() = Some(|desk| {
        for path in [ACME, "people/New.md"] {
            std::fs::write(desk.path(path), b"\xff\xfe").unwrap();
        }
    });
    let end = card::yes(&desk, &mut held, card.number, &[]).unwrap();
    let End::NotAll { pages, may, .. } = end else {
        panic!("{end:?}");
    };
    // Its own page is the last that loses it, so that it can be asked for again.
    assert_eq!(whats(&pages), ["The page of Ana Ruiz", "The page of Acme"]);
    assert_eq!(whats(&may), ["The page of New"]);
}

/// AC-8, R-18: a page with the words, the user's own or a copy of the fact, that leaves the folder after the
/// last look is said too: it may come back with them.
#[tokio::test]
async fn a_page_that_leaves_during_the_yes() {
    for copy in [false, true] {
        let desk = desk();
        let mut held = Held::default();
        let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
        if copy {
            let ana = std::fs::read_to_string(desk.path(ANA)).unwrap();
            let line = ana.lines().find(|line| line.contains(FACT)).unwrap();
            desk.add(ACME, &format!("\n### From other pages\n\n{line}\n"));
        } else {
            desk.add(ACME, "\nAna runs the support team, they say\n");
        }
        let card = card::open(&desk, &mut held, &fact).unwrap();
        let said = if copy { &card.goes } else { &card.stays };
        part(said, "On the page of Acme");
        *desk.meanwhile.lock().unwrap() = Some(|desk| {
            std::fs::remove_file(desk.path(ACME)).unwrap();
        });
        let parts = parts_of(card::yes(&desk, &mut held, card.number, &[]).unwrap());
        part(&parts, "The page of Acme, if it comes back");
    }
}

/// AC-8, R-18: a temporary file that a stop left and that cannot be removed may have the words, so it is never
/// "Forgotten" with one there, wherever it is.
#[tokio::test]
async fn a_temporary_file_that_stays() {
    for left in [
        ".hyperme/.log.jsonl.abcdefghij.tmp",
        "people/.Ana Ruiz.md.abcdefghij.tmp",
    ] {
        let desk = desk();
        let mut held = Held::default();
        let (fact, _) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
        // A folder is not removed as a file is.
        std::fs::create_dir(desk.path(left)).unwrap();
        let card = card::open(&desk, &mut held, &fact).unwrap();
        let what = "A temporary file of HyperMe’s that could not be removed";
        assert_eq!(part(&card.stays, what).words, ["It may have these words."]);
        let end = card::yes(&desk, &mut held, card.number, &[]).unwrap();
        let End::Still { parts, may, .. } = end else {
            panic!("{end:?}");
        };
        // The question it came from was not ticked, and is known to have them.
        assert_eq!(whats(&parts), ["1 chat"]);
        assert_eq!(whats(&may), [what]);
    }
}

/// R-127: the chat it came from is there, and its question is not: nobody knows that the chat has the words.
#[tokio::test]
async fn its_source_may_have_the_words() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, question) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    let chat = desk.mac.chats(|h| h.threads(None, 1))[0].id;
    desk.mac.ask(Some(chat), "What is a good first week?");
    desk.mac.chats(|h| h.delete_turn(question));
    let card = card::open(&desk, &mut held, &fact).unwrap();
    let end = card::yes(&desk, &mut held, card.number, &[]).unwrap();
    let End::Still { parts, may, .. } = end else {
        panic!("{end:?}");
    };
    assert!(parts.is_empty(), "{parts:?}");
    assert_eq!(whats(&may), ["The chat it came from"]);
}

/// R-127, R-128: a fact that is gone from its page, and a page that cannot be read: the log is not cut, so it
/// has the words, and that page only may have them.
#[tokio::test]
async fn the_log_stays_with_a_page_that_cannot_be_read() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, question) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    desk.mac.chats(|h| h.delete_turn(question));
    let ana = std::fs::read_to_string(desk.path(ANA)).unwrap();
    let kept = ana.lines().filter(|line| !line.contains(FACT));
    let kept: String = kept.map(|line| format!("{line}\n")).collect();
    std::fs::write(desk.path(ANA), kept).unwrap();
    open(&desk.mac).unwrap();
    let card = card::open(&desk, &mut held, &fact).unwrap();
    *desk.meanwhile.lock().unwrap() = Some(|desk| {
        std::fs::write(desk.path("people/New.md"), b"\xff\xfe").unwrap();
    });
    let end = card::yes(&desk, &mut held, card.number, &[]).unwrap();
    let End::NotAll {
        pages,
        again,
        still,
        may,
    } = end
    else {
        panic!("{end:?}");
    };
    assert!(pages.is_empty(), "{pages:?}");
    // It is not in Learned any more, so it cannot be looked at again.
    assert!(!again);
    assert_eq!(whats(&still), ["HyperMe’s own log"]);
    assert_eq!(whats(&may), ["The page of New"]);
    let log = std::fs::read_to_string(desk.path(".hyperme/log.jsonl")).unwrap();
    assert!(log.contains(FACT));
}

/// R-127: a recording whose text is gone and one that was not written whole may have the words. A text in the
/// same folder that was cut short, and has them, is known to.
#[tokio::test]
async fn recordings_that_nobody_can_read() {
    for cut in [false, true] {
        let desk = desk();
        let mut held = Held::default();
        let (fact, question) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
        desk.mac.chats(|h| h.delete_turn(question));
        let dir = desk.mac.0.home.0.join("samples");
        std::fs::create_dir_all(&dir).unwrap();
        // One with the words and one without its text, which the sheet says in the same words.
        std::fs::write(
            dir.join("gold.json"),
            json!({ "en-h8": format!("Ana {FACT}") }).to_string(),
        )
        .unwrap();
        for name in ["en-h8.wav", "es-h900.wav"] {
            std::fs::write(dir.join(name), "RIFF sound").unwrap();
        }
        std::fs::write(dir.join(".en-h7.wav.abcdefghij.tmp"), "RIFF").unwrap();
        if cut {
            let text = format!(r#"{{"en-h7": "Ana {FACT}\nand"#);
            std::fs::write(dir.join(".gold.json.abcdefghij.tmp"), text).unwrap();
        }
        let card = card::open(&desk, &mut held, &fact).unwrap();
        let end = card::yes(&desk, &mut held, card.number, &[]).unwrap();
        let End::Still { parts, may, .. } = end else {
            panic!("{end:?}");
        };
        let folder = "The ground truth folder";
        assert_eq!(whats(&parts).len(), if cut { 2 } else { 1 });
        assert!(whats(&parts)[0].contains("ground truth with"));
        assert_eq!(whats(&parts).contains(&folder), cut);
        assert_eq!(whats(&may).contains(&folder), !cut, "{:?}", whats(&may));
        let sound = whats(&may)
            .iter()
            .filter(|what| what.contains("ground truth with"))
            .count();
        assert_eq!((sound, may.len()), (1, if cut { 1 } else { 2 }));
    }
}

/// R-127, R-128: the fact's own page cannot be read any more when the yes is at work: the card saw the fact there,
/// so it is said to have it.
#[tokio::test]
async fn its_own_page_cannot_be_read_any_more() {
    let desk = desk();
    let mut held = Held::default();
    let (fact, question) = desk.learns(&mut held, vec![runs_support(json!({}))]).await;
    desk.mac.chats(|h| h.delete_turn(question));
    let card = card::open(&desk, &mut held, &fact).unwrap();
    *desk.meanwhile.lock().unwrap() = Some(|desk| mode(&desk.path(ANA), 0o000));
    let end = card::yes(&desk, &mut held, card.number, &[]);
    mode(&desk.path(ANA), 0o600);
    let end = end.unwrap();
    let End::NotAll { pages, may, .. } = end else {
        panic!("{end:?}");
    };
    assert_eq!(whats(&pages), ["The page of Ana Ruiz"]);
    assert!(may.is_empty(), "{may:?}");
}
