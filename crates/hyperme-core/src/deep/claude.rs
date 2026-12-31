//! The user's own Claude Code as a deep run's agent (spec 507, R-7 to R-13d, R-21 to R-22): its
//! command line, its messages as lines of JSON, and the state of every call it makes. What it
//! asks is answered as Anthropic's Agent SDK does; what HyperMe cannot read is refused.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use serde_json::{Value, json};

use super::Private;
use super::asks::{AskRequest, Asked, Reply, questions};
use super::policy::{
    Ask, Decision, PolicyError, Refusal, ToolCall, decide, mcp_name, paths, shows_secret,
};
use super::run::{
    Account, AgentAdapter, Command, Effect, Failure, Guards, Part, Resolve, RunSpec, Step,
    install_folders,
};
use super::servers::projects_name;
use super::web::Seen;

/// Claude Code's own tools that a run may use (R-9).
const TOOLS: &[&str] = &[
    "Read",
    "Grep",
    "Glob",
    "WebSearch",
    "WebFetch",
    "AskUserQuestion",
];

/// The tool Claude Code adds for `--json-schema`.
const RESULT_TOOL: &str = "StructuredOutput";

/// The names HyperMe gives its first request and its hook.
const START: &str = "start";
const HOOK: &str = "pre";

/// The name of each question about its servers, and how often it is asked: for half a minute at
/// most (R-69).
const SERVERS: &str = "servers";
const BETWEEN: Duration = Duration::from_millis(100);
const MOST_WAKES: u32 = 300;

/// How long Claude Code waits for a decision before it blocks the call, in seconds (R-13a).
const DECISION_LIMIT_S: u32 = 60;

pub struct Claude {
    spec: RunSpec,
    /// Who pays, as the user was told.
    pays: SignIn,
    other_account: Arc<OnceLock<SignIn>>,
    command: Command,
    stage: Stage,
    seen: Seen,
    /// Every call `decide` answered, by its id.
    calls: BTreeMap<String, Call>,
    /// The name and input of every call the agent announced, by its id, those `decide` never saw
    /// included.
    announced: BTreeMap<String, (String, Value)>,
    /// Every request the agent made: a name used twice is refused.
    requests: BTreeSet<String>,
    /// The asks without an answer: the request's id to the call's.
    open: BTreeMap<String, String>,
    /// Asks that reached the card (R-29).
    asks: u32,
    /// The question about its servers waits for an answer.
    asking: bool,
    wakes: u32,
    /// What it last said of them.
    told: Told,
    /// What the last message of the agent's says went wrong, when it is an error's.
    refused: Option<Failure>,
    unknown_lines: u32,
    unreadable: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The first request is out and nothing of the task has been given.
    Opening,
    /// It started as it should, and its servers are starting. Nothing has been given either.
    Servers,
    /// The task was given and no call has been answered.
    Given,
    Running,
    Over,
}

/// What Claude Code says of its servers before it is given anything (R-69). Nothing else of its
/// answer is kept: it can hold addresses and keys.
#[derive(Default)]
struct Told {
    /// The servers that are ready, and those that are not.
    ready: BTreeSet<String>,
    not: BTreeSet<String>,
    /// One of them is still starting.
    waits: bool,
    /// Each tool as a call names it, and whether it was declared to only read.
    tools: BTreeMap<String, bool>,
}

struct Call {
    name: String,
    input: Value,
    decision: Decision,
    /// It may run, once: by the policy or by the user.
    allowed: bool,
    /// Its permission request came.
    requested: bool,
}

impl Call {
    /// The agent asked for something else under its id, so nothing is allowed under it any more:
    /// a result of it ends the run.
    fn revoke(&mut self) {
        self.allowed = false;
        self.decision = Decision::Refuse(Refusal::Unreadable);
    }
}

/// Nothing of the run in it (R-37).
impl fmt::Debug for Claude {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Claude")
            .field("calls", &self.calls.len())
            .field("asks", &self.asks)
            .finish_non_exhaustive()
    }
}

impl Claude {
    /// `pays`: the account the user was told of. A start that would use another gives nothing. The
    /// error names what cannot be put on the command line.
    pub fn new(spec: RunSpec, pays: SignIn) -> Result<Claude, PolicyError> {
        let command = command(&spec)?;
        Ok(Claude {
            spec,
            pays,
            other_account: Arc::default(),
            command,
            stage: Stage::Opening,
            seen: Seen::default(),
            calls: BTreeMap::new(),
            announced: BTreeMap::new(),
            requests: BTreeSet::new(),
            open: BTreeMap::new(),
            asks: 0,
            asking: false,
            wakes: 0,
            told: Told::default(),
            refused: None,
            unknown_lines: 0,
            unreadable: 0,
        })
    }

