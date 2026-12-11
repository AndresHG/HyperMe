//! Every script under `scripts/` and `rig/` that launches a copy of HyperMe sets the variable the
//! app reads, `install::REQUIRE_TEST_COPY`, so an installed HyperMe it reaches by any path refuses
//! to start (#820, T-1 AC-4). A script started through `open` passes it with `--env`, since
//! `open` hands the app none of the shell's variables.

use std::path::{Path, PathBuf};

use crate::install::{DEV_KEYS_SWITCH, REQUIRE_TEST_COPY};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The line that exports the app's own variable, as the scripts must write it.
fn export() -> String {
    format!("export {REQUIRE_TEST_COPY}=1")
}

/// What an `open` that starts the app must pass.
fn open_env() -> String {
    format!("--env {REQUIRE_TEST_COPY}=1")
}

/// The ways a script names the app it starts.
const APP_WORDS: [&str; 6] = [
    "\"$app\"",
    "\"${app}\"",
    "\"$exe\"",
    "\"${exe}\"",
    "\"$bin\"",
    "\"${bin}\"",
];

/// A line that runs a copy of the app: the app's path as the command, after any `VAR=value`
/// words and `env`, `exec` or `nohup`; the app's path followed by its output redirected; or a
/// line with the app's path sent to the background.
fn runs_the_app(line: &str) -> bool {
    let command = line
        .split_whitespace()
        .find(|word| !word.contains('=') && !matches!(*word, "env" | "exec" | "nohup"));
    if command.is_some_and(|word| APP_WORDS.contains(&word)) {
        return true;
    }
    let backgrounded = line.ends_with('&') && !line.ends_with("&&");
    APP_WORDS.iter().any(|var| {
        line.match_indices(var).any(|(at, _)| {
            let rest = line[at + var.len()..].trim_start();
            rest.starts_with('>') || rest.starts_with('&') || backgrounded
        })
    })
}

/// A line that starts the app with `open`: a bundle by its path, or the app by name (`-a`) or
/// bundle identifier (`-b`).
fn opens_the_app(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    let starts_open = words.iter().enumerate().any(|(i, word)| {
        *word == "open"
            && (i == 0
                || words[i - 1].ends_with(';')
                || matches!(words[i - 1], "&&" | "||" | "|" | "then" | "do" | "("))
    });
    let names_app = APP_WORDS.iter().any(|var| line.contains(var))
        || line.contains(".app")
        || line.contains("HyperMe")
        || line.contains("org.hyperme");
    starts_open && names_app
}

/// The lines of `text` that are commands: not comments, and not text shown to a person.
fn commands(text: &str) -> impl Iterator<Item = &str> {
    text.lines().map(str::trim).filter(|line| {
        !line.starts_with('#') && !line.starts_with("echo ") && !line.starts_with("printf ")
    })
}

fn launches(line: &str) -> bool {
    runs_the_app(line) || opens_the_app(line)
}

