//! Forget in the knowledge's own files (spec 12, AC-8 and `forget.md`): it erases what was shown and
//! nothing else, and leaves no byte of the words. All invented.

mod kb_home;

use std::collections::BTreeMap;
use std::path::Path;

use hyperme_core::knowledge::change::Struck;
use hyperme_core::knowledge::fact::{Page, fingerprint, undo};
use hyperme_core::knowledge::merge::merge;
use hyperme_platform::forgetting::{Plan, forget, look};
use hyperme_platform::knowledge_store::{Disk, KnowledgeStore, OnDisk};
use hyperme_platform::learned;
use hyperme_platform::remembering::{Moment, Why};
use kb_home::{AT, Home, MIXED, Stops, TEXT, home};

const ANA: &str = "people/Ana Ruiz.md";
const ACME: &str = "organisations/Acme.md";
/// What the first fact of [`MIXED`] says, and its line.
const SIGNS: &str = "signs the Acme offer";
const LINE: &str = "- signs the [[Acme]] offer (2026-03-03) ^m100000000";

fn at(at: &str) -> Moment<'_> {
    Moment {
        at,
        today: "2026-03-05",
    }
}

const NOW: &str = "2026-03-05T10:00:00.5Z";

/// The folder after a read: two facts on their pages and two that wait. The first is also on Acme's.
fn after_a_read() -> Home {
    let home = home();
    let (asked, facts) = home.read(TEXT, &MIXED);
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    assert!(home.page(ANA).contains(LINE) && home.page(ACME).contains(LINE));
    home
}

fn plan(home: &Home, fact: &str) -> Plan {
    look(&mut home.folder(), &mut home.store(), fact, at(NOW)).unwrap()
}

fn forgets(home: &Home, plan: &Plan) -> Result<Vec<String>, Why> {
    forget(&mut home.folder(), &mut home.store(), plan, at(NOW))
}

/// Every file there is, the log and the database included.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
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
fn no_byte_of(home: &Home, words: &str) {
    for (path, bytes) in files(&home.0) {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains(words), "{words} is in {path}");
    }
}

fn stays(plan: &Plan) -> Vec<(&str, &str)> {
    let all = plan.stays.iter();
    all.map(|stay| (&*stay.place, &*stay.words)).collect()
}

/// What the user does to a page by hand.
type Edits = fn(String) -> String;

fn write(home: &Home, path: &str, change: impl FnOnce(String) -> String) {
    let text = change(home.page(path));
    std::fs::write(home.0.join("kb").join(path), text).unwrap();
}

/// Makes one page of two, as the user's yes does.
fn joins(home: &Home, keep: &str, gone: &str, id: &str) {
    let texts = [keep, gone].map(|path| home.page(path));
    let ids =
        [&texts[0], &texts[1]].map(|text| hyperme_core::knowledge::page::header(text).unwrap().id);
    let page = |n: usize, path| Page {
        id: &ids[n],
        path,
        text: &texts[n],
    };
    let change = merge(page(0, keep), page(1, gone), id, AT).unwrap();
    home.folder().commit(&change).unwrap();
}

