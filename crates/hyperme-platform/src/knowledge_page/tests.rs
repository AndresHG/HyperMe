//! What the page shows is what it showed when every text was read at once (#1689). All names are invented.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use hyperme_core::knowledge::change::{ByHand, How, Open, PageEdit, Settled as Led};
use hyperme_core::knowledge::forget::{Came, FORGOTTEN, Forgot};
use hyperme_core::knowledge::link::Name;
use hyperme_core::knowledge::page::{LineEdit, Placed, Section};
use hyperme_core::knowledge::remember::Told as Heard;
use serde_json::json;

use super::*;

struct World {
    dir: PathBuf,
    log: String,
    changes: usize,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ =
            std::fs::set_permissions(self.page("people/Locked.md"), Permissions::from_mode(0o600));
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn id(name: &str) -> String {
    format!("{name:0>10}")
}

fn line(name: &str, words: &str) -> String {
    format!("- {words} (2026-01-01) ^{}\n", id(name))
}

/// A fact that comes in, with the words it came with.
fn came(name: &str, said: &str) -> Detail {
    Detail {
        fact: id(name),
        said: said.into(),
        ..Detail::default()
    }
}

/// `old` goes to History and `new` comes, which is how one is known to have ended the other.
fn ends(page: &str, old: &str, new: &str) -> Vec<PageEdit> {
    let placed = |section| {
        Some(Placed {
            section,
            line: "- x".into(),
        })
    };
    let edit = |fact: &str, from, to| PageEdit {
        page: page.into(),
        path: format!("people/{page}.md"),
        edit: LineEdit {
            fact: id(fact),
            from,
            to,
        },
    };
    vec![
        edit(old, placed(Section::Now), placed(Section::History)),
        edit(new, None, placed(Section::Now)),
    ]
}

impl World {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("hyperme-kb-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let world = Self {
            dir,
            log: String::new(),
            changes: 0,
        };
        world.folder().create().unwrap();
        world
    }

    fn folder(&self) -> KnowledgeStore {
        KnowledgeStore::new(self.dir.join("kb"), "this-mac")
    }

    fn store(&self) -> IntakeStore {
        IntakeStore::open(&self.dir.join("waiting.sqlite3")).unwrap()
    }

    fn page(&self, path: &str) -> PathBuf {
        self.dir.join("kb").join(path)
    }

    fn write(&self, path: &str, id: &str, kind: &str, now: &str, past: &str) {
        let name = crate::remembering::file(path);
        let text = format!(
            "---\nid: {id}\ntype: {kind}\n---\n# {name}\n\n## Now\n\n{now}\n## History\n\n{past}"
        );
        std::fs::write(self.page(path), text).unwrap();
    }

    fn person(&self, name: &str, now: &str, past: &str) {
        self.write(&format!("people/{name}.md"), name, "person", now, past);
    }

    fn logs(&mut self, change: Change) {
        self.changes += 1;
        let change = Change {
            id: match change.id.as_str() {
                "" => format!("c{}", self.changes),
                id => id.into(),
            },
            at: format!("2026-02-01T10:00:{:0>2}Z", self.changes % 60),
            ..change
        };
        self.log += &format!("{}\n", json!({ "change": change }));
        self.log += &format!("{}\n", json!({ "done": change.id, "left": [] }));
        std::fs::write(self.page(".hyperme/log.jsonl"), &self.log).unwrap();
        std::fs::write(self.page(".hyperme/writer"), "this-mac").unwrap();
    }

    fn comes(&mut self, details: Vec<Detail>) {
        self.logs(Change {
            details,
            ..Change::default()
        });
    }

    fn waits(&self, fact: &str, change: Option<&str>, checked: &Checked) {
        drop(self.store());
        let db = rusqlite::Connection::open(self.dir.join("waiting.sqlite3")).unwrap();
        let body = serde_json::to_string(checked).unwrap();
        db.execute(
            "INSERT INTO fact (id, read, change, body) VALUES (?1, 'r', ?2, ?3)",
            rusqlite::params![id(fact), change, body],
        )
        .unwrap();
    }

