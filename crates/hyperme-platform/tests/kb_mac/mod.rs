//! A Mac with its chats, its folder and its settings, and an invented model, for the tests of learning
//! from questions and of the page that shows what was learned. All names are invented.
#![allow(dead_code, reason = "each test file uses its part of it")]

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::config::{FromQuestions, ReasoningWire, ResolvedTask, Retention};
use hyperme_core::knowledge::intake::{Checked, TOOL};
use hyperme_core::llm::{End, Event, LanguageModel, Request};
use hyperme_core::schedule::Zone;
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_platform::history::{ChatSettings, HistorySettings, SqliteHistory};
use hyperme_platform::knowledge_page::{Learned, Seen, open};
use hyperme_platform::learned::State;
use hyperme_platform::learning::{Home, Outcome};
use hyperme_platform::questions::{App, look};
use serde_json::{Value, json};
use time::{UtcDateTime, UtcOffset};

use crate::kb_home::{self, AT, home};

/// 3 March 2026 at 10:00, UTC.
pub const START: i64 = 1_772_532_000_000;
pub const MINUTE: i64 = 60_000;
pub const DAY: i64 = 24 * 60 * MINUTE;
pub const TEN: Option<Duration> = Some(Duration::from_secs(600));
pub const LEADS: &str = "Now that Ana Ruiz leads the pilot, who signs?";
pub const RUNS: &str = "Since Ana Ruiz runs the Acme account, who helps?";

pub type Does = Box<dyn FnOnce(&Mac) + Send>;

/// A Mac with its chats, its folder and its settings. Its clock moves only with [`Mac::later`].
#[derive(Clone)]
pub struct Mac(pub Arc<Inner>);

pub struct Inner {
    pub home: kb_home::Home,
    pub turn: Mutex<()>,
    pub history: Mutex<SqliteHistory>,
    pub clock: Arc<AtomicI64>,
    pub on: Mutex<Option<FromQuestions>>,
    /// How often the switch was asked, and from which time on it is off.
    pub ons: AtomicU32,
    pub off_from: AtomicU32,
    pub busy: AtomicBool,
    /// What the model writes down, in place of what the first question says.
    pub says: Mutex<Vec<Value>>,
    /// How the reads ended.
    pub ended: Mutex<Vec<Outcome>>,
    pub no_history: AtomicBool,
    /// What each request held.
    pub asked: Mutex<Vec<String>>,
    /// How the next requests fail, first first.
    pub fails: Mutex<VecDeque<ErrorKind>>,
    pub no_connection: Mutex<Option<ErrorKind>>,
    /// What the user does while it connects, and while the model answers.
    pub connecting: Mutex<Option<Does>>,
    pub answering: Mutex<Option<Does>>,
    /// Seconds until it connects.
    pub slow: AtomicU64,
    pub looks: AtomicU32,
    /// How often it went to the folder.
    pub homes: AtomicU32,
    /// Which models were made ready.
    pub models: Mutex<Vec<String>>,
}

