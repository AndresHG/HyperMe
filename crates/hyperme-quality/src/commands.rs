//! Voice commands in the harness (specs/27-voice-commands, AC-14, slice 10): a set of spoken
//! commands, each with the route it must take (dictation, command or edit), the tool a command
//! must call, and what its fields should say. AC-14 asks for the right route for every sample,
//! the right tool for at least 95%, and fields judged right by the owner for at least 90%; the
//! fields are the owner's call, from `expect`.
//!
//! A set is a folder with `commands.json`:
//!
//! ```json
//! [{"id": "en-add-1", "text": "Hyper, remind me to call the dentist tomorrow at 10",
//!   "route": "command", "tool": "add_tasks", "expect": "title: call the dentist; remind: …"},
//!  {"id": "en-ticket-this-1", "text": "Hyper, create a ticket for this", "selection": "…",
//!   "route": "command", "tool": "create_ticket", "expect": "…"}]
//! ```
//!
//! `text` is what speech heard, before the dictionary (so heard forms of the name such as
//! "Háiper" belong here). `selection` is the selected text, when there is one. `tool` is required
//! for a command and absent otherwise; a question's tool is `answer` or `today`, and words after
//! the name that hold no command take `just_dictation` (the "didn't understand" card).

use std::path::Path;

use serde_json::Value;

/// Where a dictation must go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Pasted as said.
    Dictation,
    /// A command or a question.
    Command,
    /// A voice edit of the selection.
    Edit,
}

/// One spoken command, and what it must become.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSample {
    pub id: String,
    pub text: String,
    pub selection: Option<String>,
    pub route: Route,
    /// The tool a command must call.
    pub tool: Option<String>,
    /// What the fields should say, for the owner's judgement.
    pub expect: String,
}

/// Reads `commands.json` from a set folder.
pub fn load(dir: &Path, only: &[String]) -> Result<Vec<CommandSample>, String> {
    let path = dir.join("commands.json");
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    parse(&text, only).map_err(|e| format!("{}: {e}", path.display()))
}

/// Parses the text of `commands.json`, keeping only the ids in `only` when it is not empty. A
/// command must name its tool, and only a command may.
pub fn parse(text: &str, only: &[String]) -> Result<Vec<CommandSample>, String> {
    let items: Vec<Value> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let field = |item: &Value, name: &str| {
        item[name]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("a command has no {name:?}: {item}"))
    };
    let mut samples = Vec::new();
    for item in &items {
        let id = field(item, "id")?;
        if !only.is_empty() && !only.contains(&id) {
            continue;
        }
        let route = match item["route"].as_str() {
            Some("dictation") => Route::Dictation,
            Some("command") => Route::Command,
            Some("edit") => Route::Edit,
            other => {
                return Err(format!(
                    "{id}: route is dictation, command or edit, not {other:?}"
                ));
            }
        };
        let tool = item["tool"].as_str().map(str::to_owned);
        match (route, &tool) {
            (Route::Command, None) => return Err(format!("{id}: a command names its tool")),
            (Route::Dictation | Route::Edit, Some(tool)) => {
                return Err(format!("{id}: only a command names a tool, not {tool:?}"));
            }
            _ => {}
        }
        samples.push(CommandSample {
            text: field(item, "text")?,
            selection: item["selection"].as_str().map(str::to_owned),
            route,
            tool,
            expect: field(item, "expect")?,
            id,
        });
    }
    Ok(samples)
}
