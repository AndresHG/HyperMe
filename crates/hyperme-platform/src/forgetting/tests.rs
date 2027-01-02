//! That reading less at once changes nothing of what Forget shows and erases (#1689): over a folder with
//! every hard case, the plan of each fact, whole. All invented.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use hyperme_core::knowledge::change::SourceKind;
use hyperme_core::knowledge::intake::Why as Waits;
use hyperme_core::knowledge::remember::Told;
use serde_json::{Value, json};

use super::*;
use crate::knowledge_store::{OnDisk, print_of};

const NOW: Moment<'_> = Moment {
    at: "2026-03-05T10:00:00.5Z",
    today: "2026-03-05",
};

struct Home(PathBuf);

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Home {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("hyperme-forget-{}-{n}", std::process::id());
        let home = Self(std::env::temp_dir().join(name));
        let _ = std::fs::remove_dir_all(&home.0);
        home.folder().create().unwrap();
        home
    }
    fn folder(&self) -> KnowledgeStore<OnDisk> {
        KnowledgeStore::new(self.0.join("kb"), "this-mac")
    }
    fn waits(&self) -> IntakeStore {
        IntakeStore::open(&self.0.join("knowledge.sqlite3")).unwrap()
    }
    fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        std::fs::write(self.0.join("kb").join(path), text).unwrap();
    }
    fn change(&self, path: &str, change: impl FnOnce(String) -> String) {
        let text = std::fs::read_to_string(self.0.join("kb").join(path)).unwrap();
        self.write(path, change(text));
    }
    /// Every file of the folder, and what waits.
    fn all(&self) -> BTreeMap<String, Vec<u8>> {
        fn add(all: &mut BTreeMap<String, Vec<u8>>, root: &Path, dir: &Path) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    add(all, root, &path);
                } else {
                    let name = path.strip_prefix(root).unwrap().display().to_string();
                    all.insert(name, std::fs::read(&path).unwrap());
                }
            }
        }
        let mut all = BTreeMap::new();
        add(&mut all, &self.0.join("kb"), &self.0.join("kb"));
        let waits = serde_json::to_vec(&self.waits().waiting().unwrap()).unwrap();
        all.insert("waits".to_owned(), waits);
        all
    }
}

const ANA: &str = "people/Ana Ruiz.md";
const BEA: &str = "people/Bea Lin.md";
const ACME: &str = "organisations/Acme.md";
const BROKEN: &str = "people/Broken.md";
const LOG_FILE: &str = ".hyperme/log.jsonl";

/// Every fact there is, by its case.
const FACTS: [&str; 22] = [
    "twopages00", // on two pages, with its words in every other place
    "hidden0000", // also in a block of code
    "notes00000", // with notes of the user's under it
    "inbroken00", // on a page with a broken header
    "again00002", // saved before and taken back
    "again00001",
    "again20002", // the same, and the one from before had a copy on a page that is away
    "again20001",
    "againlive2", // the same words of the same one, on a page under another id
    "againlive1",
    "copyaway00", // only a copy of it was on the page that is away
    "away000000", // its page is away
    "gone000000", // its line is gone from its page
    "merged0000", // a merge moved it
    "short00000", // two words
    "nofact0000", // a line that cannot be read as a fact
    "told000000", // the user told it
    "quotes0000", // the words, in another case, in its own source
    "twiceinlog", // twice in one change
    "onlylog000", // it came with the words, and no line of it was ever there
    "broken0000", // it came with the words, and its line is on a page with a broken header
    "nothing000", // never there
];

fn line(words: &str, fact: &str) -> String {
    format!("- {words} (2026-03-03) ^{fact}")
}

fn edit(page: &str, path: &str, fact: &str, from: Value, to: Value) -> Value {
    json!({ "page": page, "path": path, "fact": fact, "from": from, "to": to })
}

fn on(section: &str, words: &str, fact: &str) -> Value {
    json!({ "section": section, "line": line(words, fact) })
}

fn source(id: &str, title: &str) -> Value {
    json!({ "read": format!("r-{id}"), "kind": "mail", "id": id, "piece": "1", "title": title, "day": "2026-03-03" })
}

/// A page's text.
fn page(id: &str, name: &str, rest: &str) -> String {
    format!("---\nid: {id}\ntype: person\n---\n# {name}\n\n{rest}")
}

