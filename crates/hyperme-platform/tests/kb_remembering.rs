//! "Hyper, remember …" from what the model called to the files and the words of its card (spec 12,
//! AC-12, AC-14, R-7, R-13, R-14, R-25, R-81). All names are invented.

use std::path::{Path, PathBuf};

use hyperme_core::knowledge::remember::Told;
use hyperme_platform::forgetting::{forget, look};
use hyperme_platform::intake_store::IntakeStore;
use hyperme_platform::knowledge_store::{KnowledgeStore, StoreError};
use hyperme_platform::learned;
use hyperme_platform::remembering::{Answer, Asked, Moment, PRIVATE, Pick, Shown, Why};
use hyperme_platform::remembering::{give_up, open, replace, save, tell, tell_own_words, undo};
use serde_json::{Value, json};
use time::macros::datetime;

const ALEX: &str = "people/Alex Example.md";
const TODAY: &str = "2026-12-24";

fn at(at: &str) -> Moment<'_> {
    Moment { at, today: TODAY }
}

/// A folder with two invented pages, made as the app makes it.
struct Home {
    root: PathBuf,
    store: KnowledgeStore,
}

impl Home {
    fn new(name: &str) -> Self {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let root = dir.join("HyperMe");
        let store = open(&root, &dir.join("mac"), at("2026-12-24T09:00:00.1Z")).unwrap();
        let page = |path: &str, id: &str, kind: &str, title: &str, facts: &str| {
            let text = format!("---\nid: {id}\ntype: {kind}\n---\n# {title}\n\n## Now\n\n{facts}");
            std::fs::write(root.join(path), text).unwrap();
        };
        let old = "- likes email #preference (2026-01-05) · told ^old0000001\n";
        page(ALEX, "alex", "person", "Alex Example", old);
        page("contexts/Apollo.md", "apollo", "context", "Apollo", "");
        Self { root, store }
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root.join(path)).unwrap()
    }

    fn all(&self) -> Vec<String> {
        let pages = self.store.pages().unwrap();
        pages.iter().map(|path| self.read(path)).collect()
    }
}

fn told(heard: &str, sentence: &str, about: Option<&str>, more: Value) -> Told {
    let mut answer = json!({"sentence": sentence, "sensitive": false});
    if let Some(name) = about {
        answer["about"] = json!({"said": name, "whole": name, "other": ""});
    }
    let more = more.as_object().unwrap().clone();
    answer.as_object_mut().unwrap().extend(more);
    Told::read(&answer, heard, datetime!(2026-12-24 0:00)).unwrap()
}

fn saved(answer: Answer) -> Shown {
    match answer {
        Answer::Saved(shown) => shown,
        Answer::Ask(asked) => panic!("{asked:?}"),
    }
}

fn asked(answer: Answer) -> Asked {
    match answer {
        Answer::Ask(asked) => asked,
        Answer::Saved(shown) => panic!("{shown:?}"),
    }
}

const CALLS: &str = "remember that Alex prefers a call";

fn prefers() -> Told {
    told(
        CALLS,
        "prefers a call",
        Some("Alex"),
        json!({"kind": "preference"}),
    )
}

/// AC-12, R-13 and R-14: the card has the words, the page and what it may replace; Undo takes both
/// changes back, and a second time does nothing more.
#[test]
fn a_known_name_is_saved_replaced_and_undone() {
    let mut home = Home::new("remembering-known");
    let before = home.read(ALEX);
    let shown = saved(
        tell(
            &mut home.store,
            &prefers(),
            CALLS,
            at("2026-12-24T10:00:00.2Z"),
        )
        .unwrap(),
    );
    assert_eq!(shown.lines(), ["prefers a call", "On: Alex Example"]);
    assert_eq!(shown.options(), ["Replaces: likes email"]);
    assert!(home.read(ALEX).contains("- prefers a call #preference"));

    let shown = replace(&mut home.store, shown, 0, at("2026-12-24T10:00:02.3Z")).unwrap();
    assert_eq!(shown.lines()[2], "Replaced: likes email");
    assert!(shown.options().is_empty());
    let now = home.read(ALEX);
    let (current, history) = now.split_once("## History").unwrap();
    assert!(
        !current.contains("likes email") && history.contains("likes email"),
        "{now}"
    );

    for second in ["04", "05"] {
        let time = format!("2026-12-24T10:00:{second}.4Z");
        assert!(
            undo(&mut home.store, &shown.changes, at(&time))
                .unwrap()
                .is_empty()
        );
        let now = home.read(ALEX);
        let old = before.lines().last().unwrap();
        assert!(
            now.contains(old) && !now.contains("prefers a call"),
            "{now}"
        );
        assert!(
            now.find(old) < now.find("## History").or(Some(usize::MAX)),
            "{now}"
        );
    }
}

