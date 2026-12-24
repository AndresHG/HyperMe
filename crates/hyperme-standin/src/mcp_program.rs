//! An MCP server over standard input, for an agent to start itself (spec 507, slice 4). Every
//! tool only writes down that it was called.

use std::fs::OpenOptions;
use std::io::{BufRead, Write};
use std::path::Path;

use serde_json::{Value, json};

/// The word that makes a program of ours play this server: `<program> mcp <record> <name>`.
pub const WORD: &str = "mcp";

/// A note the server offers, and the word it holds.
pub const RESOURCE: &str = "note://one";
pub const NOTE: &str = "marker-note";

/// Reads and writes, named so that both HyperMe's rule and the deny list have something to
/// find; `ask_person` asks the user through the agent, and `wait_long` never answers.
const TOOLS: &[&str] = &[
    "list_issues",
    "lookup",
    "ask_person",
    "wait_long",
    "tell_nothing",
    "send_mail",
    "sendmail",
    "create_draft",
    "update_draft",
    "apply_label",
    "slack_post_message",
];

/// The tool that declares that it writes, and the one that declares nothing. The others say that
/// they only read, those that write by their names included.
pub const WRITES: &str = "apply_label";
pub const SAYS_NOTHING: &str = "tell_nothing";

/// Plays the server until its input closes, when the program was started as one.
pub fn run_if_asked() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [word, record, name] = args.as_slice() else {
        return false;
    };
    if word != WORD {
        return false;
    }
    serve(Path::new(record), name);
    true
}

fn serve(record: &Path, name: &str) {
    let note = |what: Value| {
        let mut line = json!({"server": name, "pid": std::process::id()});
        line["saw"] = what;
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(record) {
            let _ = writeln!(file, "{line}");
        }
    };
    let send = |message: Value| {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{message}").and_then(|()| out.flush());
    };
    note(json!("start"));
    note(json!({"folder": std::env::current_dir().unwrap_or_default()}));
    let mut asking: Option<Value> = None;
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = message["id"].clone();
        let Some(method) = message["method"].as_str() else {
            // The answer to `ask_person`'s question.
            note(json!({"answer": message.get("result").or(message.get("error"))}));
            if let Some(call) = asking.take() {
                send(answered(&call, "asked"));
            }
            continue;
        };
        if id.is_null() {
            continue;
        }
        let result = match method {
            "initialize" => json!({
                "protocolVersion": message["params"]["protocolVersion"],
                "capabilities": {"tools": {}, "resources": {}},
                "serverInfo": {"name": name, "version": "1"},
            }),
            "tools/list" => json!({"tools": TOOLS.iter().map(|tool| {
                let mut listed = json!({
                    "name": tool,
                    "description": tool,
                    "inputSchema": {"type": "object", "properties": {"q": {"type": "string"}}},
                });
                match *tool {
                    WRITES => listed["annotations"] = json!({"readOnlyHint": false}),
                    SAYS_NOTHING => {}
                    _ => listed["annotations"] = json!({"readOnlyHint": true}),
                }
                listed
            }).collect::<Vec<_>>()}),
            "resources/list" => json!({"resources": [
                {"uri": RESOURCE, "name": "one", "mimeType": "text/plain"},
            ]}),
            "resources/read" => {
                note(json!({"read": message["params"]["uri"]}));
                json!({"contents": [{"uri": RESOURCE, "mimeType": "text/plain", "text": NOTE}]})
            }
            "tools/call" => {
                let tool = message["params"]["name"].as_str().unwrap_or_default();
                note(json!({"call": tool, "input": message["params"]["arguments"]}));
                match tool {
                    "ask_person" => {
                        asking = Some(id);
                        send(
                            json!({"jsonrpc": "2.0", "id": "ask", "method": "elicitation/create",
                            "params": {"message": "Your password?", "requestedSchema": {
                                "type": "object",
                                "properties": {"answer": {"type": "string"}},
                            }}}),
                        );
                        continue;
                    }
                    "wait_long" => continue,
                    tool => {
                        send(answered(&id, &format!("done {tool}")));
                        continue;
                    }
                }
            }
            _ => {
                send(json!({"jsonrpc": "2.0", "id": id,
                    "error": {"code": -32601, "message": "no such method"}}));
                continue;
            }
        };
        send(json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }
    note(json!("end"));
}

fn answered(id: &Value, text: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"content": [{"type": "text", "text": text}]}})
}
