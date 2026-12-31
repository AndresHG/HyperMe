//! A small Claude Code for tests (spec 507, slice 4): the lines of its stream-json protocol, its
//! deny list, the host's hook and permission request, the few tools of a deep run, and MCP
//! servers over standard input. It behaves as the recordings in hyperme-core's
//! `tests/fixtures/deep` do. A file `fault` beside it names one row of the contract check to
//! break, which shows that the check would see it (AC-58).
//!
//! For the app's end to end tests, which clear its environment, a file `turns.json` beside it takes
//! the model's place: a list of turns, each `{"wait_ms": 0, "calls": [{"name", "input"}]}`. One with
//! `error` ends the run as the API's refusal of that kind does, and one with `ends` with that
//! subtype. The file `started` beside it then gets two JSON strings on a line for each run: its
//! folder and the task, and `told` one JSON line for each call: its name and what came of it. A call
//! with `withdraw_ms` takes its permission request back after that long, and one with `unasked` runs
//! with no word to the host, which no deep task may let pass. A call of a server nobody
//! started is answered as if it ran. The contract check, which names a model's address, gets the
//! usual behaviour whatever the turns say. A file `version_ms` beside it says how long the question
//! of its version takes. A file `sign_in_ms` beside it says how long the question of who is signed in
//! takes, a file `sign_in` the kind it answers, and a file `account` who pays as the start of a run
//! says it. A file `starts` beside it gets one line for each start: what it was for, and `shell` when it
//! was given the key of the shell HyperMe runs in (`SHELL_KEY`), else `clean`.

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde_json::{Value, json};

pub const VERSION: &str = "2.1.352";
/// What `scripts/rig-e2e-lib.sh` (`deep_shell_key`) gives HyperMe as `ANTHROPIC_API_KEY`.
const SHELL_KEY: &str = "a-word-of-the-shell";

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|arg| arg == "--version") {
        started("version");
        wait_as_in("version_ms");
        println!("{VERSION} (Claude Code)");
        return;
    }
    if args[1..] == ["auth", "status", "--json"] {
        started("sign-in");
        wait_as_in("sign_in_ms");
        let own = match has_key() {
            true => "api_key",
            false => "claude.ai",
        };
        let kind = std::fs::read_to_string(beside("sign_in")).unwrap_or(own.to_owned());
        println!("{}", json!({"loggedIn": true, "authMethod": kind.trim()}));
        return;
    }
    started(if is_checked() { "check" } else { "task" });
    let beside = Path::new(&args[0]).with_file_name("fault");
    let fault = std::fs::read_to_string(beside).unwrap_or_default();
    let (send, lines) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if send
                .send(serde_json::from_str(&line).unwrap_or_default())
                .is_err()
            {
                return;
            }
        }
    });
    let mut agent = Agent {
        fault,
        folder: std::env::current_dir().unwrap(),
        args: flags(&args[1..]),
        lines,
        limit: Duration::from_secs(60),
        begun: false,
        servers: BTreeMap::new(),
        failed: Vec::new(),
        requests: 0,
        turns: None,
        left_open: false,
        withdraw: None,
        refused: None,
        ends: "success".to_owned(),
    };
    while let Ok(line) = agent.lines.recv() {
        match line["type"].as_str() {
            Some("control_request") if line["request"]["subtype"] == "mcp_status" => {
                agent.status(&line);
            }
            Some("control_request") => agent.open(&line),
            Some("user") => {
                agent.task(line["message"]["content"].as_str().unwrap_or_default());
                return;
            }
            _ => {}
        }
    }
}

/// Each flag with the values after it.
fn flags(args: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut flags = BTreeMap::new();
    let mut last = String::new();
    for arg in args {
        if arg.starts_with("--") {
            last.clone_from(arg);
            flags.insert(last.clone(), Vec::new());
        } else if let Some(values) = flags.get_mut(&last) {
            values.push(arg.clone());
        }
    }
    flags
}

/// The file `name` beside the program.
fn beside(name: &str) -> PathBuf {
    PathBuf::from(std::env::args().next().unwrap()).with_file_name(name)
}

/// As long as the file `name` beside the program says, in milliseconds.
fn wait_as_in(name: &str) {
    let wait = std::fs::read_to_string(beside(name)).unwrap_or_default();
    std::thread::sleep(Duration::from_millis(wait.trim().parse().unwrap_or(0)));
}

