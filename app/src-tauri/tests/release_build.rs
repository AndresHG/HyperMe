//! The installed app must serve its embedded pages. Since the pages moved to Vite (spec 257),
//! tauri.conf.json has a `devUrl`, and a build without the `custom-protocol` feature loads that
//! Vite server instead: with none running, every window was white. The first V0.1 install,
//! built by scripts/bundle-macos.sh with plain cargo, opened a white Home (28 November 2026).

use std::path::Path;

fn read(relative: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(relative)).unwrap()
}

#[test]
fn the_bundle_script_builds_with_the_embedded_pages() {
    let script = read("scripts/bundle-macos.sh");
    let builds: Vec<&str> = script
        .lines()
        .filter(|line| !line.trim_start().starts_with('#') && line.contains("cargo build"))
        .collect();
    assert!(
        !builds.is_empty(),
        "bundle-macos.sh no longer runs cargo build"
    );
    for line in builds {
        assert!(
            line.contains("--features custom-protocol"),
            "bundle-macos.sh builds without the custom-protocol feature, so the app would load \
             the Vite dev server and show white windows: {line}"
        );
    }
}

#[test]
fn the_custom_protocol_feature_turns_on_tauris() {
    let manifest = read("app/src-tauri/Cargo.toml");
    assert!(
        manifest.contains(r#"custom-protocol = ["tauri/custom-protocol"]"#),
        "app/src-tauri/Cargo.toml lost its custom-protocol feature"
    );
}

/// The Info.plist bundle-macos.sh would write, with `args` and `HOME` set to `home`.
fn plist(home: &Path, args: &[&str]) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::process::Command::new("sh")
        .arg(root.join("scripts/bundle-macos.sh"))
        .arg("--print-plist")
        .args(args)
        .env("HOME", home)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// #140: only the installed app (or a release, which asks with --register-scheme) declares
/// `hyperme://`. A test bundle built into a temporary folder must not, or Launch Services could
/// send the owner's links to that copy instead of ~/Applications/HyperMe.app.
#[test]
fn only_the_installed_or_released_app_registers_the_url_scheme() {
    let home = std::env::temp_dir().join("hyperme-bundle-plist-test");
    let scheme = "<string>hyperme</string>";

    let installed = plist(&home, &[]);
    assert!(installed.contains("CFBundleURLTypes") && installed.contains(scheme));
    let explicit = home.join("Applications");
    let installed = plist(&home, &["--dest", explicit.to_str().unwrap()]);
    assert!(installed.contains("CFBundleURLTypes"), "{installed}");

    let test_copy = plist(&home, &["--dest", "/tmp/somewhere"]);
    assert!(
        test_copy.contains("<key>CFBundleIdentifier</key>"),
        "{test_copy}"
    );
    assert!(!test_copy.contains("CFBundleURLTypes"), "{test_copy}");

    let release = plist(&home, &["--dest", "/tmp/somewhere", "--register-scheme"]);
    assert!(release.contains("CFBundleURLTypes") && release.contains(scheme));
}

/// #140: the release script asks for the scheme, since it bundles into a temporary folder.
#[test]
fn the_release_script_registers_the_url_scheme() {
    let script = read("scripts/release-macos.sh");
    let calls: Vec<&str> = script
        .lines()
        .filter(|l| l.trim_start().starts_with("scripts/bundle-macos.sh"))
        .collect();
    assert!(!calls.is_empty());
    for call in calls {
        assert!(call.contains("--register-scheme"), "{call}");
    }
}

/// The feature names a `--features` argument on `line` asks for, whole: a feature such as
/// `trigger` is not `rig`.
fn features(line: &str) -> impl Iterator<Item = &str> {
    line.split("--features")
        .skip(1)
        .filter_map(|rest| rest.split_whitespace().next())
        .flat_map(|list| list.trim_matches(['"', '\'']).split(','))
        .map(|feature| feature.rsplit('/').next().unwrap_or(feature))
}

#[test]
fn release_features_are_read_whole() {
    let line = "cargo build --features custom-protocol,trigger,hyperme-platform/replay";
    let found: Vec<&str> = features(line).collect();
    assert_eq!(found, ["custom-protocol", "trigger", "replay"]);
}

/// Spec 671 AC-6, R-7: a release holds no rig code. The feature tree of the build the release
/// scripts make names neither `replay` (the replay microphone) nor `rig`, and neither script
/// asks for them. With the feature off, `microphone::replay` and `microphone::clips` are not
/// compiled at all (`cfg(any(test, feature = "replay"))`). Nor is the end-to-end driver
/// (`tauri-plugin-wdio`, slice 7) among its crates. Nor the stand-in Google connector, nor
/// rmcp's server half (spec 975, AC-17).
#[test]
fn no_rig_in_a_release() {
    for script in ["scripts/bundle-macos.sh", "scripts/release-macos.sh"] {
        for line in read(script)
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && line.contains("--features"))
        {
            assert!(
                !features(line).any(|f| f == "replay" || f == "rig"),
                "{script} builds a release with a test feature: {line}"
            );
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::process::Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "tree",
            "--locked",
            "--target",
            "all",
            "-p",
            "hyperme-app",
            "-e",
            "features",
            "--features",
            "custom-protocol",
            // Inverted: every feature of the platform crate that is on, and what turns it on, on
            // every target (the app depends on it only on macOS).
            "-i",
            "hyperme-platform",
            "--prefix",
            "none",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let tree = String::from_utf8(out.stdout).unwrap();
    // A feature known to be there is found, so an empty or failed listing cannot pass.
    assert!(
        tree.contains(r#"hyperme-app feature "custom-protocol""#),
        "the release feature tree of hyperme-platform does not show the app's custom-protocol \
         feature, so it was not read; stdout: {tree:?}; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    for line in tree.lines() {
        assert!(
            !line.contains(r#"feature "replay""#) && !line.contains(r#"feature "rig""#),
            "the release feature tree has a test feature: {line}"
        );
    }
    // Slice 7: the end-to-end driver's plugins are not in a release's crates on any target.
    let out = std::process::Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "tree",
            "--locked",
            "--target",
            "all",
            "-p",
            "hyperme-app",
            "-e",
            "normal",
            "--features",
            "custom-protocol",
            "--prefix",
            "none",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let tree = String::from_utf8(out.stdout).unwrap();
    assert!(
        tree.lines().any(|line| line.starts_with("tauri v")),
        "the release crate tree does not show tauri, so it was not read; stdout: {tree:?}"
    );
    for line in tree.lines() {
        assert!(
            !line.starts_with("tauri-plugin-wdio"),
            "the release crate tree has the end-to-end driver: {line}"
        );
        // Spec 975 AC-17: nor the stand-in Google connector.
        assert!(
            !line.starts_with("hyperme-standin"),
            "the release crate tree has the stand-in: {line}"
        );
    }
    // Spec 975 AC-17 (R-18): rmcp is in a release as a client only; its server half, which the
    // stand-in uses, is not turned on by anything a release builds.
    let out = std::process::Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "tree",
            "--locked",
            "--target",
            "all",
            "-p",
            "hyperme-app",
            // Normal edges only: the stand-in is a dev-dependency of the tests, which turn
            // rmcp's server on in a test build, never in a release.
            "-e",
            "normal,features",
            "--features",
            "custom-protocol",
            "-i",
            "rmcp",
            "--prefix",
            "none",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let tree = String::from_utf8(out.stdout).unwrap();
    assert!(
        tree.contains(r#"rmcp feature "client""#),
        "the release feature tree of rmcp does not show its client feature, so it was not read; \
         stdout: {tree:?}"
    );
    for line in tree.lines() {
        assert!(
            !line.contains(r#"rmcp feature "server""#)
                && !line.contains(r#"rmcp feature "transport-streamable-http-server"#)
                && !line.starts_with("hyperme-standin"),
            "the release feature tree has rmcp's server or the stand-in: {line}"
        );
    }
}

/// Spec 671 AC-6 for slice 1b (issue 753): `hyperme-quality`'s `input-delay` feature turns the
/// replay microphone on. A workspace-wide build (`cargo build --release` at the root) unifies
/// the features of every member, so if that feature, or any member's normal dependency on
/// `replay`, were on by default, the app built that way would hold the replay microphone. The
/// feature tree of such a build, without dev-dependencies (tests turn `replay` on, and are no
/// release), names no `replay` and no `rig`.
#[test]
fn no_replay_in_a_workspace_build() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::process::Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "tree",
            "--locked",
            "--workspace",
            "--target",
            "all",
            "-e",
            "features,normal,build",
            "-i",
            "hyperme-platform",
            "--prefix",
            "none",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let tree = String::from_utf8(out.stdout).unwrap();
    // The harness is in the build, so an empty or failed listing cannot pass.
    assert!(
        tree.contains(r#"hyperme-quality feature "default""#),
        "the workspace feature tree of hyperme-platform does not show hyperme-quality, so it was \
         not read; stdout: {tree:?}; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    for line in tree.lines() {
        assert!(
            !line.contains(r#"feature "replay""#) && !line.contains(r#"feature "rig""#),
            "a workspace build turns on a test feature: {line}"
        );
    }
}

/// Every `.rs` file under `dir`, recursively.
fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Spec 1192 AC-13 (slice 0b (a), spec 671 AC-6): the test-only variables of the clip design are
/// named only in `src/rig.rs`, which only the `rig` feature compiles (`main.rs`, `mod rig`), so a
/// release build has neither. A match anywhere else under `src/` fails. `HYPERME_STAGE` must be
/// found there, so a renamed file or constant cannot pass by finding nothing.
/// `HYPERME_RIG_HOLD_SETTLED` does not exist yet (it lands with slice 3); it is checked the same
/// way, and only its absence elsewhere is required.
/// This is half of the proof: [`no_rig_in_a_release`] is the other, that no release script or
/// release feature tree turns the `rig` feature on, so `src/rig.rs` is never compiled into one.
#[test]
fn rig_variables_are_not_in_a_release_build() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let rig = src.join("rig.rs");
    assert!(
        read("app/src-tauri/src/main.rs")
            .contains("#[cfg(all(target_os = \"macos\", feature = \"rig\"))]\nmod rig;"),
        "src/rig.rs is no longer compiled only with the rig feature"
    );
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    for name in ["HYPERME_STAGE", "HYPERME_RIG_HOLD_SETTLED"] {
        for file in &files {
            if file != &rig {
                assert!(
                    !std::fs::read_to_string(file).unwrap().contains(name),
                    "{} names {name}, which only src/rig.rs may",
                    file.display()
                );
            }
        }
    }
    assert!(
        std::fs::read_to_string(&rig)
            .unwrap()
            .contains("\"HYPERME_STAGE\""),
        "src/rig.rs no longer names HYPERME_STAGE, so this check would find nothing"
    );
}
