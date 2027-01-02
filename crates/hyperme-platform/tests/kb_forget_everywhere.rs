//! Forget in all the places that hold a fact's words (spec 12, R-19, AC-8i and `forget.md`): what was
//! not chosen is untouched, and what was leaves no byte. All invented.

mod kb_home;

use std::cell::RefCell;

use hyperme_core::agent::label::Used;
use hyperme_core::config::Retention;
use hyperme_core::knowledge::remember::Told;
use hyperme_core::samples::{SampleFacts, Samples};
use hyperme_core::tasks::{NewTask, Source, TaskStore, TaskUpdate};
use hyperme_core::traits::History;
use hyperme_platform::forgetting::Stop;
use hyperme_platform::forgetting::everywhere::{Found, Item, Open, Places, Shown, forget, look};
use hyperme_platform::history::{
    ChatSettings, CommandOutcome, HistorySettings, MailRef, NewCommand, SqliteHistory,
};
use hyperme_platform::knowledge_store::KnowledgeStore;
use hyperme_platform::remembering::{Answer, Moment, tell, undo};
use hyperme_platform::sample_store::SampleStore;
use hyperme_platform::task_store::SqliteTaskStore;
use kb_home::{AT, Home, MIXED, TEXT, files, home, no_byte_of};
use serde_json::json;
use time::macros::{date, datetime};

const HEARD: &str = "remember that Ana Ruiz chose the red bicycle";
const FACT: &str = "chose the red bicycle";
const PAGE: &str = "people/Ana Ruiz.md";

fn at(at: &str) -> Moment<'_> {
    Moment {
        at,
        today: "2026-03-05",
    }
}

const NOW: &str = "2026-03-05T10:00:00.5Z";

/// The folder and, beside it, all the other places.
struct All {
    home: Home,
    history: SqliteHistory,
    samples: SampleStore,
    tasks: SqliteTaskStore,
    /// The last dictation, in the app's memory.
    last: Option<String>,
    /// What the last fact changed, for its Undo.
    changes: Vec<String>,
}

/// All the places, open to one at a time.
struct Desk<'a> {
    places: RefCell<Places<'a>>,
    history: RefCell<(&'a mut SqliteHistory, &'a mut Option<String>)>,
}

impl Open for Desk<'_> {
    fn places<T>(&self, work: impl FnOnce(&mut Places<'_>) -> T) -> Result<T, String> {
        Ok(work(&mut self.places.borrow_mut()))
    }

    fn history_and_last<T>(
        &self,
        work: impl FnOnce(&mut SqliteHistory, &mut Option<String>) -> T,
    ) -> Result<T, String> {
        let (history, last) = &mut *self.history.borrow_mut();
        Ok(work(history, last))
    }
}

impl All {
    fn new() -> Self {
        let home = home();
        let keep = Retention::Unlimited;
        let settings = HistorySettings {
            enabled: true,
            retention: keep,
            size_limit_bytes: 1 << 30,
        };
        let chat = ChatSettings {
            keep: true,
            retention: keep,
        };
        let history = SqliteHistory::open(&home.0.join("history"), settings, chat).unwrap();
        let samples = SampleStore::open(&home.0.join("samples")).unwrap();
        let tasks = SqliteTaskStore::open(&home.0.join("hyperme.sqlite3")).unwrap();
        Self {
            home,
            history,
            samples,
            tasks,
            last: None,
            changes: Vec::new(),
        }
    }

    /// "Hyper, remember …" as the app does it: the dictation, the fact and the command's row.
    fn remembers(&mut self, heard: &str, sentence: &str) -> (String, i64, i64) {
        self.remembers_at(heard, sentence, at("2026-03-05T09:00:00.5Z"))
    }