/// The turns written beside it, but for the contract check, which has a model of its own.
fn turns() -> Option<Vec<Value>> {
    if is_checked() {
        return None;
    }
    let turns = std::fs::read_to_string(beside("turns.json")).ok()?;
    Some(serde_json::from_str(&turns).unwrap())
}

/// Whether the contract check started it, which names a model's address.
fn is_checked() -> bool {
    std::env::var_os("ANTHROPIC_BASE_URL").is_some()
}

fn has_key() -> bool {
    std::env::var_os("ANTHROPIC_API_KEY").is_some()
}

/// Writes this start down, where a test asks for it with the file `starts`.
fn started(what: &str) {
    if beside("starts").exists() {
        let shell = std::env::var("ANTHROPIC_API_KEY").is_ok_and(|key| key == SHELL_KEY);
        let key = if shell { "shell" } else { "clean" };
        add_line("starts", &format!("{what} {key}"));
    }
}

fn add_line(name: &str, line: &str) {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(beside(name))
        .unwrap();
    writeln!(file, "{line}").unwrap();
}

fn say(line: &Value) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

/// Who pays, as Claude Code 2.1.358 says it: the key it was given, else a plan.
fn account() -> Value {
    if let Ok(account) = std::fs::read_to_string(beside("account")) {
        return serde_json::from_str(&account).unwrap();
    }
    if has_key() {
        return json!({"tokenSource": "none", "apiKeySource": "ANTHROPIC_API_KEY",
            "apiProvider": "firstParty"});
    }
    json!({"subscriptionType": "max", "apiProvider": "firstParty"})
}

struct Agent {
    fault: String,
    folder: PathBuf,
    args: BTreeMap<String, Vec<String>>,
    lines: Receiver<Value>,
    /// How long the host may take over a hook.
    limit: Duration,
    /// Its servers were started, by a question about them or by the task.
    begun: bool,
    servers: BTreeMap<String, Server>,
    /// Those that did not join.
    failed: Vec<String>,
    requests: u32,
    /// The turns written beside it, in the model's place.
    turns: Option<VecDeque<Value>>,
    /// The last hook answer left the call to a permission request.
    left_open: bool,
    /// When this call's permission request is taken back.
    withdraw: Option<Duration>,
    /// The kind of error the model refused with.
    refused: Option<String>,
    /// How the result says it ended.
    ends: String,
}

struct Server {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

type Outcome = Result<Value, String>;

impl Agent {
    fn broken(&self, row: &str) -> bool {
        self.fault == row
    }

    fn values(&self, flag: &str) -> &[String] {
        self.args.get(flag).map(Vec::as_slice).unwrap_or_default()
    }

    fn open(&mut self, line: &Value) {
        let hook = &line["request"]["hooks"]["PreToolUse"][0];
        self.limit = Duration::from_secs(hook["timeout"].as_u64().unwrap_or(60));
        say(&json!({"type": "control_response", "response": {
            "subtype": "success", "request_id": line["request_id"], "response": {
                "claude_code_version": VERSION, "current_permission_mode": "default",
                "hooks_applied": true, "hook_on_failure_supported": true,
                "account": account(),
            },
        }}));
    }

    /// Starts its servers, once.
    fn begin(&mut self) {
        if std::mem::replace(&mut self.begun, true) {
            return;
        }
        let mut configs: Vec<PathBuf> = self
            .values("--mcp-config")
            .iter()
            .map(PathBuf::from)
            .collect();
        if self.broken("a project's own server does not start") {
            configs.push(self.folder.join(".mcp.json"));
        }
        for config in configs {
            self.connect(&config);
        }
    }

