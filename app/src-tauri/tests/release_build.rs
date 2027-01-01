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

/// AC-16 and R-27 of spec 507-check-it: a release holds the check of Claude Code without its trace,
/// which writes down what was said in one.
#[test]
fn no_trace_of_a_check_in_a_release() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tree = |of: &[&str]| {
        let out = std::process::Command::new(env!("CARGO"))
            .current_dir(&root)
            .args(["tree", "--locked", "--target", "all"])
            .args(["-e", "normal,features", "-i", "hyperme-deep-check"])
            .args(["--prefix", "none"])
            .args(of)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    // Where the trace is on, such a listing says so.
    let traced = tree(&["-p", "hyperme-standin", "--features", "contract"]);
    assert!(traced.contains(r#"feature "trace""#), "{traced}");
    let tree = tree(&["-p", "hyperme-app", "--features", "custom-protocol"]);
    // It must show the check and what brings it, so an empty listing cannot pass.
    assert!(tree.contains("hyperme-deep-check v") && tree.contains("hyperme-app v"));
    assert!(!tree.contains(r#"feature "trace""#), "{tree}");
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

/// Spec 507 AC-50 (R-37): the privacy test's log does not reach the threads that read the agent,
/// so what they run writes no line at all.
#[test]
fn what_reads_the_agent_logs_nothing() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/hyperme-core/src/deep");
    let mut names: Vec<String> = std::fs::read_dir(core)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            format!("crates/hyperme-core/src/deep/{name}")
        })
        .collect();
    assert!(names.len() > 3, "{names:?}");
    names.extend(
        ["agent.rs", "agent/group.rs", "whole_file.rs"]
            .map(|name| format!("crates/hyperme-platform/src/{name}")),
    );
    for name in names {
        let text = read(&name);
        for call in ["tracing", "log::", "println!", "print!(", "dbg!"] {
            assert!(!text.contains(call), "{call} in {name}");
        }
    }
}

/// Spec 507 AC-9, and AC-7 and R-14 of spec 507-check-it: a deep task's program runs in one place of
/// the app, and what it starts is a file that passed the check in this HyperMe. Nothing else makes a
/// pass, and none is written or read.
#[test]
fn a_deep_task_has_no_way_round_the_check() {
    let mut sources = Vec::new();
    let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                folders.push(path);
            } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
                sources.push((name, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let with = |words: &str| -> Vec<&str> {
        let found = sources.iter().filter(|(_, text)| text.contains(words));
        found.map(|(name, _)| name.as_str()).collect()
    };
    assert_eq!(with("agent::drive("), ["app.rs"]);
    assert_eq!(with("agent::ask("), ["app.rs"]);
    assert_eq!(with("Running::begin("), ["deep_check.rs"]);
    assert_eq!(with("Passed::Proof("), ["deep_check.rs"]);
    assert_eq!(with("Checked::of("), ["deep_check.rs"]);
    assert!(with("claude-code-checked").is_empty());

    // One pass is made, of the check's own proof. The invented ones are only in the tests.
    let known = read("app/src-tauri/src/deep_check.rs");
    assert_eq!(known.matches("Arc::new(Passed::Proof(proof))").count(), 1);
    assert_eq!(known.matches("known.passed = Some(").count(), 2);
    let invents = "    #[cfg(test)]\n    pub fn invent(";
    let shipped = known.split_once(invents).unwrap().0;
    assert_eq!(shipped.matches("known.passed = Some(").count(), 1);
    let lines: Vec<&str> = known.lines().collect();
    for (at, line) in lines.iter().enumerate() {
        if line.contains("Passed::Invented(file) =>") || line.trim() == "Invented(Checked)," {
            assert_eq!(lines[at - 1].trim(), "#[cfg(test)]", "{line}");
        }
    }

    // The switch and the folders are written in one place, and on only after a check (R-10).
    assert_eq!(with("rewrite_deep_runs("), ["deep_page.rs"]);
    let page = read("app/src-tauri/src/deep_page.rs");
    assert_eq!(page.matches("set_deep_runs(").count(), 1);
    let first = page.find("knows.passed(program)).is_none()").unwrap();
    assert!(first < page.find("set_deep_runs(").unwrap());

    let run = read("app/src-tauri/src/deep_draft/app.rs");
    assert_eq!(run.matches("agent::drive(").count(), 1);
    // What starts is the file that passed, held against what is known once nothing else runs.
    let driven = run.split_once("async fn drive(").unwrap().1;
    let driven = driven.split_once("agent::drive(").unwrap().0;
    assert!(driven.contains("program: passed.program().to_owned(),"));
    let waits = driven.find("knows.alone() => one").unwrap();
    assert!(waits < driven.find("still(knows, &passed)?;").unwrap());
    // Only `look` finds one, and nothing is asked of a program before.
    assert_eq!(run.matches("knows.passed(&program)").count(), 1);
    assert!(run.find("knows.passed(&program)") < run.find("agent::ask("));
    // The mail is read inside it, for the project the card told, and nothing else finds a program.
    assert_eq!(run.matches("as_checked(").count(), 1);
    let checked = "let (passed, (policy, mut mcp_config, schema, connector, read, today)) =\n        \
                   as_checked(&KNOWS, &data, &account, given, project, told, gather).await?;";
    assert!(run.contains(checked));
    assert_eq!(run.matches("find_program(").count(), 1);
    // Every folder of the project is judged before the mail is read (R-8).
    let gather = run.split_once("let gather = async {").unwrap().1;
    let judged = gather.find("deep_folder(").unwrap();
    // The knowledge folder is one of those it refuses, here and when a folder is added (#1357).
    assert!(gather[judged..].contains("&[&data, &knowledge]"));
    let page = read("app/src-tauri/src/deep_page.rs");
    assert!(page.contains("&[&runtime::data_dir(&app), &knowledge]"));
    assert!(judged < gather.find("draft::read_for_reply(").unwrap());
    // A quit drops nothing, so it ends the run itself. A restart goes through Exit too (#1465).
    let main = read("app/src-tauri/src/main.rs");
    let exit = main.split_once("RunEvent::Exit =>").unwrap().1;
    assert!(exit[..120].contains("deep_draft::quit("));
    // Before the clipboard goes back, which can wait for another app.
    assert!(exit.find("deep_draft::quit(") < exit.find("put_back_now("));
    assert!(!run.contains("feature =") && !run.contains("cfg!("));
    for (at, _) in run.match_indices("env::var(") {
        let rest = &run[at..];
        assert!(
            rest.starts_with("env::var(\"USER\")") || rest.starts_with("env::var(\"LANG\")"),
            "{}",
            &rest[..40]
        );
    }
}

/// Spec 1291, slice 1a: neither the clock a test moves nor the failing task store is in a release.
/// Everything they add outside the app's `rig` module, which only the `rig` feature compiles, sits
/// under that feature line by line, and without it the app's clock is `MacClock` itself. The binary
/// half is scripts/release-symbols.sh.
#[test]
fn no_moved_clock_or_failing_store_in_a_release() {
    const RIG: &str = "#[cfg(feature = \"rig\")]";
    // The attribute right above the line holding `what`, comments and other attributes skipped.
    let gate = |file: &str, what: &str| {
        let text = read(file);
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let found: Vec<usize> = (0..lines.len())
            .filter(|&i| !lines[i].starts_with("//") && lines[i].contains(what))
            .collect();
        assert!(!found.is_empty(), "{file} no longer has {what:?}");
        for i in found {
            let above = lines[..i]
                .iter()
                .rev()
                .take_while(|l| l.starts_with("#[") || l.starts_with("//"))
                .any(|l| *l == RIG);
            assert!(above, "{file}:{}: {what:?} is not under {RIG}", i + 1);
        }
    };
    let store = "crates/hyperme-platform/src/task_store.rs";
    gate(store, "fails: std::sync::atomic::AtomicBool");
    gate(store, "static RIG_BROKEN");
    gate(store, "pub fn rig_fail_calls");
    gate(store, "if self.fails.load");
    gate(
        "crates/hyperme-platform/src/presence.rs",
        "pub fn rig_post_wake",
    );
    gate("app/src-tauri/src/tasks/mod.rs", "RigClock");
    let tasks = read("app/src-tauri/src/tasks/mod.rs");
    assert!(
        tasks.contains(
            "#[cfg(not(feature = \"rig\"))]\n\
             pub(crate) use hyperme_platform::presence::MacClock as AppClock;"
        ),
        "a release's clock is no longer MacClock itself"
    );
    assert!(
        read("app/src-tauri/src/main.rs")
            .contains("#[cfg(all(target_os = \"macos\", feature = \"rig\"))]\nmod rig;"),
        "the rig module is no longer compiled only with the rig feature"
    );
}