/// The log of `changes`, each of them done, as this Mac wrote it.
fn logs(home: &Home, changes: impl IntoIterator<Item = Value>) {
    let mut log = String::new();
    for mut change in changes {
        change["at"] = json!("2026-03-03T10:00:00Z");
        let done = json!({ "done": change["id"], "left": [] });
        writeln!(log, "{}\n{done}", json!({ "change": change })).unwrap();
    }
    home.write(LOG_FILE, log);
    home.write(".hyperme/writer", "this-mac");
}

const SIGNS: &str = "signs the [[Acme]] offer";

/// A folder with all of [`FACTS`].
fn hard() -> Home {
    let home = Home::new();
    let old = page(
        "old",
        "Old",
        &format!(
            "He signs the Acme offer, they say.\n\n## Now\n\n{}\n",
            line("moved with the merge", "merged0000")
        ),
    );
    let none = Value::Null;
    let now = |words: &str, fact: &str| on("now", words, fact);
    let came = |page: &str, path: &str, words: &str, fact: &str| {
        edit(page, path, fact, Value::Null, now(words, fact))
    };
    let of_ana = |words: &str, fact: &str| came("ana", ANA, words, fact);
    let of_bea = |words: &str, fact: &str| came("bea", BEA, words, fact);
    let said =
        |fact: &str, said: &str, from: Value| json!({ "fact": fact, "said": said, "source": from });
    let offer = || source("mail1", "The offer");
    let changes = [
        json!({ "id": "c1", "edits": [
            of_ana(SIGNS, "twopages00"),
            edit("acme", ACME, "twopages00", none.clone(), on("others", "[[Ana Ruiz]] signs the [[Acme]] offer", "twopages00")),
            edit("away", "people/Away.md", "twopages00", none.clone(), on("others", "[[Ana Ruiz]] signs the [[Acme]] offer", "twopages00")),
            of_bea("pays for it on Monday", "quotes0000"),
        ], "details": [
            said("twopages00", "Ana will sign it, and Bea pays", offer()),
            said("quotes0000", "Ana will sign it, and Bea pays", offer()),
        ]}),
        json!({ "id": "c2", "new_pages": [{ "path": BEA, "text": page("bea", "Bea Lin", "They say that Ana signs the Acme offer.\n") }],
        "edits": [
            of_ana("likes long walks outside", "hidden0000"), of_ana("plays the old piano", "notes00000"),
            of_ana("keeps bees at home", "inbroken00"), of_ana("is calm", "short00000"),
            of_ana("was there at noon", "nofact0000"),
        ],
        "details": [
            said("hidden0000", "she walks", source("mail2", "Ana Ruiz SIGNS the Ácme offer")),
            said("notes00000", "Yes: Ana SIGNS the\nÁcme offer", source("mail3", "Piano")),
            { "fact": "inbroken00", "said": "bees", "search": ["signs the Acme offer"],
                "open": [{ "said": "signs the acme offer", "pages": ["acme"] }],
                "links": [{ "said": "Acme", "page": "acme", "how": "plain", "why": "Ana signs the Acme offer" }],
                "source": source("mail3", "Bees") },
            said("short00000", "is calm", source("mail4", "Calm")),
            said("nofact0000", "at noon", source("mail4", "Noon")),
        ]}),
        json!({ "id": "c3", "edits": [of_ana("wants the blue room", "again00001")],
            "details": [said("again00001", "the blue one, please", source("mail5", "Rooms"))] }),
        json!({ "id": "u3", "undoes": "c3", "edits": [edit("ana", ANA, "again00001", now("wants the blue room", "again00001"), none.clone())] }),
        json!({ "id": "c4", "edits": [of_ana("wants the blue room", "again00002")],
            "details": [said("again00002", "blue it is", source("mail6", "Rooms again"))] }),
        json!({ "id": "c5", "edits": [
            of_ana("reads about deep rivers", "again20001"),
            edit("away", "people/Away.md", "again20001", none.clone(), on("others", "[[Ana Ruiz]] reads about deep rivers", "again20001")),
        ], "details": [said("again20001", "rivers", source("mail7", "Rivers"))] }),
        json!({ "id": "u5", "undoes": "c5", "edits": [edit("ana", ANA, "again20001", now("reads about deep rivers", "again20001"), none.clone())] }),
        json!({ "id": "c6", "edits": [of_ana("reads about deep rivers", "again20002"), of_ana("grows tall green plants", "againlive1")],
            "details": [said("again20002", "rivers again", source("mail8", "Rivers")), said("againlive1", "plants", source("mail8", "Plants"))] }),
        json!({ "id": "c7", "edits": [
            of_ana("grows tall green plants", "againlive2"), of_ana("knows the way home", "copyaway00"),
            edit("away", "people/Away.md", "copyaway00", none.clone(), on("others", "[[Ana Ruiz]] knows the way home", "copyaway00")),
            came("away", "people/Away.md", "lives by the sea", "away000000"),
            of_bea("took the night train", "gone000000"),
            edit("acme", ACME, "gone000000", none.clone(), on("others", "[[Bea Lin]] took the night train", "gone000000")),
            came("old", "people/Old.md", "moved with the merge", "merged0000"),
        ], "details": [
            said("againlive2", "green plants", source("mail9", "Plants")), said("copyaway00", "the way", source("mail9", "Way")),
            said("away000000", "by the sea, in the night train", source("mail9", "Sea")),
            said("gone000000", "I took the night train to Porto", source("mail9", "Train")),
            said("merged0000", "moved", source("mail9", "Moves")),
        ]}),
        json!({ "id": "c8", "edits": [of_ana("has a red bicycle", "told000000")],
            "details": [{ "fact": "told000000", "said": "remember that Ana has a red bicycle" }] }),
        json!({ "id": "c9", "edits": [of_bea("says it twice", "twiceinlog")], "details": [
            said("twiceinlog", "Ana signs the Acme offer", source("mail10", "Twice")),
            said("twiceinlog", "nothing at all", source("mail10", "signs the Acme offer")),
            said("onlylog000", "she signs the Acme offer", source("mail10", "Only here")),
            said("broken0000", "who signs the Acme offer?", source("mail11", "Who")),
        ]}),
        // The same two ids again.
        json!({ "id": "c9", "details": [said("twiceinlog", "Ana signs the Acme offer again", source("mail12", "Thrice"))] }),
        json!({ "id": "join", "edits": [
            edit("old", "people/Old.md", "merged0000", now("moved with the merge", "merged0000"), none.clone()),
            of_ana("moved with the merge", "merged0000"),
        ], "parts": [{ "page": "ana", "path": ANA, "part": "lastline", "from": line(SIGNS, "twopages00"), "to": format!("{}\n", line(SIGNS, "twopages00")) }],
            "gone_pages": [{ "path": "people/Old.md", "text": old }] }),
    ];
    logs(&home, changes);

    let lines = |all: &[(&str, &str)]| -> String {
        all.iter()
            .map(|(words, fact)| line(words, fact) + "\n")
            .collect()
    };
    let ana = lines(&[
        (SIGNS, "twopages00"),
        ("likes long walks outside", "hidden0000"),
        ("keeps bees at home", "inbroken00"),
        ("is calm", "short00000"),
        ("wants the blue room", "again00002"),
        ("reads about deep rivers", "again20002"),
        ("grows tall green plants", "againlive1"),
        ("grows tall green plants", "againlive2"),
        ("knows the way home", "copyaway00"),
        ("moved with the merge", "merged0000"),
        ("has a red bicycle", "told000000"),
    ]);
    let ana = format!(
        "## Now\n\n{ana}- ^nofact0000\n{}\n  she said so at lunch\n",
        line("plays the old piano", "notes00000")
    );
    home.write(ANA, page("ana", "Ana Ruiz", &ana));
    let bea = lines(&[
        ("pays for it on Monday", "quotes0000"),
        ("says it twice", "twiceinlog"),
    ]);
    home.write(BEA, page("bea", "Bea Lin", &format!("## Now\n\n{bea}\n## Notes\nShe says that he signs\nthe ÁCME offer. He wants the blue room.\n")));
    let acme = lines(&[
        ("[[Ana Ruiz]] signs the [[Acme]] offer", "twopages00"),
        ("[[Bea Lin]] took the night train", "gone000000"),
    ]);
    home.write(
        ACME,
        page(
            "acme",
            "Acme",
            &format!(
                "## Now\n\n### From other pages\n\n{acme}\n```\n{}\n```\n",
                line("likes long walks outside", "hidden0000")
            ),
        ),
    );
    let broken = lines(&[
        ("keeps bees at home", "inbroken00"),
        ("asks who it is", "broken0000"),
    ]);
    home.write(
        BROKEN,
        format!("---\n[\nid: x\n---\n# Broken\n\nAna signs the Acme offer.\n\n## Now\n\n{broken}"),
    );

    let fact = |words: &str| Told {
        about: None,
        names: Vec::new(),
        fact: Fact {
            words: words.to_owned(),
            ..Fact::default()
        },
        search: Vec::new(),
    };
    let waiting = |words: &str, home: &str, quote: &str, id: &str, title: &str| {
        let waits = Checked {
            told: fact(words),
            quote: quote.to_owned(),
            from: From {
                read: format!("r-{id}"),
                kind: SourceKind::Mail,
                id: id.to_owned(),
                piece: "1".to_owned(),
                title: title.to_owned(),
                day: "2026-03-03".to_owned(),
            },
            matters: 2,
            home: Some(home.to_owned()),
            ends: None,
            against: None,
            waits: vec![Waits::Private],
        };
        serde_json::to_string(&waits).unwrap()
    };
    drop(home.waits());
    let db = rusqlite::Connection::open(home.0.join("knowledge.sqlite3")).unwrap();
    for (n, body) in [
        waiting(SIGNS, "ana", "once more", "mail20", "Again"),
        waiting(SIGNS, "acme", "of another", "mail20", "Again"),
        waiting(
            "brings the pen",
            "ana",
            "Ana will sign it, and Bea pays",
            "mail1",
            "The offer",
        ),
        waiting(
            "says it twice",
            "bea",
            "twice",
            "mail21",
            "Ana signs the Acme offer",
        ),
        waiting(
            "takes trains",
            "bea",
            "I took the night train too",
            "mail21",
            "Trains",
        ),
        "{".to_owned(),
    ]
    .iter()
    .enumerate()
    {
        let row = "INSERT INTO fact (id, read, change, body) VALUES (?1, 'r', NULL, ?2)";
        db.execute(row, rusqlite::params![format!("w{n}"), body])
            .unwrap();
    }
    home
}

