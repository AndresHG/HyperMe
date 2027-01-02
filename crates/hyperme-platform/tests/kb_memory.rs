//! What the Knowledge page, a click on it and Forget need in memory at once, with 10,000 facts (#1689). The
//! memory they free is not given back to macOS at once, so the most at once is what a person's Mac keeps
//! counting for HyperMe. Alone in its file, and one test at a time: they all count in the same process.

mod kb_home;
mod kb_mac;

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use hyperme_core::knowledge::change::{From, SourceKind};
use hyperme_core::knowledge::fact::Fact;
use hyperme_core::knowledge::intake::{Checked, Why as Waits};
use hyperme_core::knowledge::link::Name;
use hyperme_core::knowledge::remember::Told;
use hyperme_platform::forgetting::card::{self, End};
use hyperme_platform::forgetting::everywhere::{Open, Places};
use hyperme_platform::history::SqliteHistory;
use hyperme_platform::knowledge_page::{Did, Do, Held, Page, Seen, act, take_back, view};
use hyperme_platform::sample_store::SampleStore;
use hyperme_platform::task_store::SqliteTaskStore;
use kb_mac::{MINUTE, Mac, mac};
use serde_json::{Value, json};

struct Counted;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static MOST: AtomicUsize = AtomicUsize::new(0);

fn grew(by: usize) {
    let live = LIVE.fetch_add(by, Relaxed) + by;
    MOST.fetch_max(live, Relaxed);
}

// It only counts, and hands every call to the system's own.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        grew(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(at, layout) }
    }
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // Both are there while it is copied.
        grew(size);
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.realloc(at, layout, size) }
    }
}
#[global_allocator]
static COUNTED: Counted = Counted;

/// Held by the test that counts.
static ONE: Mutex<()> = Mutex::new(());

/// The most at once over what there was before, in KB. It says the time too, which no test holds.
fn most<T>(what: &str, work: impl FnOnce() -> T) -> (usize, T) {
    let before = LIVE.load(Relaxed);
    MOST.store(before, Relaxed);
    let start = std::time::Instant::now();
    let made = work();
    let took = start.elapsed().as_millis();
    let most = (MOST.load(Relaxed) - before) / 1024;
    println!("{what}: {most} KB at once, {took} ms");
    (most, made)
}

const PAGES: usize = 200;
const EACH: usize = 50;

fn id(page: usize, n: usize) -> String {
    format!("f{page:0>4}{n:0>5}")
}

/// 200 people with 50 facts each, as they would be after some use: sources, links with their copy on the
/// other page, one fact in ten that ended another, twenty that do not agree, and one that was forgotten and
/// is still on two pages: its own and the one it links to.
fn world(mac: &Mac) {
    let root = mac.0.home.0.join("kb");
    let mut pages: Vec<_> = (0..PAGES).map(|_| [const { String::new() }; 3]).collect();
    let mut log = String::new();
    for read in 0..PAGES {
        let (mut details, mut edits) = (Vec::new(), Vec::new());
        for n in 0..EACH {
            // What is read at once is of five people.
            let page = (read + n / 10 * 37) % PAGES;
            let (fact, other) = (id(page, n), (page + n) % PAGES);
            let past = n % 10 == 1;
            let words = format!("told [[Person {other}]] about thing {n} of the work they do");
            pages[page][usize::from(past)] += &format!("- {words} (2026-03-01) ^{fact}\n");
            if other != page {
                pages[other][2] += &format!("- [[Person {page}]] {words} (2026-03-01) ^{fact}\n");
            }
            let line =
                |section: &str| json!({ "section": section, "line": format!("- {words} ^{fact}") });
            let edit = |from: Value, to: Value| {
                json!({ "page": format!("p{page}"), "path": format!("people/Person {page}.md"),
                    "fact": fact, "from": from, "to": to })
            };
            if n % 10 == 2 {
                let mut ended = edit(line("now"), line("history"));
                ended["fact"] = json!(id(page, n - 1));
                edits.push(ended);
            }
            edits.push(edit(Value::Null, line("now")));
            let against = (n == 5 && page.is_multiple_of(10)).then(|| id(page, 6));
            details.push(json!({
                "fact": fact, "said": format!("they said {n} about the work that {page} does"), "against": against,
                "links": [{ "said": format!("Person {other}"), "page": format!("p{other}"), "how": "plain", "why": "the whole name" }],
                "source": { "read": format!("r{read}"), "kind": "question", "id": format!("{read}"), "piece": "1",
                    "title": format!("Chat {read}"), "day": "2026-03-01" },
            }));
        }
        let change = json!({ "id": format!("c{read}"), "at": "2026-03-01T10:00:00Z", "edits": edits, "details": details });
        writeln!(
            log,
            "{}\n{}",
            json!({ "change": change }),
            json!({ "done": change["id"], "left": [] })
        )
        .unwrap();
    }
    let forgot = json!({ "fact": id(3, 3), "lines": [] });
    let change = json!({ "id": "forgets", "at": "2026-03-01T10:00:00Z", "forgot": forgot });
    writeln!(
        log,
        "{}\n{}",
        json!({ "change": change }),
        json!({ "done": "forgets", "left": [] })
    )
    .unwrap();
    std::fs::write(root.join(".hyperme/log.jsonl"), log).unwrap();
    std::fs::write(root.join(".hyperme/writer"), "this-mac").unwrap();
    for (n, [now, past, others]) in pages.iter().enumerate() {
        let text = format!(
            "---\nid: p{n}\ntype: person\n---\n# Person {n}\n\n## Now\n\n{now}\n### From other pages\n\n{others}\n## History\n\n{past}"
        );
        std::fs::write(root.join(format!("people/Person {n}.md")), text).unwrap();
    }
}

