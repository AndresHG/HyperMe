//! A line the user deletes in the files (spec 12, `by-hand.md`, AC-104 to AC-114): what is seen as gone,
//! what never is, and what comes back. On a real folder, with facts an invented model wrote down.

mod kb_home;
mod kb_mac;

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use hyperme_core::knowledge::change::{ByHand, Change, NewPage, PageEdit};
use hyperme_core::knowledge::fact::Page as PageOf;
use hyperme_core::knowledge::merge::merge;
use hyperme_core::knowledge::page::{LineEdit, Placed, Section};
use hyperme_core::knowledge::remember::Told;
use hyperme_platform::deleted;
use hyperme_platform::forgetting::{forget, look as card};
use hyperme_platform::knowledge_page::{
    Did, Do, Held, Learned, Say, What, act, answer, open, take_back, view,
};
use hyperme_platform::knowledge_store::{Disk, KnowledgeStore, StoreError};
use hyperme_platform::learned::{self as rows, State};
use hyperme_platform::remembering::{Answer, Moment, Why, replace, tell};
use kb_home::{Home, Stops, files, no_byte_of};
use kb_mac::{MINUTE, Mac, fact, is_learned, learn, learned, mac, path, plain, seen};
use serde_json::{Value, json};
use time::macros::datetime;

const ANA: &str = "people/Ana Ruiz.md";
const ACME: &str = "organisations/Acme.md";
/// On two pages: of Ana, and it names Acme.
const SIGNS: &str = "signs the offer of Acme";
const LEADS: &str = "leads the pilot";

fn of_two(about: &str, sentence: &str) -> Value {
    let acme = json!({"said": "Acme", "whole": "Acme", "other": ""});
    fact(Some(about), sentence, &json!({ "names": [acme] }))
}

/// Learns these, with the user's yes.
async fn keep(mac: &Mac, facts: Vec<Value>) {
    let all: Vec<String> = facts
        .iter()
        .map(|f| f["sentence"].as_str().unwrap().to_owned())
        .collect();
    learn(mac, facts).await;
    for words in all {
        let page = open(mac).unwrap();
        if let Some(row) = page.waiting.iter().find(|row| row.seen.words == words) {
            mac.later(MINUTE);
            answer(mac, &mut Held::default(), &row.seen, &Say::Keep).unwrap();
        }
        assert!(is_learned(mac, &words), "{words}");
    }
}

/// A Mac that knows both.
async fn knows_two() -> Mac {
    let mac = mac();
    keep(
        &mac,
        vec![of_two("Ana Ruiz", SIGNS), plain("Ana Ruiz", LEADS)],
    )
    .await;
    assert!(read(&mac, ACME).contains("signs the offer"));
    mac
}

fn read(mac: &Mac, page: &str) -> String {
    std::fs::read_to_string(path(mac, page)).unwrap()
}

/// Edits a page by hand. Its clock goes on, as the user's does.
fn by_hand(mac: &Mac, page: &str, edit: impl FnOnce(&str) -> String) {
    let was = read(mac, page);
    let now = edit(&was);
    assert_ne!(was, now, "nothing was edited");
    std::fs::write(path(mac, page), now).unwrap();
    mac.later(MINUTE);
}

/// Takes the line with these words off a page, and gives it.
fn cut(mac: &Mac, page: &str, words: &str) -> String {
    let text = read(mac, page);
    let line = text.lines().find(|line| line.contains(words)).unwrap();
    by_hand(mac, page, |text| text.replace(&format!("{line}\n"), ""));
    line.to_owned()
}

fn state(mac: &Mac, words: &str) -> Option<State> {
    let all = open(mac).unwrap().learned.into_iter();
    let mut all = all.filter(|one| one.row.words == words);
    all.next().map(|one| one.row.state)
}

/// What its row had said.
fn back(one: &Learned) -> Do {
    Do::PutBack {
        private: one.row.private,
    }
}

/// Puts it back, and it comes back private or not as its row had said (AC-116).
fn put_back(mac: &Mac, one: &Learned) -> Did {
    mac.later(MINUTE);
    let did = act(mac, &mut Held::default(), &seen(one), &back(one)).unwrap();
    let now = open(mac).unwrap().learned.into_iter();
    let mut now = now.filter(|now| now.row.fact == one.row.fact);
    assert_eq!(now.next().unwrap().row.private, one.row.private);
    did
}

fn log(home: &Home) -> String {
    std::fs::read_to_string(home.0.join("kb/.hyperme/log.jsonl")).unwrap()
}

fn mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn forgets(mac: &Mac, fact: &str) -> Vec<String> {
    mac.later(MINUTE);
    let (mut folder, mut store) = (mac.0.home.folder(), mac.0.home.store());
    let now = Moment {
        at: "2026-03-09T10:00:00Z",
        today: "2026-03-09",
    };
    let plan = card(&mut folder, &mut store, fact, now).unwrap();
    forget(&mut folder, &mut store, &plan, now).unwrap()
}

/// AC-104 (R-140, R-141): it goes from the other page too, both come back, and Forget leaves no word.
#[tokio::test]
async fn gone_from_both_and_back_on_both() {
    let mac = knows_two().await;
    let before = (read(&mac, ANA), read(&mac, ACME));
    cut(&mac, ANA, "signs the offer");
    let one = learned(&mac, SIGNS);
    assert_eq!(one.row.state, State::Deleted);
    assert_eq!(one.row.page, ("Ana Ruiz".to_owned(), "ana".to_owned()));
    assert!(one.row.deleted.as_ref().unwrap().1.is_empty());
    assert!(!read(&mac, ACME).contains("signs the offer"));
    // A note that only links to the line does not show the fact.
    let link = format!("see [[Ana Ruiz#^{}]]\n", one.row.fact);
    std::fs::write(path(&mac, "people/Shopping.md"), link).unwrap();
    let linked = learned(&mac, SIGNS).row.deleted.unwrap();
    assert!(linked.1.is_empty());
    assert_eq!(state(&mac, LEADS), Some(State::Current));

    // Looked at again: nothing more is written.
    let same = files(&mac.0.home.0.join("kb"));
    open(&mac).unwrap();
    assert_eq!(files(&mac.0.home.0.join("kb")), same);

    assert_eq!(put_back(&mac, &one).left, Vec::<String>::new());
    assert_eq!(state(&mac, SIGNS), Some(State::Current));
    let lines = |text: &str| {
        let mut all: Vec<_> = text.lines().map(str::to_owned).collect();
        all.sort();
        all
    };
    assert_eq!(lines(&read(&mac, ANA)), lines(&before.0));
    assert_eq!(lines(&read(&mac, ACME)), lines(&before.1));

    // Taken back with the ordinary Undo, it has no row.
    mac.later(MINUTE);
    let pilot = learned(&mac, LEADS);
    act(&mac, &mut Held::default(), &seen(&pilot), &Do::Undo).unwrap();
    assert_eq!(state(&mac, LEADS), None);

    cut(&mac, ANA, "signs the offer");
    let fact = learned(&mac, SIGNS).row.fact;
    assert!(forgets(&mac, &fact).is_empty());
    assert_eq!(state(&mac, SIGNS), None);
    no_byte_of(&mac.0.home, "signs the offer");
}

/// AC-105 (R-141).
#[tokio::test]
async fn not_proposed_again() {
    let mac = knows_two().await;
    cut(&mac, ANA, LEADS);
    learn(&mac, vec![plain("Ana Ruiz", LEADS)]).await;
    let waits = |mac: &Mac| {
        let page = open(mac).unwrap();
        page.waiting.iter().any(|row| row.seen.words == LEADS)
    };
    assert!(!waits(&mac));
    assert_eq!(state(&mac, LEADS), Some(State::Deleted));

    put_back(&mac, &learned(&mac, LEADS));
    assert!(
        !mac.0
            .home
            .folder()
            .struck()
            .unwrap()
            .iter()
            .any(|s| s.page == "ana")
    );

    // The line goes while the model answers.
    *mac.0.answering.lock().unwrap() = Some(Box::new(|mac: &Mac| {
        cut(mac, ANA, LEADS);
    }));
    learn(&mac, vec![plain("Ana Ruiz", LEADS)]).await;
    assert!(mac.0.answering.lock().unwrap().is_none());
    assert!(!waits(&mac));
    assert_eq!(state(&mac, LEADS), Some(State::Deleted));
}

/// AC-106 (R-143): each way a line can be where it was not, beside one that is truly deleted.
#[tokio::test]
async fn not_gone() {
    type Edit = fn(&Mac, &str);
    let moved: Edit = |mac, line| {
        by_hand(mac, ACME, |t| {
            t.replace("## Now\n\n", &format!("## Now\n\n{line}\n"))
        });
    };
    let code: Edit = |mac, line| by_hand(mac, ANA, |t| format!("{t}\n```\n{line}\n```\n"));
    let heading: Edit = |mac, line| by_hand(mac, ANA, |t| format!("{t}\n## Older\n\n{line}\n"));
    let reworded: Edit = |mac, line| {
        by_hand(mac, ANA, |t| {
            format!("{t}{}\n", line.replace("signs", "has signed"))
        });
    };
    let no_id: Edit = |mac, line| {
        by_hand(mac, ANA, |t| {
            format!("{t}{}\n", line.rsplit_once(" ^").unwrap().0)
        });
    };
    for (name, edit) in [
        ("moved", moved),
        ("in code", code),
        ("under another heading", heading),
        ("reworded", reworded),
        ("without its id", no_id),
    ] {
        let mac = knows_two().await;
        let text = read(&mac, ANA);
        let line = text
            .lines()
            .find(|l| l.contains("signs the offer"))
            .unwrap();
        let line = line.to_owned();
        // In one save with the other.
        std::fs::write(path(&mac, ANA), text.replace(&format!("{line}\n"), "")).unwrap();
        edit(&mac, &line);
        let acme = read(&mac, ACME);
        cut(&mac, ANA, LEADS);
        assert_eq!(state(&mac, LEADS), Some(State::Deleted), "{name}");
        assert_ne!(state(&mac, SIGNS), Some(State::Deleted), "{name}");
        assert_eq!(read(&mac, ACME), acme, "{name}");
        assert_eq!(log(&mac.0.home).matches("\"by_hand\"").count(), 1, "{name}");
    }
}