    fn remembers_at(&mut self, heard: &str, sentence: &str, now: Moment<'_>) -> (String, i64, i64) {
        let name = if heard.contains("Ana Ruiz") {
            "Ana Ruiz"
        } else {
            "Ana"
        };
        let answer = json!({"sentence": sentence, "sensitive": false,
            "about": {"said": name, "whole": name, "other": ""}});
        let told = Told::read(&answer, heard, datetime!(2026-03-05 0:00)).unwrap();
        let mut folder = self.home.folder();
        let saved = tell(&mut folder, &told, heard, now).unwrap();
        let Answer::Saved(saved) = saved else {
            panic!("it asked whose it is");
        };
        let spoken = self.dictated(&format!("Hyper, {heard}"));
        let command = self.command("remember", heard, sentence, Some(spoken));
        self.changes = saved.changes;
        (saved.fact, spoken, command)
    }

    fn dictated(&mut self, text: &str) -> i64 {
        let id = self.history.begin(Some("Notes")).unwrap();
        self.history.append(id, &[7; 160]).unwrap();
        self.history.done(id, text, text, Some("en")).unwrap();
        id
    }

    fn command(&mut self, tool: &str, said: &str, field: &str, spoken: Option<i64>) -> i64 {
        let command = NewCommand {
            history_id: spoken,
            said: Some(said.to_owned()),
            tool: tool.to_owned(),
            label: "Label".to_owned(),
            field: Some(field.to_owned()),
            fields: Some(json!({ "title": field }).to_string()),
            steps: Some(json!([format!("Did {field}")]).to_string()),
            class: "local".to_owned(),
            outcome: CommandOutcome::Done,
            link: Some(format!("https://example.com/{}", field.replace(' ', "-"))),
            undo: Some(json!({ "was": field }).to_string()),
            trace_key: None,
            retry_of: None,
            account: None,
        };
        self.history.log_command(command).unwrap()
    }

    fn asks(&mut self, question: &str, answer: &str) -> i64 {
        let spoken = self.dictated(question);
        let asked = self
            .history
            .ask_answered(None, question, Some(spoken), answer);
        asked.unwrap().1
    }

    async fn todo(&self, title: &str, source: Source) -> i64 {
        let task = NewTask {
            title: title.to_owned(),
            notes: None,
            day: None,
            due: None,
            source,
            blocked_by: Vec::new(),
            created_at: 5,
            arrived_day: date!(2026 - 03 - 05),
            check_date: false,
        };
        self.tasks.add(task).await.unwrap()
    }

    fn sample(&mut self, id: i64, text: &str) {
        let facts = SampleFacts {
            history_id: id,
            dictated_ms: 5,
            language: Some("en".to_owned()),
            transcript: Some(text.to_owned()),
            first_text: Some(text.to_owned()),
            ..SampleFacts::default()
        };
        self.samples.save(&facts, b"RIFF sound", text).unwrap();
    }

    fn look(&mut self, fact: &str) -> Shown {
        let desk = Desk {
            places: RefCell::new(Places {
                samples: &mut self.samples,
                tasks: &self.tasks,
            }),
            history: RefCell::new((&mut self.history, &mut self.last)),
        };
        let (folder, waits) = (&mut self.home.folder(), &mut self.home.store());
        look(folder, waits, &desk, fact, at(NOW)).unwrap()
    }

    fn forget(&mut self, shown: &Shown, chosen: &[Item]) -> Result<Vec<String>, Stop> {
        let desk = Desk {
            places: RefCell::new(Places {
                samples: &mut self.samples,
                tasks: &self.tasks,
            }),
            history: RefCell::new((&mut self.history, &mut self.last)),
        };
        let (folder, waits) = (&mut self.home.folder(), &mut self.home.store());
        forget(folder, waits, &desk, shown, chosen, at(NOW))
    }

    fn command_row(&self, id: i64) -> hyperme_platform::history::CommandRow {
        self.history.command(id, 0).unwrap().unwrap()
    }
}

fn items(shown: &Shown) -> Vec<Item> {
    shown.may_go.iter().map(|copy| copy.item.clone()).collect()
}

fn elsewhere(name: &str) -> Source {
    Source::Mirror {
        name: name.to_owned(),
        account: Some("work".to_owned()),
        reference: "7".to_owned(),
        url: None,
        untrusted: true,
    }
}