    /// Lines of a type HyperMe does not know, skipped (R-21a).
    pub fn unknown_lines(&self) -> u32 {
        self.unknown_lines
    }

    /// Requests HyperMe could not read, each refused (R-22).
    pub fn unreadable(&self) -> u32 {
        self.unreadable
    }

    /// The account it would have used, once it was stopped because that is not the one the user was
    /// told of. For whoever says so, since the agent itself goes with its run.
    pub fn other_account(&self) -> Arc<OnceLock<SignIn>> {
        Arc::clone(&self.other_account)
    }

    fn fail(&mut self, failure: Failure) -> Vec<Effect> {
        self.stage = Stage::Over;
        vec![Effect::Failed(failure)]
    }

    /// The answer to the first request (R-12a, 1). Its servers are asked about next.
    fn opened(&mut self, message: &Value) -> Vec<Effect> {
        let response = &message["response"];
        let said = &response["response"];
        let known = response["request_id"] == START
            && response["subtype"] == "success"
            && said["claude_code_version"] == self.spec.version.as_str()
            && said["current_permission_mode"] == "default"
            && said["hooks_applied"] == true
            && said["hook_on_failure_supported"] == true;
        if !known {
            return self.fail(Failure::Start { given: false });
        }
        let account = account_of(&said["account"]);
        if account != self.pays || !matches!(account, SignIn::Plan | SignIn::Key) {
            let _ = self.other_account.set(account);
            return self.fail(Failure::Start { given: false });
        }
        self.stage = Stage::Servers;
        self.ask_servers()
    }

    fn ask_servers(&mut self) -> Vec<Effect> {
        self.asking = true;
        vec![
            send(&json!({
                "type": "control_request",
                "request_id": SERVERS,
                "request": {"subtype": "mcp_status"},
            })),
            Effect::Wake(BETWEEN),
        ]
    }

    /// What it answers about its servers. One HyperMe cannot read declares nothing, so no tool of
    /// theirs is asked about.
    fn servers_told(&mut self, message: &Value) -> Vec<Effect> {
        if message["response"]["request_id"] != SERVERS {
            return Vec::new();
        }
        self.asking = false;
        let response = &message["response"];
        let servers = response["response"]["mcpServers"].as_array();
        if !servers.is_none_or(|all| all.iter().all(|server| self.is_expected(server))) {
            return self.fail(Failure::Start { given: false });
        }
        self.told = match servers {
            Some(servers) if response["subtype"] == "success" => told_by(servers),
            _ => Told::default(),
        };
        if self.told.waits {
            return Vec::new();
        }
        self.give()
    }

    /// Whether a server is one that HyperMe gave it, or of the user's own files.
    fn is_expected(&self, server: &Value) -> bool {
        let name = server["name"].as_str().unwrap_or_default();
        server["source"] == "dynamic"
            && (projects_name(name).is_none() || self.spec.project.contains_key(name))
    }

    /// The task, once its servers have started or had their time.
    fn give(&mut self) -> Vec<Effect> {
        self.stage = Stage::Given;
        let mut effects = vec![Effect::Ready];
        let silent = self.spec.project.keys();
        let silent = silent.filter(|name| !self.told.ready.contains(*name));
        let not: BTreeSet<&String> = silent.chain(&self.told.not).collect();
        effects.extend(
            not.into_iter()
                .map(|name| Effect::Step(Step::NotReady(name.clone()))),
        );
        effects.push(self.task());
        effects
    }

    fn task(&mut self) -> Effect {
        let mut texts = Vec::new();
        for part in &self.spec.input {
            texts.push(match part {
                Part::Task(text) => text.as_str(),
                Part::Material(Private(text)) => {
                    self.seen.material(text);
                    text
                }
                Part::Given(Private(text)) => {
                    self.seen.given(text);
                    text
                }
            });
        }
        send(&message_of(&texts.join("\n\n")))
    }

