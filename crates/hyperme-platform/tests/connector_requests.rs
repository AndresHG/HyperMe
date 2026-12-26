//! Connectors slice 3: the request counter on SQLite, table `connector_requests` (schema
//! version 3). Tests cite `specs/97-google-connectors/spec.md`, R-20.

use std::path::{Path, PathBuf};

use hyperme_core::connectors::{AccountData, RequestLog, Usage};
use hyperme_platform::task_store::SqliteTaskStore;
use time::{Date, Month};

fn temp_db(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("connector_requests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("hyperme.sqlite3")
}

fn day() -> Date {
    Date::from_calendar_date(2026, Month::November, 27).unwrap()
}

/// R-20: calls and units add up per account, day and server, and survive reopening.
#[test]
fn requests_add_up_per_account_day_and_server_and_persist() {
    let path = temp_db("add_up");
    let store = SqliteTaskStore::open(&path).unwrap();
    assert_eq!(
        store.usage("google:personal", day(), "gmail").unwrap(),
        Usage::default()
    );
    store.record("google:personal", day(), "gmail", 10).unwrap();
    store.record("google:personal", day(), "gmail", 1).unwrap();
    store
        .record("google:personal", day(), "calendar", 1)
        .unwrap();
    store.record("google:work", day(), "gmail", 1).unwrap();
    store
        .record("google:personal", day().next_day().unwrap(), "gmail", 1)
        .unwrap();
    drop(store);

    let store = SqliteTaskStore::open(&path).unwrap();
    assert_eq!(
        store.usage("google:personal", day(), "gmail").unwrap(),
        Usage {
            calls: 2,
            units: 11
        }
    );
    assert_eq!(
        store
            .usage("google:personal", day(), "calendar")
            .unwrap()
            .calls,
        1
    );
    assert_eq!(store.usage("google:work", day(), "gmail").unwrap().calls, 1);
    assert_eq!(
        store
            .usage("google:personal", day().next_day().unwrap(), "gmail")
            .unwrap()
            .calls,
        1
    );
}

/// design.md, "Storage": a file from before the counter gains the table on open and keeps its
/// other data.
#[test]
fn an_older_file_gains_the_table() {
    let path = temp_db("older");
    drop(SqliteTaskStore::open(&path).unwrap());
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("DROP TABLE event_people; DROP TABLE connector_requests; DROP TABLE events; DROP TABLE mail_meta; DROP TABLE connector_sign_in; DROP TABLE connector_server_status; ALTER TABLE day_log DROP COLUMN seen_at; ALTER TABLE task DROP COLUMN remind_at; ALTER TABLE task DROP COLUMN remind_local; ALTER TABLE task DROP COLUMN closed_by_source; ALTER TABLE task DROP COLUMN source_untrusted; ALTER TABLE task DROP COLUMN check_date; ALTER TABLE meeting DROP COLUMN asked_delete; PRAGMA user_version = 2;")
        .unwrap();
    drop(db);

    let store = SqliteTaskStore::open(&path).unwrap();
    store.record("google:personal", day(), "gmail", 1).unwrap();
    assert_eq!(
        store
            .usage("google:personal", day(), "gmail")
            .unwrap()
            .calls,
        1
    );
}

/// R-12, AC-6: disconnecting an account deletes its rows and leaves the other accounts'.
#[test]
fn disconnect_deletes_only_that_accounts_rows() {
    let store = SqliteTaskStore::open(&temp_db("delete")).unwrap();
    store.record("google:work", day(), "gmail", 1).unwrap();
    store.record("google:work", day(), "calendar", 1).unwrap();
    store.record("google:personal", day(), "gmail", 1).unwrap();
    store.delete_account("google:work").unwrap();
    assert_eq!(
        store.usage("google:work", day(), "gmail").unwrap(),
        Usage::default()
    );
    assert_eq!(
        store.usage("google:work", day(), "calendar").unwrap(),
        Usage::default()
    );
    assert_eq!(
        store
            .usage("google:personal", day(), "gmail")
            .unwrap()
            .calls,
        1
    );
}

/// specs/97-google-connectors R-10, AC-4: the "Sign in again" mark survives a restart, is set
/// once (so the alert is raised once), clears on a new sign-in, and goes with Disconnect.
#[test]
fn the_sign_in_mark_is_kept_and_set_once() {
    use hyperme_core::health::AccountStatusStore;
    use time::UtcDateTime;

    let path = temp_db("sign_in");
    let store = SqliteTaskStore::open(&path).unwrap();
    let now = UtcDateTime::now();
    assert!(!store.sign_in_needed("google:work").unwrap());
    assert!(store.mark_sign_in_needed("google:work", now).unwrap());
    assert!(!store.mark_sign_in_needed("google:work", now).unwrap());
    drop(store);

    let store = SqliteTaskStore::open(&path).unwrap();
    assert!(store.sign_in_needed("google:work").unwrap());
    store.clear("google:work").unwrap();
    assert!(!store.sign_in_needed("google:work").unwrap());
    store.mark_sign_in_needed("google:work", now).unwrap();
    store.delete_account("google:work").unwrap();
    assert!(!store.sign_in_needed("google:work").unwrap());
}
