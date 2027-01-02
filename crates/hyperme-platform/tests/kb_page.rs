//! The rules of the Knowledge page (spec 12, `learned.md`, AC-73 to AC-90), with facts that an invented
//! model wrote down from questions in Chat, on a real history and a real folder.

mod kb_home;
mod kb_mac;

use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

use hyperme_core::config::{
    Config, DEFAULT_CONFIG, FromChat, SetLearning, drop_old_yes, set_learning, turn_on as say_yes,
};
use hyperme_core::knowledge::change::SourceKind;
use hyperme_core::knowledge::intake::Why as Waits;
use hyperme_core::knowledge::page::Kind;
use hyperme_core::traits::ErrorKind;
use hyperme_platform::knowledge_page::{
    Asks, Did, Do, Held, Page, Say, Stopped, Waiting, What, act, answer, both, count, is_right,
    keep_all, open, spent_usd, stopped, take_back, view, worth_keeping,
};
use hyperme_platform::knowledge_store::KnowledgeStore;
use hyperme_platform::learned::State;
use hyperme_platform::learning::{Outcome, too_low};
use hyperme_platform::questions::look;
use hyperme_platform::remembering::Why;
use hyperme_platform::synced::{Service, service_of};
use kb_home::{Stops, files, no_byte_of};
use kb_mac::{LEADS, MINUTE, Mac, QUOTE, fact, is_learned, learn, learned, mac, path, plain, seen};
use serde_json::{Value, json};

const ANA: &str = "people/Ana Ruiz.md";

fn write(mac: &Mac, page: &str, id: &str, kind: &str, facts: &str) {
    let name = page.rsplit('/').next().unwrap().trim_end_matches(".md");
    let text = format!("---\nid: {id}\ntype: {kind}\n---\n# {name}\n\n## Now\n\n{facts}");
    std::fs::write(path(mac, page), text).unwrap();
}

fn two_called_alex(mac: &Mac) {
    let tea =
        "- likes tea (2026-01-05) ^alex000001\n- is off sick (2026-01-06) #private ^alex000002\n";
    write(mac, "people/Alex Example.md", "alex1", "person", tea);
    let boats = "- builds boats (2026-01-05) ^alex000003\n";
    write(mac, "people/Alex Sample.md", "alex2", "person", boats);
}

#[track_caller]
fn row(mac: &Mac, words: &str) -> Waiting {
    let page = open(mac).unwrap();
    let mut rows = page.waiting.into_iter().chain(page.kept);
    let row = rows.find(|row| row.seen.words == words);
    row.unwrap_or_else(|| panic!("{words} does not wait"))
}

fn waits(mac: &Mac, words: &str) -> bool {
    let page = open(mac).unwrap();
    let mut rows = page.waiting.iter().chain(&page.kept);
    rows.any(|row| row.seen.words == words)
}

#[track_caller]
fn say(mac: &Mac, held: &mut Held, words: &str, say: &Say) -> Did {
    mac.later(MINUTE);
    answer(mac, held, &row(mac, words).seen, say).unwrap()
}

/// All that a person sees, to compare before and after.
fn on_screen(mac: &Mac) -> Page {
    open(mac).unwrap()
}