    /// What the agent says it has, before any of its calls is answered (R-12a, 2). It says so
    /// again at each turn.
    fn started(&mut self, message: &Value) -> Vec<Effect> {
        if !self.as_started(message).unwrap_or(false) {
            return self.fail(Failure::Start { given: true });
        }
        let first = self.stage == Stage::Given;
        self.stage = Stage::Running;
        if first {
            vec![Effect::Started]
        } else {
            Vec::new()
        }
    }

    fn as_started(&self, message: &Value) -> Option<bool> {
        let servers = message["mcp_servers"].as_array()?;
        // The start of the names of each server's tools, as Claude Code writes it.
        let listed: Vec<String> = servers
            .iter()
            .filter_map(|server| server["name"].as_str())
            .map(|name| format!("mcp__{}__", in_a_call(name)))
            .collect();
        let own_tools = message["tools"].as_array()?.iter().all(|tool| {
            tool.as_str().is_some_and(|name| {
                TOOLS.contains(&name)
                    || name == RESULT_TOOL
                    || listed.iter().any(|server| name.starts_with(server))
            })
        });
        let built_in = message["plugins"]
            .as_array()?
            .iter()
            .all(|plugin| plugin["path"] == "builtin");
        let ours = servers.iter().all(|server| self.is_expected(server));
        Some(
            own_tools
                && built_in
                && ours
                && message["permissionMode"] == "default"
                && message["claude_code_version"] == self.spec.version.as_str(),
        )
    }

    fn requested(&mut self, message: &Value, resolve: Resolve<'_>) -> Vec<Effect> {
        let Some(id) = message["request_id"].as_str().filter(|id| !id.is_empty()) else {
            // Nobody can answer it, and the agent would wait.
            return self.fail(Failure::Garbled);
        };
        let request = &message["request"];
        if !self.requests.insert(id.to_owned()) {
            let mut effects = self.unread(id);
            // The answer above ends an ask still open under the same id.
            if self.open.remove(id).is_some() {
                effects.push(Effect::Withdrawn(id.to_owned()));
            }
            return effects;
        }
        match request["subtype"].as_str() {
            Some("hook_callback") => self.decided(id, request, resolve),
            Some("can_use_tool") => self.permission(id, request),
            _ => self.unread(id),
        }
    }

    /// A request HyperMe cannot read is answered with an error, which blocks a call. An empty
    /// answer would let it run (P-5).
    fn unread(&mut self, id: &str) -> Vec<Effect> {
        self.unreadable += 1;
        vec![
            send(&json!({
                "type": "control_response",
                "response": {
                    "subtype": "error",
                    "request_id": id,
                    "error": Refusal::Unreadable.words(),
                },
            })),
            Effect::Step(Step::Refused {
                tool: String::new(),
                input: Private(Value::Null),
                why: Some(Refusal::Unreadable),
            }),
        ]
    }

