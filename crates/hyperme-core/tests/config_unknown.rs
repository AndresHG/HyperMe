//! #327, review of PR 333: unknown keys from a newer build load with a warning, but a probable
//! typo of a known key still refuses the file, since a misspelt setting would quietly fall back
//! to its default. Also: the line of a key inside an array of tables, the strict `[connectors]`
//! block across a connector save, and the rollback note kept in step with the default config.

use std::collections::BTreeSet;
use std::path::Path;

use hyperme_core::config::known::{self, Known};
use hyperme_core::config::{Config, DEFAULT_CONFIG, DEFAULT_PROVIDERS};

/// The default config as the installed 0.1 build shipped it (master at PR 298, 29 November
/// 2026): what such a build knows.
const CONFIG_0_1: &str = include_str!("fixtures/config-0.1-default.toml");

fn parse(text: &str) -> Result<Config, String> {
    Config::parse(text, Path::new("/tmp/hyperme/config.toml")).map_err(|e| e.to_string())
}

fn with(from: &str, to: &str) -> String {
    assert!(DEFAULT_CONFIG.contains(from), "no `{from}`");
    DEFAULT_CONFIG.replacen(from, to, 1)
}

/// Review of PR 333: each misspelling that would fall back to a less private or more
/// destructive default refuses the file and names the key it resembles.
#[test]
fn a_probable_typo_of_a_known_key_still_refuses_the_file() {
    for (text, typo, like) in [
        // Keep chats would stay on.
        (
            with("keep_chats = true", "keep_chat = false"),
            "history.keep_chat",
            "keep_chats",
        ),
        // Chats would be deleted at 30 days.
        (
            with(
                "chats_retention_days = 30",
                "chats_retention_dyas = \"unlimited\"",
            ),
            "history.chats_retention_dyas",
            "chats_retention_days",
        ),
        // A local server's endpoint would fall back to the cloud one.
        (
            with(
                "reasoning_effort = \"low\"",
                "endpont = \"http://127.0.0.1:8080/v1\"\nreasoning_effort = \"low\"",
            ),
            "cleanup.endpont",
            "endpoint",
        ),
        // The fallback would be dropped.
        (
            with(
                "reasoning_effort = \"low\"",
                "fallbak = { provider = \"openai\", model = \"gpt-6-luna\" }\nreasoning_effort = \"low\"",
            ),
            "cleanup.fallbak",
            "fallback",
        ),
        // A whole section misspelt.
        (
            format!("{DEFAULT_CONFIG}\n[histroy]\nenabled = false\n"),
            "histroy",
            "history",
        ),
    ] {
        let err = parse(&text).unwrap_err();
        assert!(err.contains(typo), "{typo}: {err}");
        assert!(
            err.contains(&format!("did you mean `{like}`")),
            "{typo}: {err}"
        );
    }
}

/// What a build knows from its default config, as `Config::parse` gathers it.
fn known_from(default: &str) -> Known {
    let mut known = Known::new();
    known::add_documented(&mut known, default);
    known::add_documented(&mut known, DEFAULT_PROVIDERS);
    known
}

/// What the build parsing these tests knows: the default file and `fallback`, as
/// `Config::parse` gathers it.
fn known_now() -> Known {
    let mut known = known_from(DEFAULT_CONFIG);
    for section in ["speech", "cleanup"] {
        known
            .entry(section.to_owned())
            .or_default()
            .insert("fallback".to_owned());
    }
    known
}

/// The keys `text` documents that `older` does not, as dotted paths.
fn added_since(older: &str, text: &str) -> Vec<String> {
    let (old, new) = (known_from(older), known_from(text));
    let mut added = Vec::new();
    for (table, keys) in &new {
        for key in keys {
            if !old.get(table).is_some_and(|k| k.contains(key)) {
                added.push(if table.is_empty() {
                    key.clone()
                } else {
                    format!("{table}.{key}")
                });
            }
        }
    }
    added
}

