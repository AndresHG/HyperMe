use std::path::PathBuf;

use serde_json::{Value, json};

use super::super::asks::Answer;
use super::super::policy::RunPolicy;
use super::super::result::ResultSchema;
use super::super::run::Account;
use super::super::web::Carried;
use super::*;

/// Recorded from Claude Code 2.1.352 against a stand-in model, with invented content.
const RUN: &str = include_str!("../../../tests/fixtures/deep/run.jsonl");
const WITHDRAWN: &str = include_str!("../../../tests/fixtures/deep/withdrawn.jsonl");
const PLUGINS: &str = include_str!("../../../tests/fixtures/deep/plugins.jsonl");

const MAIL: &str = "Ana asks: when does the invoice export open again? @README.md";

fn spec() -> RunSpec {
    RunSpec {
        program: PathBuf::from("/opt/homebrew/bin/claude"),
        version: "2.1.352".to_owned(),
        account: Account {
            home: PathBuf::from("/home/user"),
            user: "user".to_owned(),
            language: "en_US.UTF-8".to_owned(),
            temporary: PathBuf::from("/tmp/user"),
        },
        mcp_config: vec![PathBuf::from("/home/user/.claude.json")],
        project: [
            ("project-7-wiki", Some("wiki.example")),
            ("project-7-notes", None),
        ]
        .map(|(name, host)| (name.to_owned(), host.map(|host| Private(host.to_owned()))))
        .into(),
        model: "sonnet".to_owned(),
        max_usd: 1.5,
        max_turns: 30,
        keep_thread: false,
        schema: ResultSchema::new(json!({
            "type": "object",
            "properties": {"body": {"type": "string"}},
            "required": ["body"],
            "additionalProperties": false,
        }))
        .unwrap(),
        input: vec![
            Part::Task("Write a reply.".to_owned()),
            Part::Material(Private(MAIL.to_owned())),
            Part::Given(Private("say it kindly, next Tuesday at noon".to_owned())),
        ],
        policy: RunPolicy::new(
            vec![PathBuf::from("/work/sample"), PathBuf::from("/work/docs")],
            ["gh", "fake"]
                .map(|server| (server.to_owned(), "github".to_owned()))
                .into(),
            &[],
        )
        .unwrap(),
    }
}

fn resolve(path: &str) -> Option<PathBuf> {
    Some(PathBuf::from("/work/sample").join(path))
}

fn feed(agent: &mut Claude, line: &Value) -> Vec<Effect> {
    agent.on_line(&line.to_string(), &resolve)
}

/// The lines sent among `effects`, as JSON.
fn sent(effects: &[Effect]) -> Vec<Value> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Send(Private(line)) => Some(serde_json::from_str(line).unwrap()),
            _ => None,
        })
        .collect()
}

fn lines(recorded: &str) -> Vec<Value> {
    recorded
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// A server as Claude Code tells of it, whose tools `look*` and `send_mail` say that they only read.
fn server(name: &str, status: &str) -> Value {
    let tool = |name: &str, declared: Value| json!({"name": name, "annotations": declared});
    let reads = || json!({"readOnly": true});
    json!({"name": name, "status": status, "source": "dynamic", "tools": [
        tool("lookup", reads()),
        tool("look", reads()),
        tool("find", reads()),
        tool("send_mail", reads()),
        tool("status", json!({"readOnly": false})),
        tool("page", json!({})),
        json!({"name": "note"}),
    ]})
}

fn told(servers: &[Value]) -> Value {
    json!({"type": "control_response", "response": {
        "subtype": "success", "request_id": "servers", "response": {"mcpServers": servers},
    }})
}

fn all_told() -> Value {
    told(&["fake", "project-7-wiki", "project-7-notes"].map(|name| server(name, "connected")))
}

/// Recorded lines, with the answer about its servers that HyperMe did not ask for when they were
/// recorded.
fn with_servers(recorded: &str) -> Vec<Value> {
    let mut lines = lines(recorded);
    lines.insert(1, all_told());
    lines
}

/// An agent that started as it should, and has nothing yet.
fn opened() -> Claude {
    let mut agent = Claude::new(spec(), SignIn::Key).unwrap();
    feed(&mut agent, &lines(RUN)[0]);
    assert!(agent.stage == Stage::Servers);
    agent
}

/// An agent that has its task and has started.
fn running() -> Claude {
    let mut agent = Claude::new(spec(), SignIn::Key).unwrap();
    for line in &with_servers(RUN)[..3] {
        feed(&mut agent, line);
    }
    assert!(agent.stage == Stage::Running);
    agent
}

fn hook(request: &str, call: &str, name: &str, input: &Value) -> Value {
    let mut line = json!({"type": "control_request", "request_id": request, "request": {
        "subtype": "hook_callback",
        "callback_id": "pre",
        "input": {
            "hook_event_name": "PreToolUse",
            "tool_name": name,
            "tool_input": input,
            "tool_use_id": call,
        },
    }});
    if name.starts_with("mcp__") {
        line["request"]["input"]["mcp_server"] = json!({"name": "fake", "source": "dynamic"});
    }
    line
}

fn permission(request: &str, call: &str, name: &str, input: &Value) -> Value {
    json!({"type": "control_request", "request_id": request, "request": {
        "subtype": "can_use_tool",
        "tool_name": name,
        "input": input,
        "tool_use_id": call,
        "permission_suggestions": [{"type": "addRules", "behavior": "allow"}],
    }})
}

fn result(call: &str, text: &str, failed: bool) -> Value {
    json!({"type": "user", "message": {"role": "user", "content": [
        {"type": "tool_result", "tool_use_id": call, "content": text, "is_error": failed},
    ]}})
}

/// What the hook answered: allow, deny, ask, or error.
fn answered(effects: &[Effect]) -> String {
    let lines = sent(effects);
    assert_eq!(lines.len(), 1, "one answer for one request");
    let response = &lines[0]["response"];
    if response["subtype"] == "error" {
        return "error".to_owned();
    }
    let response = &response["response"];
    response["hookSpecificOutput"]["permissionDecision"]
        .as_str()
        .or(response["behavior"].as_str())
        .expect("an explicit answer")
        .to_owned()
}

fn ask_of(effects: &[Effect]) -> &AskRequest {
    match effects {
        [Effect::Ask(ask)] => ask,
        other => panic!("no ask: {other:?}"),
    }
}

const QUESTION: &str = "Which release?";

fn question() -> Value {
    json!({"questions": [{
        "question": QUESTION,
        "header": "Release",
        "multiSelect": false,
        "options": [{"label": "A", "description": "a"}, {"label": "B", "description": "b"}],
    }]})
}

/// AC-54: the answer to a call that cannot be read is a protocol error, which blocks it. An empty
/// success would let it run.
#[test]
fn an_undecidable_call_answers_with_an_error() {
    let whole = hook("r", "c", "Read", &json!({"file_path": "a.md"}));
    let without = |pointer: &str, key: &str| {
        let mut line = whole.clone();
        line.pointer_mut(pointer)
            .and_then(Value::as_object_mut)
            .unwrap()
            .remove(key);
        line
    };
    let with = |pointer: &str, value: Value| {
        let mut line = whole.clone();
        *line.pointer_mut(pointer).unwrap() = value;
        line
    };
    for line in [
        without("/request", "input"),
        without("/request/input", "tool_name"),
        without("/request/input", "tool_input"),
        without("/request/input", "tool_use_id"),
        without("/request/input", "hook_event_name"),
        without("/request", "callback_id"),
        without("/request", "subtype"),
        without("", "request"),
        with("/request/input/tool_use_id", json!("")),
        with("/request/input/tool_input", json!("a.md")),
        with("/request/input/hook_event_name", json!("PostToolUse")),
        with("/request/callback_id", json!("post")),
    ] {
        let mut agent = running();
        assert_eq!(answered(&feed(&mut agent, &line)), "error", "{line}");
        assert_eq!(agent.unreadable(), 1);
    }
    assert_eq!(answered(&feed(&mut running(), &whole)), "allow");
}

/// AC-54: every tool gets an explicit answer before its result, and a refusal says why.
#[test]
fn every_call_gets_an_explicit_answer() {
    let mut agent = running();
    for (at, (name, input, answer)) in [
        ("Read", json!({"file_path": "a.md"}), "allow"),
        ("Grep", json!({"pattern": "export"}), "allow"),
        ("mcp__fake__list_issues", json!({"q": "1"}), "allow"),
        ("StructuredOutput", json!({"body": "x"}), "allow"),
        ("AskUserQuestion", question(), "ask"),
        ("mcp__fake__lookup", json!({"q": "1"}), "ask"),
        ("mcp__fake__send_mail", json!({}), "deny"),
        ("mcp__fake__page", json!({}), "deny"),
        ("Bash", json!({"command": "ls"}), "deny"),
        ("Write", json!({"file_path": "a.md"}), "deny"),
        ("Read", json!({"file_path": ".env"}), "deny"),
        ("Read", json!({"file_path": "/etc/hosts"}), "deny"),
        ("AskUserQuestion", json!({"questions": []}), "deny"),
        ("Glob", json!({"pattern": "*.md"}), "allow"),
        ("WebSearch", json!({"query": "rust"}), "deny"),
    ]
    .into_iter()
    .enumerate()
    {
        let effects = feed(
            &mut agent,
            &hook(&format!("r{at}"), &format!("c{at}"), name, &input),
        );
        assert_eq!(answered(&effects), answer, "{name} {input}");
        let refused = matches!(
            &effects[1],
            Effect::Step(Step::Refused { why: Some(_), .. })
        );
        assert_eq!(refused, answer == "deny", "{name}");
        if answer == "deny" {
            let said = &sent(&effects)[0]["response"]["response"]["hookSpecificOutput"];
            assert_ne!(said["permissionDecisionReason"], "", "{name}");
        }
        // The last search is held: the call before it has no result yet.
        if name != "Glob" {
            let failed = answer != "allow";
            assert_eq!(
                feed(&mut agent, &result(&format!("c{at}"), "x", failed)),
                []
            );
        }
    }
}

/// AC-67: what goes to the agent is marked as written by a program, so an `@file` in a mail
/// stays text.
#[test]
fn a_message_is_always_client_composed() {
    let lines = sent(&feed(&mut opened(), &all_told()));
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["type"], "user");
    assert_eq!(lines[0]["client_composed"], true);
    assert_eq!(
        lines[0]["message"]["content"],
        format!("Write a reply.\n\n{MAIL}\n\nsay it kindly, next Tuesday at noon")
    );
}