/// What may be otherwise in that folder.
type Differs = fn(&Home);
const FOLDERS: [(&str, Differs); 6] = [
    ("as it is", |_| ()),
    ("a page that cannot be read", |home| {
        home.write("people/Lee.md", b"---\nid: lee\n---\n\xff\xfe");
    }),
    ("without the broken page", |home| {
        std::fs::remove_file(home.0.join("kb").join(BROKEN)).unwrap();
    }),
    ("two pages with one id", |home| {
        let text = std::fs::read(home.0.join("kb").join(ANA)).unwrap();
        home.write("people/Ana copy.md", text);
    }),
    ("a log cut short", |home| {
        home.change(LOG_FILE, |log| log + "{\"change\":{\"id\":\"half");
    }),
    ("another Mac's", |home| {
        home.write(".hyperme/writer", "other-mac");
    }),
];

/// Every field, the private ones too: they decide what is erased.
fn whole(plan: &Plan) -> Value {
    let Plan {
        words,
        page,
        gone,
        also_on,
        before,
        sources,
        waiting,
        stays,
        missing,
        short,
        seek,
        heard,
        forgot,
        struck,
        refused,
        cut,
    } = plan;
    let lines =
        |all: &[Stay]| -> Vec<Value> { all.iter().map(|s| json!([s.place, s.words])).collect() };
    json!({
        "words": words, "page": page, "gone": gone, "also_on": lines(also_on), "before": before,
        "sources": sources, "waiting": waiting, "stays": lines(stays), "missing": missing, "short": short,
        "seek": format!("{seek:?}"), "heard": heard, "forgot": forgot, "struck": struck, "refused": refused, "cut": cut,
    })
}

