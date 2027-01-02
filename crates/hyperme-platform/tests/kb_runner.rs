//! When a source is read and what a no in the middle does (spec 12, `intake.md`, AC-39 and AC-49), with
//! an invented model.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use hyperme_core::config::ReasoningWire;
use hyperme_core::knowledge::change::SourceKind;
use hyperme_core::knowledge::intake::{No, Piece, Source, TOOL};
use hyperme_core::llm::{End, Event, LanguageModel, Request, ToolChoice};
use hyperme_core::people::Mailbox;
use hyperme_core::traits::{Error, ErrorKind};
use hyperme_platform::intake_store::IntakeStore;
use hyperme_platform::knowledge_store::KnowledgeStore;
use hyperme_platform::learning::{self, Allows, Learning, Limits, Outcome, Price};
use serde_json::{Value, json};
use time::{Date, Month, PrimitiveDateTime, Time};

const AT: &str = "2026-03-03T10:00:00Z";

/// What the user allows, and what they change while the model answers.
#[derive(Default)]
struct User {
    off: AtomicBool,
    busy: AtomicBool,
    direct: AtomicBool,
}

impl Allows for User {
    fn show_first(&self, kind: SourceKind, source: &str) -> Option<bool> {
        assert_eq!((kind, source), (SourceKind::Mail, "t1"));
        (!self.off.load(Ordering::Relaxed)).then(|| !self.direct.load(Ordering::Relaxed))
    }
    fn still_has(&self, _: SourceKind, _: &str, _: &[&str]) -> bool {
        true
    }
    fn busy(&self) -> bool {
        self.busy.load(Ordering::Relaxed)
    }
}

/// Answers the same each time; `None` is a network that is down.
struct Model<'a> {
    answer: Option<Value>,
    /// The tokens it says it read.
    input: u64,
    /// How it ends when it does not end well, after the answer if there is one.
    fails: Option<ErrorKind>,
    /// The folder that goes away while it answers.
    loses: Option<PathBuf>,
    turns_off: Option<&'a User>,
    /// It says nothing for this long before it answers.
    slow: Duration,
    asked: AtomicU32,
    seen: Mutex<String>,
}

impl LanguageModel for Model<'_> {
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
        self.asked.fetch_add(1, Ordering::Relaxed);
        assert_eq!(request.tool_choice, ToolChoice::Required);
        *self.seen.lock().unwrap() = format!("{:?}", request.messages);
        tokio::time::sleep(self.slow).await;
        if let Some(user) = self.turns_off {
            user.off.store(true, Ordering::Relaxed);
        }
        if let Some(folder) = &self.loses {
            std::fs::rename(folder, folder.with_extension("away")).unwrap();
        }
        let failed = |kind| {
            Err(Error {
                kind,
                message: "it failed".into(),
            })
        };
        let Some(answer) = &self.answer else {
            return failed(self.fails.unwrap_or(ErrorKind::Network));
        };
        on_event(Event::Usage {
            input: self.input,
            cached: 0,
            cache_written: 0,
            output: 100,
        });
        on_event(Event::ToolCall {
            id: "1".into(),
            name: TOOL.into(),
            arguments: answer.clone(),
        });
        if let Some(kind) = self.fails {
            return failed(kind);
        }
        on_event(Event::End(End::ToolUse));
        Ok(())
    }
    fn forces_call(&self, _: &Request<'_>) -> bool {
        true
    }
    async fn warm(&self) -> Result<(), Error> {
        Ok(())
    }
    async fn check(&self) -> Result<(), Error> {
        Ok(())
    }
}

fn model(answer: Option<Value>) -> Model<'static> {
    Model {
        answer,
        input: 1000,
        fails: None,
        loses: None,
        turns_off: None,
        slow: Duration::ZERO,
        asked: AtomicU32::new(0),
        seen: Mutex::default(),
    }
}