/// R-14: a line the user edited since stays as they left it, and Undo says so.
#[test]
fn undo_leaves_a_line_edited_since() {
    let mut home = Home::new("remembering-edited");
    let shown = saved(
        tell(
            &mut home.store,
            &prefers(),
            CALLS,
            at("2026-12-24T10:00:00.2Z"),
        )
        .unwrap(),
    );
    let edited = home
        .read(ALEX)
        .replace("prefers a call", "prefers a short call");
    std::fs::write(home.root.join(ALEX), &edited).unwrap();
    let not = undo(
        &mut home.store,
        &shown.changes,
        at("2026-12-24T10:00:04.4Z"),
    );
    assert_eq!(not, Err(Why::Edited));
    assert_eq!(home.read(ALEX), edited);
}

/// R-13 and R-14: after a replacement, Undo brings the old fact back and still leaves the user's edit.
#[test]
fn undo_of_a_replacement_leaves_an_edit() {
    let mut home = Home::new("remembering-replaced-edited");
    let now = at("2026-12-24T10:00:00.2Z");
    let shown = saved(tell(&mut home.store, &prefers(), CALLS, now).unwrap());
    let shown = replace(&mut home.store, shown, 0, at("2026-12-24T10:00:02.3Z")).unwrap();
    let edited = home
        .read(ALEX)
        .replace("prefers a call", "prefers a short call");
    std::fs::write(home.root.join(ALEX), edited).unwrap();
    let not = undo(
        &mut home.store,
        &shown.changes,
        at("2026-12-24T10:00:04.4Z"),
    )
    .unwrap_err();
    assert_eq!(not.to_string(), "Edited since: your words stay as they are");
    let now = home.read(ALEX);
    let current = now.split("## History").next().unwrap();
    for words in ["prefers a short call", "likes email"] {
        assert!(current.contains(words), "{now}");
    }
}

/// AC-7 and R-14: Learned takes a told fact back as its card does, and what the user replaced with it
/// is current again.
#[test]
fn learned_takes_back_a_replacement() {
    let mut home = Home::new("remembering-learned");
    let now = at("2026-12-24T10:00:00.2Z");
    let shown = saved(tell(&mut home.store, &prefers(), CALLS, now).unwrap());
    replace(&mut home.store, shown, 0, at("2026-12-24T10:00:02.3Z")).unwrap();
    let rows = learned::list(&home.store).unwrap();
    assert_eq!((rows.len(), &*rows[0].words), (1, "prefers a call"));
    assert!(rows[0].told && rows[0].source.is_none());
    for time in ["2026-12-24T11:00:00.2Z", "2026-12-24T11:00:01.2Z"] {
        learned::undo(&mut home.store, &rows[0], at(time)).unwrap();
        let text = home.read(ALEX);
        let current = text.split("## History").next().unwrap();
        assert!(
            current.contains("- likes email #preference (2026-01-05)"),
            "{text}"
        );
        assert!(!text.contains("prefers a call"), "{text}");
    }
}