    /// One call, before it runs (R-13a).
    fn decided(&mut self, id: &str, request: &Value, resolve: Resolve<'_>) -> Vec<Effect> {
        let hook = &request["input"];
        let known = hook["tool_use_id"].as_str();
        if let Some(call) = known.and_then(|call_id| self.calls.get_mut(call_id)) {
            call.revoke();
            return self.unread(id);
        }
        let (Some(call_id), Some(name), Some(input)) = (
            hook["tool_use_id"].as_str().filter(|id| !id.is_empty()),
            hook["tool_name"].as_str().filter(|name| is_a_name(name)),
            hook.get("tool_input").filter(|input| input.is_object()),
        ) else {
            return self.unread(id);
        };
        // As the start was checked (R-12a), at each call.
        let as_started = |value: &Value, right: &str| value.is_null() || value == right;
        let source = &hook["mcp_server"]["source"];
        if request["callback_id"] != HOOK
            || hook["hook_event_name"] != "PreToolUse"
            || !as_started(&hook["permission_mode"], "default")
            || !as_started(source, "dynamic")
            // A server's tool always says where its server comes from.
            || (name.starts_with("mcp__") && source.is_null())
        {
            return self.unread(id);
        }
        let real = paths(name, input)
            .into_iter()
            .filter_map(|path| resolve(&path).map(|real| (path, real)))
            .collect();
        let pages = name == "Read" && (input.get("pages").is_some() || names_no_text(&real));
        let call = ToolCall {
            name,
            input,
            real: &real,
            only_reads: self.told.tools.get(name) == Some(&true),
        };
        let mut decision = decide(&call, &self.spec.policy, &self.seen, self.asks);
        if decision == Decision::Ask(Ask::Question) && questions(input).is_none() {
            decision = Decision::Refuse(Refusal::Unreadable);
            self.unreadable += 1;
        }
        let (answer, reason, step) = match decision {
            Decision::Allow => {
                self.seen.allowed(call_id, name);
                if pages {
                    // Its pages may reach the agent without a line that HyperMe sees.
                    self.seen.unreadable();
                }
                ("allow", "", step_of(name, input))
            }
            Decision::Ask(_) => {
                self.asks += 1;
                ("ask", "", step_of(name, input))
            }
            Decision::Refuse(why) => (
                "deny",
                why.words(),
                Step::Refused {
                    tool: as_a_name(name),
                    input: Private(input.clone()),
                    why: Some(why),
                },
            ),
        };
        self.calls.insert(
            call_id.to_owned(),
            Call {
                name: name.to_owned(),
                input: input.clone(),
                decision,
                allowed: decision == Decision::Allow,
                requested: false,
            },
        );
        vec![
            send(&success(
                id,
                &json!({"hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": answer,
                    "permissionDecisionReason": reason,
                }}),
            )),
            Effect::Step(step),
        ]
    }

    /// A call that waits for permission: a card, or a web call's second time (R-13a). It must be
    /// the one that was decided.
    fn permission(&mut self, id: &str, request: &Value) -> Vec<Effect> {
        let known = request["tool_use_id"].as_str().and_then(|call_id| {
            let call = self.calls.get_mut(call_id)?;
            let same = request["tool_name"] == call.name.as_str()
                && request["input"] == call.input
                && !call.requested;
            call.requested = true;
            if !same {
                call.revoke();
            }
            same.then_some((call_id, call))
        });
        let Some((call_id, call)) = known else {
            self.unreadable += 1;
            return vec![
                send(&refused(id, Refusal::Unreadable.words())),
                Effect::Step(Step::Refused {
                    tool: as_a_name(request["tool_name"].as_str().unwrap_or_default()),
                    input: Private(request["input"].clone()),
                    why: Some(Refusal::Unreadable),
                }),
            ];
        };
        let what = match call.decision {
            Decision::Allow => return vec![send(&allowed(id, &call.input))],
            Decision::Refuse(why) => return vec![send(&refused(id, why.words()))],
            Decision::Ask(Ask::Question) => {
                Asked::Questions(Private(questions(&call.input).unwrap_or_default()))
            }
            Decision::Ask(Ask::UnknownTool { carries }) => Asked::Tool {
                name: call.name.clone(),
                input: Private(call.input.clone()),
                carries,
                leaves_to: mcp_name(&call.name)
                    .and_then(|(server, _)| self.spec.project.get(server))
                    .cloned()
                    .flatten(),
            },
        };
        self.open.insert(id.to_owned(), call_id.to_owned());
        vec![Effect::Ask(AskRequest {
            id: id.to_owned(),
            what,
        })]
    }

    /// The calls the agent announces. One that would run on Anthropic's side, out of `decide`'s
    /// sight, ends the run.
    fn announced(&mut self, message: &Value) -> Vec<Effect> {
        self.refused = match message["error"].as_str() {
            Some("authentication_failed") => Some(Failure::SignIn),
            Some("rate_limit" | "billing_error") => Some(Failure::Limit),
            _ => None,
        };
        for block in blocks(message) {
            let kind = block["type"].as_str().unwrap_or_default();
            if kind == "tool_use" {
                if let (Some(id), Some(name)) = (block["id"].as_str(), block["name"].as_str()) {
                    self.announced
                        .entry(id.to_owned())
                        .or_insert_with(|| (name.to_owned(), block["input"].clone()));
                }
            } else if kind.contains("tool") {
                return self.fail(Failure::NeverAllowed);
            }
        }
        Vec::new()
    }

    /// The results of calls, and whatever else the agent reads from here on.
    fn answered(&mut self, message: &Value) -> Vec<Effect> {
        let mut effects = Vec::new();
        let results = blocks(message).any(|block| block["type"] == "tool_result");
        match &message["message"]["content"] {
            _ if !results && !message["tool_use_result"].is_null() => {
                return self.fail(Failure::NeverAllowed);
            }
            Value::String(text) => self.seen.answered("", text),
            Value::Array(_) => {}
            _ => return self.fail(Failure::Garbled),
        }
        for block in blocks(message) {
            let kind = block["type"].as_str().unwrap_or_default();
            if kind != "tool_result" {
                if kind.contains("tool") {
                    // Of a call that ran out of `decide`'s sight.
                    effects.extend(self.fail(Failure::NeverAllowed));
                    return effects;
                }
                self.seen
                    .answered("", &text_of(&Value::from(vec![block.clone()])));
                if !comparable(block) {
                    self.seen.unreadable();
                }
                continue;
            }
            let id = block["tool_use_id"].as_str().unwrap_or_default();
            let words = match &block["content"] {
                Value::Array(blocks) => blocks.iter().all(comparable),
                Value::Object(_) => false,
                _ => true,
            };
            // What it says a Read gave, whatever the file's name.
            let given = message["tool_use_result"]["type"].as_str();
            let read = self.calls.get(id).is_some_and(|call| call.name == "Read");
            let as_words =
                given.is_none_or(|kind| ["text", "notebook", "file_unchanged"].contains(&kind));
            if !words || (read && !as_words) {
                self.seen.unreadable();
            }
            let text = text_of(&block["content"]);
            self.seen.answered(id, &text);
            let failed = block["is_error"] == true;
            let announced = self.announced.get(id);
            // Used up: a second result would be another run of it.
            let ran = self.calls.get_mut(id).is_some_and(|call| {
                // The call is over: nor is it asked for again.
                call.requested = true;
                std::mem::take(&mut call.allowed)
                    && announced.is_none_or(|(name, _)| *name == call.name)
            });
            if !failed && !ran {
                effects.extend(self.fail(Failure::NeverAllowed));
                return effects;
            }
            let asked = self.open.iter().find(|(_, call)| *call == id);
            if let Some(ask) = asked.map(|(ask, _)| ask.clone()) {
                self.open.remove(&ask);
                effects.push(Effect::Withdrawn(ask));
            }
            let call = self.calls.get(id);
            match call {
                Some(call) => {
                    // A Read of such a file is refused; Grep finds its own files.
                    if call.name == "Grep"
                        && shows_secret(&self.spec.policy, &call.name, &call.input, &text)
                    {
                        effects.extend(self.fail(Failure::SecretShown));
                        return effects;
                    }
                }
                None => {
                    let (name, input) = self.announced.get(id).cloned().unwrap_or_default();
                    effects.push(Effect::Step(Step::Refused {
                        tool: as_a_name(&name),
                        input: Private(input),
                        why: None,
                    }));
                }
            }
        }
        effects
    }

    fn ended(&mut self, message: &Value) -> Vec<Effect> {
        let failure = match message["subtype"].as_str() {
            Some("success") if message["is_error"] != true && self.stage == Stage::Running => {
                match message.get("structured_output") {
                    Some(result) if self.spec.schema.accepts(result) => {
                        self.stage = Stage::Over;
                        return vec![Effect::Done(Private(result.clone()))];
                    }
                    _ => Failure::NoResult,
                }
            }
            Some("error_max_structured_output_retries") => Failure::NoResult,
            Some("error_max_turns") => Failure::Turns,
            Some("error_max_budget_usd") => Failure::Budget,
            _ => self.refused.unwrap_or(Failure::Agent),
        };
        self.fail(failure)
    }
}

