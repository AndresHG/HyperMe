//! T-8 (docs/plans/2026-12-10-test-system.md), on every pull request on macOS: Tauri's own
//! updater, with this app's updater settings (`tauri.conf.json`), installs an update only when its
//! signature is the trusted key's and names the announced version, and refuses one signed with
//! another key, one with no signature, one signed for another version and one signed for none
//! (`requireSignedVersion`), leaving the installed bundle as it was. The costly failure: an update
//! accepted with a wrong or missing signature.
//!
//! The stand-in bundle and its signatures are in `tests/fixtures/update/`, made with keys that
//! were thrown away at once: only their public halves are kept. The bundle is swapped in a
//! temporary folder; nothing is started. The same driver runs on a hosted runner against the real
//! candidate and the previous release (`examples/update_swap.rs`, `scripts/update-test.sh`).
#![cfg(target_os = "macos")]

#[path = "update/drive.rs"]
mod drive;

use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/update")
}

/// A stand-in HyperMe.app at version `version` in a fresh temporary folder.
fn installed(name: &str, version: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("hyperme-update-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let bundle = root.join("HyperMe.app");
    std::fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
    std::fs::write(
        bundle.join("Contents/Info.plist"),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict>\
             <key>CFBundleExecutable</key><string>hyperme</string>\
             <key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>\n"
        ),
    )
    .unwrap();
    std::fs::write(bundle.join("Contents/MacOS/hyperme"), "#!/bin/sh\nexit 0\n").unwrap();
    (root, bundle)
}

fn version_of(bundle: &Path) -> String {
    plist::Value::from_file(bundle.join("Contents/Info.plist"))
        .unwrap()
        .as_dictionary()
        .unwrap()
        .get("CFBundleShortVersionString")
        .unwrap()
        .as_string()
        .unwrap()
        .to_owned()
}

fn pubkey(case: &str) -> String {
    let own = fixtures().join(case).join("trusted.key.pub");
    let file = if own.exists() {
        own
    } else {
        fixtures().join("trusted.key.pub")
    };
    std::fs::read_to_string(file).unwrap().trim().to_owned()
}

/// Runs one served case against a stand-in at 1.0.0; the result and the bundle's version after.
fn run(case: &str) -> (Result<String, String>, String) {
    let (root, bundle) = installed(case, "1.0.0");
    let endpoint = drive::serve(&fixtures().join(case), "9.0.0").unwrap();
    let result =
        tauri::async_runtime::block_on(drive::update(&bundle, &endpoint, &pubkey(case), "1.0.0"));
    let after = version_of(&bundle);
    let _ = std::fs::remove_dir_all(root);
    (result, after)
}

/// The update signed by the trusted key for the announced version is found, verified and swapped
/// in: the installed bundle is now 9.0.0.
#[test]
fn a_right_signature_installs() {
    let (result, after) = run("right");
    assert_eq!(result, Ok("9.0.0".to_owned()));
    assert_eq!(after, "9.0.0");
}

/// The costly case: each wrong signature is refused for its signature, before anything is
/// replaced; the installed bundle stays 1.0.0.
#[test]
fn a_wrong_or_missing_signature_is_refused() {
    for case in ["wrong-key", "no-signature", "other-version", "unversioned"] {
        let (result, after) = run(case);
        let why = result.expect_err(case);
        assert!(drive::refused_for_signature(&why), "{case}: {why}");
        assert_eq!(after, "1.0.0", "{case} replaced the bundle");
    }
}

/// An installed copy already at the announced version finds no update, so nothing is fetched;
/// and that failure, about no signature, is not taken for a refusal of one (the run's
/// `refused-*` checks pass only on a signature refusal).
#[test]
fn the_same_version_is_no_update() {
    let (root, bundle) = installed("same", "9.0.0");
    let endpoint = drive::serve(&fixtures().join("right"), "9.0.0").unwrap();
    let result = tauri::async_runtime::block_on(drive::update(
        &bundle,
        &endpoint,
        &pubkey("right"),
        "9.0.0",
    ));
    let _ = std::fs::remove_dir_all(root);
    assert_eq!(result, Err("check: no update found".to_owned()));
    assert!(!drive::refused_for_signature(&result.unwrap_err()));
    // Nor is an install that failed for another reason, such as a download that was not there.
    assert!(!drive::refused_for_signature(
        "install: Download request failed with status: 404 Not Found"
    ));
}
