//! Connectors slice 8: inbox metadata on SQLite, table `mail_meta` (schema version 5), with the
//! mail pull run against it. Tests cite `specs/97-google-connectors/spec.md`, R-12, R-18, R-19,
//! AC-9 and AC-15.

use std::path::{Path, PathBuf};

use hyperme_core::config::Connectors;
use hyperme_core::connector_settings as cs;
use hyperme_core::connectors::AccountData;
use hyperme_core::people::Mailbox;
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{self, MailMeta, MailStore, SyncError, ToolCaller};
use hyperme_platform::task_store::SqliteTaskStore;
use serde_json::{Value, json};
use time::{Date, Duration, Month, Time, UtcDateTime, UtcOffset};

struct Plus1;

impl Zone for Plus1 {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

const BODY_MARKER: &str = "SYNTHETIC-BODY-THAT-MUST-NOT-BE-STORED";

/// The inbox search, with a body field in each thread that the pull must not keep.
struct FakeGmail;

impl ToolCaller for FakeGmail {
    async fn call(&self, _: &str, _: &str, _: Value) -> Result<Value, SyncError> {
        let thread = |id: &str, last: &str| {
            let labels: Vec<&str> = if last == "INBOX" {
                vec!["INBOX"]
            } else {
                vec!["INBOX", last]
            };
            json!({
                "id": id, "messageCount": 1, "messages": [{
                    "subject": format!("Subject {id}"), "sender": "sender@example.test",
                    "snippet": "a short snippet", "internalDate": "1795716000000",
                    "labelIds": labels, "plaintextBody": BODY_MARKER,
                }],
            })
        };
        Ok(json!({ "threads": [thread("t1", "INBOX"), thread("t2", "SENT")] }))
    }
}

fn temp_db(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("mail")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("hyperme.sqlite3")
}

fn now() -> UtcDateTime {
    UtcDateTime::new(
        Date::from_calendar_date(2026, Month::November, 27).unwrap(),
        Time::from_hms(8, 0, 0).unwrap(),
    )
}

/// R-18, AC-9, AC-15: a pull keeps metadata only, on disk no body; the count to answer and the
/// mirrored task come from the same file; retention clears it after 14 days; Disconnect
/// deletes the account's rows.
#[tokio::test]
async fn the_mail_pull_keeps_metadata_only() {
    let path = temp_db("pull");
    let store = SqliteTaskStore::open(&path).unwrap();
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    let pull = registry
        .get("google")
        .unwrap()
        .pulls
        .iter()
        .find(|p| p.into == "mail")
        .unwrap()
        .clone();
    let report = sync::pull_mail(
        &FakeGmail,
        &store,
        &store,
        "google:work",
        &pull,
        now(),
        &Plus1,
    )
    .await
    .unwrap();
    assert_eq!((report.threads, report.to_answer), (2, 1));
    assert_eq!(sync::threads_to_answer(&store, &[], now()).unwrap(), 1);
    let cached = store.all(Some("google:work")).unwrap();
    assert_eq!(cached.len(), 2);
    assert_eq!(cached[0].labels, ["INBOX"]);
    drop(store);

    // The whole data folder: the file and its WAL hold no body.
    for entry in std::fs::read_dir(path.parent().unwrap()).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        assert!(
            !bytes
                .windows(BODY_MARKER.len())
                .any(|w| w == BODY_MARKER.as_bytes()),
            "a body reached the disk"
        );
    }

    let store = SqliteTaskStore::open(&path).unwrap();
    assert_eq!(store.retain(now() + Duration::days(13)).unwrap(), 0);
    store.delete_account("google:work").unwrap();
    assert!(store.all(None).unwrap().is_empty());
    sync::pull_mail(
        &FakeGmail,
        &store,
        &store,
        "google:work",
        &pull,
        now(),
        &Plus1,
    )
    .await
    .unwrap();
    assert_eq!(store.retain(now() + Duration::days(15)).unwrap(), 2);
}