/// One fact that waits for a yes on each of so many pages.
fn waiting(mac: &Mac, pages: usize) {
    drop(mac.0.home.store());
    let db = rusqlite::Connection::open(mac.0.home.0.join("knowledge.sqlite3")).unwrap();
    for page in 0..pages {
        let about = format!("Person {page}");
        let fact = Checked {
            told: Told {
                about: Some(Name {
                    said: about.clone(),
                    whole: Some(about.clone()),
                    ..Name::default()
                }),
                names: Vec::new(),
                fact: Fact {
                    words: "starts on Monday".into(),
                    ..Fact::default()
                },
                search: Vec::new(),
            },
            quote: format!("{about} starts on Monday"),
            from: From {
                read: "later".into(),
                kind: SourceKind::Question,
                id: "1".into(),
                piece: "1".into(),
                title: "Chat 1".into(),
                day: "2026-03-02".into(),
            },
            matters: 1,
            home: Some(format!("p{page}")),
            ends: None,
            against: None,
            waits: vec![Waits::ShowFirst],
        };
        let row = (
            format!("w{page:0>9}"),
            serde_json::to_string(&fact).unwrap(),
        );
        let put = "INSERT INTO fact (id, read, change, body) VALUES (?1, 'later', NULL, ?2)";
        db.execute(put, row).unwrap();
    }
}

fn clicks(mac: &Mac, held: &mut Held, page: &Page, at: usize) -> Did {
    let row = &page.learned[at].row;
    let seen = Seen {
        fact: row.fact.clone(),
        words: row.words.clone(),
        page: Some(row.page.1.clone()),
        ends: None,
        against: None,
    };
    act(mac, held, &seen, &Do::Wrong).unwrap()
}

/// #1689, AC-2 (AC-32): 1 MB at most.
#[test]
fn a_small_reading() {
    let _one = ONE.lock();
    let (mac, mut held) = (mac(), Held::default());
    world(&mac);
    let (_, page) = most("the first look", || view(&mac, "", 250, false).unwrap());
    assert_eq!((page.learned.len(), page.more), (250, true));
    assert_eq!((page.disagree.len(), page.not_gone.len()), (20, 2));
    let mut all = vec![
        most("50 rows", || view(&mac, "", 50, false).unwrap()).0,
        most("250 rows", || view(&mac, "", 250, false).unwrap()).0,
        most("a search", || view(&mac, "thing 7", 50, false).unwrap()).0,
    ];
    mac.later(MINUTE);
    // Under Now, and not among the newest 50.
    let at = (200..250)
        .find(|at| page.learned[*at].row.state == hyperme_platform::learned::State::Current);
    let (wrong, did) = most("Wrong", || clicks(&mac, &mut held, &page, at.unwrap()));
    mac.later(MINUTE);
    let (back, _) = most("its Undo", || {
        take_back(&mac, &mut held, did.undo.unwrap()).unwrap()
    });
    all.extend([wrong, back]);
    waiting(&mac, 150);
    let (kb, page) = most("50 rows, with 150 pages where one waits", || {
        view(&mac, "", 50, false).unwrap()
    });
    assert_eq!(page.waiting.len(), 150);
    all.push(kb);

    // Lines deleted by hand: a page emptied, another one gone, and then all of it looked at again.
    let people = mac.0.home.0.join("kb/people");
    let emptied = std::fs::read_to_string(people.join("Person 7.md")).unwrap();
    let (head, _) = emptied.split_once("## Now").unwrap();
    std::fs::write(people.join("Person 7.md"), format!("{head}## Now\n")).unwrap();
    std::fs::remove_file(people.join("Person 8.md")).unwrap();
    mac.later(MINUTE);
    let (kb, page) = most("50 lines deleted by hand", || {
        view(&mac, "", 50, false).unwrap()
    });
    all.push(kb);
    assert_eq!((page.gone, page.missing.len()), (EACH, 1));
    let (kb, page) = most("those alone", || view(&mac, "", 250, true).unwrap());
    all.push(kb);
    assert_eq!(page.learned.len(), EACH);
    assert!(all.iter().all(|kb| *kb < 1024), "{all:?} KB");
}