/// AC-106 (R-143): what HyperMe itself took away or moved, beside a line that is truly deleted.
#[tokio::test]
async fn not_gone_by_our_own() {
    for merge in [false, true] {
        let mac = knows_two().await;
        let (at, now) = if merge {
            merged(&mac);
            ("people/Ana R.md", Some(State::Current))
        } else {
            mac.later(MINUTE);
            let one = learned(&mac, SIGNS);
            act(&mac, &mut Held::default(), &seen(&one), &Do::Undo).unwrap();
            (ANA, None)
        };
        cut(&mac, at, LEADS);
        assert_eq!(state(&mac, LEADS), Some(State::Deleted), "{merge}");
        assert_eq!(state(&mac, SIGNS), now, "{merge}");
        let by_hand = log(&mac.0.home).matches("\"by_hand\"").count();
        assert_eq!(by_hand, 1, "{merge}");
    }
}

/// AC-106, AC-108 (R-142, R-128): a fact is forgotten while its page is away, with its line on it. No word
/// is left here, and when the page comes back it is said, and nothing more is written of it.
#[tokio::test]
async fn forgotten_while_its_page_is_away() {
    let mac = knows_two().await;
    let ana = read(&mac, ANA);
    std::fs::remove_file(path(&mac, ANA)).unwrap();
    let one = learned(&mac, SIGNS);
    assert_eq!(one.row.state, State::NoPage);
    assert!(forgets(&mac, &one.row.fact).is_empty());
    assert_eq!(state(&mac, SIGNS), None);
    no_byte_of(&mac.0.home, "signs the offer");

    std::fs::write(path(&mac, ANA), &ana).unwrap();
    cut(&mac, ANA, LEADS);
    let (left, acme) = (read(&mac, ANA), read(&mac, ACME));
    let page = open(&mac).unwrap();
    assert_eq!((page.not_gone.len(), page.gone), (1, 1));
    assert_eq!((read(&mac, ANA), read(&mac, ACME)), (left, acme));
    let log = log(&mac.0.home);
    assert!(!log.contains("signs the offer"));
    assert_eq!(log.matches("\"by_hand\"").count(), 1);
}

/// AC-106 (R-143): while a page cannot be read, and on a Mac that only reads, nothing is gone at all.
#[tokio::test]
async fn all_held_back() {
    let mac = knows_two().await;
    cut(&mac, ANA, LEADS);
    let acme = path(&mac, ACME);
    let before = files(&mac.0.home.0.join("kb/people"));
    mode(&acme, 0o000);
    let page = open(&mac).unwrap();
    assert_eq!((page.unread, &*page.no_text), (0, &["Acme".to_owned()][..]));
    assert_eq!(page.gone, 0);
    assert_eq!(files(&mac.0.home.0.join("kb/people")), before);
    assert!(!log(&mac.0.home).contains("\"by_hand\""));
    mode(&acme, 0o600);

    let writer = path(&mac, ".hyperme/writer");
    let ours = std::fs::read(&writer).unwrap();
    std::fs::write(&writer, "another-mac").unwrap();
    assert_eq!(open(&mac).unwrap().gone, 0);
    assert!(!log(&mac.0.home).contains("\"by_hand\""));
    std::fs::write(&writer, ours).unwrap();
    assert_eq!(open(&mac).unwrap().gone, 1);
}

/// AC-112 (R-146): on its own page, on another one, and in other words.
#[tokio::test]
async fn comes_back() {
    for (page, reword) in [(ANA, false), (ANA, true), (ACME, false)] {
        let mac = knows_two().await;
        let line = cut(&mac, ANA, "signs the offer");
        assert_eq!(state(&mac, SIGNS), Some(State::Deleted));
        let line = if reword {
            line.replace("signs", "has signed")
        } else {
            line
        };
        by_hand(&mac, page, |t| {
            t.replace("## Now\n\n", &format!("## Now\n\n{line}\n"))
        });
        let (own, ana) = (read(&mac, page), read(&mac, ANA));
        let now = if reword {
            "has signed the offer of Acme"
        } else {
            SIGNS
        };
        assert_eq!(state(&mac, now), Some(State::Current), "{page} {reword}");
        assert!(own.contains(&line));
        assert_eq!((read(&mac, page), read(&mac, ANA)), (own, ana), "{page}");
        if page == ANA {
            assert!(read(&mac, ACME).contains(&line), "{reword}");
        }
        assert!(mac.0.home.folder().struck().unwrap().is_empty());

        // Its Undo takes it from where it is now, and leaves words that the user wrote.
        mac.later(MINUTE);
        let (one, before) = (learned(&mac, now), mac.0.home.texts());
        let did = act(&mac, &mut Held::default(), &seen(&one), &Do::Undo);
        if reword {
            assert!(matches!(did, Err(Why::Edited)));
            assert_eq!(mac.0.home.texts(), before);
            continue;
        }
        did.unwrap();
        assert!(
            mac.0
                .home
                .texts()
                .values()
                .all(|t| !t.contains("the offer of"))
        );
    }
}

/// AC-112 (R-14): a line that came back with anything of the user's in it, its words the same, is theirs:
/// Undo changes nothing.
#[tokio::test]
async fn comes_back_with_a_small_edit() {
    for (was, now) in [
        ("(2026", "(2025"),
        (" ^", " #private ^"),
        ("[[Acme]]", "[[Acme|Acme]]"),
        ("signs", "Signs"),
        ("- ", "- [x] "),
    ] {
        let mac = knows_two().await;
        let line = cut(&mac, ANA, "signs the offer");
        assert_eq!(state(&mac, SIGNS), Some(State::Deleted));
        let theirs = line.replacen(was, now, 1);
        assert_ne!(theirs, line);
        by_hand(&mac, ANA, |t| {
            t.replace("## Now\n\n", &format!("## Now\n\n{theirs}\n"))
        });
        let all = open(&mac).unwrap().learned;
        let one = all.iter().find(|one| one.row.words != LEADS).unwrap();
        let before = mac.0.home.texts();
        mac.later(MINUTE);
        let did = act(&mac, &mut Held::default(), &seen(one), &Do::Undo);
        assert!(matches!(did, Err(Why::Edited)), "{now}");
        assert_eq!(mac.0.home.texts(), before, "{now}");
    }
}

/// R-146, R-141: a line that the user had taken off another page stays off, when the fact comes back by
/// itself and when it is put back.
#[tokio::test]
async fn a_copy_taken_off_stays_off() {
    for pressed in [false, true] {
        let mac = knows_two().await;
        cut(&mac, ACME, "signs the offer");
        let acme = read(&mac, ACME);
        open(&mac).unwrap();
        assert_eq!(read(&mac, ACME), acme);
        let line = cut(&mac, ANA, "signs the offer");
        assert_eq!(state(&mac, SIGNS), Some(State::Deleted));
        if pressed {
            assert!(put_back(&mac, &learned(&mac, SIGNS)).left.is_empty());
        } else {
            by_hand(&mac, ANA, |t| {
                t.replace("## Now\n\n", &format!("## Now\n\n{line}\n"))
            });
        }
        assert_eq!(state(&mac, SIGNS), Some(State::Current));
        assert!(read(&mac, ANA).contains(&line));
        assert_eq!(read(&mac, ACME), acme, "{pressed}");
    }
}

/// AC-112 (R-26): a private mark that the user put only on the other page's line is there again with it.
#[tokio::test]
async fn a_mark_on_the_other_page_comes_back() {
    for reword in [false, true] {
        let mac = knows_two().await;
        by_hand(&mac, ACME, |t| {
            let line = t.lines().find(|l| l.contains("signs the offer")).unwrap();
            t.replace(line, &line.replace(" ^", " #private ^"))
        });
        let acme = read(&mac, ACME);
        open(&mac).unwrap();
        assert_eq!(read(&mac, ACME), acme);
        let line = cut(&mac, ANA, "signs the offer");
        assert!(!line.contains("#private"));
        assert_eq!(state(&mac, SIGNS), Some(State::Deleted));
        assert!(!read(&mac, ACME).contains("signs the offer"));
        let line = line.replace("signs", if reword { "has signed" } else { "signs" });
        by_hand(&mac, ANA, |t| {
            t.replace("## Now\n\n", &format!("## Now\n\n{line}\n"))
        });
        open(&mac).unwrap();
        let marked = line.replace(" ^", " #private ^");
        assert!(read(&mac, ACME).contains(&marked), "{reword}");
        assert!(read(&mac, ANA).contains(&line), "{reword}");
    }
}

