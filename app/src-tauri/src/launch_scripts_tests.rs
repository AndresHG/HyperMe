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
/// `scripts/rig-live.sh` (T-7, spec 671 AC-30) starts the rig build with the switch so a scripted
/// Escape reaches the card and the sheet; it runs on a hosted runner only, and is held to
/// [`hosted_keys_check`]. `scripts/quick-panel-spike.sh` (spec 1049, slice 0) does the same, so
/// a scripted Escape closes the web panel between opens, and is held to the same check.
const KEYS_EXCEPTIONS: [&str; 4] = [
    "scripts/hands-on.sh",
    "scripts/test-hands-on.sh",
    "scripts/rig-live.sh",
    "scripts/quick-panel-spike.sh",
];

/// The scripts that start the installed kind of HyperMe: T-8's update test, and T-10's release
/// rehearsal, which starts the release as a user installs it. They must, since an update is of
/// the installed app and a test copy never updates and keeps another data folder (#750), and a
/// release is what users run, so they cannot set the app's own variable (the app would refuse to
/// start). They are held instead to [`installed_check`]: the hosted-runner guard
/// (`rig/probe/guard.sh`, spec 671 AC-27's) runs before the first launch, and neither mentions the
/// keys switch.
const INSTALLED_EXCEPTIONS: [&str; 2] = ["scripts/update-test.sh", "scripts/release-rehearsal.sh"];

/// Whether `lines` source the hosted-runner guard and call `rig_hosted_guard` at the top level,
/// in that order, both before line `first`.
fn guard_before(lines: &[&str], first: usize) -> bool {
    let sourced = lines
        .iter()
        .position(|line| *line == ". \"$root/rig/probe/guard.sh\"");
    let guarded = lines
        .iter()
        .position(|line| line.starts_with("rig_hosted_guard "));
    matches!((sourced, guarded), (Some(s), Some(g)) if s < g && g < first)
}

/// T-8: a script that starts the installed kind calls `rig_hosted_guard` at its top level, after
/// sourcing the guard and before any line that launches, and does not export the app's own
/// variable either (which would make it start nothing and pass in silence).
fn installed_check(text: &str) -> Result<(), String> {
    let lines: Vec<&str> = commands(text).collect();
    let first = lines
        .iter()
        .position(|line| launches(line))
        .ok_or("it launches nothing: drop it from the exceptions")?;
    if !guard_before(&lines, first) {
        return Err("the hosted-runner guard does not run before its first launch".into());
    }
    if lines.iter().any(|line| line.contains(REQUIRE_TEST_COPY)) {
        return Err(format!("it sets {REQUIRE_TEST_COPY}"));
    }
    if let Some(line) = keys_lines(text).first() {
        return Err(format!("mentions `{DEV_KEYS_SWITCH}`: {line}"));
    }
    Ok(())
}

/// T-8: the exception's check refuses a launch before the guard, a guard that is only defined,
/// and the app's own variable; it passes the guard first.
#[test]
fn the_installed_exception_needs_the_guard_first() {
    let guard = ". \"$root/rig/probe/guard.sh\"\nrig_hosted_guard scripts/x.sh\n";
    let launch = "open -n /Applications/HyperMe.app\n";
    assert_eq!(installed_check(&format!("{guard}{launch}")), Ok(()));
    assert!(installed_check(&format!("{launch}{guard}")).is_err());
    assert!(installed_check(&format!(". \"$root/rig/probe/guard.sh\"\n{launch}")).is_err());
    assert!(installed_check(&format!("{guard}export {REQUIRE_TEST_COPY}=1\n{launch}")).is_err());
    assert!(installed_check(guard).is_err());
}

