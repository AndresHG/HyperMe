//! What learning read and what waits, on disk (spec 12, `intake.md`, AC-35, AC-38 and AC-46). All
//! invented.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use hyperme_core::knowledge::change::SourceKind;
use hyperme_core::knowledge::copies::Names;
use hyperme_core::knowledge::fact::Page;
use hyperme_core::knowledge::intake::{Ask, Base, Checked, Piece, ROOM, Source, Why, ask, check};
use hyperme_core::knowledge::page;
use hyperme_core::knowledge::who::Known;
use hyperme_core::people::Mailbox;
use hyperme_platform::intake_store::{Ended, IntakeError, IntakeStore, Undone};
use hyperme_platform::knowledge_store::{Disk, KnowledgeStore, OnDisk, StoreError};
use hyperme_platform::learned::{self, State};
use hyperme_platform::remembering::{self, Moment};
use serde_json::{Value, json};
use time::{Date, Month, PrimitiveDateTime, Time};

const AT: &str = "2026-03-03T10:00:00Z";

/// An invented folder and the file beside it.
struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn home() -> Home {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let name = format!(
        "hyperme-intake-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let home = Home(std::env::temp_dir().join(name));
    let _ = std::fs::remove_dir_all(&home.0);
    home.folder().create().unwrap();
    for (path, id, kind) in [
        ("people/Ana Ruiz.md", "ana", "person"),
        ("organisations/Acme.md", "acme", "organisation"),
    ] {
        let name = path.rsplit('/').next().unwrap().trim_end_matches(".md");
        std::fs::write(home.0.join("kb").join(path), format!("---\nid: {id}\ntype: {kind}\n---\n# {name}\n\n## Now\n\n- is there (2026-01-01) ^old{id:0>7}\n")).unwrap();
    }
    home
}

impl Home {
    fn folder(&self) -> KnowledgeStore {
        KnowledgeStore::new(self.0.join("kb"), "this-mac")
    }
    fn store(&self) -> IntakeStore {
        IntakeStore::open(&self.0.join("knowledge.sqlite3")).unwrap()
    }
    fn texts(&self) -> BTreeMap<String, String> {
        let folder = self.folder();
        let read = |p: String| (p.clone(), folder.read(&p).unwrap());
        folder.pages().unwrap().into_iter().map(read).collect()
    }
    fn page(&self, path: &str) -> String {
        self.texts().remove(path).unwrap()
    }
    /// The answer to a mail, checked against the folder as it is now.
    fn read(&self, text: &str, facts: &[(&str, &str, bool)]) -> (Ask, Vec<(String, Checked)>) {
        let source = Source {
            kind: SourceKind::Mail,
            id: "t1".into(),
            title: "The offer".into(),
            people: Mailbox::parse_list("Ana Ruiz"),
            stays: false,
            pieces: vec![Piece {
                id: text[..2].into(),
                at: PrimitiveDateTime::new(
                    Date::from_calendar_date(2026, Month::March, 3).unwrap(),
                    Time::from_hms(10, 0, 0).unwrap(),
                ),
                who: None,
                mine: false,
                text: text.into(),
            }],
        };
        let texts = self.texts();
        let texts: Vec<_> = texts
            .iter()
            .map(|(path, text)| (page::header(text).unwrap().id, path, text))
            .collect();
        let pages: Vec<_> = texts
            .iter()
            .map(|(id, path, text)| Page { id, path, text })
            .collect();
        let known: Vec<_> = pages
            .iter()
            .filter_map(|p| Known::of(p.path, Some(p.text)))
            .collect();
        let (files, struck) = (Names::of(&pages), HashSet::new());
        let base = Base {
            pages: &pages,
            known: &known,
            files: &files,
            struck: &struck,
            waiting: &[],
        };
        let asked = ask(&source, &HashSet::new(), &base, ROOM).unwrap();
        let name = |said: &str| json!({"said": said, "whole": said, "other": ""});
        let fact = |&(about, sentence, sensitive): &(&str, &str, bool)| {
            json!({
                "sentence": sentence, "about": name(about), "names": [name("Acme")], "sensitive": sensitive, "piece": 1, "quote": text,
            })
        };
        let answer = json!({"facts": facts.iter().map(fact).collect::<Vec<Value>>()});
        let (good, dropped) = check(&asked, &answer, &base, false).unwrap();
        assert_eq!(dropped, []);
        let id = |n: usize| format!("{}{n:0>8}", &text[..2]);
        (
            asked,
            good.into_iter()
                .enumerate()
                .map(|(n, fact)| (id(n), fact))
                .collect(),
        )
    }
}

const TEXT: &str = "m1 Ana Ruiz signs the Acme offer, and Lee Wong pays it";
/// Two that can be saved, on two pages, and two that wait.
const MIXED: [(&str, &str, bool); 4] = [
    ("Ana Ruiz", "signs the Acme offer", false),
    ("Acme", "has an offer", false),
    ("Ana Ruiz", "is x", true),
    ("Lee Wong", "pays it", false),
];

/// AC-35, R-60: what was read is known by its ids, and never by its words.
#[test]
fn read_once() {
    let home = home();
    let mut store = home.store();
    let (asked, _) = home.read(TEXT, &[]);
    assert_eq!(
        store.pieces(SourceKind::Mail, "t1").unwrap(),
        HashSet::new()
    );
    store.ended_badly(&asked, Ended::CutOff, AT).unwrap();
    assert_eq!(store.ended(&asked.read).unwrap(), Some(Ended::CutOff));
    assert_eq!(
        store.pieces(SourceKind::Mail, "t1").unwrap(),
        HashSet::new()
    );
    assert!(store.keep(&asked, &[], "c1", AT).unwrap());
    assert_eq!(store.ended(&asked.read).unwrap(), Some(Ended::Nothing));
    let mut store = home.store();
    assert_eq!(
        store.pieces(SourceKind::Mail, "t1").unwrap(),
        HashSet::from(["m1".to_owned()])
    );
    assert_eq!(
        store.pieces(SourceKind::Question, "t1").unwrap(),
        HashSet::new()
    );
    // It ended well: nothing after that says otherwise.
    store.ended_badly(&asked, Ended::Failed, AT).unwrap();
    assert!(
        !store
            .keep(&asked, &home.read(TEXT, &MIXED).1, "c1", AT)
            .unwrap()
    );
    assert_eq!(store.ended(&asked.read).unwrap(), Some(Ended::Nothing));
    assert_eq!(store.waiting().unwrap().len(), 0);
}

/// Stops the program at write number `left` of the folder, before it or just after.
struct Stops {
    left: usize,
    after: bool,
}

impl Stops {
    fn at<T>(&mut self, write: impl FnOnce() -> std::io::Result<T>) -> std::io::Result<T> {
        self.left = self.left.wrapping_sub(1);
        if self.left != usize::MAX {
            return write();
        }
        if self.after {
            write()?;
        }
        Err(std::io::Error::other("stopped"))
    }
}

impl Disk for Stops {
    fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        self.at(|| OnDisk.append(path, bytes))
    }
    fn replace(
        &mut self,
        path: &Path,
        bytes: &[u8],
        still: &dyn Fn() -> bool,
    ) -> std::io::Result<bool> {
        self.at(|| OnDisk.replace(path, bytes, still))
    }
    fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
        self.at(|| OnDisk.remove(path, still))
    }
}