/// AC-116: what the row says is of the fact's own page. A mark that only the other page's line had comes
/// back there with it.
#[tokio::test]
async fn a_mark_only_on_the_other_page() {
    let mac = knows_two().await;
    by_hand(&mac, ACME, |t| {
        let line = t.lines().find(|l| l.contains("signs the offer")).unwrap();
        t.replace(line, &line.replace(" ^", " #private ^"))
    });
    let acme = read(&mac, ACME);
    open(&mac).unwrap();
    let line = cut(&mac, ANA, "signs the offer");
    let one = learned(&mac, SIGNS);
    assert!(!one.row.private);
    assert!(put_back(&mac, &one).left.is_empty());
    assert!(read(&mac, ANA).contains(&line) && !line.contains("#private"));
    assert_eq!(read(&mac, ACME), acme);
}

/// AC-112 (R-26): a private line that is typed again without its mark is still private on the other page.
#[tokio::test]
async fn back_without_its_mark() {
    for reword in [false, true] {
        let mac = mac();
        let acme = json!({"said": "Acme", "whole": "Acme", "other": ""});
        let more = json!({ "names": [acme], "sensitive": true });
        keep(&mac, vec![fact(Some("Ana Ruiz"), SIGNS, &more)]).await;
        let line = cut(&mac, ANA, "signs the offer");
        assert!(line.contains(" #private"), "{line}");
        open(&mac).unwrap();
        assert!(!read(&mac, ACME).contains("signs the offer"));
        let line = line.replace(" #private", "");
        let line = line.replace("signs", if reword { "has signed" } else { "signs" });
        by_hand(&mac, ANA, |t| {
            t.replace("## Now\n\n", &format!("## Now\n\n{line}\n"))
        });
        open(&mac).unwrap();
        let acme = read(&mac, ACME);
        let there = acme.lines().find(|l| l.contains("the offer")).unwrap();
        assert!(there.contains("#private"), "{there}");
        assert!(read(&mac, ANA).contains(&line), "{reword}");
    }
}

/// AC-116 (R-26): a private mark that the user typed is known once it was seen, so the line comes back
/// with it, also when they changed other words of it: then as Hyper last wrote it, and no more. It is said
/// once, without words, and the line is still theirs.
#[tokio::test]
async fn a_mark_by_hand_comes_back() {
    for reword in [false, true] {
        let mac = knows_two().await;
        by_hand(&mac, ANA, |t| {
            let line = t.lines().find(|l| l.contains("signs the offer")).unwrap();
            let marked = line.replace(" ^", " #private ^");
            let marked = if reword {
                marked.replace("signs", "has signed")
            } else {
                marked
            };
            t.replace(line, &marked)
        });
        let pages = mac.0.home.texts();
        let words = if reword {
            "has signed the offer of Acme"
        } else {
            SIGNS
        };
        let one = learned(&mac, words);
        assert!(one.row.private);
        let same = files(&mac.0.home.0.join("kb"));
        mac.later(MINUTE);
        open(&mac).unwrap();
        assert_eq!(files(&mac.0.home.0.join("kb")), same, "written again");
        assert_eq!(mac.0.home.texts(), pages);
        let did = act(&mac, &mut Held::default(), &seen(&one), &Do::Undo);
        assert!(matches!(did, Err(Why::Edited)));
        assert_eq!(mac.0.home.texts(), pages);

        let line = cut(&mac, ANA, "the offer");
        assert!(line.contains(" #private"));
        assert!(!read(&mac, ACME).contains("has signed"));
        let gone = learned(&mac, SIGNS);
        assert_eq!((gone.row.state, gone.row.private), (State::Deleted, true));
        assert!(put_back(&mac, &gone).left.is_empty());
        let line = line.replace("has signed", "signs");
        assert!(read(&mac, ANA).contains(&line), "{reword}");
        let acme = read(&mac, ACME);
        let there = acme
            .lines()
            .find(|l| l.contains("signs the offer"))
            .unwrap();
        assert!(there.contains(" #private"), "{there}");
        assert!(!log(&mac.0.home).contains("has signed"));
        forgets(&mac, &gone.row.fact);
        no_byte_of(&mac.0.home, "signs the offer");
    }
}

/// AC-116: also typed after the id, where the line is no fact's any more; while another page cannot be
/// read; when the user took it off in the file again, which R-26 leaves to Learned; and on a line that
/// was deleted before, typed again and deleted again.
#[tokio::test]
async fn each_mark_by_hand_is_known() {
    for (how, before) in [
        ("after the id", false),
        ("a page unread", false),
        ("taken off", false),
        ("after the id", true),
        ("a page unread", true),
    ] {
        let mac = knows_two().await;
        let line = read(&mac, ANA);
        let line = line
            .lines()
            .find(|l| l.contains("signs the offer"))
            .unwrap();
        let typed = if how == "after the id" {
            format!("{line} #private")
        } else {
            line.replace(" ^", " #private ^")
        };
        if before {
            let whole = read(&mac, ANA);
            cut(&mac, ANA, "signs the offer");
            open(&mac).unwrap();
            by_hand(&mac, ANA, |_| whole.clone());
        }
        by_hand(&mac, ANA, |t| t.replace(line, &typed));
        if how == "a page unread" {
            mode(&path(&mac, ACME), 0o000);
        }
        open(&mac).unwrap();
        mode(&path(&mac, ACME), 0o600);
        if how == "taken off" {
            by_hand(&mac, ANA, |t| t.replace(" #private ^", " ^"));
            // While it is there, it is as it stands.
            assert!(!learned(&mac, SIGNS).row.private);
        }
        cut(&mac, ANA, "signs the offer");
        let gone = learned(&mac, SIGNS);
        assert_eq!((gone.row.state, gone.row.private), (State::Deleted, true));
        assert!(put_back(&mac, &gone).left.is_empty());
        for page in [ANA, ACME] {
            let text = read(&mac, page);
            let line = text
                .lines()
                .find(|l| l.contains("signs the offer"))
                .unwrap();
            assert!(line.contains(" #private ^"), "{how}, {before}: {line}");
        }
    }
}

/// AC-116 (R-14): a line with the user's mark is theirs, and Undo changes nothing, also once it was put
/// back.
#[tokio::test]
async fn no_undo_of_their_mark() {
    for back in [false, true] {
        let mac = knows_two().await;
        by_hand(&mac, ANA, |t| {
            let line = t.lines().find(|l| l.contains("signs the offer")).unwrap();
            t.replace(line, &line.replace(" ^", " #private ^"))
        });
        open(&mac).unwrap();
        if back {
            cut(&mac, ANA, "signs the offer");
            assert!(put_back(&mac, &learned(&mac, SIGNS)).left.is_empty());
        }
        let (one, before) = (learned(&mac, SIGNS), mac.0.home.texts());
        assert!(one.row.private, "{back}");
        mac.later(MINUTE);
        let did = act(&mac, &mut Held::default(), &seen(&one), &Do::Undo);
        assert!(matches!(did, Err(Why::Edited)), "{back}");
        assert_eq!(mac.0.home.texts(), before, "{back}");
    }
}

/// AC-116 (owner, 1 January 2027): a mark typed and its line deleted before HyperMe looked again was never
/// seen. The row says that it comes back without one, and so it does.
#[tokio::test]
async fn a_mark_never_seen() {
    let mac = knows_two().await;
    by_hand(&mac, ANA, |t| {
        let line = t.lines().find(|l| l.contains("signs the offer")).unwrap();
        t.replace(line, &line.replace(" ^", " #private ^"))
    });
    assert!(cut(&mac, ANA, "signs the offer").contains("#private"));
    let one = learned(&mac, SIGNS);
    assert!(!one.row.private);
    assert!(put_back(&mac, &one).left.is_empty());
    let ana = read(&mac, ANA);
    assert!(ana.contains("signs the offer") && !ana.contains("#private"));
}

/// AC-116: a row read before the line came back without its mark and went again. It had said private, so its
/// press writes nothing.
#[tokio::test]
async fn a_row_that_said_otherwise() {
    let mac = knows_two().await;
    by_hand(&mac, ANA, |t| {
        let line = t.lines().find(|l| l.contains("signs the offer")).unwrap();
        t.replace(line, &line.replace(" ^", " #private ^"))
    });
    open(&mac).unwrap();
    let line = cut(&mac, ANA, "signs the offer");
    let old = learned(&mac, SIGNS);
    assert!(old.row.private);
    by_hand(&mac, ANA, |t| {
        let line = line.replace(" #private ^", " ^");
        t.replace("## Now\n\n", &format!("## Now\n\n{line}\n"))
    });
    open(&mac).unwrap();
    cut(&mac, ANA, "signs the offer");
    let now = learned(&mac, SIGNS);
    assert!(!now.row.private);
    let before = files(&mac.0.home.0.join("kb"));
    mac.later(MINUTE);
    let did = act(&mac, &mut Held::default(), &seen(&old), &back(&old)).unwrap();
    assert_eq!(did.what, What::Changed);
    assert_eq!(files(&mac.0.home.0.join("kb")), before);
    assert!(put_back(&mac, &now).left.is_empty());
}

/// AC-116 (R-26): on a page where the user has other words for it, Put back leaves them and the mark.
#[tokio::test]
async fn a_mark_beside_their_own_words() {
    let mac = knows_two().await;
    by_hand(&mac, ACME, |t| {
        t.replace("signs the offer", "will sign the offer")
    });
    by_hand(&mac, ANA, |t| {
        let line = t.lines().find(|l| l.contains("signs the offer")).unwrap();
        t.replace(line, &line.replace(" ^", " #private ^"))
    });
    open(&mac).unwrap();
    cut(&mac, ANA, "signs the offer");
    put_back(&mac, &learned(&mac, SIGNS));
    let acme = read(&mac, ACME);
    let line = acme
        .lines()
        .find(|l| l.contains("will sign the offer"))
        .unwrap();
    assert!(line.contains(" #private ^"), "{line}");
    assert!(read(&mac, ANA).contains(" #private ^"));
}