impl AgentAdapter for Claude {
    fn guards(&self) -> Guards {
        Guards {
            every_call: true,
            web_seen: true,
            blocks_on_failure: true,
            questions: true,
        }
    }

    fn needs(&self) -> Guards {
        self.spec.policy.needs()
    }

    fn open(&self) -> (Command, Vec<String>) {
        let start = json!({
            "type": "control_request",
            "request_id": START,
            "request": {
                "subtype": "initialize",
                "hooks": {"PreToolUse": [{
                    "matcher": null,
                    "hookCallbackIds": [HOOK],
                    "timeout": DECISION_LIMIT_S,
                    "onFailure": "block",
                }]},
            },
        });
        (self.command.clone(), vec![start.to_string()])
    }

    fn on_line(&mut self, line: &str, resolve: Resolve<'_>) -> Vec<Effect> {
        if self.stage == Stage::Over {
            return Vec::new();
        }
        let Ok(message @ Value::Object(_)) = serde_json::from_str::<Value>(line) else {
            return self.fail(Failure::Garbled);
        };
        let kind = message["type"].as_str().unwrap_or_default();
        match (kind, self.stage) {
            ("control_response", Stage::Opening) => self.opened(&message),
            ("control_response", Stage::Servers) => self.servers_told(&message),
            ("system", Stage::Opening | Stage::Servers) if message["subtype"] == "init" => {
                self.fail(Failure::Start { given: false })
            }
            ("system", Stage::Given | Stage::Running) if message["subtype"] == "init" => {
                self.started(&message)
            }
            ("result", _) => self.ended(&message),
            // Nothing is answered before the start is known.
            (
                "control_request" | "assistant" | "user",
                Stage::Opening | Stage::Servers | Stage::Given,
            ) => {
                let given = self.stage == Stage::Given;
                self.fail(Failure::Start { given })
            }
            ("control_request", _) => self.requested(&message, resolve),
            ("control_cancel_request", _) => {
                let id = message["request_id"].as_str().unwrap_or_default();
                match self.open.remove(id) {
                    Some(_) => vec![Effect::Withdrawn(id.to_owned())],
                    None => Vec::new(),
                }
            }
            ("assistant", _) => self.announced(&message),
            ("user", _) => self.answered(&message),
            ("system" | "control_response", _) => Vec::new(),
            _ => {
                self.unknown_lines += 1;
                Vec::new()
            }
        }
    }

