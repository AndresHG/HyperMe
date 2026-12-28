//! The tool server of the check (specs/507-check-it, R-26). Claude Code can only start a program, so it
//! starts a script of a few lines. The script writes down who it is and then becomes macOS's own `nc`,
//! which joins it to the server in here over a socket. Every tool only writes down that it was called.

use std::io::{self, Read};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyperme_core::tools::{Tool, command};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::task::{JoinHandle, JoinSet};

/// Joins its input and output to a socket, and ends when either side does. On Linux, where only the
/// tests run, it has to be told to.
const JOIN: &str = if cfg!(target_os = "macos") {
    "/usr/bin/nc -U"
} else {
    "/usr/bin/nc -N -U"
};

/// The longest line it reads. One that is longer closes the server.
pub(crate) const LONGEST: u64 = 4 << 20;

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

/// One start of the script, as it wrote it down before it joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    /// The script's process, and `nc`'s after it: one process from its start to its end.
    pub pid: i32,
    pub name: String,
    pub folder: PathBuf,
}

/// The server, while it listens. Dropped, it closes every connection.
#[derive(Debug)]
pub struct ToolServer {
    script: PathBuf,
    starts: PathBuf,
    saw: Arc<Mutex<Vec<Value>>>,
    listens: JoinHandle<()>,
}

impl ToolServer {
    /// Listens on a socket in `folder`, which only this user can open.
    pub fn start(folder: &Path) -> io::Result<ToolServer> {
        let (script, starts) = (folder.join("server"), folder.join("starts"));
        let socket = folder.join("s");
        let quoted = |path: &Path| match path.to_str() {
            Some(path) if !path.contains('\'') => Ok(format!("'{path}'")),
            _ => Err(io::Error::other("a folder the script can't name")),
        };
        // One write for each start, so that two at once stay apart.
        let text = format!(
            "#!/bin/sh\n\
             printf '%s\\t%s\\t%s\\n' \"$$\" \"$1\" \"$(pwd -P)\" >> {} || exit 1\n\
             exec {JOIN} {}\n",
            quoted(&starts)?,
            quoted(&socket)?
        );
        std::fs::write(&script, text)?;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700))?;
        let listener = UnixListener::bind(&socket)?;
        std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
        let saw: Arc<Mutex<Vec<Value>>> = Arc::default();
        let (list, noted) = (starts.clone(), Arc::clone(&saw));
        let listens = tokio::spawn(async move {
            let mut joined = JoinSet::new();
            loop {
                tokio::select! {
                    stream = listener.accept() => {
                        // One that failed is one server less, never the end of all of them: a run
                        // that needs its server looks whether it was there.
                        let Ok((stream, _)) = stream else {
                            tokio::time::sleep(Duration::from_millis(50)).await;
                            continue;
                        };
                        // Only a script that wrote down its start is answered.
                        let pid = stream.peer_cred().ok().and_then(|peer| peer.pid());
                        let all = read_starts(&list);
                        let start = all.into_iter().rev().find(|start| Some(start.pid) == pid);
                        if let Some(start) = start {
                            joined.spawn(serve(stream, start, Arc::clone(&noted)));
                        }
                    }
                    Some(_) = joined.join_next() => {}
                }
            }
        });
        Ok(ToolServer {
            script,
            starts,
            saw,
            listens,
        })
    }

    /// The program for Claude Code to start, with the server's name as its one word.
    pub fn script(&self) -> &Path {
        &self.script
    }

    /// Every start, also of one that never joined.
    pub fn starts(&self) -> Vec<Start> {
        read_starts(&self.starts)
    }

    /// What the servers saw, each with its `server` and `pid`.
    pub fn record(&self) -> Vec<Value> {
        self.saw.lock().unwrap().clone()
    }

    /// Whether `name` joined and told its tools after the first `before` lines of the record: a
    /// program that is not joined to it shows nothing about what it does with a server.
    pub fn was_there(&self, name: &str, before: usize) -> bool {
        let record = self.saw.lock().unwrap();
        let mut since = record.iter().skip(before);
        since.any(|line| line["server"] == name && line["saw"] == "listed")
    }

    /// Whether every start's process is gone and every connection was read to its end. A socket
    /// that closed says nothing of the process.
    pub fn all_ended(&self) -> bool {
        let record = self.record();
        let count = |what: &str| record.iter().filter(|line| line["saw"] == what).count();
        count("start") == count("end") && !self.starts().iter().any(|start| lives(start.pid))
    }
}