    /// The page as it is read now, and as it was read before.
    #[track_caller]
    fn same(&self, words: &str, limit: usize) -> Page {
        let (chats, store) = (HashSet::from(["7".to_owned()]), self.store());
        let mut before =
            before::read(&chats, &store, &mut self.folder()).unwrap_or_else(|_| panic!());
        search(&mut before, words);
        before.more = before.learned.len() > limit;
        before.learned.truncate(limit);
        // By name since R-143, and not counted with the others.
        before.no_text = vec!["Locked".to_owned()];
        before
            .no_text
            .retain(|_| self.page("people/Locked.md").exists());
        before.unread -= before.no_text.len();
        let now = read(
            &chats,
            &store,
            &mut self.folder(),
            (words, limit, Which::All),
        )
        .unwrap_or_else(|_| panic!());
        let ids =
            |page: &Page| -> Vec<_> { page.learned.iter().map(|l| l.row.fact.clone()).collect() };
        assert_eq!(ids(&now), ids(&before), "{words:?} {limit}");
        for (now, before) in now.learned.iter().zip(&before.learned) {
            assert!(now == before, "{words:?} {limit} {}", now.row.fact);
        }
        assert!(
            now.disagree == before.disagree,
            "{words:?} {limit} disagree"
        );
        assert!(now.waiting == before.waiting, "{words:?} {limit} waiting");
        assert!(now.kept == before.kept, "{words:?} {limit} kept");
        assert!(
            now.not_gone == before.not_gone,
            "{words:?} {limit} not gone"
        );
        assert!(now.missing == before.missing, "{words:?} {limit} missing");
        assert!(now == before, "{words:?} {limit}");
        now
    }
}

fn source(kind: SourceKind, id: &str) -> From {
    From {
        read: "r".into(),
        kind,
        id: id.into(),
        piece: "1".into(),
        title: "The offer".into(),
        day: "2026-01-02".into(),
    }
}

fn checked(words: &str, about: &str, home: Option<&str>, waits: Vec<Waits>) -> Checked {
    Checked {
        told: Heard {
            about: Some(Name {
                said: about.into(),
                whole: Some(about.into()),
                other: Some(String::new()),
                ..Name::default()
            }),
            names: Vec::new(),
            fact: Fact {
                words: words.into(),
                ..Fact::default()
            },
            search: Vec::new(),
        },
        quote: format!("{about} {words}"),
        from: source(SourceKind::Question, "7"),
        matters: 1,
        home: home.map(Into::into),
        ends: None,
        against: None,
        waits,
    }
}