/// AC-8i: every place that has the words is offered with its date and words, and with all of it chosen
/// no file has a byte of them. What had other words is as it was.
#[tokio::test]
async fn all_of_it_chosen() {
    let mut all = All::new();
    let (fact, spoken, command) = all.remembers(HEARD, FACT);
    let note = all.dictated("As agreed, Ana chose the red bicycle.");
    let added = all.command("add_tasks", "pay for it", "Ana chose the red bicycle", None);
    let asked = all.asks("What did Ana pick?", "Ana chose the red bicycle.");
    let todo = all
        .todo("Pay: Ana chose the red bicycle", Source::HyperMe)
        .await;
    all.sample(note, "Ana chose the red bicycle");
    let other = all.dictated("Lee paints the fence green");
    let other_command = all.command("add_tasks", "add oat milk", "Buy oat milk", None);
    let other_question = all.asks("Is it raining?", "Not today.");
    let other_todo = all.todo("Buy oat milk", Source::HyperMe).await;
    all.sample(other, "Lee paints the fence green");

    let shown = all.look(&fact);
    let told: Vec<_> = shown.told.iter().map(|c| (&c.item, &c.words)).collect();
    assert_eq!(told, [(&Item::Command(command), &vec![HEARD.to_owned()])]);
    let sample = format!("en-h{note}");
    assert_eq!(
        items(&shown),
        [
            Item::Dictation(spoken),
            Item::Question(asked),
            Item::Command(added),
            Item::Dictation(note),
            Item::Todo(todo),
            Item::Sample(sample.clone()),
        ]
    );
    assert!(shown.may_go.iter().all(|c| c.at_ms.is_some()));
    assert_eq!(
        shown.may_go[1].words,
        ["Ana chose the red bicycle."],
        "only the line that has them"
    );
    assert!(shown.stays.is_empty() && shown.plan.stays.is_empty());

    assert!(all.forget(&shown, &items(&shown)).unwrap().is_empty());
    for words in ["red bicycle", "red-bicycle"] {
        no_byte_of(&all.home, words);
    }
    for gone in [
        format!("history/audio/{spoken}.wav"),
        format!("history/audio/{note}.wav"),
        format!("history/audio/q-{asked}.wav"),
        format!("samples/{sample}.wav"),
    ] {
        assert!(!all.home.0.join(&gone).exists(), "{gone}");
    }
    let row = all.command_row(command);
    assert_eq!(
        (&*row.label, row.outcome),
        ("Label", Some(CommandOutcome::Done))
    );
    assert!(row.said.is_none() && row.link.is_none() && !row.can_undo);

    assert!(all.history.item(other).unwrap().unwrap().has_audio);
    let row = all.command_row(other_command);
    assert_eq!(row.field.as_deref(), Some("Buy oat milk"));
    assert!(all.tasks.task(other_todo).await.unwrap().is_some());
    assert!(all.samples.has(other) && !all.samples.has(note));
    let kept = format!("history/audio/q-{other_question}.wav");
    assert!(all.home.0.join(kept).exists());
}

/// AC-8i: with nothing chosen, only the fact and the row of the command that told it go. The rest keeps
/// every byte.
#[tokio::test]
async fn none_of_it_chosen() {
    let mut all = All::new();
    let (fact, spoken, command) = all.remembers(HEARD, FACT);
    let asked = all.asks("What did Ana pick?", "Ana chose the red bicycle.");
    let added = all.command("add_tasks", "pay for it", "Ana chose the red bicycle", None);
    let todo = all.todo("Ana chose the red bicycle", Source::HyperMe).await;
    all.sample(spoken, "Ana chose the red bicycle");
    let kept = |all: &All| {
        let mut files = files(&all.home.0);
        files.retain(|path, _| path.contains("/samples/") || path.ends_with(".wav"));
        files
    };
    let before = kept(&all);

    let shown = all.look(&fact);
    all.forget(&shown, &[]).unwrap();
    assert!(!all.home.page(PAGE).contains(FACT));
    assert!(all.command_row(command).said.is_none());
    let row = all.command_row(added);
    assert_eq!(row.said.as_deref(), Some("pay for it"));
    assert_eq!(row.field.as_deref(), Some("Ana chose the red bicycle"));
    assert!(row.link.is_some() && row.can_undo);
    assert_eq!(kept(&all), before);
    let text = all.history.item(spoken).unwrap().unwrap().text;
    assert_eq!(text, Some(format!("Hyper, {HEARD}")));
    let question = all.history.search_threads(FACT, None, 10);
    assert_eq!(question.unwrap().len(), 1, "{asked}");
    let task = all.tasks.task(todo).await.unwrap().unwrap();
    assert_eq!(task.title, "Ana chose the red bicycle");
}

