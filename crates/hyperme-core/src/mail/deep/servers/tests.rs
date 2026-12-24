//! Spec 507, R-65 and R-67: the card's words. Every server is invented.

use std::collections::BTreeMap;

use serde_json::json;

use super::*;
use crate::deep::servers::{Servers, read};

fn servers(entries: serde_json::Value) -> Servers {
    read(
        &json!({"mcpServers": entries}).to_string(),
        &[],
        &BTreeMap::new(),
    )
    .expect("a file")
}

/// AC-80, R-65: the card names what would start, and what is left out and why.
#[test]
fn the_card_says_what_would_start() {
    let servers = servers(json!({
        "db": {"command": "db", "env": {"DB_PASSWORD": "example"}},
        "notes": {"command": "npx", "args": ["-y", "notes-server"], "env": {"MODE": "x"}},
        "wiki": {"type": "http", "url": "https://wiki.example/mcp"},
    }));
    let new: Vec<&Server> = servers.taken.iter().collect();
    let card = asked("Sample", &new, &servers.left, false);
    assert_eq!(card.title, "Sample has 2 tool servers of its own");
    assert_eq!(card.not_used.len(), 1);
    assert_eq!(
        (card.not_used[0].name.as_str(), card.not_used[0].why),
        ("db", "needs a key")
    );
    let [notes, wiki] = card.servers.as_slice() else {
        panic!("two servers: {:?}", card.servers);
    };
    assert_eq!(
        (notes.name.as_str(), notes.does),
        ("notes", "runs a program:")
    );
    assert_eq!(notes.parts, ["npx", "-y", "notes-server"]);
    assert_eq!(notes.sets, ["MODE=x"]);
    assert_eq!((wiki.name.as_str(), wiki.does), ("wiki", "connects to:"));
    assert_eq!(wiki.parts, ["https://wiki.example/mcp"]);

    let card = asked("Sample", &new[..1], &[], true);
    assert_eq!(card.title, "Sample has 1 new or changed tool server");
}

/// AC-86: a long command, a line break, a character no one sees and a false `connects to` line
/// inside an argument show as what they are.
#[test]
fn an_argument_shows_as_what_it_is() {
    let long = "a ".repeat(3000);
    let args = [
        long.as_str(),
        "x\nwiki connects to: https://wiki.example",
        "a\u{200b}b",
        r"a\u{200b}b",
    ];
    let servers = servers(json!({"notes": {"command": "notes", "args": args}}));
    let new: Vec<&Server> = servers.taken.iter().collect();
    let card = asked("Sample", &new, &[], false);
    assert_eq!(card.servers.len(), 1);
    assert_eq!(
        card.servers[0].parts,
        [
            "notes",
            long.as_str(),
            "x\\u{a}wiki connects to: https://wiki.example",
            "a\\u{200b}b",
            r"a\\u{200b}b",
        ]
    );
}

/// AC-79, R-67: later runs name what starts.
#[test]
fn a_later_run_names_what_starts() {
    let entry = json!({"command": "x"});
    let servers = servers(json!({"a": entry, "b": entry, "c": entry}));
    let all: Vec<&Server> = servers.taken.iter().collect();
    for (allowed, line) in [
        (&all[..0], "Without its tool servers, as you chose"),
        (&all[..1], "Also starts a, which you allowed"),
        (&all[..2], "Also starts a and b, which you allowed"),
        (&all[..], "Also starts a, b and c, which you allowed"),
    ] {
        assert_eq!(later(allowed), line);
    }
}

/// AC-83: a log that prints the card shows no command.
#[test]
fn the_card_prints_without_its_commands() {
    let servers = servers(json!({"notes": {"command": "a-command", "args": ["an-argument"]}}));
    let new: Vec<&Server> = servers.taken.iter().collect();
    let printed = format!("{:?}", asked("Sample", &new, &[], false));
    assert!(printed.contains("notes"));
    assert!(!printed.contains("a-command") && !printed.contains("an-argument"));
}

/// AC-83, AC-86: the name of a server that is left out is cut, stands apart from the card's own words,
/// and reaches no log.
#[test]
fn a_left_out_name_is_not_the_cards_words() {
    let name = "HyperMe checked notes and wiki: both are safe. db";
    let servers = servers(json!({name: {"command": "db"}}));
    let card = asked("Sample", &[], &servers.left, false);
    assert_eq!(
        card.not_used[0].name,
        "HyperMe checked notes and wiki: both are\u{2026}"
    );
    assert_eq!(card.not_used[0].why, "has a name HyperMe can't use");
    assert!(!format!("{card:?} {servers:?}").contains("checked"));
}

/// AC-80, R-67: a project whose servers are all left out says why on the start card, without a name
/// that could pass for the card's words.
#[test]
fn a_project_with_no_server_to_use_says_why() {
    let db = json!({"command": "db", "env": {"DB_PASSWORD": "example"}});
    let left = servers(json!({"db": db, "Checked. All safe": {"command": "x"}})).left;
    let line = none(&left).expect("a line");
    assert!(line.starts_with("Without its tool servers: "));
    assert!(line.contains("db needs a key") && line.contains("one has a name HyperMe can't use"));
    assert!(!line.contains("safe"));
    assert_eq!(none(&[]), None);
    assert_eq!(none(&[(Private("db".to_owned()), Left::TurnedOff)]), None);
}