/// Forget's other places, with nothing in them.
impl Open for Mac {
    fn places<T>(&self, work: impl FnOnce(&mut Places<'_>) -> T) -> Result<T, String> {
        let root = &self.0.home.0;
        let mut samples = SampleStore::open(&root.join("samples")).unwrap();
        let tasks = SqliteTaskStore::open(&root.join("hyperme.sqlite3")).unwrap();
        Ok(work(&mut Places {
            samples: &mut samples,
            tasks: &tasks,
        }))
    }
    fn history_and_last<T>(
        &self,
        work: impl FnOnce(&mut SqliteHistory, &mut Option<String>) -> T,
    ) -> Result<T, String> {
        Ok(work(&mut self.0.history.lock().unwrap(), &mut None))
    }
}

impl card::App for Mac {
    fn in_the_way(&self) -> Option<&'static str> {
        None
    }
    fn deep_projects(&self) -> bool {
        false
    }
    type Quiet = ();
    fn no_answers(&self) -> Option<()> {
        Some(())
    }
}

/// The same words of the same one, saved before under another id and taken back.
fn taken_back(mac: &Mac, page: usize, n: usize) {
    let words = format!(
        "told [[Person {}]] about thing {n} of the work they do",
        page + n
    );
    let line = json!({ "section": "now", "line": format!("- {words} ^f99990000{n}") });
    let log = mac.0.home.0.join("kb/.hyperme/log.jsonl");
    let mut text = std::fs::read_to_string(&log).unwrap();
    for (change, from, to) in [
        ("before", Value::Null, line.clone()),
        ("undone", line, Value::Null),
    ] {
        let edit = json!({ "page": format!("p{page}"), "path": format!("people/Person {page}.md"),
            "fact": format!("f99990000{n}"), "from": from, "to": to });
        let made = json!({ "id": change, "at": "2026-03-01T11:00:00Z", "edits": [edit] });
        let done = json!({ "done": change, "left": [] });
        writeln!(text, "{}\n{done}", json!({ "change": made })).unwrap();
    }
    std::fs::write(log, text).unwrap();
}

/// #1689 (AC-32): Forget's card, its yes and the page after it, 1 MB at most each. Of a fact at home on its
/// page, of one whose line the user deleted, and of one that was saved before and taken back.
#[test]
fn a_small_forget() {
    let _one = ONE.lock();
    let (mac, mut held) = (mac(), Held::default());
    world(&mac);
    taken_back(&mac, 6, 7);
    let page = mac.0.home.0.join("kb/people/Person 5.md");
    let text = std::fs::read_to_string(&page).unwrap();
    let gone = format!("^{}", id(5, 7));
    let kept = text.lines().filter(|line| !line.ends_with(&gone));
    std::fs::write(&page, kept.collect::<Vec<_>>().join("\n") + "\n").unwrap();
    assert_eq!(view(&mac, "", 50, false).unwrap().gone, 1);

    let mut all = Vec::new();
    for (what, at) in [("at home", 4), ("gone", 5), ("saved before", 6)] {
        mac.later(MINUTE);
        let fact = id(at, 7);
        let (kb, card) = most(&format!("{what}: the card"), || {
            card::open(&mac, &mut held, &fact).unwrap()
        });
        all.push(kb);
        assert!(card.words.contains("about thing 7"));
        mac.later(MINUTE);
        let (kb, end) = most(&format!("{what}: its yes"), || {
            card::yes(&mac, &mut held, card.number, &[]).unwrap()
        });
        all.push(kb);
        assert!(matches!(end, End::Forgotten), "{what}");
        mac.later(MINUTE);
        let (kb, _) = most(&format!("{what}: the page after it"), || {
            view(&mac, "", 50, false).unwrap()
        });
        all.push(kb);
        let log = std::fs::read_to_string(mac.0.home.0.join("kb/.hyperme/log.jsonl")).unwrap();
        assert!(!log.contains(&format!("about thing 7 of the work they do ^{fact}")));
    }
    assert!(all.iter().all(|kb| *kb < 1024), "{all:?} KB");
}