/// AC-112: two lines of it at home are the user's, and neither is touched, also when they differ.
#[tokio::test]
async fn comes_back_twice() {
    for marked in [None, Some(ANA), Some(ACME)] {
        let mac = knows_two().await;
        let line = cut(&mac, ANA, "signs the offer");
        open(&mac).unwrap();
        for page in [ANA, ACME] {
            let line = if marked == Some(page) {
                line.replace(" ^", " #private ^")
            } else {
                line.clone()
            };
            by_hand(&mac, page, |t| {
                t.replace("## Now\n\n", &format!("## Now\n\n{line}\n"))
            });
        }
        let before = mac.0.home.texts();
        assert_eq!(state(&mac, SIGNS), Some(State::Current), "{marked:?}");
        assert_eq!(mac.0.home.texts(), before, "{marked:?}");
        assert!(mac.0.home.folder().struck().unwrap().is_empty());
    }
}

/// AC-112 (R-128): what was forgotten is never spread again, nor are its words written in the log.
#[tokio::test]
async fn forgotten_and_back() {
    let mac = knows_two().await;
    let line = cut(&mac, ANA, "signs the offer");
    let fact = learned(&mac, SIGNS).row.fact;
    forgets(&mac, &fact);
    by_hand(&mac, ANA, |t| {
        t.replace("## Now\n\n", &format!("## Now\n\n{line}\n"))
    });
    let (acme, before) = (read(&mac, ACME), log(&mac.0.home));
    let page = open(&mac).unwrap();
    assert_eq!(page.not_gone.len(), 1);
    // It is not in Learned, so it cannot be forgotten again from there.
    assert!(!page.not_gone[0].again);
    assert_eq!(read(&mac, ACME), acme);
    assert_eq!(log(&mac.0.home), before);
    assert!(!before.contains("signs the offer"));
}

/// AC-113 (R-145): however old it is.
#[tokio::test]
async fn told_at_the_top() {
    let mac = knows_two().await;
    // Fewer reads than a day may have.
    for ten in 0..7 {
        let books = (0..10).map(|n| format!("reads book number {}", ten * 10 + n));
        let books = books.map(|words| plain("Ana Ruiz", &words)).collect();
        keep(&mac, books).await;
    }
    cut(&mac, ANA, LEADS);
    let page = open(&mac).unwrap();
    assert!(page.learned.iter().position(|one| one.row.words == LEADS) > Some(60));
    assert_eq!(page.gone, 1);
    let page = view(&mac, "", 50, true).unwrap();
    let left: Vec<_> = page.learned.iter().map(|one| &*one.row.words).collect();
    assert_eq!(left, [LEADS]);
}

/// AC-114 (R-141): a line on another page that the user reworded is theirs, and the row names it.
#[tokio::test]
async fn their_own_words() {
    let mac = knows_two().await;
    by_hand(&mac, ACME, |t| {
        t.replace("signs the offer", "will sign the offer")
    });
    let acme = read(&mac, ACME);
    cut(&mac, ANA, "signs the offer");
    let one = learned(&mac, SIGNS);
    assert_eq!(read(&mac, ACME), acme);
    let (_, still) = one.row.deleted.unwrap();
    // R-79: nothing that is printed of it names the page.
    let printed = format!("{:?}", still[0]);
    assert!(printed.contains("StillOn") && !printed.contains("Acme"));
    let still: Vec<_> = still.iter().map(|s| (&*s.page, s.otherwise)).collect();
    assert_eq!(still, [("Acme", true)]);
}

/// AC-114: a page that only could not be written still has it, and in no other words.
#[tokio::test]
async fn a_page_that_cannot_be_written() {
    let mac = knows_two().await;
    cut(&mac, ANA, "signs the offer");
    let dir = path(&mac, "organisations");
    mode(&dir, 0o500);
    let one = learned(&mac, SIGNS);
    mode(&dir, 0o700);
    let (_, still) = one.row.deleted.unwrap();
    let still: Vec<_> = still.iter().map(|s| (&*s.page, s.otherwise)).collect();
    assert_eq!(still, [("Acme", false)]);
}

/// AC-114 (R-143): a note of the user's holds nothing back; a broken header says nothing of its facts.
#[tokio::test]
async fn what_holds_it_back() {
    let mac = knows_two().await;
    std::fs::write(path(&mac, "people/Shopping.md"), "milk, bread\n").unwrap();
    cut(&mac, ANA, LEADS);
    assert_eq!(state(&mac, LEADS), Some(State::Deleted));

    let mac = knows_two().await;
    cut(&mac, ANA, LEADS);
    by_hand(&mac, ANA, |t| t.replacen("---\nid:", "---\n: [id", 1));
    for renamed in [false, true] {
        if renamed {
            std::fs::rename(path(&mac, ANA), path(&mac, "people/Ana R.md")).unwrap();
        }
        let page = open(&mac).unwrap();
        assert_eq!((page.unread, page.missing.len()), (1, 0), "{renamed}");
        assert!(page.learned.is_empty(), "{renamed}");
    }
    assert!(!log(&mac.0.home).contains("\"by_hand\""));
}

/// AC-108 (R-142).
#[tokio::test]
async fn a_whole_page() {
    let mac = knows_two().await;
    keep(&mac, vec![plain("Acme", "has a new door")]).await;
    cut(&mac, ACME, "has a new door");
    let ana = read(&mac, ANA);
    std::fs::remove_file(path(&mac, ANA)).unwrap();
    for words in [SIGNS, LEADS] {
        assert_eq!(state(&mac, words), Some(State::NoPage), "{words}");
    }
    assert!(read(&mac, ACME).contains("signs the offer"));
    assert_eq!(state(&mac, "has a new door"), Some(State::Deleted));
    assert_eq!(open(&mac).unwrap().gone, 1);

    std::fs::write(path(&mac, ANA), &ana).unwrap();
    for words in [SIGNS, LEADS] {
        assert_eq!(state(&mac, words), Some(State::Current), "{words}");
    }
    assert_eq!(read(&mac, ANA), ana);

    // The line first, and then its page.
    cut(&mac, ANA, LEADS);
    assert_eq!(state(&mac, LEADS), Some(State::Deleted));
    std::fs::remove_file(path(&mac, ANA)).unwrap();
    assert_eq!(state(&mac, LEADS), Some(State::NoPage));
    let fact = learned(&mac, LEADS).row.fact;
    forgets(&mac, &fact);
    assert_eq!(state(&mac, LEADS), None);
    no_byte_of(&mac.0.home, LEADS);
}

/// AC-111: the line is back before the change is made, or during a stop. It stays, on both pages.
#[tokio::test]
async fn put_back_meanwhile() {
    for stop in [false, true] {
        let mac = knows_two().await;
        let (ana, acme) = (read(&mac, ANA), read(&mac, ACME));
        cut(&mac, ANA, "signs the offer");
        if stop {
            // The log has it, and no page was written yet.
            let disk = Stops {
                left: 1,
                after: false,
            };
            let root = mac.0.home.0.join("kb");
            let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
            deleted::look(&mut store, "2026-03-04T10:00:00Z").unwrap_err();
            std::fs::write(path(&mac, ANA), &ana).unwrap();
        } else {
            let root = mac.0.home.0.join("kb");
            let disk = Saves {
                page: path(&mac, ANA),
                text: ana.clone(),
            };
            let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
            deleted::look(&mut store, "2026-03-04T10:00:00Z").unwrap();
        }
        assert_eq!(state(&mac, SIGNS), Some(State::Current), "{stop}");
        assert_eq!((read(&mac, ANA), read(&mac, ACME)), (ana, acme), "{stop}");
        assert!(mac.0.home.folder().struck().unwrap().is_empty(), "{stop}");

        // And when it is deleted after all, it is seen.
        cut(&mac, ANA, "signs the offer");
        assert_eq!(state(&mac, SIGNS), Some(State::Deleted), "{stop}");
        assert!(!read(&mac, ACME).contains("signs the offer"), "{stop}");
    }
}

/// AC-112: it goes again just before HyperMe writes that it is back.
#[tokio::test]
async fn goes_again_meanwhile() {
    let mac = knows_two().await;
    let whole = read(&mac, ANA);
    cut(&mac, ANA, "signs the offer");
    let (without, acme) = (read(&mac, ANA), {
        assert_eq!(state(&mac, SIGNS), Some(State::Deleted));
        read(&mac, ACME)
    });
    std::fs::write(path(&mac, ANA), whole).unwrap();
    let disk = Saves {
        page: path(&mac, ANA),
        text: without.clone(),
    };
    let root = mac.0.home.0.join("kb");
    let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
    deleted::look(&mut store, "2026-03-06T10:00:00Z").unwrap();
    assert_eq!(state(&mac, SIGNS), Some(State::Deleted));
    assert_eq!((read(&mac, ANA), read(&mac, ACME)), (without, acme));
    assert!(!mac.0.home.folder().struck().unwrap().is_empty());
}

/// The user saves a page just as the log is written.
struct Saves {
    page: std::path::PathBuf,
    text: String,
}