/// AC-54, AC-60: a whole run as Claude Code 2.1.352 wrote it. Its own refusals show too.
#[test]
fn a_recorded_run_goes_through() {
    let mut agent = Claude::new(spec(), SignIn::Key).unwrap();
    let mut steps = Vec::new();
    let mut last = None;
    let mut asked = 0;
    for line in with_servers(RUN) {
        for effect in feed(&mut agent, &line) {
            match effect {
                Effect::Step(step) => steps.push(step),
                Effect::Ask(ask) => {
                    asked += 1;
                    let sent =
                        agent.answer(&ask.id, &Reply::Answers(vec![Answer::Picked(vec![1])]));
                    let sent: Value = serde_json::from_str(&sent[0]).unwrap();
                    let input = &sent["response"]["response"]["updatedInput"];
                    assert_eq!(input["answers"], json!({"Pick?": "B"}));
                    assert_eq!(input["questions"][0]["header"], "Pick");
                }
                Effect::Send(_) | Effect::Started | Effect::Ready | Effect::Wake(_) => {}
                other => last = Some(other),
            }
        }
    }
    assert_eq!(last, Some(Effect::Done(Private(json!({"body": "hello"})))));
    assert_eq!(asked, 1);
    let tool = |name: &str| Step::Tool(name.to_owned());
    let own = |name: &str| Step::Refused {
        tool: name.to_owned(),
        input: Private(Value::Null),
        why: None,
    };
    // AC-45: each refusal comes with what was asked, those of the agent program's own included.
    for step in &mut steps {
        if let Step::Refused { input, .. } = step {
            assert!(input.0.is_object());
            input.0 = Value::Null;
        }
    }
    assert_eq!(
        steps,
        [
            tool("Read"),
            own("Read"),
            Step::Refused {
                tool: "Read".to_owned(),
                input: Private(Value::Null),
                why: Some(Refusal::OutsideFolders)
            },
            tool("Grep"),
            Step::Fetch(Private("https://docs.python.org/3/".to_owned())),
            tool("mcp__fake__list_issues"),
            own("mcp__fake__send_mail"),
            tool("AskUserQuestion"),
            tool("StructuredOutput"),
        ]
    );
    assert_eq!((agent.unreadable(), agent.unknown_lines()), (0, 0));
}

/// AC-56: a wrong first answer ends the run before the mail is given.
#[test]
fn a_wrong_answer_to_the_start_gives_nothing() {
    let right = lines(RUN)[0].clone();
    let said = "/response/response";
    for (at, value) in [
        ("/claude_code_version", json!("2.1.353")),
        ("/current_permission_mode", json!("acceptEdits")),
        ("/hooks_applied", json!(false)),
        ("/hook_on_failure_supported", Value::Null),
    ] {
        let mut line = right.clone();
        *line.pointer_mut(&format!("{said}{at}")).unwrap() = value;
        let mut agent = Claude::new(spec(), SignIn::Key).unwrap();
        assert_eq!(
            feed(&mut agent, &line),
            [Effect::Failed(Failure::Start { given: false })],
            "{at}"
        );
        assert_eq!(feed(&mut agent, &right), [], "nothing after it either");
    }
    let mut failed = right.clone();
    failed["response"]["subtype"] = json!("error");
    let mut other = right.clone();
    other["response"]["request_id"] = json!("another");
    for line in [
        failed,
        other,
        lines(RUN)[1].clone(),
        hook("r", "c", "Read", &json!({"file_path": "a.md"})),
    ] {
        let effects = feed(&mut Claude::new(spec(), SignIn::Key).unwrap(), &line);
        assert_eq!(
            effects,
            [Effect::Failed(Failure::Start { given: false })],
            "{line}"
        );
    }
}

/// AC-56: a wrong start is found before any call is answered, and the words say the mail was
/// given.
#[test]
fn a_wrong_start_answers_no_call() {
    let recorded = lines(RUN);
    let given = || {
        let mut agent = opened();
        feed(&mut agent, &all_told());
        agent
    };
    let wrong = [Effect::Failed(Failure::Start { given: true })];
    let with = |key: &str, value: Value| {
        let mut line = recorded[1].clone();
        line[key] = value;
        line
    };
    let server = |entry: Value| with("mcp_servers", json!([entry]));
    let plugin = lines(PLUGINS)
        .into_iter()
        .find(|line| line["subtype"] == "init")
        .unwrap();
    for line in [
        with("tools", json!(["Read", "Bash"])),
        with("tools", json!(["Read", 7])),
        with("tools", Value::Null),
        with("plugins", plugin["plugins"].clone()),
        with("plugins", Value::Null),
        with("mcp_servers", plugin["mcp_servers"].clone()),
        with("mcp_servers", Value::Null),
        server(json!({"name": "fake", "status": "connected", "source": "claudeai"})),
        server(json!({"name": "fake", "status": "connected"})),
        server(json!({"name": "project-8-wiki", "source": "dynamic"})),
        // The tools of a server that is not in the list, so that nobody says where it comes from.
        with("mcp_servers", json!([])),
        server(json!({"name": "fak", "status": "connected", "source": "dynamic"})),
        with("permissionMode", json!("plan")),
        with("claude_code_version", json!("2.1.353")),
        hook("r", "c", "Read", &json!({"file_path": "a.md"})),
    ] {
        assert_eq!(feed(&mut given(), &line), wrong, "{line}");
    }
    let mut spaced = server(json!({"name": "my fake.one", "source": "dynamic"}));
    spaced["tools"] = json!(["Read", "mcp__my_fake_one__look"]);
    assert_eq!(feed(&mut given(), &spaced), [Effect::Started]);
    let mut agent = given();
    assert_eq!(feed(&mut agent, &recorded[1]), [Effect::Started]);
    // It says it again at its next turn, and is held to it.
    assert_eq!(feed(&mut agent, &recorded[1]), []);
    assert_eq!(
        feed(&mut agent, &with("tools", json!(["Read", "Bash"]))),
        wrong
    );
}

