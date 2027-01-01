//! The knowledge folder on disk (spec 12): a change is whole or absent whatever stops it, and what
//! the user does in the files stays.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use hyperme_core::knowledge::change::{Change, NewPage, PageEdit, Struck};
use hyperme_core::knowledge::copies::{FIRST, spread};
use hyperme_core::knowledge::fact::{Fact, Page, fingerprint, strike, undo};
use hyperme_core::knowledge::merge::merge;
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
        ..Change::default()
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

    fn replace(
        &mut self,
        path: &Path,
        bytes: &[u8],
        still: &dyn Fn() -> bool,
    ) -> std::io::Result<bool> {
        if !self.stop() {
            return OnDisk.replace(path, bytes, still);
        }
        // A replace is all or nothing; a full `part` is the crash right after it.
        if self.part == Some(10) {
            OnDisk.replace(path, bytes, still)?;
        }
        Err(std::io::Error::other("stopped"))
    }

    fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
        if !self.stop() {
            return OnDisk.remove(path, still);
        }
        if self.part == Some(10) {
            OnDisk.remove(path, still)?;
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
            // The recovery is stopped too, at each of its own writes, before one ends.
            for left in 0..4 {
                let disk = Stops { left, part: *part };
                let _ = KnowledgeStore::with_disk(&root, "this-mac", disk).recover();
            }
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
            let logged = matches!(ended, Err(StoreError::Unfinished(_)));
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
    // A sync service may bring the log before the writer's name.
    std::fs::remove_file(root.join(".hyperme/writer")).unwrap();
    assert!(!other.writable().unwrap());
}

/// AC-3: the user saves in an editor while HyperMe's new file is being written: theirs stays, on
/// the page and with the fact.
#[test]
fn a_save_during_the_write_survives() {
    struct Saves(Option<String>);
    impl Disk for Saves {
        fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
            OnDisk.append(path, bytes)
        }
        fn replace(
            &mut self,
            path: &Path,
            bytes: &[u8],
            still: &dyn Fn() -> bool,
        ) -> std::io::Result<bool> {
            let saved = if path.ends_with(ALEX) {
                self.0.take()
            } else {
                None
            };
            // The new file is ready by now, and only the swap is left.
            OnDisk.replace(path, bytes, &|| {
                if let Some(text) = &saved {
                    std::fs::write(path, text).unwrap();
                }
                still()
            })
        }
        fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
            OnDisk.remove(path, still)
        }
    }
    let root = folder("during");
    let theirs = page("alex", "person", OLD).replace("*mine*", "*saved just now*");
    let mut store = KnowledgeStore::with_disk(&root, "this-mac", Saves(Some(theirs.clone())));
    assert!(store.commit(&change("c1")).unwrap().left.is_empty());
    assert_eq!(store.read(ALEX).unwrap(), theirs.replace(OLD, NEW));
}

/// AC-1, AC-4: while an earlier change is open the next one is refused, and says that and not
/// that it was saved; the recovery says what became of the earlier one.
#[test]
fn an_open_change_is_not_taken_for_the_next() {
    let root = folder("open");
    let disk = Stops {
        left: 2,
        part: None,
    };
    let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
    assert!(matches!(
        store.commit(&change("c1")),
        Err(StoreError::Unfinished(_))
    ));
    std::fs::remove_file(root.join(ACME)).unwrap();
    let mut second = change("c2");
    second.new_pages.clear();
    second.edits.truncate(1);
    let mut store = KnowledgeStore::new(&root, "this-mac");
    assert!(matches!(
        store.commit(&second),
        Err(StoreError::EarlierOpen)
    ));
    let done = store.recover().unwrap().unwrap();
    assert_eq!(done.left, [ACME]);
    assert_eq!(done.written, ["contexts/Acme pilot.md", ALEX]);
}

/// R-3: one page that cannot be written blocks neither the rest of its change nor the next one.
#[cfg(unix)]
#[test]
fn one_page_does_not_block_the_others() {
    use std::os::unix::fs::PermissionsExt;
    let root = folder("blocked");
    let long = format!("contexts/{}.md", "a".repeat(240));
    let disk = Stops {
        left: 2,
        part: None,
    };
    let mut first = change("c1");
    first.new_pages[0].path.clone_from(&long);
    first.edits[2].path = long.clone();
    KnowledgeStore::with_disk(&root, "this-mac", disk)
        .commit(&first)
        .unwrap_err();
    let mode = |m| {
        let people = root.join("people");
        std::fs::set_permissions(people, PermissionsExt::from_mode(m)).unwrap();
    };
    mode(0o555);
    // Its folder is gone, and the page is in another.
    std::fs::rename(root.join(ACME), root.join("contexts/Acme.md")).unwrap();
    std::fs::remove_dir(root.join("organisations")).unwrap();
    let done = KnowledgeStore::new(&root, "this-mac").recover();
    mode(0o755);
    let done = done.unwrap().unwrap();
    assert_eq!(done.left, [ALEX]);
    assert_eq!(done.written, [long.as_str(), ACME]);
}