/// AC-8a and AC-8b: after it came in, was taken back, came in again, was edited by hand, called wrong
/// and moved by a merge, no byte of it is left, and all the rest is as it was.
#[test]
fn no_words_left() {
    let home = after_a_read();
    let row = learned::list(&home.folder()).unwrap().remove(1);
    assert_eq!(row.words, SIGNS);
    learned::undo(&mut home.folder(), &row, at("2026-03-04T10:00:00.5Z")).unwrap();
    // The same words again, of another mail.
    let (asked, facts) = home.read(&TEXT.replace("m1", "m2"), &MIXED[..1]);
    home.store().keep(&asked, &facts, "c2", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let fact = "m200000000";
    write(&home, ANA, |page| {
        page.replace("offer (2026-03-03) ^m2", "offer today (2026-03-03) ^m2")
            + "\n## Notes\nmet in Lisbon\n"
    });
    let row = learned::list(&home.folder()).unwrap().remove(0);
    assert_eq!(row.words, "signs the Acme offer today");
    learned::wrong(&mut home.folder(), &row, at("2026-03-04T10:00:01.5Z")).unwrap();
    let twin = "---\nid: anita\ntype: person\n---\n# Anita Ruiz\n\n## Now\n\n- plays chess (2026-01-01) ^old00anita\n";
    std::fs::write(home.0.join("kb/people/Anita Ruiz.md"), twin).unwrap();
    joins(&home, "people/Anita Ruiz.md", ANA, "join");

    let before = files(&home.0);
    let shown = plan(&home, fact);
    assert_eq!(
        (&*shown.words, &*shown.page),
        ("signs the Acme offer today", "Anita Ruiz")
    );
    assert_eq!(shown.before, 1);
    assert_eq!(stays(&shown), Vec::new());
    assert_eq!(forgets(&home, &shown).unwrap(), Vec::<String>::new());

    for words in ["signs", "offer today"] {
        no_byte_of(&home, words);
    }
    let kept = home.page("people/Anita Ruiz.md");
    for line in [
        "- plays chess (2026-01-01) ^old00anita",
        "met in Lisbon",
        "- is there (2026-01-01) ^old0000ana",
    ] {
        assert!(kept.contains(line), "{kept}");
    }
    // The other pages and the log's other lines, byte for byte.
    let after = files(&home.0);
    for (path, was) in before {
        if path.ends_with(".sqlite3") {
            continue;
        }
        let (was, now) = (String::from_utf8(was).unwrap(), &after[&path]);
        let now = String::from_utf8(now.clone()).unwrap();
        for line in was
            .lines()
            .filter(|l| !l.contains("signs") && !l.contains("m200000000"))
        {
            assert!(now.lines().any(|l| l == line), "{path}: {line}");
        }
    }
    let rows = learned::list(&home.folder()).unwrap();
    assert!(rows.iter().all(|row| row.fact != fact));
}

/// AC-8c: whatever differs from what was shown, nothing at all is erased.
#[test]
fn only_what_was_shown() {
    let changes: [(&str, Edits); 3] = [
        (ANA, |page| {
            page.replace("(2026-03-03) ^m1", "(2026-03-04) ^m1")
        }),
        (ACME, |page| {
            page + "\nAna signs the Acme offer on Monday.\n"
        }),
        (ACME, |page| {
            page.replace(
                "offer (2026-03-03) ^m1",
                "offer 📅 2027-01-15 (2026-03-03) ^m1",
            )
        }),
    ];
    for (path, change) in changes {
        let home = after_a_read();
        let shown = plan(&home, "m100000000");
        write(&home, path, change);
        let before = files(&home.0);
        let why = forgets(&home, &shown).unwrap_err().to_string();
        assert!(why.starts_with("Something changed"), "{why}");
        assert_eq!(files(&home.0), before);
        // And shown again, it can be.
        let shown = plan(&home, "m100000000");
        assert_eq!(forgets(&home, &shown).unwrap(), Vec::<String>::new());
        assert!(!home.page(ANA).contains("signs"));
    }
}

/// AC-8d: stopped before and after each write, the next start has it all forgotten, or all of it
/// still there for the same card.
#[test]
fn stopped_after_every_write() {
    let whole = {
        let home = after_a_read();
        forgets(&home, &plan(&home, "m100000000")).unwrap();
        home.texts()
    };
    let (mut undone, mut finished) = (0, 0);
    for after in [false, true] {
        for left in 0.. {
            let home = after_a_read();
            let before = home.texts();
            let shown = plan(&home, "m100000000");
            let mut stops =
                KnowledgeStore::with_disk(home.0.join("kb"), "this-mac", Stops { left, after });
            let ended = forget(&mut stops, &mut home.store(), &shown, at(NOW));
            if ended.is_ok() {
                assert!(left >= 5, "each of its writes was stopped at: {left}");
                break;
            }
            // The recovery is stopped too, at each of its own writes.
            for left in 0..4 {
                let stops = Stops { left, after };
                let _ = KnowledgeStore::with_disk(home.0.join("kb"), "this-mac", stops).recover();
            }
            home.folder().recover().unwrap();
            if home.texts() == before {
                undone += 1;
                let again = plan(&home, "m100000000");
                forgets(&home, &again).unwrap();
            } else {
                finished += 1;
            }
            assert_eq!(home.texts(), whole, "stop {left}, {after}");
            no_byte_of(&home, "signs");
        }
    }
    assert!(
        undone > 0 && finished > 0,
        "{undone} undone, {finished} finished"
    );
}

/// AC-8d: a line edited, or copied to another page, during a stop is not erased; neither is the one
/// at home nor the log then, so that the fact can be forgotten again.
#[test]
fn an_edit_during_a_stop_stays() {
    type Edit = fn(&Home);
    let edits: [Edit; 2] = [
        |home| {
            write(home, ACME, |page| {
                page.replace("(2026-03-03) ^m1", "(2026-03-04) ^m1")
            })
        },
        |home| {
            let copied = format!("---\nid: lee\ntype: person\n---\n# Lee\n\n```\n{LINE}\n```\n");
            std::fs::write(home.0.join("kb/people/Lee.md"), copied).unwrap();
        },
    ];
    for (n, edit) in edits.into_iter().enumerate() {
        let home = after_a_read();
        let shown = plan(&home, "m100000000");
        // Its line is in the log, and no page was touched yet.
        let stops = Stops {
            left: 1,
            after: false,
        };
        let mut stopped = KnowledgeStore::with_disk(home.0.join("kb"), "this-mac", stops);
        forget(&mut stopped, &mut home.store(), &shown, at(NOW)).unwrap_err();
        edit(&home);
        let done = home.folder().recover().unwrap().unwrap();
        assert_eq!(done.left, [[ACME, "people/Lee.md"][n]]);
        assert_eq!(done.written, [&[][..], &[ACME]][n]);
        assert!(home.page(ANA).contains(LINE), "the line at home stays");
        let rows = learned::list(&home.folder()).unwrap();
        assert!(
            rows.iter()
                .any(|row| row.fact == "m100000000" && row.said == TEXT)
        );
        if n == 1 {
            let why = look(&mut home.folder(), &mut home.store(), "m100000000", at(NOW));
            assert!(why.unwrap_err().to_string().contains("Lee has it where"));
            std::fs::remove_file(home.0.join("kb/people/Lee.md")).unwrap();
        }
        assert_eq!(
            forgets(&home, &plan(&home, "m100000000")).unwrap(),
            Vec::<String>::new()
        );
        no_byte_of(&home, "signs");
    }
}

/// AC-8g: a page that cannot be written keeps the fact, at home and in the log too, and is named.
#[test]
fn a_locked_page_keeps_it() {
    struct Locked(&'static str);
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
            if path.ends_with(self.0) {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            OnDisk.replace(path, bytes, still)
        }
        fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
            OnDisk.remove(path, still)
        }
    }
    for (path, name) in [(ACME, "Acme"), (ANA, "Ana Ruiz")] {
        let home = after_a_read();
        let mut locked = KnowledgeStore::with_disk(home.0.join("kb"), "this-mac", Locked(path));
        let shown = plan(&home, "m100000000");
        let left = forget(&mut locked, &mut home.store(), &shown, at(NOW)).unwrap();
        assert_eq!(left, [name]);
        assert!(home.page(ANA).contains(LINE));
        let rows = learned::list(&home.folder()).unwrap();
        assert!(rows.iter().any(|row| row.words == SIGNS));
        assert_eq!(
            forgets(&home, &plan(&home, "m100000000")).unwrap(),
            Vec::<String>::new()
        );
        no_byte_of(&home, "signs");
    }
}

