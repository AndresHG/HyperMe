//! The user's questions in Chat as a source (spec 12, `intake.md`, AC-52 to AC-56, AC-58 and AC-59), with an
//! invented model, on a real history and a real folder.

mod kb_home;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::config::{FromQuestions, ReasoningWire, ResolvedTask, Retention};
use hyperme_core::knowledge::change::{Change, PageEdit, SourceKind, Struck};
use hyperme_core::knowledge::fact::fingerprint;
use hyperme_core::knowledge::intake::{Checked, TOOL};
use hyperme_core::knowledge::page::{LineEdit, Placed, Section};
use hyperme_core::llm::{End, Event, LanguageModel, Request};
use hyperme_core::schedule::Zone;
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_platform::forgetting;
use hyperme_platform::history::{ChatSettings, HistorySettings, MailRef, SqliteHistory};
use hyperme_platform::learning::Home;
use hyperme_platform::questions::{App, drop_gone, look, run};
use hyperme_platform::remembering::Moment;
use kb_home::{AT, TEXT, files, home};
use serde_json::{Value, json};
use time::{UtcDateTime, UtcOffset};
use tokio::sync::Notify;

/// 3 March 2026 at 10:00, UTC.
const START: i64 = 1_772_532_000_000;
const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;
const TEN: Option<Duration> = Some(Duration::from_secs(600));
const LEADS: &str = "Now that Ana Ruiz leads the pilot, who signs?";
const RUNS: &str = "Since Ana Ruiz runs the Acme account, who helps?";

type Does = Box<dyn FnOnce(&Mac) + Send>;

/// A Mac with its chats, its folder and its settings. Its clock moves only with [`Mac::later`].
#[derive(Clone)]
struct Mac(Arc<Inner>);

struct Inner {
    home: kb_home::Home,
    turn: Mutex<()>,
    history: Mutex<SqliteHistory>,
    clock: Arc<AtomicI64>,
    on: Mutex<Option<FromQuestions>>,
    busy: AtomicBool,
    /// What each request held.
    asked: Mutex<Vec<String>>,
    /// How the next requests fail, first first.
    fails: Mutex<VecDeque<ErrorKind>>,
    no_connection: Mutex<Option<ErrorKind>>,
    /// What the user does while it connects, and while the model answers.
    connecting: Mutex<Option<Does>>,
    answering: Mutex<Option<Does>>,
    /// Seconds until it connects.
    slow: AtomicU64,
    looks: AtomicU32,
    /// How often it went to the folder.
    homes: AtomicU32,
    /// Which models were made ready.
    models: Mutex<Vec<String>>,
}