/// AC-8c for these places: anything that changed since the card, or something never shown, and
/// nothing goes.
#[tokio::test]
async fn nothing_goes_that_was_not_shown() {
    let mut all = All::new();
    let (fact, spoken, command) = all.remembers(HEARD, FACT);
    let other = all.dictated("Lee paints the fence green");
    let shown = all.look(&fact);
    all.forget(&shown, &[Item::Dictation(other)]).unwrap_err();

    // The same dictation with one more line, which was not on the card.
    let more = format!("Hyper, {HEARD}\nLee pays on Friday");
    all.history.replace_text(spoken, &more, Some("en")).unwrap();
    all.forget(&shown, &[Item::Dictation(spoken)]).unwrap_err();
    // A new place with the words.
    let shown = all.look(&fact);
    all.dictated("so Ana chose the red bicycle");
    all.forget(&shown, &[]).unwrap_err();

    assert!(all.home.page(PAGE).contains(FACT));
    assert_eq!(all.command_row(command).said.as_deref(), Some(HEARD));
    let text = all.history.item(spoken).unwrap().unwrap().text;
    assert_eq!(text, Some(more));
    assert!(all.history.item(other).unwrap().is_some());
}

/// AC-8c for these places: a line that was not on the card changes, and the item stays: the user did not
/// say yes to what it is now.
#[tokio::test]
async fn a_line_that_was_not_shown_counts() {
    let mut all = All::new();
    let (fact, ..) = all.remembers(HEARD, FACT);
    let note = all.dictated("As agreed, Ana chose the red bicycle.\nLee pays on Friday");
    let todo = all.todo("Ana chose the red bicycle", Source::HyperMe).await;
    let words = |shown: &Shown| -> Vec<_> {
        let all = shown.may_go.iter();
        all.map(|found| (found.item.clone(), found.words.clone()))
            .collect()
    };

    let shown = all.look(&fact);
    let more = "As agreed, Ana chose the red bicycle.\nLee pays on Monday";
    all.history.replace_text(note, more, Some("en")).unwrap();
    all.forget(&shown, &[Item::Dictation(note)]).unwrap_err();
    let next = all.look(&fact);
    assert_eq!(words(&next), words(&shown), "the card would look the same");
    let text = all.history.item(note).unwrap().unwrap().text;
    assert_eq!(text.as_deref(), Some(more));

    let change = TaskUpdate {
        notes: Some(Some("Call Lee first".to_owned())),
        ..TaskUpdate::default()
    };
    all.tasks.update(todo, change).await.unwrap();
    all.forget(&next, &[Item::Todo(todo)]).unwrap_err();
    assert_eq!(words(&all.look(&fact)), words(&next));
    assert!(all.tasks.task(todo).await.unwrap().is_some());
    assert!(all.home.page(PAGE).contains(FACT));
}

/// AC-8i: told, taken back and told again: both commands lose their words, and the dictations of both
/// are offered.
#[tokio::test]
async fn told_twice() {
    let mut all = All::new();
    let (_, first, one) = all.remembers(HEARD, FACT);
    let taken_back = at("2026-03-05T09:10:00.5Z");
    undo(&mut all.home.folder(), &all.changes, taken_back).unwrap();
    let (fact, second, two) = all.remembers_at(HEARD, FACT, at("2026-03-05T09:20:00.5Z"));
    let shown = all.look(&fact);
    assert_eq!(shown.plan.before, 1);
    let told: Vec<_> = shown.told.iter().map(|found| found.item.clone()).collect();
    assert_eq!(told, [Item::Command(one), Item::Command(two)]);
    let spoken = [Item::Dictation(first), Item::Dictation(second)];
    assert_eq!(items(&shown), spoken);
    all.forget(&shown, &spoken).unwrap();
    no_byte_of(&all.home, "red bicycle");
}

