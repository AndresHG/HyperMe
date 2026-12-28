//! Issue 1301 AC-2: the app starts the system's tools through `hyperme_core::tools` and nowhere
//! else, and `main` keeps to them from its first line.

use std::path::{Path, PathBuf};

/// The sources that end up in the app, from the repository's root.
const SOURCES: [&str; 7] = [
    "app/src-tauri/src",
    "crates/hyperme-core/src",
    "crates/hyperme-deep-check/src",
    "crates/hyperme-devtrace/src",
    "crates/hyperme-platform/src",
    "crates/hyperme-platform/swift/HyperMeBubble/Sources",
    "crates/hyperme-providers/src",
];

/// The one place that starts the system's tools.
const THE_PLACE: &str = "crates/hyperme-core/src/tools.rs";

/// The runner of a deep task, which starts the user's own agent, let go, and refuses one without
/// its whole path (issue 507). Each of these lines once and no other: any other start there would
/// be one with HyperMe's own permissions.
const RUNNER: [&str; 5] = [
    "agent.rs: use tokio::process::{Child, ChildStdin, ChildStdout};",
    "agent.rs: fn let_go(&self, _: &Command, _: &mut tokio::process::Command) -> Result<(), NotStarted> {",
    "agent.rs: let mut start = tokio::process::Command::new(&command.program);",
    "agent/let_go.rs: start: &mut tokio::process::Command,",
    "agent/let_go.rs: libc::posix_spawn(",
];

/// Names that hold a start's and start nothing.
const NO_STARTS: [&str; 2] = ["posix_spawnattr_", "posix_spawn_file_actions_"];

/// Starts that are not built for macOS: the browser on Windows and Linux.
const ELSEWHERE: [&str; 2] = [r#"Command::new("rundll32")"#, r#"Command::new("xdg-open")"#];

/// Every way the sources could start a program.
const STARTS: [&str; 11] = [
    "Command::new",
    "process::Command",
    "process::{",
    "process::*",
    "TokioChildProcess",
    "posix_spawn",
    "libc::exec",
    "libc::fork",
    "libc::system",
    "Process()",
    "NSTask",
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs" || e == "swift")
            && !path.to_string_lossy().ends_with("tests.rs")
        {
            found.push(path);
        }
    }
}

/// `text` without its comments and without its test items. As rustfmt writes them, an item is one
/// line, or ends at the first line with its own indentation that closes it; one that opens nothing
/// on its first line ends at the first `;`. In doubt more is read, never less.
fn shipped(text: &str) -> Vec<(usize, &str)> {
    let mut lines = text.lines().enumerate().peekable();
    let mut kept = Vec::new();
    while let Some((at, line)) = lines.next() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            continue;
        }
        if trimmed == "#[cfg(test)]" || trimmed.starts_with("#[cfg(all(test") {
            let indent = &line[..line.len() - trimmed.len()];
            let mut first = true;
            let mut opens = false;
            for (_, line) in lines.by_ref() {
                let own = line.strip_prefix(indent).unwrap_or("");
                if own.starts_with("#[") || own.starts_with("//") {
                    continue;
                }
                let ends = own.ends_with([';', '}', ',']);
                if ends && (first || own.starts_with(['}', ')', ']']))
                    || !first && !opens && line.ends_with(';')
                {
                    break;
                }
                opens |= first && own.ends_with(['{', '(', '[']);
                first = false;
            }
            continue;
        }
        kept.push((at + 1, line));
    }
    kept
}

/// The lines of `text` that start a program on their own.
fn starts(text: &str) -> Vec<(usize, &str)> {
    let mut found = shipped(text);
    found.retain(|(_, line)| {
        let line = NO_STARTS
            .iter()
            .fold((*line).to_owned(), |l, no| l.replace(no, ""));
        STARTS.iter().any(|s| line.contains(s)) && !ELSEWHERE.iter().any(|s| line.contains(s))
    });
    found
}

#[test]
fn every_start_goes_through_the_one_place() {
    let root = root();
    let mut found = Vec::new();
    let mut runner = RUNNER.to_vec();
    for folder in SOURCES {
        let mut all = Vec::new();
        files(&root.join(folder), &mut all);
        assert!(!all.is_empty(), "{folder} has no sources");
        for file in all {
            let name = file.strip_prefix(&root).unwrap().display().to_string();
            if name == THE_PLACE {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            let short = name.strip_prefix("crates/hyperme-platform/src/");
            for (line, what) in starts(&text) {
                let known = format!("{}: {}", short.unwrap_or(&name), what.trim());
                if let Some(at) = runner.iter().position(|line| *line == known) {
                    runner.remove(at);
                    continue;
                }
                found.push(format!("{name}:{line}: {}", what.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "start these through hyperme_core::tools::command:\n{}",
        found.join("\n")
    );
    assert!(runner.is_empty(), "no longer in the runner: {runner:?}");
}

/// Whatever shape a test item has, what follows it is still read.
#[test]
fn a_test_item_hides_only_itself() {
    for item in [
        "mod t;",
        "use x::y;",
        "use x::{\n    y,\n    z,\n};",
        "fn t() {}",
        "const A: u8 = 1;",
        "const A: [u8; 1] = [\n    1,\n];",
        "struct A(\n    u8,\n);",
        "const A: &str =\n    \"long\";",
        "static A: X =\n    X::new()\n        .y();",
        "#[test]\nfn t(\n    a: u8,\n) -> u8 {\n    Command::new(\"sh\");\n    if a {\n    }\n}",
        "mod t {\n    use x;\n    fn b() {\n        Command::new(\"sh\");\n    }\n}",
    ] {
        let text = format!("#[cfg(test)]\n{item}\nfn a() {{\n    Command::new(\"open\");\n}}\n");
        let at = text.lines().count() - 1;
        let lines: Vec<usize> = starts(&text).iter().map(|(at, _)| *at).collect();
        assert_eq!(lines, [at], "{item}");
    }
}

#[test]
fn a_start_is_seen_and_a_test_is_not() {
    let text = "fn a() {\n    Command::new(\"open\");\n}\n// Command::new\n#[cfg(test)]\nmod t {\n    fn b() {\n        Command::new(\"sh\");\n    }\n}\n#[cfg(test)]\nmod u;\nuse std::process::Command;\n";
    let lines: Vec<usize> = starts(text).iter().map(|(at, _)| *at).collect();
    assert_eq!(lines, [2, 13]);
}

/// AC-1, for the script that opens HyperMe again.
#[cfg(target_os = "macos")]
#[test]
fn the_restart_script_starts_only_system_tools() {
    for command in crate::walkthrough::REOPEN.split([';', '&', '|']) {
        assert!(command.trim_start().starts_with('/'), "{command}");
    }
}

/// AC-2: the first line, while the process has one thread, as its safety note says.
#[test]
fn main_keeps_to_the_tools_first() {
    let main = include_str!("main.rs");
    let body = main.split("\nfn main() {\n").nth(1).unwrap();
    let first: Vec<&str> = shipped(body)
        .into_iter()
        .take(2)
        .map(|(_, line)| line.trim())
        .collect();
    // In every build for macOS, so no other condition may stand before it.
    let expected = [r#"#[cfg(target_os = "macos")]"#, "keep_to_system_tools();"];
    assert_eq!(first, expected);
}