fn mode(path: &std::path::Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// Everything that looks at the knowledge base, on a Mac where nothing was ever remembered and with this
/// settings file: nothing is sent, and no folder and no file is made.
async fn untouched(settings: &str) {
    let config = Config::parse(settings, std::path::Path::new("config.toml")).unwrap();
    assert_eq!(config.from_chat(), FromChat::NoModel);
    // Even with a folder that has the person of the question, these settings let nothing go.
    let mac = mac();
    *mac.0.on.lock().unwrap() = config.learns_from_questions();
    mac.asks(LEADS);
    assert_eq!(look(&mac).await, Ok(None));
    assert!(mac.asked().is_empty());
    assert!(!mac.0.home.0.join("knowledge.sqlite3").exists());

    let mac = self::mac();
    std::fs::remove_dir_all(mac.0.home.0.join("kb")).unwrap();
    *mac.0.on.lock().unwrap() = config.learns_from_questions();
    mac.asks(LEADS);
    let before = files(&mac.0.home.0);
    assert_eq!(look(&mac).await, Ok(None));
    assert_eq!(open(&mac).unwrap(), Page::default());
    assert_eq!(count(&mac).unwrap(), 0);
    assert_eq!(spent_usd(&mac).unwrap(), 0.0);
    assert!(mac.asked().is_empty());
    assert_eq!(files(&mac.0.home.0), before);
    assert!(!mac.0.home.0.join("kb").exists());
}

/// AC-73 (R-105, R-113, R-122): on a fresh install.
#[tokio::test]
async fn a_fresh_install() {
    untouched(DEFAULT_CONFIG).await;
}

/// AC-73 (R-105): for somebody who updates, with the settings and the chats of before.
#[tokio::test]
async fn an_update() {
    untouched(include_str!(
        "../../hyperme-core/tests/fixtures/config-v0.3.0.toml"
    ))
    .await;
}

/// AC-73 (R-122): with the folder and nothing learned yet, counting makes no file either.
#[test]
fn counting_makes_no_file() {
    let mac = mac();
    assert_eq!(count(&mac).unwrap(), 0);
    assert!(!mac.0.home.0.join("knowledge.sqlite3").exists());
}

/// AC-74 (R-107): the first reason of each, in this order, and what each answer does.
#[tokio::test]
async fn each_why() {
    let mac = mac();
    two_called_alex(&mac);
    let owes = json!({"kind": "commitment"});
    let facts = vec![
        plain("Ana Ruiz", "leads the pilot"),
        fact(Some("Kim Sample"), "sends the offer", &owes),
        plain("Kim Sample", "pays the bill"),
        plain("Alex", "signs the paper"),
        fact(None, "is agreed", &json!({})),
        fact(
            Some("Ana Ruiz"),
            "is a bit tired",
            &json!({"sensitive": true}),
        ),
        fact(Some("Acme"), "has a new office", &json!({"matters": 3})),
        plain("Acme", "has a new door"),
        plain("Acme", "has a new roof"),
    ];
    learn(&mac, facts).await;
    assert_eq!(count(&mac).unwrap(), 9);
    // No other source asks these two yet.
    let mut store = mac.0.home.store();
    for (words, why) in [
        ("has a new door", Waits::OfYou),
        ("has a new roof", Waits::NoPage),
    ] {
        let mut all = store.waiting().unwrap();
        all.retain(|(_, fact)| fact.told.fact.words == words);
        all[0].1.waits = vec![why, Waits::ShowFirst];
        store.accept(&all, "").unwrap();
    }

    let page = open(&mac).unwrap();
    assert_eq!(page.waiting[0].seen.words, "has a new office");
    let kinds = [Kind::Person, Kind::Organisation, Kind::Context];
    let who = |kinds: &[Kind]| Asks::WhoIs {
        name: "Kim Sample".into(),
        kinds: kinds.to_vec(),
    };
    assert!(row(&mac, "sends the offer").asks == who(&kinds[..2]));
    assert!(row(&mac, "pays the bill").asks == who(&kinds));
    let Asks::Whose { title, pages } = row(&mac, "signs the paper").asks else {
        panic!("it does not ask whose it is");
    };
    assert_eq!(title, "Which Alex?");
    let ids: Vec<_> = pages.iter().map(|(_, id)| id.as_str()).collect();
    assert_eq!(ids, ["alex1", "alex2"]);
    assert!(pages.iter().all(|(label, _)| !label.contains("sick")));
    let Asks::Whose { title, pages } = row(&mac, "is agreed").asks else {
        panic!("it does not ask whose it is");
    };
    assert_eq!((title.as_str(), pages.len()), ("Whose is this?", 0));
    let private = row(&mac, "is a bit tired");
    assert!(private.asks == Asks::Private && private.private);
    assert!(row(&mac, "has a new door").asks == Asks::OfYou);
    assert!(row(&mac, "has a new roof").asks == Asks::NotYet);
    let shown = row(&mac, "leads the pilot");
    assert!(shown.asks == Asks::Shown);
    assert_eq!(
        (shown.page.as_deref(), &*shown.said),
        (Some("Ana Ruiz"), QUOTE)
    );

    // Keep all takes only what waits to be shown.
    let all: Vec<_> = page.waiting.iter().map(|row| row.seen.clone()).collect();
    assert_eq!(keep_all(&mac, &all).unwrap(), 2);
    assert!(is_learned(&mac, "leads the pilot") && is_learned(&mac, "has a new office"));
    assert_eq!(count(&mac).unwrap(), 7);

    let mut held = Held::default();
    // Without a page there is nothing to keep it on.
    let kept = say(&mac, &mut held, "pays the bill", &Say::Keep);
    assert_eq!(kept.what, What::Changed);
    for (words, answer) in [
        ("is agreed", Say::Of("acme".into())),
        ("signs the paper", Say::Of("alex2".into())),
        ("is a bit tired", Say::Keep),
        ("has a new door", Say::Keep),
        ("has a new roof", Say::Keep),
        ("pays the bill", Say::Is(Kind::Person)),
    ] {
        assert_eq!(
            say(&mac, &mut held, words, &answer).what,
            What::Done,
            "{words}"
        );
        assert!(is_learned(&mac, words) && !waits(&mac, words), "{words}");
    }
    assert!(learned(&mac, "is a bit tired").row.private);
    assert_eq!(learned(&mac, "signs the paper").row.page.1, "alex2");
    let gone = say(&mac, &mut held, "sends the offer", &Say::Discard);
    assert_eq!(gone.what, What::Done);
    assert_eq!(count(&mac).unwrap(), 0);
}

/// AC-75 (R-119): a new page is for every row that waited for that name, and the yes for one alone.
#[tokio::test]
async fn one_answer_for_the_name() {
    let mac = mac();
    two_called_alex(&mac);
    let facts = vec![
        plain("Kim Sample", "pays the bill"),
        plain("Kim Sample", "calls on Monday"),
        fact(
            Some("Kim Sample"),
            "is a bit tired",
            &json!({"sensitive": true}),
        ),
        plain("Alex", "signs the paper"),
        plain("Alex", "brings the cake"),
    ];
    learn(&mac, facts).await;
    let mut held = Held::default();
    let done = say(&mac, &mut held, "pays the bill", &Say::Is(Kind::Person));
    assert_eq!(done.what, What::Done);
    assert!(is_learned(&mac, "pays the bill"));
    assert!(path(&mac, "people/Kim Sample.md").exists());
    let other = row(&mac, "calls on Monday");
    assert!(other.asks == Asks::Shown);
    assert_eq!(other.page.as_deref(), Some("Kim Sample"));
    assert!(row(&mac, "is a bit tired").asks == Asks::Private);
    let people = open(&mac).unwrap().pages;
    assert_eq!(people.iter().filter(|p| p.name == "Kim Sample").count(), 1);

    say(&mac, &mut held, "signs the paper", &Say::Of("alex1".into()));
    assert!(matches!(
        row(&mac, "brings the cake").asks,
        Asks::Whose { .. }
    ));
    // A page nobody has.
    let nobody = say(
        &mac,
        &mut held,
        "brings the cake",
        &Say::Of("nobody".into()),
    );
    assert_eq!(nobody.what, What::Changed);
}

/// AC-75 (R-119): what could not be asked while there was no page is asked once there is one.
#[tokio::test]
async fn checked_again_on_its_page() {
    let mac = mac();
    two_called_alex(&mac);
    write(&mac, "contexts/Apollo.md", "apollo", "context", "");
    let facts = vec![
        plain("Alex", "likes tea"),
        fact(Some("Alex"), "is a bit tired", &json!({"sensitive": true})),
        fact(
            Some("Alex"),
            "sends the offer",
            &json!({"kind": "commitment"}),
        ),
        plain("Alex", "signs the paper"),
    ];
    learn(&mac, facts).await;
    let mut held = Held::default();
    let to = |page: &str| Say::Of(page.into());
    assert_eq!(
        say(&mac, &mut held, "likes tea", &to("alex1")).what,
        What::Known
    );
    assert!(!waits(&mac, "likes tea"));
    let private = say(&mac, &mut held, "is a bit tired", &to("alex1"));
    assert_eq!(private.what, What::AsksMore);
    assert!(row(&mac, "is a bit tired").asks == Asks::Private);
    let owes = say(&mac, &mut held, "sends the offer", &to("apollo"));
    assert_eq!((owes.what, owes.undo), (What::OwesNothing, None));
    assert!(waits(&mac, "sends the offer"));

    // Called wrong on that page, and then given to it from another chat.
    say(&mac, &mut held, "signs the paper", &to("alex1"));
    let wrong = seen(&learned(&mac, "signs the paper"));
    assert_eq!(
        act(&mac, &mut held, &wrong, &Do::Wrong).unwrap().what,
        What::Done
    );
    learn(&mac, vec![plain("Alex", "signs the paper")]).await;
    let again = say(&mac, &mut held, "signs the paper", &to("alex1"));
    assert_eq!(again.what, What::Wrong);
    assert!(!waits(&mac, "signs the paper") && !is_learned(&mac, "signs the paper"));
}

fn runs_sales(mac: &Mac) {
    write(
        mac,
        ANA,
        "ana",
        "person",
        "- runs sales #role (2026-01-05) ^role000001\n",
    );
}

/// The one that ends another, and the one that does not agree.
fn instead(sentence: &str, kind: &str) -> Value {
    let more = json!({"kind": kind, "replaces": "role000001"});
    fact(Some("Ana Ruiz"), sentence, &more)
}

/// AC-86 (R-118).
#[tokio::test]
async fn says_what_it_replaces() {
    let mac = mac();
    runs_sales(&mac);
    let facts = vec![
        instead("runs support", "role"),
        instead("runs nothing", "preference"),
    ];
    learn(&mac, facts).await;
    let ends = row(&mac, "runs support").seen;
    assert_eq!(
        (ends.ends.as_deref(), ends.against.as_deref()),
        (Some("runs sales"), None)
    );
    let against = row(&mac, "runs nothing").seen;
    assert_eq!(
        (against.ends, against.against.as_deref()),
        (None, Some("runs sales"))
    );
    let all: Vec<_> = open(&mac)
        .unwrap()
        .waiting
        .into_iter()
        .map(|r| r.seen)
        .collect();
    assert_eq!(keep_all(&mac, &all).unwrap(), 0);

    // The other one changed after it was shown.
    let text = std::fs::read_to_string(path(&mac, ANA)).unwrap();
    std::fs::write(
        path(&mac, ANA),
        text.replace("runs sales", "runs all sales"),
    )
    .unwrap();
    let mut held = Held::default();
    let kept = answer(&mac, &mut held, &ends, &Say::Keep).unwrap();
    assert_eq!(kept.what, What::Changed);
    assert!(waits(&mac, "runs support") && !is_learned(&mac, "runs support"));
    assert_eq!(
        say(&mac, &mut held, "runs support", &Say::Keep).what,
        What::Done
    );
    let now = learned(&mac, "runs support").row;
    assert_eq!(now.replaced.as_deref(), Some("runs all sales"));
}

/// AC-87 (R-120): each click that can be wrong, taken back, leaves all as it was.
#[tokio::test]
async fn a_wrong_click() {
    let mac = mac();
    two_called_alex(&mac);
    runs_sales(&mac);
    let facts = vec![
        plain("Kim Sample", "pays the bill"),
        plain("Kim Sample", "calls on Monday"),
        plain("Alex", "signs the paper"),
        plain("Alex", "likes tea"),
        fact(
            Some("Ana Ruiz"),
            "is a bit tired",
            &json!({"sensitive": true}),
        ),
        plain("Ana Ruiz", "leads the pilot"),
        instead("runs nothing", "preference"),
    ];
    learn(&mac, facts).await;
    let mut held = Held::default();
    for words in ["is a bit tired", "leads the pilot", "runs nothing"] {
        assert_eq!(say(&mac, &mut held, words, &Say::Keep).what, What::Done);
    }

    let to = |page: &str| Say::Of(page.into());
    for (words, answer) in [
        ("pays the bill", Say::Is(Kind::Person)),
        ("signs the paper", to("alex1")),
        // Known on that page, so it went away by itself.
        ("likes tea", to("alex1")),
        ("signs the paper", Say::Discard),
        ("pays the bill", Say::Discard),
    ] {
        let before = on_screen(&mac);
        let did = say(&mac, &mut held, words, &answer);
        assert!(on_screen(&mac) != before, "{words}");
        mac.later(MINUTE);
        let undone = take_back(&mac, &mut held, did.undo.unwrap()).unwrap();
        assert_eq!(
            undone,
            Did {
                what: What::Done,
                undo: None,
                left: vec![]
            },
            "{words}"
        );
        assert!(on_screen(&mac) == before, "{words}");
    }
    assert!(!path(&mac, "people/Kim Sample.md").exists());

    for (words, does) in [
        ("leads the pilot", Do::Wrong),
        ("is a bit tired", Do::NotPrivate),
    ] {
        let before = on_screen(&mac);
        mac.later(MINUTE);
        let did = act(&mac, &mut held, &seen(&learned(&mac, words)), &does).unwrap();
        assert!(on_screen(&mac) != before, "{words}");
        mac.later(MINUTE);
        take_back(&mac, &mut held, did.undo.unwrap()).unwrap();
        assert!(on_screen(&mac) == before, "{words}");
    }

    let before = on_screen(&mac);
    let [one, other] = before.disagree[0].clone();
    for right in [true, false] {
        mac.later(MINUTE);
        let did = if right {
            is_right(&mac, &mut held, &one.seen, &other.seen)
        } else {
            both(&mac, &mut held, &one.seen, &other.seen)
        };
        assert!(on_screen(&mac).disagree.is_empty());
        mac.later(MINUTE);
        take_back(&mac, &mut held, did.unwrap().undo.unwrap()).unwrap();
        assert!(on_screen(&mac) == before);
    }

    // Undo of the name, after the row that then asked about private got its yes: the fact stays, once.
    let private = json!({"sensitive": true});
    learn(&mac, vec![fact(Some("Alex"), "is on sick leave", &private)]).await;
    let named = say(&mac, &mut held, "is on sick leave", &to("alex1"));
    assert_eq!(named.what, What::AsksMore);
    let kept = say(&mac, &mut held, "is on sick leave", &Say::Keep);
    assert_eq!(kept.what, What::Done);
    mac.later(MINUTE);
    let undone = take_back(&mac, &mut held, named.undo.unwrap()).unwrap();
    assert_eq!(undone.what, What::Changed);
    assert!(is_learned(&mac, "is on sick leave") && !waits(&mac, "is on sick leave"));

    // A second press of Undo, and one after something was forgotten, do nothing.
    let did = say(&mac, &mut held, "signs the paper", &Say::Discard);
    let undo = did.undo.unwrap();
    held.clear();
    let undone = take_back(&mac, &mut held, undo).unwrap();
    assert_eq!(undone.what, What::Changed);
}

/// AC-87 (R-120, R-90): another row that got its own yes meanwhile stays, and the page with it; and
/// nothing of a deleted chat comes back.
#[tokio::test]
async fn a_wrong_click_and_then_more() {
    let mac = mac();
    let facts = vec![
        plain("Kim Sample", "pays the bill"),
        plain("Kim Sample", "calls on Monday"),
    ];
    let chat = learn(&mac, facts).await;
    let mut held = Held::default();
    let did = say(&mac, &mut held, "pays the bill", &Say::Is(Kind::Person));
    say(&mac, &mut held, "calls on Monday", &Say::Keep);
    mac.later(MINUTE);
    take_back(&mac, &mut held, did.undo.unwrap()).unwrap();
    assert!(waits(&mac, "pays the bill") && !is_learned(&mac, "pays the bill"));
    assert!(is_learned(&mac, "calls on Monday"));
    assert!(path(&mac, "people/Kim Sample.md").exists());

    let did = say(&mac, &mut held, "pays the bill", &Say::Discard);
    mac.chats(|h| h.delete_thread(chat));
    let undone = take_back(&mac, &mut held, did.undo.unwrap()).unwrap();
    assert_eq!(undone.what, What::ChatGone);
    assert!(!waits(&mac, "pays the bill"));
}

/// AC-88 (R-121): the folder goes away between the yes and the write.
#[tokio::test]
async fn kept_and_not_yet_there() {
    let own = |mac: &Mac| path(mac, ".hyperme");
    let away = |mac: &Mac| mac.0.home.0.join("away");
    for discarded in [false, true] {
        let mac = mac();
        learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
        let mut store = mac.0.home.store();
        let mut fact = store.waiting().unwrap();
        fact[0].1.accept("ana", false);
        store.accept(&fact, "yes").unwrap();
        std::fs::rename(own(&mac), away(&mac)).unwrap();
        *mac.0.on.lock().unwrap() = None;

        let page = open(&mac).unwrap();
        assert!(page.closed.is_some() && page.waiting.is_empty());
        assert_eq!(page.kept.len(), 1);
        assert!(page.kept[0].asks == Asks::NotYet);
        assert_eq!(count(&mac).unwrap(), 1);
        let mut held = Held::default();
        if discarded {
            let did = answer(&mac, &mut held, &page.kept[0].seen, &Say::Discard).unwrap();
            assert_eq!(did.what, What::Done);
        }
        std::fs::rename(away(&mac), own(&mac)).unwrap();
        for _ in 0..2 {
            let page = open(&mac).unwrap();
            assert_eq!(page.closed, None);
            assert_eq!(page.learned.len(), usize::from(!discarded));
            assert!(page.kept.is_empty() && page.waiting.is_empty());
        }
    }

    // The page itself could not be written: the row waits again, and takes a no.
    let mac = mac();
    learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
    let people = path(&mac, "people");
    let shown = row(&mac, "leads the pilot").seen;
    let mut held = Held::default();
    mode(&people, 0o555);
    let kept = answer(&mac, &mut held, &shown, &Say::Keep);
    let no = answer(&mac, &mut held, &shown, &Say::Discard);
    mode(&people, 0o755);
    assert_eq!(kept.unwrap().what, What::NotYet);
    assert_eq!(no.unwrap().what, What::Done);
    assert!(!is_learned(&mac, "leads the pilot"));
    assert_eq!(count(&mac).unwrap(), 0);

    // Stopped with the change in the folder's log, which cannot be written now: a no comes too late.
    let mac = kb_mac::mac();
    learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
    let shown = row(&mac, "leads the pilot").seen;
    let mut store = mac.0.home.store();
    let mut fact = store.waiting().unwrap();
    fact[0].1.accept("ana", false);
    store.accept(&fact, "yes").unwrap();
    let stops = Stops {
        left: 2,
        after: false,
    };
    let mut folder = KnowledgeStore::with_disk(path(&mac, ""), "this-mac", stops);
    store.finish(&mut folder, NOW).unwrap_err();
    let log = path(&mac, ".hyperme/log.jsonl");
    mode(&log, 0o444);
    let no = answer(&mac, &mut Held::default(), &shown, &Say::Discard);
    mode(&log, 0o644);
    assert!(no.is_err());
    assert!(is_learned(&mac, "leads the pilot"));
    assert_eq!(count(&mac).unwrap(), 0);
}

/// AC-89 (R-26, R-110): the words on the list of private words stay out without the mark too.
#[tokio::test]
async fn no_longer_private() {
    let mac = mac();
    let private = json!({"sensitive": true});
    let facts = vec![
        fact(Some("Ana Ruiz"), "prefers mornings", &private),
        fact(Some("Ana Ruiz"), "is on sick leave", &private),
    ];
    learn(&mac, facts).await;
    let mut held = Held::default();
    for (words, stays_out) in [("prefers mornings", false), ("is on sick leave", true)] {
        say(&mac, &mut held, words, &Say::Keep);
        let before = learned(&mac, words);
        assert!(before.row.private && !before.stays_out);
        let did = act(&mac, &mut held, &seen(&before), &Do::NotPrivate).unwrap();
        assert_eq!(did.what, What::Done);
        let after = learned(&mac, words);
        assert_eq!(
            (after.row.private, after.stays_out),
            (false, stays_out),
            "{words}"
        );
    }
    // What the next question sends of her.
    learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
    let asked = mac.asked().pop().unwrap();
    assert!(asked.contains("prefers mornings") && !asked.contains("sick leave"));
}

/// AC-76 (R-108).
#[tokio::test]
async fn which_is_right() {
    for new_is_right in [Some(true), Some(false), None] {
        let mac = mac();
        runs_sales(&mac);
        learn(&mac, vec![instead("runs nothing", "preference")]).await;
        let mut held = Held::default();
        say(&mac, &mut held, "runs nothing", &Say::Keep);
        let page = open(&mac).unwrap();
        assert_eq!(page.disagree.len(), 1);
        let [new, old] = page.disagree[0].clone();
        assert_eq!(
            (&*new.seen.words, &*old.seen.words),
            ("runs nothing", "runs sales")
        );
        assert_eq!(old.dates.as_deref(), Some("2026-01-05"));
        assert_eq!(old.page, "Ana Ruiz");
        mac.later(MINUTE);
        let did = match new_is_right {
            Some(true) => is_right(&mac, &mut held, &new.seen, &old.seen),
            Some(false) => is_right(&mac, &mut held, &old.seen, &new.seen),
            None => both(&mac, &mut held, &old.seen, &new.seen),
        };
        assert_eq!(did.unwrap().what, What::Done);
        // As after a restart: nothing is remembered but what is in the folder.
        assert!(open(&mac).unwrap().disagree.is_empty());
        let text = std::fs::read_to_string(path(&mac, ANA)).unwrap();
        let (now, past) = text.split_once("## History").unwrap_or((&text, ""));
        for (words, current) in [
            ("runs nothing", new_is_right != Some(false)),
            ("runs sales", new_is_right != Some(true)),
        ] {
            assert_eq!(now.contains(words), current, "{words}");
            assert_eq!(past.contains(words), !current, "{words}");
        }
    }
}

/// AC-77 (R-109, R-110).
#[tokio::test]
async fn undo_and_wrong() {
    let mac = mac();
    runs_sales(&mac);
    learn(
        &mac,
        vec![
            instead("runs support", "role"),
            plain("Ana Ruiz", "leads the pilot"),
        ],
    )
    .await;
    let mut held = Held::default();
    say(&mac, &mut held, "runs support", &Say::Keep);
    let support = learned(&mac, "runs support");
    assert_eq!(support.row.replaced.as_deref(), Some("runs sales"));
    assert!(support.chat.is_some());
    mac.later(MINUTE);
    let did = act(&mac, &mut held, &seen(&support), &Do::Undo).unwrap();
    assert_eq!((did.what, did.undo), (What::Done, None));
    let text = std::fs::read_to_string(path(&mac, ANA)).unwrap();
    assert!(text.contains("runs sales") && !text.contains("runs support"));
    // It does not wait again.
    assert!(!waits(&mac, "runs support"));

    say(&mac, &mut held, "leads the pilot", &Say::Keep);
    mac.later(MINUTE);
    let pilot = seen(&learned(&mac, "leads the pilot"));
    act(&mac, &mut held, &pilot, &Do::Wrong).unwrap();
    assert_eq!(learned(&mac, "leads the pilot").row.state, State::Wrong);
    learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
    assert!(!waits(&mac, "leads the pilot"));
}

/// R-14: words that the user wrote after HyperMe's own later change stay, on the fact's page and on
/// another one, and then nothing at all is taken back.
#[tokio::test]
async fn undo_leaves_what_they_wrote_since() {
    for theirs in ["people/Ana Ruiz.md", "organisations/Acme.md"] {
        let mac = mac();
        let named = |name: &str| json!({"said": name, "whole": name, "other": ""});
        let more = json!({"names": [named("Acme")], "sensitive": true});
        learn(&mac, vec![fact(Some("Ana Ruiz"), "waits for Acme", &more)]).await;
        let mut held = Held::default();
        say(&mac, &mut held, "waits for Acme", &Say::Keep);
        mac.later(MINUTE);
        let now = seen(&learned(&mac, "waits for Acme"));
        act(&mac, &mut held, &now, &Do::NotPrivate).unwrap();

        let file = path(&mac, theirs);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("waits for") && !text.contains("#private"));
        std::fs::write(&file, text.replace("waits for", "no longer waits for")).unwrap();
        mac.later(MINUTE);
        let all = open(&mac).unwrap().learned;
        let before = mac.0.home.texts();
        let did = act(&mac, &mut held, &seen(&all[0]), &Do::Undo);
        assert!(matches!(did, Err(Why::Edited)), "{theirs}");
        assert_eq!(mac.0.home.texts(), before, "{theirs}");
    }
}