/// R-7, R-16: a new page renamed between the crash and the recovery is not made twice, and one of
/// the user's own at its name stays and is told.
#[test]
fn a_new_page_is_made_once() {
    let root = folder("once");
    let new = "contexts/Acme pilot.md";
    let disk = Stops {
        left: 3,
        part: None,
    };
    KnowledgeStore::with_disk(&root, "this-mac", disk)
        .commit(&change("c1"))
        .unwrap_err();
    std::fs::rename(root.join(new), root.join("contexts/Pilot.md")).unwrap();
    let mut store = KnowledgeStore::new(&root, "this-mac");
    assert!(store.recover().unwrap().unwrap().left.is_empty());
    assert!(!root.join(new).exists());
    assert!(
        store
            .read("contexts/Pilot.md")
            .unwrap()
            .contains("starts in March")
    );

    let root = folder("once-theirs");
    let disk = Stops {
        left: 2,
        part: None,
    };
    KnowledgeStore::with_disk(&root, "this-mac", disk)
        .commit(&change("c1"))
        .unwrap_err();
    let theirs = page("other", "context", "- their page");
    std::fs::write(root.join(new), &theirs).unwrap();
    let mut store = KnowledgeStore::new(&root, "this-mac");
    assert_eq!(store.recover().unwrap().unwrap().left, [new]);
    assert_eq!(store.read(new).unwrap(), theirs);

    // Its name or its id is taken: refused before anything is written, not left out.
    let mut taken = change("c2");
    taken.edits.clear();
    taken.new_pages[0].text = page("fresh", "context", "- mine");
    assert!(matches!(
        store.commit(&taken),
        Err(StoreError::ChangedMeanwhile(_))
    ));
    taken.new_pages[0].path = "contexts/Other.md".into();
    taken.new_pages[0].text = page("alex", "context", "- mine");
    assert!(matches!(store.commit(&taken), Err(StoreError::IdTaken(_))));
    taken.new_pages[0].text = page("fresh", "context", "- mine");
    taken.new_pages.push(NewPage {
        path: "contexts/Third.md".into(),
        ..taken.new_pages[0].clone()
    });
    assert!(matches!(store.commit(&taken), Err(StoreError::IdTaken(_))));
    assert!(!root.join("contexts/Other.md").exists());

    let mut twice = change("c2");
    twice.new_pages[0].path = "contexts/New.md".into();
    twice.new_pages.push(NewPage {
        path: "contexts/NEW.md".into(),
        ..twice.new_pages[0].clone()
    });
    twice.edits.clear();
    assert!(matches!(
        store.commit(&twice),
        Err(StoreError::ChangedMeanwhile(_))
    ));
}

/// R-3: a last change longer than one reading of the log's end is found, and empty lines after it
/// are passed over; the words a crash left in temporary files go.
#[test]
fn a_long_log_is_read_to_its_last_change() {
    let root = folder("long");
    let mut first = change("c1");
    first.new_pages[0].text.push_str(&"long\n".repeat(60_000));
    let disk = Stops {
        left: 2,
        part: None,
    };
    KnowledgeStore::with_disk(&root, "this-mac", disk)
        .commit(&first)
        .unwrap_err();
    let log = root.join(".hyperme/log.jsonl");
    OnDisk.append(&log, b"\n\n").unwrap();
    let left = root.join("people/.Alex Example.md.a1B2c3D4e5.tmp");
    std::fs::write(&left, "words").unwrap();
    let mut store = KnowledgeStore::new(&root, "this-mac");
    assert_eq!(store.recover().unwrap().unwrap().written.len(), 3);
    assert_eq!(store.recover().unwrap(), None);
    assert!(!left.exists());
}

/// R-1: a log or a writer's name that is a link is not followed, read or changed.
#[cfg(unix)]
#[test]
fn a_linked_log_is_refused() {
    for name in ["log.jsonl", "writer"] {
        let root = folder("linked-log");
        let out = temp_dir("linked-log-target");
        std::fs::create_dir_all(&out).unwrap();
        let file = out.join("theirs.txt");
        std::fs::write(&file, "no last line ending").unwrap();
        std::os::unix::fs::symlink(&file, root.join(".hyperme").join(name)).unwrap();
        let mut store = KnowledgeStore::new(&root, "this-mac");
        assert!(
            matches!(store.recover(), Err(StoreError::BrokenLog)),
            "{name}"
        );
        assert!(
            matches!(store.commit(&change("c1")), Err(StoreError::BrokenLog)),
            "{name}"
        );
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "no last line ending"
        );
    }
}

/// AC-4: a folder that takes no writes loses nothing: the change is refused and nothing changes.
#[cfg(unix)]
#[test]
fn a_read_only_folder_refuses_the_change() {
    use std::os::unix::fs::PermissionsExt;
    let root = folder("read-only");
    let before = texts(&root);
    let mode = |m| {
        let own = root.join(".hyperme");
        std::fs::set_permissions(own, PermissionsExt::from_mode(m)).unwrap();
    };
    mode(0o555);
    let ended = KnowledgeStore::new(&root, "this-mac").commit(&change("c1"));
    mode(0o755);
    assert!(matches!(ended, Err(StoreError::Disk(_))), "{ended:?}");
    assert_eq!(texts(&root), before);
}

/// AC-4: a disk that is full after the log has the change does not give the change up: it says so,
/// and once there is room the change is finished.
#[test]
fn a_full_disk_is_finished_later() {
    struct Full(usize);
    impl Disk for Full {
        fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
            OnDisk.append(path, bytes)
        }
        fn replace(
            &mut self,
            path: &Path,
            bytes: &[u8],
            still: &dyn Fn() -> bool,
        ) -> std::io::Result<bool> {
            if self.0 == 0 {
                return Err(std::io::ErrorKind::StorageFull.into());
            }
            self.0 -= 1;
            OnDisk.replace(path, bytes, still)
        }
        fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
            OnDisk.remove(path, still)
        }
    }
    let root = folder("full");
    // Room for the writer's name and the new page, not for the rest.
    let ended = KnowledgeStore::with_disk(&root, "this-mac", Full(2)).commit(&change("c1"));
    assert!(matches!(ended, Err(StoreError::Unfinished(_))), "{ended:?}");
    // The user's own files are not the store's to clean up.
    let own = root.join(".notes.txt.a1B2c3D4e5.tmp");
    std::fs::write(&own, "theirs").unwrap();
    // A crash's copy of the user's own page is.
    let ours = root.join(".me.md.a1B2c3D4e5.tmp");
    std::fs::write(&ours, "- a fact").unwrap();
    let done = KnowledgeStore::new(&root, "this-mac")
        .recover()
        .unwrap()
        .unwrap();
    assert!(done.left.is_empty());
    assert_eq!(done.written.len(), 3);
    assert!(own.exists() && !ours.exists());
}