/// Review of PR 333: nothing a 0.2 slice adds is a near miss of what the 0.1 build knows, so a
/// build that lacks them reads them as a newer build's keys (warning), not as typos (refused).
#[test]
fn no_key_added_since_0_1_looks_like_a_typo_to_a_build_that_lacks_it() {
    let added = added_since(CONFIG_0_1, DEFAULT_CONFIG);
    for expected in [
        "dictation.command_hotkey",
        "history.keep_chats",
        "history.chats_retention_days",
        "commands",
        "edit",
        "answers",
    ] {
        assert!(
            added.iter().any(|a| a == expected),
            "{expected} not in {added:?}"
        );
    }
    let old = known_from(CONFIG_0_1);
    for path in &added {
        assert_eq!(
            known::near_miss(path, &old),
            None,
            "{path} looks like a typo to 0.1"
        );
    }
}

/// #327 AC-1 and AC-2 still hold: a newer build's keys load with a warning.
#[test]
fn a_newer_builds_keys_load_with_a_warning() {
    let text = format!(
        "{}\n[gardening]\ncleanup = \"local\"\n",
        with("sounds = true", "sounds = true\nwake_word = \"Hyper\"")
    );
    let config = parse(&text).unwrap();
    let keys: Vec<&str> = config
        .unknown_keys()
        .iter()
        .map(|u| u.key.as_str())
        .collect();
    assert_eq!(keys, ["dictation.wake_word", "gardening"]);
}

/// Review of PR 333 (low): a key inside an array of tables gets its line too.
#[test]
fn a_key_inside_an_array_of_tables_gets_its_line() {
    let text = with(
        "command = \"ticket\"",
        "command = \"ticket\"\nemoji = \"ticket\"",
    );
    let config = parse(&text).unwrap();
    let unknown = &config.unknown_keys()[0];
    assert_eq!(unknown.key, "commands.keywords.1.emoji");
    let line = text.lines().position(|l| l.starts_with("emoji =")).unwrap() + 1;
    assert_eq!(unknown.line, Some(line));
}

/// Review of PR 333: `[connectors]` stays strict, because a connector save rewrites the whole
/// block from its structs and would drop a key it does not know. A save keeps unknown keys in
/// every other section.
#[test]
fn connectors_stay_strict_and_a_connector_save_keeps_other_unknown_keys() {
    let text = format!(
        "{}\n[connectors]\n[[connectors.custom]]\nid = \"wiki\"\nname = \"Wiki\"\nurl = \"https://wiki.example.com/mcp\"\nauth = \"none\"\ncolour = \"blue\"\n",
        DEFAULT_CONFIG
    );
    let err = parse(&text).unwrap_err();
    assert!(err.contains("colour"), "{err}");

    let text = format!(
        "{}\n[gardening]\ncleanup = \"local\"\n",
        with("sounds = true", "sounds = true\nwake_word = \"Hyper\"")
    );
    let config = parse(&text).unwrap();
    let mut connectors = config.connectors.clone();
    connectors
        .tools
        .insert("wiki".to_owned(), Default::default());
    let saved = hyperme_core::connector_settings::write_connectors(&text, &connectors).unwrap();
    assert!(saved.contains("wake_word = \"Hyper\""), "{saved}");
    assert!(
        saved.contains("[gardening]\ncleanup = \"local\""),
        "{saved}"
    );
    assert_eq!(parse(&saved).unwrap().unknown_keys().len(), 2);
}

/// Review of PR 333 (low): the rollback note names every section and key added since the 0.1
/// build, so going back never stops at a line the note forgot.
#[test]
fn the_rollback_note_names_everything_added_since_0_1() {
    let note = include_str!("../../../docs/config-rollback.md");
    let added = added_since(CONFIG_0_1, DEFAULT_CONFIG);
    let sections: BTreeSet<&str> = added
        .iter()
        .filter(|a| !a.contains('.'))
        .map(String::as_str)
        .collect();
    for path in &added {
        let (table, key) = known::table_and_key(path);
        let top = table.split('.').next().unwrap_or("");
        let named = if table.is_empty() {
            note.contains(&format!("`[{key}]`"))
        } else if sections.contains(top) {
            // Inside a section the note removes whole.
            true
        } else {
            note.contains(&format!("`{key}"))
        };
        assert!(named, "docs/config-rollback.md does not name {path}");
    }
}

/// The rule knows `fallback`, which Settings writes but the default file cannot show.
#[test]
fn fallback_is_known_although_the_default_file_does_not_show_it() {
    assert_eq!(
        known::near_miss("cleanup.fallbak", &known_now()),
        Some("fallback".to_owned())
    );
}