impl Disk for Saves {
    fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        std::fs::write(&self.page, &self.text)?;
        hyperme_platform::knowledge_store::OnDisk.append(path, bytes)
    }
    fn replace(
        &mut self,
        path: &Path,
        bytes: &[u8],
        still: &dyn Fn() -> bool,
    ) -> std::io::Result<bool> {
        hyperme_platform::knowledge_store::OnDisk.replace(path, bytes, still)
    }
    fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
        hyperme_platform::knowledge_store::OnDisk.remove(path, still)
    }
}

/// AC-111: its page cannot be written. The row stays as it was, and a second press works.
#[tokio::test]
async fn undo_cannot_write() {
    let mac = knows_two().await;
    cut(&mac, ANA, "signs the offer");
    let one = learned(&mac, SIGNS);
    let struck = mac.0.home.folder().struck().unwrap();
    let people = path(&mac, "people");
    mode(&people, 0o500);
    let did = put_back(&mac, &one);
    mode(&people, 0o700);
    assert!(did.left.contains(&"Ana Ruiz".to_owned()));
    assert_eq!(state(&mac, SIGNS), Some(State::Deleted));
    assert_eq!(mac.0.home.folder().struck().unwrap(), struck);
    assert!(!read(&mac, ACME).contains("signs the offer"));
    assert!(put_back(&mac, &learned(&mac, SIGNS)).left.is_empty());
    assert_eq!(state(&mac, SIGNS), Some(State::Current));
    assert!(read(&mac, ACME).contains("signs the offer"));
}

/// AC-111: after a Put back that could not write, its words can be forgotten.
#[tokio::test]
async fn forgotten_after_it_could_not_be_put_back() {
    let mac = knows_two().await;
    cut(&mac, ANA, "signs the offer");
    let one = learned(&mac, SIGNS);
    let people = path(&mac, "people");
    mode(&people, 0o500);
    let did = put_back(&mac, &one);
    mode(&people, 0o700);
    assert!(!did.left.is_empty());
    assert!(forgets(&mac, &one.row.fact).is_empty());
    assert_eq!(state(&mac, SIGNS), None);
    no_byte_of(&mac.0.home, "signs the offer");
}

/// Ana's page and that of somebody else as one, and its change.
fn merged(mac: &Mac) -> Change {
    let change = merging(mac);
    mac.0.home.folder().commit(&change).unwrap();
    change
}

fn merging(mac: &Mac) -> Change {
    let text = "---\nid: ana2\ntype: person\n---\n# Ana R\n\n## Now\n\n";
    std::fs::write(path(mac, "people/Ana R.md"), text).unwrap();
    let (kept, taken) = (read(mac, "people/Ana R.md"), read(mac, ANA));
    let page = |id, path, text| PageOf { id, path, text };
    let change = merge(
        page("ana2", "people/Ana R.md", &kept),
        page("ana", ANA, &taken),
        "merge00001",
        "2026-03-05T10:00:00Z",
    );
    change.unwrap()
}

/// AC-107: a merge and its undo take nothing away, and after both a deleted line is seen.
#[tokio::test]
async fn after_a_merge() {
    for undone in [false, true] {
        let mac = knows_two().await;
        let change = merged(&mac);
        open(&mac).unwrap();
        let mut at = "people/Ana R.md";
        if undone {
            let mut folder = mac.0.home.folder();
            folder
                .undo(&change.id, "unmerge001", "2026-03-05T11:00:00Z")
                .unwrap();
            at = ANA;
        }
        assert_eq!(state(&mac, SIGNS), Some(State::Current), "{undone}");
        assert!(!log(&mac.0.home).contains("\"by_hand\""), "{undone}");
        cut(&mac, at, "signs the offer");
        assert_eq!(state(&mac, SIGNS), Some(State::Deleted), "{undone}");
    }
}

/// R-140, R-142: a line that was deleted before its page went, in a merge or by HyperMe, still has its row
/// and its Forget, since its words are in the log.
#[tokio::test]
async fn deleted_before_its_page_went() {
    for merge in [false, true] {
        let mac = knows_two().await;
        cut(&mac, ANA, "signs the offer");
        assert_eq!(state(&mac, SIGNS), Some(State::Deleted));
        if merge {
            merged(&mac);
        } else {
            cut(&mac, ANA, LEADS);
            open(&mac).unwrap();
            let gone = NewPage {
                path: ANA.to_owned(),
                text: read(&mac, ANA),
            };
            let change = Change {
                id: "nopage0001".into(),
                at: "2026-03-05T10:00:00Z".into(),
                gone_pages: vec![gone],
                ..Change::default()
            };
            mac.0.home.folder().commit(&change).unwrap();
        }
        assert!(!path(&mac, ANA).exists());
        let one = learned(&mac, SIGNS);
        assert_eq!(one.row.state, State::NoPage, "{merge}");
        assert!(forgets(&mac, &one.row.fact).is_empty());
        assert!(!log(&mac.0.home).contains("signs the offer"), "{merge}");
    }
}

/// AC-111 (R-3): the line comes back after a stop at any write of the look, or goes again after a stop at
/// any write of the look that saw it back. The other page is as the user left the first one.
#[tokio::test]
async fn changed_over_a_stop() {
    for back in [false, true] {
        for left in 0..6 {
            for after in [false, true] {
                let what = format!("{back} {left} {after}");
                let mac = knows_two().await;
                let whole = read(&mac, ANA);
                cut(&mac, ANA, "signs the offer");
                let without = read(&mac, ANA);
                if back {
                    assert_eq!(state(&mac, SIGNS), Some(State::Deleted), "{what}");
                    std::fs::write(path(&mac, ANA), &whole).unwrap();
                }
                let root = mac.0.home.0.join("kb");
                let disk = Stops { left, after };
                let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
                let _ = deleted::look(&mut store, "2026-03-06T10:00:00Z");
                let ana = if back { &without } else { &whole };
                std::fs::write(path(&mac, ANA), ana).unwrap();
                let now = if back { State::Deleted } else { State::Current };
                assert_eq!(state(&mac, SIGNS), Some(now), "{what}");
                assert_eq!(read(&mac, ANA), *ana, "{what}");
                let there = read(&mac, ACME).contains("signs the offer");
                assert_eq!(there, !back, "{what}");
                let struck = mac.0.home.folder().struck().unwrap();
                assert_eq!(struck.is_empty(), !back, "{what}");
            }
        }
    }
}

/// R-141: words of the user's with its id on another page stay as they are, and do not stop Put back.
#[tokio::test]
async fn put_back_beside_their_own_words() {
    let mac = knows_two().await;
    let line = cut(&mac, ANA, "signs the offer");
    assert_eq!(state(&mac, SIGNS), Some(State::Deleted));
    let theirs = line.replace("signs", "will sign");
    by_hand(&mac, ACME, |t| {
        let heading = "### From other pages\n";
        if t.contains(heading) {
            t.replace(heading, &format!("{heading}{theirs}\n"))
        } else {
            format!("{}\n\n{heading}{theirs}\n", t.trim_end())
        }
    });
    let acme = read(&mac, ACME);
    let did = put_back(&mac, &learned(&mac, SIGNS));
    assert_eq!(did.left, ["Acme"]);
    assert_eq!(state(&mac, SIGNS), Some(State::Current));
    assert_eq!(read(&mac, ACME), acme);
}