/// AC-12 and R-25: nothing is saved for an unknown name until the user picks; a new page is made of
/// the kind they say, and it has the fact.
#[test]
fn an_unknown_name_waits_for_the_user() {
    let mut home = Home::new("remembering-unknown");
    let before = home.all();
    let heard = "remember that Robin Sample likes tea";
    let told = told(heard, "likes tea", Some("Robin Sample"), json!({}));
    let asked = asked(tell(&mut home.store, &told, heard, at("2026-12-24T10:00:00.2Z")).unwrap());
    assert_eq!(asked.title, "Who or what is “Robin Sample”?");
    assert_eq!(
        asked.labels(),
        ["New page: Robin Sample", "Keep it on my own page"]
    );
    assert_eq!(home.all(), before);

    let now = at("2026-12-24T10:00:03.3Z");
    let Pick::New(name) = &asked.options[0].1 else {
        panic!("{asked:?}");
    };
    let what = Asked::what_is(name, &told, now);
    assert_eq!(
        what.labels(),
        ["A person", "A company", "A project or topic"]
    );
    let Pick::Page(to) = &what.options[0].1 else {
        panic!("{what:?}");
    };
    let shown = save(&mut home.store, &told, heard, to, now).unwrap();
    assert_eq!(shown.lines(), ["likes tea", "On: Robin Sample"]);
    assert!(home.read("people/Robin Sample.md").contains("- likes tea"));

    // The other choice: the name it was told with goes in front.
    let Pick::Page(own) = &asked.options[1].1 else {
        panic!("{asked:?}");
    };
    let shown = save(
        &mut home.store,
        &told,
        heard,
        own,
        at("2026-12-24T10:00:09.3Z"),
    )
    .unwrap();
    assert_eq!(shown.page.0, "your own page");
    assert!(
        home.read("me.md").contains("Robin Sample") && home.read("me.md").contains("likes tea")
    );
}

/// R-24 and R-25: a commitment told of a project asks who owes it, and no name asks whose it is; two
/// of one name can be told apart.
#[test]
fn the_card_asks_in_plain_words() {
    let mut home = Home::new("remembering-asks");
    let heard = "remember that Apollo sends the plan, Alex does";
    let mut owed = told(
        heard,
        "sends the plan",
        Some("Apollo"),
        json!({"kind": "commitment"}),
    );
    owed.names = told(heard, "x", Some("Alex"), json!({}))
        .about
        .into_iter()
        .collect();
    let card = asked(tell(&mut home.store, &owed, heard, at("2026-12-24T10:00:00.2Z")).unwrap());
    assert_eq!(card.title, "Who owes this?");
    assert_eq!(
        card.labels(),
        ["Alex Example · person", "Keep it on my own page"]
    );
    let kinds = Asked::what_is("Robin", &owed, at("2026-12-24T10:00:01.2Z"));
    assert_eq!(kinds.labels(), ["A person", "A company"]);

    let nobody = told(
        "remember the door code changed",
        "the door code changed",
        None,
        json!({}),
    );
    let card = asked(tell(&mut home.store, &nobody, "", at("2026-12-24T10:00:02.2Z")).unwrap());
    assert_eq!(card.title, "Whose is this?");
    assert_eq!(card.labels(), ["Keep it on my own page"]);

    let twin = home
        .read(ALEX)
        .replace("id: alex", "id: alex2")
        .replace("old0000001", "old0000002")
        .replace(
            "likes email",
            "leads the harbour works and signs whatever [[Apollo]] buys",
        )
        + "- is on sick leave (2026-02-01) #private ^old0000003\n";
    std::fs::write(home.root.join("people/Alex Example 2.md"), twin).unwrap();
    let card = asked(
        tell(
            &mut home.store,
            &prefers(),
            CALLS,
            at("2026-12-24T10:00:03.2Z"),
        )
        .unwrap(),
    );
    let labels = card.labels();
    // R-22: by what was last known of each, never by the number, and nothing private.
    for label in [
        "Alex Example · likes email",
        "Alex Example · leads the harbour works and signs whatever Apoll…",
    ] {
        assert!(labels.iter().any(|l| l == label), "{labels:?}");
    }
}

/// AC-14 and R-81: something private is saved at once with its mark, and the card says what it does.
#[test]
fn something_private_says_so() {
    let mut home = Home::new("remembering-private");
    let heard = "remember that Alex is on sick leave";
    let told = told(
        heard,
        "is on sick leave",
        Some("Alex"),
        json!({"sensitive": true}),
    );
    let shown = saved(tell(&mut home.store, &told, heard, at("2026-12-24T10:00:00.2Z")).unwrap());
    assert_eq!(shown.lines()[2], PRIVATE);
    assert!(home.read(ALEX).contains("is on sick leave") && home.read(ALEX).contains("#private"));
}