/// Everything that made a row wrong in a first design, far from the newest.
fn full() -> World {
    let mut world = World::new("full");
    // The older side of a pair, beyond any limit here; one that came in with a pair and then without.
    world.comes(vec![Detail {
        source: Some(source(SourceKind::Mail, "m")),
        ..came("pairold", "the older side was heard at lunch")
    }]);
    world.comes(vec![came("still", "zebra"), came("empty", "an empty line")]);
    world.comes(vec![Detail {
        against: Some(id("pairold")),
        ..came("nopair", "first with a pair")
    }]);
    world.comes(vec![came("twice", "only the first time: walrus")]);
    // A link settled when it came, and corrected later.
    world.comes(vec![Detail {
        links: vec![Led {
            said: "Ben".into(),
            page: "Cleo".into(),
            how: How::Plain,
            why: "her brother".into(),
        }],
        open: vec![Open {
            said: "the boss".into(),
            pages: vec!["Ben".into()],
        }],
        ..came("linked", "she and Ben")
    }]);
    world.comes(vec![Detail {
        fact: id("linked"),
        links: vec![Led {
            said: "Ben".into(),
            page: "Ben".into(),
            how: How::Plain,
            why: "the one of the pilot".into(),
        }],
        ..Detail::default()
    }]);
    // The one it ended is on another page by now.
    world.comes(vec![came("old", "what was")]);
    world.logs(Change {
        edits: ends("Ana", "old", "new"),
        details: vec![came("new", "what is")],
        ..Change::default()
    });
    world.comes(vec![came("userold", "a"), came("usernew", "b")]);
    world.comes(vec![Detail {
        fact: id("usernew"),
        against: Some(id("userold")),
        ..Detail::default()
    }]);
    world.comes(vec![came("wrong", "not so"), came("mine", "a secret")]);
    world.comes(vec![
        // Its pair says the words of the first page, and its row those of the last. The other side is on
        // neither.
        Detail {
            against: Some(id("kept")),
            ..came("both", "on two pages")
        },
        came("gone", "nowhere now"),
    ]);
    world.comes(vec![
        came("locked", "on a locked page"),
        came("bad", "no header"),
    ]);
    // Two that the user keeps, and an undo of that which was undone.
    world.comes(vec![Detail {
        against: Some(id("pairold")),
        ..came("kept", "kept beside it")
    }]);
    let mut pair = [id("kept"), id("pairold")];
    pair.sort();
    for (name, both, undoes) in [
        ("keeps", Some(pair), None),
        ("undo", None, Some("keeps".to_owned())),
        ("again", None, Some("undo".to_owned())),
    ] {
        world.logs(Change {
            id: name.into(),
            both,
            undoes,
            ..Change::default()
        });
    }
    // A page that is not there any more, with facts that never came in: those that did have a row now
    // (R-142). And one that cannot be read, where the log knows it.
    for (page, fact) in [("Nobody", "y"), ("Locked", "locked")] {
        world.logs(Change {
            edits: ends(page, "x", fact),
            ..Change::default()
        });
    }
    // One that a merge took away is not missed, and one that was made and is not there is.
    let made = |name: &str| NewPage {
        path: format!("people/{name}.md"),
        text: format!("---\nid: {name}\ntype: person\n---\n# {name}\n"),
    };
    world.logs(Change {
        new_pages: vec![made("Merged"), made("Omitted")],
        ..Change::default()
    });
    world.logs(Change {
        gone_pages: vec![made("Merged")],
        ..Change::default()
    });
    world.log += "  \n";

    let mut lines = [String::new(), String::new(), String::new()];
    for n in 0..30 {
        let facts = (0..10).map(|m| n * 10 + m);
        world.comes(
            facts
                .clone()
                .map(|f| came(&format!("g{f}"), &format!("heard {f} that day")))
                .collect(),
        );
        for f in facts {
            lines[f % 3] += &line(&format!("g{f}"), &format!("does thing {f}"));
        }
        if n == 15 {
            world.comes(vec![came("twice", "the second time: otter")]);
            world.comes(vec![came("nopair", "then without one")]);
        }
    }
    world.comes(vec![Detail {
        against: Some(id("pairold")),
        source: Some(source(SourceKind::Question, "7")),
        ..came("pairnew", "the newer side")
    }]);
    world.logs(Change {
        forgot: Some(Forgot {
            fact: id("still"),
            before: Vec::new(),
            lines: Vec::new(),
            said: Vec::new(),
            titles: Vec::new(),
        }),
        ..Change::default()
    });

    let [ana, ben, cleo] = lines;
    let ana = ana
        + &line("pairold", "signs in March")
        + &line("nopair", "signs in May")
        + &line("twice", "came twice")
        + &line("linked", "works with [[Ben]] for the boss")
        + &line("new", "runs the pilot")
        + &line("usernew", "has the keys")
        + &line("both", "on the first page")
        + &format!("- … ^{}\n", id("empty"));
    let past = line("userold", "had the keys")
        + &format!("- ~~eats fish~~ (wrong, 2026-02-02) ^{}\n", id("wrong"));
    world.person("Ana", &ana, &past);
    world.person(
        "Ben",
        &(ben + &line("pairnew", "signs in April") + &line("kept", "signs at once")),
        &line("old", "ran the pilot"),
    );
    world.person("Cleo", &(cleo + &line("both", "on the last page")), "");
    world.person(
        "Dan",
        &(line("still", "has a zebra")
            + &format!("- is ill (2026-01-01) #private ^{}\n", id("mine"))),
        "",
    );
    // Two pages with one id, and two people of one name.
    world.write(
        "people/Dan copy.md",
        "Dan",
        "person",
        &line("copied", "x"),
        "",
    );
    world.write(
        "people/Kim Sample.md",
        "kim1",
        "person",
        &line("k1", "sells boats"),
        "",
    );
    std::fs::create_dir_all(world.page("contexts")).unwrap();
    world.write(
        "organisations/Kim Sample.md",
        "kim2",
        "person",
        &line("k2", "paints"),
        "",
    );
    std::fs::write(
        world.page("people/Bad.md"),
        format!("no header\n{}", line("bad", "is bad")),
    )
    .unwrap();
    world.person("Locked", &line("locked", "is locked"), "");
    std::fs::set_permissions(world.page("people/Locked.md"), Permissions::from_mode(0o0)).unwrap();

    world.waits(
        "w1",
        None,
        &checked("signs in June", "Ana", Some("Ana"), vec![Waits::ShowFirst]),
    );
    let mut ending = checked("lost the keys", "Ana", Some("Ana"), vec![Waits::ShowFirst]);
    (ending.ends, ending.against) = (Some(id("usernew")), Some(id("pairold")));
    world.waits("w2", None, &ending);
    world.waits(
        "w3",
        None,
        &checked("sings", "Kim Sample", None, vec![Waits::Whom]),
    );
    world.waits(
        "w4",
        None,
        &checked("hums", "Zoe New", None, vec![Waits::New("Zoe New".into())]),
    );
    world.waits(
        "w5",
        Some("later"),
        &checked("naps", "Cleo", Some("Cleo"), Vec::new()),
    );
    world
}