/// AC-107: after any run of HyperMe's own changes, with pages that cannot be written and stops in between,
/// no fact is ever taken for deleted.
#[tokio::test]
async fn any_run() {
    // How often each was done.
    let (mut did, mut unmerged) = ([0; 12], 0);
    for seed in 1..=25_u64 {
        let mac = mac();
        let mut next = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut roll = |n: u64| {
            next ^= next << 13;
            next ^= next >> 7;
            next ^= next << 17;
            next % n
        };
        let (mut ran, mut merge) = (Vec::new(), None::<String>);
        for step in 0..20 {
            let locked = [Some("people"), Some("organisations"), None][roll(6).min(2) as usize];
            if let Some(dir) = locked {
                mode(&path(&mac, dir), 0o500);
            }
            let all = open(&mac).unwrap().learned;
            let current: Vec<_> = all
                .iter()
                .filter(|one| one.row.state == State::Current)
                .collect();
            let mut what = roll(did.len() as u64) as usize;
            if current.is_empty() && (3..8).contains(&what) {
                what = 0;
            }
            let one = (!current.is_empty()).then(|| current[roll(current.len() as u64) as usize]);
            ran.push((what, locked));
            mac.later(MINUTE);
            let at = format!("2026-03-09T10:{step:0>2}:00Z");
            let (today, root) = ("2026-03-09", mac.0.home.0.join("kb"));
            let now = Moment { at: &at, today };
            let press = |does: Do| {
                one.is_some_and(|one| act(&mac, &mut Held::default(), &seen(one), &does).is_ok())
            };
            let done = match what {
                0..3 => {
                    let words = format!("sends Acme the paper {step}");
                    learn(&mac, vec![of_two("Ana Ruiz", &words)]).await;
                    for row in open(&mac).unwrap().waiting {
                        mac.later(MINUTE);
                        let _ = answer(&mac, &mut Held::default(), &row.seen, &Say::Keep);
                    }
                    is_learned(&mac, &words)
                }
                3 => press(Do::Undo),
                4 => press(Do::Wrong),
                5 => press(Do::Link {
                    said: "Acme".into(),
                    was: Some("acme".into()),
                    to: None,
                }),
                6 => {
                    let (mut folder, mut store) = (mac.0.home.folder(), mac.0.home.store());
                    let plan = card(&mut folder, &mut store, &one.unwrap().row.fact, now);
                    plan.is_ok_and(|plan| forget(&mut folder, &mut store, &plan, now).is_ok())
                }
                // An Undo that stops at some write.
                7 => {
                    let disk = Stops {
                        left: roll(6) as usize,
                        after: roll(2) == 0,
                    };
                    let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
                    let change = &one.unwrap().row.change;
                    let undone = store.undo(change, &format!("stops{step:0>5}"), &at);
                    undone.is_err_and(|why| format!("{why:?}").contains("stopped"))
                }
                // "Hyper, remember …", and what it replaces.
                8 | 9 => {
                    let heard = format!("remember that Ana Ruiz shows Acme the plan {step}");
                    let name = |said: &str| json!({"said": said, "whole": said, "other": ""});
                    let told = json!({
                        "sentence": format!("shows Acme the plan {step}"), "sensitive": what == 9,
                        "about": name("Ana Ruiz"), "names": [name("Acme")], "kind": "preference",
                    });
                    let told = Told::read(&told, &heard, datetime!(2026-03-09 0:00)).unwrap();
                    let mut folder = mac.0.home.folder();
                    match tell(&mut folder, &told, &heard, now) {
                        Ok(Answer::Saved(shown)) if what == 8 && !shown.may_replace.is_empty() => {
                            let at = format!("2026-03-09T10:{step:0>2}:30Z");
                            let now = Moment { at: &at, today };
                            replace(&mut folder, shown, 0, now).is_ok()
                        }
                        Ok(Answer::Saved(_)) => what == 9,
                        _ => false,
                    }
                }
                10 => all.iter().filter(|one| one.row.private).any(|one| {
                    let held = &mut Held::default();
                    act(&mac, held, &seen(one), &Do::NotPrivate).is_ok()
                }),
                // Two pages as one, and later as they were.
                _ if locked.is_some() => false,
                _ => match merge.take() {
                    Some(change) => {
                        let mut folder = mac.0.home.folder();
                        let id = format!("unmerge{step:0>3}");
                        let before = files(&root);
                        match folder.undo(&change, &id, &at) {
                            // A line of it was changed since: all stays as it is.
                            Err(StoreError::ChangedMeanwhile(_)) => {
                                assert_eq!(files(&root), before, "seed {seed}: {ran:?}");
                            }
                            undone => {
                                undone.unwrap();
                                unmerged += 1;
                            }
                        }
                        false
                    }
                    None => {
                        merge = path(&mac, ANA).exists().then(|| merged(&mac).id);
                        merge.is_some()
                    }
                },
            };
            did[what] += usize::from(done);
            for dir in ["people", "organisations"] {
                mode(&path(&mac, dir), 0o700);
            }
            let page = open(&mac).unwrap();
            assert_eq!(page.gone, 0, "seed {seed}: {ran:?}");
            // Nothing may be written yet.
            let log = std::fs::read_to_string(path(&mac, ".hyperme/log.jsonl"));
            let marked = log.is_ok_and(|log| log.contains("\"by_hand\""));
            assert!(!marked, "seed {seed}: {ran:?}");
        }
    }
    println!("{did:?} {unmerged}");
    assert!(did.iter().all(|times| *times > 0), "{did:?}");
    assert!(unmerged > 0);
}

/// AC-107 (R-3): HyperMe's own change, and the look itself, stopped at each write, before and after it.
#[tokio::test]
async fn stopped_after_every_write() {
    let whole = |mac: &Mac| -> BTreeMap<String, String> { mac.0.home.texts() };
    for look in [false, true] {
        let mac = knows_two().await;
        let one = learned(&mac, SIGNS);
        let work = |store: &mut KnowledgeStore<Stops>| {
            let at = "2026-03-06T10:00:00Z";
            if look {
                deleted::look(store, at)
            } else {
                store.undo(&one.row.change, "undo000001", at).map(|_| ())
            }
        };
        let mut ends = Vec::new();
        for left in 0..12 {
            for after in [false, true] {
                let mac = knows_two().await;
                if look {
                    cut(&mac, ANA, "signs the offer");
                }
                let disk = Stops { left, after };
                let root = mac.0.home.0.join("kb");
                let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
                let _ = work(&mut store);
                let gone = state(&mac, SIGNS);
                let by_hand = log(&mac.0.home).matches("\"by_hand\"").count();
                if look {
                    assert_eq!((gone, by_hand), (Some(State::Deleted), 1), "{left} {after}");
                } else {
                    assert_ne!(gone, Some(State::Deleted), "{left} {after}");
                    assert_eq!(by_hand, 0, "{left} {after}");
                }
                let pages = whole(&mac);
                let has = pages.values().filter(|t| t.contains("signs the offer"));
                ends.push(has.count());
            }
        }
        // On both pages or on neither, and not always the same but for the look.
        assert!(ends.iter().all(|n| [0, 2].contains(n)), "{ends:?}");
        assert_eq!(ends.last(), Some(&0));
    }
}

/// AC-107 (R-3): each other change of HyperMe's own, stopped at each write, before and after it. Nothing
/// counts as deleted, and a line deleted after it does.
#[tokio::test]
async fn any_change_stopped() {
    const KINDS: [&str; 8] = [
        "wrong",
        "relink",
        "not private",
        "remember",
        "replace",
        "merge",
        "unmerge",
        "forget",
    ];
    let at = "2026-03-09T10:00:00Z";
    let now = Moment {
        at,
        today: "2026-03-09",
    };
    let name = |said: &str| json!({"said": said, "whole": said, "other": ""});
    let told = |words: &str, private: bool| {
        let heard = format!("remember that Ana Ruiz {words}");
        let told = json!({
            "sentence": words, "sensitive": private, "about": name("Ana Ruiz"),
            "names": [name("Acme")], "kind": "preference",
        });
        let read = Told::read(&told, &heard, datetime!(2026-03-09 0:00)).unwrap();
        (read, heard)
    };
    for kind in KINDS {
        let (mut stops, mut whole) = (0, 0);
        for (left, after) in (0..8).flat_map(|left| [(left, false), (left, true)]) {
            let what = format!("{kind} {left} {after}");
            let mac = knows_two().await;
            let (mut folder, mut waits) = (mac.0.home.folder(), mac.0.home.store());
            let first = Moment {
                at: "2026-03-08T10:00:00Z",
                today: "2026-03-08",
            };
            let (told, heard) = match kind {
                "not private" | "replace" => {
                    let (one, heard) = told("shows Acme the plan", kind == "not private");
                    let said = tell(&mut folder, &one, &heard, first).unwrap();
                    assert!(matches!(said, Answer::Saved(_)), "{what}");
                    told("shows Acme the budget", false)
                }
                _ => told("shows Acme the budget", false),
            };
            if kind == "unmerge" {
                merged(&mac);
            }
            let words = if kind == "not private" {
                "shows Acme the plan"
            } else {
                SIGNS
            };
            let row = learned(&mac, words).row;
            let shown = (kind == "replace").then(|| match tell(&mut folder, &told, &heard, now) {
                Ok(Answer::Saved(shown)) => shown,
                _ => panic!("{what}"),
            });
            let plan =
                (kind == "forget").then(|| card(&mut folder, &mut waits, &row.fact, now).unwrap());
            let merge = (kind == "merge").then(|| merging(&mac));
            let root = mac.0.home.0.join("kb");
            let mut store = KnowledgeStore::with_disk(&root, "this-mac", Stops { left, after });
            let later = Moment {
                at: "2026-03-09T10:00:30Z",
                ..now
            };
            let ended = match kind {
                "wrong" => rows::wrong(&mut store, &row, now).is_ok(),
                "relink" => rows::relink(&mut store, &row, "Acme", Some("acme"), None, now).is_ok(),
                "not private" => rows::not_private(&mut store, &row, now).is_ok(),
                "remember" => tell(&mut store, &told, &heard, now).is_ok(),
                "replace" => replace(&mut store, shown.unwrap(), 0, later).is_ok(),
                "merge" => store.commit(&merge.unwrap()).is_ok(),
                "unmerge" => store.undo("merge00001", "unmerge001", at).is_ok(),
                _ => forget(&mut store, &mut waits, &plan.unwrap(), now).is_ok(),
            };
            *(if ended { &mut whole } else { &mut stops }) += 1;
            mac.later(MINUTE);
            assert_eq!(open(&mac).unwrap().gone, 0, "{what}");
            assert!(!log(&mac.0.home).contains("\"by_hand\""), "{what}");
            let on = [ANA, "people/Ana R.md"].into_iter();
            let mut on = on.filter(|page| path(&mac, page).exists());
            let page = on.find(|page| read(&mac, page).contains(LEADS)).unwrap();
            cut(&mac, page, LEADS);
            assert_eq!(state(&mac, LEADS), Some(State::Deleted), "{what}");
        }
        // The last stop is past the last write of each. One at a page's own write is no error, so that
        // not all of them count here.
        assert!(stops > 1 && whole > 1, "{kind}: {stops} {whole}");
    }
}