/// AC-8g: so does a page that can be read when it is shown and not any more when it is erased.
#[cfg(unix)]
#[test]
fn a_page_locked_meanwhile_keeps_it() {
    use std::os::unix::fs::PermissionsExt as _;
    struct Locks<F>(F);
    impl<F: Fn()> Disk for Locks<F> {
        fn append(&mut self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
            self.0();
            OnDisk.append(path, bytes)
        }
        fn replace(
            &mut self,
            path: &Path,
            bytes: &[u8],
            still: &dyn Fn() -> bool,
        ) -> std::io::Result<bool> {
            OnDisk.replace(path, bytes, still)
        }
        fn remove(&mut self, path: &Path, still: &dyn Fn() -> bool) -> std::io::Result<bool> {
            OnDisk.remove(path, still)
        }
    }
    let lock = |file: &Path, mode| {
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let home = after_a_read();
    let shown = plan(&home, "m100000000");
    let acme = home.0.join("kb").join(ACME);
    let locks = Locks(|| lock(&acme, 0o000));
    let mut locked = KnowledgeStore::with_disk(home.0.join("kb"), "this-mac", locks);
    let left = forget(&mut locked, &mut home.store(), &shown, at(NOW));
    lock(&acme, 0o600);
    assert_eq!(left.unwrap(), ["Acme"]);
    assert!(home.page(ANA).contains(LINE) && home.page(ACME).contains(LINE));
    forgets(&home, &plan(&home, "m100000000")).unwrap();
    no_byte_of(&home, "signs");
}

/// AC-8g: what cannot be erased without harm is said before anything is touched.
#[test]
fn stops_at_what_it_cannot_take() {
    let changes: [(Edits, &str); 3] = [
        (
            |page| page.replace(LINE, &format!("{LINE}\n  he said so at lunch")),
            "notes of yours",
        ),
        (
            |page| page.replace(LINE, &format!("```\n{LINE}\n```")),
            "does not read facts",
        ),
        (
            |page| page.replacen("---\n", "---\n[\n", 1),
            "header is broken",
        ),
    ];
    for (change, says) in changes {
        let home = after_a_read();
        write(&home, ACME, change);
        let before = files(&home.0);
        let why = look(&mut home.folder(), &mut home.store(), "m100000000", at(NOW));
        let why = why.unwrap_err().to_string();
        assert!(
            why.starts_with("Not forgotten: Acme") && why.contains(says),
            "{why}"
        );
        assert_eq!(files(&home.0), before);
    }
}

/// AC-8a and AC-8f: another fact of the same passage stays, in Learned too, without the source's
/// words; one that waits does not bring them back; and undoing the whole read takes back the rest.
#[test]
fn others_lose_only_the_passage() {
    let home = after_a_read();
    let shown = plan(&home, "m100000000");
    assert_eq!(shown.sources, ["has an offer", "is x", "pays it"]);
    forgets(&home, &shown).unwrap();
    no_byte_of(&home, "signs");
    let rows = learned::list(&home.folder()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (&*rows[0].words, &*rows[0].said),
        ("has an offer", "(forgotten)")
    );

    let mut waits = home.store().waiting().unwrap();
    waits.retain(|(_, fact)| fact.told.fact.words == "is x");
    waits[0].1.waits.clear();
    home.store().accept(&waits, "c2").unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let rows = learned::list(&home.folder()).unwrap();
    assert_eq!((&*rows[0].words, &*rows[0].said), ("is x", "(forgotten)"));
    no_byte_of(&home, "signs");

    let read = &rows[0].source.as_ref().unwrap().read;
    let undone = home
        .store()
        .undo_read(&mut home.folder(), read, AT)
        .unwrap();
    assert_eq!((undone.stay, undone.left), (Vec::new(), Vec::new()));
    let left = home.page(ANA) + &home.page(ACME);
    assert!(
        !left.contains("has an offer") && !left.contains("is x"),
        "{left}"
    );
    assert_eq!(left.matches("is there").count(), 2);
}

/// AC-8: one that waits with the same words of the same one goes too, and the same words of another
/// stay and are shown.
#[test]
fn the_same_that_waits() {
    let home = home();
    // All three were read before the first was saved.
    let of_ana = [("Ana Ruiz", SIGNS, true)];
    let reads = [
        (home.read(TEXT, &MIXED[..1]), "c1"),
        (home.read("m2 Ana Ruiz is there", &of_ana), "c2"),
        (
            home.read("m3 Acme is there", &[("Acme", SIGNS, true)]),
            "c3",
        ),
    ];
    for ((asked, facts), change) in &reads {
        home.store().keep(asked, facts, change, AT).unwrap();
    }
    home.store().finish(&mut home.folder(), AT).unwrap();
    let shown = plan(&home, "m100000000");
    assert_eq!(shown.waiting, 1);
    assert_eq!(stays(&shown), [("Waiting for your yes", SIGNS)]);
    forgets(&home, &shown).unwrap();
    let waits = home.store().waiting().unwrap();
    assert!(waits.iter().all(|(id, _)| id != "m200000000"));
    assert!(waits.iter().any(|(id, _)| id == "m300000000"));
}

/// AC-8: the card names all that still has the words: the user's own text, another fact, a text only
/// the log has, and a page that is not there now.
#[test]
fn lists_what_is_kept() {
    let home = after_a_read();
    write(&home, ACME, |page| {
        page + "- signs the Acme offer too (2026-03-03) ^other00001\n\n## Notes\nHe SIGNS the\nÁcme offer, he says.\n"
    });
    let gone = "---\nid: lee\ntype: person\n---\n# Lee Wong\n\nLee never signs the Acme offer.\n";
    std::fs::write(home.0.join("kb/people/Lee Wong.md"), gone).unwrap();
    let other = "---\nid: wong\ntype: person\n---\n# Mr Wong\n";
    std::fs::write(home.0.join("kb/people/Mr Wong.md"), other).unwrap();
    joins(&home, "people/Mr Wong.md", "people/Lee Wong.md", "join");
    write(&home, "people/Mr Wong.md", |page| {
        page.replace("Lee never signs the Acme offer.", "He never does.")
    });

    let shown = plan(&home, "m100000000");
    let kept = stays(&shown);
    assert!(
        kept.contains(&("Acme", "signs the Acme offer too")),
        "{kept:?}"
    );
    assert!(
        kept.contains(&("HyperMe's own log", "Lee never signs the Acme offer.")),
        "{kept:?}"
    );
    // Over the end of a line, as it was looked for.
    assert!(kept.contains(&("Acme", "signs the acme offer")), "{kept:?}");
    assert!(shown.missing.is_empty());
    forgets(&home, &shown).unwrap();
    assert!(home.page(ACME).contains("^other00001") && home.page(ACME).contains("He SIGNS the\n"));

    let home = after_a_read();
    std::fs::remove_file(home.0.join("kb").join(ACME)).unwrap();
    let shown = plan(&home, "m100000000");
    assert_eq!(shown.missing, ["Acme"]);
    // The words of a fact on it, as the log has them.
    assert_eq!(shown.sources, ["has an offer", "is x", "pays it"]);
}

/// AC-8: one that waits and cannot be read may have the words, so the card says it is there.
#[test]
fn one_that_waits_and_cannot_be_read() {
    let home = after_a_read();
    assert_eq!(stays(&plan(&home, "m100000000")), Vec::new());
    let db = rusqlite::Connection::open(home.0.join("knowledge.sqlite3")).unwrap();
    let broken = db.execute("UPDATE fact SET body = '{' WHERE id = 'm100000003'", []);
    assert_eq!(broken.unwrap(), 1);
    assert_eq!(
        stays(&plan(&home, "m100000000")),
        [("Waiting for your yes", "One that cannot be read")]
    );
}

/// AC-8b: of what was taken back before, the same words of another one and other words of the same one
/// are other facts: they are not counted, and the log keeps them.
#[test]
fn others_taken_back_before_stay() {
    let home = home();
    for (text, about, words, change) in [
        ("m1 Acme is there", "Acme", "is calm", "c1"),
        ("m2 Ana Ruiz is there", "Ana Ruiz", "likes email", "c2"),
    ] {
        learns(&home, text, &[(about, words, false)], change);
        let row = learned::list(&home.folder()).unwrap().remove(0);
        learned::undo(&mut home.folder(), &row, at("2026-03-04T10:00:00.5Z")).unwrap();
    }
    let calm = [("Ana Ruiz", "is calm", false)];
    learns(&home, "m3 Ana Ruiz is there", &calm, "c3");
    let of = |id: &str| -> Vec<String> {
        let lines = log(&home).into_iter();
        lines.filter(|line| line.contains(id)).collect()
    };
    let before = [of("m100000000"), of("m200000000")];
    assert!(before.iter().all(|lines| !lines.is_empty()));
    let shown = plan(&home, "m300000000");
    assert_eq!(shown.before, 0);
    forgets(&home, &shown).unwrap();
    assert_eq!([of("m100000000"), of("m200000000")], before);
}

/// AC-8a: the same words taken back before go too, also while the page of some other fact is away.
#[test]
fn taken_back_before_while_another_page_is_away() {
    let home = home();
    let calm = [("Ana Ruiz", "is calm", false)];
    learns(&home, "m1 Ana Ruiz is there", &calm, "c1");
    let row = learned::list(&home.folder()).unwrap().remove(0);
    learned::undo(&mut home.folder(), &row, at("2026-03-04T10:00:00.5Z")).unwrap();
    learns(&home, "m2 Ana Ruiz is there", &calm, "c2");
    learns(
        &home,
        "m3 Acme is there",
        &[("Acme", "gets paid", false)],
        "c3",
    );
    std::fs::remove_file(home.0.join("kb").join(ACME)).unwrap();
    let shown = plan(&home, "m200000000");
    assert_eq!((shown.before, shown.missing.len()), (1, 0));
    forgets(&home, &shown).unwrap();
    no_byte_of(&home, "is calm");
}

/// AC-8h: "agreed" is in many places, and is not looked for: only the same passage loses it.
#[test]
fn short_words_erase_nothing_else() {
    let home = home();
    for (text, about, words, change) in [
        ("m1 agreed", "Ana Ruiz", "accepts", "c1"),
        (
            "m2 Acme says that m1 agreed to it",
            "Acme",
            "has a price",
            "c2",
        ),
    ] {
        let (asked, facts) = home.read(text, &[(about, words, false)]);
        home.store().keep(&asked, &facts, change, AT).unwrap();
        home.store().finish(&mut home.folder(), AT).unwrap();
    }
    let shown = plan(&home, "m100000000");
    assert!(shown.short && shown.sources.is_empty());
    forgets(&home, &shown).unwrap();
    let rows = learned::list(&home.folder()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].said, "m2 Acme says that m1 agreed to it");
}