/// R-14, R-75: with the fact's own page locked nothing is taken from another one, and with another one
/// locked that page is named.
#[tokio::test]
async fn undo_with_a_page_locked() {
    for (dir, name) in [("people", "Ana Ruiz"), ("organisations", "Acme")] {
        let mac = mac();
        let acme = json!({"said": "Acme", "whole": "Acme", "other": ""});
        let more = json!({ "names": [acme] });
        learn(&mac, vec![fact(Some("Ana Ruiz"), "waits for Acme", &more)]).await;
        if !is_learned(&mac, "waits for Acme") {
            say(&mac, &mut Held::default(), "waits for Acme", &Say::Keep);
        }
        let before = mac.0.home.texts();
        let one = seen(&learned(&mac, "waits for Acme"));
        let mode = |mode| {
            let mode = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(path(&mac, dir), mode).unwrap();
        };
        mac.later(MINUTE);
        mode(0o500);
        let did = act(&mac, &mut Held::default(), &one, &Do::Undo);
        mode(0o700);
        let mut left = did.unwrap().left;
        left.sort();
        let all = ["Acme".to_owned(), "Ana Ruiz".to_owned()];
        // With her page locked nothing was taken from either.
        let still = if dir == "people" { &all[..] } else { &all[..1] };
        assert_eq!(left, still, "{dir} {name}");
        if dir == "people" {
            assert_eq!(mac.0.home.texts(), before);
            mac.later(MINUTE);
            let did = act(&mac, &mut Held::default(), &one, &Do::Undo).unwrap();
            assert!(did.left.is_empty());
            let pages = mac.0.home.texts();
            assert!(pages.values().all(|text| !text.contains("waits for")));
        }
    }
}