/// AC-38, R-61: stopped before and after every write of the folder, the next start has every fact
/// once: those to save on their pages, the others waiting.
#[test]
fn stopped_after_every_write() {
    let whole = {
        let home = home();
        let (asked, facts) = home.read(TEXT, &MIXED);
        home.store().keep(&asked, &facts, "c1", AT).unwrap();
        assert_eq!(home.store().finish(&mut home.folder(), AT).unwrap(), 2);
        home.texts()
    };
    assert!(
        whole["people/Ana Ruiz.md"].contains("- signs the [[Acme]] offer (2026-03-03) ^m100000000"),
        "{whole:?}"
    );
    let mut stops = 0;
    for after in [false, true] {
        for left in 0.. {
            let home = home();
            let (asked, facts) = home.read(TEXT, &MIXED);
            assert!(home.store().keep(&asked, &facts, "c1", AT).unwrap());
            let mut folder =
                KnowledgeStore::with_disk(home.0.join("kb"), "this-mac", Stops { left, after });
            let ended = home.store().finish(&mut folder, AT);
            stops += usize::from(ended.is_err());
            home.store().finish(&mut home.folder(), AT).unwrap();
            assert_eq!(home.texts(), whole, "{left} {after}");
            let waits: Vec<_> = home
                .store()
                .waiting()
                .unwrap()
                .into_iter()
                .map(|(_, f)| f.waits)
                .collect();
            assert_eq!(
                waits,
                [vec![Why::Private], vec![Why::New("Lee Wong".into())]]
            );
            assert_eq!(home.store().finish(&mut home.folder(), AT).unwrap(), 0);
            if ended.is_ok() {
                break;
            }
        }
    }
    assert!(stops > 6, "{stops}");
}

