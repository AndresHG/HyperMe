//! The command set (specs/27-voice-commands, AC-14, slice 10 prep): 40 synthetic commands in
//! English and Spanish that cover each command shipped in 0.2, with at least 10 that must stay
//! dictation. Their routes are checked here against the router, the keyword table and the edit
//! verbs, as the engine decides them; their tools and fields are scored against a model in
//! slice 10.

use std::collections::HashSet;
use std::path::Path;

use hyperme_core::commands::keywords::KeywordTable;
use hyperme_core::commands::route::{Route as Routed, route};
use hyperme_core::config::Config;
use hyperme_core::dictionary::{Dictionary, name_term};
use hyperme_core::edit::reads_as_edit;
use hyperme_quality::commands::{CommandSample, Route, load, parse};

/// The tools 0.2's commands call (spec 27, C-6): tasks, questions and tickets.
const SWITCHABLE: [&str; 6] = [
    "answer",
    "today",
    "add_tasks",
    "update_task",
    "finish_task",
    "create_ticket",
];

/// The tool for words after the name that hold no command: the "didn't understand" card, with
/// Paste as text (R-23; issue 722, the full name first, decided on card 809 as option A).
const NO_COMMAND: &str = "just_dictation";

fn set() -> Vec<CommandSample> {
    load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("sets/commands"),
        &[],
    )
    .unwrap()
}

/// AC-14: at least 40 samples, unique ids, both languages, at least 10 that stay dictation, and
/// every command 0.2 ships: tasks (add, chain, change, finish), questions (the day question too),
/// voice edits and tickets, with the selection as "this".
#[test]
fn the_set_covers_every_shipped_command() {
    let set = set();
    assert!(set.len() >= 40, "{} samples", set.len());
    let ids: HashSet<&str> = set.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids.len(), set.len(), "ids are unique");
    assert!(set.iter().any(|s| s.id.starts_with("en-")));
    assert!(set.iter().any(|s| s.id.starts_with("es-")));
    let dictation = set.iter().filter(|s| s.route == Route::Dictation).count();
    assert!(dictation >= 10, "{dictation} stay dictation");
    assert!(set.iter().any(|s| s.route == Route::Edit));
    let tools: HashSet<&str> = set.iter().filter_map(|s| s.tool.as_deref()).collect();
    for tool in SWITCHABLE {
        assert!(tools.contains(tool), "no sample calls {tool}");
    }
    for tool in &tools {
        assert!(
            SWITCHABLE.contains(tool) || *tool == NO_COMMAND,
            "{tool} is not a command tool"
        );
    }
    assert!(
        set.iter()
            .any(|s| s.tool.as_deref() == Some("create_ticket") && s.selection.is_some()),
        "a ticket over a selection"
    );
}

/// What the engine does with a sample, up to the handler: the dictionary first (heard forms of
/// the name), then the router; over a selection, words a keyword row names as a command, and that
/// do not start with an edit verb, are a command rather than an edit (R-5, R-17).
fn routed(sample: &CommandSample, table: &KeywordTable, verbs: &[String]) -> Route {
    let dictionary = Dictionary::new(vec![name_term()]);
    let heard = dictionary.apply(&sample.text).0;
    match route(&heard, false, sample.selection.is_some()) {
        Routed::Dictation => Route::Dictation,
        Routed::Command { .. } => Route::Command,
        Routed::Edit { instruction } => {
            let named = !table.rows_said(&instruction).is_empty();
            if named && !reads_as_edit(&instruction, verbs) {
                Route::Command
            } else {
                Route::Edit
            }
        }
    }
}

/// AC-14, the route part: every sample takes the route it names.
#[test]
fn every_sample_takes_its_route() {
    let config = Config::default();
    let table = KeywordTable::new(&config.commands.keywords);
    let wrong: Vec<String> = set()
        .iter()
        .filter_map(|s| {
            let got = routed(s, &table, &config.edit.verbs);
            (got != s.route).then(|| format!("{}: {:?}, not {:?}", s.id, got, s.route))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The file's rules: a command names its tool, and nothing else does.
#[test]
fn a_command_names_its_tool_and_only_a_command() {
    let missing = r#"[{"id": "x", "text": "Hyper, add milk", "route": "command", "expect": ""}]"#;
    assert!(parse(missing, &[]).unwrap_err().contains("names its tool"));
    let extra =
        r#"[{"id": "x", "text": "milk", "route": "dictation", "tool": "add_tasks", "expect": ""}]"#;
    assert!(parse(extra, &[]).unwrap_err().contains("only a command"));
    let only = parse(
        r#"[{"id": "a", "text": "t", "route": "dictation", "expect": ""},
            {"id": "b", "text": "t", "route": "dictation", "expect": ""}]"#,
        &["b".to_owned()],
    )
    .unwrap();
    assert_eq!(only.len(), 1);
}