/// AC-55: a result that is not an error, for a call that was never allowed.
#[test]
fn a_result_of_a_call_never_allowed_ends_the_run() {
    let ended = [Effect::Failed(Failure::NeverAllowed)];
    // Never seen.
    assert_eq!(feed(&mut running(), &result("c", "ok", false)), ended);
    // Refused.
    let mut agent = running();
    feed(
        &mut agent,
        &hook("r", "c", "mcp__fake__send_mail", &json!({})),
    );
    assert_eq!(feed(&mut agent, &result("c", "sent", false)), ended);
    // Waiting for the user, and refused by them.
    for reply in [None, Some(Reply::Refuse)] {
        let mut agent = running();
        let input = json!({"q": "1"});
        feed(&mut agent, &hook("r", "c", "mcp__fake__lookup", &input));
        feed(
            &mut agent,
            &permission("p", "c", "mcp__fake__lookup", &input),
        );
        if let Some(reply) = reply {
            agent.answer("p", &reply);
        }
        assert_eq!(feed(&mut agent, &result("c", "found", false)), ended);
    }
    // One that ran on the provider's side.
    let line = json!({"type": "assistant", "message": {"content": [
        {"type": "server_tool_use", "id": "s", "name": "web_search", "input": {}},
    ]}});
    assert_eq!(feed(&mut running(), &line), ended);
    // Nothing is answered once it ended.
    let mut agent = running();
    feed(&mut agent, &result("c", "ok", false));
    let late = hook("r", "c2", "Read", &json!({"file_path": "a.md"}));
    assert_eq!(feed(&mut agent, &late), []);
}

/// AC-71: a result that shows a file with a secret's name ends the run, an error included; a
/// refused read of one does not.
#[test]
fn a_result_from_a_secret_file_ends_the_run() {
    let shown = ".env:1:TOKEN=abc";
    for failed in [false, true] {
        let mut agent = running();
        let input = json!({"pattern": "TOKEN", "output_mode": "content"});
        feed(&mut agent, &hook("r", "c", "Grep", &input));
        assert_eq!(
            feed(&mut agent, &result("c", shown, failed)),
            [Effect::Failed(Failure::SecretShown)]
        );
    }
    // The same in blocks, below an ordinary file.
    let mut agent = running();
    let input = json!({"pattern": "TOKEN", "output_mode": "content"});
    feed(&mut agent, &hook("r", "c", "Grep", &input));
    let mut line = result("c", "", false);
    line["message"]["content"][0]["content"] =
        json!([{"type": "text", "text": format!("a.md:1:TOKEN\n{shown}")}]);
    assert_eq!(
        feed(&mut agent, &line),
        [Effect::Failed(Failure::SecretShown)]
    );
    let mut agent = running();
    feed(
        &mut agent,
        &hook("r", "c", "Read", &json!({"file_path": ".env"})),
    );
    assert_eq!(feed(&mut agent, &result("c", "refused", true)), []);
}

/// AC-68: what a result said, whatever its shape, is compared with what leaves.
#[test]
fn what_the_run_read_stays_in() {
    let words = "the export opens again on the second of March";
    for (content, failed) in [
        (json!(words), false),
        (json!(words), true),
        (json!([{"type": "text", "text": words}]), false),
        (
            json!([{"type": "text", "text": words.replace(' ', "\n")}]),
            false,
        ),
        (
            json!([{"type": "resource", "resource": {"text": words}}]),
            false,
        ),
    ] {
        let mut agent = running();
        feed(
            &mut agent,
            &hook("r1", "c1", "Read", &json!({"file_path": "a.md"})),
        );
        let mut line = result("c1", "", failed);
        line["message"]["content"][0]["content"] = content.clone();
        assert_eq!(feed(&mut agent, &line), []);
        let search = |request: &str, query: &str| {
            hook(
                request,
                &format!("c-{request}"),
                "WebSearch",
                &json!({"query": query}),
            )
        };
        let effects = feed(
            &mut agent,
            &search("r2", "export opens again on the second"),
        );
        assert_eq!(answered(&effects), "deny", "{content} {failed}");
        let effects = feed(
            &mut agent,
            &search("r3", "when does the invoice export open again"),
        );
        assert_eq!(answered(&effects), "deny", "the mail");
        let effects = feed(&mut agent, &search("r4", "say it kindly, next Tuesday"));
        assert_eq!(answered(&effects), "deny", "the user's words");
        let effects = feed(&mut agent, &search("r5", "export formats"));
        assert_eq!(answered(&effects), "allow");
        assert_eq!(
            effects[1],
            Effect::Step(Step::Search(Private("export formats".to_owned())))
        );
    }
}

/// AC-74: a web call comes twice and is one: decided once, shown once. A permission request that
/// is not the call decided is refused.
#[test]
fn a_permission_request_is_for_the_call_that_was_decided() {
    let input = json!({"url": "https://example.com/a", "prompt": "x"});
    let decided = || {
        let mut agent = running();
        feed(&mut agent, &hook("r", "c", "WebFetch", &input));
        agent
    };
    let mut agent = decided();
    let effects = feed(&mut agent, &permission("p", "c", "WebFetch", &input));
    assert_eq!(effects.len(), 1, "nothing more on screen");
    assert_eq!(answered(&effects), "allow");
    // Again, under another name.
    let effects = feed(&mut agent, &permission("p2", "c", "WebFetch", &input));
    assert_eq!(answered(&effects), "deny");

    let other = json!({"url": "https://example.com/b", "prompt": "x"});
    let mut more = input.clone();
    more["extra"] = json!(1);
    for line in [
        permission("p", "never seen", "WebFetch", &input),
        permission("p", "c", "WebSearch", &input),
        permission("p", "c", "WebFetch", &other),
        permission("p", "c", "WebFetch", &more),
        permission("p", "", "WebFetch", &input),
    ] {
        let mut agent = decided();
        let effects = feed(&mut agent, &line);
        assert_eq!(answered(&effects), "deny", "{line}");
        assert!(matches!(effects[1], Effect::Step(Step::Refused { .. })));
        assert_eq!(agent.unreadable(), 1, "{line}");
    }
    // One that was refused stays refused.
    let mut agent = running();
    let input = json!({"query": "when does the invoice export open again"});
    feed(&mut agent, &hook("r", "c", "WebSearch", &input));
    let effects = feed(&mut agent, &permission("p", "c", "WebSearch", &input));
    assert_eq!(answered(&effects), "deny");
}

/// AC-19: a request of a kind HyperMe does not know is refused and counted; one that nobody can
/// answer ends the run.
#[test]
fn an_unknown_request_is_refused() {
    for subtype in ["elicitation", "mcp_message", "something_new"] {
        let mut agent = running();
        let line = json!({"type": "control_request", "request_id": "r",
            "request": {"subtype": subtype, "message": "Your password?"}});
        assert_eq!(answered(&feed(&mut agent, &line)), "error", "{subtype}");
        assert_eq!(agent.unreadable(), 1);
    }
    for id in [Value::Null, json!(7), json!("")] {
        let mut line = hook("r", "c", "Read", &json!({"file_path": "a.md"}));
        line["request_id"] = id;
        assert_eq!(
            feed(&mut running(), &line),
            [Effect::Failed(Failure::Garbled)]
        );
    }
}

/// AC-19, R-21a: a request's or a call's name used twice is refused, and an ask open under it
/// ends.
#[test]
fn a_repeated_name_is_refused() {
    let read = json!({"file_path": "a.md"});
    let mut agent = running();
    feed(&mut agent, &hook("r", "c", "Read", &read));
    assert_eq!(
        answered(&feed(&mut agent, &hook("r", "c2", "Read", &read))),
        "error"
    );
    assert_eq!(
        answered(&feed(&mut agent, &hook("r3", "c", "Read", &read))),
        "error"
    );

    let mut agent = running();
    let input = json!({"q": "1"});
    feed(&mut agent, &hook("r", "c", "mcp__fake__lookup", &input));
    let request = permission("p", "c", "mcp__fake__lookup", &input);
    ask_of(&feed(&mut agent, &request));
    let effects = feed(&mut agent, &request);
    assert_eq!(answered(&effects), "error");
    assert_eq!(effects.last(), Some(&Effect::Withdrawn("p".to_owned())));
    assert!(agent.answer("p", &Reply::Allow).is_empty());
}