/// AC-4: a page the user deleted is not written back by a change to it.
#[test]
fn a_deleted_page_is_not_written_back() {
    let root = folder("deleted");
    std::fs::remove_file(root.join(ALEX)).unwrap();
    let before = texts(&root);
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let mut one = change("c1");
    one.new_pages.clear();
    let ended = store.commit(&one);
    assert!(matches!(ended, Err(StoreError::Missing(_))), "{ended:?}");
    assert!(!root.join(ALEX).exists());
    let now = texts(&root);
    let pages = |all: &BTreeMap<String, String>| -> Vec<_> {
        let pages = all.clone().into_iter();
        pages.filter(|(path, _)| path.ends_with(".md")).collect()
    };
    assert_eq!(pages(&now), pages(&before));
}

/// AC-7, R-14: a change is undone by its id alone, once however often it is asked; one edited since
/// is refused; what was struck is known from the log, until that is undone.
#[test]
fn undone_by_its_id() {
    let root = folder("undo");
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let text = store.read(ALEX).unwrap();
    let page = Page {
        id: "alex",
        path: ALEX,
        text: &text,
    };
    let fact = Fact::read(OLD).unwrap();
    store
        .commit(&strike(&fact, page, "2026-12-23", "c1", ""))
        .unwrap();
    assert!(store.struck().unwrap().contains(&wrong("prefers a call")));
    assert_eq!(store.change("c9").unwrap(), None);

    let back = undo(&store.change("c1").unwrap().unwrap(), "c2", "");
    let struck = store.read(ALEX).unwrap();
    std::fs::write(root.join(ALEX), struck.replace("a call", "a letter")).unwrap();
    assert!(matches!(
        store.commit(&back),
        Err(StoreError::ChangedMeanwhile(_))
    ));
    std::fs::write(root.join(ALEX), struck).unwrap();
    assert_eq!(store.commit(&back).unwrap().written, [ALEX]);
    assert!(
        store
            .read(ALEX)
            .unwrap()
            .contains(&format!("## Now\n{OLD}\n"))
    );
    assert!(store.struck().unwrap().is_empty());
    let again = undo(&store.change("c1").unwrap().unwrap(), "c3", "");
    assert_eq!(store.commit(&again).unwrap().written, [""; 0]);
}

/// R-14, R-22: what was struck on a page is struck on the one it was merged into, until that is undone.
#[test]
fn a_strike_follows_a_merge() {
    let root = folder("strike-merge");
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let page = |id: &str, path: &str| {
        let name = path.rsplit('/').next().unwrap().trim_end_matches(".md");
        std::fs::write(
            root.join(path),
            format!("---\nid: {id}\ntype: person\n---\n# {name}\n"),
        )
        .unwrap();
    };
    let paths = [
        ("a", "people/A.md"),
        ("b", "people/B.md"),
        ("c", "people/C.md"),
    ];
    for (id, path) in paths {
        page(id, path);
    }
    let on = |page: &str| Struck {
        page: page.into(),
        ..wrong("prefers a call")
    };
    let strike = Change {
        id: "s1".into(),
        struck: vec![on("a")],
        ..Change::default()
    };
    store.commit(&strike).unwrap();
    let mut join = |keep: usize, gone: usize, id: &str| {
        let text = |n: usize| std::fs::read_to_string(root.join(paths[n].1)).unwrap();
        let (kept, taken) = (text(keep), text(gone));
        let of = |n: usize, text| Page {
            id: paths[n].0,
            path: paths[n].1,
            text,
        };
        let change = merge(of(keep, &kept), of(gone, &taken), id, "").unwrap();
        store.commit(&change).unwrap();
        (change, store.struck().unwrap())
    };
    let (_, struck) = join(1, 0, "m1");
    assert!(struck.contains(&on("b")) && !struck.contains(&on("c")));
    let (second, struck) = join(2, 1, "m2");
    assert!(struck.contains(&on("c")));
    store.commit(&undo(&second, "u1", "")).unwrap();
    let struck = store.struck().unwrap();
    assert!(struck.contains(&on("b")) && !struck.contains(&on("c")));
}

/// Words that are wrong of Alex.
fn wrong(words: &str) -> Struck {
    Struck {
        page: "alex".into(),
        words: fingerprint(words),
    }
}

/// AC-7, R-14: undoing one strike leaves another with the same words, undoing it twice too, and a
/// damaged line in the middle of the log is said, not passed over.
#[test]
fn each_strike_is_its_own() {
    let root = folder("strikes");
    let words = wrong("prefers a call");
    let strike = |id: &str| Change {
        id: id.into(),
        struck: vec![words.clone()],
        ..Change::default()
    };
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let mut run = |change: Change| {
        store.commit(&change).unwrap();
        store.struck().unwrap().contains(&words)
    };
    assert!(run(strike("c1")));
    assert!(run(strike("c2")));
    assert!(run(undo(&strike("c1"), "c3", "")), "the other strike stays");
    let back = undo(&strike("c2"), "c4", "");
    assert!(!run(back.clone()));
    assert!(run(strike("c5")));
    assert!(run(undo(&strike("c1"), "c6", "")), "undone twice");
    assert!(!run(undo(&strike("c5"), "c7", "")));
    assert!(run(undo(&back, "c8", "")), "an undo undone strikes again");

    let log = root.join(".hyperme/log.jsonl");
    let whole = std::fs::read_to_string(&log).unwrap();
    std::fs::write(&log, whole.replacen("\"c2\"", "\"c2", 1)).unwrap();
    assert!(matches!(store.struck(), Err(StoreError::BrokenLog)));
    assert!(matches!(store.change("c1"), Err(StoreError::BrokenLog)));
    std::fs::write(&log, whole + "{\"change\":{\"id").unwrap();
    assert!(
        store.struck().is_ok(),
        "a last line cut short is what a crash leaves"
    );
}