/// AC-8e and AC-8f: the words are not learned again of the page the fact is on now, and are of another.
/// A merge that moved only this fact still leads what was struck on one page to the other, and its undo
/// brings the page back without the fact.
#[test]
fn struck_of_its_page_after_a_merge() {
    let home = home();
    let (asked, facts) = home.read(TEXT, &MIXED[..1]);
    write(&home, ANA, |page| {
        page.replace("- is there (2026-01-01) ^old0000ana\n", "")
    });
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let kept = "---\nid: anita\ntype: person\naliases: [Ana Ruiz]\n---\n# Anita\n";
    std::fs::write(home.0.join("kb/people/Anita.md"), kept).unwrap();
    let on = |page: &str, words: &str| Struck {
        page: page.into(),
        words: fingerprint(words),
    };
    let strike = hyperme_core::knowledge::change::Change {
        id: "s1".into(),
        struck: vec![on("ana", "plays chess")],
        ..Default::default()
    };
    home.folder().commit(&strike).unwrap();
    joins(&home, "people/Anita.md", ANA, "join");
    let shown = plan(&home, "m100000000");
    forgets(&home, &shown).unwrap();
    let struck = home.folder().struck().unwrap();
    assert!(struck.contains(&on("anita", SIGNS)) && !struck.contains(&on("acme", SIGNS)));
    assert!(struck.contains(&on("anita", "plays chess")));

    let join = home.folder().change("join").unwrap().unwrap();
    home.folder().commit(&undo(&join, "u1", AT)).unwrap();
    assert!(home.page(ANA).contains("# Ana Ruiz"));
    no_byte_of(&home, "signs");
}