/// AC-8i: a fact of a mail was told by no command. One that has that mail's words is offered, not taken.
#[tokio::test]
async fn a_command_with_the_words_of_a_mail() {
    let mut all = All::new();
    let (asked, facts) = all.home.read(TEXT, &MIXED[..1]);
    let mut waits = all.home.store();
    waits.keep(&asked, &facts, "c1", AT).unwrap();
    waits.finish(&mut all.home.folder(), AT).unwrap();
    let command = all.command("remember", TEXT, "signs it", None);
    let shown = all.look("m100000000");
    assert!(shown.told.is_empty());
    assert_eq!(items(&shown), [Item::Command(command)]);
}

/// The card has every line of an item that holds the words, each once and as it was written.
#[tokio::test]
async fn all_the_lines_of_an_item() {
    let mut all = All::new();
    let (fact, ..) = all.remembers(HEARD, FACT);
    let (said, field) = (
        "Is it Ana chose the red bicycle?",
        "Ana chose the red bicycle",
    );
    let command = all.command("add_tasks", said, field, None);
    let shown = all.look(&fact);
    let found = |c: &&Found| c.item == Item::Command(command);
    let words = &shown.may_go.iter().find(found).unwrap().words;
    for line in [said, field] {
        assert_eq!(words.iter().filter(|w| *w == line).count(), 1, "{words:?}");
    }
    // Not the copy that a command is searched by, which has no capitals.
    assert!(words.iter().all(|w| w.contains("Ana")), "{words:?}");
}

/// R-6: a folder that another Mac writes is only read here, so nothing goes, in the other places either.
#[tokio::test]
async fn a_folder_of_another_mac() {
    let mut all = All::new();
    let (fact, spoken, command) = all.remembers(HEARD, FACT);
    let shown = all.look(&fact);
    let mut folder = KnowledgeStore::new(all.home.0.join("kb"), "other-mac");
    let desk = Desk {
        places: RefCell::new(Places {
            samples: &mut all.samples,
            tasks: &all.tasks,
        }),
        history: RefCell::new((&mut all.history, &mut all.last)),
    };
    let chosen = [Item::Dictation(spoken)];
    let waits = &mut all.home.store();
    forget(&mut folder, waits, &desk, &shown, &chosen, at(NOW)).unwrap_err();
    assert!(all.home.page(PAGE).contains(FACT));
    assert_eq!(all.command_row(command).said.as_deref(), Some(HEARD));
    assert!(all.history.item(spoken).unwrap().is_some());
}

/// AC-8h for these places: mail, calendar and a table that nobody listed are named, and not offered.
#[tokio::test]
async fn any_other_table_is_named() {
    let mut all = All::new();
    let (fact, spoken, _) = all.remembers(HEARD, FACT);
    let db = rusqlite::Connection::open(all.home.0.join("hyperme.sqlite3")).unwrap();
    db.execute_batch(
        "INSERT INTO events (account, id, title, starts_at, ends_at)
             VALUES ('work', 'e1', 'Ana chose the red bicycle: party', 5, 6);
         INSERT INTO mail_meta (account, id, subject, snippet, received_at, labels, to_answer)
             VALUES ('work', 'm1', 'News', 'Ana chose the red bicycle today', 5, '', 0);
         INSERT INTO meeting (id, started_ms, utc_offset_min, started_by, language, cleanup, title)
             VALUES ('m', 5, 0, 'menu', 'en', 'off', 'Ana chose the red bicycle: call');
         INSERT INTO meeting_turn (meeting, reading, position, side, start_ms, end_ms, language, raw)
             VALUES ('m', 1, 0, 'user', 0, 9, 'en', 'So Ana chose the red bicycle');
         CREATE TABLE later (id INTEGER PRIMARY KEY, words TEXT);
         INSERT INTO later (words) VALUES ('she chose the red bicycle');",
    )
    .unwrap();
    drop(db);
    let shown = all.look(&fact);
    assert_eq!(items(&shown), [Item::Dictation(spoken)]);
    let stays: Vec<_> = shown.stays.iter().map(|s| (&*s.place, &*s.words)).collect();
    assert_eq!(
        stays,
        [
            (
                "Your calendar, as HyperMe last read it",
                "Ana chose the red bicycle: party"
            ),
            ("HyperMe's own data", "she chose the red bicycle"),
            (
                "Your mail, as HyperMe last read it",
                "Ana chose the red bicycle today"
            ),
            (
                "A meeting, as long as the meeting is there",
                "Ana chose the red bicycle: call"
            ),
            (
                "A meeting, as long as the meeting is there",
                "So Ana chose the red bicycle"
            ),
        ]
    );
}

