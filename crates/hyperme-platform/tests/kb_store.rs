//! The knowledge folder on disk (spec 12): a change is whole or absent whatever stops it, and what
//! the user does in the files stays.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use hyperme_core::knowledge::change::{Change, NewPage, PageEdit};
use hyperme_core::knowledge::page::{LineEdit, Placed, Section};
use hyperme_platform::knowledge_store::{Disk, KnowledgeStore, OnDisk, StoreError};

const ALEX: &str = "people/Alex Example.md";
const ACME: &str = "organisations/Acme.md";
const OLD: &str = "- prefers a call (2026-11-12) · told ^f8d1x0m4rt";
const NEW: &str = "- prefers email (2026-12-23) · told ^f8d1x0m4rt";

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("kb").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn page(id: &str, kind: &str, lines: &str) -> String {
    format!("---\nid: {id}\ntype: {kind}\n---\n# A page\n\n*mine*\n\n## Now\n{lines}\n")
}

/// A folder with two invented pages.
fn folder(name: &str) -> PathBuf {
    let root = temp_dir(name);
    KnowledgeStore::new(&root, "this-mac").create().unwrap();
    std::fs::write(root.join(ALEX), page("alex", "person", OLD)).unwrap();
    std::fs::write(root.join(ACME), page("acme", "organisation", "- mine")).unwrap();
    root
}

fn now(line: &str) -> Option<Placed> {
    let line = line.to_owned();
    Some(Placed {
        section: Section::Now,
        line,
    })
}

fn edit(page: &str, path: &str, fact: &str, from: Option<Placed>, to: Option<Placed>) -> PageEdit {
    PageEdit {
        page: page.into(),
        path: path.into(),
        edit: LineEdit {
            fact: fact.into(),
            from,
            to,
        },
    }
}

/// A change of all it can be: a new page, a fact on it, a line changed and a line added.
fn change(id: &str) -> Change {
    Change {
        id: id.into(),
        at: "2026-12-23T22:00:00Z".into(),
        new_pages: vec![NewPage {
            path: "contexts/Acme pilot.md".into(),
            text: page("pilot", "context", "- mine too"),
        }],
        edits: vec![
            edit("alex", ALEX, "f8d1x0m4rt", now(OLD), now(NEW)),
            edit(
                "acme",
                ACME,
                "f0q7r4c9ze",
                None,
                now("- buys in March ^f0q7r4c9ze"),
            ),
            edit(
                "pilot",
                "contexts/Acme pilot.md",
                "f5t2w8k1nb",
                None,
                now("- starts in March ^f5t2w8k1nb"),
            ),
        ],
    }
}

fn texts(root: &Path) -> BTreeMap<String, String> {
    let store = KnowledgeStore::new(root, "this-mac");
    let read = |p: String| (p.clone(), store.read(&p).unwrap());
    store.pages().unwrap().into_iter().map(read).collect()
}

/// Stops the program at write number `left`, which reaches the disk only as far as `part` allows.
struct Stops {
    left: usize,
    /// Of the write that stops: `None` not at all, else this share of an append's bytes, in tenths.
    part: Option<usize>,
}

impl Stops {
    fn stop(&mut self) -> bool {
        self.left = self.left.wrapping_sub(1);
        self.left == usize::MAX
    }
}

impl Disk for Stops {
    fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if !self.stop() {
            return OnDisk.append(path, bytes);
        }
        if let Some(part) = self.part {
            OnDisk.append(path, &bytes[..bytes.len() * part / 10])?;
        }
        Err(std::io::Error::other("stopped"))
    }

    fn replace(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if !self.stop() {
            return OnDisk.replace(path, bytes);
        }
        // A replace is all or nothing; a full `part` is the crash right after it.
        if self.part == Some(10) {
            OnDisk.replace(path, bytes)?;
        }
        Err(std::io::Error::other("stopped"))
    }
}