/// Issue #353, AC-2: a file from before the split (schema 9, one `sender` text) opens; every
/// thread is kept, its sender split into address and display name by the AC-1 rules.
#[test]
fn an_old_sender_column_migrates_into_address_and_name() {
    let path = temp_db("migrate_sender");
    drop(SqliteTaskStore::open(&path).unwrap());
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "ALTER TABLE task DROP COLUMN remind_at; ALTER TABLE task DROP COLUMN remind_local; ALTER TABLE events DROP COLUMN popups; ALTER TABLE events DROP COLUMN response; ALTER TABLE events DROP COLUMN kind; ALTER TABLE task DROP COLUMN closed_by_source; ALTER TABLE task DROP COLUMN source_untrusted;
         DROP TABLE event_people;
         DROP TABLE mail_meta;
         CREATE TABLE mail_meta (
            account     TEXT    NOT NULL,
            id          TEXT    NOT NULL,
            subject     TEXT    NOT NULL,
            sender      TEXT    NOT NULL,
            snippet     TEXT    NOT NULL,
            received_at INTEGER NOT NULL,
            labels      TEXT    NOT NULL,
            to_answer   INTEGER NOT NULL,
            PRIMARY KEY (account, id)
         ) WITHOUT ROWID;
         ALTER TABLE meeting DROP COLUMN asked_delete;
         PRAGMA user_version = 9;",
    )
    .unwrap();
    let senders = [
        ("t1", "Synthetic Sender <sender@example.test>"),
        ("t2", "\"Doe, Alex\" <alex.doe@example.test>"),
        ("t3", "<only@example.test>"),
        ("t4", " bare@example.test "),
        ("t5", "Just A Name"),
        ("t6", ""),
        ("t7", "Tab\tName\t<tab@example.test>\r\n"),
        ("t8", "\"John \\\"JJ\\\" Doe\" <jj@example.test>"),
        ("t9", "\"Ops <alerts>\" <ops@example.test>"),
    ];
    for (id, sender) in senders {
        db.execute(
            "INSERT INTO mail_meta VALUES ('google:work', ?1, 'Subject', ?2, 'snippet', 1795716000, 'INBOX', 1)",
            rusqlite::params![id, sender],
        )
        .unwrap();
    }
    drop(db);

    let store = SqliteTaskStore::open(&path).unwrap();
    let mut threads = store.all(None).unwrap();
    threads.sort_by(|a, b| a.id.cmp(&b.id));
    assert_eq!(threads.len(), senders.len(), "no thread lost");
    for (thread, (id, sender)) in threads.iter().zip(senders) {
        assert_eq!(thread.id, id);
        assert_eq!(thread.sender, Mailbox::parse(sender), "sender {sender:?}");
        assert_eq!(thread.labels, ["INBOX"]);
        assert!(thread.to_answer);
    }
    assert_eq!(threads[1].sender.name.as_deref(), Some("Doe, Alex"));
    assert_eq!(threads[7].sender.name.as_deref(), Some("John \"JJ\" Doe"));
    assert_eq!(
        threads[8].sender.address.as_deref(),
        Some("ops@example.test")
    );
}

/// Issue #353, AC-1: a stored sender comes back with its address and display name apart.
#[test]
fn a_sender_round_trips_as_address_and_name() {
    let store = SqliteTaskStore::open(&temp_db("sender_round_trip")).unwrap();
    let thread = |id: &str, sender: Mailbox| MailMeta {
        account: "google:work".to_owned(),
        id: id.to_owned(),
        subject: "Subject".to_owned(),
        sender,
        snippet: String::new(),
        received_at: now(),
        labels: Vec::new(),
        to_answer: false,
    };
    let threads = [
        thread(
            "t1",
            Mailbox {
                address: Some("sender@example.test".to_owned()),
                name: Some("Synthetic Sender".to_owned()),
            },
        ),
        thread(
            "t2",
            Mailbox {
                address: None,
                name: None,
            },
        ),
    ];
    store.upsert(&threads).unwrap();
    let mut back = store.all(None).unwrap();
    back.sort_by(|a, b| a.id.cmp(&b.id));
    assert_eq!(back, threads);
}

/// Spec 1049 5.6, AC-8: a thread hidden by the quick panel's Not now is kept with its last
/// message's time and mark (its sender and snippet, review of slice 3), across a reopen of the
/// file; hiding again replaces both, and ⌘Z removes it.
#[test]
fn not_now_keeps_the_hidden_thread_on_disk() {
    let path = temp_db("not_now");
    {
        let store = SqliteTaskStore::open(&path).unwrap();
        store.hide_mail("google:personal", "t1", 100, "a").unwrap();
        store.hide_mail("google:personal", "t2", 200, "b").unwrap();
        store.hide_mail("google:personal", "t1", 150, "c").unwrap();
    }
    let store = SqliteTaskStore::open(&path).unwrap();
    let mut hidden = store.hidden_mail().unwrap();
    hidden.sort();
    assert_eq!(
        hidden,
        [
            (
                "google:personal".to_owned(),
                "t1".to_owned(),
                150,
                "c".to_owned()
            ),
            (
                "google:personal".to_owned(),
                "t2".to_owned(),
                200,
                "b".to_owned()
            ),
        ]
    );
    store.unhide_mail("google:personal", "t1").unwrap();
    assert_eq!(
        store.hidden_mail().unwrap(),
        [(
            "google:personal".to_owned(),
            "t2".to_owned(),
            200,
            "b".to_owned()
        )]
    );
}