/// AC-8: for each fact of each folder, the whole plan or the reason to stop, as it was with everything in
/// memory (#1689), and what each look wrote in which file. Of each other folder, only the plans that are not as in
/// the first. `HYPERME_UPDATE_PLANS=1` writes it anew.
#[test]
fn the_plans_as_written() {
    let mut all = String::new();
    let mut first = BTreeMap::new();
    for (name, differs) in FOLDERS {
        writeln!(all, "## {name}\n").unwrap();
        let mut wrote = BTreeMap::<String, Vec<&str>>::new();
        for fact in FACTS {
            let home = hard();
            differs(&home);
            let was = home.all();
            let plan = match look(&mut home.folder(), &mut home.waits(), fact, NOW) {
                Ok(plan) => serde_json::to_string_pretty(&whole(&plan)).unwrap(),
                Err(stop) => stop.to_string(),
            };
            if first.get(fact) != Some(&plan) {
                writeln!(all, "# {fact}\n{plan}\n").unwrap();
            }
            first.entry(fact).or_insert(plan);
            let now = home.all();
            let gone = was.keys().filter(|at| !now.contains_key(*at));
            let mut files: Vec<_> = gone.map(|at| format!("{at}: gone")).collect();
            for (at, is) in now.iter().filter(|(at, is)| was.get(*at) != Some(is)) {
                let hash = print_of(is).map(|byte| format!("{byte:02x}")).concat();
                files.push(format!("{at}: {} bytes, {hash}", is.len()));
            }
            let files = files.join("\n").replace('\\', "/");
            wrote.entry(files).or_default().push(fact);
        }
        for (files, facts) in wrote {
            writeln!(all, "# looking for {} wrote\n{files}\n", facts.join(", ")).unwrap();
        }
    }
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/forgetting/plans.txt");
    if std::env::var_os("HYPERME_UPDATE_PLANS").is_some() {
        std::fs::write(&file, &all).unwrap();
    }
    let written = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(
        all == written.replace("\r\n", "\n"),
        "not as in plans.txt:\n{all}"
    );
}