/// Runs the change with a stop at every write, and at each checks the folder after the next start.
#[track_caller]
fn stopped_everywhere(name: &str, parts: &[Option<usize>]) {
    let before = texts(&folder(name));
    let whole = {
        let root = folder(name);
        KnowledgeStore::new(&root, "this-mac")
            .commit(&change("c1"))
            .unwrap();
        texts(&root)
    };
    assert_eq!(whole.len(), 3);
    let (mut absent, mut finished) = (0, 0);
    for part in parts {
        for left in 0.. {
            let root = folder(name);
            let disk = Stops { left, part: *part };
            let ended = KnowledgeStore::with_disk(&root, "this-mac", disk).commit(&change("c1"));
            if ended.is_ok() {
                assert!(left > 5, "each of its writes was stopped at");
                break;
            }
            let mut next = KnowledgeStore::new(&root, "this-mac");
            next.recover().unwrap();
            let after = texts(&root);
            assert!(
                after == before || after == whole,
                "stop {left}, {part:?}: {after:?}"
            );
            if after == before {
                absent += 1
            } else {
                finished += 1
            }
            // The caller was told whether the change is in the log, so it knows not to repeat it.
            let logged = matches!(ended, Err(StoreError::Disk { logged: true, .. }));
            assert!(!logged || after == whole, "stop {left}, {part:?}");
            assert_eq!(next.recover().unwrap(), None, "nothing is left open");
            // And the log takes the next change.
            let mut second = change("c2");
            second.new_pages.clear();
            second.edits = vec![edit(
                "acme",
                ACME,
                "f1a4c6h3vy",
                None,
                now("- next ^f1a4c6h3vy"),
            )];
            next.commit(&second).unwrap();
        }
    }
    assert!(
        absent > 0 && finished > 0,
        "{absent} absent, {finished} finished"
    );
}

/// AC-1: stopped after each single write.
#[test]
fn stop_after_every_write() {
    stopped_everywhere("stop", &[Some(10)]);
}

/// AC-1: the write that was under way is lost, whole or in part, as in a power cut.
#[test]
fn lost_last_writes() {
    stopped_everywhere("lost", &[None, Some(0), Some(1), Some(5), Some(9)]);
}

/// AC-3: an edit saved between HyperMe's reading and its writing stays, on the same line and on
/// another; the caller reads again and says what it would change.
#[test]
fn an_edit_in_between_survives() {
    let root = folder("between");
    let theirs = page("alex", "person", OLD).replace("*mine*", "*mine, and more*");
    std::fs::write(root.join(ALEX), &theirs).unwrap();
    let mut store = KnowledgeStore::new(&root, "this-mac");
    store.commit(&change("c1")).unwrap();
    assert_eq!(store.read(ALEX).unwrap(), theirs.replace(OLD, NEW));

    let root = folder("between-same-line");
    let theirs = page("alex", "person", OLD).replace("a call", "a letter");
    std::fs::write(root.join(ALEX), &theirs).unwrap();
    let before = texts(&root);
    let ended = KnowledgeStore::new(&root, "this-mac").commit(&change("c1"));
    assert!(matches!(ended, Err(StoreError::ChangedMeanwhile(p)) if p == ALEX));
    assert_eq!(texts(&root), before, "no page of the change is written");
}

/// AC-3, R-3: what the user did between a crash and the next start stays, the rest is finished,
/// and the caller hears which page was left.
#[test]
fn an_edit_after_a_crash_survives() {
    let root = folder("crash-edit");
    // The writer's name, the log and the new page are written; then it stops.
    let disk = Stops {
        left: 3,
        part: None,
    };
    KnowledgeStore::with_disk(&root, "this-mac", disk)
        .commit(&change("c1"))
        .unwrap_err();
    let theirs = page("alex", "person", OLD).replace("a call", "a letter");
    std::fs::write(root.join(ALEX), &theirs).unwrap();
    // A renamed page is known by the id in its header (R-7).
    std::fs::rename(root.join(ACME), root.join("organisations/Acme Ltd.md")).unwrap();
    let mut store = KnowledgeStore::new(&root, "this-mac");
    assert_eq!(store.recover().unwrap().unwrap().left, [ALEX]);
    assert_eq!(store.read(ALEX).unwrap(), theirs);
    assert!(
        store
            .read("organisations/Acme Ltd.md")
            .unwrap()
            .contains("buys in March")
    );
    assert!(!root.join(ACME).exists());
}

