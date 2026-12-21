//! T-8 AC-3 (docs/plans/2026-12-10-test-system.md): after the candidate, installed by Tauri's
//! updater over the previous release, has run on the previous release's data folder, checks that
//! folder against the one the previous release left: every row, setting, connector entry and
//! saved job kept (`tests/upgrade/check.rs`, the same checks as `upgrade_fixtures.rs`), and each
//! database migrated by the candidate itself to the schema this code makes. Run by
//! `scripts/update-test.sh run` on a hosted runner.
//!
//!   upgrade_check <folder before> <folder after> <fill folder>
//!
//! Prints one line per check and a last line with the counts; exits 1 on any loss.

#[path = "../tests/upgrade/check.rs"]
mod check;

use std::path::{Path, PathBuf};

/// Columns the app may change on its own in its first seconds, with why. None so far: a run that
/// shows one adds it here with its reason, never by loosening the whole check.
const VOLATILE: &[(&str, &str, &str)] = &[];

fn user_version(db: &Path) -> Result<i64, String> {
    rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|c| c.query_row("PRAGMA user_version", [], |r| r.get(0)))
        .map_err(|e| format!("{}: {e}", db.display()))
}

/// Each database the stores version is at the version this code's stores make: the candidate
/// opened it and ran its migrations, rather than leaving it as the previous release wrote it
/// (which would make "every row kept" trivially true).
fn migrated(after: &Path) -> Result<(), String> {
    let scratch =
        std::env::temp_dir().join(format!("hyperme-upgrade-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    check::copy_folder(after, &scratch).map_err(|e| e.to_string())?;
    // At the folder's own time, as the tests open fixtures (issue 1183).
    let opened = check::made_at(after).and_then(|at| check::open_stores(&scratch, at));
    let mut behind = Vec::new();
    for rel in [check::TASKS, check::DICTIONARY] {
        let (a, s) = (after.join(rel), scratch.join(rel));
        if a.exists() && opened.is_ok() {
            let (have, want) = (user_version(&a)?, user_version(&s)?);
            if have != want {
                behind.push(format!("{rel} is at schema {have}, this code makes {want}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    opened?;
    if behind.is_empty() {
        Ok(())
    } else {
        Err(behind.join("; "))
    }
}

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [before, after, fill] = args.as_slice() else {
        eprintln!("usage: upgrade_check <folder before> <folder after> <fill folder>");
        std::process::exit(2);
    };
    let mut kept = check::Kept::default();
    let mut red = false;
    for (name, result) in [
        ("migrated by the candidate", migrated(after)),
        ("rows", check::rows_kept(before, after, VOLATILE, &mut kept)),
        ("settings", check::settings_kept(fill, after, &mut kept)),
        ("saved jobs", check::jobs_rebuilt(after, &mut kept)),
    ] {
        match result {
            Ok(()) => println!("ok {name}"),
            Err(why) => {
                red = true;
                println!("not ok {name}: {why}");
            }
        }
    }
    let line = format!(
        "{} databases, {} tables, {} rows, {} settings, {} connector entries, {} jobs",
        kept.databases, kept.tables, kept.rows, kept.settings, kept.accounts, kept.jobs
    );
    if red {
        println!("lost data: {line}");
        std::process::exit(1);
    }
    println!("kept {line}");
}