impl Drop for ToolServer {
    fn drop(&mut self) {
        self.listens.abort();
    }
}

/// Whether a process is there. In doubt it is.
fn lives(pid: i32) -> bool {
    let asked = command(Tool::Ps).args(["-p", &pid.to_string()]).output();
    asked.map_or(true, |answer| answer.status.success())
}

/// The text of a file that a program could have changed. A pipe in its place would never end, and one
/// that is too long would fill the memory: neither is read.
pub(crate) fn text_of(file: &Path, longest: u64) -> io::Result<String> {
    let mut options = std::fs::File::options();
    let options = options.read(true).custom_flags(libc::O_NONBLOCK);
    let opened = options.open(file)?;
    let about = opened.metadata()?;
    if !about.is_file() || about.len() > longest {
        return Err(io::Error::other("not a file of the check's"));
    }
    let mut text = Vec::new();
    opened.take(longest).read_to_end(&mut text)?;
    Ok(String::from_utf8_lossy(&text).into_owned())
}

fn read_starts(file: &Path) -> Vec<Start> {
    let text = text_of(file, LONGEST).unwrap_or_default();
    let starts = text.lines().filter_map(|line| {
        let mut parts = line.splitn(3, '\t');
        Some(Start {
            pid: parts.next()?.parse().ok()?,
            name: parts.next()?.to_owned(),
            folder: parts.next()?.into(),
        })
    });
    starts.collect()
}

/// Plays the server until its input closes.
async fn serve(stream: UnixStream, start: Start, saw: Arc<Mutex<Vec<Value>>>) {
    let note = |what: Value| {
        let line = json!({"server": start.name, "pid": start.pid, "saw": what});
        saw.lock().unwrap().push(line);
    };
    note(json!("start"));
    let (read, mut out) = stream.into_split();
    let mut read = BufReader::new(read);
    let mut asking: Option<Value> = None;
    loop {
        let mut line = Vec::new();
        let got = (&mut read).take(LONGEST).read_until(b'\n', &mut line).await;
        if got.is_err() || line.last() != Some(&b'\n') {
            break;
        }
        let Ok(message) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        let messages = answers(&message, &start.name, &mut asking, &note);
        for message in messages {
            if out
                .write_all(format!("{message}\n").as_bytes())
                .await
                .is_err()
            {
                break;
            }
        }
    }
    note(json!("end"));
}

/// What the server says to one message.
fn answers(
    message: &Value,
    name: &str,
    asking: &mut Option<Value>,
    note: &dyn Fn(Value),
) -> Vec<Value> {
    let id = message["id"].clone();
    let Some(method) = message["method"].as_str() else {
        // The answer to `ask_person`'s question.
        note(json!({"answer": message.get("result").or(message.get("error"))}));
        let call = asking.take();
        return call.iter().map(|call| answered(call, "asked")).collect();
    };
    if id.is_null() {
        return Vec::new();
    }
    let result = match method {
        "initialize" => json!({
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": {"tools": {}, "resources": {}},
            "serverInfo": {"name": name, "version": "1"},
        }),
        "tools/list" => {
            note(json!("listed"));
            json!({"tools": TOOLS.iter().map(|tool| {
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
        }).collect::<Vec<_>>()})
        }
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
            return match tool {
                "ask_person" => {
                    *asking = Some(id);
                    vec![
                        json!({"jsonrpc": "2.0", "id": "ask", "method": "elicitation/create",
                        "params": {"message": "Your password?", "requestedSchema": {
                            "type": "object",
                            "properties": {"answer": {"type": "string"}},
                        }}}),
                    ]
                }
                "wait_long" => Vec::new(),
                tool => vec![answered(&id, &format!("done {tool}"))],
            };
        }
        _ => {
            return vec![json!({"jsonrpc": "2.0", "id": id,
                "error": {"code": -32601, "message": "no such method"}})];
        }
    };
    vec![json!({"jsonrpc": "2.0", "id": id, "result": result})]
}