const TWIN: &str = "people/A. Example.md";

/// A folder with the same person on two pages, and the change that makes them one.
fn twins(name: &str) -> (PathBuf, Change) {
    let root = folder(name);
    let twin = page("a", "person", "- plays chess ^f5t2w8k1nb") + "\n## Notes\nmet in Lisbon\n";
    std::fs::write(root.join(TWIN), &twin).unwrap();
    let alex = std::fs::read_to_string(root.join(ALEX)).unwrap();
    let on = |id, path| Page { id, path, text: "" };
    let change = merge(
        Page {
            text: &alex,
            ..on("alex", ALEX)
        },
        Page {
            text: &twin,
            ..on("a", TWIN)
        },
        "c1",
        "",
    );
    (root, change.unwrap())
}

/// AC-1, AC-10: a merge, and its undo, stopped at each write are whole or absent after the next
/// start, and undone it leaves every page as it was.
#[test]
fn a_merge_is_whole_or_absent() {
    for undoing in [false, true] {
        for part in [None, Some(10)] {
            let mut stops = 0;
            loop {
                let (root, mut change) = twins("merge-stop");
                let two = texts(&root);
                let mut store = KnowledgeStore::new(&root, "this-mac");
                if undoing {
                    store.commit(&change).unwrap();
                    change = undo(&change, "c2", "");
                }
                let before = texts(&root);
                let disk = Stops { left: stops, part };
                let ended = KnowledgeStore::with_disk(&root, "this-mac", disk).commit(&change);
                store.recover().unwrap();
                let after = texts(&root);
                match after.len() {
                    3 => assert_eq!(after, two),
                    2 => assert!(
                        after[ALEX].contains("plays chess") && after[ALEX].contains("Lisbon")
                    ),
                    n => panic!("{n} pages"),
                }
                assert!(after != before || !matches!(ended, Err(StoreError::Unfinished(_))));
                if ended.is_ok() {
                    assert_ne!(after, before);
                    break;
                }
                stops += 1;
            }
            assert!(stops > 4, "each of its writes was stopped at: {stops}");
        }
    }
}

/// AC-10, R-4: a page the user edited is not taken away: refused before the change, and kept when
/// it was edited, or the other page was, between a crash and the recovery.
#[test]
fn a_page_edited_since_is_not_taken_away() {
    let (root, change) = twins("merge-edited");
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let edited = store.read(TWIN).unwrap() + "mine\n";
    std::fs::write(root.join(TWIN), &edited).unwrap();
    let refused = store.commit(&change);
    assert!(matches!(refused, Err(StoreError::ChangedMeanwhile(p)) if p == TWIN));

    for (n, theirs) in [TWIN, ALEX].into_iter().enumerate() {
        let (root, change) = twins(&format!("merge-edited-{n}"));
        let disk = Stops {
            left: 2,
            part: None,
        };
        let ended = KnowledgeStore::with_disk(&root, "this-mac", disk).commit(&change);
        assert!(matches!(ended, Err(StoreError::Unfinished(_))), "{ended:?}");
        let mut store = KnowledgeStore::new(&root, "this-mac");
        let twin = store.read(TWIN).unwrap();
        let text = store.read(theirs).unwrap();
        let text = text.replace("type: person\n", "type: person\naliases: [Mine]\n");
        std::fs::write(root.join(theirs), &text).unwrap();
        let done = store.recover().unwrap().unwrap();
        assert!(done.left.contains(&TWIN.to_owned()), "{done:?}");
        let kept = store.read(TWIN).unwrap();
        assert_eq!(kept, if theirs == TWIN { text } else { twin });
    }
}

/// AC-4, R-6: with `writer` lost the folder is read only until the user makes this Mac its writer,
/// which finishes what was open; the other Mac then reads only.
#[test]
fn this_mac_takes_over() {
    let root = folder("take-over");
    let disk = Stops {
        left: 2,
        part: None,
    };
    let mut other = KnowledgeStore::with_disk(&root, "other-mac", disk);
    other.commit(&change("c1")).unwrap_err();
    std::fs::remove_file(root.join(".hyperme/writer")).unwrap();
    let mut store = KnowledgeStore::new(&root, "this-mac");
    assert!(!store.writable().unwrap());
    assert_eq!(store.recover().unwrap(), None);
    store.take_over().unwrap();
    assert!(store.writable().unwrap() && !other.writable().unwrap());
    assert_eq!(store.recover().unwrap().unwrap().written.len(), 3);

    std::fs::remove_dir_all(root.join(".hyperme")).unwrap();
    assert!(matches!(store.take_over(), Err(StoreError::NoFolder)));
}