/// R-14: a click that its page did not take is no change of the fact, so a later Undo is not refused.
#[tokio::test]
async fn undo_after_a_click_that_was_not_written() {
    let mac = mac();
    let acme = json!({"said": "Acme", "whole": "Acme", "other": ""});
    let more = json!({ "names": [acme], "sensitive": true });
    learn(&mac, vec![fact(Some("Ana Ruiz"), "waits for Acme", &more)]).await;
    say(&mac, &mut Held::default(), "waits for Acme", &Say::Keep);
    let before = mac.0.home.texts();
    let mode = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(path(&mac, "people"), mode).unwrap();
    };
    mac.later(MINUTE);
    let one = seen(&learned(&mac, "waits for Acme"));
    mode(0o500);
    let did = act(&mac, &mut Held::default(), &one, &Do::NotPrivate);
    mode(0o700);
    drop(did);
    assert_eq!(mac.0.home.texts(), before);
    mac.later(MINUTE);
    let did = act(&mac, &mut Held::default(), &one, &Do::Undo).unwrap();
    assert!(did.left.is_empty());
    let pages = mac.0.home.texts();
    assert!(pages.values().all(|text| !text.contains("waits for")));
}

/// AC-77: Undo of a fact that was changed on this page since.
#[tokio::test]
async fn undo_after_our_own_change() {
    let mac = mac();
    let acme = json!({"said": "Acme", "whole": "Acme", "other": ""});
    let more = json!({"names": [acme], "sensitive": true});
    learn(&mac, vec![fact(Some("Ana Ruiz"), "waits for Acme", &more)]).await;
    let mut held = Held::default();
    say(&mac, &mut held, "waits for Acme", &Say::Keep);
    let kept = learned(&mac, "waits for Acme");
    assert_eq!(kept.row.links.len(), 1);
    let not_this_one = Do::Link {
        said: "Acme".into(),
        was: Some("acme".into()),
        to: None,
    };
    for does in [not_this_one, Do::NotPrivate] {
        mac.later(MINUTE);
        let now = seen(&learned(&mac, "waits for Acme"));
        assert_eq!(act(&mac, &mut held, &now, &does).unwrap().what, What::Done);
    }
    let now = learned(&mac, "waits for Acme");
    assert!(now.row.links.is_empty() && !now.row.private);
    mac.later(MINUTE);
    let did = act(&mac, &mut held, &seen(&now), &Do::Undo).unwrap();
    assert!(did.left.is_empty());
    let pages = mac.0.home.texts();
    assert!(pages.values().all(|text| !text.contains("waits for")));
}