/// T-7: the live job may start the rig build with the keys switch only behind the hosted-runner
/// guard and the app's own variable, both before the first line that mentions the switch, and
/// only on a line that starts the rig build with a scenario (`HYPERME_RIG=` and `"$binary"`),
/// never exported.
fn hosted_keys_check(text: &str) -> Result<(), String> {
    let lines: Vec<&str> = commands(text).collect();
    let first = lines
        .iter()
        .position(|line| line.contains(DEV_KEYS_SWITCH))
        .ok_or("it never mentions the keys switch: drop it from the exceptions")?;
    if !guard_before(&lines, first) {
        return Err("the hosted-runner guard does not run before the keys switch".into());
    }
    if !lines
        .iter()
        .position(|line| *line == export())
        .is_some_and(|at| at < first)
    {
        return Err(format!("no `{}` before the keys switch", export()));
    }
    if let Some(line) = keys_lines(text).into_iter().find(|line| {
        !line.contains("HYPERME_RIG=")
            || !line.contains("\"$binary\"")
            || line.split_whitespace().any(|word| word == "export")
    }) {
        return Err(format!("the keys switch off the rig launch: {line}"));
    }
    Ok(())
}

/// T-7: the live job's check passes the guard and the export first, and refuses the switch
/// before either, or on a line that is not the rig launch.
#[test]
fn the_live_job_sets_the_keys_only_behind_the_guard() {
    let guard = ". \"$root/rig/probe/guard.sh\"\nrig_hosted_guard scripts/x.sh\n";
    let launch = format!("{DEV_KEYS_SWITCH}=1 HYPERME_RIG=\"$s\" \"$binary\" &\n");
    let export = format!("{}\n", export());
    assert_eq!(
        hosted_keys_check(&format!("{guard}{export}{launch}")),
        Ok(())
    );
    assert!(hosted_keys_check(&format!("{export}{launch}{guard}")).is_err());
    assert!(hosted_keys_check(&format!("{guard}{launch}{export}")).is_err());
    assert!(hosted_keys_check(&format!("{guard}{export}export {DEV_KEYS_SWITCH}=1\n")).is_err());
    assert!(hosted_keys_check(&format!("{guard}{export}")).is_err());
    assert!(
        hosted_keys_check(&format!(
            "{guard}{export}export {DEV_KEYS_SWITCH}=1 HYPERME_RIG=x \"$binary\"\n"
        ))
        .is_err()
    );
    assert!(
        hosted_keys_check(&format!(
            "{guard}{export}{DEV_KEYS_SWITCH}=1 HYPERME_RIG=x\n"
        ))
        .is_err()
    );
}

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
        if INSTALLED_EXCEPTIONS.contains(&name.as_str()) {
            if let Err(why) = installed_check(&text) {
                panic!("{name} starts the installed kind: {why}");
            }
            continue;
        }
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
    // Each exception is held to a rule of its own here, with no arm for any other name: a script
    // added to the list without one fails (the verifier of PR 959).
    for name in KEYS_EXCEPTIONS {
        match name {
            "scripts/hands-on.sh" => {
                let lines = keys_lines(read(name));
                assert!(!lines.is_empty());
                for line in lines {
                    assert!(line.contains(&format!("{REQUIRE_TEST_COPY}=1")), "{line}");
                }
            }
            "scripts/test-hands-on.sh" => assert_eq!(launch_check(read(name)), None),
            "scripts/rig-live.sh" | "scripts/quick-panel-spike.sh" => {
                assert_eq!(hosted_keys_check(read(name)), Ok(()), "{name}")
            }
            other => panic!("{other} is a keys-switch exception with no rule of its own"),
        }
    }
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