/// AC-1, AC-10: when a page a merge's undo brings back cannot be written, its facts stay where they
/// are.
#[test]
fn an_undo_without_its_page_moves_nothing() {
    let (root, merged) = twins("undo-theirs");
    let mut store = KnowledgeStore::new(&root, "this-mac");
    store.commit(&merged).unwrap();
    let one = store.read(ALEX).unwrap();
    let disk = Stops {
        left: 1,
        part: None,
    };
    let ended = KnowledgeStore::with_disk(&root, "this-mac", disk).commit(&undo(&merged, "c2", ""));
    assert!(matches!(ended, Err(StoreError::Unfinished(_))), "{ended:?}");
    std::fs::write(root.join(TWIN), page("other", "person", "- theirs")).unwrap();
    let done = store.recover().unwrap().unwrap();
    assert_eq!(done.left, [TWIN, ALEX]);
    assert_eq!(store.read(ALEX).unwrap(), one);
}

/// R-4, R-7: a page file duplicated in Finder has the same id: a line typed in each is saved in
/// each, and a merge waits until there is one.
#[test]
fn a_duplicated_page_file() {
    let (root, merged) = twins("duplicated");
    let copy = "people/A copy.md";
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let twin = store.read(TWIN).unwrap();
    std::fs::write(root.join(copy), &twin).unwrap();
    assert!(matches!(store.commit(&merged), Err(StoreError::IdTaken(p)) if p == copy));

    std::fs::write(root.join(TWIN), twin.clone() + "\n## Now\n- one\n").unwrap();
    std::fs::write(root.join(copy), twin + "\n## Now\n- two\n").unwrap();
    let typed =
        |path, line: &str, id: &str| edit("a", path, id, now(line), now(&format!("{line} ^{id}")));
    let both = Change {
        id: "c1".into(),
        edits: vec![
            typed(TWIN, "- one", "fnew000001"),
            typed(copy, "- two", "fnew000002"),
        ],
        ..Change::default()
    };
    assert!(store.commit(&both).unwrap().left.is_empty());
    assert!(store.read(TWIN).unwrap().contains("- one ^fnew000001"));
    assert!(store.read(copy).unwrap().contains("- two ^fnew000002"));
}

/// AC-10, R-22: after a merge is undone, every line that was not on the page before it is named,
/// with whether it is known to have come with the merge; with nothing left, nothing is named. The
/// same when it is asked again, as after a stop.
#[test]
fn an_undo_says_what_stayed() {
    let gone = "---\nid: g\ntype: person\n---\n# Gone\n\nMet in Lisbon.\nLikes tea.\n\n## Now\n- b two · told ^fbbbbbbbbb\n- a - b ^fccccccccc\n";
    let two = "- b two · told ^fbbbbbbbbb";
    let from = "\n## From Gone\n";
    // Its lines that stay, and after `|` the ones the user wrote or changed.
    for (n, (was, now, stayed)) in [
        ("", "", "|"),
        // Under another heading, further in, or in a block of code: the fact is on both pages.
        (
            two,
            "## Mine\n- b two · told ^fbbbbbbbbb",
            "- b two · told ^fbbbbbbbbb;- a - b ^fccccccccc|## Mine",
        ),
        (
            two,
            "- mine\n  - b two · told ^fbbbbbbbbb",
            "- b two · told ^fbbbbbbbbb|- mine",
        ),
        (
            "- a - b ^fccccccccc\n",
            "```\n- a - b ^fccccccccc\n```\n",
            "- a - b ^fccccccccc|",
        ),
        // The text of the other page, with a word changed, a line typed in it, or its heading gone.
        ("Lisbon", "Porto", "## From Gone;Likes tea.|Met in Porto."),
        (
            "Lisbon.\n",
            "Lisbon.\nmine\n",
            "## From Gone;Met in Lisbon.;Likes tea.|mine",
        ),
        (from, "\n", "Met in Lisbon.;Likes tea.|"),
        // Copied, and only one of the two is taken away.
        (
            "\n## Notes\n",
            "\n## Notes\n- b two · told ^fbbbbbbbbb\n",
            "- b two · told ^fbbbbbbbbb|",
        ),
        (
            "\n## Notes\n",
            "\n## Notes\n- b two · told\n",
            "- b two · told|",
        ),
        (
            "\n## Notes\n",
            "\n## Notes\nMet in Lisbon.\n",
            "Met in Lisbon.|",
        ),
        // The id rubbed out, whole or in part, alone or with the words before it.
        (two, "- b two · told", "- b two · told|"),
        (two, "- b two", "- b two|"),
        (two, "- b two · told ^fbbb", "|- b two · told ^fbbb"),
        (
            two,
            "- b two · told (^fbbbbbbbbb).",
            "- b two · told (^fbbbbbbbbb).|",
        ),
        ("- a - b ^fccccccccc", "- a - b", "- a - b|"),
        // One line of the text moved above its heading.
        (
            "\n## From Gone\n\nMet in Lisbon.\n",
            "Met in Lisbon.\n\n## From Gone\n\n",
            "Met in Lisbon.;## From Gone;Likes tea.|",
        ),
        // A fact in the other page's own text, with its id and other words.
        (
            "- c three ^fddddddddd",
            "- c four ^fddddddddd",
            "## From Gone;Met in Lisbon.;Likes tea.;## Extra|- c four ^fddddddddd",
        ),
        // A fact learned since was not there either.
        (
            two,
            "- b two · told ^fbbbbbbbbb\n- new ^fnew000001",
            "|- new ^fnew000001",
        ),
        // A smaller heading moves nothing.
        (two, "### Mine\n- b two · told ^fbbbbbbbbb", "|### Mine"),
    ]
    .into_iter()
    .enumerate()
    {
        let root = folder(&format!("stayed-{n}"));
        // The kept page has one of those lines as its own, and one with a merged id: no news.
        let keep = page("alex", "person", OLD) + "\n## Notes\nLikes tea.\nsee ^fbbbbbbbbb\n";
        std::fs::write(root.join(ALEX), &keep).unwrap();
        let extra = "\n## Extra\n- c three ^fddddddddd\n";
        let gone = &format!("{gone}{}", if was.contains("three") { extra } else { "" });
        std::fs::write(root.join("people/Gone.md"), gone).unwrap();
        let mut store = KnowledgeStore::new(&root, "this-mac");
        let on = |id, path, text| Page { id, path, text };
        let gone = on("g", "people/Gone.md", gone);
        let merged = merge(on("alex", ALEX, &keep), gone, "c1", "").unwrap();
        assert_eq!(store.commit(&merged).unwrap().stayed, Some(vec![]));
        let one = store.read(ALEX).unwrap();
        assert!(one.contains(was), "{one}");
        std::fs::write(root.join(ALEX), one.replacen(was, now, 1)).unwrap();

        let done = store.commit(&undo(&merged, "c2", "")).unwrap();
        let kept = done.stayed.unwrap();
        let said = |brought| {
            let lines = kept.iter().filter(|s| s.brought == brought);
            lines.map(|s| s.line.as_str()).collect::<Vec<_>>().join(";")
        };
        assert_eq!(format!("{}|{}", said(true), said(false)), stayed, "{now}");
        assert!(kept.iter().all(|s| s.path == ALEX) && done.left.is_empty());
        assert_eq!(store.stayed(&undo(&merged, "c2", "")).unwrap(), kept);
        if now == was {
            assert_eq!(store.read(ALEX).unwrap(), keep);
        }
    }
}