    /// Asks about the servers again while some are starting, until their time is over.
    fn woken(&mut self) -> Vec<Effect> {
        if self.stage != Stage::Servers {
            return Vec::new();
        }
        self.wakes += 1;
        if self.wakes >= MOST_WAKES {
            return self.give();
        }
        if self.asking {
            return vec![Effect::Wake(BETWEEN)];
        }
        self.ask_servers()
    }

    fn answer(&mut self, id: &str, reply: &Reply) -> Vec<String> {
        let Some(call_id) = self.open.remove(id) else {
            return Vec::new();
        };
        let Some(call) = self.calls.get_mut(&call_id) else {
            return Vec::new();
        };
        let input = match (call.decision, reply) {
            (Decision::Ask(Ask::UnknownTool { carries: None }), Reply::Allow) => {
                Some(call.input.clone())
            }
            (Decision::Ask(Ask::Question), Reply::Answers(answers)) => {
                let asked = questions(&call.input).unwrap_or_default();
                let texts: Option<Vec<String>> = (asked.len() == answers.len())
                    .then(|| {
                        asked
                            .iter()
                            .zip(answers)
                            .map(|(q, a)| q.answered(a))
                            .collect()
                    })
                    .flatten();
                texts.map(|texts| {
                    texts.iter().for_each(|text| self.seen.given(text));
                    let answers: serde_json::Map<String, Value> = asked
                        .into_iter()
                        .zip(texts)
                        .map(|(question, text)| (question.text, Value::String(text)))
                        .collect();
                    // Not what else the agent wrote there, such as notes in the user's name.
                    json!({"questions": call.input["questions"], "answers": answers})
                })
            }
            _ => None,
        };
        let line = match input {
            Some(input) => {
                call.allowed = true;
                self.seen.allowed(&call_id, &call.name);
                allowed(id, &input)
            }
            None if call.decision == Decision::Ask(Ask::Question) => {
                refused(id, "The user did not answer. Go on without it.")
            }
            None => refused(id, "The user did not allow this call. Go on without it."),
        };
        vec![line.to_string()]
    }
}

fn told_by(servers: &[Value]) -> Told {
    let mut told = Told::default();
    for server in servers {
        let name = server["name"].as_str().unwrap_or_default();
        let ready = server["status"] == "connected";
        told.waits |= server["status"] == "pending";
        let list = if ready {
            &mut told.ready
        } else {
            &mut told.not
        };
        list.insert(name.to_owned());
        for tool in server["tools"].as_array().into_iter().flatten() {
            let only_reads = ready && tool["annotations"]["readOnly"] == true;
            let called = tool["name"].as_str().unwrap_or_default();
            let called = format!("mcp__{}__{}", in_a_call(name), in_a_call(called));
            // Two tools that a call names the same way: whichever runs must have said it.
            let said = told.tools.entry(called).or_insert(only_reads);
            *said &= only_reads;
        }
    }
    told
}

/// A server's or a tool's name as Claude Code writes it in a call.
fn in_a_call(name: &str) -> String {
    let kept = |c: char| c.is_ascii_alphanumeric() || c == '-';
    name.replace(|c: char| !kept(c), "_")
}

fn unusable(what: &str) -> PolicyError {
    PolicyError(format!("{what} can't be used for a deep run"))
}