/// AC-110: not a check of a budget here; it prints what the look costs.
#[tokio::test]
#[ignore = "a measurement, run by hand"]
async fn how_long_it_takes() {
    use hyperme_core::knowledge::change::Detail;
    let mac = mac();
    let mut folder = mac.0.home.folder();
    for n in 0..300 {
        let (id, page) = (format!("p{n}"), format!("people/Person {n}.md"));
        let text = format!("---\nid: {id}\ntype: person\n---\n# Person {n}\n\n## Now\n\n");
        std::fs::write(path(&mac, &page), text).unwrap();
        for m in 0..34 {
            let fact = format!("f{n:0>4}{m:0>5}");
            let line = format!("- says {fact} to [[Acme]] about it (2026-03-01) ^{fact}");
            let put = |page: &str, path: &str, section| PageEdit {
                page: page.to_owned(),
                path: path.to_owned(),
                edit: LineEdit {
                    fact: fact.clone(),
                    from: None,
                    to: Some(Placed {
                        section,
                        line: line.clone(),
                    }),
                },
            };
            let mut edits = vec![put(&id, &page, Section::Now)];
            if n == 0 {
                edits.push(put("acme", ACME, Section::Others));
            }
            let change = Change {
                id: format!("c{fact}"),
                at: "2026-03-01T10:00:00Z".into(),
                edits,
                details: vec![Detail {
                    fact: fact.clone(),
                    said: format!("they said {fact}"),
                    ..Detail::default()
                }],
                ..Change::default()
            };
            folder.commit(&change).unwrap();
        }
    }
    let time = |what: &str| {
        let start = std::time::Instant::now();
        deleted::look(&mut mac.0.home.folder(), "2026-03-06T10:00:00Z").unwrap();
        println!("{what}: {:?}", start.elapsed());
    };
    time("nothing gone, the first time");
    time("nothing gone");
    for n in 100..190 {
        let page = format!("people/Person {n}.md");
        by_hand(&mac, &page, |t| t.replace(" ^", " #private ^"));
    }
    let log = || std::fs::metadata(path(&mac, ".hyperme/log.jsonl")).unwrap();
    let was = log().len();
    time("3,060 marked private by hand since");
    let (noted, at) = (log().len(), log().modified().unwrap());
    assert!(noted > was, "the marks are in the log");
    time("3,060 private that the log knows");
    assert_eq!((log().len(), log().modified().unwrap()), (noted, at));
    for n in 0..6 {
        let page = format!("people/Person {n}.md");
        by_hand(&mac, &page, |t| {
            t.split_once("- says").unwrap().0.to_owned()
        });
    }
    time("204 gone");
    let page = open(&mac).unwrap();
    assert_eq!(page.gone, 204);
}

/// The press is answered with what is true now.
#[tokio::test]
async fn put_back_what_is_back() {
    let mac = knows_two().await;
    let line = cut(&mac, ANA, LEADS);
    let one = learned(&mac, LEADS);
    by_hand(&mac, ANA, |t| format!("{t}{line}\n"));
    let before = read(&mac, ANA);
    assert_eq!(put_back(&mac, &one).what, What::Changed);
    assert_eq!(read(&mac, ANA), before);
}

/// Refuses the first line added to the log, with this error, and is well after it.
struct Refuses(Option<ErrorKind>);

impl Disk for Refuses {
    fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        match self.0.take() {
            Some(kind) => Err(kind.into()),
            None => hyperme_platform::knowledge_store::OnDisk.append(path, bytes),
        }
    }
    fn replace(
        &mut self,
        path: &Path,
        bytes: &[u8],
        still: &dyn Fn() -> bool,
    ) -> std::io::Result<bool> {
        hyperme_platform::knowledge_store::OnDisk.replace(path, bytes, still)
    }
    fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
        hyperme_platform::knowledge_store::OnDisk.remove(path, still)
    }
}

/// AC-104 (R-140, R-3): a full disk is an error of the look, not a change done, and the next look makes
/// it.
#[tokio::test]
async fn a_full_disk_is_said() {
    let mac = knows_two().await;
    cut(&mac, ANA, "signs the offer");
    let root = mac.0.home.0.join("kb");
    let disk = Refuses(Some(ErrorKind::StorageFull));
    let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
    let ended = deleted::look(&mut store, "2026-03-04T10:00:00Z");
    assert!(
        matches!(&ended, Err(StoreError::Disk(e)) if e.kind() == ErrorKind::StorageFull),
        "{ended:?}"
    );
    assert!(read(&mac, ACME).contains("signs the offer"));

    assert_eq!(state(&mac, SIGNS), Some(State::Deleted));
    assert!(!read(&mac, ACME).contains("signs the offer"));
}

/// AC-104 (R-141): a change that is refused with an error that will not pass by itself does not stop the
/// look: the other fact that is gone still goes from the other page.
#[tokio::test]
async fn one_refused_does_not_stop_the_others() {
    const BUYS: &str = "buys paper from Acme";
    let mac = knows_two().await;
    keep(&mac, vec![of_two("Ana Ruiz", BUYS)]).await;
    cut(&mac, ANA, "signs the offer");
    cut(&mac, ANA, BUYS);
    let root = mac.0.home.0.join("kb");
    let disk = Refuses(Some(ErrorKind::PermissionDenied));
    let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
    deleted::look(&mut store, "2026-03-04T10:00:00Z").unwrap();
    let acme = read(&mac, ACME);
    let left = ["signs the offer", BUYS].map(|words| acme.contains(words));
    assert_eq!(left.iter().filter(|there| **there).count(), 1, "{acme}");
}

/// AC-116: each time private marks are said in the log, it is a change of its own, with an id and the
/// time of that look.
#[tokio::test]
async fn each_note_of_marks_is_its_own_change() {
    let mac = knows_two().await;
    let times = ["2026-03-04T10:00:00Z", "2026-03-05T10:00:00Z"];
    for (words, at) in ["signs the offer", LEADS].into_iter().zip(times) {
        by_hand(&mac, ANA, |t| {
            let line = t.lines().find(|l| l.contains(words)).unwrap();
            t.replace(line, &line.replace(" ^", " #private ^"))
        });
        deleted::look(&mut mac.0.home.folder(), at).unwrap();
    }
    let noted: Vec<Value> = log(&mac.0.home)
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|line| line["change"]["marked"].is_array())
        .map(|line| line["change"].clone())
        .collect();
    let said: Vec<_> = noted.iter().map(|c| c["at"].as_str()).collect();
    assert_eq!(said, times.map(Some));
    let ids: Vec<_> = noted.iter().map(|c| c["id"].as_str().unwrap()).collect();
    assert!(ids.iter().all(|id| id.len() == 10), "{ids:?}");
    assert_ne!(ids[0], ids[1]);
}

/// AC-113 (R-145): of the facts that are gone, a search lists those with the word, also when the name of
/// their page has it too. A newer one without the word takes no place in a short list.
#[tokio::test]
async fn a_search_of_the_gone_ones() {
    const SAILS: &str = "sails with the Marsh crew";
    const DOOR: &str = "has a new door";
    let mac = knows_two().await;
    keep(&mac, vec![plain("Ana Ruiz", SAILS), plain("Acme", DOOR)]).await;
    let renamed = "people/Bo Marsh.md";
    std::fs::rename(path(&mac, ANA), path(&mac, renamed)).unwrap();
    cut(&mac, renamed, SAILS);
    cut(&mac, ACME, DOOR);
    assert_eq!(open(&mac).unwrap().gone, 2);
    let page = view(&mac, "marsh", 1, true).unwrap();
    let found: Vec<_> = page.learned.iter().map(|one| &*one.row.words).collect();
    assert_eq!(found, [SAILS]);
    assert!(!page.more);
}

/// AC-108 (R-142): after a merge was undone, the row of a fact whose page then goes says the page that
/// has it, not the one it was on in the merge.
#[tokio::test]
async fn the_page_of_one_after_an_undone_merge() {
    let mac = knows_two().await;
    let change = merged(&mac);
    let mut folder = mac.0.home.folder();
    folder
        .undo(&change.id, "unmerge001", "2026-03-05T11:00:00Z")
        .unwrap();
    std::fs::remove_file(path(&mac, ANA)).unwrap();
    let one = learned(&mac, SIGNS);
    assert_eq!(one.row.state, State::NoPage);
    assert_eq!(one.row.page, ("Ana Ruiz".to_owned(), "ana".to_owned()));
}

/// AC-104 (R-141): Put back works on a deleted line while two other facts do not agree.
#[tokio::test]
async fn put_back_beside_two_that_disagree() {
    const BOAT: &str = "has a boat";
    let mac = knows_two().await;
    let more = json!({"kind": "preference", "replaces": "old0000ana"});
    keep(&mac, vec![fact(Some("Ana Ruiz"), "runs nothing", &more)]).await;
    keep(&mac, vec![plain("Ana Ruiz", BOAT)]).await;
    assert_eq!(open(&mac).unwrap().disagree.len(), 1);
    cut(&mac, ANA, BOAT);
    let did = put_back(&mac, &learned(&mac, BOAT));
    assert_eq!(did.what, What::Done);
    assert_eq!(state(&mac, BOAT), Some(State::Current));
}

/// R-128: after a whole Forget, neither a page that only links to the line nor one that cannot be read
/// makes it be said as not gone.
#[tokio::test]
async fn nothing_left_to_say_after_a_whole_forget() {
    let mac = knows_two().await;
    let fact = learned(&mac, SIGNS).row.fact;
    assert!(forgets(&mac, &fact).is_empty());
    let link = format!("see [[Ana Ruiz#^{fact}]]\n");
    std::fs::write(path(&mac, "people/Shopping.md"), link).unwrap();
    assert!(open(&mac).unwrap().not_gone.is_empty());
    mode(&path(&mac, ACME), 0o000);
    let page = open(&mac).unwrap();
    mode(&path(&mac, ACME), 0o600);
    assert!(page.not_gone.is_empty());
}