/// AC-77, AC-87: a choice taken back is not taken back again by the Undo of the fact.
#[tokio::test]
async fn undo_after_a_choice_taken_back() {
    let mac = mac();
    runs_sales(&mac);
    learn(&mac, vec![instead("runs nothing", "preference")]).await;
    let mut held = Held::default();
    say(&mac, &mut held, "runs nothing", &Say::Keep);
    let [new, old] = open(&mac).unwrap().disagree[0].clone();
    let did = is_right(&mac, &mut held, &new.seen, &old.seen).unwrap();
    mac.later(MINUTE);
    take_back(&mac, &mut held, did.undo.unwrap()).unwrap();
    mac.later(MINUTE);
    let now = seen(&learned(&mac, "runs nothing"));
    assert!(
        act(&mac, &mut held, &now, &Do::Undo)
            .unwrap()
            .left
            .is_empty()
    );
    let text = std::fs::read_to_string(path(&mac, ANA)).unwrap();
    assert_eq!(text.matches("runs sales").count(), 1);
    assert!(!text.contains("runs nothing"));
}

/// AC-78 (R-111): the page's file is edited between the list and the click.
#[tokio::test]
async fn changed_meanwhile() {
    let mac = mac();
    learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
    let mut held = Held::default();
    say(&mac, &mut held, "leads the pilot", &Say::Keep);
    let shown = seen(&learned(&mac, "leads the pilot"));
    let text = std::fs::read_to_string(path(&mac, ANA)).unwrap();
    std::fs::write(
        path(&mac, ANA),
        text.replace("leads the pilot", "leads two pilots"),
    )
    .unwrap();
    let before = files(&mac.0.home.0.join("kb"));
    let link = Do::Link {
        said: "Acme".into(),
        was: None,
        to: Some("acme".into()),
    };
    for does in [Do::Undo, Do::Wrong, link, Do::NotPrivate] {
        let did = act(&mac, &mut held, &shown, &does).unwrap();
        assert_eq!(did.what, What::Changed);
    }
    assert_eq!(files(&mac.0.home.0.join("kb")), before);
    assert_eq!(learned(&mac, "leads two pilots").row.fact, shown.fact);
}