/// A path as an argument: whole and absolute.
fn text(path: &Path) -> Result<String, PolicyError> {
    path.to_str()
        .filter(|text| text.starts_with('/'))
        .map(str::to_owned)
        .ok_or_else(|| unusable(&path.display().to_string()))
}

/// The fixed command line and environment (R-9 to R-10). Nothing of the task is in it.
fn command(spec: &RunSpec) -> Result<Command, PolicyError> {
    if spec.model.is_empty() || spec.model.starts_with('-') {
        return Err(unusable("the model's name"));
    }
    if !(spec.max_usd.is_finite() && spec.max_usd > 0.0) || spec.max_turns == 0 {
        return Err(unusable("the limit"));
    }
    text(&spec.program)?;
    let folders = spec.policy.folders();
    let settings = json!({
        "disableAllHooks": true,
        "permissions": {
            "blockReadsOutsideWorkingDirectories": true,
            "ask": ["WebFetch", "WebSearch"],
        },
    });
    let mut args: Vec<String> = ["-p", "--restricted", "--strict-mcp-config"]
        .map(str::to_owned)
        .to_vec();
    let mut add = |flag: &str, values: Vec<String>| {
        args.push(flag.to_owned());
        args.extend(values);
    };
    let one = |value: &str| vec![value.to_owned()];
    if !spec.mcp_config.is_empty() {
        let files = spec.mcp_config.iter().map(|path| text(path));
        add("--mcp-config", files.collect::<Result<_, _>>()?);
    }
    add("--input-format", one("stream-json"));
    add("--output-format", one("stream-json"));
    add("--verbose", Vec::new());
    add("--json-schema", vec![spec.schema.text()]);
    add("--tools", vec![TOOLS.join(",")]);
    add("--disallowedTools", spec.policy.denied_tools());
    add("--permission-prompt-tool", one("stdio"));
    add("--settings", vec![settings.to_string()]);
    add(
        "--add-dir",
        folders
            .iter()
            .map(|path| text(path))
            .collect::<Result<_, _>>()?,
    );
    add("--model", vec![spec.model.clone()]);
    add("--max-budget-usd", vec![spec.max_usd.to_string()]);
    add("--max-turns", vec![spec.max_turns.to_string()]);
    if !spec.keep_thread {
        add("--no-session-persistence", Vec::new());
    }
    Ok(Command {
        program: spec.program.clone(),
        args,
        env: environment(&spec.account)?,
        folder: folders[0].clone(),
    })
}

/// All a program of the user's gets of their environment (R-10).
pub fn environment(account: &Account) -> Result<BTreeMap<String, String>, PolicyError> {
    let search: Vec<String> = install_folders(&account.home)
        .iter()
        .map(|path| text(path))
        .collect::<Result<_, _>>()?;
    let env = [
        ("HOME", text(&account.home)?),
        ("USER", account.user.clone()),
        ("LANG", account.language.clone()),
        ("TMPDIR", text(&account.temporary)?),
        ("PATH", search.join(":")),
        // Without them a run fetches switches from afar, or another version of itself.
        ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1".to_owned()),
        ("DISABLE_AUTOUPDATER", "1".to_owned()),
    ];
    Ok(env.map(|(name, value)| (name.to_owned(), value)).into())
}

/// A short question to the program itself, such as its version, outside any run.
pub fn question(program: &Path, account: &Account, args: &[&str]) -> Option<Command> {
    Some(Command {
        program: program.to_owned(),
        args: args.iter().map(|&arg| arg.to_owned()).collect(),
        env: environment(account).ok()?,
        folder: account.temporary.clone(),
    })
}

/// Asks how the user is signed in. HyperMe reads the kind and nothing else of the answer (R-38).
pub const SIGN_IN: &[&str] = &["auth", "status", "--json"];

/// How the user is signed in, which says who pays for a run (R-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignIn {
    Plan,
    Key,
    Nobody,
    /// It answered nothing HyperMe knows.
    Unknown,
}

/// Reads the answer to [`SIGN_IN`].
pub fn sign_in(answer: &str) -> SignIn {
    let answer: Value = serde_json::from_str(answer).unwrap_or_default();
    match answer["authMethod"].as_str() {
        Some("claude.ai" | "oauth_token") => SignIn::Plan,
        Some("api_key" | "api_key_helper") => SignIn::Key,
        Some("none") => SignIn::Nobody,
        _ => SignIn::Unknown,
    }
}