/// R-19: what comes back with the next sync is named and not offered.
#[tokio::test]
async fn a_to_do_from_elsewhere_is_named() {
    let mut all = All::new();
    let (fact, ..) = all.remembers(HEARD, FACT);
    let issue = all
        .todo("Ana chose the red bicycle", elsewhere("issues"))
        .await;
    let shown = all.look(&fact);
    assert!(!items(&shown).contains(&Item::Todo(issue)));
    let stays: Vec<_> = shown.stays.iter().map(|s| (&*s.place, &*s.words)).collect();
    let place = "A to-do that comes from GitHub, Linear or mail";
    assert_eq!(stays, [(place, "Ana chose the red bicycle")]);
}

/// AC-8h for these places: words too few to look for are found only where the fact was told, and a
/// dictation that took the id of a deleted one is not taken for it.
#[tokio::test]
async fn short_words() {
    let mut all = All::new();
    let (fact, spoken, command) = all.remembers("Ana paints", "paints");
    let other = all.dictated("Lee paints too");
    let shown = all.look(&fact);
    assert!(shown.plan.short);
    assert_eq!(items(&shown), [Item::Dictation(spoken)]);
    assert_eq!(shown.told[0].item, Item::Command(command));

    all.history.delete_item(other).unwrap();
    all.history.delete_item(spoken).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    assert_eq!(all.dictated("Lee sings"), spoken);
    let shown = all.look(&fact);
    assert_eq!(items(&shown), []);
    all.forget(&shown, &[]).unwrap();
    assert!(all.command_row(command).said.is_none());
}

/// A sample that a stop deleted in part is still offered, and goes.
#[tokio::test]
async fn half_a_sample() {
    let mut all = All::new();
    let (fact, spoken, _) = all.remembers(HEARD, FACT);
    all.sample(spoken, "Ana chose the red bicycle");
    std::fs::write(all.home.0.join("samples/samples.json"), "{}\n").unwrap();
    all.samples = SampleStore::open(&all.home.0.join("samples")).unwrap();
    let shown = all.look(&fact);
    assert!(items(&shown).contains(&Item::Sample(format!("en-h{spoken}"))));
    all.forget(&shown, &items(&shown)).unwrap();
    no_byte_of(&all.home, "red bicycle");
}