/// R-61: a stop after the pages were written and before the file knew it. And a read with nothing
/// but waiting facts writes nothing.
#[test]
fn already_in_the_log() {
    let home = home();
    let (asked, facts) = home.read(TEXT, &MIXED);
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    let kept = std::fs::read(home.0.join("knowledge.sqlite3")).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let whole = home.texts();
    std::fs::write(home.0.join("knowledge.sqlite3"), kept).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    assert_eq!(home.texts(), whole);
    assert_eq!(home.store().waiting().unwrap().len(), 2);

    let (asked, facts) = home.read("m2 Ana Ruiz is x for Acme", &[("Ana Ruiz", "is y", true)]);
    home.store().keep(&asked, &facts, "c2", AT).unwrap();
    assert_eq!(home.store().finish(&mut home.folder(), AT).unwrap(), 0);
    assert_eq!(
        (home.texts(), home.store().waiting().unwrap().len()),
        (whole, 3)
    );
}

/// R-64: a page that cannot be written now keeps its facts waiting, and not the others; once it is
/// mended, a yes saves them.
#[test]
fn one_bad_page() {
    for broken in ["header", "code"] {
        let home = home();
        let (asked, facts) = home.read(TEXT, &MIXED);
        home.store().keep(&asked, &facts, "c1", AT).unwrap();
        let ana = home.0.join("kb/people/Ana Ruiz.md");
        let good = std::fs::read_to_string(&ana).unwrap();
        let bad = match broken {
            "header" => good.replace("id: ana", "id: [ana"),
            _ => good.replace("## Now", "```\nnever closed\n## Now"),
        };
        std::fs::write(&ana, &bad).unwrap();
        assert_eq!(home.store().finish(&mut home.folder(), AT).unwrap(), 1);
        assert_eq!(std::fs::read_to_string(&ana).unwrap(), bad, "{broken}");
        assert!(
            home.page("organisations/Acme.md")
                .contains("- has an offer")
        );
        let mut waiting = home.store().waiting().unwrap();
        waiting.truncate(1);
        assert_eq!(waiting[0].1.waits, [Why::NoPage], "{broken}");

        std::fs::write(&ana, &good).unwrap();
        waiting[0].1.accept("ana", false);
        home.store().accept(&waiting, "c2").unwrap();
        assert_eq!(home.store().finish(&mut home.folder(), AT).unwrap(), 1);
        assert!(
            home.page("people/Ana Ruiz.md")
                .contains("- signs the [[Acme]] offer")
        );
    }
}

/// Refuses to write one page, as when it is locked in Finder.
struct Locked;

impl Disk for Locked {
    fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        OnDisk.append(path, bytes)
    }
    fn replace(
        &mut self,
        path: &Path,
        bytes: &[u8],
        still: &dyn Fn() -> bool,
    ) -> std::io::Result<bool> {
        if path.ends_with("Ana Ruiz.md") {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        OnDisk.replace(path, bytes, still)
    }
    fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
        OnDisk.remove(path, still)
    }
}

impl Home {
    fn locked(&self) -> KnowledgeStore<Locked> {
        KnowledgeStore::with_disk(self.0.join("kb"), "this-mac", Locked)
    }
}