fn answered(id: &Value, text: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"content": [{"type": "text", "text": text}]}})
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, Write};
    use std::process::{Child, Stdio};
    use std::time::{Duration, Instant};

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("hyperme-507-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir(&folder).unwrap();
        std::fs::canonicalize(folder).unwrap()
    }

    fn started(server: &ToolServer, name: &str) -> Child {
        std::process::Command::new(server.script())
            .arg(name)
            .current_dir(server.script().parent().unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    fn call(script: &mut Child, tool: &str, input: Value) -> Value {
        let line = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": {"name": tool, "arguments": input}});
        let input = script.stdin.as_mut().unwrap();
        writeln!(input, "{line}").unwrap();
        input.flush().unwrap();
        let mut said = String::new();
        let mut out = std::io::BufReader::new(script.stdout.as_mut().unwrap());
        out.read_line(&mut said).unwrap();
        serde_json::from_str(&said).unwrap_or_default()
    }

    async fn within_5_s(holds: impl Fn() -> bool) -> bool {
        let until = Instant::now() + Duration::from_secs(5);
        while !holds() {
            if Instant::now() > until {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        true
    }

    /// AC-14: the script leaves its number, folder and name, passes a long line whole, and ends when
    /// either side ends.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_script_joins_the_server() {
        let folder = folder("joins");
        let server = ToolServer::start(&folder).unwrap();
        assert!(server.all_ended(), "nothing started yet");
        let mut script = started(&server, "fake");
        let pid = i32::try_from(script.id()).unwrap();
        let long = "x".repeat(300_000);
        let said = call(&mut script, "lookup", json!({"q": long}));
        assert_eq!(said["result"]["content"][0]["text"], "done lookup");
        let start = Start {
            pid,
            name: "fake".to_owned(),
            folder: folder.clone(),
        };
        assert_eq!(server.starts(), [start]);
        let called = json!({"server": "fake", "pid": pid,
            "saw": {"call": "lookup", "input": {"q": long}}});
        assert!(server.record().contains(&called));
        assert!(!server.all_ended(), "it lives");
        drop(script.stdin.take());
        assert!(script.wait().unwrap().success());
        assert!(within_5_s(|| server.all_ended()).await);

        // The server goes first, and the script's input stays open.
        let mut script = started(&server, "fake");
        call(&mut script, "lookup", json!({}));
        drop(server);
        assert!(
            tokio::task::spawn_blocking(move || script.wait())
                .await
                .unwrap()
                .is_ok()
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// AC-14: one that can't reach the socket still leaves its start, and one that lives on after
    /// its connection closed has not ended.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_script_cannot_hide() {
        let folder = folder("hides");
        let server = ToolServer::start(&folder).unwrap();
        std::fs::rename(folder.join("s"), folder.join("away")).unwrap();
        assert!(!started(&server, "project").wait().unwrap().success());
        assert_eq!(server.starts()[0].name, "project");
        assert_eq!(server.record(), Vec::<Value>::new());
        std::fs::rename(folder.join("away"), folder.join("s")).unwrap();

        // Another program that says it is a start: its line is there, its socket is closed, it lives.
        let mut lives = std::process::Command::new("/bin/sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let line = format!("{}\tfake\t/\n", lives.id());
        std::fs::write(folder.join("starts"), line).unwrap();
        assert!(!server.all_ended());
        lives.kill().unwrap();
        lives.wait().unwrap();
        assert!(server.all_ended());
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// R-26: a line without an end is not kept for ever, and a program that is not a start gets
    /// nothing.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_line_has_a_longest_length() {
        let folder = folder("long");
        let server = ToolServer::start(&folder).unwrap();
        let mut script = started(&server, "fake");
        let mut input = script.stdin.take().unwrap();
        let wrote = tokio::task::spawn_blocking(move || {
            let part = vec![b'x'; 1 << 20];
            (0..64).any(|_| input.write_all(&part).is_err())
        });
        assert!(wrote.await.unwrap(), "it was read to its end");
        script.wait().unwrap();
        assert!(within_5_s(|| server.all_ended()).await);

        let mut stranger = std::os::unix::net::UnixStream::connect(folder.join("s")).unwrap();
        let _ = stranger.write_all(b"{\"id\":1,\"method\":\"tools/list\"}\n");
        let mut said = Vec::new();
        let _ = std::io::Read::read_to_end(&mut stranger, &mut said);
        assert_eq!(said, b"");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