/// AC-79 (R-112).
#[tokio::test]
async fn keep_when_off() {
    let mac = mac();
    learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
    *mac.0.on.lock().unwrap() = None;
    let requests = mac.asked().len();
    let mut held = Held::default();
    assert_eq!(
        say(&mac, &mut held, "leads the pilot", &Say::Keep).what,
        What::Done
    );
    assert_eq!(mac.asked().len(), requests);
    assert!(is_learned(&mac, "leads the pilot"));

    // Its chat is gone.
    let mac = self::mac();
    let chat = learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
    mac.chats(|h| h.delete_thread(chat));
    let did = say(&mac, &mut held, "leads the pilot", &Say::Keep);
    assert_eq!(did.what, What::ChatGone);
    assert!(!waits(&mac, "leads the pilot") && !is_learned(&mac, "leads the pilot"));

    // From another kind of source, which nobody can ask yet.
    let mac = self::mac();
    learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
    let mut store = mac.0.home.store();
    let mut all = store.waiting().unwrap();
    all[0].1.from.kind = SourceKind::Mail;
    store.accept(&all, "").unwrap();
    assert_eq!(
        say(&mac, &mut held, "leads the pilot", &Say::Keep).what,
        What::Off
    );
    assert!(waits(&mac, "leads the pilot") && !is_learned(&mac, "leads the pilot"));

    // History cannot be read.
    let mac = self::mac();
    learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
    mac.0
        .no_history
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let did = say(&mac, &mut held, "leads the pilot", &Say::Keep);
    assert_eq!(did.what, What::NoHistory);
    assert!(waits(&mac, "leads the pilot") && !is_learned(&mac, "leads the pilot"));
}

/// AC-80 (R-113).
#[tokio::test]
async fn says_what_it_cannot_read() {
    let mac = mac();
    learn(
        &mac,
        vec![
            plain("Ana Ruiz", "leads the pilot"),
            plain("Acme", "has a new door"),
        ],
    )
    .await;
    let mut held = Held::default();
    say(&mac, &mut held, "leads the pilot", &Say::Keep);
    say(&mac, &mut held, "has a new door", &Say::Keep);
    assert_eq!(
        (open(&mac).unwrap().unread, open(&mac).unwrap().missing),
        (0, vec![])
    );

    let acme = path(&mac, "organisations/Acme.md");
    let text = std::fs::read_to_string(&acme).unwrap();
    std::fs::write(&acme, "no header").unwrap();
    let page = open(&mac).unwrap();
    assert_eq!((page.unread, page.missing.len()), (1, 0));
    std::fs::write(&acme, text).unwrap();
    std::fs::remove_file(path(&mac, ANA)).unwrap();
    let page = open(&mac).unwrap();
    assert_eq!(
        (page.unread, page.missing),
        (0, vec!["Ana Ruiz".to_owned()])
    );

    // A waiting fact whose row is broken.
    learn(&mac, vec![plain("Acme", "has a blue gate")]).await;
    assert_eq!(open(&mac).unwrap().unread, 0);
    let db = rusqlite::Connection::open(mac.0.home.0.join("knowledge.sqlite3")).unwrap();
    let broken = db.execute("UPDATE fact SET body = '{}'", []).unwrap();
    assert_eq!((broken, open(&mac).unwrap().unread), (1, 1));

    // Somebody else's folder: nothing is made or read in it.
    let mac = self::mac();
    std::fs::remove_dir_all(path(&mac, ".hyperme")).unwrap();
    let before = files(&mac.0.home.0.join("kb"));
    let page = open(&mac).unwrap();
    assert!(page.closed.is_some());
    assert_eq!(files(&mac.0.home.0.join("kb")), before);
}

/// AC-90 (L-4): not asked again from another chat, of a page and of a name that has none; and what is
/// kept of it are marks.
#[tokio::test]
async fn not_asked_again() {
    let mac = mac();
    let facts = || {
        vec![
            plain("Ana Ruiz", "juggles seven oranges"),
            plain("Kim Sample", "paints purple fences"),
        ]
    };
    learn(&mac, facts()).await;
    let mut held = Held::default();
    let first = say(&mac, &mut held, "juggles seven oranges", &Say::Discard);
    say(&mac, &mut held, "paints purple fences", &Say::Discard);
    held.clear();
    for words in ["juggles", "purple"] {
        no_byte_of(&mac.0.home, words);
    }
    learn(&mac, facts()).await;
    assert_eq!(count(&mac).unwrap(), 0);
    assert!(first.undo.is_some());

    // Taken back, it can be asked again.
    let mac = self::mac();
    learn(&mac, facts()).await;
    let did = say(&mac, &mut held, "juggles seven oranges", &Say::Discard);
    take_back(&mac, &mut held, did.undo.unwrap()).unwrap();
    assert!(waits(&mac, "juggles seven oranges"));
    assert!(mac.0.home.store().discarded().unwrap().is_empty());
}

/// R-106: in the words, the page's name and the words it comes from.
#[tokio::test]
async fn what_search_finds() {
    let mac = mac();
    learn(
        &mac,
        vec![
            plain("Ana Ruiz", "leads the pilot"),
            plain("Kim Sample", "pays the bill"),
        ],
    )
    .await;
    let mut held = Held::default();
    say(&mac, &mut held, "leads the pilot", &Say::Keep);
    for (words, waiting, learned) in [
        ("PILOT", 0, 1),
        ("bill", 1, 0),
        ("kim s", 1, 1),
        (" met ", 1, 1),
        ("ruiz", 1, 1),
        ("nothing like it", 0, 0),
        ("", 1, 1),
    ] {
        let page = view(&mac, words, 50, false).unwrap();
        assert_eq!(
            (page.waiting.len(), page.learned.len()),
            (waiting, learned),
            "{words}"
        );
    }
}

const READY: &str = r#"
[learning]
month_usd = 5
[learning.model]
provider = "anthropic"
model = "claude-sonnet-5-5"
reasoning = "low"
"#;
const NOW: &str = "2026-03-03T10:00:00Z";