/// #1689, AC-1: the same page, field by field, whatever is asked for.
#[test]
fn it_shows_what_it_showed() {
    let world = full();
    for limit in [0, 1, 50, 250, usize::MAX] {
        for words in [
            "",
            "thing 7",
            "THING",
            "walrus",
            "otter",
            "heard 12",
            "ben",
            "march",
            "april",
            "lunch",
            "zebra",
            "kim",
            "eats",
            "~~",
            "nothing like it",
            "w",
            " pilot ",
        ] {
            world.same(words, limit);
        }
    }
    // The world has what it is for.
    let page = world.same("", 50);
    assert!(page.more && page.learned.len() == 50);
    assert_eq!(page.disagree.len(), 2);
    assert_eq!(page.disagree[1][0].seen.words, "on the first page");
    let [_, older] = &page.disagree[0];
    assert_eq!(older.said, "the older side was heard at lunch");
    assert!(older.source.is_some());
    assert!(
        page.not_gone
            .iter()
            .any(|one| one.again && one.fact == id("still"))
    );
    assert_eq!((page.waiting.len(), page.kept.len()), (4, 1));
    assert_eq!(page.missing, ["Nobody", "Omitted"]);
    assert_eq!((page.unread, page.no_text.len(), page.gone), (1, 1, 0));
    let all = world.same("", usize::MAX);
    let row = |name: &str| {
        &all.learned
            .iter()
            .find(|l| l.row.fact == id(name))
            .unwrap()
            .row
    };
    assert_eq!(row("new").replaced.as_deref(), Some("ran the pilot"));
    assert_eq!(row("usernew").replaced.as_deref(), Some("had the keys"));
    assert_eq!(
        row("linked").links[0].why.as_deref(),
        Some("the one of the pilot")
    );
    assert_eq!(row("both").page.1, "Cleo");
    assert!(row("nopair").against.is_none() && row("pairnew").against.is_some());
    assert_eq!(world.same("walrus", 50).learned.len(), 0);
    assert_eq!(world.same("otter", 50).learned.len(), 1);
    assert_eq!(world.same("march", 50).disagree.len(), 1);
}