/// R-61, R-64: a fact whose page is locked is not taken for saved: it waits, and a yes saves it. An
/// undo that the lock stops is finished by the next one.
#[test]
fn a_locked_page() {
    let home = home();
    let before = home.texts();
    let (asked, facts) = home.read(TEXT, &MIXED);
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    assert_eq!(home.store().finish(&mut home.locked(), AT).unwrap(), 1);
    // What waits is on no page, nor the heading for it.
    let acme = home.page("organisations/Acme.md");
    assert!(acme.contains("has an offer"));
    assert_eq!(acme.matches("## ").count(), 1, "{acme}");
    let mut waiting = home.store().waiting().unwrap();
    waiting.truncate(1);
    assert_eq!(waiting[0].1.waits, [Why::NoPage]);
    waiting[0].1.accept("ana", false);
    home.store().accept(&waiting, "c2").unwrap();
    assert_eq!(home.store().finish(&mut home.folder(), AT).unwrap(), 1);
    assert!(
        home.page("people/Ana Ruiz.md")
            .contains("- signs the [[Acme]] offer")
    );

    let undone = home
        .store()
        .undo_read(&mut home.locked(), &asked.read, AT)
        .unwrap();
    assert_eq!(
        (undone.stay.len(), undone.left),
        (0, vec!["people/Ana Ruiz.md".to_owned()])
    );
    assert!(home.page("people/Ana Ruiz.md").contains("- signs the"));
    let undone = home
        .store()
        .undo_read(&mut home.folder(), &asked.read, AT)
        .unwrap();
    assert_eq!(undone, Undone::default());
    assert_eq!(home.texts(), before);
}

/// R-75: a page that is gone, or cannot be read, does not stop the undo of the others.
#[test]
fn undo_without_a_page() {
    for (path, other, gone) in [
        ("organisations/Acme.md", "people/Ana Ruiz.md", true),
        ("organisations/Acme.md", "people/Ana Ruiz.md", false),
        ("people/Ana Ruiz.md", "organisations/Acme.md", false),
        ("people/Ana Ruiz.md", "organisations/Acme.md", true),
    ] {
        let home = home();
        let before = home.texts();
        let (asked, facts) = home.read(TEXT, &MIXED);
        home.store().keep(&asked, &facts, "c1", AT).unwrap();
        home.store().finish(&mut home.folder(), AT).unwrap();
        let file = home.0.join("kb").join(path);
        let text = std::fs::read_to_string(&file).unwrap();
        if gone {
            std::fs::remove_file(&file).unwrap();
        } else {
            std::fs::write(&file, text.replace("\nid: ", "\nid: [")).unwrap();
        }
        let undone = home
            .store()
            .undo_read(&mut home.folder(), &asked.read, AT)
            .unwrap();
        // While Ana's fact stands, so does its line on Acme's page.
        let own = ["signs the", "has an offer"][usize::from(other.contains("Acme"))];
        assert!(!home.page(other).contains(own), "{path} {gone}");
        assert_eq!(undone.stay, [""; 0]);
        if gone {
            assert_eq!(undone.left, [""; 0]);
            assert_eq!(home.page(other), before[other], "{path}");
            continue;
        }
        assert_eq!(undone.left, [path]);
        std::fs::write(&file, text).unwrap();
        home.store()
            .undo_read(&mut home.folder(), &asked.read, AT)
            .unwrap();
        assert_eq!(home.texts(), before, "{path}");
    }
}

/// R-75: a page with nothing but a line of another page's fact, that cannot be read, is tried again.
#[test]
fn undo_with_a_copy_out_of_reach() {
    let home = home();
    let before = home.texts();
    let (asked, facts) = home.read(TEXT, &MIXED[..1]);
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let file = home.0.join("kb/organisations/Acme.md");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("signs the"));
    std::fs::write(&file, text.replace("\nid: ", "\nid: [")).unwrap();
    let undo = || {
        let mut store = home.store();
        store
            .undo_read(&mut home.folder(), &asked.read, AT)
            .unwrap()
    };
    assert_eq!(undo().left, ["organisations/Acme.md"]);
    std::fs::write(&file, text).unwrap();
    assert_eq!(undo(), Undone::default());
    assert_eq!(home.texts(), before);

    // Her page is locked: the line on the other page stays as it is, heading and all, until hers goes.
    let home = self::home();
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let whole = home.texts();
    let undo = |folder: &mut KnowledgeStore<Locked>| {
        home.store().undo_read(folder, &asked.read, AT).unwrap()
    };
    assert!(
        undo(&mut home.locked())
            .left
            .contains(&"people/Ana Ruiz.md".to_owned())
    );
    assert_eq!(home.texts(), whole);
    let mut store = home.store();
    assert_eq!(
        store
            .undo_read(&mut home.folder(), &asked.read, AT)
            .unwrap(),
        Undone::default()
    );
    assert_eq!(home.texts(), before);

    // Her page has another name and cannot be read: it may still say it, so the copy stays.
    let home = self::home();
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let people = home.0.join("kb/people");
    let text = std::fs::read_to_string(people.join("Ana Ruiz.md")).unwrap();
    std::fs::remove_file(people.join("Ana Ruiz.md")).unwrap();
    std::fs::write(people.join("Ana R.md"), text.replace("\nid: ", "\nid: [")).unwrap();
    let undo = || {
        let mut store = home.store();
        store
            .undo_read(&mut home.folder(), &asked.read, AT)
            .unwrap()
    };
    assert_eq!(undo().left, ["people/Ana Ruiz.md"]);
    assert!(home.page("organisations/Acme.md").contains("signs the"));
    std::fs::write(people.join("Ana R.md"), text).unwrap();
    assert_eq!(undo(), Undone::default());
    assert_eq!(
        home.page("organisations/Acme.md"),
        before["organisations/Acme.md"]
    );
    assert_eq!(home.page("people/Ana R.md"), before["people/Ana Ruiz.md"]);
}