/// AC-81 (R-115, R-116).
#[test]
fn the_switch() {
    let is = |text: &str| {
        let config = Config::parse(text, std::path::Path::new("config.toml")).unwrap();
        (config.from_chat(), config.learning.questions.since)
    };
    let set = |text: &str, what| set_learning(text, what).unwrap();
    let turn_on = SetLearning::Questions(Some(NOW));

    // Not without a model, a limit and chats that are kept; nor at a moment that is none.
    let nothing = DEFAULT_CONFIG.to_owned();
    assert_eq!(is(&nothing), (FromChat::NoModel, None));
    let ready = format!("{DEFAULT_CONFIG}{READY}");
    let no_limit = set(&ready, SetLearning::Month(None));
    assert_eq!(is(&no_limit), (FromChat::NoLimit, None));
    let gone = ready.replace("claude-sonnet-5-5", "claude-unheard-of");
    assert_eq!(is(&gone), (FromChat::ModelGone, None));
    let no_chats = set(&ready, SetLearning::KeepChats(false));
    assert_eq!(is(&no_chats), (FromChat::NoChats, None));
    for text in [&nothing, &no_limit, &gone, &no_chats] {
        set_learning(text, turn_on).unwrap_err();
    }
    assert_eq!(is(&ready), (FromChat::Off, None));
    set_learning(&ready, SetLearning::Questions(Some("today"))).unwrap_err();

    let on = set(&ready, turn_on);
    assert_eq!(is(&on), (FromChat::On, Some(NOW.to_owned())));
    // The yes is to the provider and the model on the screen, and to no other.
    let shown = ("anthropic", "claude-sonnet-5-5");
    assert_eq!(say_yes(&ready, NOW, shown).unwrap(), on);
    for other in [("groq", shown.1), (shown.0, "claude-haiku-5-5")] {
        say_yes(&ready, NOW, other).unwrap_err();
    }
    // Keep chats is turned off where nobody ever set learning too.
    let never = set(&nothing, SetLearning::KeepChats(false));
    assert_eq!(is(&never), (FromChat::NoChats, None));
    // Pressed again, it began the first time.
    let later = SetLearning::Questions(Some("2026-04-04T10:00:00Z"));
    assert_eq!(set(&on, later), on);
    assert_eq!(
        is(&set(&on, SetLearning::Questions(None))),
        (FromChat::Off, None)
    );

    // What takes away something it needs turns it off, and putting it back does not turn it on.
    let models = Config::parse(&on, std::path::Path::new("config.toml")).unwrap();
    let models = models.models_to_learn_with();
    let was = ("anthropic".to_owned(), "claude-sonnet-5-5".to_owned());
    assert!(models.contains(&was));
    let (provider, model) = models.iter().find(|m| **m != was).unwrap();
    let other = SetLearning::Model { provider, model };
    let same = SetLearning::Model {
        provider: &was.0,
        model: &was.1,
    };
    for (take, give) in [
        (other, same),
        (SetLearning::Month(None), SetLearning::Month(Some(5.0))),
        (SetLearning::KeepChats(false), SetLearning::KeepChats(true)),
    ] {
        let off = set(&on, take);
        assert_eq!(is(&off).1, None, "{take:?}");
        assert_eq!(is(&set(&off, give)), (FromChat::Off, None), "{give:?}");
    }
    // The level was of the model before.
    let config = Config::parse(&set(&on, other), std::path::Path::new("config.toml")).unwrap();
    assert_eq!(config.learning.model.reasoning, None);
    // The same model, and another limit, change nothing of it.
    assert_eq!(set(&on, same), on);
    assert_eq!(is(&set(&on, SetLearning::Month(Some(7.5)))).0, FromChat::On);
    for limit in [0.0, -1.0, f64::NAN] {
        set_learning(&on, SetLearning::Month(Some(limit))).unwrap_err();
    }

    // An old yes in a file edited by hand.
    let edited = on.replace("claude-sonnet-5-5", "claude-unheard-of");
    let dropped = drop_old_yes(&edited).unwrap().unwrap();
    assert_eq!(is(&dropped).1, None);
    assert_eq!(drop_old_yes(&on).unwrap(), None);
    assert_eq!(drop_old_yes(&ready).unwrap(), None);
    // A yes in another form of the file is taken out by nothing here, so nothing is changed beside it.
    let since = format!("since = \"{NOW}\"");
    let inline = [
        (
            "[learning]\n",
            format!("[learning]\nquestions = {{ {since} }}\n"),
        ),
        ("[learning]\n", format!("[learning]\nquestions.{since}\n")),
    ];
    for (from, to) in inline {
        let by_hand = ready.replace(from, &to);
        assert_eq!(is(&by_hand).0, FromChat::On, "{to}");
        for what in [
            other,
            SetLearning::Questions(None),
            SetLearning::Month(None),
            SetLearning::KeepChats(false),
        ] {
            set_learning(&by_hand, what).unwrap_err();
        }
        let no_limit = by_hand.replace("month_usd = 5", "");
        drop_old_yes(&no_limit).unwrap_err();
    }
    // It does not come on again with what brings back the missing part either.
    for (from, to, give) in [
        ("month_usd = 5", "", SetLearning::Month(Some(5.0))),
        (
            "keep_chats = true",
            "keep_chats = false",
            SetLearning::KeepChats(true),
        ),
        ("claude-sonnet-5-5", "claude-unheard-of", same),
    ] {
        assert!(on.contains(from), "{from}");
        let back = set(&on.replace(from, to), give);
        assert_eq!(is(&back), (FromChat::Off, None), "{give:?}");
    }
}

/// AC-82 (R-117): each reason, and until when it is one.
#[tokio::test]
async fn why_it_stopped() {
    type Limit = fn(&Mac);
    let month: Limit = |mac| mac.0.on.lock().unwrap().as_mut().unwrap().month_usd = 0.000_001;
    let day: Limit = |mac| mac.0.on.lock().unwrap().as_mut().unwrap().reads_a_day = 0;
    let key: Limit = |mac| mac.0.fails.lock().unwrap().push_back(ErrorKind::Auth);
    for (limit, why) in [
        (month, Stopped::Month),
        (day, Stopped::Day),
        (key, Stopped::Refused),
    ] {
        let mac = mac();
        limit(&mac);
        mac.asks(LEADS);
        look(&mac).await.unwrap();
        let last = *mac.0.ended.lock().unwrap().last().unwrap();
        assert_eq!(stopped(last, NOW, NOW), Some(why));
        let tomorrow = stopped(last, NOW, "2026-03-04T00:00:00Z");
        assert_eq!(tomorrow, Some(why).filter(|why| *why != Stopped::Day));
        let next_month = stopped(last, NOW, "2026-04-03T10:00:00Z");
        assert_eq!(next_month, Some(why).filter(|why| *why == Stopped::Refused));
    }
    assert_eq!(stopped(Outcome::GaveUp, NOW, NOW), None);
    // No month has room for one read when the limit is less than its answer may cost.
    let ready = format!("{DEFAULT_CONFIG}{READY}");
    let on = set_learning(&ready, SetLearning::Questions(Some(NOW))).unwrap();
    for (limit, low) in [(0.01, true), (5.0, false)] {
        let text = set_learning(&on, SetLearning::Month(Some(limit))).unwrap();
        let config = Config::parse(&text, "config.toml".as_ref()).unwrap();
        let on = config.learns_from_questions().unwrap();
        assert_eq!(too_low(&on), low, "{limit}");
    }
    // The reason stays until a read shows that it is over.
    let read = Outcome::Read {
        saved: 0,
        waiting: 1,
        more: false,
    };
    assert_eq!(worth_keeping(Outcome::Month), Some(Some(Outcome::Month)));
    assert_eq!(worth_keeping(Outcome::Busy), None);
    assert_eq!(worth_keeping(read), Some(None));
}

/// R-115: what this month cost, and nothing made to say it.
#[tokio::test]
async fn what_it_cost() {
    let mac = mac();
    assert!((spent_usd(&mac).unwrap()).abs() < f64::EPSILON);
    learn(&mac, vec![plain("Ana Ruiz", "paints fences")]).await;
    let (millionths, _) = mac.spent();
    assert!(millionths > 0);
    #[expect(clippy::cast_precision_loss, reason = "a small sum")]
    let dollars = millionths as f64 / 1_000_000.0;
    assert!((spent_usd(&mac).unwrap() - dollars).abs() < 1e-9);
}

/// Writes down every event, as the app's log would.
struct Log(Arc<Mutex<String>>);

impl tracing::field::Visit for Log {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        *self.0.lock().unwrap() += &format!("{field}={value:?}\n");
    }
}

