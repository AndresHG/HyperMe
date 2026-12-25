//! An invented folder with what waits beside it, for the tests that need both.
#![allow(dead_code, reason = "each test file uses its part of it")]

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use hyperme_core::knowledge::change::SourceKind;
use hyperme_core::knowledge::copies::Names;
use hyperme_core::knowledge::fact::Page;
use hyperme_core::knowledge::intake::{Ask, Base, Checked, Piece, ROOM, Source, ask, check};
use hyperme_core::knowledge::page;
use hyperme_core::knowledge::who::Known;
use hyperme_core::people::Mailbox;
use hyperme_platform::intake_store::IntakeStore;
use hyperme_platform::knowledge_store::{Disk, KnowledgeStore, OnDisk};
use serde_json::{Value, json};
use time::{Date, Month, PrimitiveDateTime, Time};

pub const AT: &str = "2026-03-03T10:00:00Z";

/// An invented folder and the file beside it.
pub struct Home(pub PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn home() -> Home {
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
    pub fn folder(&self) -> KnowledgeStore {
        KnowledgeStore::new(self.0.join("kb"), "this-mac")
    }
    pub fn store(&self) -> IntakeStore {
        IntakeStore::open(&self.0.join("knowledge.sqlite3")).unwrap()
    }
    pub fn texts(&self) -> BTreeMap<String, String> {
        let folder = self.folder();
        let read = |p: String| (p.clone(), folder.read(&p).unwrap());
        folder.pages().unwrap().into_iter().map(read).collect()
    }
    pub fn page(&self, path: &str) -> String {
        self.texts().remove(path).unwrap()
    }
    /// The answer to a mail, checked against the folder as it is now.
    pub fn read(&self, text: &str, facts: &[(&str, &str, bool)]) -> (Ask, Vec<(String, Checked)>) {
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

pub const TEXT: &str = "m1 Ana Ruiz signs the Acme offer, and Lee Wong pays it";
/// Two that can be saved, on two pages, and two that wait.
pub const MIXED: [(&str, &str, bool); 4] = [
    ("Ana Ruiz", "signs the Acme offer", false),
    ("Acme", "has an offer", false),
    ("Ana Ruiz", "is x", true),
    ("Lee Wong", "pays it", false),
];

/// Stops the program at write number `left` of the folder, before it or just after.
pub struct Stops {
    pub left: usize,
    pub after: bool,
}

impl Stops {
    pub fn at<T>(&mut self, write: impl FnOnce() -> std::io::Result<T>) -> std::io::Result<T> {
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

/// Every file there is, the log and the database included.
pub fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut all = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all.extend(files(&path));
        } else {
            all.insert(path.display().to_string(), std::fs::read(&path).unwrap());
        }
    }
    all
}

#[track_caller]
pub fn no_byte_of(home: &Home, words: &str) {
    for (path, bytes) in files(&home.0) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(words), "{words} is in {path}");
    }
}