/// R-75: a fact that moved to another page, as in a merge, is taken back there; edited, it stays with
/// its line on the other page.
#[test]
fn undo_on_another_page() {
    for edited in [false, true] {
        let home = home();
        let (asked, facts) = home.read(TEXT, &MIXED[..1]);
        home.store().keep(&asked, &facts, "c1", AT).unwrap();
        home.store().finish(&mut home.folder(), AT).unwrap();
        let ana = home.0.join("kb/people/Ana Ruiz.md");
        let mut text = std::fs::read_to_string(&ana).unwrap();
        if edited {
            text = text.replace("signs the", "never signs the");
        }
        std::fs::remove_file(&ana).unwrap();
        let kept = text.replace("id: ana\n", "id: kept\naliases: [Ana Ruiz]\n");
        std::fs::write(home.0.join("kb/people/Ana.md"), kept).unwrap();
        let undone = home
            .store()
            .undo_read(&mut home.folder(), &asked.read, AT)
            .unwrap();
        assert_eq!(undone.stay.len(), usize::from(edited));
        for path in ["people/Ana.md", "organisations/Acme.md"] {
            let page = home.page(path);
            assert_eq!(page.contains("signs the"), edited, "{path} {page}");
        }
    }
}

/// R-75: a fact the user edited stays whole, its line on another page too; and one that a stop left
/// in the log only is taken back all the same.
#[test]
fn undo_what_is_there() {
    let home = home();
    let before = home.texts();
    let (asked, facts) = home.read(TEXT, &MIXED);
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    let kept = std::fs::read(home.0.join("knowledge.sqlite3")).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let whole = home.texts();
    std::fs::write(home.0.join("knowledge.sqlite3"), &kept).unwrap();
    home.store()
        .undo_read(&mut home.folder(), &asked.read, AT)
        .unwrap();
    assert_eq!(home.texts(), before);

    let home = self::home();
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let ana = "people/Ana Ruiz.md";
    let text = whole[ana].replace("signs the", "never signs the");
    std::fs::write(home.0.join("kb").join(ana), &text).unwrap();
    let undone = home
        .store()
        .undo_read(&mut home.folder(), &asked.read, AT)
        .unwrap();
    assert_eq!(undone.stay, ["m100000000"]);
    assert_eq!(home.page(ana), text);
    let acme = home.page("organisations/Acme.md");
    assert!(
        acme.contains("^m100000000") && !acme.contains("has an offer"),
        "{acme}"
    );
}

/// One fact of the file that cannot be read stops no other, and is counted.
#[test]
fn one_bad_row() {
    let home = home();
    let (asked, facts) = home.read(TEXT, &MIXED);
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    let db = rusqlite::Connection::open(home.0.join("knowledge.sqlite3")).unwrap();
    db.execute(
        "UPDATE fact SET body = '{}' WHERE id IN ('m100000000', 'm100000002')",
        [],
    )
    .unwrap();
    assert_eq!(home.store().finish(&mut home.folder(), AT).unwrap(), 1);
    assert_eq!(home.store().waiting().unwrap().len(), 1);
    assert_eq!(home.store().unreadable().unwrap(), 2);
    assert_eq!(home.store().finish(&mut home.folder(), AT).unwrap(), 0);
}

