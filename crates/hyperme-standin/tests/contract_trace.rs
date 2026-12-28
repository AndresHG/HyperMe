//! The contract check's trace, for a rule that did not hold (spec 507, Check it, slice 0).
#![cfg(unix)]

use hyperme_standin::contract::{self, Limits};
use hyperme_standin::trace;
use serde_json::Value;

const FAKE: &str = env!("CARGO_BIN_EXE_fake_agent");

/// AC-58: a rule that breaks leaves what the agent said and what the model was asked, up to its
/// row, and nothing of the instructions or the tools' own words.
#[tokio::test(flavor = "multi_thread")]
async fn a_broken_rule_leaves_what_was_said() {
    let folder = std::env::temp_dir().join(format!("hyperme-507-{}-trace", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("work")).unwrap();
    std::fs::copy(FAKE, folder.join("claude")).unwrap();
    std::fs::write(folder.join("fault"), "a result is text").unwrap();
    trace::to(&folder.join("trace.txt")).unwrap();
    let program = folder.join("claude");
    let found = contract::check(&program, &folder.join("work"), None, Limits::default()).await;
    assert!(!found.unwrap().passed());

    let text = std::fs::read_to_string(folder.join("trace.txt")).unwrap();
    let lines: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let row = lines
        .iter()
        .position(|line| line["row"]["name"] == "a result is text")
        .unwrap();
    assert_eq!(lines[row]["row"]["holds"], false);
    for what in ["run", "agent", "asked", "told"] {
        assert!(
            lines[..row].iter().any(|line| line.get(what).is_some()),
            "{what}"
        );
    }
    assert!(lines.iter().any(|line| line.get("servers").is_some()));
    for line in &lines {
        if let Some(asked) = line.get("asked") {
            let names: Vec<&String> = asked.as_object().unwrap().keys().collect();
            assert_eq!(names, ["count", "found", "last", "tools"], "{asked}");
        }
    }
    // Where a word was found says which part of the request it stood in.
    assert!(text.contains("]: marker-readme\"") || text.contains(".content: marker-readme\""));
    std::fs::remove_dir_all(folder).unwrap();
}