/// What was forgotten is on no page any more: the log is cut in the same look, and a row that came with
/// the same words does not say them.
#[test]
fn what_is_cut_is_not_shown() {
    let pages = ["cut-before", "cut-now"].map(|name| {
        let mut world = World::new(name);
        world.comes(vec![
            came("gone", "the same words"),
            came("beside", "the same words"),
        ]);
        world.comes(vec![came("last", "others")]);
        world.logs(Change {
            forgot: Some(Forgot {
                fact: id("gone"),
                before: Vec::new(),
                lines: Vec::new(),
                said: vec![Came {
                    change: "c1".into(),
                    fact: id("beside"),
                }],
                titles: Vec::new(),
            }),
            ..Change::default()
        });
        world.person(
            "Ana",
            &(line("beside", "stays") + &line("last", "stays too")),
            "",
        );
        let (chats, store, mut folder) = (HashSet::new(), world.store(), world.folder());
        let page = if name == "cut-now" {
            read(&chats, &store, &mut folder, ("", 50, Which::All))
        } else {
            before::read(&chats, &store, &mut folder)
        };
        let log = std::fs::read_to_string(world.page(".hyperme/log.jsonl")).unwrap();
        assert!(!log.contains("the same words"), "{name}");
        page.unwrap_or_else(|_| panic!("{name}"))
    });
    assert!(pages[0] == pages[1]);
    assert_eq!(pages[1].learned[1].row.said, FORGOTTEN);
    assert!(pages[1].not_gone.is_empty());
}

/// AC-2, R-4: a last line cut short is a crash's, and one of another shape closes the page.
#[test]
fn the_last_line_of_the_log() {
    let mut world = World::new("last");
    world.comes(vec![came("one", "it")]);
    world.person("Ana", &line("one", "is here"), "");
    let whole = world.log.clone();
    let log = world.page(".hyperme/log.jsonl");
    std::fs::write(&log, format!("{whole}{{\"change\":{{\"id\":\"c")).unwrap();
    assert_eq!(world.same("", 50).learned.len(), 1);
    std::fs::write(&log, format!("{whole}{{\"change\":{{\"id\":7}}}}\n")).unwrap();
    let store = world.store();
    assert!(
        read(
            &HashSet::new(),
            &store,
            &mut world.folder(),
            ("", 50, Which::All)
        )
        .is_err()
    );
}

/// The folder is the user's too, and may change between the two looks: words, place and page come from
/// the second, and what is not there any more is no row.
#[test]
fn an_edit_between_the_two_looks() {
    let mut world = World::new("between");
    world.comes(
        ["one", "two", "three", "four"]
            .map(|name| came(name, "x"))
            .into(),
    );
    world.person("Ana", &(line("one", "sings") + &line("two", "dances")), "");
    world.person("Ben", &line("three", "paints"), "");
    world.person("Cleo", &line("four", "cooks"), "");
    let folder = world.folder();
    let look = First::look(&folder, "").unwrap_or_else(|_| panic!());

    world.person("Ana", &line("one", "sings in a choir"), "");
    world.write(
        "people/Ben.md",
        "Somebody",
        "person",
        &line("three", "paints"),
        "",
    );
    world.person("Cleo", "", &line("four", "cooked"));
    let found = look
        .reading
        .rows(&folder, 50, &look.settled, Which::All)
        .unwrap_or_else(|_| panic!())
        .unwrap();
    let rows: Vec<_> = found
        .rows
        .iter()
        .map(|row| (row.words.as_str(), row.state))
        .collect();
    assert_eq!(
        rows,
        [
            ("cooked", State::Past),
            ("sings in a choir", State::Current)
        ]
    );
    // What was there in the first look is not said to be forgotten.
    assert!(look.reading.has(&id("two")));
}