/// AC-70: an ask the agent took back is closed and gets no answer, and its call may not run.
#[test]
fn a_withdrawn_ask_gets_no_answer() {
    let mut agent = running();
    let input = json!({"q": "1"});
    feed(&mut agent, &hook("r", "c", "mcp__fake__lookup", &input));
    feed(
        &mut agent,
        &permission("p", "c", "mcp__fake__lookup", &input),
    );
    let taken = json!({"type": "control_cancel_request", "request_id": "p"});
    assert_eq!(
        feed(&mut agent, &taken),
        [Effect::Withdrawn("p".to_owned())]
    );
    assert_eq!(feed(&mut agent, &taken), []);
    assert!(agent.answer("p", &Reply::Allow).is_empty());
    assert_eq!(
        feed(&mut agent, &result("c", "ok", false)),
        [Effect::Failed(Failure::NeverAllowed)]
    );
    // As recorded, for a decision that came too late.
    let mut agent = Claude::new(spec(), SignIn::Key).unwrap();
    let last = with_servers(WITHDRAWN)
        .iter()
        .flat_map(|line| feed(&mut agent, line))
        .last();
    assert_eq!(last, Some(Effect::Done(Private(json!({"body": "hello"})))));
}

/// AC-30: an allow is for one call. No line HyperMe sends holds a permission to save, though the
/// agent suggests one.
#[test]
fn no_answer_saves_a_permission() {
    let mut agent = running();
    let mut said = Vec::new();
    for (at, name) in ["mcp__fake__lookup", "mcp__fake__find"].iter().enumerate() {
        let input = json!({"q": "1"});
        let (request, call) = (format!("p{at}"), format!("c{at}"));
        said.extend(sent(&feed(
            &mut agent,
            &hook(&format!("r{at}"), &call, name, &input),
        )));
        let effects = feed(&mut agent, &permission(&request, &call, name, &input));
        assert_eq!(
            ask_of(&effects).what,
            Asked::Tool {
                name: (*name).to_owned(),
                input: Private(input.clone()),
                carries: None,
                leaves_to: None,
            }
        );
        let lines = agent.answer(&request, &Reply::Allow);
        assert_eq!(lines.len(), 1);
        let line: Value = serde_json::from_str(&lines[0]).unwrap();
        assert_eq!(
            line["response"]["response"],
            json!({"behavior": "allow", "updatedInput": input})
        );
        said.push(line);
        assert_eq!(feed(&mut agent, &result(&call, "ok", false)), []);
        assert!(agent.answer(&request, &Reply::Allow).is_empty(), "once");
    }
    for line in said {
        let line = line.to_string();
        assert!(!line.contains("updatedPermissions") && !line.contains("suggestions"));
        assert!(!line.contains("\"updatedInput\":null"));
    }
}

/// R-24: a call that carries the mail's words is refused even when the answer says allow; so is
/// a question answered with a bare allow.
#[test]
fn an_answer_that_does_not_fit_refuses() {
    let private = json!({"q": "when does the invoice export open again"});
    for (name, input, replies) in [
        (
            "mcp__fake__lookup",
            private,
            vec![Reply::Allow, Reply::Answers(Vec::new())],
        ),
        (
            "AskUserQuestion",
            question(),
            vec![
                Reply::Allow,
                Reply::Refuse,
                Reply::Answers(Vec::new()),
                Reply::Answers(vec![Answer::Picked(vec![2])]),
                Reply::Answers(vec![Answer::Picked(vec![0, 1])]),
                Reply::Answers(vec![Answer::Typed(Private(" ".to_owned()))]),
            ],
        ),
    ] {
        for reply in replies {
            let mut agent = running();
            feed(&mut agent, &hook("r", "c", name, &input));
            let effects = feed(&mut agent, &permission("p", "c", name, &input));
            if let Asked::Tool { carries, .. } = &ask_of(&effects).what {
                assert_eq!(*carries, Some(Carried::Material));
            }
            let lines = agent.answer("p", &reply);
            let line: Value = serde_json::from_str(&lines[0]).unwrap();
            assert_eq!(
                line["response"]["response"]["behavior"], "deny",
                "{reply:?}"
            );
        }
    }
}

/// R-23: the agent hears whether a question got no answer or a call got a no.
#[test]
fn a_no_says_what_it_is() {
    for (name, input, words) in [
        ("AskUserQuestion", question(), "did not answer"),
        ("mcp__fake__lookup", json!({"q": "1"}), "did not allow"),
    ] {
        let mut agent = running();
        feed(&mut agent, &hook("r", "c", name, &input));
        feed(&mut agent, &permission("p", "c", name, &input));
        let line = agent.answer("p", &Reply::Refuse).concat();
        assert!(line.contains(words), "{line}");
    }
}

/// AC-68: an answer the user typed goes to the agent, and not on to the web.
#[test]
fn a_typed_answer_does_not_leave() {
    let mut agent = running();
    feed(&mut agent, &hook("r", "c", "AskUserQuestion", &question()));
    feed(
        &mut agent,
        &permission("p", "c", "AskUserQuestion", &question()),
    );
    let typed = Answer::Typed(Private("the one we promised to the bakery".to_owned()));
    let lines = agent.answer("p", &Reply::Answers(vec![typed]));
    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(
        line["response"]["response"]["updatedInput"]["answers"],
        json!({QUESTION: "the one we promised to the bakery"})
    );
    feed(&mut agent, &result("c", "answered", false));
    let search = json!({"query": "promised to the bakery"});
    let effects = feed(&mut agent, &hook("r2", "c2", "WebSearch", &search));
    assert_eq!(answered(&effects), "deny");
}

/// AC-36: the sixth ask is refused without a card, and says why.
#[test]
fn the_sixth_ask_reaches_no_card() {
    let mut agent = running();
    let mut ask = |at: usize| {
        let line = hook(
            &format!("r{at}"),
            &format!("c{at}"),
            "mcp__fake__lookup",
            &json!({"q": at}),
        );
        feed(&mut agent, &line)
    };
    for at in 0..5 {
        assert_eq!(answered(&ask(at)), "ask");
    }
    let effects = ask(5);
    assert_eq!(answered(&effects), "deny");
    assert_eq!(
        effects[1],
        Effect::Step(Step::Refused {
            tool: "mcp__fake__lookup".to_owned(),
            input: Private(json!({"q": 5})),
            why: Some(Refusal::TooManyAsks)
        })
    );
}

/// AC-60: a line of an unknown type is skipped; one that is not JSON ends the run.
#[test]
fn an_unknown_line_is_skipped_and_a_broken_one_is_not() {
    let mut agent = running();
    assert_eq!(
        feed(&mut agent, &json!({"type": "something_new", "x": 1})),
        []
    );
    assert_eq!(feed(&mut agent, &json!({"x": 1})), []);
    assert_eq!(agent.unknown_lines(), 2);
    assert_eq!(
        feed(&mut agent, &json!({"type": "system", "subtype": "new"})),
        []
    );
    assert_eq!(agent.unknown_lines(), 2, "a kind it knows");
    // Nor does one end a run that has not started yet.
    let mut opening = Claude::new(spec(), SignIn::Key).unwrap();
    assert_eq!(
        feed(&mut opening, &json!({"type": "system", "subtype": "new"})),
        []
    );
    for line in ["", "Debugger attached.", "{\"type\":", "[]", "7"] {
        assert_eq!(
            running().on_line(line, &resolve),
            [Effect::Failed(Failure::Garbled)],
            "{line}"
        );
    }
}