/// R-7: the user's own page is made once. Missing later, it is not written back, and with nobody named
/// there is nothing to choose.
#[test]
fn an_own_page_that_is_gone_is_not_made_again() {
    let home = Home::new("remembering-own-page");
    std::fs::remove_file(home.root.join("me.md")).unwrap();
    let mac = home.root.with_file_name("mac");
    let mut store = open(&home.root, &mac, at("2026-12-24T10:00:00.2Z")).unwrap();
    assert!(!home.root.join("me.md").exists());
    let heard = "remember the door code changed";
    let nobody = told(heard, "the door code changed", None, json!({}));
    let not = tell(&mut store, &nobody, heard, at("2026-12-24T10:00:01.2Z")).unwrap_err();
    assert!(
        not.to_string()
            .starts_with("Your own page is not in the folder")
    );
}

/// R-1: a folder of that name with other files in it is not HyperMe's. Nothing is written there, and
/// once it is out of the way the next try makes the folder.
#[test]
fn a_folder_with_other_files_is_left_alone() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("remembering-not-ours");
    let _ = std::fs::remove_dir_all(&dir);
    let (root, mac) = (dir.join("HyperMe"), dir.join("mac"));
    std::fs::create_dir_all(root.join("people")).unwrap();
    std::fs::write(root.join("README.md"), "theirs").unwrap();
    // Only a folder of that name marks HyperMe's own.
    std::fs::write(root.join(".hyperme"), "theirs").unwrap();
    let not = open(&root, &mac, at("2026-12-24T09:00:00.1Z")).unwrap_err();
    let why = StoreError::NotOurs("HyperMe".to_owned());
    assert_eq!(not, Why::Other(why.to_string()));
    let mut names: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, [".hyperme", "README.md", "people"]);
    assert!(
        std::fs::read_dir(root.join("people"))
            .unwrap()
            .next()
            .is_none()
    );
    assert!(!mac.exists());

    std::fs::rename(&root, dir.join("theirs")).unwrap();
    assert!(open(&root, &mac, at("2026-12-24T09:00:01.1Z")).is_ok());
}

/// R-1: an empty folder, or one Finder has only opened, is taken; so is one of HyperMe's own whose
/// making was cut short.
#[test]
fn an_empty_folder_or_a_half_made_one_is_taken() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("remembering-empty");
    let _ = std::fs::remove_dir_all(&dir);
    for (name, has) in [("empty", None), ("seen", Some(".DS_Store"))] {
        let root = dir.join(name);
        std::fs::create_dir_all(&root).unwrap();
        if let Some(file) = has {
            std::fs::write(root.join(file), "").unwrap();
        }
        let mac = dir.join(format!("{name}-mac"));
        assert!(
            open(&root, &mac, at("2026-12-24T09:00:00.1Z")).is_ok(),
            "{name}"
        );
    }
    let root = dir.join("half");
    std::fs::create_dir_all(root.join(".hyperme")).unwrap();
    std::fs::create_dir_all(root.join("people")).unwrap();
    assert!(open(&root, &dir.join("half-mac"), at("2026-12-24T09:00:00.1Z")).is_ok());
}

/// R-7: the folder is made the first time only, with the user's own page; one that is gone later is
/// not made again.
#[test]
fn a_folder_that_is_gone_is_not_made_again() {
    let home = Home::new("remembering-gone");
    assert!(home.read("me.md").contains("type: me"));
    let mac = home.root.with_file_name("mac");
    assert!(open(&home.root, &mac, at("2026-12-24T10:00:00.2Z")).is_ok());
    std::fs::rename(&home.root, home.root.with_file_name("away")).unwrap();
    let gone = open(&home.root, &mac, at("2026-12-24T10:00:01.2Z")).unwrap_err();
    assert_eq!(gone, Why::Other(StoreError::NoFolder.to_string()));
    assert!(!home.root.exists());
}