struct Home {
    root: PathBuf,
    store: IntakeStore,
    folder: KnowledgeStore,
    limits: Limits,
    place: learning::Home<'static>,
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn home(name: &str) -> Home {
    let root = std::env::temp_dir().join(format!("hyperme-runner-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut folder = KnowledgeStore::new(root.join("kb"), "this-mac");
    folder.create().unwrap();
    std::fs::write(
        root.join("kb/people/Ana Ruiz.md"),
        "---\nid: ana\ntype: person\n---\n# Ana Ruiz\n",
    )
    .unwrap();
    static TURN: Mutex<()> = Mutex::new(());
    Home {
        place: learning::Home {
            turn: &TURN,
            folder: root.join("kb"),
            mac: "this-mac".into(),
            waiting: root.join("knowledge.sqlite3"),
        },
        store: IntakeStore::open(&root.join("knowledge.sqlite3")).unwrap(),
        root,
        folder,
        limits: Limits {
            month: 1_000_000,
            reads_a_day: 10,
        },
    }
}

impl Home {
    fn learning<'a, 'm>(
        &'a self,
        model: &'a Model<'m>,
    ) -> Learning<'a, Model<'m>, learning::Home<'static>> {
        Learning {
            model,
            reasoning: ReasoningWire::Omit,
            price: Price {
                input: 2.0,
                output: 10.0,
            },
            limits: self.limits,
            place: &self.place,
        }
    }
    fn page(&self) -> String {
        std::fs::read_to_string(self.root.join("kb/people/Ana Ruiz.md")).unwrap()
    }
}

fn mail(ids: &[&str]) -> Source {
    let piece = |id: &&str| Piece {
        id: (*id).into(),
        at: PrimitiveDateTime::new(
            Date::from_calendar_date(2026, Month::March, 3).unwrap(),
            Time::MIDNIGHT,
        ),
        who: None,
        mine: false,
        text: "Ana Ruiz signs the offer today".into(),
    };
    Source {
        kind: SourceKind::Mail,
        id: "t1".into(),
        title: "The offer".into(),
        people: Mailbox::parse_list("Ana Ruiz"),
        stays: false,
        pieces: ids.iter().map(piece).collect(),
    }
}

fn answer() -> Option<Value> {
    let about = json!({"said": "Ana Ruiz", "whole": "Ana Ruiz", "other": ""});
    Some(json!({"facts": [{
        "sentence": "signs the offer", "about": about, "names": [], "sensitive": false, "piece": 1,
        "quote": "Ana Ruiz signs the offer today",
    }]}))
}

/// R-59, R-60: shown first or saved at once, as the user chose; the same mail is not sent twice.
#[tokio::test]
async fn a_read() {
    for direct in [false, true] {
        let home = home(&format!("read-{direct}"));
        let (user, model) = (User::default(), model(answer()));
        user.direct.store(direct, Ordering::Relaxed);
        let read = home.learning(&model).read(&mail(&["m1"]), &user, AT).await;
        let (saved, waiting) = if direct { (1, 0) } else { (0, 1) };
        let more = false;
        assert_eq!(
            read.unwrap(),
            Outcome::Read {
                saved,
                waiting,
                more
            }
        );
        assert!(model.seen.lock().unwrap().contains("signs the offer today"));
        assert_eq!(home.page().contains("signs the offer"), direct);
        // Nor is the folder read for it: with nothing new, it may even be away.
        let folder = home.root.join("kb");
        std::fs::rename(&folder, folder.with_extension("away")).unwrap();
        let read = home.learning(&model).read(&mail(&["m1"]), &user, AT).await;
        assert_eq!(read.unwrap(), Outcome::Nothing(No::NothingNew));
        assert_eq!(model.asked.load(Ordering::Relaxed), 1);
        // 1000 tokens in at 2 dollars a million, 100 out at 10.
        assert_eq!(home.store.spent(AT).unwrap(), (3000, 1));
    }
}

/// AC-39: turned off, or the source excluded, while the call runs saves nothing, nor does a yes given
/// after it. Turned on again, it is read then.
#[tokio::test]
async fn off_in_the_middle() {
    let home = home("off");
    let (user, before) = (User::default(), home.page());
    let mut stops = model(answer());
    stops.turns_off = Some(&user);
    // Off before it: nothing is sent. Three answers dropped this way are no tries.
    for asked in [1, 1, 2, 3] {
        user.off.store(
            asked == stops.asked.load(Ordering::Relaxed),
            Ordering::Relaxed,
        );
        let read = home.learning(&stops).read(&mail(&["m1"]), &user, AT).await;
        assert_eq!(read.unwrap(), Outcome::Off);
        assert_eq!(stops.asked.load(Ordering::Relaxed), asked);
    }
    assert_eq!(home.store.waiting().unwrap(), []);
    assert_eq!(home.page(), before);

    user.off.store(false, Ordering::Relaxed);
    let model = model(answer());
    home.learning(&model)
        .read(&mail(&["m1"]), &user, AT)
        .await
        .unwrap();
    let mut waiting = home.store.waiting().unwrap();
    assert_eq!(waiting.len(), 1);
    waiting[0].1.was_shown();
    user.off.store(true, Ordering::Relaxed);
    let yes = |home: &Home| {
        home.learning(&model)
            .accept(&waiting, &user, "c1", AT)
            .unwrap()
    };
    assert_eq!(yes(&home), 0);
    assert_eq!(home.store.waiting().unwrap().len(), 1);
    assert_eq!(home.page(), before);
    user.off.store(false, Ordering::Relaxed);
    assert_eq!(yes(&home), 1);
    assert!(home.page().contains("signs the offer"));
}

/// AC-49: no read while the user is busy or the power is low, nor over the month's money or the day's
/// reads. A new day and a new month begin again.
#[tokio::test]
async fn when_it_reads() {
    // The most one can cost is what a request that never answered counts as.
    let (other, user, down) = (home("most"), User::default(), model(None));
    other
        .learning(&down)
        .read(&mail(&["m1"]), &user, AT)
        .await
        .unwrap();
    let most = other.store.spent(AT).unwrap().0;

    let (mut home, model) = (home("when"), model(answer()));
    user.busy.store(true, Ordering::Relaxed);
    let read = home.learning(&model).read(&mail(&["m1"]), &user, AT).await;
    assert_eq!(read.unwrap(), Outcome::Busy);
    user.busy.store(false, Ordering::Relaxed);

    home.limits.month = most - 1;
    let read = home.learning(&model).read(&mail(&["m1"]), &user, AT).await;
    assert_eq!(read.unwrap(), Outcome::Month);
    assert_eq!(model.asked.load(Ordering::Relaxed), 0);
    assert_eq!(home.store.spent(AT).unwrap(), (0, 0));

    home.limits.month = most + 3000;
    home.limits.reads_a_day = 1;
    let days = [
        ("2026-03-03T10:00:00Z", true),
        ("2026-03-03T23:00:00Z", false),
        ("2026-03-04T10:00:00Z", true),
    ];
    for (n, (at, reads)) in days.into_iter().enumerate() {
        let id = format!("m{n}");
        let read = home.learning(&model).read(&mail(&[&id]), &user, at).await;
        assert_eq!(read.unwrap() != Outcome::Day, reads, "{at}");
    }
    assert_eq!(home.store.spent(AT).unwrap().0, 6000);
    for (at, reads) in [
        ("2026-03-05T10:00:00Z", false),
        ("2026-04-01T10:00:00Z", true),
    ] {
        let read = home.learning(&model).read(&mail(&["m9"]), &user, at).await;
        assert_eq!(read.unwrap() != Outcome::Month, reads, "{at}");
    }
}

/// R-69: a request that fails is made twice more and then given up, and is counted at the most it can
/// have cost. New words of the source are another request.
#[tokio::test]
async fn tried_three_times() {
    for answer in [None, Some(json!({"other": 1}))] {
        let home = home(&format!("tries-{}", answer.is_none()));
        let (user, down) = (User::default(), model(answer.clone()));
        for outcome in [
            Outcome::Failed,
            Outcome::Failed,
            Outcome::Failed,
            Outcome::GaveUp,
        ] {
            let read = home.learning(&down).read(&mail(&["m1"]), &user, AT).await;
            assert_eq!(read.unwrap(), outcome);
        }
        assert_eq!(down.asked.load(Ordering::Relaxed), 3);
        let spent = home.store.spent(AT).unwrap().0;
        assert_eq!(spent > 480_000, answer.is_none(), "{spent}");
        let up = model(self::answer());
        let read = home
            .learning(&up)
            .read(&mail(&["m1", "m2"]), &user, AT)
            .await;
        assert!(matches!(read.unwrap(), Outcome::Read { waiting: 1, .. }));
    }
}

/// R-69: none runs longer than five minutes. One that would is a try that failed, counted at the most
/// it can have cost, and an answer just before is kept.
#[tokio::test(start_paused = true)]
async fn no_longer_than_five_minutes() {
    let (home, user) = (home("slow"), User::default());
    let mut slow = model(answer());
    for (seconds, failed) in [(301, true), (299, false)] {
        slow.slow = Duration::from_secs(seconds);
        let read = home.learning(&slow).read(&mail(&["m1"]), &user, AT).await;
        assert_eq!(read.unwrap() == Outcome::Failed, failed, "{seconds}");
        assert!(home.store.spent(AT).unwrap().0 > 100_000);
        assert_eq!(home.store.waiting().unwrap().is_empty(), failed);
    }
}

/// R-33: an answer that was cut off saves nothing, is noted as that and is not paid for again. A key
/// that is refused or a limit that is reached costs nothing and is no try.
#[tokio::test]
async fn cut_off_or_refused() {
    let home = home("cut");
    let user = User::default();
    user.direct.store(true, Ordering::Relaxed);
    for kind in [ErrorKind::Auth, ErrorKind::Limited] {
        let mut refuses = model(None);
        refuses.fails = Some(kind);
        for _ in 0..4 {
            let read = home
                .learning(&refuses)
                .read(&mail(&["m1"]), &user, AT)
                .await;
            assert_eq!(read.unwrap(), Outcome::Refused(kind));
        }
    }
    assert_eq!(home.store.spent(AT).unwrap().0, 0);
    let mut cut = model(answer());
    cut.fails = Some(ErrorKind::CutOff);
    for outcome in [Outcome::CutOff, Outcome::GaveUp] {
        let read = home.learning(&cut).read(&mail(&["m1"]), &user, AT).await;
        assert_eq!(read.unwrap(), outcome);
    }
    let db = rusqlite::Connection::open(home.root.join("knowledge.sqlite3")).unwrap();
    let ended: String = db
        .query_row("SELECT ended FROM read", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ended, "cut off");
    assert!(!home.page().contains("signs the offer"));
}

/// R-61: a paid answer is kept when the folder goes away while the model answers, and is saved when it
/// is back. Two facts of one read are two facts, and what did not fit is for another read.
#[tokio::test]
async fn the_folder_goes_away() {
    let mut home = home("away");
    let user = User::default();
    user.direct.store(true, Ordering::Relaxed);
    let mut two = answer().unwrap();
    let mut other = two["facts"][0].clone();
    other["sentence"] = json!("leads the pilot");
    two["facts"].as_array_mut().unwrap().push(other);
    let mut model = model(Some(two));
    let folder = home.root.join("kb");
    model.loses = Some(folder.clone());
    let mut long = mail(&["m1", "m2"]);
    long.pieces[1].text = "x ".repeat(35_000);
    let read = home.learning(&model).read(&long, &user, AT).await;
    assert!(!matches!(read, Ok(Outcome::Failed)), "{read:?}");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::rename(folder.with_extension("away"), &folder).unwrap();
    home.store.finish(&mut home.folder, AT).unwrap();
    assert!(home.page().contains("signs the offer") && home.page().contains("leads the pilot"));
    assert_eq!(model.asked.load(Ordering::Relaxed), 1);
    model.loses = None;
    let more = home.learning(&model).read(&long, &user, AT).await;
    assert!(matches!(more.unwrap(), Outcome::Read { more: false, .. }));
}

/// The app runs it beside the rest, on any thread.
#[test]
fn runs_on_any_thread() {
    fn any_thread(_: impl Send) {}
    let (home, user, model) = (home("send"), User::default(), model(None));
    let learning = home.learning(&model);
    any_thread(learning.read(&mail(&["m1"]), &user, AT));
}

/// R-69: a provider that does not say what was used counts at the most, and what is too long for one
/// read says that there is more.
#[tokio::test]
async fn no_counts_and_too_long() {
    let (home, user, mut model) = (home("long"), User::default(), model(answer()));
    model.input = 0;
    let mut long = mail(&["m1", "m2"]);
    long.pieces[1].text = "x ".repeat(35_000);
    for expected in [true, false] {
        let read = home.learning(&model).read(&long, &user, AT).await;
        assert!(matches!(read.unwrap(), Outcome::Read { more, .. } if more == expected));
        assert!(home.store.spent(AT).unwrap().0 > 160_000);
    }
}
