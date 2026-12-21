//! T-8 (docs/plans/2026-12-10-test-system.md), on every pull request, Linux and macOS: the data
//! folder each published version made on a hosted runner (AC-1, `scripts/update-test.sh
//! fixture`, `.github/workflows/upgrade-fixtures.yml`) still opens with the current storage code,
//! keeping every row, setting and connector entry, with its saved jobs rebuilt from code (AC-2).
//! The costly failure: an update that loses or corrupts the user's dictations, to-dos, settings
//! or connector entries, or keeps a saved job the new code no longer builds (PR 739).
//!
//! The fixtures are made by the job, never by hand and never on a person's Mac: a published
//! build would open that person's data folder and keychain (finding A4 of the plan).

#[path = "upgrade/check.rs"]
mod check;

use std::path::{Path, PathBuf};

fn upgrade() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/upgrade")
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The versions CHANGELOG.md lists as released (`## [x.y.z] - YYYY-MM-DD`): a version still
/// being written (`- not yet released`) and trial builds are left out.
fn released() -> Vec<String> {
    released_in(&std::fs::read_to_string(repository().join("CHANGELOG.md")).unwrap())
}

fn released_in(changelog: &str) -> Vec<String> {
    let dated = |rest: &str| {
        let date = rest.trim_start().strip_prefix("- ").unwrap_or("");
        let parts: Vec<&str> = date.trim().split('-').collect();
        parts.len() == 3
            && [4, 2, 2]
                .iter()
                .zip(&parts)
                .all(|(n, p)| p.len() == *n && p.parse::<u32>().is_ok())
    };
    changelog
        .lines()
        .filter_map(|l| l.strip_prefix("## ["))
        .filter_map(|l| l.split_once(']'))
        .filter(|(v, rest)| {
            dated(rest) && !v.contains('-') && v.split('.').all(|p| p.parse::<u32>().is_ok())
        })
        .map(|(v, _)| v.to_owned())
        .collect()
}

/// AC-1: a version is released once its heading has a date; one still being written is not, so
/// it needs no fixture yet (master's 0.3.1 heading once broke this).
#[test]
fn only_dated_versions_are_released() {
    let changelog = "## [Unreleased]\n## [0.3.1] - not yet released\n## [0.3.0] - 2026-12-09\n\
                     ## [0.1.0-alpha.1] - 2026-11-27\n## [0.1.0] - 2026-12-03\n";
    assert_eq!(released_in(changelog), ["0.3.0", "0.1.0"]);
}

/// A copy of version `v`'s fixture in a temporary folder of its own, named for `what`.
fn pristine(v: &str, what: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("hyperme-upgrade-{v}-{what}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    check::copy_folder(&upgrade().join(format!("data-{v}")), &dir).unwrap();
    dir
}

/// AC-1: every released version has its fixture, made by the job (its `made-<v>.txt` names the
/// run), with the fill it was made from; and no fixture names a version that was never released.
#[test]
fn every_release_has_a_fixture() {
    let versions = released();
    assert!(
        versions.len() >= 3 && versions.iter().any(|v| v == "0.1.0"),
        "{versions:?}"
    );
    for v in &versions {
        let data = upgrade().join(format!("data-{v}"));
        assert!(data.join("config.toml").is_file(), "no fixture for {v}");
        assert!(!check::databases(&data).is_empty(), "{v}: no database");
        // Settled by the job: every row is in the database file itself, and nothing opened it
        // since (a -wal or -shm here means a test wrote beside the committed fixture).
        for file in walk_files(&data) {
            let name = file.to_string_lossy();
            assert!(
                !name.ends_with("-wal") && !name.ends_with("-shm"),
                "{v}: {name} beside the fixture's databases"
            );
        }
        let made = std::fs::read_to_string(upgrade().join(format!("made-{v}.txt")))
            .unwrap_or_else(|_| panic!("no made-{v}.txt"));
        assert!(
            made.contains("/actions/runs/") && made.contains("macos"),
            "{v} was not made by the job on a hosted Mac: {made}"
        );
        assert!(upgrade().join(format!("fill/{v}/settings.txt")).is_file());
    }
    for entry in std::fs::read_dir(upgrade()).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        if let Some(v) = name.strip_prefix("data-") {
            assert!(versions.iter().any(|r| r == v), "data-{v} is not a release");
        }
    }
}