/// R-136, R-25, R-26: a to-do made a fact is the user's own words, with no model. It goes to the page
/// of the one known name in them, private; with none or two known names, or one nobody knows, the
/// card asks and nothing is saved.
#[test]
fn own_words_go_to_the_page_they_name() {
    let mut home = Home::new("remembering-own-words");
    for (n, (heard, kept, title, options)) in [
        (
            "remember to call Alex on Friday",
            "to call Alex on Friday",
            "",
            vec![],
        ),
        (
            "remember to buy bread",
            "",
            "Whose is this?",
            vec!["Keep it on my own page"],
        ),
        (
            "remember that Alex pays for Apollo",
            "",
            "Whose is this?",
            vec![
                "Alex Example · person",
                "Apollo · project",
                "Keep it on my own page",
            ],
        ),
        (
            "remember to call Kim",
            "",
            "Who or what is “Kim”?",
            vec!["New page: Kim", "Keep it on my own page"],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let before = home.all();
        let time = format!("2026-12-24T11:00:0{n}.1Z");
        let told = Told::in_own_words(heard, TODAY).unwrap();
        let (_, answer) = tell_own_words(&mut home.store, told, heard, at(&time)).unwrap();
        if kept.is_empty() {
            let asked = asked(answer);
            assert_eq!(
                (asked.title.as_str(), asked.labels()),
                (title, options.iter().map(|o| o.to_string()).collect()),
                "{heard}"
            );
            assert_eq!(home.all(), before, "{heard}");
        } else {
            let shown = saved(answer);
            assert_eq!(shown.page.0, "Alex Example");
            assert!(shown.private);
            assert!(home.read(ALEX).contains(kept), "{}", home.read(ALEX));
            let line = home.read(ALEX);
            assert!(
                line.lines()
                    .any(|l| l.contains("Friday") && l.contains("#private")),
                "{line}"
            );
        }
    }
}

/// R-136: only an error keeps the fact. With a page nobody can read in the folder it is taken back all
/// the same, so the to-do it became must stay, and what may be left is said.
#[test]
fn a_fact_given_up_is_gone_though_a_page_cannot_be_read() {
    let mut home = Home::new("remembering-given-up");
    let time = "2026-12-24T10:00:00.2Z";
    let first = saved(tell(&mut home.store, &prefers(), CALLS, at(time)).unwrap()).changes;
    let left = give_up(&mut home.store, &first, at("2026-12-24T10:00:01.4Z"));
    assert_eq!(left, Ok(None));
    std::fs::write(home.root.join("people/Kim.md"), [0xff, 0xfe]).unwrap();
    let time = "2026-12-24T10:00:02.2Z";
    let second = saved(tell(&mut home.store, &prefers(), CALLS, at(time)).unwrap()).changes;
    let left = give_up(&mut home.store, &second, at("2026-12-24T10:00:03.4Z"));
    assert_eq!(left, Ok(Some("The fact may still be on: Kim".to_owned())));
    let now = home.read(ALEX);
    assert!(!now.contains("prefers a call"), "{now}");
}

/// AC-8a, R-18: told, put in the place of another, and forgotten: the log has none of it, and the one it
/// replaced stays in History.
#[test]
fn told_and_forgotten() {
    let mut home = Home::new("remembering-forget");
    let now = at("2026-12-24T10:00:00.2Z");
    let shown = saved(tell(&mut home.store, &prefers(), CALLS, now).unwrap());
    let shown = replace(&mut home.store, shown, 0, at("2026-12-24T10:00:02.3Z")).unwrap();
    let mut waits = IntakeStore::open(&home.root.with_file_name("knowledge.sqlite3")).unwrap();
    let now = at("2026-12-24T10:00:04.4Z");
    let plan = look(&mut home.store, &mut waits, &shown.fact, now).unwrap();
    assert_eq!(plan.words, "prefers a call");
    assert!(plan.stays.is_empty(), "{:?}", plan.stays.len());
    assert!(
        forget(&mut home.store, &mut waits, &plan, now)
            .unwrap()
            .is_empty()
    );
    let log = home.read(".hyperme/log.jsonl");
    for text in home.all().iter().chain([&log]) {
        assert!(!text.contains("prefers a call"), "{text}");
    }
    let page = home.read(ALEX);
    let (_, history) = page.split_once("## History").unwrap();
    assert!(history.contains("likes email"), "{page}");
}