/// R-18, R-151: after the yes, a page that cannot be read may have the words, unless the card saw words there
/// that stay. With a log that cannot be read, all is as the card said, and the log may have them: never nothing.
#[test]
fn what_cannot_be_read_after_the_yes() {
    let home = hard();
    let plan = look(&mut home.folder(), &mut home.waits(), "twopages00", NOW).unwrap();
    home.write("people/New.md", b"\xff\xfe");
    let has = |left: &Left, place: &str| left.has.iter().any(|stay| stay.place == place);
    let left = left_by(&home.folder(), &plan);
    assert!(left.may.contains(&"New".to_owned()) && !has(&left, "New"));
    assert_eq!(left.away, Vec::<String>::new());

    let ours = [LOG, WAITING, TEMPORARY];
    let page = plan.stays.iter().find(|s| !ours.contains(&&*s.place));
    let page = page.unwrap().place.clone();
    let paths = home.folder().pages().unwrap();
    let path = paths.iter().find(|path| file(path) == page).unwrap();
    home.write(path, b"\xff\xfe");
    let left = left_by(&home.folder(), &plan);
    assert!(has(&left, &page) && !left.may.contains(&page));

    // The log is not known to have them, when nothing of it was read before.
    let mut plan = plan;
    plan.stays.retain(|stay| stay.place != LOG);
    home.change(LOG_FILE, |log| format!("{{\"change\":1}}\n{log}"));
    let left = left_by(&home.folder(), &plan);
    assert!(left.may.contains(&LOG.to_owned()) && !has(&left, LOG));
    let said = plan.stays.iter().map(|stay| &*stay.place);
    for place in said {
        assert!(has(&left, place) || left.may.iter().any(|may| may == place));
    }
}

/// R-151: what waits and cannot be read, and a temporary file, may have the words. What waits and was read has
/// them, and is said once.
#[test]
fn known_and_not_known_are_apart() {
    let stay = |place: &str, words: &str| Stay {
        place: place.to_owned(),
        words: words.to_owned(),
    };
    let left = |stays: &[Stay]| {
        let mut left = Left::default();
        stays.iter().for_each(|stay| left.add(stay));
        let left = left.settled();
        let has = left.has.into_iter().map(|stay| stay.place);
        (has.collect::<Vec<_>>(), left.may)
    };
    let unread = stay(WAITING, UNREAD);
    let file = stay(TEMPORARY, "It may have these words.");
    let none = Vec::<String>::new();
    assert_eq!(
        left(&[unread.clone(), file]),
        (none.clone(), vec![WAITING.to_owned(), TEMPORARY.to_owned()])
    );
    let read = stay(WAITING, "Ana signs the offer");
    assert_eq!(left(&[unread, read]), (vec![WAITING.to_owned()], none));
}

