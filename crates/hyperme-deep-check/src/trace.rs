//! What a contract check saw, written down as it goes, for a person who has to find out why a rule
//! did not hold. Only when it is asked for, which the app never does. The headers of a request, where
//! a login would be, are never given to it. The account that Claude Code names is left out, and so
//! is what it says about itself: its instructions, its commands, and all of its tools but the names.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use serde_json::{Map, Value, json};

static TO: Mutex<Option<File>> = Mutex::new(None);

/// The longest text that is kept whole, in characters.
const LONGEST: usize = 600;
const LEFT_OUT: [&str; 9] = [
    "account",
    "system",
    "commands",
    "slash_commands",
    "agents",
    "models",
    "skills",
    "description",
    "input_schema",
];

/// From now on, every line goes to this file, which must not be there yet.
pub fn to(path: &Path) -> std::io::Result<()> {
    *TO.lock().unwrap() = Some(File::create_new(path)?);
    Ok(())
}

/// A request to the model: its last message, the names of its tools, and where in all of it each of
/// the check's `own` words stands. A text of the message with none of them is
/// Claude Code's, and is left out; what a tool answered is kept.
pub(crate) fn asked(body: impl FnOnce() -> Value, own: &[&str]) {
    if TO.lock().unwrap().is_none() {
        return;
    }
    let body = &body();
    let list = |name: &str| body[name].as_array().map_or(&[][..], Vec::as_slice);
    let mut last = list("messages").last().cloned().unwrap_or_default();
    let ours = |text: &str| own.iter().any(|word| text.contains(word));
    match last.get_mut("content") {
        Some(Value::String(text)) if !ours(text) => "left out".clone_into(text),
        Some(Value::Array(blocks)) => {
            for block in blocks {
                if let Some(Value::String(text)) = block.get_mut("text")
                    && !ours(text)
                {
                    "left out".clone_into(text);
                }
            }
        }
        _ => {}
    }
    let tools: Vec<&Value> = list("tools").iter().map(|tool| &tool["name"]).collect();
    let mut found = Vec::new();
    places(body, "", own, &mut found);
    let count = list("messages").len();
    line(
        "asked",
        &json!({"count": count, "found": found, "last": last, "tools": tools}),
    );
}

/// Where each word stands: "system[1].text: marker-one".
fn places(value: &Value, at: &str, words: &[&str], found: &mut Vec<String>) {
    match value {
        Value::String(text) => {
            let words = words.iter().filter(|word| text.contains(**word));
            found.extend(words.map(|word| format!("{at}: {word}")));
        }
        Value::Array(all) => {
            for (number, one) in all.iter().enumerate() {
                places(one, &format!("{at}[{number}]"), words, found);
            }
        }
        Value::Object(fields) => {
            for (name, one) in fields {
                let dot = if at.is_empty() { "" } else { "." };
                places(one, &format!("{at}{dot}{name}"), words, found);
            }
        }
        _ => {}
    }
}

pub(crate) fn line(what: &str, value: &Value) {
    if let Some(file) = &mut *TO.lock().unwrap() {
        let line = Map::from_iter([(what.to_owned(), short(value))]);
        // A trace that cannot be written changes nothing of the check.
        let _ = writeln!(file, "{}", Value::Object(line));
    }
}

fn short(value: &Value) -> Value {
    match value {
        Value::String(text) if text.chars().count() > LONGEST => {
            let start: String = text.chars().take(LONGEST).collect();
            Value::String(format!("{start}… (cut)"))
        }
        Value::Array(all) => all.iter().map(short).collect(),
        Value::Object(fields) => {
            let fields = fields.iter().map(|(name, value)| {
                let value = if LEFT_OUT.contains(&name.as_str()) {
                    Value::String("left out".to_owned())
                } else {
                    short(value)
                };
                (name.clone(), value)
            });
            Value::Object(fields.collect())
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AC-58: what Claude Code says about itself, and the account it names, are not kept; a word of
    /// the check's is found wherever it stands.
    #[test]
    fn only_our_own_words_are_kept() {
        let file = std::env::temp_dir().join(format!("hyperme-507-{}-words", std::process::id()));
        let _ = std::fs::remove_file(&file);
        to(&file).unwrap();
        assert!(to(&file).is_err(), "a file that is there is never emptied");
        let body = json!({
            "system": [{"text": "its instructions"}, {"text": "and marker-one"}],
            "tools": [{"name": "Read", "description": "its words"}],
            "messages": [{"role": "user", "content": [
                {"type": "text", "text": "its reminder"},
                {"type": "text", "text": "ours: marker-one"},
            ]}],
        });
        asked(|| body.clone(), &["marker-one"]);
        // A message can be one text, not a list of them.
        for text in ["its whole message", "ours in one text: marker-one"] {
            let body = json!({"messages": [{"role": "user", "content": text}]});
            asked(|| body.clone(), &["marker-one"]);
        }
        // Shapes nobody expects end nothing.
        for odd in [
            json!(null),
            json!({"messages": ["a"]}),
            json!({"messages": [{"content": ["a", 1]}]}),
        ] {
            asked(|| odd.clone(), &["marker-one"]);
        }
        line(
            "agent",
            &json!({"account": {"email": "ana@example.com"}, "slash_commands": ["its"]}),
        );
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        for ours in [
            "ours: marker-one",
            "ours in one text",
            "system[1].text: marker-one",
            "\"Read\"",
        ] {
            assert!(text.contains(ours), "{ours}: {text}");
        }
        for theirs in ["its", "ana@example.com"] {
            assert!(!text.contains(theirs), "{theirs}: {text}");
        }
    }
}