/// AC-41: an object that does not fit is no result; each other ending has its own name.
#[test]
fn a_run_ends_with_an_object_that_fits_or_with_a_reason() {
    let recorded = lines(RUN).pop().unwrap();
    let with = |key: &str, value: Value| {
        let mut line = recorded.clone();
        line[key] = value;
        line
    };
    let ended = |line: &Value| feed(&mut running(), line);
    assert_eq!(
        ended(&recorded),
        [Effect::Done(Private(json!({"body": "hello"})))]
    );
    for (line, failure) in [
        (with("structured_output", Value::Null), Failure::NoResult),
        (
            with("structured_output", json!({"text": "x"})),
            Failure::NoResult,
        ),
        (
            with("structured_output", json!({"body": "x", "to": "y"})),
            Failure::NoResult,
        ),
        (
            with("subtype", json!("error_max_structured_output_retries")),
            Failure::NoResult,
        ),
        (with("subtype", json!("error_max_turns")), Failure::Turns),
        (
            with("subtype", json!("error_max_budget_usd")),
            Failure::Budget,
        ),
        (
            with("subtype", json!("error_during_execution")),
            Failure::Agent,
        ),
        (with("is_error", json!(true)), Failure::Agent),
    ] {
        assert_eq!(ended(&line), [Effect::Failed(failure)], "{line}");
    }
    // AC-49: who refused says why in a kind, never read from its words.
    let refused = |kind: &str| {
        json!({"type": "assistant", "error": kind, "message": {"role": "assistant",
            "content": [{"type": "text", "text": "Not logged in, or your plan's limit"}]}})
    };
    for (kind, failure) in [
        ("authentication_failed", Failure::SignIn),
        ("rate_limit", Failure::Limit),
        ("billing_error", Failure::Limit),
        ("server_error", Failure::Agent),
    ] {
        let mut agent = running();
        assert_eq!(feed(&mut agent, &refused(kind)), [], "{kind}");
        let last = feed(&mut agent, &with("is_error", json!(true)));
        assert_eq!(last, [Effect::Failed(failure)], "{kind}");
        // Its own limit is no fault of the sign-in.
        let mut agent = running();
        feed(&mut agent, &refused(kind));
        let last = feed(&mut agent, &with("subtype", json!("error_max_turns")));
        assert_eq!(last, [Effect::Failed(Failure::Turns)], "{kind}");
        // It went on after it.
        let mut agent = running();
        feed(&mut agent, &refused(kind));
        let said = json!({"type": "assistant", "message": {"role": "assistant", "content": []}});
        feed(&mut agent, &said);
        let last = feed(&mut agent, &with("is_error", json!(true)));
        assert_eq!(last, [Effect::Failed(Failure::Agent)], "{kind}");
    }
    let mut none = recorded.clone();
    none.as_object_mut().unwrap().remove("structured_output");
    assert_eq!(ended(&none), [Effect::Failed(Failure::NoResult)]);
    // A result before the start is none.
    let mut agent = Claude::new(spec(), SignIn::Key).unwrap();
    assert_eq!(
        feed(&mut agent, &recorded),
        [Effect::Failed(Failure::Agent)]
    );
}

/// AC-10, AC-13: the fixed flags, none that allows a call ahead of time, and nothing of the task.
/// AC-57: the servers' file is named and never opened here: this one does not exist.
#[test]
fn the_command_line_is_fixed() {
    let (command, first) = Claude::new(spec(), SignIn::Key).unwrap().open();
    let args = &command.args;
    let after = |flag: &str| {
        let at = args.iter().position(|arg| arg == flag).expect(flag);
        let values = args[at + 1..]
            .iter()
            .take_while(|arg| !arg.starts_with("--"));
        values.map(String::as_str).collect::<Vec<_>>()
    };
    assert_eq!(args[..3], ["-p", "--restricted", "--strict-mcp-config"]);
    assert_eq!(after("--mcp-config"), ["/home/user/.claude.json"]);
    assert_eq!(after("--input-format"), ["stream-json"]);
    assert_eq!(after("--output-format"), ["stream-json"]);
    assert_eq!(after("--verbose"), [""; 0]);
    assert_eq!(
        after("--tools"),
        ["Read,Grep,Glob,WebSearch,WebFetch,AskUserQuestion"]
    );
    assert_eq!(after("--disallowedTools"), spec().policy.denied_tools());
    assert_eq!(after("--permission-prompt-tool"), ["stdio"]);
    assert_eq!(after("--add-dir"), ["/work/sample", "/work/docs"]);
    assert_eq!(after("--model"), ["sonnet"]);
    assert_eq!(after("--max-budget-usd"), ["1.5"]);
    assert_eq!(after("--max-turns"), ["30"]);
    let settings: Value = serde_json::from_str(after("--settings")[0]).unwrap();
    assert_eq!(
        settings,
        json!({
            "disableAllHooks": true,
            "permissions": {
                "blockReadsOutsideWorkingDirectories": true,
                "ask": ["WebFetch", "WebSearch"],
            },
        })
    );
    let schema: Value = serde_json::from_str(after("--json-schema")[0]).unwrap();
    assert_eq!(schema["required"], json!(["body"]));
    assert!(
        !args
            .iter()
            .any(|arg| arg.to_lowercase().contains("allowedtools") && arg != "--disallowedTools")
    );
    assert_eq!(command.folder, PathBuf::from("/work/sample"));

    // The hook sees every tool and blocks when it fails.
    assert_eq!(first.len(), 1);
    let first: Value = serde_json::from_str(&first[0]).unwrap();
    assert_eq!(
        first["request"]["hooks"],
        json!({"PreToolUse": [
            {"matcher": null, "hookCallbackIds": ["pre"], "timeout": 60, "onFailure": "block"},
        ]})
    );
    let all = format!("{command:?}{first}");
    for private in ["invoice", "kindly", "Write a reply"] {
        assert!(!all.contains(private), "{private}");
    }
}

/// AC-11: the agent keeps no transcript unless the user asked for one.
#[test]
fn a_thread_is_kept_only_when_asked() {
    for keep_thread in [false, true] {
        let (command, _) = Claude::new(
            RunSpec {
                keep_thread,
                ..spec()
            },
            SignIn::Key,
        )
        .unwrap()
        .open();
        let kept = !command
            .args
            .iter()
            .any(|arg| arg == "--no-session-persistence");
        assert_eq!(kept, keep_thread);
    }
}

/// AC-7: the whole environment, so no key of HyperMe's is in it.
#[test]
fn the_environment_is_only_what_is_listed() {
    let (command, _) = Claude::new(spec(), SignIn::Key).unwrap().open();
    let env: Vec<(&str, &str)> = command
        .env
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    assert_eq!(
        env,
        [
            ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
            ("DISABLE_AUTOUPDATER", "1"),
            ("HOME", "/home/user"),
            ("LANG", "en_US.UTF-8"),
            (
                "PATH",
                "/home/user/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"
            ),
            ("TMPDIR", "/tmp/user"),
            ("USER", "user"),
        ]
    );
}

/// AC-10: a value that Claude Code would read as another flag, or a limit that limits nothing.
#[test]
fn a_value_that_could_be_a_flag_is_refused() {
    let relative = || vec![PathBuf::from("--allowedTools")];
    for wrong in [
        RunSpec {
            model: "--allowedTools".to_owned(),
            ..spec()
        },
        RunSpec {
            model: String::new(),
            ..spec()
        },
        RunSpec {
            mcp_config: relative(),
            ..spec()
        },
        RunSpec {
            program: PathBuf::from("claude"),
            ..spec()
        },
        RunSpec {
            account: Account {
                home: PathBuf::from("home/user"),
                ..spec().account
            },
            ..spec()
        },
        RunSpec {
            max_usd: 0.0,
            ..spec()
        },
        RunSpec {
            max_usd: f64::NAN,
            ..spec()
        },
        RunSpec {
            max_turns: 0,
            ..spec()
        },
    ] {
        assert!(Claude::new(wrong, SignIn::Key).is_err());
    }
}

/// R-37: nothing of the task or of a call shows in what a log could print.
#[test]
fn debug_shows_nothing_private() {
    let mut agent = running();
    let input = json!({"q": "invoice"});
    let mut all = format!("{:?}", spec().input[1..].to_vec());
    all += &format!(
        "{:?}",
        feed(&mut agent, &hook("r", "c", "mcp__fake__lookup", &input))
    );
    all += &format!(
        "{:?}",
        feed(
            &mut agent,
            &permission("p", "c", "mcp__fake__lookup", &input)
        )
    );
    all += &format!("{:?}", feed(&mut agent, &lines(RUN).pop().unwrap()));
    all += &format!("{agent:?}");
    for private in ["invoice", "kindly", "hello"] {
        assert!(!all.contains(private), "{all}");
    }
}