/// What somebody else may do to the folder while it is looked at.
const MEANWHILE: [(&str, Differs); 7] = [
    ("a page edited", |home| {
        home.change(BEA, |text| text + "\nAna signs the Acme offer today.\n");
    }),
    ("the line of the fact edited", |home| {
        home.change(ANA, |text| {
            text.replace("outside", "at home")
                .replace("signs", "never signs")
        });
    }),
    ("a page that cannot be read any more", |home| {
        home.write(ACME, b"---\nid: acme\n---\n\xff\xfe");
    }),
    ("one more page", |home| {
        home.write(
            "people/New.md",
            page("new", "New", "Ana signs the Acme offer.\n"),
        );
    }),
    ("one page less", |home| {
        std::fs::remove_file(home.0.join("kb").join(BEA)).unwrap();
    }),
    ("a longer log", |home| {
        let more = json!({ "id": "c20", "at": "2026", "details": [
            { "fact": "twiceinlog", "said": "Ana signs the Acme offer", "source": source("mail30", "More") }] });
        home.change(LOG_FILE, |log| {
            format!("{log}{}\n", json!({ "change": more }))
        });
    }),
    ("a log as long, with other content", |home| {
        home.change(LOG_FILE, |log| {
            log.replace("blue it is", "Blue it is")
                .replace("by the sea", "by the lea")
        });
    }),
];

/// AC-8c: whatever changes between two of its passes, and whenever, a look gives the plan of the folder as
/// it is at the end, or says that it is changing. Never one made of both.
#[test]
fn changed_in_the_middle() {
    let (mut whole_ones, mut changing) = (0, 0);
    for (what, change) in MEANWHILE {
        for fact in [
            "twopages00",
            "again00002",
            "gone000000",
            "told000000",
            "nothing000",
        ] {
            for pass in 1..=10 {
                let home = hard();
                let mut between = |n| {
                    if n == pass {
                        change(&home);
                    }
                };
                let made = passes::look(
                    &mut home.folder(),
                    &mut home.waits(),
                    fact,
                    NOW,
                    &mut between,
                );
                if matches!(made, Err(Stop::Changing)) {
                    changing += 1;
                    continue;
                }
                // At the last moment, a page that was read already is as one that changes after the look.
                let text_only = pass == 10 || pass == 9 && !what.contains("log");
                if text_only && !what.contains("one ") {
                    continue;
                }
                let now = look(&mut home.folder(), &mut home.waits(), fact, NOW);
                assert_eq!(made, now, "{what}, {fact}, before pass {pass}");
                whole_ones += 1;
            }
        }
    }
    assert!(
        changing > 150 && whole_ones > 30,
        "{changing} and {whole_ones}"
    );
}

/// AC-8c, R-126: at the yes it is as any other change: nothing is erased, and the card is made again.
#[test]
fn a_changing_folder_at_the_yes() {
    let home = hard();
    let fact = "twopages00";
    let plan = look(&mut home.folder(), &mut home.waits(), fact, NOW).unwrap();
    let changing = as_it_was(Err(Stop::Changing), &plan);
    assert_eq!(changing, Err(Stop::Changed));
    // The last of them has nothing to do with this fact.
    for (what, change) in &MEANWHILE[..MEANWHILE.len() - 1] {
        let home = hard();
        change(&home);
        // A look writes what it finds deleted by hand. The yes is to write no more than that.
        let _ = look(&mut home.folder(), &mut home.waits(), fact, NOW);
        let was = home.all();
        let done = forget(&mut home.folder(), &mut home.waits(), &plan, NOW);
        assert!(done.is_err(), "{what}");
        let now = home.all();
        let other = now.iter().find(|(file, text)| was.get(*file) != Some(text));
        assert!(
            other.is_none() && now.len() == was.len(),
            "{what}: {:?}",
            other.map(|o| o.0)
        );
    }
}