/// Something that cannot be deleted stops it before the fact goes: the same card can be made again, and
/// then it ends.
#[cfg(unix)]
#[tokio::test]
async fn what_cannot_be_deleted_keeps_the_fact() {
    use std::os::unix::fs::PermissionsExt;
    let mut all = All::new();
    let (fact, spoken, command) = all.remembers(HEARD, FACT);
    let audio = all.home.0.join("history/audio");
    let mode = |mode| {
        std::fs::set_permissions(&audio, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let shown = all.look(&fact);
    mode(0o500);
    let done = all.forget(&shown, &[Item::Dictation(spoken)]);
    mode(0o700);
    done.unwrap_err();
    assert!(all.home.page(PAGE).contains(FACT));
    assert_eq!(all.command_row(command).said.as_deref(), Some(HEARD));

    let shown = all.look(&fact);
    all.forget(&shown, &items(&shown)).unwrap();
    no_byte_of(&all.home, "red bicycle");
}

/// A place that cannot be read may hold the words, so nothing goes and the user is told which one it is.
#[cfg(unix)]
#[tokio::test]
async fn a_folder_that_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;
    let mut all = All::new();
    let (fact, spoken, command) = all.remembers(HEARD, FACT);
    all.sample(spoken, "Ana chose the red bicycle");
    let shown = all.look(&fact);
    let dir = all.home.0.join("samples");
    let mode = |mode| {
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    // Its files still open by name, but it does not say which there are.
    mode(0o300);
    let done = all.forget(&shown, &items(&shown));
    mode(0o700);
    let why = "Not forgotten: the ground truth folder cannot be read";
    assert_eq!(done.unwrap_err().to_string(), why);
    assert!(all.home.page(PAGE).contains(FACT));
    assert_eq!(all.command_row(command).said.as_deref(), Some(HEARD));
}

/// A sample whose sound could not be deleted is offered again, though the text that had the words is
/// gone, and so is a sound that a stop left with no text at all. A file of the user's is not.
#[tokio::test]
async fn a_sound_left_without_its_text() {
    let mut all = All::new();
    let (fact, spoken, _) = all.remembers(HEARD, FACT);
    all.sample(spoken, "they picked a red one");
    let name = format!("en-h{spoken}");
    let dir = all.home.0.join("samples");
    let gold = json!({ name.as_str(): FACT }).to_string();
    std::fs::write(dir.join("gold.json"), gold).unwrap();
    // A folder in its place cannot be deleted as a file.
    let sound = dir.join(format!("{name}.wav"));
    std::fs::remove_file(&sound).unwrap();
    std::fs::create_dir(&sound).unwrap();
    let sample = Item::Sample(name);
    let shown = all.look(&fact);
    assert!(items(&shown).contains(&sample));
    all.forget(&shown, std::slice::from_ref(&sample))
        .unwrap_err();
    assert!(all.home.page(PAGE).contains(FACT));

    std::fs::remove_dir(&sound).unwrap();
    let (alone, theirs) = (dir.join("es-h900.wav"), dir.join("holiday.wav"));
    let like_ours = dir.join("talk-h7.wav");
    for path in [&sound, &alone, &theirs, &like_ours] {
        std::fs::write(path, "RIFF sound").unwrap();
    }
    all.samples = SampleStore::open(&dir).unwrap();
    let shown = all.look(&fact);
    let left = shown.may_go.iter().filter(|found| {
        let words = found.words.iter();
        words.eq(["A recording whose text is gone"])
    });
    let left: Vec<_> = left.map(|found| found.item.clone()).collect();
    assert_eq!(left, [sample, Item::Sample("es-h900".to_owned())]);
    all.forget(&shown, &items(&shown)).unwrap();
    assert!(!sound.exists() && !alone.exists());
    assert!(theirs.exists() && like_ours.exists());
}

/// What a stop left half written in the samples' folder is named, also when the words begin a line.
#[tokio::test]
async fn a_half_written_file_is_named() {
    let mut all = All::new();
    let (fact, ..) = all.remembers(HEARD, FACT);
    let dir = all.home.0.join("samples");
    std::fs::create_dir_all(&dir).unwrap();
    let cut = r#"{"en-h7": "Decisions:\nChose the red bicycle\nand"#;
    std::fs::write(dir.join(".gold.json.abcdefghij.tmp"), cut).unwrap();
    std::fs::write(dir.join(".en-h7.wav.abcdefghij.tmp"), "RIFF").unwrap();
    let shown = all.look(&fact);
    let mut stays: Vec<_> = shown.stays.iter().map(|s| &*s.words).collect();
    stays.sort_unstable();
    let recording = "A recording that was not written whole";
    assert_eq!(stays, [recording, "Chose the red bicycle"]);

    // Versions up to 0.3.4 named theirs so. A folder of the user's stops nothing.
    std::fs::remove_file(dir.join(".en-h7.wav.abcdefghij.tmp")).unwrap();
    std::fs::write(dir.join("en-h8.wav.tmp"), "RIFF").unwrap();
    std::fs::create_dir(dir.join("theirs.tmp")).unwrap();
    let shown = all.look(&fact);
    assert!(shown.stays.iter().any(|s| s.words == recording));
}

/// AC-8i: an answer of the agent's that has the words only in what it used, or in HyperMe's note under it, is
/// shown with them.
#[tokio::test]
async fn what_is_under_an_answer() {
    let mut all = All::new();
    let (fact, ..) = all.remembers(HEARD, FACT);
    let history = &mut all.history;
    let used = Used {
        source: "google:personal".to_owned(),
        id: "e1".to_owned(),
        title: format!("Ana {FACT}"),
        when: "Tue 8 Dec, 13:00–14:00".to_owned(),
        starts: "Tue 8 Dec, 13:00".to_owned(),
        page: None,
    };
    let turns = [(&[used][..], None), (&[], Some(FACT))].map(|(used, note)| {
        let (thread, turn) = history.ask(None, "And today?", None).unwrap();
        history.mark_agent(thread).unwrap();
        let answered = history.agent_answered(turn, "Nothing.", "m", used, note);
        answered.unwrap();
        turn
    });
    let shown = all.look(&fact);
    for turn in turns {
        let of = |found: &&Found| found.item == Item::Question(turn);
        let found = shown.may_go.iter().find(of).unwrap();
        assert!(found.all.contains(FACT) && !found.all.contains("e1"));
    }
}

/// AC-8i: the words an agent's chat sent are kept one by one: a chat that sent one of these keeps none, and sends
/// no more, its searches counted as before; another chat keeps its own.
#[tokio::test]
async fn the_words_a_chat_sent() {
    let mut all = All::new();
    let heard = "remember that Ana Ruiz took the crimson velo";
    let (fact, ..) = all.remembers(heard, FACT);
    let words = |some: &[&str]| -> Vec<String> { some.iter().map(|&w| w.to_owned()).collect() };
    // One of the fact, one only in what was said, and one of neither.
    let [sent, said, other] = [["Bicycle"], ["crimson"], ["umbrella"]].map(|word| {
        let history = &mut all.history;
        let (thread, _) = history
            .ask_answered(None, "And today?", None, "No.")
            .unwrap();
        history.mark_agent(thread).unwrap();
        assert!(history.reserve_words(thread, &[], &words(&word)).unwrap());
        thread
    });
    let shown = all.look(&fact);
    all.forget(&shown, &[]).unwrap();
    let history = &mut all.history;
    for chat in [sent, said] {
        let left = history.stored(chat).unwrap();
        assert_eq!((left.words, left.searches), (None, Some(1)));
    }
    let more = words(&["lamp"]);
    for saw in [words(&[]), words(&["Bicycle"])] {
        assert!(!history.reserve_words(sent, &saw, &more).unwrap());
    }
    assert_eq!(
        history.stored(other).unwrap().words,
        Some(words(&["umbrella"]))
    );
}

/// One question of a chat goes alone: the others stay, and so does the chat's title, which is named.
#[tokio::test]
async fn one_question_of_a_chat() {
    let mut all = All::new();
    let (fact, ..) = all.remembers(HEARD, FACT);
    let history = &mut all.history;
    let first = history.ask_answered(None, "Who paints?", None, "Lee does.");
    let (thread, first) = first.unwrap();
    let answer = "Ana chose the red bicycle.";
    let second = history.ask_answered(Some(thread), "And Ana?", None, answer);
    let (_, second) = second.unwrap();
    let mail = MailRef {
        account: "google:personal".to_owned(),
        thread: "t1".to_owned(),
    };
    let title = "Robin: Ana chose the red bicycle";
    history.tie_mail(thread, &mail, title).unwrap();
    let shown = all.look(&fact);
    let named = shown.stays.iter().find(|s| s.words == title).unwrap();
    let place = "The title of a chat, as long as the chat is there";
    assert_eq!(named.place, place);
    all.forget(&shown, &[Item::Question(second)]).unwrap();
    let turns = all.history.turns(thread).unwrap();
    let turns: Vec<_> = turns.iter().map(|turn| turn.id).collect();
    assert_eq!(turns, [first]);
    let left = all.history.thread(thread).unwrap().unwrap();
    assert_eq!(left.title.as_deref(), Some(title));
}