/// The places of the first look are good only for the log it read.
#[test]
fn another_log_between_the_two_looks() {
    let mut world = World::new("moved");
    for name in ["one", "two"] {
        world.comes(vec![came(name, &format!("{name} as it was said"))]);
    }
    world.person("Ana", &(line("one", "sings") + &line("two", "dances")), "");
    let folder = world.folder();
    let look = First::look(&folder, "").unwrap_or_else(|_| panic!());
    let rows = || {
        look.reading
            .rows(&folder, 50, &look.settled, Which::All)
            .unwrap_or_else(|_| panic!())
    };
    assert_eq!(rows().unwrap().rows.len(), 2);

    let log = world.page(".hyperme/log.jsonl");
    // Shorter, as after a Forget; then with the same length and another fact in that place.
    std::fs::write(&log, world.log.replace("one as it was said", "(forgotten)")).unwrap();
    assert!(rows().is_none());
    std::fs::write(&log, world.log.replace(&id("two"), &id("six"))).unwrap();
    assert!(rows().is_none());
}

/// AC-108, AC-113 (R-141, R-142): what is on no page is found by its words, its page's name and what was
/// said, from the log alone, and counted whatever is searched for.
#[test]
fn a_search_of_what_is_gone() {
    let mut world = World::new("gone");
    let put = |page: &str, fact: &str, words: &str| PageEdit {
        page: page.into(),
        path: format!("people/{page}.md"),
        edit: LineEdit {
            fact: id(fact),
            from: None,
            to: Some(Placed {
                section: Section::Now,
                line: line(fact, words).trim().into(),
            }),
        },
    };
    world.logs(Change {
        edits: vec![
            put("Ana", "sings", "sings in a choir"),
            put("Ana", "stays", "stays at home"),
            put("Ben", "paints", "paints boats"),
        ],
        details: ["sings", "stays", "paints"]
            .map(|fact| came(fact, &format!("heard of {fact}")))
            .into(),
        ..Change::default()
    });
    let went = put("Ana", "sings", "sings in a choir");
    world.logs(Change {
        edits: vec![PageEdit {
            edit: LineEdit {
                from: went.edit.to.clone(),
                to: None,
                ..went.edit
            },
            ..went
        }],
        by_hand: Some(ByHand::Deleted),
        ..Change::default()
    });
    world.person("Ana", &line("stays", "stays at home"), "");
    let (none, store) = (HashSet::new(), world.store());
    let found = |words: &str, which| {
        let page = read(&none, &store, &mut world.folder(), (words, 50, which));
        let page = page.unwrap_or_else(|_| panic!("{words}"));
        assert_eq!(page.gone, 1, "{words}");
        assert_eq!(page.missing, ["Ben"], "{words}");
        let rows = page.learned.into_iter();
        rows.map(|l| (l.row.words, l.row.state)).collect::<Vec<_>>()
    };
    let sings = ("sings in a choir".to_owned(), State::Deleted);
    let paints = ("paints boats".to_owned(), State::NoPage);
    let stays = ("stays at home".to_owned(), State::Current);
    assert_eq!(
        found("", Which::All),
        [paints.clone(), stays, sings.clone()]
    );
    assert_eq!(found("", Which::Gone), std::slice::from_ref(&sings));
    assert_eq!(found("CHOIR", Which::All), std::slice::from_ref(&sings));
    assert_eq!(
        found("heard of sings", Which::All),
        std::slice::from_ref(&sings)
    );
    assert_eq!(found("ben", Which::All), std::slice::from_ref(&paints));
    assert_eq!(found("boats", Which::All), std::slice::from_ref(&paints));
    assert!(found("boats", Which::Gone).is_empty());
    assert!(found("nothing like it", Which::All).is_empty());
}
