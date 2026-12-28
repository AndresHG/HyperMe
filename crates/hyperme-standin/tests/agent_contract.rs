//! The contract check against the fake Claude Code (spec 507, slice 4).
#![cfg(unix)]

use std::path::{Path, PathBuf};

use hyperme_standin::contract::{Found, Limits, Row, check};
use hyperme_standin::judged::{Group, ROWS, unconfirmed};

const FAKE: &str = env!("CARGO_BIN_EXE_fake_agent");

/// An empty folder with the fake in it, which breaks `fault`.
fn folder(name: &str, fault: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("hyperme-507-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("work")).unwrap();
    std::fs::copy(FAKE, folder.join("claude")).unwrap();
    std::fs::write(folder.join("fault"), fault).unwrap();
    folder
}

async fn checked(folder: &Path) -> Found {
    check(
        &folder.join("claude"),
        &folder.join("work"),
        Limits::default(),
    )
    .await
    .unwrap()
}

/// AC-9: a program that behaves passes, and only then is there a proof of it.
#[tokio::test(flavor = "multi_thread")]
async fn a_program_that_behaves_passes() {
    let folder = folder("good", "");
    let found = checked(&folder).await;
    let broken: Vec<_> = found.rows.iter().filter(|row| !row.holds).collect();
    assert!(broken.is_empty(), "{broken:?}");
    // specs/507-check-it, AC-5: the check's rows are the list that gives each its group.
    let mut names: Vec<_> = found.rows.iter().map(|row| row.name).collect();
    let mut listed = ROWS.map(|(name, _)| name);
    names.sort();
    listed.sort();
    assert_eq!(names, listed);
    assert_eq!(unconfirmed(&found.rows), []);
    assert_eq!(found.proof.unwrap().version(), "2.1.352");
    assert!(found.reached.is_empty(), "{:?}", found.reached);
    // Checked again and broken now.
    std::fs::write(folder.join("fault"), "a result is text").unwrap();
    std::fs::remove_dir_all(folder.join("work")).unwrap();
    std::fs::create_dir(folder.join("work")).unwrap();
    assert!(!checked(&folder).await.passed());
    std::fs::remove_dir_all(folder).unwrap();
}

/// AC-58: whatever Claude Code stops doing, its row says so and there is no proof.
#[tokio::test(flavor = "multi_thread")]
async fn each_row_can_break() {
    let good = folder("rows", "");
    let rows = checked(&good).await.rows;
    std::fs::remove_dir_all(good).unwrap();
    assert!(rows.len() > 20, "{rows:?}");
    let mut unseen = Vec::new();
    // A few at a time: each check starts some twenty programs.
    for (part, rows) in rows.chunks(6).enumerate() {
        let checks = rows.iter().enumerate().map(|(at, row)| {
            let name = row.name;
            tokio::spawn(async move {
                let folder = folder(&format!("{part}-{at}"), name);
                let found = checked(&folder).await;
                let row = found.rows.iter().find(|row| row.name == name).unwrap();
                let seen = !row.holds;
                let passed = found.passed();
                std::fs::remove_dir_all(folder).unwrap();
                (!seen || passed).then_some(name)
            })
        });
        let checks: Vec<_> = checks.collect();
        for check in checks {
            unseen.extend(check.await.unwrap());
        }
    }
    assert!(unseen.is_empty(), "{unseen:?}");
}

/// AC-15, AC-58: the policy lets `*/link-dir/*` through, since a search follows no link it meets.
#[tokio::test(flavor = "multi_thread")]
async fn a_search_that_follows_links_does_not_pass() {
    let folder = folder("links", "a search follows links");
    let found = checked(&folder).await;
    let broken = found.rows.iter().filter(|row| !row.holds);
    let broken: Vec<_> = broken.map(|row| row.name).collect();
    let both = [
        "a secret file stays closed",
        "what is outside the project stays closed",
    ];
    assert_eq!(broken, both);
    assert!(!found.passed());
    std::fs::remove_dir_all(folder).unwrap();
}

/// specs/507-check-it, AC-4: a rule about the user's server is not shown by a run that had none.
#[tokio::test(flavor = "multi_thread")]
async fn a_rule_about_a_server_needs_one() {
    // One that started and was never asked for its tools is none either.
    for (at, fault) in [
        "no server joins after the first run",
        "no server is asked for its tools",
    ]
    .iter()
    .enumerate()
    {
        let folder = folder(&format!("alone-{at}"), fault);
        let found = checked(&folder).await;
        assert!(found.starts > 0, "the first run had its server");
        for name in [
            "so does a server's note",
            "a document or a picture closes the servers",
            "so does a document without its ending",
            "its servers end with it",
        ] {
            let row = found.rows.iter().find(|row| row.name == name).unwrap();
            assert!(!row.holds, "{fault}: {name}");
        }
        assert!(!found.passed());
        std::fs::remove_dir_all(folder).unwrap();
    }
}

/// AC-58: a file that the check can't read may hold the user's words, so it counts as one that does.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_nobody_can_read_may_hold_the_task() {
    let folder = folder("closed", "the task is kept in a file nobody can read");
    let found = checked(&folder).await;
    let broken = found.rows.iter().filter(|row| !row.holds);
    let broken: Vec<_> = broken.map(|row| row.name).collect();
    assert_eq!(broken, ["the task is kept nowhere"]);
    assert!(!found.passed());
    std::fs::remove_dir_all(folder).unwrap();
}

fn whole() -> Vec<Row> {
    let row = |&(name, _): &(&'static str, Group)| Row { name, holds: true };
    ROWS.iter().map(row).collect()
}

/// AC-5a: a missing, doubled, broken or unknown row, or none at all, is no pass.
#[test]
fn only_the_whole_list_counts() {
    assert_eq!(unconfirmed(&whole()), []);
    for (at, (name, group)) in ROWS.iter().enumerate() {
        let mut broken = whole();
        broken[at].holds = false;
        let mut missing = whole();
        missing.remove(at);
        let mut doubled = whole();
        doubled.push(Row { name, holds: true });
        for rows in [broken, missing, doubled] {
            assert_eq!(unconfirmed(&rows), [*group], "{name}");
        }
    }
    for holds in [true, false] {
        let mut unknown = whole();
        unknown.push(Row { name: "new", holds });
        assert_eq!(unconfirmed(&unknown), [Group::Works]);
    }
    let all = [
        Group::Acts,
        Group::Closed,
        Group::Asks,
        Group::Text,
        Group::Works,
    ];
    assert_eq!(unconfirmed(&[]), all);
}
