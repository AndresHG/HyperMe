//! The key-down script (`scripts/keydown-turns.sh`) refuses to run anything the app would not
//! count as a test copy, by a rule written again in shell. One table of paths
//! (`scripts/test-copy-paths.txt`) goes through both, so the two rules cannot drift apart
//! (issue 702, PR 773's verification).

use std::path::{Path, PathBuf};
use std::process::Command;

fn scripts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts")
}

/// Spec 671 AC-7's safety: every path of the table gets the same verdict from the app's own
/// `install::is_test_copy` and from the script's `--judge` (the rule alone; nothing launched).
#[test]
fn the_script_and_the_app_judge_test_copies_alike() {
    let table = std::fs::read_to_string(scripts().join("test-copy-paths.txt")).unwrap();
    let rows: Vec<(&str, &str)> = table
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| line.rsplit_once(' ').expect("a path and a verdict"))
        .collect();
    assert!(rows.len() >= 10, "{rows:?}");
    for (path, verdict) in rows {
        let app = if crate::install::is_test_copy(Path::new(path)) {
            "test-copy"
        } else {
            "installed"
        };
        assert_eq!(app, verdict, "the app on {path}");
        let out = Command::new("sh")
            .arg(scripts().join("keydown-turns.sh"))
            .args(["--judge", path])
            .output()
            .unwrap();
        assert!(out.status.success(), "{path}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            verdict,
            "the script on {path}"
        );
    }
}