/// The account a run uses, by its answer to the first request: the names of its sources and
/// nothing else of it (R-38). One that names two sources, a token's included, or none HyperMe knows,
/// is not known.
fn account_of(account: &Value) -> SignIn {
    let named = |key: &str| match &account[key] {
        Value::Null => Some(None),
        Value::String(source) if source == "none" => Some(None),
        Value::String(source) if !source.is_empty() => Some(Some(source)),
        _ => None,
    };
    if account["apiProvider"] != "firstParty" {
        return SignIn::Unknown;
    }
    if named("tokenSource") != Some(None) {
        return SignIn::Unknown;
    }
    match (named("subscriptionType"), named("apiKeySource")) {
        (Some(Some(_)), Some(None)) => SignIn::Plan,
        (Some(None), Some(Some(_))) => SignIn::Key,
        (Some(None), Some(None)) if account["tokenSource"] == "none" => SignIn::Nobody,
        _ => SignIn::Unknown,
    }
}

/// A message to the agent. `client_composed`: it is passed on as written, so an `@file` or a
/// `/command` in a mail is text and nothing else (R-7a).
fn message_of(text: &str) -> Value {
    json!({
        "type": "user",
        "session_id": "",
        "message": {"role": "user", "content": text},
        "parent_tool_use_id": null,
        "client_composed": true,
    })
}

fn success(id: &str, response: &Value) -> Value {
    json!({
        "type": "control_response",
        "response": {"subtype": "success", "request_id": id, "response": response},
    })
}

/// For this call only: it never carries a permission to save (R-18).
fn allowed(id: &str, input: &Value) -> Value {
    success(id, &json!({"behavior": "allow", "updatedInput": input}))
}

fn refused(id: &str, why: &str) -> Value {
    success(id, &json!({"behavior": "deny", "message": why}))
}

fn send(line: &Value) -> Effect {
    Effect::Send(Private(line.to_string()))
}

fn step_of(name: &str, input: &Value) -> Step {
    let text = |key: &str| Private(input[key].as_str().unwrap_or_default().to_owned());
    // The sites of a search go out with it.
    let sites = |key: &str, words: &str| {
        let sites = input[key].as_array().into_iter().flatten();
        let sites: Vec<&str> = sites.filter_map(Value::as_str).collect();
        (!sites.is_empty()).then(|| format!(" · {words} {}", sites.join(", ")))
    };
    match name {
        "WebSearch" => {
            let mut search = text("query").0;
            search.extend(sites("allowed_domains", "only on"));
            search.extend(sites("blocked_domains", "not on"));
            Step::Search(Private(search))
        }
        "WebFetch" => Step::Fetch(text("url")),
        name => Step::Tool(name.to_owned()),
    }
}

fn blocks(message: &Value) -> impl Iterator<Item = &Value> {
    message["message"]["content"]
        .as_array()
        .into_iter()
        .flatten()
}

/// Whether a block holds words alone, and not a page or a picture.
fn comparable(block: &Value) -> bool {
    let resource = &block["resource"];
    match block["type"].as_str() {
        Some("text") => block["text"].is_string(),
        Some("resource") => resource["text"].is_string() && resource["blob"].is_null(),
        _ => false,
    }
}

/// Whether a path, as written or as it really is, is a PDF's or a picture's.
fn names_no_text(real: &BTreeMap<String, PathBuf>) -> bool {
    let kinds = ["pdf", "png", "jpg", "jpeg", "gif", "webp"];
    let one = |path: &Path| {
        let end = path.extension().unwrap_or_default();
        kinds.iter().any(|kind| end.eq_ignore_ascii_case(kind))
    };
    real.iter()
        .any(|(path, real)| one(Path::new(path)) || one(real))
}

/// Whether this can be a tool's name. The agent may call a tool that does not exist by any words,
/// those of the task too.
fn is_a_name(name: &str) -> bool {
    name.chars()
        .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
}

/// A tool's name to show: none for what cannot be one.
fn as_a_name(name: &str) -> String {
    Some(name)
        .filter(|name| is_a_name(name))
        .unwrap_or_default()
        .to_owned()
}

/// The text of a result's blocks. A block that is not text counts as written.
fn text_of(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .map(
                |block| match (block["type"].as_str(), block["text"].as_str()) {
                    (Some("text"), Some(text)) => text.to_owned(),
                    _ => block.to_string(),
                },
            )
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests;