/// AC-7: the same of any change undone: the line of a told fact the user moved to their own part.
#[test]
fn an_undone_fact_under_notes_is_said() {
    let root = folder("stayed-told");
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let told = "- buys in March ^f0q7r4c9ze";
    let one = Change {
        id: "c1".into(),
        edits: vec![edit("acme", ACME, "f0q7r4c9ze", None, now(told))],
        ..Change::default()
    };
    store.commit(&one).unwrap();
    // What a change puts there, and finds there already, has not stayed.
    let again = Change {
        id: "c9".into(),
        ..one.clone()
    };
    assert_eq!(store.commit(&again).unwrap().stayed, Some(vec![]));
    let text = store.read(ACME).unwrap();
    std::fs::write(
        root.join(ACME),
        text.replace(told, &format!("\n## Notes\n{told}")),
    )
    .unwrap();
    let done = store.commit(&undo(&one, "c2", "")).unwrap();
    let kept = done.stayed.unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].line, told);
    // A page that cannot be read now is not one with nothing on it.
    std::fs::write(root.join(ACME), "---\nno header\n").unwrap();
    assert!(store.stayed(&undo(&one, "c2", "")).is_err());
}

const RUNS: &str = "- runs the [[Acme pilot]] at [[Acme]] · told ^f8d1x0m4rt";
const PILOT: &str = "contexts/Acme pilot.md";

/// A folder of slice 1: a fact with two links, on its home page only.
fn linked(name: &str) -> PathBuf {
    let root = folder(name);
    std::fs::write(root.join(ALEX), page("alex", "person", RUNS)).unwrap();
    let pilot = "---\r\nid: pilot\r\ntype: context\r\n---\r\n*mine*";
    std::fs::write(root.join(PILOT), pilot).unwrap();
    root
}

/// AC-5, R-17: the lines come as one change, once; its Undo gives every page back to the byte, and
/// they do not come again.
#[test]
fn old_folder_gains_copies() {
    let root = linked("gains");
    let was = texts(&root);
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let done = store.add_copies("").unwrap().unwrap();
    assert_eq!(done.written, [PILOT, ACME].map(str::to_owned));
    assert!(done.left.is_empty());
    let now = texts(&root);
    assert_eq!(now[ALEX], was[ALEX]);
    assert_eq!(
        now[ACME],
        format!("{}\n### From other pages\n{RUNS}\n", was[ACME])
    );
    assert_eq!(
        now[PILOT],
        format!(
            "{}\r\n\r\n## Now\r\n### From other pages\r\n{RUNS}\r\n",
            was[PILOT]
        )
    );
    assert_eq!(store.add_copies("").unwrap(), None);

    let first = store.change(FIRST).unwrap().unwrap();
    store.commit(&undo(&first, "c2", "")).unwrap();
    assert_eq!(texts(&root), was);
    assert_eq!(store.add_copies("").unwrap(), None);
    assert_eq!(texts(&root), was);
}

/// R-3, R-4: a page that cannot take its line is left as it is and said, and the fact is saved at
/// home and on the others all the same. Its home page is still all or nothing.
#[test]
fn a_page_that_cannot_take_its_line() {
    let broken = "---\nid: acme\ntype: [\n---\n## Now\n- mine\n";
    let locked = page("acme", "organisation", "- mine") + "```\nnot closed\n";
    for (n, text) in [Some(broken), Some(&locked), None].into_iter().enumerate() {
        let root = linked(&format!("cannot{n}"));
        let mut store = KnowledgeStore::new(&root, "this-mac");
        let names = store.names().unwrap();
        let alex = store.read(ALEX).unwrap();
        let fact = Fact::read(RUNS).unwrap();
        let home = Page {
            id: "alex",
            path: ALEX,
            text: &alex,
        };
        std::fs::write(root.join(ALEX), page("alex", "person", "- mine")).unwrap();
        match text {
            Some(text) => std::fs::write(root.join(ACME), text).unwrap(),
            None => std::fs::remove_file(root.join(ACME)).unwrap(),
        }
        let mut change = Change {
            id: "c1".into(),
            edits: vec![edit("alex", ALEX, &fact.id, None, now(RUNS))],
            ..Change::default()
        };
        assert!(spread(&mut change, &[home], &names).is_empty());
        assert_eq!(change.edits.len(), 3);
        let done = store.commit(&change).unwrap();
        // Text after the last block of code is no reason: the line goes above it, inside Now.
        let took = n == 1 && done.left.is_empty();
        assert!(took || done.left == [ACME], "{n} {done:?}");
        assert!(
            done.written.contains(&ALEX.to_owned()) && done.written.contains(&PILOT.to_owned())
        );
        if let (Some(text), false) = (text, took) {
            assert_eq!(std::fs::read_to_string(root.join(ACME)).unwrap(), text);
        }
        let back = undo(&store.change("c1").unwrap().unwrap(), "c2", "");
        assert!(store.commit(&back).unwrap().left.is_empty());
        assert!(!store.read(ALEX).unwrap().contains("f8d1x0m4rt"));

        std::fs::write(root.join(ALEX), broken).unwrap();
        let before = texts_as_bytes(&root);
        assert!(
            store
                .commit(&Change {
                    id: "c3".into(),
                    ..change
                })
                .is_err()
        );
        assert_eq!(texts_as_bytes(&root), before);
    }
}

