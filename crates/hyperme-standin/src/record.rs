//! The record of every request the stand-in receives (R-5, R-6): kept in memory, served at
//! [`CALLS_PATH`] as JSON lines and, when a file is given, appended to it as it grows, so a check
//! reads it after a restart or a crash. A line names the account a token belongs to, never the
//! token. Reads of the record itself are not recorded.

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

/// Where the record is served.
pub const CALLS_PATH: &str = "/rig/calls";

/// What only the tool handler knows about a request, and the account the front server found
/// for its token. The front server puts a clone in the request's extensions; rmcp hands those to
/// the handler, which marks them; the front server reads them when it writes the line.
#[derive(Clone, Default)]
pub(crate) struct Marks(Arc<Mutex<Marked>>);

#[derive(Default)]
struct Marked {
    account: Option<String>,
    scripted: bool,
    forbidden: bool,
}

impl Marks {
    pub(crate) fn set_account(&self, account: Option<String>) {
        self.0.lock().unwrap().account = account;
    }

    pub(crate) fn account(&self) -> Option<String> {
        self.0.lock().unwrap().account.clone()
    }

    pub(crate) fn set_scripted(&self) {
        self.0.lock().unwrap().scripted = true;
    }

    pub(crate) fn set_forbidden(&self) {
        self.0.lock().unwrap().forbidden = true;
    }
}

/// Appends the line that marks a start to a record file a stand-in wrote before: a rig app
/// started again within one run (R-15).
pub(crate) fn start_line(file: &std::path::Path) -> std::io::Result<()> {
    let at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default();
    let mut f = std::fs::OpenOptions::new().append(true).open(file)?;
    writeln!(f, "{}", json!({"at_ms": at_ms, "start": true}))
}

#[derive(Clone)]
pub(crate) struct Record {
    lines: Arc<Mutex<Vec<Value>>>,
    file: Option<PathBuf>,
}

impl Record {
    pub(crate) fn new(file: Option<PathBuf>) -> Self {
        Record {
            lines: Arc::default(),
            file,
        }
    }

    /// Records one request: its method and path, the HTTP status answered, and from its JSON-RPC
    /// `message` the method, the tool and its arguments.
    pub(crate) fn push(
        &self,
        method: &str,
        path: &str,
        status: u16,
        message: &Value,
        marks: &Marks,
    ) {
        let marked = marks.0.lock().unwrap();
        let call = message["method"] == "tools/call";
        let line = json!({
            "at_ms": SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or_default(),
            "method": method,
            "path": path,
            "status": status,
            "rpc": message.get("method").cloned().unwrap_or(Value::Null),
            "tool": if call { message["params"]["name"].clone() } else { Value::Null },
            "arguments": if call { message["params"]["arguments"].clone() } else { Value::Null },
            // An approval's round trip (spec 166): the form's `requestState` the call carries
            // again, and the choice it answers with (spec 975 AC-28).
            "request_state": if call { message["params"]["requestState"].clone() } else { Value::Null },
            "choice": if call {
                message["params"]["inputResponses"]["approval_choice"]["content"]["approval_choice"].clone()
            } else {
                Value::Null
            },
            "account": marked.account,
            "scripted": marked.scripted,
            "forbidden": marked.forbidden,
        });
        let mut lines = self.lines.lock().unwrap();
        if let Some(file) = &self.file {
            // Under the lock, so the file keeps the order of the lines in memory.
            let written = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(file)
                .and_then(|mut f| writeln!(f, "{line}"));
            if let Err(e) = written {
                eprintln!("stand-in: cannot write {}: {e}", file.display());
            }
        }
        lines.push(line);
    }

    pub(crate) fn lines(&self) -> Vec<Value> {
        self.lines.lock().unwrap().clone()
    }

    /// The record as JSON lines, as the file holds it.
    pub(crate) fn text(&self) -> String {
        self.lines()
            .iter()
            .map(|line| format!("{line}\n"))
            .collect()
    }
}