/// The commands of `line`, split at `&&`, `||`, `;`, `|`, `$(` and backticks, each without a leading
/// `sudo`, `command`, `exec`, `then`, `do`, `(` or folder before its first word.
fn simple_commands(line: &str) -> Vec<Vec<&str>> {
    line.split("&&")
        .flat_map(|p| p.split("||"))
        .flat_map(|p| p.split(';'))
        .flat_map(|p| p.split('|'))
        .flat_map(|p| p.split("$("))
        .flat_map(|p| p.split('`'))
        .map(|part| {
            let mut words = shell_words(part);
            while words.first().is_some_and(|w| {
                matches!(
                    *w,
                    "sudo" | "command" | "exec" | "then" | "do" | "(" | "if" | "!"
                )
            }) {
                words.remove(0);
            }
            if let Some(first) = words.first_mut() {
                *first = first.rsplit('/').next().unwrap_or(first);
            }
            words
        })
        .filter(|words| !words.is_empty())
        .collect()
}

/// The words of `part`, split at spaces outside quotes; quotes stay on their words.
fn shell_words(part: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start = None;
    let mut quote = None;
    for (i, c) in part.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => {
                quote = Some(c);
                start.get_or_insert(i);
            }
            (Some(q), _) if c == q => quote = None,
            (None, c) if c.is_whitespace() => {
                if let Some(s) = start.take() {
                    words.push(&part[s..i]);
                }
            }
            _ => {
                start.get_or_insert(i);
            }
        }
    }
    if let Some(s) = start {
        words.push(&part[s..]);
    }
    words
}

/// Where the bundle copy in `line` goes: its last word, without quotes, a trailing `/` or `/.`;
/// `None` when `line` copies no bundle.
fn bundle_copy_to(line: &str) -> Option<String> {
    if !copies_a_bundle(line) {
        return None;
    }
    let words = simple_commands(line)
        .into_iter()
        .find(|words| copies_a_bundle(&words.join(" ")))?;
    let last = words.last()?.trim_matches(['"', '\'']);
    Some(last.trim_end_matches("/.").trim_end_matches('/').to_owned())
}

/// Whether the command `line` copies an app bundle: `ditto` (not an archive), `rsync`, or `cp`
/// with a folder flag, naming a `.app` or a variable that may hold one. A second net: a copy
/// whose source is a variable of another name is not seen.
fn copies_a_bundle(line: &str) -> bool {
    let lower = line.to_lowercase();
    let names_bundle = lower.contains(".app")
        || [
            "$app",
            "${app",
            "$bundle",
            "${bundle",
            "$copy",
            "${copy",
            "$release",
            "${release",
            "$src",
            "${src",
        ]
        .iter()
        .any(|v| lower.contains(v));
    names_bundle
        && simple_commands(line).iter().any(|words| match words[0] {
            // `-c` (or `-ck`) makes an archive, not a bundle.
            "ditto" => !words
                .iter()
                .any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains('c')),
            "rsync" => true,
            "cp" => words
                .iter()
                .skip(1)
                .take_while(|w| w.starts_with('-'))
                .any(|w| w.contains(['R', 'r', 'a'])),
            _ => false,
        })
}

/// The bundle copies that may skip `strip_url_scheme`, each line by its script, for its reason:
/// `release-macos.sh` copies the release into its own disk image, which is the release; and
/// `release-rehearsal.sh` installs that release from its disk image, on a hosted runner only, as a
/// user would: stripping its URL scheme would break the very signature it checks.
const COPY_EXCEPTIONS: [(&str, &str); 2] = [
    ("scripts/release-macos.sh", r#"cp -R "$app" "$stage/dmg/""#),
    (
        "scripts/release-rehearsal.sh",
        r#"ditto "$mnt/HyperMe.app" "$apps/HyperMe.app""#,
    ),
];

/// The bundle copies of `text`, a script, that are not followed by a `strip_url_scheme` line
/// naming where the copy went, before the next launch of the app or the end of the script
/// (T-1 AC-8).
fn unstripped_copies(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = commands(text).collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(to) = bundle_copy_to(line) else {
            continue;
        };
        let stripped = lines[i + 1..]
            .iter()
            .take_while(|l| !launches(l))
            .any(|l| l.contains("strip_url_scheme ") && l.contains(to.as_str()));
        if !stripped {
            out.push(*line);
        }
    }
    out
}