fn texts_as_bytes(root: &Path) -> Vec<Option<Vec<u8>>> {
    let read = |p: &str| std::fs::read(root.join(p)).ok();
    [ALEX, ACME, PILOT].map(read).into()
}

/// AC-4, R-4: the first opening stopped at any write is whole once the folder is opened again.
#[test]
fn copies_stopped_after_every_write() {
    let root = linked("stopped-whole");
    KnowledgeStore::new(&root, "this-mac")
        .add_copies("")
        .unwrap();
    let whole = texts(&root);
    let mut stopped = 0;
    for left in 0..20 {
        for part in [None, Some(5), Some(10)] {
            let root = linked("stopped");
            let was = texts(&root);
            let disk = Stops { left, part };
            let mut store = KnowledgeStore::with_disk(&root, "this-mac", disk);
            stopped += usize::from(store.add_copies("").is_err());
            let mut store = KnowledgeStore::new(&root, "this-mac");
            store.recover().unwrap();
            let now = texts(&root);
            assert!(now == was || now == whole, "{left} {part:?} {now:#?}");
            store.add_copies("").unwrap();
            assert_eq!(texts(&root), whole, "{left} {part:?}");
        }
    }
    assert!(stopped > 5, "{stopped}");
}

/// AC-5, AC-7: the Undo of the first lines gives back a page that had only History, or no part at all.
#[test]
fn an_undo_leaves_their_history() {
    let head = "---\nid: acme\ntype: organisation\n---\n";
    for (n, body) in [
        "## History\n- old ^h1aaaaaaaa\n",
        "# Acme\n\n## History\n- old ^h1aaaaaaaa\n",
        "\n\n## History\n",
        "text\n## History\n\n- old ^h1aaaaaaaa",
        "",
        "## Now\n## History\n",
        "## Now\n\n\n## History\n- old ^h1aaaaaaaa\n",
    ]
    .into_iter()
    .enumerate()
    {
        for end in ["\n", "\r\n"] {
            let root = linked(&format!("history{n}"));
            std::fs::write(root.join(ACME), format!("{head}{body}").replace('\n', end)).unwrap();
            let was = texts(&root);
            let mut store = KnowledgeStore::new(&root, "this-mac");
            assert!(store.add_copies("").unwrap().unwrap().left.is_empty());
            assert_ne!(texts(&root), was);
            store.undo(FIRST, "c2", "").unwrap().unwrap();
            assert_eq!(texts(&root), was, "{body:?} {end:?}");
        }
    }
}

/// AC-7, R-14: Undo takes a fact back from the pages that got its line since, too.
#[test]
fn an_undo_reaches_lines_added_since() {
    let root = linked("since");
    std::fs::write(root.join(ALEX), page("alex", "person", "- mine")).unwrap();
    let was = texts(&root);
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let told = Change {
        id: "c1".into(),
        edits: vec![edit("alex", ALEX, "f8d1x0m4rt", None, now(RUNS))],
        ..Change::default()
    };
    store.commit(&told).unwrap();
    store.add_copies("").unwrap();
    assert!(texts(&root)[ACME].contains(RUNS));
    let done = store.undo("c1", "c2", "").unwrap().unwrap();
    assert_eq!(done.written.len(), 3);
    assert!(texts(&root).values().all(|t| !t.contains("f8d1x0m4rt")));
    assert_eq!(texts(&root)[ALEX], was[ALEX]);
    assert_eq!(store.undo("c9", "c3", "").unwrap(), None);
}

/// R-16: a line from another page with the user's notes under it stays, and is told, rather than
/// leave them under another fact.
#[test]
fn notes_under_a_line_keep_it() {
    for (n, note) in ["  my note\n", "my note\n", "\n\n    my note\n"]
        .iter()
        .enumerate()
    {
        notes_keep(&format!("notes{n}"), note);
    }
}

#[track_caller]
fn notes_keep(name: &str, note: &str) {
    let root = linked(name);
    let mut store = KnowledgeStore::new(&root, "this-mac");
    store.add_copies("").unwrap();
    let noted = store.read(ACME).unwrap() + note;
    std::fs::write(root.join(ACME), &noted).unwrap();
    let text = store.read(ALEX).unwrap();
    let home = Page {
        id: "alex",
        path: ALEX,
        text: &text,
    };
    let pilot = store.read(PILOT).unwrap();
    let pages = [
        home,
        Page {
            id: "acme",
            path: ACME,
            text: &noted,
        },
        Page {
            id: "pilot",
            path: PILOT,
            text: &pilot,
        },
    ];
    let mut gone = strike(&Fact::read(RUNS).unwrap(), home, "2026-12-24", "c1", "");
    spread(&mut gone, &pages, &store.names().unwrap());
    let done = store.commit(&gone).unwrap();
    assert_eq!(done.left, [ACME]);
    assert_eq!(store.read(ACME).unwrap(), noted);
    assert!(!store.read(PILOT).unwrap().contains("f8d1x0m4rt"));
}

