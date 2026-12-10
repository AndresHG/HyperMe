//! Every script under `scripts/` that launches a copy of HyperMe sets
//! `HYPERME_REQUIRE_TEST_COPY=1`, so an installed HyperMe it reaches by any path refuses to
//! start (#820, T-1 AC-4). A script started through `open` passes it with `--env`, since `open`
//! hands the app none of the shell's variables.

use std::path::{Path, PathBuf};

fn scripts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts")
}

const EXPORT: &str = "export HYPERME_REQUIRE_TEST_COPY=1";
const OPEN_ENV: &str = "--env HYPERME_REQUIRE_TEST_COPY=1";

/// A line that runs a copy of the app: its path variable (`"$app"`, `"$exe"`) as the command,
/// sent to the background or its output redirected, as every launching script does.
fn runs_the_app(line: &str) -> bool {
    ["\"$app\"", "\"$exe\""].iter().any(|var| {
        line.match_indices(var).any(|(at, _)| {
            let rest = line[at + var.len()..].trim_start();
            rest.starts_with('>') || rest.starts_with('&')
        })
    })
}

/// A line that starts the app with `open` (a bundle by its path).
fn opens_the_app(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    let starts_open = words.iter().enumerate().any(|(i, word)| {
        *word == "open"
            && (i == 0
                || words[i - 1].ends_with(';')
                || matches!(words[i - 1], "&&" | "||" | "|" | "then" | "do" | "("))
    });
    starts_open && (line.contains("\"$app\"") || line.contains(".app"))
}

/// The lines of `text` that are commands: not comments, and not text shown to a person.
fn commands(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|line| {
        !line.starts_with('#') && !line.starts_with("echo ") && !line.starts_with("printf ")
    })
}

/// Whether a script's text launches a copy of the app.
fn launches_a_copy(text: &str) -> bool {
    commands(text).any(|line| runs_the_app(line) || opens_the_app(line))
}

/// AC-4: the rule finds a launch however a script writes it, and nothing that only names the app.
#[test]
fn the_rule_tells_a_launch_from_a_mention() {
    for line in [
        r#"HYPERME_NO_WALKTHROUGH=1 "$app" >/dev/null 2>&1 &"#,
        r#"  HYPERME_PERF_TAPS="$taps" "$app" >/dev/null 2>&1 &"#,
        r#""$app" &"#,
        r#"open -n --env HYPERME_WALKTHROUGH=1 "$app""#,
        r#"open "$HOME/x/HyperMe Dev.app""#,
        r#"sleep 1; open -n "$app""#,
    ] {
        assert!(launches_a_copy(line), "{line}");
    }
    for line in [
        r#"[ -x "$app" ] || exit 1"#,
        r#"codesign -dv "$app" 2>&1 | grep Identifier"#,
        r#"nm "$app" 2>/dev/null | grep -q HyperSpike"#,
        r#"sign_test_binary "$app" || true"#,
        r#"  $1=="first sample" && open { printf "%.1f\n", $2 }"#,
        r#"echo "to test the keys: open --env HYPERME_DEV_KEYS=1 \"$app\"""#,
        r#"# open -n "$app" &"#,
    ] {
        assert!(!launches_a_copy(line), "{line}");
    }
}

/// AC-4, the costly case: every script that launches a copy exports the variable, and every
/// `open` that starts one passes it. The scripts known to launch one on 10 December 2026 are
/// found by the rule, so a rule that finds nothing cannot pass.
#[test]
fn every_launching_script_requires_a_test_copy() {
    let mut launching = Vec::new();
    for entry in std::fs::read_dir(scripts()).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "sh") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        if !launches_a_copy(&text) {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            commands(&text).any(|line| line == EXPORT),
            "{name} launches a copy without `{EXPORT}`"
        );
        for line in commands(&text).filter(|line| opens_the_app(line)) {
            assert!(
                line.contains(OPEN_ENV),
                "{name}: `open` without `{OPEN_ENV}`: {line}"
            );
        }
        launching.push(name);
    }
    for known in [
        "measure-idle.sh",
        "keydown-turns.sh",
        "gate-391.sh",
        "measure-pill.sh",
        "hyper-spike.sh",
        "rig-app-start.sh",
    ] {
        assert!(
            launching.iter().any(|n| n == known),
            "{known}: {launching:?}"
        );
    }
}