/// AC-2, the costly case: each version's folder, copied, opens with the current stores (their
/// migrations run), and after that every table, column and row is still there value for value,
/// every invented setting and connector entry is in the config the current code parses, and the
/// saved jobs load and are rebuilt from this code.
#[test]
fn each_version_opens() {
    for v in released() {
        // Both sides are copies: SQLite writes -shm and -wal files beside any database it
        // opens, even read-only, and the committed folder must stay as the job made it.
        let before = pristine(&v, "before");
        let scratch = pristine(&v, "after");
        let mut kept = check::Kept::default();
        let result = check::made_at(&before)
            .and_then(|at| check::open_stores(&scratch, at))
            .and_then(|()| check::rows_kept(&before, &scratch, &[], &mut kept))
            .and_then(|()| {
                check::settings_kept(&upgrade().join(format!("fill/{v}")), &scratch, &mut kept)
            })
            .and_then(|()| check::jobs_rebuilt(&scratch, &mut kept));
        let _ = std::fs::remove_dir_all(&before);
        let _ = std::fs::remove_dir_all(&scratch);
        if let Err(why) = result {
            panic!("{v}: {why}");
        }
        assert!(
            kept.rows > 0 && kept.settings > 0 && kept.accounts > 0 && kept.jobs > 0,
            "{v}: a check found nothing to hold: {kept:?}"
        );
    }
}

/// Issue 1183: the check opens each fixture at the time it was made, so retention runs as it
/// would for a user updating then, and the date the test runs changes nothing. The same fixture
/// opened 31 days later, as the wall clock did on 21 December 2026, loses rows to the 30-day
/// retention: the check sees it, so retention is really running.
#[test]
fn fixtures_open_at_their_own_time() {
    const DAY_MS: i64 = 24 * 60 * 60 * 1000;
    let mut lost_later = Vec::new();
    for v in released() {
        let before = pristine(&v, "time-before");
        let at = check::made_at(&before).unwrap();
        // Made between the first fixture (0.1.0, December 2026) and now.
        assert!(at > 1_795_000_000_000, "{v}: made at {at}");
        let mut outcome = Vec::new();
        for (what, now) in [("then", at), ("later", at + 31 * DAY_MS)] {
            let scratch = pristine(&v, &format!("time-{what}"));
            let mut kept = check::Kept::default();
            let result = check::open_stores(&scratch, now)
                .and_then(|()| check::rows_kept(&before, &scratch, &[], &mut kept));
            let _ = std::fs::remove_dir_all(&scratch);
            outcome.push(result);
        }
        let _ = std::fs::remove_dir_all(&before);
        if let Err(why) = &outcome[0] {
            panic!("{v} at its own time: {why}");
        }
        if outcome[1].is_err() {
            lost_later.push(v);
        }
    }
    assert!(
        lost_later.iter().any(|v| v == "0.3.3"),
        "no fixture lost rows 31 days on: {lost_later:?}"
    );
}