/// R-18: there is no undo, of it or of the fact, not even by its id.
#[test]
fn has_no_undo() {
    let home = after_a_read();
    let row = learned::list(&home.folder()).unwrap().remove(1);
    assert_eq!(row.words, SIGNS);
    forgets(&home, &plan(&home, &row.fact)).unwrap();
    let log = std::fs::read_to_string(home.0.join("kb/.hyperme/log.jsonl")).unwrap();
    let last = log.lines().rev().nth(1).unwrap();
    let last: serde_json::Value = serde_json::from_str(last).unwrap();
    let id = last["change"]["id"].as_str().unwrap();
    let texts = home.texts();
    assert_eq!(home.folder().undo(id, "u1", AT).unwrap(), None);
    learned::undo(&mut home.folder(), &row, at(NOW)).unwrap_err();
    assert_eq!(home.texts(), texts);
    let struck = home.folder().struck().unwrap();
    assert!(
        struck
            .iter()
            .any(|s| s.page == "ana" && s.words == fingerprint(SIGNS))
    );
}

/// AC-8c: a line the user wrote in, and one of the same fact on a second page, are shown with what they
/// say: they go with the yes.
#[test]
fn shows_every_line_that_goes() {
    let home = after_a_read();
    write(&home, ACME, |page| {
        page.replace(
            "offer (2026-03-03) ^m1",
            "offer, but call Robin first (2026-03-03) ^m1",
        )
    });
    let second = format!("---\nid: lee\ntype: person\n---\n# Lee\n\n## Now\n\n{LINE}\n");
    std::fs::write(home.0.join("kb/people/Lee.md"), second).unwrap();
    let shown = plan(&home, "m100000000");
    let mut lines: Vec<_> = shown
        .also_on
        .iter()
        .map(|l| (&*l.place, &*l.words))
        .collect();
    lines.push((&shown.page, &shown.words));
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            ("Acme", "signs the Acme offer, but call Robin first"),
            ("Ana Ruiz", SIGNS),
            ("Lee", SIGNS),
        ]
    );
}

/// AC-8b: the same words of another are another fact, even with its page not in the folder now: it is
/// shown as staying, and is whole when the page comes back.
#[test]
fn the_same_words_of_another_stay() {
    let home = home();
    let reads = [
        (home.read(TEXT, &MIXED[..1]), "c1"),
        (
            home.read("m2 Acme is there", &[("Acme", SIGNS, false)]),
            "c2",
        ),
    ];
    for ((asked, facts), change) in &reads {
        home.store().keep(asked, facts, change, AT).unwrap();
        home.store().finish(&mut home.folder(), AT).unwrap();
    }
    let acme = home.0.join("kb").join(ACME);
    let text = std::fs::read(&acme).unwrap();
    std::fs::remove_file(&acme).unwrap();
    let shown = plan(&home, "m100000000");
    assert_eq!(
        (shown.before, stays(&shown)),
        (0, vec![("HyperMe's own log", SIGNS)])
    );
    assert_eq!(shown.missing, ["Acme"]);
    forgets(&home, &shown).unwrap();
    std::fs::write(&acme, text).unwrap();
    let rows = learned::list(&home.folder()).unwrap();
    assert!(
        rows.iter()
            .any(|row| row.fact == "m200000000" && row.said == "m2 Acme is there")
    );
}