/// R-128: words that only an edit in the log has, with no detail of the fact, are cut once the last line
/// of a forgotten fact is taken away by hand.
#[tokio::test]
async fn an_edit_alone_still_has_words() {
    const BOAT: &str = "keeps a boat";
    let mac = knows_two().await;
    let typed = Change {
        id: "typing0001".into(),
        at: "2026-03-04T10:00:00Z".into(),
        edits: vec![PageEdit {
            page: "ana".into(),
            path: ANA.into(),
            edit: LineEdit {
                fact: "typed00001".into(),
                from: None,
                to: Some(Placed {
                    section: Section::Now,
                    line: format!("- {BOAT} (2026-03-01) ^typed00001"),
                }),
            },
        }],
        ..Change::default()
    };
    mac.0.home.folder().commit(&typed).unwrap();
    let people = path(&mac, "people");
    mode(&people, 0o500);
    let left = forgets(&mac, "typed00001");
    mode(&people, 0o700);
    assert!(!left.is_empty());
    assert!(log(&mac.0.home).contains(BOAT));
    cut(&mac, ANA, BOAT);
    assert!(open(&mac).unwrap().not_gone.is_empty());
    assert!(!log(&mac.0.home).contains(BOAT));
}

/// AC-111 (R-141): a change that says a line was deleted by hand, when the line is there, writes nothing.
#[tokio::test]
async fn a_deletion_that_is_not_so() {
    let mac = knows_two().await;
    let ana = read(&mac, ANA);
    let line = ana.lines().find(|line| line.contains(LEADS)).unwrap();
    let fact = line.rsplit_once(" ^").unwrap().1;
    let change = Change {
        id: "byhand0001".into(),
        at: "2026-03-04T10:00:00Z".into(),
        by_hand: Some(ByHand::Deleted),
        edits: vec![PageEdit {
            page: "ana".into(),
            path: ANA.into(),
            edit: LineEdit {
                fact: fact.into(),
                from: Some(Placed {
                    section: Section::Now,
                    line: line.into(),
                }),
                to: None,
            },
        }],
        ..Change::default()
    };
    let before = files(&mac.0.home.0.join("kb"));
    let ended = mac.0.home.folder().commit(&change);
    assert!(
        matches!(ended, Err(StoreError::ChangedMeanwhile(_))),
        "{ended:?}"
    );
    assert_eq!(files(&mac.0.home.0.join("kb")), before);
}

const KIM: &str = "people/Kim Sample.md";
/// On three pages: of Ana, and it names Acme and Kim.
const BOTH: &str = "signs the Acme offer with Kim Sample";

async fn knows_three() -> Mac {
    let mac = mac();
    let page = "---\nid: kim\ntype: person\n---\n# Kim Sample\n\n## Now\n\n";
    std::fs::write(path(&mac, KIM), page).unwrap();
    let named = |said: &str| json!({"said": said, "whole": said, "other": ""});
    let names = json!({ "names": [named("Acme"), named("Kim Sample")] });
    keep(&mac, vec![fact(Some("Ana Ruiz"), BOTH, &names)]).await;
    for page in [ACME, KIM] {
        assert!(read(&mac, page).contains("offer with"), "{page}");
    }
    mac
}

/// R-14: a link was corrected while one of the other pages could not be written. The fact's Undo still
/// takes that page's line away, as it was left there.
#[tokio::test]
async fn undo_of_a_line_that_a_later_change_left() {
    let mac = knows_three().await;
    let off = Do::Link {
        said: "Kim Sample".into(),
        was: Some("kim".into()),
        to: None,
    };
    let organisations = path(&mac, "organisations");
    mode(&organisations, 0o500);
    mac.later(MINUTE);
    let one = learned(&mac, BOTH);
    let did = act(&mac, &mut Held::default(), &seen(&one), &off).unwrap();
    mode(&organisations, 0o700);
    assert_eq!(did.left, ["Acme"]);
    assert!(read(&mac, ACME).contains("[[Kim Sample]]"));

    mac.later(MINUTE);
    let one = learned(&mac, BOTH);
    act(&mac, &mut Held::default(), &seen(&one), &Do::Undo).unwrap();
    assert!(!read(&mac, ACME).contains("offer with"));
}

/// R-141: words of the user's on one other page do not keep Put back from the rest.
#[tokio::test]
async fn put_back_beside_their_words_on_a_third_page() {
    let mac = knows_three().await;
    by_hand(&mac, KIM, |t| t.replace("signs the", "will sign the"));
    let kim = read(&mac, KIM);
    let line = cut(&mac, ANA, "offer with");
    assert_eq!(state(&mac, BOTH), Some(State::Deleted));
    assert!(!read(&mac, ACME).contains("offer with"));
    let did = put_back(&mac, &learned(&mac, BOTH));
    assert_eq!(did.left, ["Kim Sample"]);
    assert!(read(&mac, ACME).contains(&line));
    assert_eq!(read(&mac, KIM), kim);
}

/// AC-111 (R-3): after a stop, a page that cannot be read does not keep the change open: it is said as
/// left.
#[tokio::test]
async fn a_page_locked_after_a_stop() {
    let mac = knows_two().await;
    cut(&mac, ANA, "signs the offer");
    let root = mac.0.home.0.join("kb");
    // The log has it, and no page was written yet.
    let disk = Stops {
        left: 1,
        after: false,
    };
    let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
    deleted::look(&mut store, "2026-03-04T10:00:00Z").unwrap_err();
    let acme = read(&mac, ACME);
    mode(&path(&mac, ANA), 0o000);
    let ended = mac.0.home.folder().recover();
    mode(&path(&mac, ANA), 0o600);
    let done = ended.unwrap().unwrap();
    assert!(done.left.iter().any(|left| left == ANA));
    assert_eq!(read(&mac, ACME), acme);
}

/// AC-111: its page cannot be read when Put back is pressed. It is named as left, and nothing is written.
#[tokio::test]
async fn put_back_on_a_page_that_cannot_be_read() {
    let mac = knows_two().await;
    cut(&mac, ANA, "signs the offer");
    let one = learned(&mac, SIGNS);
    let now = Moment {
        at: "2026-03-06T10:00:00Z",
        today: "2026-03-06",
    };
    let before = files(&mac.0.home.0.join("kb"));
    mode(&path(&mac, ANA), 0o000);
    let ended = rows::put_back(&mut mac.0.home.folder(), &one.row, now);
    mode(&path(&mac, ANA), 0o600);
    assert_eq!(ended.unwrap(), ["Ana Ruiz"]);
    assert_eq!(files(&mac.0.home.0.join("kb")), before);
}

/// AC-111 (R-3): a full disk when Put back is pressed is an error, not a page that was left.
#[tokio::test]
async fn put_back_on_a_full_disk() {
    let mac = knows_two().await;
    cut(&mac, ANA, "signs the offer");
    let one = learned(&mac, SIGNS);
    let now = Moment {
        at: "2026-03-06T10:00:00Z",
        today: "2026-03-06",
    };
    let before = files(&mac.0.home.0.join("kb"));
    let disk = Refuses(Some(ErrorKind::StorageFull));
    let mut store = KnowledgeStore::with_disk(mac.0.home.0.join("kb"), "this-mac", disk);
    let ended = rows::put_back(&mut store, &one.row, now);
    assert!(ended.is_err(), "{ended:?}");
    assert_eq!(files(&mac.0.home.0.join("kb")), before);
}

/// "Not this one", or this other one: its link on the fact of both pages.
fn relinked(mac: &Mac, to: Option<&str>) -> Did {
    let link = Do::Link {
        said: "Acme".into(),
        was: Some("acme".into()),
        to: to.map(Into::into),
    };
    mac.later(MINUTE);
    let one = learned(mac, SIGNS);
    let did = act(mac, &mut Held::default(), &seen(&one), &link).unwrap();
    assert_eq!(did.what, What::Done);
    did
}

/// R-21: a link that was changed and taken back says again why it was there.
#[tokio::test]
async fn a_link_taken_back_has_its_reason() {
    let mac = knows_two().await;
    let page = "---\nid: globex\ntype: organisation\n---\n# Globex\n\n## Now\n\n";
    std::fs::write(path(&mac, "organisations/Globex.md"), page).unwrap();
    let why = |mac: &Mac| {
        let links = learned(mac, SIGNS).row.links;
        assert_eq!(links[0].page.1, "acme");
        links[0].why.clone()
    };
    let first = why(&mac);
    assert!(first.is_some());
    let other = Do::Link {
        said: "Acme".into(),
        was: Some("acme".into()),
        to: Some("globex".into()),
    };
    let mut held = Held::default();
    mac.later(MINUTE);
    let one = learned(&mac, SIGNS);
    let did = act(&mac, &mut held, &seen(&one), &other).unwrap();
    mac.later(MINUTE);
    take_back(&mac, &mut held, did.undo.unwrap()).unwrap();
    assert_eq!(why(&mac), first);
}

/// R-141: a deleted fact's row is of the change it came in with, also when a later one changed its link.
#[tokio::test]
async fn gone_keeps_when_it_came() {
    let mac = knows_two().await;
    let came = learned(&mac, SIGNS).row;
    relinked(&mac, None);
    cut(&mac, ANA, "signs the offer");
    let one = learned(&mac, SIGNS).row;
    assert_eq!(one.state, State::Deleted);
    assert_eq!((one.change, one.at), (came.change, came.at));
}