/// R-18, R-151: what waits is said after the yes as the card said it, and a page only if it still has the words.
#[test]
fn what_waits_is_said_as_the_card_said_it() {
    let home = hard();
    let plan = look(&mut home.folder(), &mut home.waits(), "twopages00", NOW).unwrap();
    let read = |stay: &Stay| stay.place == WAITING && stay.words != UNREAD;
    assert!(plan.stays.iter().any(read));
    assert!(plan.stays.iter().any(|stay| stay.place == "Bea Lin"));
    home.write(BEA, page("bea", "Bea Lin", "Nothing of it.\n"));
    let left = left_by(&home.folder(), &plan);
    assert!(left.has.iter().any(|stay| stay.place == WAITING));
    assert!(!left.has.iter().any(|stay| stay.place == "Bea Lin"));
}

/// R-18, R-127: a page that had the words and cannot be read any more is said with what the card said of it,
/// and another that has lost them is not said for it.
#[test]
fn a_page_that_cannot_be_read_keeps_what_the_card_said_of_it() {
    let home = hard();
    let plan = look(&mut home.folder(), &mut home.waits(), "twopages00", NOW).unwrap();
    let of = |stays: &[Stay], place: &str| {
        let stays = stays.iter().filter(|stay| stay.place == place);
        stays.cloned().collect::<Vec<_>>()
    };
    let bea = of(&plan.stays, "Bea Lin");
    assert!(!bea.is_empty() && !of(&plan.stays, "Broken").is_empty());
    home.write(BEA, b"\xff\xfe");
    home.write(BROKEN, page("broken", "Broken", "Nothing of it.\n"));
    let left = left_by(&home.folder(), &plan);
    assert_eq!(of(&left.has, "Bea Lin"), bea);
    assert!(of(&left.has, "Broken").is_empty());
    assert!(!left.may.contains(&"Bea Lin".to_owned()));
}

/// R-18, R-127: a page that left the folder since is said only if the fact or its words were on it.
#[test]
fn a_page_that_left_is_said_if_the_fact_was_on_it() {
    let cases = [
        ("copyaway00", ANA, vec!["Ana Ruiz"]),
        ("gone000000", BEA, vec![]),
    ];
    for (fact, path, away) in cases {
        let home = hard();
        let plan = look(&mut home.folder(), &mut home.waits(), fact, NOW).unwrap();
        std::fs::remove_file(home.0.join("kb").join(path)).unwrap();
        assert_eq!(left_by(&home.folder(), &plan).away, away, "{fact}");
    }
}

/// AC-8b: the same words of another one, taken back before, are not forgotten with the fact, though a copy
/// of it is on that one's page.
#[test]
fn a_copy_on_a_page_does_not_make_its_facts_the_same_ones() {
    let tea = "likes green tea";
    let before = |id: &str, path: &str| {
        let home = Home::new();
        let none = Value::Null;
        let mine = on("now", tea, "mine000000");
        let copy = on("others", "[[Ana Ruiz]] likes green tea", "mine000000");
        let theirs = on("now", tea, "theirs0000");
        logs(
            &home,
            [
                json!({ "id": "c0", "edits": [edit(id, path, "theirs0000", none.clone(), theirs.clone())],
                    "details": [{ "fact": "theirs0000", "said": "Acme likes it green" }] }),
                json!({ "id": "u0", "undoes": "c0", "edits": [edit(id, path, "theirs0000", theirs, none.clone())] }),
                json!({ "id": "c1", "edits": [
                    edit("ana", ANA, "mine000000", none.clone(), mine),
                    edit("acme", ACME, "mine000000", none.clone(), copy),
                ] }),
            ],
        );
        let now = format!("## Now\n\n{}\n", line(tea, "mine000000"));
        home.write(ANA, page("ana", "Ana Ruiz", &now));
        let copy = line("[[Ana Ruiz]] likes green tea", "mine000000");
        let others = format!("## Now\n\n### From other pages\n\n{copy}\n");
        home.write(ACME, page("acme", "Acme", &others));
        let plan = look(&mut home.folder(), &mut home.waits(), "mine000000", NOW).unwrap();
        plan.forgot.before
    };
    assert_eq!(before("acme", ACME), Vec::<String>::new());
    assert_eq!(before("ana", ANA), ["theirs0000"]);
}