/// AC-8d: the line comes back on a page after the one at home went and before the log was written
/// anew. At home again, the fact can be forgotten again; only from another page, the log is cut and
/// the page is said.
#[test]
fn a_line_that_comes_back_during_a_stop() {
    for at_home in [false, true] {
        let home = after_a_read();
        let shown = plan(&home, "m100000000");
        // The log, two pages, and then the new log.
        let stops = Stops {
            left: 3,
            after: false,
        };
        let mut stopped = KnowledgeStore::with_disk(home.0.join("kb"), "this-mac", stops);
        forget(&mut stopped, &mut home.store(), &shown, at(NOW)).unwrap_err();
        assert!(!home.page(ANA).contains("signs") && !home.page(ACME).contains("signs"));
        let part = if at_home {
            ""
        } else {
            "### From other pages\n\n"
        };
        let back = format!("---\nid: lee\ntype: person\n---\n# Lee\n\n## Now\n\n{part}{LINE}\n");
        let lee = home.0.join("kb/people/Lee.md");
        std::fs::write(&lee, back).unwrap();
        let done = home.folder().recover().unwrap().unwrap();
        assert_eq!(done.left, ["people/Lee.md"]);
        if at_home {
            forgets(&home, &plan(&home, "m100000000")).unwrap();
        } else {
            std::fs::remove_file(lee).unwrap();
        }
        no_byte_of(&home, "signs");
    }
}