/// With no folder nothing is lost: it is saved when the folder is there again.
#[test]
fn no_folder() {
    let home = home();
    let (asked, facts) = home.read(TEXT, &MIXED);
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    std::fs::rename(home.0.join("kb"), home.0.join("away")).unwrap();
    let gone = home.store().finish(&mut home.folder(), AT);
    assert!(
        matches!(gone, Err(IntakeError::Folder(StoreError::NoFolder))),
        "{gone:?}"
    );
    std::fs::rename(home.0.join("away"), home.0.join("kb")).unwrap();
    assert_eq!(home.store().finish(&mut home.folder(), AT).unwrap(), 2);
}

/// AC-46, R-75: undoing a read takes back what it saved, what the user accepted later and what still
/// waits. A line edited since stays, and is said. Another read stays whole.
#[test]
fn undo_a_read() {
    for edited in [false, true] {
        let home = home();
        let (other, facts) = home.read(
            "m2 Ana Ruiz knows Acme well",
            &[("Ana Ruiz", "knows Acme well", false)],
        );
        home.store().keep(&other, &facts, "c0", AT).unwrap();
        home.store().finish(&mut home.folder(), AT).unwrap();
        let before = home.texts();

        let (asked, facts) = home.read(TEXT, &MIXED);
        home.store().keep(&asked, &facts, "c1", AT).unwrap();
        home.store().finish(&mut home.folder(), AT).unwrap();
        let mut yes = home.store().waiting().unwrap();
        yes.truncate(1);
        yes[0].1.accept("ana", false);
        home.store().accept(&yes, "c2").unwrap();
        // The yes was given, and the program stopped before it was saved.
        assert_eq!(home.store().waiting().unwrap().len(), 1);
        if edited {
            home.store().finish(&mut home.folder(), AT).unwrap();
            assert!(
                home.page("people/Ana Ruiz.md")
                    .contains("- is x (2026-03-03) #private ^m100000002"),
                "{}",
                home.page("people/Ana Ruiz.md")
            );
            let acme = home.0.join("kb/organisations/Acme.md");
            let text = std::fs::read_to_string(&acme)
                .unwrap()
                .replace("has an offer", "has a good offer");
            std::fs::write(acme, text).unwrap();
        }
        let undone = home
            .store()
            .undo_read(&mut home.folder(), &asked.read, AT)
            .unwrap();
        assert_eq!(
            undone.stay,
            if edited {
                vec!["m100000001".to_owned()]
            } else {
                vec![]
            }
        );
        assert_eq!(home.store().waiting().unwrap().len(), 0);
        if edited {
            assert!(
                home.page("organisations/Acme.md")
                    .contains("- has a good offer")
            );
            assert_eq!(
                home.page("people/Ana Ruiz.md"),
                before["people/Ana Ruiz.md"]
            );
        } else {
            assert_eq!(home.texts(), before);
        }
        // It is not read again, and a second undo does nothing.
        assert!(
            home.store()
                .pieces(SourceKind::Mail, "t1")
                .unwrap()
                .contains("m1")
        );
        let now = home.texts();
        home.store()
            .undo_read(&mut home.folder(), &asked.read, AT)
            .unwrap();
        assert_eq!(home.texts(), now);
    }
}

/// R-65: a refused fact, a saved one and an undone one leave no word in the file.
#[test]
fn no_words_left() {
    let home = home();
    let (asked, facts) = home.read(TEXT, &MIXED);
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    let words = |home: &Home| {
        let mut all = Vec::new();
        for file in std::fs::read_dir(&home.0)
            .unwrap()
            .flatten()
            .filter(|f| f.path().is_file())
        {
            all.extend(std::fs::read(file.path()).unwrap());
        }
        String::from_utf8_lossy(&all).matches("offer").count()
    };
    assert!(words(&home) > 0);
    home.store().finish(&mut home.folder(), AT).unwrap();
    let ids: Vec<_> = home
        .store()
        .waiting()
        .unwrap()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    home.store().refuse(&ids).unwrap();
    assert_eq!(words(&home), 0);
}

/// Learned, over the read of [`MIXED`] whose first fact ended the old one of Ana's page.
fn after_a_read() -> Home {
    let home = home();
    let (asked, mut facts) = home.read(TEXT, &MIXED);
    facts[0].1.ends = Some("old0000ana".to_owned());
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    home
}

const LATER: Moment<'_> = Moment {
    at: "2026-03-04T10:00:00.5Z",
    today: "2026-03-04",
};