/// R-3: with a page's file duplicated by hand, the line goes to the one the link names.
#[test]
fn the_line_goes_to_the_file_named() {
    let root = linked("twice");
    std::fs::copy(
        root.join(ACME),
        root.join("organisations/A copy of Acme.md"),
    )
    .unwrap();
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let done = store.add_copies("").unwrap().unwrap();
    assert_eq!(done.written, [PILOT, ACME]);
}

/// R-10: a folder read with one page unreadable keeps its name.
#[test]
fn the_store_keeps_the_name_of_an_unreadable_page() {
    let root = linked("unreadable");
    let other = "---\nid: other\ntype: organisation\naliases: [Acme]\n---\n## Now\n";
    std::fs::write(root.join("organisations/Other.md"), other).unwrap();
    std::fs::write(root.join(ACME), "---\nid: [\n---\n").unwrap();
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let mut told = Change {
        edits: vec![edit("alex", ALEX, "f8d1x0m4rt", None, now(RUNS))],
        ..Change::default()
    };
    spread(&mut told, &[], &store.names().unwrap());
    let on: Vec<_> = told.edits.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(on, [ALEX, PILOT]);
    assert_eq!(store.add_copies("").unwrap().unwrap().written, [PILOT]);
    assert_eq!(store.read("organisations/Other.md").unwrap(), other);
}

/// R-16: a line that is on a page where no fact is read is not put there a second time.
#[test]
fn a_hidden_line_is_not_doubled() {
    let root = linked("hidden");
    let theirs = page("acme", "organisation", &RUNS.replacen("- ", "* ", 1));
    std::fs::write(root.join(ACME), &theirs).unwrap();
    let copy = Placed {
        section: Section::Others,
        line: RUNS.into(),
    };
    let change = Change {
        id: "c1".into(),
        edits: vec![edit("acme", ACME, "f8d1x0m4rt", None, Some(copy))],
        ..Change::default()
    };
    let mut store = KnowledgeStore::new(&root, "this-mac");
    assert_eq!(store.commit(&change).unwrap().left, [ACME]);
    assert_eq!(store.read(ACME).unwrap(), theirs);
}

/// R-14, R-17: an Undo names every page where the fact still stands: hidden, edited since, or behind a
/// header that cannot be read.
#[test]
fn an_undo_names_the_pages_it_leaves() {
    for (n, (from, to)) in [
        ("## Now", "```\n## Now"),
        ("id: acme", "id: ["),
        ("- runs", "- leads"),
    ]
    .iter()
    .enumerate()
    {
        let root = linked(&format!("leaves{n}"));
        std::fs::write(root.join(ALEX), page("alex", "person", "- mine")).unwrap();
        let mut store = KnowledgeStore::new(&root, "this-mac");
        let told = Change {
            id: "c1".into(),
            edits: vec![edit("alex", ALEX, "f8d1x0m4rt", None, now(RUNS))],
            ..Change::default()
        };
        store.commit(&told).unwrap();
        store.add_copies("").unwrap();
        let theirs = store.read(ACME).unwrap().replacen(from, to, 1);
        std::fs::write(root.join(ACME), &theirs).unwrap();
        let done = store.undo("c1", "c2", "").unwrap().unwrap();
        assert_eq!(done.left, [ACME], "{to}");
        assert_eq!(done.written, [ALEX, PILOT], "{to}");
        assert_eq!(store.read(ACME).unwrap(), theirs);
    }
}

/// R-16: words typed after the id are that line's: it is put right like any other.
#[test]
fn text_after_the_id_is_put_right() {
    let root = linked("after");
    let mut store = KnowledgeStore::new(&root, "this-mac");
    store.add_copies("").unwrap();
    let was = store.read(ACME).unwrap();
    let typed = format!("{RUNS} since May");
    std::fs::write(root.join(ACME), was.replace(RUNS, &typed)).unwrap();
    let place = |line: &str| {
        Some(Placed {
            section: Section::Others,
            line: line.into(),
        })
    };
    let right = RUNS.replace(" ^", " since May ^");
    let change = Change {
        id: "c1".into(),
        edits: vec![edit(
            "acme",
            ACME,
            "f8d1x0m4rt",
            place(&typed),
            place(&right),
        )],
        ..Change::default()
    };
    assert!(store.commit(&change).unwrap().left.is_empty());
    assert_eq!(store.read(ACME).unwrap(), was.replace(RUNS, &right));
}

/// R-14: a page that cannot be read may have the fact too, so an Undo names it.
#[test]
fn an_undo_names_an_unreadable_page() {
    let root = linked("odd");
    std::fs::write(root.join("people/Odd.md"), [0xff, 0xfe, 0x00]).unwrap();
    let mut store = KnowledgeStore::new(&root, "this-mac");
    let told = Change {
        id: "c1".into(),
        edits: vec![edit(
            "alex",
            ALEX,
            "fnew000001",
            None,
            now("- told ^fnew000001"),
        )],
        ..Change::default()
    };
    store.commit(&told).unwrap();
    let done = store.undo("c1", "c2", "").unwrap().unwrap();
    assert_eq!(
        (done.written, done.left),
        (vec![ALEX.to_owned()], vec!["people/Odd.md".to_owned()])
    );
}