/// AC-8f and AC-8h: a source's title that has the words goes by itself, and Undo of the fact that came
/// in just after the forgotten one takes back that one alone.
#[test]
fn a_title_with_the_words() {
    let home = after_a_read();
    let text = "m2 Acme moves its date";
    let (asked, mut facts) = home.read(text, &[("Acme", "moves its date", false)]);
    facts[0].1.from.title = "Ana Ruiz signs the Acme offer".to_owned();
    home.store().keep(&asked, &facts, "c2", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let shown = plan(&home, "m100000000");
    assert!(shown.sources.contains(&"moves its date".to_owned()));
    forgets(&home, &shown).unwrap();
    no_byte_of(&home, "signs");
    let rows = learned::list(&home.folder()).unwrap();
    assert_eq!(rows[0].said, text);
    assert_eq!(rows[0].source.as_ref().unwrap().title, "(forgotten)");

    assert_eq!(rows[1].words, "has an offer");
    let left = learned::undo(&mut home.folder(), &rows[1], at(NOW)).unwrap();
    assert_eq!(left, Vec::<String>::new());
    let acme = home.page(ACME);
    assert!(
        !acme.contains("has an offer") && acme.contains("is there"),
        "{acme}"
    );
    assert!(acme.contains("moves its date"), "{acme}");
}

/// AC-8a: with many that wait, over several pages of the database, none leaves the words behind.
#[test]
fn no_words_left_among_many_that_wait() {
    let home = home();
    let (asked, mut facts) = home.read(TEXT, &MIXED);
    let waits = facts[2].1.clone();
    for n in 0..80 {
        let mut one = waits.clone();
        one.told.fact.words = format!("is {n} {}", "and so on ".repeat(n % 7));
        facts.push((format!("w{n:0>9}"), one));
    }
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    forgets(&home, &plan(&home, "m100000000")).unwrap();
    no_byte_of(&home, "signs");
    assert_eq!(home.store().waiting().unwrap().len(), 82);
}

fn log(home: &Home) -> Vec<String> {
    let log = std::fs::read_to_string(home.0.join("kb/.hyperme/log.jsonl")).unwrap();
    log.split_inclusive('\n').map(str::to_owned).collect()
}

fn learns(home: &Home, text: &str, facts: &[(&str, &str, bool)], change: &str) {
    let (asked, facts) = home.read(text, facts);
    home.store().keep(&asked, &facts, change, AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
}

/// AC-8b: each page is as it was without that line, and each line of the log that did not have the fact
/// is the same bytes in the same place.
#[test]
fn the_rest_is_the_same_bytes() {
    let home = after_a_read();
    learns(
        &home,
        "m2 Acme moves its date",
        &[("Acme", "moves its date", false)],
        "c2",
    );
    write(&home, ANA, |page| {
        page + "\n## Notes\n\n\nmet in Lisbon  \n\n"
    });
    let (mut pages, before) = (home.texts(), log(&home));
    forgets(&home, &plan(&home, "m100000000")).unwrap();
    for text in pages.values_mut() {
        *text = text.replace(&format!("{LINE}\n"), "");
    }
    assert_eq!(home.texts(), pages);
    let after = log(&home);
    assert_eq!(
        after.len(),
        before.len() + 2,
        "what was forgotten, and that it is done"
    );
    let [forgot, done] = [0, 1]
        .map(|n| serde_json::from_str::<serde_json::Value>(&after[before.len() + n]).unwrap());
    assert_eq!(forgot["change"]["at"], NOW);
    assert!(
        forgot["change"]["id"]
            .as_str()
            .is_some_and(|id| !id.is_empty())
    );
    assert_eq!(done["done"], forgot["change"]["id"]);
    let others = before
        .iter()
        .zip(&after)
        .filter(|(was, _)| !was.contains("m100000000"));
    let others: Vec<_> = others.collect();
    assert!(others.iter().any(|(was, _)| was.contains("moves its date")));
    assert!(others.iter().all(|(was, now)| was == now));
}

/// AC-8b: the same words of the same one, on the page as another fact, are not "taken back before":
/// that fact stays, with all the log has of it.
#[test]
fn the_same_words_on_the_page_stay() {
    let home = home();
    learns(&home, TEXT, &MIXED[..1], "c1");
    write(&home, ANA, |page| {
        page.replace(LINE, "- signs the lease (2026-03-03) ^m100000000")
    });
    learns(
        &home,
        "m2 Ana Ruiz is there",
        &[("Ana Ruiz", SIGNS, false)],
        "c2",
    );
    assert!(home.page(ANA).contains("^m200000000"));
    let shown = plan(&home, "m100000000");
    assert_eq!((&*shown.words, shown.before), ("signs the lease", 0));
    assert!(stays(&shown).contains(&("Ana Ruiz", SIGNS)));
    forgets(&home, &shown).unwrap();
    assert!(home.page(ANA).contains("^m200000000") && !home.page(ANA).contains("lease"));
    let rows = learned::list(&home.folder()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (&*rows[0].words, &*rows[0].said),
        (SIGNS, "m2 Ana Ruiz is there")
    );
}

/// AC-8h: the same few words in another mail are that mail's own. Those of the same passage go from
/// the other fact it gave.
#[test]
fn few_words_go_only_with_their_passage() {
    let home = home();
    for (text, about, words, change) in [
        ("m1 Ana Ruiz agreed", "Ana Ruiz", "accepts", "c1"),
        ("m2 Acme agreed", "Acme", "has a price", "c2"),
    ] {
        let (asked, mut facts) = home.read(text, &[(about, words, false)]);
        facts[0].1.quote = "yes, agreed".to_owned();
        home.store().keep(&asked, &facts, change, AT).unwrap();
        home.store().finish(&mut home.folder(), AT).unwrap();
    }
    let shown = plan(&home, "m100000000");
    assert_eq!(shown.sources, Vec::<String>::new());
    forgets(&home, &shown).unwrap();
    let rows = learned::list(&home.folder()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].said, "yes, agreed");

    let home = kb_home::home();
    // The last one waits.
    let three = [
        ("Ana Ruiz", "accepts", false),
        ("Ana Ruiz", "is calm", false),
        ("Ana Ruiz", "is x", true),
    ];
    learns(&home, "m1 agreed", &three, "c1");
    let shown = plan(&home, "m100000000");
    assert_eq!(shown.sources, ["is calm", "is x"]);
    forgets(&home, &shown).unwrap();
    no_byte_of(&home, "m1 agreed");
    let rows = learned::list(&home.folder()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (&*rows[0].words, &*rows[0].said),
        ("is calm", "(forgotten)")
    );
}

/// AC-8b: of the facts that one read gave, only those with the forgotten one's own words lose them. One
/// with other words of the same mail keeps its own.
#[test]
fn other_words_of_the_same_passage_stay() {
    let home = home();
    let three = [
        MIXED[0],
        ("Acme", "has an offer", false),
        ("Acme", "gets paid", false),
    ];
    let (asked, mut facts) = home.read(TEXT, &three);
    let other = "and Lee Wong pays it";
    facts[2].1.quote = other.to_owned();
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let shown = plan(&home, "m100000000");
    assert_eq!(shown.sources, ["has an offer"]);
    forgets(&home, &shown).unwrap();
    let rows = learned::list(&home.folder()).unwrap();
    let mut said: Vec<_> = rows.iter().map(|r| (&*r.words, &*r.said)).collect();
    said.sort_unstable();
    assert_eq!(
        said,
        [("gets paid", other), ("has an offer", "(forgotten)")]
    );
    no_byte_of(&home, "signs");
}

/// AC-8a: a merge also writes down the page's last line, when it had no line ending. If that is the
/// forgotten fact, it goes from there too.
#[test]
fn the_last_line_that_a_merge_wrote_down() {
    let home = after_a_read();
    write(&home, ANA, |page| page.trim_end().to_owned());
    assert!(home.page(ANA).ends_with(LINE));
    let calm = "- is calm (2026-01-01) ^calm000000";
    let gone = format!("---\nid: anita\ntype: person\n---\n# Anita\n\n## Now\n\n{calm}\n");
    std::fs::write(home.0.join("kb/people/Anita.md"), &gone).unwrap();
    joins(&home, ANA, "people/Anita.md", "join");
    assert!(log(&home).iter().any(|line| line.contains("lastline")));
    forgets(&home, &plan(&home, "m100000000")).unwrap();
    no_byte_of(&home, "signs");
    let join = home.folder().change("join").unwrap().unwrap();
    home.folder().commit(&undo(&join, "u1", AT)).unwrap();
    assert_eq!(home.page("people/Anita.md"), gone);
    assert!(!home.page(ANA).contains(calm));
    no_byte_of(&home, "signs");
}

/// AC-8g: a page that cannot be read may have it: it is named, and nothing changes.
#[test]
fn a_page_that_cannot_be_read_stops_it() {
    let home = after_a_read();
    std::fs::write(
        home.0.join("kb/people/Lee.md"),
        b"---\nid: lee\n---\n\xff\xfe",
    )
    .unwrap();
    let before = files(&home.0);
    let why = look(&mut home.folder(), &mut home.store(), "m100000000", at(NOW));
    let why = why.unwrap_err().to_string();
    assert_eq!(why, "Not forgotten: Lee cannot be read");
    assert_eq!(files(&home.0), before);
}

/// AC-8f: a merge that is undone brings back the other facts to the page they were on.
#[test]
fn undoing_a_merge_brings_back_the_others() {
    let home = after_a_read();
    let was = home.page(ANA);
    let kept = "---\nid: anita\ntype: person\naliases: [Ana Ruiz]\n---\n# Anita";
    std::fs::write(home.0.join("kb/people/Anita.md"), kept).unwrap();
    joins(&home, "people/Anita.md", ANA, "join");
    assert!(home.page("people/Anita.md").contains("^old0000ana"));
    forgets(&home, &plan(&home, "m100000000")).unwrap();
    let join = home.folder().change("join").unwrap().unwrap();
    home.folder().commit(&undo(&join, "u1", AT)).unwrap();
    assert_eq!(home.page(ANA), was.replace(&format!("{LINE}\n"), ""));
    assert_eq!(home.page("people/Anita.md"), kept);
    no_byte_of(&home, "signs");
}

/// AC-8f: the forgotten fact had ended an older one. Undo of the fact that came in just after it does not
/// take the older one for its own, and leaves it in History.
#[test]
fn undo_of_the_next_one_leaves_what_it_did_not_end() {
    let home = home();
    let two = [MIXED[0], ("Ana Ruiz", "likes email", false)];
    let (asked, mut facts) = home.read(TEXT, &two);
    facts[0].1.ends = Some("old0000ana".to_owned());
    home.store().keep(&asked, &facts, "c1", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let in_history = |page: &str| {
        let history = page.split_once("## History");
        history.is_some_and(|(_, history)| history.contains("^old0000ana"))
    };
    assert!(in_history(&home.page(ANA)), "{}", home.page(ANA));
    forgets(&home, &plan(&home, "m100000000")).unwrap();
    let row = learned::list(&home.folder()).unwrap().remove(0);
    assert_eq!(row.words, "likes email");
    learned::undo(&mut home.folder(), &row, at(NOW)).unwrap();
    let page = home.page(ANA);
    assert!(in_history(&page) && !page.contains("likes email"), "{page}");
}

/// AC-8: what the user had made of it by hand, before it was taken back, is looked for too.
#[test]
fn finds_the_words_of_an_older_version() {
    let home = home();
    learns(&home, TEXT, &MIXED[..1], "c1");
    write(&home, ANA, |page| {
        page.replace(LINE, "- signs the lease today (2026-03-03) ^m100000000")
    });
    let row = learned::list(&home.folder()).unwrap().remove(0);
    learned::wrong(&mut home.folder(), &row, at("2026-03-04T10:00:00.5Z")).unwrap();
    for path in [ANA, ACME] {
        write(&home, path, |page| {
            let lines = page.split_inclusive('\n');
            lines.filter(|line| !line.contains("^m100000000")).collect()
        });
    }
    write(&home, ACME, |page| {
        page + "\n## Notes\nHe signs the lease today.\n"
    });
    learns(
        &home,
        "m2 Ana Ruiz is there",
        &[("Ana Ruiz", SIGNS, false)],
        "c2",
    );
    let shown = plan(&home, "m200000000");
    assert_eq!(shown.before, 1);
    assert_eq!(stays(&shown), [("Acme", "He signs the lease today.")]);
}

/// AC-8a and AC-8f: a fact that another replaced is in History, and can be forgotten there. The other
/// one stays as it was, and its Undo does not bring the forgotten one back.
#[test]
fn a_fact_that_was_replaced() {
    let home = home();
    learns(&home, TEXT, &MIXED[..1], "c1");
    let next = [("Ana Ruiz", "chose the red bicycle", false)];
    let (asked, mut facts) = home.read("m2 Ana Ruiz is there", &next);
    facts[0].1.ends = Some("m100000000".to_owned());
    home.store().keep(&asked, &facts, "c2", AT).unwrap();
    home.store().finish(&mut home.folder(), AT).unwrap();
    let (now, history) = {
        let page = home.page(ANA);
        let (now, history) = page.split_once("## History").unwrap();
        (now.to_owned(), history.to_owned())
    };
    assert!(now.contains("red bicycle") && history.contains("signs"));

    let shown = plan(&home, "m100000000");
    assert_eq!(shown.words, SIGNS);
    assert_eq!(stays(&shown), Vec::new());
    forgets(&home, &shown).unwrap();
    no_byte_of(&home, "signs");
    let page = home.page(ANA);
    assert_eq!(page.split_once("## History").map_or(&*page, |p| p.0), now);

    let rows = learned::list(&home.folder()).unwrap();
    let words: Vec<_> = rows.iter().map(|row| &*row.words).collect();
    assert_eq!(words, ["chose the red bicycle"]);
    learned::undo(&mut home.folder(), &rows[0], at(NOW)).unwrap();
    no_byte_of(&home, "signs");
    assert!(!home.page(ANA).contains("red bicycle"));
}