/// R-9, R-14 and R-21: each fact that came in, the newest first, with its words, its page, its source
/// and where its names lead. What waits is not among them.
#[test]
fn learned_lists_what_came_in() {
    let home = after_a_read();
    let rows = learned::list(&home.folder()).unwrap();
    let seen: Vec<_> = rows.iter().map(|r| (&*r.words, &*r.page.0)).collect();
    assert_eq!(
        seen,
        [
            ("has an offer", "Acme"),
            ("signs the Acme offer", "Ana Ruiz")
        ]
    );
    let row = &rows[1];
    assert_eq!(
        (&*row.said, row.state, row.told),
        (TEXT, State::Current, false)
    );
    let source = row.source.as_ref().unwrap();
    assert_eq!(
        (source.kind, &*source.title),
        (SourceKind::Mail, "The offer")
    );
    assert_eq!(row.links.len(), 1);
    assert_eq!(row.links[0].said, "Acme");
    assert_eq!(row.links[0].page, ("Acme".to_owned(), "acme".to_owned()));
    assert!(row.links[0].why.is_some());
    // No word of a fact in a log.
    assert!(!format!("{rows:?}").contains("offer"));
}

/// R-14: one fact of a read is taken back with its lines on other pages, and the one it ended is
/// current again. The other fact stays, and a second time does nothing more.
#[test]
fn learned_takes_one_back() {
    let home = after_a_read();
    let rows = learned::list(&home.folder()).unwrap();
    assert!(!page_now(&home.page("people/Ana Ruiz.md")).contains("is there"));
    for at in ["2026-03-04T10:00:00.5Z", "2026-03-04T10:00:03.5Z"] {
        let left = learned::undo(&mut home.folder(), &rows[1], Moment { at, ..LATER }).unwrap();
        assert_eq!(left, Vec::<String>::new());
        let ana = home.page("people/Ana Ruiz.md");
        assert!(
            page_now(&ana).contains("- is there (2026-01-01) ^old0000ana"),
            "{ana}"
        );
        let acme = home.page("organisations/Acme.md");
        assert!(
            !ana.contains("signs") && !acme.contains("signs"),
            "{ana}{acme}"
        );
        assert!(acme.contains("- has an offer"), "{acme}");
        assert_eq!(learned::list(&home.folder()).unwrap().len(), 1);
    }
}

/// R-75: after one fact was taken back alone, undoing its whole read takes the rest and brings back
/// nothing twice.
#[test]
fn learned_then_the_whole_read() {
    let home = after_a_read();
    let row = learned::list(&home.folder()).unwrap().remove(1);
    learned::undo(&mut home.folder(), &row, LATER).unwrap();
    let read = &row.source.as_ref().unwrap().read;
    let at = "2026-03-04T10:00:03.5Z";
    let undone = home
        .store()
        .undo_read(&mut home.folder(), read, at)
        .unwrap();
    assert_eq!(undone, Undone::default());
    assert_eq!(learned::list(&home.folder()).unwrap().len(), 0);
    let ana = home.page("people/Ana Ruiz.md");
    assert_eq!(ana.matches("is there").count(), 1, "{ana}");
    assert!(page_now(&ana).contains("is there"), "{ana}");
}

/// R-14: a line edited since is not taken back.
#[test]
fn learned_leaves_an_edit() {
    let home = after_a_read();
    let rows = learned::list(&home.folder()).unwrap();
    let path = home.0.join("kb/people/Ana Ruiz.md");
    let edited = home
        .page("people/Ana Ruiz.md")
        .replace("signs the", "signed the");
    std::fs::write(&path, &edited).unwrap();
    let not = learned::undo(&mut home.folder(), &rows[1], LATER).unwrap_err();
    assert_eq!(not, remembering::Why::Edited);
    // Nor is it called wrong: those are not the words on the screen.
    assert!(learned::wrong(&mut home.folder(), &rows[1], LATER).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), edited);
}

/// R-14 and K-13: a wrong fact is struck, listed so, and not learned again of that page; its undo
/// makes it current and free again.
#[test]
fn learned_strikes_a_wrong_one() {
    let home = after_a_read();
    let row = learned::list(&home.folder()).unwrap().remove(1);
    let (change, left) = learned::wrong(&mut home.folder(), &row, LATER).unwrap();
    assert_eq!(left, Vec::<String>::new());
    let now = learned::list(&home.folder()).unwrap().remove(1);
    assert_eq!(
        (&*now.words, now.state),
        ("signs the Acme offer", State::Wrong)
    );
    let struck = home.folder().struck().unwrap();
    assert!(struck.iter().any(|s| s.page == "ana"));

    let after = Moment {
        at: "2026-03-04T10:00:03.5Z",
        ..LATER
    };
    remembering::undo(&mut home.folder(), &[change], after).unwrap();
    assert_eq!(
        learned::list(&home.folder()).unwrap()[1].state,
        State::Current
    );
    assert!(home.folder().struck().unwrap().is_empty());
}