/// T-1 AC-8, the rule: each bundle copy in a script must be followed by `strip_url_scheme`
/// before the app's next launch; a copy of a folder of logs, a zip of the release and a mention
/// in a comment or message are not copies.
#[test]
fn the_copy_rule_tells_a_bundle_copy_from_others() {
    let strip = r#"strip_url_scheme "$work/HyperMe.app""#;
    let launch = r#"open -n --env HYPERME_REQUIRE_TEST_COPY=1 "$work/HyperMe.app""#;
    for copy in [
        r#"ditto "$release/HyperMe.app" "$work/HyperMe.app""#,
        r#"cp -R "$app" "$work/""#,
        r#"cp -a "${bundle}" "$work""#,
        r#"cp -pR "$src" "$work/HyperMe.app""#,
        r#"mkdir -p "$work" && cp -R "$app" "$work""#,
        r#"if /usr/bin/ditto "$app" "$work/HyperMe.app"; then"#,
        r#"sudo ditto --rsrc "$app" "$work/""#,
        r#"rsync -a "$app" "$work/""#,
        r#"x=`ditto "$app" "$work/HyperMe.app"`"#,
    ] {
        assert!(copies_a_bundle(copy), "{copy}");
        assert_eq!(unstripped_copies(copy), [copy]);
        let stripped = format!("{copy}\n{strip}\n{launch}");
        assert!(unstripped_copies(&stripped).is_empty(), "{stripped}");
        let late = format!("{copy}\n{launch}\n{strip}");
        assert_eq!(
            unstripped_copies(&late),
            [copy],
            "stripped after the launch"
        );
        let twice = format!("{copy}\n{strip}\n{copy}");
        assert_eq!(unstripped_copies(&twice), [copy], "a second copy");
        let other = format!("{copy}\nstrip_url_scheme \"$elsewhere/HyperMe.app\"\n{launch}");
        assert_eq!(unstripped_copies(&other), [copy], "a strip of another path");
    }
    for other in [
        r#"cp -R "$HOME/Library/Logs/HyperMe Dev" "$ev/logs""#,
        r#"ditto -c -k --keepParent "$app" "$stage/HyperMe.zip""#,
        r#"ditto -ck "$app" "$stage/HyperMe.zip""#,
        r#"cp "$binary" "$bundle/Contents/MacOS/hyperme""#,
        r#"# ditto "$app" "$copy""#,
        r#"echo "ditto $app $copy""#,
    ] {
        assert!(unstripped_copies(other).is_empty(), "{other}");
    }
}

/// #835 line 1, T-1 AC-8: every script under `scripts/` and `rig/` that copies an app bundle
/// strips its URL scheme with `strip_url_scheme` before its next launch, but the named exception
/// lines; the exception is found by the rule, so a rule that finds nothing cannot pass.
#[test]
fn every_script_that_copies_a_bundle_strips_its_url_scheme() {
    let root = repository();
    let mut scripts = Vec::new();
    shell_scripts(&root.join("scripts"), &mut scripts);
    shell_scripts(&root.join("rig"), &mut scripts);
    let mut found = Vec::new();
    for path in scripts {
        let text = std::fs::read_to_string(&path).unwrap();
        let name = path.strip_prefix(&root).unwrap().display().to_string();
        for line in unstripped_copies(&text) {
            assert!(
                COPY_EXCEPTIONS.contains(&(name.as_str(), line)),
                "{name} copies a bundle without strip_url_scheme before its launch: {line}"
            );
            found.push((name.clone(), line.to_owned()));
        }
    }
    // The order of a folder's listing differs between file systems (Linux and macOS).
    found.sort();
    let mut expected: Vec<(String, String)> = COPY_EXCEPTIONS
        .iter()
        .map(|(n, l)| (n.to_string(), l.to_string()))
        .collect();
    expected.sort();
    assert_eq!(found, expected);
}
