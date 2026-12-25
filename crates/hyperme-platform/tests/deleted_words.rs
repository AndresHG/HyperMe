//! What is deleted is overwritten in the files of the to-dos and of the dictionary (issue #1429).
//! All invented.

use std::path::{Path, PathBuf};

use hyperme_core::connectors::AccountData;
use hyperme_core::dictionary::Term;
use hyperme_core::people::Mailbox;
use hyperme_core::sync::{Event, EventStore, MailMeta, MailStore};
use hyperme_core::tasks::{NewTask, Source, TaskStore, TaskUpdate};
use hyperme_platform::dictionary_store::{self, DictionaryStore};
use hyperme_platform::task_store::SqliteTaskStore;
use time::{Date, Duration, Month, Time, UtcDateTime};

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("deleted_words")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Which of these words are in some file of the folder, a write-ahead log included.
fn found<'a>(dir: &Path, words: &[&'a str]) -> Vec<(String, &'a str)> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let bytes = std::fs::read(&path).unwrap();
        for word in words {
            if bytes
                .windows(word.len())
                .any(|there| there == word.as_bytes())
            {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                all.push((name, *word));
            }
        }
    }
    all
}

const NOTHING: Vec<(String, &str)> = Vec::new();

fn todo(title: &str, notes: &str) -> NewTask {
    NewTask {
        title: title.into(),
        notes: Some(notes.into()),
        day: None,
        due: None,
        source: Source::HyperMe,
        blocked_by: vec![],
        created_at: 0,
        arrived_day: Date::from_calendar_date(2026, Month::November, 25).unwrap(),
        check_date: false,
    }
}

fn nine() -> UtcDateTime {
    let day = Date::from_calendar_date(2026, Month::November, 27).unwrap();
    UtcDateTime::new(day, Time::from_hms(9, 0, 0).unwrap())
}

fn event(id: &str, title: &str, guest: &str) -> Event {
    Event {
        account: "google:work".into(),
        id: id.into(),
        calendar: None,
        title: title.into(),
        start: nine(),
        end: nine() + Duration::hours(1),
        all_day: false,
        url: None,
        status: None,
        organizer: None,
        attendees: vec![Mailbox {
            address: None,
            name: Some(guest.into()),
        }],
    }
}

fn mail(id: &str, subject: &str, snippet: &str) -> MailMeta {
    MailMeta {
        account: "google:work".into(),
        id: id.into(),
        subject: subject.into(),
        sender: Mailbox {
            address: None,
            name: Some("Synthetic Sender".into()),
        },
        snippet: snippet.into(),
        received_at: nine(),
        labels: Vec::new(),
        to_answer: false,
    }
}

/// A deleted to-do, and the words an edit took away, are in no file while the app still runs.
#[tokio::test]
async fn a_deleted_to_do_leaves_no_words() {
    let dir = temp_dir("to_do");
    let store = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
    let kept = store.add(todo("Water the plants", "twice")).await.unwrap();
    let gone = store
        .add(todo("Order the lanterns", &"by the harbour ".repeat(600)))
        .await
        .unwrap();
    assert_eq!(found(&dir, &["Order the lanterns"]).len(), 1);
    store.remove(gone).await.unwrap();
    assert_eq!(
        found(&dir, &["Order the lanterns", "by the harbour"]),
        NOTHING
    );

    let change = TaskUpdate {
        title: Some("Feed the cat".into()),
        ..TaskUpdate::default()
    };
    store.update(kept, change).await.unwrap();
    assert_eq!(found(&dir, &["Water the plants"]), NOTHING);
    assert_eq!(found(&dir, &["Feed the cat"]).len(), 1);
}

/// The same for an event the next sync no longer has, and for all that is kept of an account that
/// is disconnected.
#[test]
fn dropped_events_and_mail_leave_no_words() {
    let dir = temp_dir("account");
    let store = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
    let (from, to) = (nine() - Duration::DAY, nine() + Duration::DAY);
    let old = event("a", "Picnic on the hill", "Guest Example");
    store.replace("google:work", from, to, &[old]).unwrap();
    let new = event("b", "Lunch indoors", "Other Person");
    store.replace("google:work", from, to, &[new]).unwrap();
    assert_eq!(
        found(&dir, &["Picnic on the hill", "Guest Example"]),
        NOTHING
    );

    let first = mail("t1", "About the kites", "they fly high");
    store.upsert(&[first]).unwrap();
    store
        .upsert(&[mail("t1", "About the boats", "they float")])
        .unwrap();
    assert_eq!(found(&dir, &["About the kites", "they fly high"]), NOTHING);
    store.delete_account("google:work").unwrap();
    let gone = [
        "Lunch indoors",
        "Other Person",
        "About the boats",
        "they float",
    ];
    assert_eq!(found(&dir, &gone), NOTHING);
}

/// The same for a word of the dictionary, how it was heard, and a suggestion.
#[test]
fn a_deleted_dictionary_word_leaves_nothing() {
    let dir = temp_dir("dictionary");
    let mut store = DictionaryStore::open(&dir.join("dictionary.sqlite")).unwrap();
    let term = |written: &str, heard: &str| Term {
        written: written.into(),
        heard: vec![heard.into()],
    };
    let both = vec![term("Zubrowka", "sue brofka"), term("Kestrel", "kes trill")];
    store.save(both, dictionary_store::Source::Manual).unwrap();
    store
        .note_suggestion("Quillfern", "quill fan", None)
        .unwrap();
    assert_eq!(
        found(&dir, &["Zubrowka", "sue brofka", "quill fan"]).len(),
        3
    );
    let one = vec![term("Kestrel", "kes trill")];
    store.save(one, dictionary_store::Source::Manual).unwrap();
    store.drop_suggestion("Quillfern", "quill fan").unwrap();
    let gone = ["Zubrowka", "sue brofka", "Quillfern", "quill fan"];
    assert_eq!(found(&dir, &gone), NOTHING);
    assert_eq!(found(&dir, &["Kestrel"]).len(), 1);
}