/// R-21: "not this one" changes that link only, and the line leaves the page it does not concern.
#[test]
fn learned_changes_one_link() {
    let home = after_a_read();
    let row = learned::list(&home.folder()).unwrap().remove(1);
    let mut folder = home.folder();
    learned::relink(&mut folder, &row, "Acme", Some("acme"), None, LATER).unwrap();
    assert!(!home.page("organisations/Acme.md").contains("signs"));
    let row = learned::list(&folder).unwrap().remove(1);
    assert_eq!((&*row.words, row.links.len()), ("signs the Acme offer", 0));

    let after = Moment {
        at: "2026-03-04T10:00:03.5Z",
        ..LATER
    };
    learned::relink(&mut folder, &row, "Acme", None, Some("acme"), after).unwrap();
    let row = learned::list(&folder).unwrap().remove(1);
    assert_eq!(row.links[0].page.1, "acme");
    // The user said it: there are no words to show as a reason.
    assert_eq!(row.links[0].why, None);
    assert!(home.page("organisations/Acme.md").contains("signs"));
}

/// R-11, R-12 and R-21: a fact shows the current one it does not agree with, and a name that is still
/// nobody's; one that was replaced is past. The later read comes first.
#[test]
fn learned_shows_what_is_left_to_settle() {
    let home = home();
    let (asked, mut facts) = home.read(TEXT, &MIXED[..1]);
    facts[0].1.against = Some("old0000ana".to_owned());
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let row = learned::list(&home.folder()).unwrap().remove(0);
    let old = ("old0000ana".to_owned(), "is there".to_owned());
    assert_eq!(row.against, Some(old));

    // Two pages may be the Acme of the next mail.
    let other = home.0.join("kb/organisations/Acme Sur.md");
    let page = "---\nid: sur\ntype: organisation\naliases: [Acme]\n---\n# Acme Sur\n\n## Now\n";
    std::fs::write(other, page).unwrap();
    let acme = home.0.join("kb/organisations/Acme.md");
    std::fs::rename(&acme, home.0.join("kb/organisations/Acme Norte.md")).unwrap();
    let norte = home.0.join("kb/organisations/Acme Norte.md");
    let text = std::fs::read_to_string(&norte).unwrap();
    let text = text.replace(
        "type: organisation\n",
        "type: organisation\naliases: [Acme]\n",
    );
    std::fs::write(&norte, text).unwrap();
    let next = "m2 Ana Ruiz leaves Acme";
    let (asked, mut facts) = home.read(next, &[("Ana Ruiz", "leaves Acme", false)]);
    facts[0].1.ends = Some(row.fact.clone());
    home.store().keep(&asked, &facts, "c2", LATER.at).unwrap();
    home.store().finish(&mut home.folder(), LATER.at).unwrap();

    let rows = learned::list(&home.folder()).unwrap();
    let seen: Vec<_> = rows.iter().map(|r| (&*r.words, r.state)).collect();
    assert_eq!(
        seen,
        [
            ("leaves Acme", State::Current),
            ("signs the Acme offer", State::Past)
        ]
    );
    assert_eq!(rows[1].against, None);
    assert_eq!(rows[0].links, []);
    assert_eq!((rows[0].open.len(), &*rows[0].open[0].said), (1, "Acme"));
    let after = Moment {
        at: "2026-03-04T10:00:03.5Z",
        ..LATER
    };
    learned::relink(
        &mut home.folder(),
        &rows[0],
        "Acme",
        None,
        Some("sur"),
        after,
    )
    .unwrap();
    let row = learned::list(&home.folder()).unwrap().remove(0);
    assert_eq!(row.links[0].page.1, "sur");
    assert_eq!(row.open, []);
}

/// What a page says under Now.
fn page_now(text: &str) -> &str {
    let now = text.split("## Now").nth(1).unwrap();
    now.split("\n## ").next().unwrap()
}