impl tracing::Subscriber for Log {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        span.record(&mut Log(self.0.clone()));
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, values: &tracing::span::Record<'_>) {
        values.record(&mut Log(self.0.clone()));
    }
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        event.record(&mut Log(self.0.clone()));
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// AC-84 (R-79): neither in the log nor in what a panic or an error would print.
#[tokio::test]
async fn no_words_in_the_log() {
    let log = Arc::new(Mutex::new(String::new()));
    let _log = tracing::subscriber::set_default(Log(log.clone()));
    // With one listener alive, tracing asks only the thread that first meets a line, and another
    // test's thread, which has none, would turn that line off here too. With two it asks them all.
    let _second = tracing::Dispatch::new(tracing::subscriber::NoSubscriber::new());
    let mac = mac();
    let facts = vec![
        plain("Ana Ruiz", "juggles oranges"),
        plain("Kim Sample", "paints fences"),
        plain("Ana Ruiz", "whistles loudly"),
    ];
    learn(&mac, facts).await;
    let mut held = Held::default();
    let mut said = String::new();
    let people = path(&mac, "people");
    mode(&people, 0o555);
    let late = say(&mac, &mut held, "whistles loudly", &Say::Keep);
    let failed = open(&mac).unwrap();
    mode(&people, 0o755);
    said += &format!("{late:?} {failed:?} {:?}", failed.closed);
    for (words, answer) in [
        ("juggles oranges", Say::Keep),
        ("paints fences", Say::Is(Kind::Person)),
    ] {
        let row = row(&mac, words);
        said += &format!("{row:?} {:?} {:?} {answer:?}", row.seen, row.asks);
        said += &format!("{:?} {held:?}", say(&mac, &mut held, words, &answer));
    }
    let learned = learned(&mac, "juggles oranges");
    said += &format!("{learned:?} {:?}", learned.row);
    said += &format!("{:?}", act(&mac, &mut held, &seen(&learned), &Do::Wrong));
    said += &format!("{:?}", open(&mac).unwrap());
    let left = Did {
        what: What::Done,
        undo: None,
        left: vec!["people/Kim Sample.md".into()],
    };
    said += &format!("{left:?}");
    let log = log.lock().unwrap().clone();
    // It was listening.
    assert!(log.contains("looked at"), "{log}");
    for word in ["juggles", "paints", "whistles", "Kim", "Ruiz", "met"] {
        assert!(!log.contains(word), "{word}: {log}");
        assert!(!said.contains(word), "{word}: {said}");
    }
}

/// Not a check of a budget: it prints what the page costs with 10,000 facts, which decides whether its
/// list gets an answer of its own (`learned.md`, section 4).
#[tokio::test]
#[ignore = "a measurement, run by hand"]
async fn ten_thousand_facts() {
    use hyperme_core::knowledge::change::{Change, Detail, PageEdit};
    use hyperme_core::knowledge::page::{LineEdit, Placed, Section};
    let mac = mac();
    let mut folder = mac.0.home.folder();
    for n in 0..200 {
        let (id, page) = (format!("p{n}"), format!("people/Person {n}.md"));
        write(&mac, &page, &id, "person", "");
        let facts: Vec<_> = (0..50).map(|m| format!("f{n:0>4}{m:0>5}")).collect();
        let edit = |fact: &String| PageEdit {
            page: id.clone(),
            path: page.clone(),
            edit: LineEdit {
                fact: fact.clone(),
                from: None,
                to: Some(Placed {
                    section: Section::Now,
                    line: format!("- says {fact} about the work (2026-03-01) ^{fact}"),
                }),
            },
        };
        let detail = |fact: &String| Detail {
            fact: fact.clone(),
            said: format!("they said {fact} about the work"),
            ..Detail::default()
        };
        let change = Change {
            id: format!("c{n}"),
            at: NOW.into(),
            edits: facts.iter().map(edit).collect(),
            details: facts.iter().map(detail).collect(),
            ..Change::default()
        };
        folder.commit(&change).unwrap();
    }
    learn(&mac, vec![plain("Ana Ruiz", "leads the pilot")]).await;
    for what in ["open", "keep", "open"] {
        let start = std::time::Instant::now();
        if what == "keep" {
            say(&mac, &mut Held::default(), "leads the pilot", &Say::Keep);
        } else {
            assert!(open(&mac).unwrap().learned.len() >= 10_000);
        }
        println!("{what}: {:?}", start.elapsed());
    }
    let start = std::time::Instant::now();
    count(&mac).unwrap();
    println!("count: {:?}", start.elapsed());
}

/// AC-109 (R-144): a folder that is really in a service's place, by a link of its own or of a folder above
/// it, is said to be in that service. The usual one is not, and nothing is said of what is not known.
#[test]
fn a_synced_folder() {
    let home = kb_home::home();
    let at = |place: &str| home.0.join("user").join(place);
    std::fs::create_dir_all(at("")).unwrap();
    let folder = at("HyperMe");
    let says = || service_of(&folder, &at("")).map(Service::place);
    assert_eq!(says(), None, "not there yet");
    std::fs::create_dir(&folder).unwrap();
    assert_eq!(says(), None);
    std::fs::remove_dir(&folder).unwrap();
    let other = "a place that a cloud service syncs";
    for (place, said) in [
        (
            "Library/Mobile Documents/com~apple~CloudDocs/Notes",
            "iCloud Drive",
        ),
        ("Library/CloudStorage/Dropbox/Notes", "Dropbox"),
        (
            "Library/CloudStorage/GoogleDrive-me@example.com/My Drive",
            "Google Drive",
        ),
        ("Library/CloudStorage/OneDrive-Personal", "OneDrive"),
        ("Library/CloudStorage/Box-Box/Notes", "Box"),
        ("Library/CloudStorage/Boxes/Notes", other),
        ("Dropbox/Notes", "Dropbox"),
        ("Google Drive/Notes", "Google Drive"),
        ("OneDrive/Notes", "OneDrive"),
        ("Box/Notes", "Box"),
    ] {
        std::fs::create_dir_all(at(place)).unwrap();
        std::os::unix::fs::symlink(at(place), &folder).unwrap();
        assert_eq!(says(), Some(said), "{place}");
        std::fs::remove_file(&folder).unwrap();
    }
    // "Documents" is in iCloud only with its link there, whichever way the folder comes to it.
    std::fs::create_dir_all(at("Documents/Notes")).unwrap();
    let cloud = "Library/Mobile Documents/com~apple~CloudDocs/Documents";
    for on in [false, true] {
        if on {
            std::os::unix::fs::symlink(at("Documents"), at(cloud)).unwrap();
            std::os::unix::fs::symlink(at(cloud).join("Notes"), &folder).unwrap();
            assert_eq!(says(), Some("iCloud Drive"));
            std::fs::remove_file(&folder).unwrap();
        }
        std::os::unix::fs::symlink(at("Documents/Notes"), &folder).unwrap();
        assert_eq!(says(), on.then_some("iCloud Drive"));
        std::fs::remove_file(&folder).unwrap();
    }
    // The old place of Dropbox is a link to the new one.
    std::fs::remove_dir_all(at("Dropbox")).unwrap();
    std::os::unix::fs::symlink(at("Library/CloudStorage/Dropbox"), at("Dropbox")).unwrap();
    std::os::unix::fs::symlink(at("Dropbox"), &folder).unwrap();
    assert_eq!(says(), Some("Dropbox"));
    // A link above it, and the folder not made yet.
    let linked = at("linked");
    std::os::unix::fs::symlink(at("OneDrive"), &linked).unwrap();
    let said = service_of(&linked.join("HyperMe"), &at("")).map(Service::place);
    assert_eq!(said, Some("OneDrive"));
}