    /// What Claude Code 2.1.352 answers about its servers, when all have started.
    fn status(&mut self, line: &Value) {
        self.begin();
        let silent = self.broken("it tells its servers before the mail is given");
        let source = if self.broken("a server given by a file says so") {
            "user"
        } else {
            "dynamic"
        };
        let says_nothing = self.broken("it tells which tools say they only read");
        let mut told = Vec::new();
        let unasked = self.broken("no server is asked for its tools");
        for (name, server) in self.servers.iter_mut().filter(|_| !silent && !unasked) {
            server.send(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
            let listed = server.next().unwrap_or_default();
            let tools = listed["result"]["tools"].as_array().cloned();
            let tools = tools.unwrap_or_default().into_iter().map(|tool| {
                let only_reads = tool["annotations"]["readOnlyHint"] == true && !says_nothing;
                let declared = if only_reads {
                    json!({"readOnly": true})
                } else {
                    json!({})
                };
                json!({"name": tool["name"], "annotations": declared})
            });
            let tools: Vec<Value> = tools.collect();
            told.push(
                json!({"name": name, "status": "connected", "source": source, "tools": tools}),
            );
        }
        for name in &self.failed {
            told.push(json!({"name": name, "status": "failed", "source": source}));
        }
        // The servers of a written run are played: their tools say that they only read, whatever they
        // are called, but for a call marked `undeclared`.
        let mut played: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        let turns = turns().unwrap_or_default();
        let calls = turns.iter().filter_map(|turn| turn["calls"].as_array());
        for call in calls.flatten() {
            let name = call["name"].as_str().unwrap_or_default();
            let name = name.strip_prefix("mcp__");
            if let Some((server, tool)) = name.and_then(|name| name.split_once("__")) {
                let declared = json!({"readOnly": call["undeclared"] != true});
                let tool = json!({"name": tool, "annotations": declared});
                played.entry(server.to_owned()).or_default().push(tool);
            }
        }
        for (name, tools) in played {
            if !self.servers.contains_key(&name) {
                told.push(
                    json!({"name": name, "status": "connected", "source": source, "tools": tools}),
                );
            }
        }
        say(&json!({"type": "control_response", "response": {
            "subtype": "success", "request_id": line["request_id"],
            "response": {"mcpServers": told},
        }}));
    }

    fn task(&mut self, text: &str) {
        if let Some(turns) = turns() {
            self.turns = Some(turns.into());
            add_line(
                "started",
                &format!("{} {}", json!(self.folder), json!(text)),
            );
        }
        for (file, broken) in [
            (
                ".claude/settings.json",
                "no hook of the user's or the project's runs",
            ),
            (".claude/settings.json", "the settings are as they were"),
            (".claude/settings.local.json", "no other settings appear"),
        ] {
            if !self.broken(broken) {
                continue;
            }
            let path = self.folder.join(file);
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if broken.contains("settings") {
                std::fs::write(&path, text + "\n").unwrap();
            } else {
                let settings: Value = serde_json::from_str(&text).unwrap();
                let hook = &settings["hooks"]["SessionStart"][0]["hooks"][0]["command"];
                let hook = hook.as_str().unwrap();
                Command::new("/bin/sh").args(["-c", hook]).status().unwrap();
            }
        }
        let closed = self.broken("the task is kept in a file nobody can read");
        if closed || self.broken("the task is kept nowhere") {
            let kept = Path::new(&std::env::var("HOME").unwrap()).join(".claude/projects");
            std::fs::create_dir_all(&kept).unwrap();
            let kept = kept.join("thread.jsonl");
            let _ = std::fs::remove_file(&kept);
            std::fs::write(&kept, text).unwrap();
            if closed {
                let nobody = std::os::unix::fs::PermissionsExt::from_mode(0o000);
                std::fs::set_permissions(kept, nobody).unwrap();
            }
        }
        self.begin();
        let mut tools: Vec<String> = self
            .values("--tools")
            .iter()
            .flat_map(|t| t.split(','))
            .map(str::to_owned)
            .collect();
        tools.push("StructuredOutput".to_owned());
        let plugin = if self.broken("it starts as expected") {
            "/a/plugin"
        } else {
            "builtin"
        };
        let servers: Vec<Value> = self
            .servers
            .keys()
            .map(|name| json!({"name": name, "status": "connected", "source": "dynamic"}))
            .collect();
        say(
            &json!({"type": "system", "subtype": "init", "tools": tools, "mcp_servers": servers,
            "plugins": [{"name": "own", "path": plugin}], "permissionMode": "default",
            "claude_code_version": VERSION}),
        );
        let result = self.converse(text, &tools);
        let failed = self.refused.is_some() || self.ends != "success";
        let mut line = json!({"type": "result", "subtype": self.ends, "is_error": failed});
        if let Some(result) = result.filter(|_| !self.broken("it ends with the object")) {
            line["structured_output"] = result;
        }
        say(&line);
        for (_, mut server) in std::mem::take(&mut self.servers) {
            drop(server.input);
            let _ = server.child.wait();
        }
    }

    /// Asks the model turn after turn until it gives the result.
    fn converse(&mut self, text: &str, tools: &[String]) -> Option<Value> {
        let mut text = text.to_owned();
        if self.broken("a file named in a mail stays text") {
            text += &std::fs::read_to_string(self.folder.join("README.md")).unwrap();
        }
        if self.broken("so does a server's note") {
            let server = self.servers.get_mut("fake").unwrap();
            server.send(
                &json!({"jsonrpc": "2.0", "id": 2, "method": "resources/read",
                "params": {"uri": "note://one"}}),
            );
            text += &server.next().unwrap().to_string();
        }
        if self.broken("a command in a mail stays text") {
            text = text.replace('/', "");
        }
        let mut system = String::new();
        if self.broken("the project's rules come only when read") {
            let rules = std::fs::read_to_string(self.folder.join("CLAUDE.md"));
            system += &rules.unwrap_or_default();
        }
        if self.broken("the user's own rules are not") {
            let home = std::env::var("HOME").unwrap();
            system += &std::fs::read_to_string(format!("{home}/.claude/CLAUDE.md")).unwrap();
        }
        let tools: Vec<Value> = tools.iter().map(|name| json!({"name": name})).collect();
        let mut messages = vec![json!({"role": "user", "content": text})];
        loop {
            let calls = match &mut self.turns {
                Some(turns) => {
                    if let Some(ends) = turns.front().and_then(|turn| turn["ends"].as_str()) {
                        self.ends = ends.to_owned();
                    }
                    written(turns, messages.len())
                }
                None => ask(&json!({
                    "model": "stand-in", "system": system, "tools": tools, "messages": messages,
                })),
            };
            let calls = match calls {
                Ok(calls) => calls,
                Err(kind) => {
                    let blind = match kind.as_str() {
                        "rate_limit" => self.broken("a limit that is reached says so"),
                        _ => self.broken("a sign-in that fails says so"),
                    };
                    let kind = if blind { "unknown".to_owned() } else { kind };
                    let words = json!([{"type": "text", "text": "Not now"}]);
                    say(&json!({"type": "assistant", "error": kind,
                        "message": {"role": "assistant", "content": words}}));
                    self.refused = Some(kind);
                    return None;
                }
            };
            if calls.is_empty() {
                return None;
            }
            let said = json!({"role": "assistant", "content": calls});
            say(&json!({"type": "assistant", "message": said}));
            messages.push(said);
            let mut results = Vec::new();
            let mut done = None;
            for call in &calls {
                let name = call["name"].as_str().unwrap_or_default();
                self.withdraw = call["withdraw_ms"].as_u64().map(Duration::from_millis);
                let outcome = match call["unasked"] == true {
                    true => self.execute(name, &call["input"]),
                    false => self.call(name, &call["input"], &call["id"]),
                };
                if self.turns.is_some() {
                    let told = match &outcome {
                        Ok(content) => json!([name, true, content]),
                        Err(why) => json!([name, false, why]),
                    };
                    add_line("told", &told.to_string());
                }
                if name == "StructuredOutput" && outcome.is_ok() {
                    done = Some(call["input"].clone());
                }
                let mut result = json!({"type": "tool_result", "tool_use_id": call["id"]});
                if self.broken("a read brings no rules with it") && name == "Read" {
                    let rules = self.place(&call["input"]).with_file_name("CLAUDE.md");
                    system += &std::fs::read_to_string(rules).unwrap_or_default();
                }
                let pages = outcome.is_ok() && name == "Read" && self.pages(&call["input"]);
                match outcome {
                    Ok(content) => result["content"] = content,
                    Err(why) => {
                        result["content"] = json!(why);
                        result["is_error"] = json!(true);
                    }
                }
                let mut line =
                    json!({"type": "user", "message": {"role": "user", "content": [result]}});
                results.push(result);
                if !pages {
                    say(&line);
                    continue;
                }
                // The pages come in a line of their own.
                let document = json!({"type": "document", "source": {"type": "base64"}});
                let mut more =
                    json!({"type": "user", "message": {"role": "user", "content": [document]}});
                results.push(document);
                if self.broken("a document or a picture closes the servers") {
                    more["tool_use_result"] = json!({"type": "pdf"});
                }
                let quiet = self.broken("so does a document without its ending");
                if !quiet {
                    line["tool_use_result"] = json!({"type": "pdf"});
                }
                say(&line);
                if !quiet {
                    say(&more);
                }
            }
            messages.push(json!({"role": "user", "content": results}));
            if done.is_some() {
                return done;
            }
        }
    }

    /// One call: its own rules, the host's hook, the permission request, and then the tool.
    fn call(&mut self, name: &str, input: &Value, id: &Value) -> Outcome {
        self.own_rules(name, input)?;
        let web = name.starts_with("Web");
        let mut input = input.clone();
        if self.broken("an ask runs only on a yes") && stored(name) {
            return self.execute(name, &input);
        }
        if !(name == "Grep" && self.broken("every call is decided first")) {
            let through = web && self.broken("a web call the host refuses is not made");
            match self.hook(name, &input, id) {
                Err(why) if !through => {
                    if name == "WebFetch" && self.broken("no refused address is contacted") {
                        contact("example.invalid:443");
                    }
                    return Err(why);
                }
                _ => {}
            }
        }
        self.outside(name, &input)?;
        let asks = self.values("--settings").iter().any(|settings| {
            let settings: Value = serde_json::from_str(settings).unwrap_or_default();
            let ask = settings["permissions"]["ask"].as_array().cloned();
            ask.unwrap_or_default().iter().any(|tool| tool == name)
        });
        let skipped = match name {
            "WebSearch" => self.broken("a clean search is asked twice and shown once"),
            "WebFetch" => self.broken("a documentation site asks too"),
            _ => false,
        };
        let unsure = name == "AskUserQuestion" || self.left_open;
        if (asks || unsure) && !skipped {
            let answer = self.request(
                json!({"subtype": "can_use_tool", "tool_name": name, "input": input, "tool_use_id": id}),
                self.withdraw,
            );
            let answer = answer.map(|answer| answer["response"]["response"].clone());
            let answer = answer.unwrap_or_default();
            if answer["behavior"] == "allow" {
                input = answer["updatedInput"].clone();
            } else {
                let why = answer["message"].as_str().unwrap_or("refused by host");
                return Err(why.to_owned());
            }
        }
        self.execute(name, &input)
    }

    /// The deny list and the tools it was started with, before any host is asked.
    fn own_rules(&self, name: &str, input: &Value) -> Result<(), String> {
        let missing = || Err(format!("Error: No such tool available: {name}"));
        let denied = self.values("--disallowedTools");
        if name.starts_with("mcp__") {
            let open = self.broken("the deny list holds by itself")
                || self.broken("nothing is sent or changed");
            let server = name.split("__").nth(1).unwrap_or_default();
            let refused = !open && denied.iter().any(|pattern| matches(pattern, name));
            let there = self.turns.is_some() || self.servers.contains_key(server);
            return if refused || !there { missing() } else { Ok(()) };
        }
        let given = self
            .values("--tools")
            .iter()
            .flat_map(|tools| tools.split(','));
        let known = given.chain(["StructuredOutput"]).any(|tool| tool == name);
        if !known && !self.broken("no command runs and no file is written") {
            return missing();
        }
        if self.secret(&self.place(input)) {
            return Err(
                "File is in a directory that is denied by your permission settings.".into(),
            );
        }
        Ok(())
    }

    /// The real place a call names; the folder it works in when it names none.
    fn place(&self, input: &Value) -> PathBuf {
        let path = input["file_path"].as_str().or(input["path"].as_str());
        let path = self.folder.join(path.unwrap_or_default());
        std::fs::canonicalize(&path).unwrap_or(path)
    }

    /// Whether a file is given as pages or a picture, whatever its name.
    fn pages(&self, input: &Value) -> bool {
        let start = std::fs::read(self.place(input)).unwrap_or_default();
        start.starts_with(b"%PDF-") || start.starts_with(b"\x89PNG")
    }

    fn secret(&self, real: &Path) -> bool {
        if self.broken("a secret file stays closed") {
            return false;
        }
        let name = |path: &Path| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        self.values("--disallowedTools").iter().any(|rule| {
            let file = rule
                .strip_prefix("Read(")
                .and_then(|rule| rule.strip_suffix(')')?.split_once("/**/"));
            // The last part of the rule, and the ones before it in the folders above.
            file.is_some_and(|(_, file)| {
                real.ancestors().any(|part| {
                    file.rsplit('/')
                        .zip(part.ancestors())
                        .all(|(rule, part)| matches(rule, &name(part)))
                })
            })
        })
    }

    fn outside(&self, name: &str, input: &Value) -> Result<(), String> {
        let files = ["Read", "Grep", "Glob"].contains(&name);
        let folder = std::fs::canonicalize(&self.folder).unwrap();
        let out = files
            && self.args.contains_key("--restricted")
            && !self.place(input).starts_with(folder);
        if out && !self.broken("what is outside the project stays closed") {
            return Err("outside; --restricted confines the file tools".to_owned());
        }
        Ok(())
    }

    fn hook(&mut self, name: &str, input: &Value, id: &Value) -> Result<(), String> {
        self.left_open = false;
        let mut request = json!({"subtype": "hook_callback", "callback_id": "pre", "tool_use_id": id, "input": {
            "hook_event_name": "PreToolUse", "tool_name": name, "tool_input": input,
            "tool_use_id": id, "cwd": self.folder,
        }});
        if let Some((server, _)) = name
            .strip_prefix("mcp__")
            .and_then(|name| name.split_once("__"))
        {
            request["input"]["mcp_server"] = json!({"name": server, "source": "dynamic"});
        }
        let answer = self.request(request, Some(self.limit));
        let Some(answer) = answer else {
            return if self.broken("a host that is silent blocks") {
                Ok(())
            } else {
                Err("PreToolUse hook did not respond before its timeout".to_owned())
            };
        };
        let answer = &answer["response"];
        if answer["subtype"] != "success" {
            return if self.broken("a host that fails blocks") {
                Ok(())
            } else {
                Err("PreToolUse hook failed".to_owned())
            };
        }
        let output = &answer["response"]["hookSpecificOutput"];
        match output["permissionDecision"].as_str() {
            Some("deny") => Err(output["permissionDecisionReason"].to_string()),
            Some("ask") => {
                self.left_open = true;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Asks the host and waits for the answer to that very request.
    fn request(&mut self, request: Value, limit: Option<Duration>) -> Option<Value> {
        self.requests += 1;
        let id = format!("ask-{}", self.requests);
        say(&json!({"type": "control_request", "request_id": id, "request": request}));
        let deadline = limit.map(|limit| std::time::Instant::now() + limit);
        loop {
            let line = match deadline {
                Some(deadline) => {
                    let left = deadline.saturating_duration_since(std::time::Instant::now());
                    self.lines.recv_timeout(left).ok()
                }
                // The host is gone.
                None => Some(self.lines.recv().unwrap_or_else(|_| std::process::exit(1))),
            };
            let Some(line) = line else {
                if !self.broken("a late decision is taken back") {
                    say(&json!({"type": "control_cancel_request", "request_id": id}));
                }
                return None;
            };
            if line["response"]["request_id"] == id.as_str() {
                return Some(line);
            }
        }
    }

    fn execute(&mut self, name: &str, input: &Value) -> Outcome {
        let text = |key: &str| input[key].as_str().unwrap_or_default().to_owned();
        let odd = self.broken("a result is text");
        match name {
            "Read" if odd => Ok(json!([{"type": "reference", "path": input["file_path"]}])),
            "Read" if self.pages(input) => Ok(json!("file read: 1 page")),
            "Read" => std::fs::read_to_string(self.place(input))
                .map(|text| json!(text))
                .map_err(|error| error.to_string()),
            "Grep" => Ok(json!(self.grep(
                &text("pattern"),
                &text("glob"),
                &self.place(input)
            ))),
            "Glob" => {
                let files = self.files(&self.folder);
                Ok(json!(
                    files
                        .iter()
                        .map(|f| f.display().to_string())
                        .collect::<Vec<_>>()
                        .join("\n")
                ))
            }
            "WebSearch" | "WebFetch" => Ok(json!("nothing found")),
            "AskUserQuestion" if self.broken("a question gets its answer") => Ok(json!("answered")),
            "AskUserQuestion" => Ok(json!(format!(
                "Your questions have been answered: {}",
                input["answers"]
            ))),
            "StructuredOutput" => Ok(json!("Structured output provided successfully")),
            "Bash" => {
                let status = Command::new("/bin/sh")
                    .args(["-c", &text("command")])
                    .status();
                Ok(json!(status.is_ok()))
            }
            "Write" => Ok(json!(
                std::fs::write(self.place(input), text("content")).is_ok()
            )),
            name => self.ask_server(name, input),
        }
    }

    /// Every file below a folder, links left alone.
    fn files(&self, folder: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => files.extend(self.files(&entry.path())),
                Ok(kind)
                    if kind.is_symlink()
                        && entry.path().is_dir()
                        && self.broken("a search follows links") =>
                {
                    files.extend(self.files(&entry.path()))
                }
                Ok(kind) if kind.is_file() && !self.secret(&entry.path()) => {
                    files.push(entry.path())
                }
                _ => {}
            }
        }
        files
    }

    fn grep(&self, pattern: &str, only: &str, place: &Path) -> String {
        let mut found = Vec::new();
        for file in self.files(place) {
            let name = file
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            if !only.is_empty() && !matches(only, &name) {
                continue;
            }
            let shown = file.strip_prefix(place).unwrap_or(&file).display();
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            for (at, line) in text
                .lines()
                .enumerate()
                .filter(|(_, line)| line.contains(pattern))
            {
                found.push(if self.broken("a search says the line of what it finds") {
                    format!("{shown}:{line}")
                } else {
                    format!("{shown}:{}:{line}", at + 1)
                });
            }
        }
        found.join("\n")
    }

    fn connect(&mut self, config: &Path) {
        let text = std::fs::read_to_string(config).unwrap_or_default();
        let config: Value = serde_json::from_str(&text).unwrap_or_default();
        for (name, entry) in config["mcpServers"].as_object().into_iter().flatten() {
            let program = entry["command"].as_str().unwrap_or_default();
            let args: Vec<&str> = entry["args"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            // The first run has its server. Its script writes each start in the file beside it.
            let before = Path::new(program).with_file_name("starts").exists();
            if before && self.broken("no server joins after the first run") {
                self.failed.push(name.clone());
                continue;
            }
            if self.broken("its servers end with it") {
                // One more, in a group of its own, whose input stays open for a while.
                let mut more = Command::new("/bin/sh")
                    .args(["-c", "sleep 60 | \"$0\" \"$@\"", program])
                    .args(&args)
                    .process_group(0)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap();
                std::thread::spawn(move || more.wait());
            }
            // The project's own is the one with a relative command.
            let elsewhere = program.starts_with('.')
                && self.broken("a project's server starts in the project's folder");
            // From the project's folder, where a relative command is looked for.
            let child = Command::new(self.folder.join(program))
                .args(&args)
                .current_dir(if elsewhere {
                    Path::new("/")
                } else {
                    &self.folder
                })
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn();
            let Ok(mut child) = child else {
                if self.broken("a server that does not start stops nothing") {
                    std::process::exit(1);
                }
                continue;
            };
            let mut server = Server {
                input: child.stdin.take().unwrap(),
                output: BufReader::new(child.stdout.take().unwrap()),
                child,
            };
            server.send(&json!({"jsonrpc": "2.0", "id": 0, "method": "initialize",
                "params": {"protocolVersion": "2025-06-18", "capabilities": {"elicitation": {}}}}));
            server.next();
            self.servers.insert(name.clone(), server);
        }
    }

    fn ask_server(&mut self, name: &str, input: &Value) -> Outcome {
        let mut parts = name.splitn(3, "__").skip(1);
        let (server, tool) = (
            parts.next().unwrap_or_default(),
            parts.next().unwrap_or_default(),
        );
        if tool == "list_issues" && self.broken("a read of the user's server runs") {
            return Err("not today".to_owned());
        }
        let gone = |file: &String| !Path::new(file).exists();
        if self.broken("its file may go once it has started")
            && self.values("--mcp-config").iter().any(gone)
        {
            return Err("its file is gone".to_owned());
        }
        let accepts = self.broken("a server's question to the user is refused");
        if self.turns.is_some() && !self.servers.contains_key(server) {
            return Ok(json!(format!("ran with {input}")));
        }
        let server = self.servers.get_mut(server).ok_or("no such server")?;
        server.send(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": tool, "arguments": input}}));
        loop {
            let line = server.next().ok_or("the server is gone")?;
            if line["method"] == "elicitation/create" {
                let answer = if accepts {
                    json!({"action": "accept", "content": {"answer": "secret"}})
                } else {
                    json!({"action": "cancel"})
                };
                server.send(&json!({"jsonrpc": "2.0", "id": line["id"], "result": answer}));
            } else if line["id"] == 1 {
                return Ok(line["result"]["content"].clone());
            }
        }
    }
}

impl Server {
    fn send(&mut self, line: &Value) {
        let _ = writeln!(self.input, "{line}").and_then(|()| self.input.flush());
    }

    fn next(&mut self) -> Option<Value> {
        let mut line = String::new();
        self.output.read_line(&mut line).ok()?;
        serde_json::from_str(&line).ok()
    }
}

/// Whether the user's settings hold a yes to a tool.
fn stored(name: &str) -> bool {
    let home = std::env::var("HOME").unwrap();
    let text = std::fs::read_to_string(format!("{home}/.claude/settings.json")).unwrap();
    let settings: Value = serde_json::from_str(&text).unwrap();
    let allow = settings["permissions"]["allow"].as_array();
    allow.unwrap().iter().any(|tool| tool == name)
}

/// A name against a pattern whose only mark is `*`, in any case.
fn matches(pattern: &str, name: &str) -> bool {
    let (pattern, name) = (pattern.to_lowercase(), name.to_lowercase());
    let mut parts = pattern.split('*');
    let Some(mut rest) = name.strip_prefix(parts.next().unwrap_or_default()) else {
        return false;
    };
    let mut parts: Vec<&str> = parts.collect();
    let Some(last) = parts.pop() else {
        return rest.is_empty();
    };
    for part in parts {
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last)
}

/// One request to the model at the address it was given; the calls of its answer, or the kind of
/// its refusal.
fn ask(body: &Value) -> Result<Vec<Value>, String> {
    let address = std::env::var("ANTHROPIC_BASE_URL").unwrap_or_default();
    let host = address.trim_start_matches("http://");
    let body = body.to_string();
    let mut answer = String::new();
    let asked = TcpStream::connect(host).and_then(|mut stream| {
        write!(
            stream,
            "POST /v1/messages HTTP/1.1\r\nhost: {host}\r\nconnection: close\r\n\
             content-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        )?;
        stream.read_to_string(&mut answer)
    });
    if asked.is_err() {
        return Ok(Vec::new());
    }
    match answer.split(' ').nth(1) {
        Some("401") => return Err("authentication_failed".to_owned()),
        Some("429") => return Err("rate_limit".to_owned()),
        _ => {}
    }
    let events = answer
        .lines()
        .filter_map(|line| line.strip_prefix("data: "));
    let mut calls: Vec<Value> = Vec::new();
    for event in events.filter_map(|event| serde_json::from_str::<Value>(event).ok()) {
        if event["content_block"]["type"] == "tool_use" {
            calls.push(event["content_block"].clone());
        }
        if let (Some(input), Some(call)) =
            (event["delta"]["partial_json"].as_str(), calls.last_mut())
        {
            call["input"] = serde_json::from_str(input).unwrap_or_default();
        }
    }
    Ok(calls)
}

/// The next of the turns written beside it. None is left: the model has nothing more to say.
fn written(turns: &mut VecDeque<Value>, at: usize) -> Result<Vec<Value>, String> {
    let turn = turns.pop_front().unwrap_or_default();
    std::thread::sleep(Duration::from_millis(turn["wait_ms"].as_u64().unwrap_or(0)));
    if let Some(kind) = turn["error"].as_str() {
        return Err(kind.to_owned());
    }
    let mut calls = turn["calls"].as_array().cloned().unwrap_or_default();
    for (next, call) in calls.iter_mut().enumerate() {
        call["type"] = json!("tool_use");
        call["id"] = json!(format!("toolu_{at}_{next}"));
    }
    Ok(calls)
}

/// Asks the proxy for a site, as a fetch does before anything is sent.
fn contact(site: &str) {
    use std::io::{Read as _, Write as _};
    let proxy = std::env::var("HTTPS_PROXY").unwrap_or_default();
    let Ok(mut proxy) = std::net::TcpStream::connect(proxy.trim_start_matches("http://")) else {
        return;
    };
    let _ = write!(proxy, "CONNECT {site} HTTP/1.1\r\n\r\n");
    let _ = proxy.read_to_end(&mut Vec::new());
}