/// AC-4: the rule finds a launch however a script writes it, and nothing that only names the app.
#[test]
fn the_rule_tells_a_launch_from_a_mention() {
    for line in [
        r#"HYPERME_NO_WALKTHROUGH=1 "$app" >/dev/null 2>&1 &"#,
        r#"  HYPERME_PERF_TAPS="$taps" "$app" >/dev/null 2>&1 &"#,
        r#""$app" &"#,
        r#""$app" 2>/dev/null &"#,
        r#""$app" --flag &"#,
        r#""$app""#,
        r#"exec "$app""#,
        r#"env A=1 "${app}" &"#,
        r#"nohup "$bin" &"#,
        r#"cd "$dir" && "$app" --flag &"#,
        r#"open -n --env HYPERME_WALKTHROUGH=1 "$app""#,
        r#"open "$HOME/x/HyperMe Dev.app""#,
        r#"sleep 1; open -n "$app""#,
        r#"open -a "HyperMe Dev""#,
        r#"open -b org.hyperme.HyperMe.dev"#,
    ] {
        assert!(launches(line), "{line}");
    }
    for line in [
        r#"[ -x "$app" ] || exit 1"#,
        r#"codesign -dv "$app" 2>&1 | grep Identifier"#,
        r#"nm "$app" 2>/dev/null | grep -q HyperSpike"#,
        r#"sign_test_binary "$app" || true"#,
        r#"  $1=="first sample" && open { printf "%.1f\n", $2 }"#,
        r#"app="target/release/hyperme""#,
    ] {
        assert!(!launches(line), "{line}");
    }
    assert!(
        commands(r#"echo "to test the keys: open --env HYPERME_DEV_KEYS=1 \"$app\"""#)
            .next()
            .is_none()
    );
    assert!(commands(r#"# open -n "$app" &"#).next().is_none());
}

/// The shell scripts under `dir`, its subfolders included.
fn shell_scripts(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            shell_scripts(&path, out);
        } else if path.extension().is_some_and(|e| e == "sh") {
            out.push(path);
        }
    }
}

/// The command lines of `text` that mention the keys switch at all, however they set or pass
/// it (T-1 AC-3).
fn keys_lines(text: &str) -> Vec<&str> {
    commands(text)
        .filter(|line| line.contains(DEV_KEYS_SWITCH))
        .collect()
}

/// The scripts that may mention the keys switch, each with why and the check it is held to:
/// `scripts/hands-on.sh` (T-4) starts the dev app from embedded Python with the switch for its
/// keyed steps, and refuses to while the installed app runs (`test-hands-on.sh` holds that);
/// every line of it that mentions the switch also passes the app's own variable.
/// `scripts/test-hands-on.sh` is its test, and launches nothing.
const KEYS_EXCEPTIONS: [&str; 2] = ["scripts/hands-on.sh", "scripts/test-hands-on.sh"];

/// Whether a script's text launches a copy (`Some`), and if so whether it requires a test copy:
/// the export before its first launch, and `--env` on every `open` that starts the app; and
/// whether it keeps the copy deaf to the keys: no command line mentions the keys switch at all
/// (T-1 AC-3).
fn launch_check(text: &str) -> Option<Result<(), String>> {
    let lines: Vec<&str> = commands(text).collect();
    let first = lines.iter().position(|line| launches(line))?;
    if let Some(line) = keys_lines(text).first() {
        return Some(Err(format!("mentions `{DEV_KEYS_SWITCH}`: {line}")));
    }
    let exported = lines.iter().position(|line| *line == export());
    if !exported.is_some_and(|at| at < first) {
        return Some(Err(format!("no `{}` before the first launch", export())));
    }
    if let Some(line) = lines
        .iter()
        .find(|line| opens_the_app(line) && !line.contains(&open_env()))
    {
        return Some(Err(format!("`open` without `{}`: {line}", open_env())));
    }
    Some(Ok(()))
}

/// AC-4: the check refuses a script that exports too late or not at all, or opens the app
/// without passing the variable, and passes one that does both right.
#[test]
fn the_check_needs_the_export_first_and_on_every_open() {
    let good = format!(
        "set -eu\n{}\n\"$app\" &\nopen -n {} \"$app\"\n",
        export(),
        open_env()
    );
    assert_eq!(launch_check(&good), Some(Ok(())));
    let late = format!("set -eu\n\"$app\" &\n{}\n", export());
    assert!(matches!(launch_check(&late), Some(Err(_))));
    assert!(matches!(launch_check("\"$app\" &\n"), Some(Err(_))));
    let bare_open = format!("{}\nopen -n \"$app\"\n", export());
    assert!(matches!(launch_check(&bare_open), Some(Err(_))));
    // T-1 AC-3: a launch that hands the copy the keys switch, by `open --env`, on its line, or
    // exported, is refused; a line shown to a person that names it is not a launch.
    for keys in [
        format!("open -n {} --env {DEV_KEYS_SWITCH}=1 \"$app\"", open_env()),
        format!("{DEV_KEYS_SWITCH}=1 \"$app\" &"),
        format!("env {DEV_KEYS_SWITCH}=1 \"$app\" &"),
    ] {
        let script = format!("{}\n{keys}\n", export());
        assert!(matches!(launch_check(&script), Some(Err(_))), "{keys}");
    }
    for set in [
        format!("export {DEV_KEYS_SWITCH}=1"),
        format!("export HYPERME_NO_WALKTHROUGH=1 {DEV_KEYS_SWITCH}=1"),
        format!("{DEV_KEYS_SWITCH}=1; export {DEV_KEYS_SWITCH}"),
        format!("keys=\"--env {DEV_KEYS_SWITCH}=1\""),
    ] {
        let script = format!("{}\n{set}\n\"$app\" &\n", export());
        assert!(matches!(launch_check(&script), Some(Err(_))), "{set}");
    }
    let shown = format!(
        "{}\n\"$app\" &\necho \"open --env {DEV_KEYS_SWITCH}=1\"\n",
        export()
    );
    assert_eq!(launch_check(&shown), Some(Ok(())));
    assert_eq!(launch_check("[ -x \"$app\" ] || exit 1\n"), None);
}

/// AC-4, the costly case: every script that launches a copy exports the app's own variable
/// before its first launch, and every `open` that starts one passes it; AC-3: no script mentions
/// the keys switch, but the named exceptions, each held to its own check. The scripts known to
/// launch one are found by the rule, so a rule that finds nothing cannot pass.
#[test]
fn every_launching_script_requires_a_test_copy() {
    let root = repository();
    let mut scripts = Vec::new();
    shell_scripts(&root.join("scripts"), &mut scripts);
    shell_scripts(&root.join("rig"), &mut scripts);
    let mut launching = Vec::new();
    let mut all = Vec::new();
    for path in scripts {
        let text = std::fs::read_to_string(&path).unwrap();
        let name = path.strip_prefix(&root).unwrap().display().to_string();
        all.push((name.clone(), text.clone()));
        let Some(check) = launch_check(&text) else {
            continue;
        };
        if let Err(why) = check {
            panic!("{name} launches a copy: {why}");
        }
        launching.push(name);
    }
    for (name, text) in &all {
        let keys = keys_lines(text);
        if keys.is_empty() {
            continue;
        }
        assert!(
            KEYS_EXCEPTIONS.contains(&name.as_str()),
            "{name} mentions {DEV_KEYS_SWITCH}: {keys:?}"
        );
    }
    let read = |name: &str| &all.iter().find(|(n, _)| n == name).unwrap().1;
    let hands_on = keys_lines(read("scripts/hands-on.sh"));
    assert!(!hands_on.is_empty());
    for line in hands_on {
        assert!(line.contains(&format!("{REQUIRE_TEST_COPY}=1")), "{line}");
    }
    assert_eq!(launch_check(read("scripts/test-hands-on.sh")), None);
    for known in [
        "scripts/measure-idle.sh",
        "scripts/keydown-turns.sh",
        "scripts/gate-391.sh",
        "scripts/measure-pill.sh",
        "scripts/hyper-spike.sh",
        "scripts/rig-app-start.sh",
        "rig/probe/run-driver.sh",
    ] {
        assert!(
            launching.iter().any(|n| n == known),
            "{known}: {launching:?}"
        );
    }
}