/// AC-3: a page whose header cannot be read is not written, nor is any page of that change.
#[test]
fn a_broken_header_is_left_alone() {
    let root = folder("broken");
    std::fs::write(root.join(ACME), "---\nid: [\n---\n## Now\n").unwrap();
    let before = texts(&root);
    let ended = KnowledgeStore::new(&root, "this-mac").commit(&change("c1"));
    assert!(matches!(ended, Err(StoreError::BrokenHeader(p)) if p == ACME));
    assert_eq!(texts(&root), before);
}

/// AC-3: nothing outside the folder is opened or written, by path or by link.
#[cfg(unix)]
#[test]
fn never_leaves_the_folder() {
    use std::os::unix::fs::symlink;
    let root = folder("outside");
    let out = temp_dir("outside-target");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("secret.md"), page("secret", "person", "- secret")).unwrap();
    symlink(out.join("secret.md"), root.join("people/link.md")).unwrap();
    std::fs::remove_dir(root.join("meetings")).unwrap();
    symlink(&out, root.join("meetings")).unwrap();
    std::fs::write(root.join("notes.md"), "the user's own").unwrap();
    let mut store = KnowledgeStore::new(&root, "this-mac");
    assert_eq!(store.pages().unwrap(), [ACME, ALEX]);
    let absolute = out.join("secret.md");
    for path in [
        "people/link.md",
        "meetings/secret.md",
        "../outside-target/secret.md",
        "people/../../outside-target/secret.md",
        absolute.to_str().unwrap(),
        "notes.md",
        ".hyperme/log.jsonl",
        "people/.hidden.md",
        "people/photo.png",
    ] {
        assert!(
            matches!(store.read(path), Err(StoreError::NotAPage(_))),
            "{path}"
        );
        let mut change = change("c1");
        change.new_pages[0].path = path.into();
        change.edits.clear();
        assert!(
            matches!(store.commit(&change), Err(StoreError::NotAPage(_))),
            "{path}"
        );
    }
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 1);
}

/// AC-4: a folder that is gone is an error, never an empty one, and is not made again.
#[test]
fn missing_is_not_deleted() {
    let root = folder("missing");
    let mut store = KnowledgeStore::new(&root, "this-mac");
    // As when a disk is not mounted: the folder is there and empty.
    std::fs::remove_dir_all(&root).unwrap();
    std::fs::create_dir(&root).unwrap();
    assert!(matches!(store.pages(), Err(StoreError::NoFolder)));
    assert!(matches!(
        store.commit(&change("c1")),
        Err(StoreError::NoFolder)
    ));
    std::fs::remove_dir(&root).unwrap();
    assert!(matches!(store.pages(), Err(StoreError::NoFolder)));
    assert!(matches!(
        store.commit(&change("c1")),
        Err(StoreError::NoFolder)
    ));
    assert!(!root.exists());
}

/// AC-4: a Mac that does not own the folder reads it, and neither writes nor finishes a change.
#[test]
fn second_mac_reads_only() {
    let root = folder("second");
    let disk = Stops {
        left: 3,
        part: None,
    };
    KnowledgeStore::with_disk(&root, "this-mac", disk)
        .commit(&change("c1"))
        .unwrap_err();
    let before = texts(&root);
    let mut other = KnowledgeStore::new(&root, "other-mac");
    assert!(!other.writable().unwrap());
    assert_eq!(other.recover().unwrap(), None);
    assert!(matches!(
        other.commit(&change("c2")),
        Err(StoreError::ReadOnly)
    ));
    assert_eq!(texts(&root), before);
}