/// AC-2, the checker itself: a dropped column, a lost row, a changed setting and a lost connector
/// entry each turn it red (faults 3, 4 and 18 of the plan's audit have this shape).
#[test]
fn the_check_sees_a_loss() {
    let v = released().pop().unwrap();
    let fixture = pristine(&v, "loss-before");
    let fill = upgrade().join(format!("fill/{v}"));
    let scratch = |what: &str| pristine(&v, &format!("loss-{what}"));
    let sql = |dir: &Path, statement: &str| {
        rusqlite::Connection::open(dir.join(check::TASKS))
            .unwrap()
            .execute_batch(statement)
            .unwrap();
    };
    let mut kept = check::Kept::default();

    let dropped = scratch("column");
    sql(&dropped, "ALTER TABLE task DROP COLUMN title;");
    let why = check::rows_kept(&fixture, &dropped, &[], &mut kept).unwrap_err();
    assert!(why.contains("task lost column"), "{why}");

    let lost = scratch("row");
    sql(
        &lost,
        "DELETE FROM task WHERE rowid = (SELECT max(rowid) FROM task);",
    );
    let why = check::rows_kept(&fixture, &lost, &[], &mut kept).unwrap_err();
    assert!(why.contains("a row of task is gone"), "{why}");

    let setting = scratch("setting");
    let config = setting.join("config.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    std::fs::write(
        &config,
        text.replace("min_hold_ms = 333", "min_hold_ms = 250"),
    )
    .unwrap();
    let why = check::settings_kept(&fill, &setting, &mut kept).unwrap_err();
    assert!(why.contains("dictation.min_hold_ms"), "{why}");

    let account = scratch("account");
    let config = account.join("config.toml");
    let text = std::fs::read_to_string(&config).unwrap();
    std::fs::write(
        &config,
        text.replace("label = \"work\"", "label = \"other\""),
    )
    .unwrap();
    let why = check::settings_kept(&fill, &account, &mut kept).unwrap_err();
    assert!(why.contains("connector entry"), "{why}");

    for dir in [fixture, dropped, lost, setting, account] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// AC-3, the checker: checking a folder changes nothing it judges. On the oldest release's folder,
/// which no candidate migrated, every check leaves each store at the schema it found, so a check
/// run twice (or the runner's `migrated` question after it) sees what the candidate left.
#[test]
fn the_check_changes_no_folder() {
    let v = released().pop().unwrap();
    let before = pristine(&v, "unchanged-before");
    let after = pristine(&v, "unchanged-after");
    let schema = |dir: &Path| -> Vec<i64> {
        [check::TASKS, check::DICTIONARY]
            .iter()
            .map(|db| {
                rusqlite::Connection::open_with_flags(
                    dir.join(db),
                    rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
                )
                .unwrap()
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .unwrap()
            })
            .collect()
    };
    let found = schema(&after);
    let mut kept = check::Kept::default();
    let _ = check::rows_kept(&before, &after, &[], &mut kept);
    let _ = check::settings_kept(&upgrade().join(format!("fill/{v}")), &after, &mut kept);
    let _ = check::jobs_rebuilt(&after, &mut kept);
    assert!(kept.jobs > 0, "{v}: the saved jobs were not read: {kept:?}");
    assert_eq!(
        schema(&after),
        found,
        "{v}: a check migrated the folder it checks"
    );
    for dir in [before, after] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// AC-2: connector tokens and provider keys live in the keychain, not the data folder, so an
/// update keeps them only if it reads them under the names every published version wrote:
/// provider keys in service "HyperMe", account "HyperMe keys" (one item since 0.1.0; older items
/// of one key each are moved into it when read, `keychain.rs`); connector tokens in service
/// "ai.hyperme.connector", account "<connector>:<label>" (v0.1.0 to v0.3.0,
/// `app/src-tauri/src/connectors.rs` and `crates/hyperme-providers/src/setup.rs`). The app's own
/// test `connectors::tests` holds the service; this holds the names the stores use.
#[test]
fn keychain_names_are_kept() {
    // Read from each tag's source when the fixtures were made (#930); a release that changes
    // them must add a migration and a row here.
    // The keychain store is macOS code; Linux holds the connector names below.
    #[cfg(target_os = "macos")]
    {
        assert_eq!(hyperme_platform::keychain::KEYS_ACCOUNT, "HyperMe keys");
        assert_eq!(
            hyperme_platform::keychain::KeychainStore::default().service(),
            "HyperMe"
        );
    }
    let connectors =
        std::fs::read_to_string(repository().join("app/src-tauri/src/connectors.rs")).unwrap();
    assert!(
        connectors.contains("const KEYCHAIN_SERVICE: &str = \"ai.hyperme.connector\";"),
        "the connector tokens' keychain service changed"
    );
    let setup = std::fs::read_to_string(repository().join("crates/hyperme-providers/src/setup.rs"))
        .unwrap();
    assert!(
        setup.contains("let account = format!(\"{}:{label}\", connector.id);")
            && connectors.contains("format!(\"{connector}:{label}\")"),
        "the connector tokens' keychain account changed from <connector>:<label>"
    );
}

fn walk_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk_files(&path));
        } else {
            out.push(path);
        }
    }
    out
}