impl Zone for Mac {
    fn offset_at(&self, _: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

impl App for Mac {
    type Model = Mac;
    fn on(&self) -> Option<FromQuestions> {
        self.0.on.lock().unwrap().clone()
    }
    fn model(&self, on: &FromQuestions) -> Option<Mac> {
        self.0.models.lock().unwrap().push(on.task.model.clone());
        self.0.looks.fetch_add(1, Ordering::Relaxed);
        Some(self.clone())
    }
    fn home(&self) -> Option<Home<'_>> {
        self.0.homes.fetch_add(1, Ordering::Relaxed);
        let root = &self.0.home.0;
        root.join("kb").exists().then(|| Home {
            turn: &self.0.turn,
            folder: root.join("kb"),
            mac: "this-mac".into(),
            waiting: root.join("knowledge.sqlite3"),
        })
    }
    fn history<T>(
        &self,
        read: impl FnOnce(&SqliteHistory) -> Result<T, Error>,
    ) -> Result<T, String> {
        read(&self.0.history.lock().unwrap()).map_err(|e| e.message)
    }
    fn busy(&self) -> bool {
        self.0.busy.load(Ordering::Relaxed)
    }
    fn now(&self) -> UtcDateTime {
        let ms = self.0.clock.load(Ordering::Relaxed);
        UtcDateTime::from_unix_timestamp(ms / 1000).unwrap()
    }
}

fn failed<T>(kind: ErrorKind) -> Result<T, Error> {
    let message = "it failed".into();
    Err(Error { kind, message })
}

/// Writes down what the first question says, [`LEADS`] or [`RUNS`].
impl LanguageModel for Mac {
    fn provider(&self) -> &str {
        "invented"
    }
    fn model(&self) -> &str {
        "invented"
    }
    async fn stream(
        &self,
        request: &Request<'_>,
        on_event: &mut (dyn FnMut(Event) + Send),
    ) -> Result<(), Error> {
        let asked = format!("{}\n{:?}", request.system, request.messages);
        let (sentence, quote) = if asked.contains(RUNS) {
            (
                "runs the Acme account",
                "Since Ana Ruiz runs the Acme account",
            )
        } else {
            ("leads the pilot", "Now that Ana Ruiz leads the pilot")
        };
        self.0.asked.lock().unwrap().push(asked);
        let does = self.0.answering.lock().unwrap().take();
        if let Some(does) = does {
            does(self);
        }
        if let Some(kind) = self.0.fails.lock().unwrap().pop_front() {
            return failed(kind);
        }
        on_event(Event::Usage {
            input: 1000,
            output: 100,
        });
        let about = json!({"said": "Ana Ruiz", "whole": "Ana Ruiz", "other": ""});
        let fact = json!({
            "sentence": sentence, "about": about, "names": [], "sensitive": false,
            "piece": 1, "quote": quote,
        });
        on_event(Event::ToolCall {
            id: "1".into(),
            name: TOOL.into(),
            arguments: json!({"facts": Value::Array(vec![fact])}),
        });
        on_event(Event::End(End::ToolUse));
        Ok(())
    }
    fn forces_call(&self, _: &Request<'_>) -> bool {
        true
    }
    async fn warm(&self) -> Result<(), Error> {
        let does = self.0.connecting.lock().unwrap().take();
        if let Some(does) = does {
            does(self);
        }
        let slow = self.0.slow.load(Ordering::Relaxed);
        tokio::time::sleep(Duration::from_secs(slow)).await;
        match *self.0.no_connection.lock().unwrap() {
            Some(kind) => failed(kind),
            None => Ok(()),
        }
    }
    async fn check(&self) -> Result<(), Error> {
        Ok(())
    }
}

fn mac() -> Mac {
    let home = home();
    let clock = Arc::new(AtomicI64::new(START));
    let now = clock.clone();
    let history = SqliteHistory::open_with_clock(
        &home.0.join("history"),
        HistorySettings {
            enabled: true,
            retention: Retention::Unlimited,
            size_limit_bytes: 1 << 30,
        },
        ChatSettings {
            keep: true,
            retention: Retention::Unlimited,
        },
        move || now.load(Ordering::Relaxed),
    );
    Mac(Arc::new(Inner {
        history: Mutex::new(history.unwrap()),
        home,
        turn: Mutex::new(()),
        clock,
        on: Mutex::new(Some(FromQuestions {
            since_ms: START - 1,
            task: ResolvedTask {
                provider: "invented".into(),
                model: "invented".into(),
                endpoint: String::new(),
                reasoning: None,
                section: "learning.model".into(),
            },
            reasoning: ReasoningWire::Omit,
            price: (2.0, 10.0),
            month_usd: 5.0,
            reads_a_day: 50,
        })),
        busy: AtomicBool::new(false),
        asked: Mutex::default(),
        fails: Mutex::default(),
        no_connection: Mutex::default(),
        connecting: Mutex::default(),
        answering: Mutex::default(),
        slow: AtomicU64::new(0),
        looks: AtomicU32::new(0),
        homes: AtomicU32::new(0),
        models: Mutex::default(),
    }))
}

impl Mac {
    fn chats<T>(&self, work: impl FnOnce(&mut SqliteHistory) -> Result<T, Error>) -> T {
        work(&mut self.0.history.lock().unwrap()).unwrap()
    }
    /// A question with its answer, in a chat or in a new one: the chat's number and the question's.
    fn ask(&self, chat: Option<i64>, question: &str) -> (i64, i64) {
        self.chats(|h| h.ask_answered(chat, question, None, "HIDDEN answer"))
    }
    fn later(&self, ms: i64) {
        self.0.clock.fetch_add(ms, Ordering::Relaxed);
    }
    fn asked(&self) -> Vec<String> {
        self.0.asked.lock().unwrap().clone()
    }
    fn waiting(&self) -> Vec<(String, Checked)> {
        self.0.home.store().waiting().unwrap()
    }
    fn spent(&self) -> (i64, u32) {
        self.0.home.store().spent(AT).unwrap()
    }
    fn keep_chats(&self, keep: bool) {
        let retention = Retention::Unlimited;
        self.chats(|h| h.set_chat_settings(ChatSettings { keep, retention }));
    }
    /// The user asked, ten minutes ago.
    fn asks(&self, question: &str) -> (i64, i64) {
        let asked = self.ask(None, question);
        self.later(10 * MINUTE);
        asked
    }
}

/// AC-52 (R-84): of all a chat holds, only the plain questions that were answered, and nothing of the
/// answers; the title kept is not a word of it.
#[tokio::test]
async fn only_what_the_user_asked() {
    let mac = mac();
    let (chat, _) = mac.ask(None, LEADS);
    let (_, turn) = mac.chats(|h| h.ask(Some(chat), "FAILED about Ana Ruiz", None));
    mac.chats(|h| h.turn_failed(turn, "no"));
    mac.chats(|h| h.ask(Some(chat), "CANCELLED about Ana Ruiz", None));
    mac.ask(Some(chat), "PASTED about Ana Ruiz\nI pay on Friday");
    mac.ask(
        Some(chat),
        &format!("LONG about Ana Ruiz {}", "x".repeat(481)),
    );
    mac.ask(
        Some(chat),
        &format!("FITS about Ana Ruiz {}", "x".repeat(480)),
    );
    mac.later(10 * MINUTE);
    assert_eq!(look(&mac).await, Ok(None));
    let all = mac.asked();
    assert_eq!(all.len(), 1);
    let asked = &all[0];
    assert!(asked.contains(LEADS) && asked.contains("FITS"));
    for hidden in ["FAILED", "CANCELLED", "PASTED", "I pay", "LONG", "HIDDEN"] {
        assert!(!asked.contains(hidden), "{hidden}");
    }
    let mut waiting = mac.waiting();
    assert_eq!(waiting.len(), 1);
    let from = &waiting[0].1.from;
    assert_eq!((from.kind, &*from.title), (SourceKind::Question, "Chat"));
    // Said yes to, the folder's log has that title.
    let mut store = mac.0.home.store();
    waiting[0].1.was_shown();
    store.accept(&waiting, "c9").unwrap();
    assert_eq!(store.finish(&mut mac.0.home.folder(), AT).unwrap(), 1);
    let kept = files(&mac.0.home.0.join("kb"));
    let titled = |bytes: &Vec<u8>| String::from_utf8_lossy(bytes).contains(r#""title":"Chat""#);
    assert!(kept.values().any(titled));

    // With the switch off, begun before it, tied to a mail, or not kept.
    let off = self::mac();
    off.asks(LEADS);
    *off.0.on.lock().unwrap() = None;
    let old = self::mac();
    old.asks(LEADS);
    old.0.on.lock().unwrap().as_mut().unwrap().since_ms = START;
    let mail = self::mac();
    let (chat, _) = mail.asks(LEADS);
    let tied = MailRef {
        account: "google:personal".into(),
        thread: "t1".into(),
    };
    mail.chats(|h| h.tie_mail(chat, &tied, "Ana Ruiz: the offer"));
    let unkept = self::mac();
    unkept.asks(LEADS);
    unkept.keep_chats(false);
    for mac in [off, old, mail, unkept] {
        assert_eq!(look(&mac).await, Ok(None));
        assert!(mac.asked().is_empty() && mac.waiting().is_empty());
    }
}

/// AC-52 (R-84): an answer asked for again does not send the question again, and a new chat with the number
/// of a deleted one is another chat.
#[tokio::test]
async fn asked_again() {
    let mac = mac();
    let (chat, turn) = mac.asks(LEADS);
    look(&mac).await.unwrap();
    assert_eq!(mac.asked().len(), 1);
    let (_, again) = mac.ask(Some(chat), LEADS);
    mac.chats(|h| h.delete_turn(turn));
    mac.later(10 * MINUTE);
    look(&mac).await.unwrap();
    assert_eq!(mac.asked().len(), 1);

    mac.chats(|h| h.delete_turn(again));
    let (same, _) = mac.asks(LEADS);
    assert_eq!(same, chat);
    look(&mac).await.unwrap();
    assert_eq!(mac.asked().len(), 2);
}

/// AC-53 (R-85): ten minutes of quiet, and after each way a read can end, the next look that it needs.
#[tokio::test]
async fn when_quiet() {
    let mac = mac();
    let (chat, _) = mac.ask(None, "Who is Ana Ruiz?");
    assert_eq!(look(&mac).await, Ok(TEN));
    mac.later(9 * MINUTE);
    mac.ask(Some(chat), LEADS);
    mac.later(9 * MINUTE);
    assert_eq!(look(&mac).await, Ok(Some(Duration::from_secs(60))));
    assert!(mac.asked().is_empty());
    mac.later(MINUTE);
    assert_eq!(look(&mac).await, Ok(None));
    assert_eq!(mac.asked().len(), 1);
    // Nothing is left, so there is nothing to wait for.
    mac.0.busy.store(true, Ordering::Relaxed);
    assert_eq!(look(&mac).await, Ok(None));

    // Failed three times and then given up; cut off; a key that is refused; a limit reached; busy.
    for (fails, looks) in [
        (vec![ErrorKind::Other; 3], vec![TEN, TEN, TEN, None]),
        (vec![ErrorKind::CutOff], vec![None, None]),
        (vec![ErrorKind::Auth], vec![None]),
    ] {
        let mac = self::mac();
        mac.asks(LEADS);
        mac.0.fails.lock().unwrap().extend(&fails);
        for next in looks {
            assert_eq!(look(&mac).await, Ok(next), "{fails:?}");
        }
        assert_eq!(mac.asked().len(), fails.len(), "{fails:?}");
    }
    let mac = self::mac();
    mac.asks(LEADS);
    mac.0.busy.store(true, Ordering::Relaxed);
    assert_eq!(look(&mac).await, Ok(TEN));
    mac.0.busy.store(false, Ordering::Relaxed);
    mac.0.on.lock().unwrap().as_mut().unwrap().reads_a_day = 0;
    assert_eq!(look(&mac).await, Ok(None));
    assert!(mac.asked().is_empty());

    // Too old to be looked at, and just not.
    for (days, reads) in [(30, 1), (31, 0)] {
        let mac = self::mac();
        mac.ask(None, LEADS);
        mac.later(days * DAY);
        look(&mac).await.unwrap();
        assert_eq!(mac.asked().len(), reads, "{days}");
    }
}

/// AC-53 (R-82, R-83): a provider or a limit that the user changes while one chat is read is the next
/// one's, and what was about to go to the provider before does not.
#[tokio::test]
async fn settings_changed() {
    let change = |mac: &Mac, with: fn(&mut FromQuestions)| {
        with(mac.0.on.lock().unwrap().as_mut().unwrap());
    };
    let other: fn(&mut FromQuestions) = |on| on.task.model = "other".into();
    let less: fn(&mut FromQuestions) = |on| on.month_usd = 0.000_001;
    for (with, asked) in [(other, 2), (less, 1)] {
        let mac = mac();
        mac.asks(LEADS);
        mac.asks(RUNS);
        *mac.0.answering.lock().unwrap() = Some(Box::new(move |mac: &Mac| change(mac, with)));
        assert_eq!(look(&mac).await, Ok(None));
        assert_eq!(mac.asked().len(), asked);
        // The first is paid for, so it is kept.
        assert_eq!(mac.waiting().len(), asked);
        assert_eq!(mac.0.models.lock().unwrap().len(), 2);
    }
    for (with, asked, model) in [(other, 1, "other"), (less, 0, "invented")] {
        let mac = mac();
        mac.asks(LEADS);
        *mac.0.connecting.lock().unwrap() = Some(Box::new(move |mac: &Mac| change(mac, with)));
        assert_eq!(look(&mac).await, Ok(TEN));
        assert!(mac.asked().is_empty());
        assert_eq!(look(&mac).await, Ok(None));
        assert_eq!(mac.asked().len(), asked);
        assert_eq!(*mac.0.models.lock().unwrap(), ["invented", model]);
    }
}

/// AC-53 (R-85): what does not fit in one request is read at once in the next.
#[tokio::test]
async fn more_than_one_request() {
    let mac = mac();
    let (chat, _) = mac.ask(None, LEADS);
    for n in 0..140 {
        let question = format!("{n}: does Ana Ruiz {}?", "know them ".repeat(46));
        mac.ask(Some(chat), &question);
    }
    mac.later(10 * MINUTE);
    assert_eq!(look(&mac).await, Ok(None));
    let asked = mac.asked();
    assert_eq!(asked.len(), 2);
    assert!(!asked[0].contains("139: does") && asked[1].contains("139: does"));
}

/// AC-53 (R-85): a file that cannot be opened sets no timer; the next answer brings another look.
#[tokio::test(start_paused = true)]
async fn cannot_be_opened() {
    let (mac, answered) = (mac(), Notify::new());
    mac.asks(LEADS);
    std::fs::create_dir(mac.0.home.0.join("knowledge.sqlite3")).unwrap();
    let mut runs = Box::pin(run(&mac, &answered));
    for homes in [1, 2] {
        let _ = tokio::time::timeout(Duration::from_secs(1_000_000), &mut runs).await;
        assert_eq!(mac.0.homes.load(Ordering::Relaxed), homes);
        answered.notify_one();
    }
    assert!(mac.asked().is_empty());
}

/// AC-53 (R-85): one look ten minutes after the start, then none until there is a reason.
#[tokio::test(start_paused = true)]
async fn no_timer_when_nothing_is_left() {
    let (mac, answered) = (mac(), Notify::new());
    mac.asks(LEADS);
    let mut runs = Box::pin(run(&mac, &answered));
    for (seconds, looks) in [(599, 0), (2, 1), (1_000_000, 1)] {
        let _ = tokio::time::timeout(Duration::from_secs(seconds), &mut runs).await;
        assert_eq!(mac.0.looks.load(Ordering::Relaxed), looks, "{seconds}");
    }
    assert_eq!(mac.asked().len(), 1);
    // An answer: looked at now, and once more when its chat is quiet.
    mac.ask(None, "And what else does Ana Ruiz lead?");
    answered.notify_one();
    for (seconds, looks, asked) in [(1, 2, 1), (598, 2, 1)] {
        let _ = tokio::time::timeout(Duration::from_secs(seconds), &mut runs).await;
        assert_eq!(mac.0.looks.load(Ordering::Relaxed), looks, "{seconds}");
        assert_eq!(mac.asked().len(), asked, "{seconds}");
    }
    mac.later(10 * MINUTE);
    let _ = tokio::time::timeout(Duration::from_secs(1_000_000), &mut runs).await;
    assert_eq!(mac.0.looks.load(Ordering::Relaxed), 3);
    assert_eq!(mac.asked().len(), 2);
}

/// AC-54 (R-86): a question that names nobody with a page is never sent, unless an earlier one of its chat
/// does; a page with the title's name is nobody's, and the folder is not made to look into it.
#[tokio::test]
async fn nobody_known() {
    let mac = mac();
    let page = "---\nid: chat\ntype: organisation\n---\n# Chat\n";
    std::fs::write(mac.0.home.0.join("kb/organisations/Chat.md"), page).unwrap();
    let (chat, _) = mac.asks("What did Lee Wong say?");
    assert_eq!(look(&mac).await, Ok(None));
    assert!(mac.asked().is_empty());
    let source = format!("{chat}-{START}");
    let read = mac.0.home.store().pieces(SourceKind::Question, &source);
    assert_eq!(read.unwrap().len(), 1);
    assert_eq!(mac.spent(), (0, 0));

    mac.ask(Some(chat), LEADS);
    mac.later(10 * MINUTE);
    look(&mac).await.unwrap();
    mac.ask(Some(chat), "And since when?");
    mac.later(10 * MINUTE);
    look(&mac).await.unwrap();
    assert_eq!(mac.asked().len(), 2);

    let none = self::mac();
    none.asks(LEADS);
    let folder = none.0.home.0.join("kb");
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(look(&none).await, Ok(None));
    assert!(none.asked().is_empty() && !folder.exists());
}

/// AC-55 (R-87): the folder is free while it connects and while the model answers, and what was struck then
/// is not learned.
#[tokio::test]
async fn the_folder_is_free() {
    let mac = mac();
    mac.asks(LEADS);
    let free = |mac: &Mac| assert!(mac.0.turn.try_lock().is_ok());
    *mac.0.connecting.lock().unwrap() = Some(Box::new(free));
    *mac.0.answering.lock().unwrap() = Some(Box::new(move |mac: &Mac| {
        free(mac);
        let struck = Struck {
            page: "ana".into(),
            words: fingerprint("leads the pilot"),
        };
        let change = Change {
            id: "c1".into(),
            at: AT.into(),
            struck: vec![struck],
            ..Change::default()
        };
        let mut folder = mac.0.home.folder();
        folder.commit(&change).unwrap();
        // Told and undone.
        let line = PageEdit {
            page: "acme".into(),
            path: "organisations/Acme.md".into(),
            edit: LineEdit {
                fact: "f8d1x0m4rt".into(),
                from: None,
                to: Some(Placed {
                    section: Section::Now,
                    line: "- has a new office (2026-03-03) ^f8d1x0m4rt".into(),
                }),
            },
        };
        let told = Change {
            id: "c2".into(),
            at: AT.into(),
            edits: vec![line],
            ..Change::default()
        };
        folder.commit(&told).unwrap();
        assert!(folder.undo("c2", "c3", AT).unwrap().is_some());
    }));
    look(&mac).await.unwrap();
    assert_eq!(mac.asked().len(), 1);
    assert!(mac.0.answering.lock().unwrap().is_none());
    assert_eq!(mac.waiting(), []);
}

/// AC-55 (R-87): what was forgotten while the model answered is not learned again. When the folder went
/// away meanwhile, the answer is kept.
#[tokio::test]
async fn forgotten_or_away_meanwhile() {
    let mac = mac();
    mac.asks(LEADS);
    *mac.0.answering.lock().unwrap() = Some(Box::new(|mac: &Mac| {
        let home = &mac.0.home;
        let line = PageEdit {
            page: "ana".into(),
            path: "people/Ana Ruiz.md".into(),
            edit: LineEdit {
                fact: "f8d1x0m4rt".into(),
                from: None,
                to: Some(Placed {
                    section: Section::Now,
                    line: "- leads the pilot (2026-03-03) ^f8d1x0m4rt".into(),
                }),
            },
        };
        let told = Change {
            id: "c1".into(),
            at: AT.into(),
            edits: vec![line],
            ..Change::default()
        };
        home.folder().commit(&told).unwrap();
        let now = || Moment {
            at: AT,
            today: "2026-03-03",
        };
        let (mut folder, mut waits) = (home.folder(), home.store());
        let plan = forgetting::look(&mut folder, &mut waits, "f8d1x0m4rt", now()).unwrap();
        let left = forgetting::forget(&mut folder, &mut waits, &plan, now()).unwrap();
        assert!(left.is_empty());
    }));
    look(&mac).await.unwrap();
    assert!(mac.0.answering.lock().unwrap().is_none());
    assert_eq!(mac.waiting(), []);

    let mac = self::mac();
    mac.asks(LEADS);
    *mac.0.answering.lock().unwrap() = Some(Box::new(|mac: &Mac| {
        let folder = mac.0.home.0.join("kb");
        std::fs::rename(&folder, folder.with_extension("away")).unwrap();
    }));
    let _ = look(&mac).await;
    assert_eq!(mac.waiting().len(), 1);
}

/// AC-55 (R-87): what the user turned off or deleted while the model answered leaves nothing, and what they
/// did while it connected is not sent.
#[tokio::test]
async fn deleted_meanwhile() {
    let does: [fn(&Mac, i64, i64); 4] = [
        |mac, _, _| *mac.0.on.lock().unwrap() = None,
        |mac, chat, _| mac.chats(|h| h.delete_thread(chat)),
        |mac, _, turn| mac.chats(|h| h.delete_turn(turn)),
        |mac, _, _| mac.keep_chats(false),
    ];
    for (n, does) in does.into_iter().enumerate() {
        for connecting in [false, true] {
            let mac = mac();
            let (chat, turn) = mac.ask(None, LEADS);
            // Another question stays when only that one goes, but its words were sent along.
            mac.ask(Some(chat), "And who is Ana Ruiz?");
            mac.later(10 * MINUTE);
            let when = if connecting {
                &mac.0.connecting
            } else {
                &mac.0.answering
            };
            *when.lock().unwrap() = Some(Box::new(move |mac: &Mac| does(mac, chat, turn)));
            let source = format!("{chat}-{START}");
            // The chat may have other questions.
            assert_eq!(look(&mac).await, Ok(TEN), "{n} {connecting}");
            assert_eq!(mac.waiting(), [], "{n} {connecting}");
            // What was sent has been paid for.
            let paid = if connecting { (0, 0) } else { (3000, 1) };
            assert_eq!(mac.spent(), paid, "{n}");
            let sent = mac.asked().iter().filter(|a| a.contains(LEADS)).count();
            assert_eq!(sent, usize::from(!connecting), "{n}");
            let read = mac.0.home.store().pieces(SourceKind::Question, &source);
            assert_eq!(read.unwrap().len(), 0, "{n} {connecting}");
        }
    }
}

/// AC-55 (R-69): answers that arrive while one is read do not start another read of the same.
#[tokio::test(start_paused = true)]
async fn one_at_a_time() {
    let (mac, answered) = (mac(), Arc::new(Notify::new()));
    mac.asks(LEADS);
    let wakes = answered.clone();
    *mac.0.answering.lock().unwrap() = Some(Box::new(move |_: &Mac| {
        wakes.notify_one();
        wakes.notify_one();
    }));
    let runs = run(&mac, &answered);
    let _ = tokio::time::timeout(Duration::from_secs(1_000_000), runs).await;
    assert_eq!(mac.asked().len(), 1);
    assert_eq!(mac.0.looks.load(Ordering::Relaxed), 2);
    assert_eq!(mac.waiting().len(), 1);
}

/// AC-56 (R-88): without a network nothing is counted, however often it looks; a key that is refused waits
/// for the next answer; a server without that request is asked all the same.
#[tokio::test(start_paused = true)]
async fn no_connection() {
    let mac = mac();
    mac.asks(LEADS);
    for (kind, next) in [
        (ErrorKind::Network, TEN),
        (ErrorKind::Network, TEN),
        (ErrorKind::Network, TEN),
        (ErrorKind::Network, TEN),
        (ErrorKind::Auth, None),
        (ErrorKind::Limited, None),
    ] {
        *mac.0.no_connection.lock().unwrap() = Some(kind);
        assert_eq!(look(&mac).await, Ok(next));
        assert_eq!(mac.spent(), (0, 0));
        assert!(mac.asked().is_empty());
    }
    *mac.0.no_connection.lock().unwrap() = Some(ErrorKind::Other);
    mac.0.slow.store(11, Ordering::Relaxed);
    assert_eq!(look(&mac).await, Ok(TEN));
    assert_eq!(mac.spent(), (0, 0));
    mac.0.slow.store(9, Ordering::Relaxed);
    assert_eq!(look(&mac).await, Ok(None));
    assert_eq!(mac.spent(), (3000, 1));
    assert_eq!(mac.waiting().len(), 1);
}

/// AC-58 (R-89): a fact from a question waits, with nothing private or doubtful in it, and the request says
/// what a question states.
#[tokio::test]
async fn all_of_it_waits() {
    let mac = mac();
    let before = mac.0.home.texts();
    mac.asks(LEADS);
    look(&mac).await.unwrap();
    assert_eq!(mac.waiting().len(), 1);
    assert_eq!(mac.0.home.texts(), before);
    assert!(mac.asked()[0].contains("A question states only what it takes for granted"));
}

/// AC-59 (R-90): what waits goes with its chat, with the switch off too. What waits from another chat or
/// from a mail stays.
#[tokio::test]
async fn waits_with_its_chat() {
    let mac = mac();
    let (gone, _) = mac.asks(LEADS);
    let (stays, _) = mac.asks(RUNS);
    look(&mac).await.unwrap();
    let mail = [("Ana Ruiz", "is x", true)];
    let (ask, facts) = mac.0.home.read(TEXT, &mail);
    let mut store = mac.0.home.store();
    assert!(store.keep(&ask, &facts, "read-m1", AT).unwrap());
    assert_eq!(mac.waiting().len(), 3);

    *mac.0.on.lock().unwrap() = None;
    mac.chats(|h| h.delete_thread(gone));
    drop_gone(&mac).unwrap();
    let left: Vec<_> = mac.waiting().into_iter().map(|(_, f)| f.from.id).collect();
    let stays_id = format!("{stays}-{}", START + 10 * MINUTE);
    assert_eq!(left, [stays_id, "t1".to_owned()]);

    // Not kept any more: gone at the next look.
    mac.keep_chats(false);
    assert_eq!(look(&mac).await, Ok(None));
    let left: Vec<_> = mac.waiting().into_iter().map(|(_, f)| f.from.id).collect();
    assert_eq!(left, ["t1"]);

    // All cleared, and no byte of it left in the file of what waits.
    let mac = self::mac();
    mac.asks(LEADS);
    look(&mac).await.unwrap();
    assert_eq!(mac.waiting().len(), 1);
    mac.chats(|h| h.clear_chats());
    drop_gone(&mac).unwrap();
    assert_eq!(mac.waiting(), []);
    for (path, bytes) in files(&mac.0.home.0) {
        let theirs = path.contains("knowledge.sqlite3");
        assert!(!theirs || !String::from_utf8_lossy(&bytes).contains("leads the pilot"));
    }
}