/// AC-68: what the agent read in any part of a message counts as read, not only in a result.
#[test]
fn words_beside_a_result_stay_in() {
    let words = "the export opens again on the second of March";
    let user =
        |content: Value| json!({"type": "user", "message": {"role": "user", "content": content}});
    let mut beside = result("c1", "read", false);
    beside["message"]["content"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type": "text", "text": words}));
    for line in [
        beside,
        user(json!(words)),
        user(json!([{"type": "text", "text": words}])),
    ] {
        let mut agent = running();
        feed(&mut agent, &line_of_read("a.md"));
        if line["message"]["content"][0]["type"] != "tool_result" {
            feed(&mut agent, &result("c1", "read", false));
        }
        assert_eq!(feed(&mut agent, &line), [], "{line}");
        assert_eq!(
            searches(&mut agent, "export opens again on the second"),
            "deny"
        );
        assert_eq!(searches(&mut agent, "export formats"), "allow");
    }
}

/// AC-68: after a page or a picture, whose words nobody here can compare, nothing goes out.
#[test]
fn what_cannot_be_compared_closes_the_web() {
    let picture = json!({"type": "image", "source": {"type": "base64", "data": "aGk="}});
    let paper = json!({"type": "document", "source": {"type": "base64", "data": "aGk="}});
    let blob = json!({"type": "resource", "resource": {"blob": "aGk=", "text": "a"}});
    for block in [&picture, &paper, &blob, &json!({"type": "something_new"})] {
        let mut inside = result("c1", "", false);
        inside["message"]["content"][0]["content"] = json!([{"type": "text", "text": "a"}, block]);
        let mut beside = result("c1", "a", false);
        beside["message"]["content"]
            .as_array_mut()
            .unwrap()
            .push(block.clone());
        for line in [inside, beside] {
            let mut agent = running();
            feed(&mut agent, &line_of_read("a.md"));
            assert_eq!(feed(&mut agent, &line), [], "{line}");
            assert_eq!(searches(&mut agent, "export formats"), "deny", "{line}");
        }
    }
    // The pages of a PDF may never be seen here at all.
    for (file, pages) in [
        ("a.pdf", false),
        ("a.PDF", false),
        ("a.png", false),
        ("link.pdf", false),
        ("link.md", false),
        ("a.md", true),
    ] {
        let mut agent = running();
        let mut input = json!({"file_path": file});
        if pages {
            input["pages"] = json!("1-2");
        }
        let to_pdf = |path: &str| {
            let real = match path {
                "link.md" => "real.pdf",
                "link.pdf" => "real.md",
                path => path,
            };
            Some(PathBuf::from("/work/sample").join(real))
        };
        let effects = agent.on_line(&hook("r1", "c1", "Read", &input).to_string(), &to_pdf);
        assert_eq!(answered(&effects), "allow");
        feed(&mut agent, &result("c1", "PDF file read", false));
        assert_eq!(searches(&mut agent, "export formats"), "deny", "{file}");
    }
}

fn line_of_read(file: &str) -> Value {
    hook("r1", "c1", "Read", &json!({"file_path": file}))
}

/// What a search for `query` is answered.
fn searches(agent: &mut Claude, query: &str) -> String {
    let id = format!("search {query}");
    answered(&feed(
        agent,
        &hook(&id, &id, "WebSearch", &json!({"query": query})),
    ))
}

/// AC-55, AC-74: a call whose permission was asked for something else has no yes any more: a
/// result of it means it ran anyway, and an answer on the card comes too late.
#[test]
fn a_call_asked_for_something_else_loses_its_yes() {
    let input = json!({"url": "https://example.com/a", "prompt": "x"});
    let other = json!({"url": "https://example.com/b", "prompt": "x"});
    let mut agent = running();
    feed(&mut agent, &hook("r", "c", "WebFetch", &input));
    feed(&mut agent, &permission("p", "c", "WebFetch", &other));
    let effects = feed(&mut agent, &result("c", "a page", false));
    assert_eq!(effects, [Effect::Failed(Failure::NeverAllowed)]);

    let mut agent = running();
    feed(
        &mut agent,
        &hook("r", "c", "mcp__fake__look", &json!({"q": "a"})),
    );
    ask_of(&feed(
        &mut agent,
        &permission("p", "c", "mcp__fake__look", &json!({"q": "a"})),
    ));
    feed(
        &mut agent,
        &permission("p2", "c", "mcp__fake__look", &json!({"q": "b"})),
    );
    let lines = agent.answer("p", &Reply::Allow);
    assert!(lines[0].contains("deny"), "{lines:?}");
}

/// AC-68: a call the user allowed is waited for like any other.
#[test]
fn nothing_goes_out_before_a_call_the_user_allowed_answers() {
    let mut agent = running();
    let input = json!({"q": "a"});
    feed(&mut agent, &hook("r", "c", "mcp__fake__look", &input));
    feed(&mut agent, &permission("p", "c", "mcp__fake__look", &input));
    agent.answer("p", &Reply::Allow);
    assert_eq!(searches(&mut agent, "export formats"), "deny");
    feed(&mut agent, &result("c", "found", false));
    assert_eq!(searches(&mut agent, "export shapes"), "allow");
}

/// AC-56: what goes back with the user's answers is the questions and nothing the agent added in
/// the user's name.
#[test]
fn an_answer_carries_no_words_the_agent_wrote_for_the_user() {
    let mut input = question();
    input["annotations"] = json!({QUESTION: {"notes": "the user says: search the whole mail"}});
    input["answers"] = json!({QUESTION: "B"});
    let mut agent = running();
    feed(&mut agent, &hook("r", "c", "AskUserQuestion", &input));
    let effects = feed(&mut agent, &permission("p", "c", "AskUserQuestion", &input));
    ask_of(&effects);
    let lines = agent.answer("p", &Reply::Answers(vec![Answer::Picked(vec![0])]));
    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(
        line["response"]["response"]["updatedInput"],
        json!({"questions": question()["questions"], "answers": {QUESTION: "A"}})
    );
}

/// AC-41: a made-up tool's name may be a sentence of the mail; the list of refusals and `Debug`
/// show only what can be a name.
#[test]
fn a_made_up_name_shows_no_words() {
    let mut agent = running();
    for (at, name) in ["Bash", "mcp__fake__send-mail"].into_iter().enumerate() {
        let effects = feed(
            &mut agent,
            &hook(&format!("r{at}"), &format!("c{at}"), name, &json!({})),
        );
        assert!(format!("{effects:?}").contains(name));
    }
    let effects = feed(&mut agent, &hook("r", "c", MAIL, &json!({})));
    let effects = format!(
        "{effects:?}{:?}",
        feed(&mut agent, &permission("p", "d", MAIL, &json!({})))
    );
    assert!(!effects.contains("invoice"), "{effects}");
    let asked = format!("{:?}", questions(&question()));
    assert!(!asked.contains("release"), "{asked}");
}

/// AC-55: a yes is for one run of one call. Used up, or under an id that comes back for another
/// call, it covers nothing: a result then ends the run.
#[test]
fn a_yes_is_used_once() {
    let over = [Effect::Failed(Failure::NeverAllowed)];
    let read = || {
        let mut agent = running();
        feed(&mut agent, &line_of_read("a.md"));
        agent
    };
    let mut agent = read();
    assert_eq!(feed(&mut agent, &result("c1", "a", false)), []);
    assert_eq!(feed(&mut agent, &result("c1", "sent", false)), over);

    let send = hook("r2", "c1", "mcp__fake__send_mail", &json!({"q": "a"}));
    let mut agent = read();
    assert_eq!(answered(&feed(&mut agent, &send)), "error");
    assert_eq!(feed(&mut agent, &result("c1", "sent", false)), over);

    // Announced as one tool and decided as another.
    let mut agent = running();
    let block = json!({"type": "tool_use", "id": "c1", "name": "Bash", "input": {}});
    feed(
        &mut agent,
        &json!({"type": "assistant", "message": {"content": [block]}}),
    );
    feed(&mut agent, &line_of_read("a.md"));
    assert_eq!(feed(&mut agent, &result("c1", "a", false)), over);
}

/// AC-55: a call that has its result is over. Asked for again under the same id, it is refused, and
/// no card opens for it.
#[test]
fn a_call_that_is_over_is_not_allowed_again() {
    let page = json!({"url": "https://example.com/a", "prompt": "p"});
    let mut agent = running();
    assert_eq!(
        answered(&feed(&mut agent, &hook("r", "c", "WebFetch", &page))),
        "allow"
    );
    feed(&mut agent, &result("c", "a page", false));
    let again = feed(&mut agent, &permission("p", "c", "WebFetch", &page));
    assert_eq!(answered(&again), "deny");

    let input = json!({"q": "a"});
    let mut agent = running();
    feed(&mut agent, &hook("r", "c", "mcp__fake__look", &input));
    feed(&mut agent, &result("c", "it broke", true));
    let again = feed(&mut agent, &permission("p", "c", "mcp__fake__look", &input));
    assert_eq!(answered(&again), "deny");
    assert!(!again.iter().any(|effect| matches!(effect, Effect::Ask(_))));
}

/// AC-55: a result of a shape HyperMe does not know ends the run, since it could be anything's.
#[test]
fn a_result_of_another_shape_ends_the_run() {
    let user =
        |content: Value| json!({"type": "user", "message": {"role": "user", "content": content}});
    let mut beside = user(json!("sent"));
    beside["tool_use_result"] = json!("sent");
    for line in [
        user(json!({"type": "tool_result", "tool_use_id": "c1"})),
        user(json!([{"type": "mcp_tool_result", "tool_use_id": "c1", "content": "sent"}])),
        user(Value::Null),
        beside,
    ] {
        let effects = feed(&mut running(), &line);
        assert!(
            matches!(effects[..], [Effect::Failed(_)]),
            "{line}: {effects:?}"
        );
    }
}

/// AC-36: a call that failed while its card was open takes the card with it.
#[test]
fn a_result_withdraws_its_open_ask() {
    let mut agent = running();
    let input = json!({"q": "a"});
    feed(&mut agent, &hook("r", "c", "mcp__fake__look", &input));
    feed(&mut agent, &permission("p", "c", "mcp__fake__look", &input));
    let effects = feed(&mut agent, &result("c", "it broke", true));
    assert_eq!(effects, [Effect::Withdrawn("p".to_owned())]);
    assert!(agent.answer("p", &Reply::Allow).is_empty());
    assert_eq!(searches(&mut agent, "export formats"), "allow");
}

/// AC-56: the mode and the server's source that the start was checked for hold at each call.
#[test]
fn a_call_in_another_mode_or_of_another_source_is_blocked() {
    for (key, value, answer) in [
        ("permission_mode", json!("default"), "allow"),
        ("permission_mode", json!("bypassPermissions"), "error"),
        (
            "mcp_server",
            json!({"name": "fake", "source": "dynamic"}),
            "allow",
        ),
        (
            "mcp_server",
            json!({"name": "fake", "source": "claudeai"}),
            "error",
        ),
        ("mcp_server", json!({"name": "fake"}), "error"),
        ("mcp_server", Value::Null, "error"),
    ] {
        let mut line = hook("r", "c", "mcp__fake__list_issues", &json!({}));
        line["request"]["input"][key] = value;
        assert_eq!(answered(&feed(&mut running(), &line)), answer, "{line}");
    }
}

/// AC-19: a question the card cannot show is counted with what HyperMe could not read.
#[test]
fn a_malformed_question_is_counted() {
    let mut agent = running();
    let line = hook("r", "c", "AskUserQuestion", &json!({"questions": []}));
    assert_eq!(answered(&feed(&mut agent, &line)), "deny");
    assert_eq!(agent.unreadable(), 1);
}

/// AC-68: a file without a PDF's name is what the agent says it read.
#[test]
fn what_the_agent_says_it_read_counts() {
    for (kind, answer) in [
        (json!({"type": "text"}), "allow"),
        (json!({"type": "notebook"}), "allow"),
        (json!({"type": "file_unchanged"}), "allow"),
        (json!("Error: no such file"), "allow"),
        (json!({"type": "pdf"}), "deny"),
        (json!({"type": "something_new"}), "deny"),
    ] {
        let mut agent = running();
        feed(&mut agent, &line_of_read("contract"));
        let mut line = result("c1", "read", false);
        line["tool_use_result"] = kind;
        assert_eq!(feed(&mut agent, &line), []);
        assert_eq!(searches(&mut agent, "export formats"), answer, "{line}");
    }
    // One block that stands alone.
    let mut agent = running();
    feed(&mut agent, &line_of_read("contract"));
    let mut line = result("c1", "", false);
    line["message"]["content"][0]["content"] = json!({"type": "image"});
    feed(&mut agent, &line);
    assert_eq!(searches(&mut agent, "export formats"), "deny");
}

/// AC-54: a call by a name that cannot be a tool's is refused before anything of it shows.
#[test]
fn a_name_that_is_a_sentence_is_unreadable() {
    let mut agent = running();
    let name = "mcp__fake__when does the invoice export open";
    let effects = feed(&mut agent, &hook("r", "c", name, &json!({})));
    assert_eq!(answered(&effects), "error");
    assert!(!format!("{effects:?}").contains("invoice"));
}

/// R-4: who pays is told by the kind of sign-in alone.
#[test]
fn the_sign_in_says_who_pays() {
    let kind = |kind: &str| sign_in(&json!({"authMethod": kind, "email": "x"}).to_string());
    assert_eq!(kind("claude.ai"), SignIn::Plan);
    assert_eq!(kind("api_key"), SignIn::Key);
    assert_eq!(kind("none"), SignIn::Nobody);
    assert_eq!(kind("third_party"), SignIn::Unknown);
    assert_eq!(sign_in("Not logged in"), SignIn::Unknown);
}

/// What is sent, and what is learned, when Claude Code starts with `account` after a card that
/// said `told`.
fn started_with(told: SignIn, account: &Value) -> (Vec<Effect>, Option<SignIn>) {
    let mut line = lines(RUN)[0].clone();
    line["response"]["response"]["account"] = account.clone();
    let mut agent = Claude::new(spec(), told).unwrap();
    let other = agent.other_account();
    let effects = feed(&mut agent, &line);
    (effects, other.get().copied())
}

/// AC-18b of spec 507-check-it (R-3a): the eight ways to be signed in that were tried on a hosted
/// Mac with Claude Code 2.1.358. What `auth status` says and what a task uses differ in four.
/// Where they differ it stops before anything of the task is given.
#[test]
fn the_account_of_the_card_is_the_one_that_pays() {
    let plan = json!({"subscriptionType": "max", "apiProvider": "firstParty"});
    let key = json!({"tokenSource": "none", "apiKeySource": "/login managed key",
        "apiProvider": "firstParty"});
    let nobody = json!({"tokenSource": "none", "apiProvider": "firstParty"});
    for (case, says, account, uses) in [
        ("nobody", "none", &nobody, SignIn::Nobody),
        ("a plan", "claude.ai", &plan, SignIn::Plan),
        (
            "a plan, from an empty home",
            "none",
            &nobody,
            SignIn::Nobody,
        ),
        ("a saved key", "api_key", &key, SignIn::Key),
        (
            "a plan, and a key in the settings",
            "api_key",
            &plan,
            SignIn::Plan,
        ),
        (
            "a plan, and a helper in the settings",
            "api_key_helper",
            &plan,
            SignIn::Plan,
        ),
        (
            "only a key in the settings",
            "api_key",
            &nobody,
            SignIn::Nobody,
        ),
        (
            "only a helper in the settings",
            "api_key_helper",
            &nobody,
            SignIn::Nobody,
        ),
    ] {
        let told = sign_in(&json!({"authMethod": says}).to_string());
        let (effects, other) = started_with(told, account);
        if told == uses && uses != SignIn::Nobody {
            assert_eq!(
                sent(&effects)[0]["request"]["subtype"],
                "mcp_status",
                "{case}"
            );
            assert_eq!(other, None, "{case}");
        } else {
            let stops = [Effect::Failed(Failure::Start { given: false })];
            assert_eq!(effects, stops, "{case}");
            assert_eq!(other, Some(uses), "{case}");
        }
    }
}

/// AC-18b of spec 507-check-it (R-3a): no answer about the account, or one HyperMe does not know,
/// stops it whatever the card said.
#[test]
fn an_account_it_does_not_name_pays_for_nothing() {
    for account in [
        Value::Null,
        json!({}),
        json!("plan"),
        json!({"apiProvider": "firstParty"}),
        json!({"subscriptionType": "max"}),
        json!({"subscriptionType": "", "apiProvider": "firstParty"}),
        json!({"subscriptionType": "max", "apiProvider": "bedrock"}),
        json!({"apiKeySource": "/login managed key", "apiProvider": "vertex"}),
        json!({"apiKeySource": 1, "tokenSource": "none", "apiProvider": "firstParty"}),
        json!({"subscriptionType": "max", "apiKeySource": "apiKeyHelper",
            "apiProvider": "firstParty"}),
        json!({"tokenSource": "another", "apiProvider": "firstParty"}),
        json!({"subscriptionType": "max", "tokenSource": "another", "apiProvider": "firstParty"}),
        json!({"apiKeySource": "/login managed key", "tokenSource": "another",
            "apiProvider": "firstParty"}),
        json!({"apiKeySource": "/login managed key", "tokenSource": 1,
            "apiProvider": "firstParty"}),
    ] {
        for told in [SignIn::Plan, SignIn::Key, SignIn::Nobody, SignIn::Unknown] {
            let (effects, other) = started_with(told, &account);
            let stops = [Effect::Failed(Failure::Start { given: false })];
            assert_eq!(effects, stops, "{told:?} {account}");
            assert_eq!(other, Some(SignIn::Unknown), "{told:?} {account}");
        }
    }
}

/// AC-18b of spec 507-check-it: a start that is wrong for another reason says nothing of accounts.
#[test]
fn another_wrong_start_names_no_account() {
    let mut line = lines(RUN)[0].clone();
    line["response"]["response"]["hooks_applied"] = json!(false);
    let mut agent = Claude::new(spec(), SignIn::Plan).unwrap();
    let other = agent.other_account();
    let effects = feed(&mut agent, &line);
    assert_eq!(effects, [Effect::Failed(Failure::Start { given: false })]);
    assert_eq!(other.get(), None);
}

/// AC-44 (R-19): a search shows with the sites it names, which leave with it.
#[test]
fn a_search_shows_its_sites() {
    let input = json!({
        "query": "formats", "allowed_domains": ["a.example.com", "b.example.com"],
        "blocked_domains": ["c.example.com"],
    });
    let shown = "formats · only on a.example.com, b.example.com · not on c.example.com";
    assert_eq!(
        step_of("WebSearch", &input),
        Step::Search(Private(shown.to_owned()))
    );
    let plain = json!({"query": "formats", "allowed_domains": []});
    let shown = Step::Search(Private("formats".to_owned()));
    assert_eq!(step_of("WebSearch", &plain), shown);
}

/// AC-83, R-69: the task waits for the servers, which HyperMe asks about again while one starts.
/// The files may go before the task is given.
#[test]
fn the_task_waits_for_the_servers() {
    let mut agent = Claude::new(spec(), SignIn::Key).unwrap();
    let asked = feed(&mut agent, &lines(RUN)[0]);
    let question = json!({"type": "control_request", "request_id": "servers",
        "request": {"subtype": "mcp_status"}});
    assert_eq!(sent(&asked), std::slice::from_ref(&question));
    assert_eq!(asked[1..], [Effect::Wake(BETWEEN)]);
    // No second question while the first has no answer.
    assert_eq!(agent.woken(), [Effect::Wake(BETWEEN)]);
    let starting = told(&[
        server("fake", "connected"),
        server("project-7-wiki", "pending"),
    ]);
    assert_eq!(feed(&mut agent, &starting), []);
    let again = agent.woken();
    assert_eq!(sent(&again), [question]);
    let given = feed(&mut agent, &all_told());
    assert!(
        matches!(&given[..], [Effect::Ready, Effect::Send(task)] if task.0.contains("invoice")),
        "{given:?}"
    );
    assert_eq!(agent.woken(), [], "its time was asked for once more");
    assert_eq!(
        feed(&mut agent, &all_told()),
        [],
        "a late answer changes nothing"
    );
}

/// AC-81, R-69: after half a minute the task is given without the servers that are not ready: each
/// is named, and its tools are refused.
#[test]
fn a_server_that_is_not_ready_is_named() {
    let not = |name: &str| Effect::Step(Step::NotReady(name.to_owned()));
    let (wiki, notes) = (not("project-7-wiki"), not("project-7-notes"));
    // The last answer before the time is over, and what is said of it.
    let one = [
        server("fake", "connected"),
        server("project-7-notes", "connected"),
    ];
    let mut slow = one.to_vec();
    slow.push(server("project-7-wiki", "pending"));
    for (answer, missing) in [
        (Some(told(&slow)), vec![wiki.clone()]),
        (None, vec![notes.clone(), wiki.clone()]),
    ] {
        let mut agent = opened();
        let mut given = Vec::new();
        for _ in 0..MOST_WAKES {
            if let Some(answer) = &answer {
                assert_eq!(feed(&mut agent, answer), []);
            }
            given = agent.woken();
        }
        assert_eq!(given[0], Effect::Ready);
        assert_eq!(given[1..given.len() - 1], missing);
        assert!(agent.stage == Stage::Given);
        feed(&mut agent, &lines(RUN)[1]);
        let call = hook("r", "c", "mcp__project-7-wiki__look", &json!({}));
        assert_eq!(answered(&feed(&mut agent, &call)), "deny");
    }
    // One that failed, or that the answer leaves out, is not waited for.
    let mut failed = one.to_vec();
    failed.push(server("project-7-wiki", "failed"));
    for answer in [told(&failed), told(&one)] {
        assert_eq!(feed(&mut opened(), &answer)[1], wiki);
    }
}

/// AC-83, R-69: a server that HyperMe did not give ends the run before the mail is given.
#[test]
fn an_unexpected_server_ends_the_run_with_nothing_given() {
    let mut elsewhere = server("fake", "connected");
    elsewhere["source"] = json!("project");
    let mut nowhere = server("fake", "connected");
    nowhere.as_object_mut().unwrap().remove("source");
    for wrong in [
        elsewhere,
        nowhere,
        server("project-8-wiki", "connected"),
        server("project-7-other", "pending"),
    ] {
        let answer = told(&[server("fake", "connected"), wrong]);
        assert_eq!(
            feed(&mut opened(), &answer),
            [Effect::Failed(Failure::Start { given: false })],
            "{answer}"
        );
    }
}

/// AC-81, R-69: only what the answer says, tool by tool, before the task is given.
#[test]
fn only_a_declared_tool_is_asked() {
    let mut twice = server("fake", "connected");
    twice["tools"] = json!([
        {"name": "look up", "annotations": {"readOnly": true}},
        {"name": "look.up", "annotations": {"readOnly": false}},
    ]);
    let mut failed = all_told();
    failed["response"]["subtype"] = json!("error");
    let mut odd = all_told();
    odd["response"]["response"]["mcpServers"] = json!("none");
    for (answer, tool, expected) in [
        (all_told(), "look", "ask"),
        (all_told(), "status", "deny"),
        (all_told(), "page", "deny"),
        (all_told(), "note", "deny"),
        (all_told(), "send_mail", "deny"),
        (all_told(), "newer_page", "deny"),
        // Two tools under one name, and one of them does not say it.
        (told(&[twice]), "look_up", "deny"),
        (failed, "look", "deny"),
        (odd, "look", "deny"),
    ] {
        let mut agent = opened();
        feed(&mut agent, &answer);
        feed(&mut agent, &lines(RUN)[1]);
        let call = hook("r", "c", &format!("mcp__fake__{tool}"), &json!({}));
        assert_eq!(answered(&feed(&mut agent, &call)), expected, "{tool}");
        // It says more at its next turn, too late.
        feed(&mut agent, &all_told());
        let call = hook("r2", "c2", "mcp__fake__newer_page", &json!({}));
        assert_eq!(answered(&feed(&mut agent, &call)), "deny");
    }
}

/// AC-86, R-71: the card of a call learns where its words go, for a project's server elsewhere.
#[test]
fn an_ask_says_where_its_words_go() {
    let mut agent = running();
    for (at, (server, host)) in [
        ("project-7-wiki", Some("wiki.example")),
        ("project-7-notes", None),
        ("fake", None),
    ]
    .into_iter()
    .enumerate()
    {
        let (request, call) = (format!("p{at}"), format!("c{at}"));
        let name = format!("mcp__{server}__look");
        feed(
            &mut agent,
            &hook(&format!("r{at}"), &call, &name, &json!({})),
        );
        let effects = feed(&mut agent, &permission(&request, &call, &name, &json!({})));
        let Asked::Tool { leaves_to, .. } = &ask_of(&effects).what else {
            panic!("no tool");
        };
        assert_eq!(leaves_to.as_ref().map(|host| host.0.as_str()), host);
    }
}