impl Zone for Mac {
    fn offset_at(&self, _: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

impl App for Mac {
    type Model = Mac;
    fn on(&self) -> Option<FromQuestions> {
        let asked = self.0.ons.fetch_add(1, Ordering::Relaxed);
        let off = asked >= self.0.off_from.load(Ordering::Relaxed);
        self.0.on.lock().unwrap().clone().filter(|_| !off)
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
        if self.0.no_history.load(Ordering::Relaxed) {
            return Err("it cannot be read".into());
        }
        read(&self.0.history.lock().unwrap()).map_err(|e| e.message)
    }
    fn ended(&self, outcome: Outcome) {
        self.0.ended.lock().unwrap().push(outcome);
    }
    fn busy(&self) -> bool {
        self.0.busy.load(Ordering::Relaxed)
    }
    fn now(&self) -> UtcDateTime {
        let ms = self.0.clock.load(Ordering::Relaxed);
        UtcDateTime::from_unix_timestamp(ms / 1000).unwrap()
    }
}

pub fn failed<T>(kind: ErrorKind) -> Result<T, Error> {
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
            cached: 0,
            cache_written: 0,
            output: 100,
        });
        let about = json!({"said": "Ana Ruiz", "whole": "Ana Ruiz", "other": ""});
        let fact = json!({
            "sentence": sentence, "about": about, "names": [], "sensitive": false,
            "piece": 1, "quote": quote,
        });
        let says = self.0.says.lock().unwrap().clone();
        let facts = if says.is_empty() { vec![fact] } else { says };
        on_event(Event::ToolCall {
            id: "1".into(),
            name: TOOL.into(),
            arguments: json!({"facts": facts}),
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

pub fn mac() -> Mac {
    let home = home();
    let clock = Arc::new(AtomicI64::new(START));
    let history = history(&home.0, clock.clone());
    Mac(Arc::new(Inner {
        history: Mutex::new(history),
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
        ons: AtomicU32::new(0),
        off_from: AtomicU32::new(u32::MAX),
        busy: AtomicBool::new(false),
        says: Mutex::default(),
        ended: Mutex::default(),
        no_history: AtomicBool::new(false),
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

fn history(home: &std::path::Path, now: Arc<AtomicI64>) -> SqliteHistory {
    let history = SqliteHistory::open_with_clock(
        &home.join("history"),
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
    history.unwrap()
}

impl Mac {
    pub fn chats<T>(&self, work: impl FnOnce(&mut SqliteHistory) -> Result<T, Error>) -> T {
        work(&mut self.0.history.lock().unwrap()).unwrap()
    }
    /// A question with its answer, in a chat or in a new one: the chat's number and the question's.
    pub fn ask(&self, chat: Option<i64>, question: &str) -> (i64, i64) {
        self.chats(|h| h.ask_answered(chat, question, None, "HIDDEN answer"))
    }
    /// History as the next launch of HyperMe finds it.
    pub fn restart(&self) {
        let again = history(&self.0.home.0, self.0.clock.clone());
        *self.0.history.lock().unwrap() = again;
    }
    pub fn later(&self, ms: i64) {
        self.0.clock.fetch_add(ms, Ordering::Relaxed);
    }
    pub fn asked(&self) -> Vec<String> {
        self.0.asked.lock().unwrap().clone()
    }
    pub fn waiting(&self) -> Vec<(String, Checked)> {
        self.0.home.store().waiting().unwrap()
    }
    pub fn spent(&self) -> (i64, u32) {
        self.0.home.store().spent(AT).unwrap()
    }
    pub fn keep_chats(&self, keep: bool) {
        let retention = Retention::Unlimited;
        self.chats(|h| h.set_chat_settings(ChatSettings { keep, retention }));
    }
    /// The user asked, ten minutes ago.
    pub fn asks(&self, question: &str) -> (i64, i64) {
        let asked = self.ask(None, question);
        self.later(10 * MINUTE);
        asked
    }
}

/// Names somebody known, somebody new, two of one name and a company.
pub const MET: &str = "Ana Ruiz met Kim Sample and Alex at Acme, what did they agree?";
pub const QUOTE: &str = "Ana Ruiz met Kim Sample and Alex at Acme";

pub fn fact(about: Option<&str>, sentence: &str, more: &Value) -> Value {
    let mut fact = json!({
        "sentence": sentence, "names": [], "sensitive": false, "piece": 1, "quote": QUOTE,
    });
    if let Some(name) = about {
        fact["about"] = json!({"said": name, "whole": name, "other": ""});
    }
    let more = more.as_object().unwrap().clone();
    fact.as_object_mut().unwrap().extend(more);
    fact
}

pub fn plain(about: &str, sentence: &str) -> Value {
    fact(Some(about), sentence, &json!({}))
}

/// The user asks, and the model writes this down. The number of the chat.
pub async fn learn(mac: &Mac, facts: Vec<Value>) -> i64 {
    *mac.0.says.lock().unwrap() = facts;
    let (chat, _) = mac.asks(MET);
    look(mac).await.unwrap();
    chat
}

pub fn path(mac: &Mac, page: &str) -> PathBuf {
    mac.0.home.0.join("kb").join(page)
}

#[track_caller]
pub fn learned(mac: &Mac, words: &str) -> Learned {
    let mut rows = open(mac).unwrap().learned.into_iter();
    let row = rows.find(|learned| learned.row.words == words);
    row.unwrap_or_else(|| panic!("{words} is not learned"))
}

pub fn is_learned(mac: &Mac, words: &str) -> bool {
    let page = open(mac).unwrap();
    let current = |l: &&Learned| l.row.state == State::Current;
    page.learned
        .iter()
        .filter(current)
        .any(|l| l.row.words == words)
}

/// A learned fact as the page shows it.
pub fn seen(learned: &Learned) -> Seen {
    Seen {
        fact: learned.row.fact.clone(),
        words: learned.row.words.clone(),
        page: Some(learned.row.page.1.clone()),
        ends: None,
        against: None,
    }
}
