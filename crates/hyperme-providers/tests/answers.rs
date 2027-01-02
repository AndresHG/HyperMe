//! Spec 560, slice 1b: the chat and email tasks on the provider layer (AC-10 to AC-12, AC-15,
//! AC-17 to AC-20), built by `any::task_model` from a config, against a local server. No test
//! calls a paid API or needs a key.

mod chat_server;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chat_server::*;
use hyperme_core::chat::{
    AnswerEvent, AnswerModel, AnswerOutcome, Answers, Message, Question, ToolRunner,
};
use hyperme_core::commands::day::DayRows;
use hyperme_core::commands::stages::Context;
use hyperme_core::config::{self, Config, DEFAULT_CONFIG, ResolvedTask, Role, Task};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_providers::any::{cleanup_with_fallback, own_task_model, task_model};
use serde_json::{Value, json};

const KEY: &str = "not-a-real-key-for-tests";
/// The thinking in every recorded stream: it must never reach the thread, trace or log.
const THINKING: &str = "secret plan zq-7";

fn config(extra: &str) -> Config {
    Config::parse(
        &format!("{DEFAULT_CONFIG}\n{extra}"),
        Path::new("config.toml"),
    )
    .unwrap()
}

fn keys() -> MemorySecretStore {
    let store = MemorySecretStore::default();
    for p in ["groq", "openai", "anthropic", "openrouter", "mine", "spare"] {
        store.set(p, KEY).unwrap();
    }
    store
}

/// `[models.<task>]` on `provider` and `model` at `base`, with `reasoning` when set.
fn on(task: &str, provider: &str, model: &str, base: &str, reasoning: Option<&str>) -> String {
    let mut text = format!(
        "[models.{task}]\nprovider = \"{provider}\"\nmodel = \"{model}\"\nendpoint = \"{base}\"\n"
    );
    if let Some(level) = reasoning {
        text.push_str(&format!("reasoning = \"{level}\"\n"));
    }
    text
}

fn body(request: &str) -> Value {
    let (_, body) = request.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(body).unwrap()
}

fn head(request: &str) -> String {
    request.split_once("\r\n\r\n").unwrap().0.to_lowercase()
}

/// The requests other than the warm-up's `GET /models`.
fn posts(seen: &Mutex<Vec<String>>) -> Vec<String> {
    seen.lock()
        .unwrap()
        .iter()
        .filter(|r| !r.starts_with("GET /v1/models"))
        .cloned()
        .collect()
}

fn sse(events: &[Value]) -> Answer {
    let text: String = events.iter().map(|e| format!("data: {e}\n\n")).collect();
    answer("200 OK", "text/event-stream", &text)
}

fn messages_text(text: &str) -> Answer {
    sse(&[
        json!({"type": "message_start", "message": {"usage": {"input_tokens": 10, "output_tokens": 1}}}),
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": text}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 5}}),
        json!({"type": "message_stop"}),
    ])
}

fn responses_text(text: &str) -> Answer {
    sse(&[
        json!({"type": "response.output_text.delta", "delta": text}),
        json!({"type": "response.completed", "response": {"status": "completed", "usage": {"input_tokens": 10, "output_tokens": 5}}}),
    ])
}

/// Asks `model` one question, with no tool; the text answered.
async fn ask(model: &(impl AnswerModel + Sync)) -> Result<String, hyperme_core::traits::Error> {
    hyperme_core::mail::ask(
        model,
        &[
            Message::System("Rules.".to_owned()),
            Message::User("<question>Capital of Peru?</question>".to_owned()),
        ],
    )
    .await
}

/// The one request a task sent, after asking it once.
async fn sent(extra: impl Fn(&str) -> String, task: Task, reply: Answer) -> (String, Value) {
    let (base, seen) = serve(models(), reply).await;
    let config = config(&extra(&base));
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let model = task_model(&config, &config.task(task), &keys(), &cleanup).unwrap();
    ask(&model).await.unwrap();
    let posted = posts(&seen);
    assert_eq!(posted.len(), 1);
    (posted[0].clone(), body(&posted[0]))
}

/// AC-10 (R-11, R-16): on Anthropic, a level sends adaptive thinking with its effort; `off`
/// sends `disabled`, or `between_tools` for Sonnet 5.5, whose catalogue entry says so; every
/// request sends `anthropic-version: 2026-10-21` and no sampling field.
#[tokio::test]
async fn ac10_messages_sends_thinking_and_the_new_version() {
    for (model, level, thinking, effort) in [
        ("claude-haiku-5-5", "low", "adaptive", Some("low")),
        ("claude-haiku-5-5", "off", "disabled", None),
        ("claude-sonnet-5-5", "off", "between_tools", None),
        ("claude-sonnet-5-6", "low", "adaptive", Some("low")),
    ] {
        let (request, body) = sent(
            |base| on("chat", "anthropic", model, base, Some(level)),
            Task::Chat,
            messages_text("Lima."),
        )
        .await;
        assert!(request.starts_with("POST /v1/messages"), "{request}");
        let head = head(&request);
        assert!(head.contains("anthropic-version: 2026-10-21"), "{head}");
        assert!(head.contains("x-api-key:"), "{head}");
        assert!(!head.contains("authorization:"), "{head}");
        assert_eq!(body["thinking"]["type"], thinking, "{model} {level}");
        assert_eq!(body["output_config"]["effort"].as_str(), effort);
        for field in ["temperature", "top_p", "top_k"] {
            assert!(body.get(field).is_none(), "{field}: {body}");
        }
    }
}

/// AC-11 (R-11a, R-61): on OpenAI, a level sends `reasoning.effort`; `off` sends `none` for a
/// model whose `reasoning_off` is `none`, else no `reasoning`; every request sends
/// `store: false`.
#[tokio::test]
async fn ac11_responses_sends_the_effort_and_store_false() {
    for (model, level, effort) in [
        ("gpt-6-luna", "low", Some("low")),
        ("gpt-6-luna", "off", Some("none")),
        // Not in the catalogue, so no `reasoning_off`.
        ("gpt-7-typed", "off", None),
    ] {
        let (request, body) = sent(
            |base| on("chat", "openai", model, base, Some(level)),
            Task::Chat,
            responses_text("Lima."),
        )
        .await;
        assert!(request.starts_with("POST /v1/responses"), "{request}");
        assert_eq!(
            body["reasoning"]["effort"].as_str(),
            effort,
            "{model} {level}"
        );
        assert_eq!(body["store"], false);
        assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
    }
}

/// AC-12 (R-11b, R-11c): over chat completions, a listed level sends `reasoning_effort`; `off`
/// sends the model's `reasoning_off`, or nothing without one; a task with no level sends none.
#[tokio::test]
async fn ac12_chat_completions_sends_reasoning_effort_as_listed() {
    for (provider, model, level, effort) in [
        ("groq", "openai/gpt-oss-20b", Some("low"), Some("low")),
        ("openrouter", "openai/gpt-6-luna", Some("off"), Some("none")),
        ("openrouter", "some/typed-model", Some("off"), None),
        ("groq", "openai/gpt-oss-20b", None, None),
    ] {
        let (request, body) = sent(
            |base| on("email", provider, model, base, level),
            Task::Email,
            streamed(&["Lima."]),
        )
        .await;
        assert!(
            request.starts_with("POST /v1/chat/completions"),
            "{request}"
        );
        assert_eq!(
            body["reasoning_effort"].as_str(),
            effort,
            "{model} {level:?}"
        );
    }
}

/// A stub `day_context`.
struct Day;

impl ToolRunner for Day {
    async fn run(&self, _: &str, _: &Value) -> Result<String, String> {
        Ok("{\"days\":[]}".to_owned())
    }
}

/// Collects every span field and log line, as the trace and the log would see them.
#[derive(Clone, Default)]
struct Capture(Arc<Mutex<String>>);

struct Fields(Arc<Mutex<String>>);

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        let line = format!("{}={value:?} ", field.name());
        self.0.lock().unwrap().push_str(&line);
    }
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Capture {
    fn on_new_span(
        &self,
        attrs: &tracing::span::Attributes<'_>,
        _: &tracing::span::Id,
        _: tracing_subscriber::layer::Context<'_, S>,
    ) {
        attrs.record(&mut Fields(self.0.clone()));
    }

    fn on_record(
        &self,
        _: &tracing::span::Id,
        values: &tracing::span::Record<'_>,
        _: tracing_subscriber::layer::Context<'_, S>,
    ) {
        values.record(&mut Fields(self.0.clone()));
    }

    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        event.record(&mut Fields(self.0.clone()));
    }
}

/// One Chat question with a day word, so `day_context` is offered, run by the app's loop inside
/// a question span; the outcome, every request, and what the trace and log saw.
async fn tool_round(task: String, rounds: Vec<Answer>) -> (AnswerOutcome, Vec<Value>, String) {
    use tracing_subscriber::layer::SubscriberExt;
    let (base, seen) = serve_in_turn(models(), rounds).await;
    let config = config(&task.replace("BASE", &base));
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let model = task_model(&config, &config.task(Task::Chat), &keys(), &cleanup).unwrap();
    let rows = DayRows::new(&config.commands.day);
    let context = Context {
        now: time::macros::datetime!(2026-12-06 09:00),
        rules: hyperme_core::tasks::DayRules::default(),
        time_zone: "Europe/Madrid".to_owned(),
        app: None,
        dictionary: String::new(),
        selection: None,
    };
    let answers = Answers {
        model: &model,
        day_rows: &rows,
        search: Vec::new(),
        deadline: Duration::from_secs(5),
        idle: Duration::from_secs(5),
    };
    let capture = Capture::default();
    let _guard =
        tracing::subscriber::set_default(tracing_subscriber::registry().with(capture.clone()));
    let span = tracing::info_span!("question", task = "chat", task_model = model.model());
    let _in = span.enter();
    let question = Question {
        text: "What is on today?",
        earlier: &[],
        day_used: false,
        context: &context,
    };
    let outcome = answers.answer(&question, &Day, |_| {}).await;
    tracing::info!(outcome = ?outcome, "answered");
    let bodies = posts(&seen).iter().map(|r| body(r)).collect();
    let logged = capture.0.lock().unwrap().clone();
    (outcome, bodies, logged)
}

/// AC-15 (R-14, R-14a), Messages: the thinking block, with its signature, goes back in the second
/// request in one assistant turn before the tool call, and the result in the next user turn;
/// none of it reaches the answer kept in the thread, the trace or the log.
#[tokio::test]
async fn ac15_messages_passes_the_thinking_back_and_keeps_none() {
    let first = sse(&[
        json!({"type": "message_start", "message": {"usage": {"input_tokens": 40}}}),
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": THINKING}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "sig-1"}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "content_block_start", "index": 1, "content_block": {"type": "tool_use", "id": "toolu_1", "name": "day_context", "input": {}}}),
        json!({"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "partial_json": "{\"range\":\"today\"}"}}),
        json!({"type": "content_block_stop", "index": 1}),
        json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 30}}),
        json!({"type": "message_stop"}),
    ]);
    let (outcome, bodies, logged) = tool_round(
        on("chat", "anthropic", "claude-haiku-5-5", "BASE", Some("low")),
        vec![first, messages_text("Nothing today.")],
    )
    .await;
    let AnswerOutcome::Answered {
        text, day_called, ..
    } = &outcome
    else {
        panic!("{outcome:?}");
    };
    assert_eq!(text, "Nothing today.");
    assert!(day_called);
    assert_eq!(bodies.len(), 2);
    // Spec 922, AC-41: Chat's own rounds ask for caching, so a change to `pass_back_reasoning`
    // cannot switch it off unseen.
    for body in &bodies {
        let mark = json!({"type": "ephemeral"});
        assert_eq!(body["cache_control"], mark, "{body}");
        assert_eq!(body["system"][0]["cache_control"], mark, "{body}");
    }
    let turns = bodies[1]["messages"].as_array().unwrap();
    assert_eq!(turns.len(), 3, "{turns:?}");
    assert_eq!(turns[1]["role"], "assistant");
    assert_eq!(
        turns[1]["content"],
        json!([
            {"type": "thinking", "thinking": THINKING, "signature": "sig-1"},
            {"type": "tool_use", "id": "toolu_1", "name": "day_context", "input": {"range": "today"}},
        ])
    );
    assert_eq!(turns[2]["role"], "user");
    assert_eq!(turns[2]["content"][0]["type"], "tool_result");
    assert_eq!(turns[2]["content"][0]["tool_use_id"], "toolu_1");
    assert!(!format!("{outcome:?}").contains(THINKING));
    assert!(
        logged.contains("Nothing today."),
        "the capture works: {logged}"
    );
    assert!(!logged.contains(THINKING), "{logged}");
}

/// AC-15 (R-14), Responses: the encrypted reasoning item goes back in the second request before
/// the function call and its output, asked for with `include`; none of it reaches the answer,
/// the trace or the log.
#[tokio::test]
async fn ac15_responses_passes_the_reasoning_back_and_keeps_none() {
    let reasoning =
        json!({"type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": THINKING});
    let first = sse(&[
        json!({"type": "response.output_item.done", "output_index": 0, "item": reasoning}),
        json!({"type": "response.output_item.done", "output_index": 1, "item": {"type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "day_context", "arguments": "{\"range\":\"today\"}", "status": "completed"}}),
        json!({"type": "response.completed", "response": {"status": "completed", "usage": {"input_tokens": 40, "output_tokens": 30}}}),
    ]);
    let (outcome, bodies, logged) = tool_round(
        on("chat", "openai", "gpt-6-luna", "BASE", Some("low")),
        vec![first, responses_text("Nothing today.")],
    )
    .await;
    assert!(
        matches!(&outcome, AnswerOutcome::Answered { text, .. } if text == "Nothing today."),
        "{outcome:?}"
    );
    assert_eq!(bodies.len(), 2);
    let input = bodies[1]["input"].as_array().unwrap();
    assert_eq!(input[1], reasoning);
    assert_eq!(input[2]["type"], "function_call");
    assert_eq!(input[2]["call_id"], "call_1");
    // Replayed as returned, its own id kept (the conversation-state guide: "preserve every item
    // in the response's `output` array").
    assert_eq!(input[2]["id"], "fc_1");
    assert_eq!(input.len(), 4, "{input:?}");
    assert_eq!(input[3]["type"], "function_call_output");
    assert_eq!(input[3]["call_id"], "call_1");
    assert_eq!(bodies[1]["include"], json!(["reasoning.encrypted_content"]));
    assert_eq!(bodies[1]["store"], false);
    assert!(!format!("{outcome:?}").contains(THINKING));
    assert!(!logged.contains(THINKING), "{logged}");
}

/// The three protocols, each on its provider in the catalogue, for a Chat task at `BASE`.
const PROTOCOLS: [(&str, &str); 3] = [
    ("anthropic", "claude-haiku-5-5"),
    ("openai", "gpt-6-luna"),
    ("groq", "openai/gpt-oss-20b"),
];

/// A round that may say `text`, then calls `day_context`, on `provider`'s protocol.
fn call_round(provider: &str, text: Option<&str>, call: &str) -> Answer {
    let args = "{\"range\":\"today\"}";
    match provider {
        "anthropic" => {
            let mut events =
                vec![json!({"type": "message_start", "message": {"usage": {"input_tokens": 40}}})];
            if let Some(text) = text {
                events.push(json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}));
                events.push(json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": text}}));
                events.push(json!({"type": "content_block_stop", "index": 0}));
            }
            events.extend([
                json!({"type": "content_block_start", "index": 1, "content_block": {"type": "tool_use", "id": call, "name": "day_context", "input": {}}}),
                json!({"type": "content_block_delta", "index": 1, "delta": {"type": "input_json_delta", "partial_json": args}}),
                json!({"type": "content_block_stop", "index": 1}),
                json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 30}}),
                json!({"type": "message_stop"}),
            ]);
            sse(&events)
        }
        "openai" => {
            let mut events = Vec::new();
            if let Some(text) = text {
                events.push(json!({"type": "response.output_text.delta", "delta": text}));
            }
            events.extend([
                json!({"type": "response.output_item.done", "item": {"type": "function_call", "id": format!("fc_{call}"), "call_id": call, "name": "day_context", "arguments": args}}),
                json!({"type": "response.completed", "response": {"status": "completed", "usage": {"input_tokens": 40, "output_tokens": 30}}}),
            ]);
            sse(&events)
        }
        _ => {
            let mut body = String::new();
            if let Some(text) = text {
                let chunk = json!({"choices": [{"index": 0, "delta": {"content": text}}]});
                body.push_str(&format!("data: {chunk}\n\n"));
            }
            let chunk = json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "id": call, "type": "function", "function": {"name": "day_context", "arguments": args}}]}, "finish_reason": "tool_calls"}]});
            body.push_str(&format!("data: {chunk}\n\ndata: [DONE]\n\n"));
            answer("200 OK", "text/event-stream", &body)
        }
    }
}

fn text_round(provider: &str, text: &str) -> Answer {
    match provider {
        "anthropic" => messages_text(text),
        "openai" => responses_text(text),
        _ => streamed(&[text]),
    }
}

/// AC-15 (R-14a): Chat's last round still defines the tools, since earlier rounds' calls are in
/// the request, and tells the model not to call one: `tool_choice` none on each protocol.
#[tokio::test]
async fn ac15_the_last_round_defines_the_tools_and_allows_none() {
    for (provider, model) in PROTOCOLS {
        let (outcome, bodies, _) = tool_round(
            on("chat", provider, model, "BASE", Some("low")),
            vec![
                call_round(provider, None, "call_1"),
                call_round(provider, None, "call_2"),
                text_round(provider, "Nothing today."),
            ],
        )
        .await;
        assert!(
            matches!(&outcome, AnswerOutcome::Answered { text, .. } if text == "Nothing today."),
            "{provider}: {outcome:?}"
        );
        assert_eq!(bodies.len(), 3, "{provider}");
        assert!(
            bodies[0].get("tool_choice").is_none(),
            "{provider}: {}",
            bodies[0]
        );
        assert!(bodies[2]["tools"].is_array(), "{provider}: {}", bodies[2]);
        let none = if provider == "anthropic" {
            json!({"type": "none"})
        } else {
            json!("none")
        };
        assert_eq!(bodies[2]["tool_choice"], none, "{provider}");
    }
}

/// AC-15 (R-14, R-14a): what the model wrote in a tool round, before its calls, goes back with
/// them: in Anthropic's assistant turn, as Responses' assistant message before the call, and as
/// the content of the chat completions message that holds the calls.
#[tokio::test]
async fn ac15_a_rounds_text_goes_back_with_its_calls() {
    for (provider, model) in PROTOCOLS {
        let (_, bodies, _) = tool_round(
            on("chat", provider, model, "BASE", Some("low")),
            vec![
                call_round(provider, Some("Let me check."), "call_1"),
                text_round(provider, "Nothing today."),
            ],
        )
        .await;
        let second = &bodies[1];
        match provider {
            "anthropic" => {
                let turn = &second["messages"][1];
                assert_eq!(turn["role"], "assistant");
                assert_eq!(
                    turn["content"][0],
                    json!({"type": "text", "text": "Let me check."})
                );
                assert_eq!(turn["content"][1]["type"], "tool_use");
            }
            "openai" => {
                let input = second["input"].as_array().unwrap();
                assert_eq!(
                    input[1],
                    json!({"role": "assistant", "content": "Let me check."})
                );
                assert_eq!(input[2]["type"], "function_call");
            }
            _ => {
                let message = &second["messages"][2];
                assert_eq!(message["role"], "assistant");
                assert_eq!(message["content"], "Let me check.");
                assert_eq!(message["tool_calls"][0]["id"], "call_1");
                assert_eq!(second["messages"][3]["role"], "tool");
            }
        }
    }
}

/// AC-15: a round whose text is only blank lines sends no text back with its calls, since the
/// Messages API refuses a text block of whitespace alone.
#[tokio::test]
async fn ac15_blank_round_text_is_not_sent_back() {
    let (_, bodies, _) = tool_round(
        on("chat", "anthropic", "claude-haiku-5-5", "BASE", Some("low")),
        vec![
            call_round("anthropic", Some("\n\n"), "call_1"),
            text_round("anthropic", "Nothing today."),
        ],
    )
    .await;
    let turn = &bodies[1]["messages"][1];
    assert_eq!(turn["role"], "assistant");
    assert!(
        turn["content"]
            .as_array()
            .unwrap()
            .iter()
            .all(|block| block["type"] != "text"),
        "{turn}"
    );
}

/// A config whose cleanup has a fallback, `spare`, at `spare`, plus `extra`.
fn with_fallback(spare: &str, extra: &str) -> Config {
    let text = format!(
        "{DEFAULT_CONFIG}\n[providers.spare]\nname = \"Spare\"\nprotocol = \"openai-chat\"\n\
         endpoint = \"{spare}\"\nroles = [\"cleanup\"]\n{extra}"
    );
    let text = config::set_fallback(&text, Role::Cleanup, Some(("spare", "tiny"))).unwrap();
    Config::parse(&text, Path::new("config.toml")).unwrap()
}

/// AC-17 (R-5, R-23, R-27; spec 381 R-28): Chat and email on Anthropic go to `/messages`, on
/// OpenAI to `/responses`, never to `/chat/completions`; an email model that fails gets no
/// fallback request; a provider without a key fails with "No <provider> key yet".
#[tokio::test]
async fn ac17_tasks_use_the_native_api_and_mail_never_falls_back() {
    for (provider, model, reply, path) in [
        (
            "anthropic",
            "claude-haiku-5-5",
            messages_text("Hi."),
            "POST /v1/messages",
        ),
        (
            "openai",
            "gpt-6-luna",
            responses_text("Hi."),
            "POST /v1/responses",
        ),
    ] {
        for task in [Task::Chat, Task::Email] {
            let (request, _) = sent(
                |base| on(task.key(), provider, model, base, None),
                task,
                reply.clone(),
            )
            .await;
            assert!(request.starts_with(path), "{provider} {task:?}: {request}");
        }
    }

    let (main, main_seen) = serve(
        models(),
        answer("500 Internal Server Error", "text/plain", "down"),
    )
    .await;
    let (spare, spare_seen) = serve(models(), streamed(&["never"])).await;
    let config = with_fallback(
        &spare,
        &on("email", "anthropic", "claude-haiku-5-5", &main, Some("low")),
    );
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    assert!(cleanup.fallback().is_some(), "a fallback is set");
    let model = task_model(&config, &config.task(Task::Email), &keys(), &cleanup).unwrap();
    let error = ask(&model).await.unwrap_err();
    assert!(
        error.message.contains("no other provider was tried"),
        "{}",
        error.message
    );
    let sent = posts(&main_seen);
    assert_eq!(sent.len(), 1);
    assert!(sent[0].starts_with("POST /v1/messages"), "{}", sent[0]);
    assert!(posts(&spare_seen).is_empty());

    let only_groq = MemorySecretStore::default();
    only_groq.set("groq", KEY).unwrap();
    let cleanup = cleanup_with_fallback(&config, &only_groq).unwrap();
    let error = task_model(&config, &config.task(Task::Email), &only_groq, &cleanup).unwrap_err();
    assert_eq!(error.message, "No anthropic key yet");
}

/// Spec 1293, AC-21 (R-28): the model for a meeting's notes is the one that was named. With no key
/// for it nobody else is taken, though cleanup's own key is there.
#[test]
fn the_notes_model_is_the_one_named_or_none() {
    use hyperme_core::llm::LanguageModel;
    let notes = on(
        "meeting_notes",
        "anthropic",
        "claude-haiku-5-5",
        "http://127.0.0.1:9",
        None,
    );
    let config = config(&notes);
    let task = config.task(Task::MeetingNotes);
    let model = own_task_model(&config, &task, &keys()).unwrap();
    assert_eq!(
        (model.provider(), model.model()),
        ("anthropic", "claude-haiku-5-5")
    );
    let only_groq = MemorySecretStore::default();
    only_groq.set("groq", KEY).unwrap();
    let error = own_task_model(&config, &task, &only_groq).unwrap_err();
    assert_eq!(error.message, "No anthropic key yet");
}

/// Answers Gmail's thread read with one message from Alex.
struct Thread;

impl hyperme_core::sync::ToolCaller for Thread {
    async fn call(
        &self,
        _: &str,
        _: &str,
        _: Value,
    ) -> Result<Value, hyperme_core::sync::SyncError> {
        Ok(json!({"messages": [
            {"id": "m-1", "sender": "Alex Rivera <alex@example.test>",
             "toRecipients": ["me@example.test"], "subject": "Invoice 1042",
             "plaintextBody": "Could you confirm the payment date?", "labelIds": ["INBOX"]},
        ]}))
    }
}

/// AC-10, AC-13, AC-17 (R-23; spec 381 R-15): a reply draft whose `[models.email]` is Claude
/// Haiku 5.5 at `low` runs the real `draft::prepare` through `task_model`, as the app's Draft
/// button does: one Messages request with adaptive thinking at effort `low` and no tools, and
/// the draft is the streamed text alone, the thinking block left out.
#[tokio::test]
async fn ac17_a_mail_draft_on_haiku_low_goes_through_messages() {
    use hyperme_core::mail::draft::{self, AboutUser, Inputs};
    let (base, seen) = serve(
        models(),
        sse(&[
            json!({"type": "message_start", "message": {"usage": {"input_tokens": 120, "output_tokens": 1}}}),
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": THINKING}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "sig-1"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "content_block_start", "index": 1, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "Hi Alex,\n\n"}}),
            json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "We will pay on [date]."}}),
            json!({"type": "content_block_stop", "index": 1}),
            json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 40}}),
            json!({"type": "message_stop"}),
        ]),
    )
    .await;
    let config = config(&on(
        "email",
        "anthropic",
        "claude-haiku-5-5",
        &base,
        Some("low"),
    ));
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let model = task_model(&config, &config.task(Task::Email), &keys(), &cleanup).unwrap();
    let registry = hyperme_core::connector_settings::registry(None, &Default::default()).unwrap();
    let pull = registry
        .get("google")
        .unwrap()
        .pulls
        .iter()
        .find(|p| p.into == "mail" && p.thread.is_some())
        .unwrap();
    let inputs = Inputs {
        thread: "t9",
        fallback_subject: "Invoice 1042",
        cached: &[],
        today: time::macros::date!(2026 - 12 - 07),
        about: AboutUser {
            email_style: draft::EMAIL_STYLE,
        },
        words: None,
        earlier: &[],
        last_draft: None,
    };

    let ready = draft::prepare(&Thread, &model, pull, inputs).await.unwrap();

    assert_eq!(
        ready.answer,
        draft::Answer::Reply("Hi Alex,\n\nWe will pay on [date].".to_owned())
    );
    let posted = posts(&seen);
    assert_eq!(posted.len(), 1);
    assert!(posted[0].starts_with("POST /v1/messages"), "{}", posted[0]);
    let sent = body(&posted[0]);
    assert_eq!(sent["model"], "claude-haiku-5-5");
    assert_eq!(sent["thinking"]["type"], "adaptive");
    assert_eq!(sent["output_config"]["effort"], "low");
    assert!(sent.get("tools").is_none(), "{sent}");
    assert!(
        sent["system"]
            .to_string()
            .contains("Write only the body of the reply"),
        "{sent}"
    );
}

/// AC-18 (R-26): Switch model to a model that does not take the current level sends that
/// model's first listed level.
#[tokio::test]
async fn ac18_switch_model_takes_the_new_models_first_level() {
    let (base, seen) = serve(models(), streamed(&["Hi."])).await;
    let config = config(&format!(
        "[providers.mine]\nname = \"Mine\"\nprotocol = \"openai-chat\"\nendpoint = \"{base}\"\n\
         roles = [\"tasks\"]\n[[providers.mine.models]]\nid = \"small-1\"\nreasoning = [\"off\", \"low\"]\n\
         [[providers.mine.models]]\nid = \"big-1\"\nreasoning = [\"medium\", \"high\"]\n\
         [models.chat]\nprovider = \"mine\"\nmodel = \"small-1\"\nreasoning = \"low\"\n"
    ));
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let switched = config.task_with_model(Task::Chat, "big-1");
    let model = task_model(&config, &switched, &keys(), &cleanup).unwrap();
    ask(&model).await.unwrap();
    let sent = body(&posts(&seen)[0]);
    assert_eq!(sent["model"], "big-1");
    assert_eq!(sent["reasoning_effort"], "medium");
}

/// AC-19 (R-9): a level the catalogue model does not list fails before anything is sent,
/// naming the provider, the model and the level.
#[tokio::test]
async fn ac19_an_unlisted_level_fails_before_sending() {
    let (base, seen) = serve(models(), streamed(&["never"])).await;
    let config = config(&on(
        "chat",
        "groq",
        "openai/gpt-oss-20b",
        &base,
        Some("low"),
    ));
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let task = ResolvedTask {
        reasoning: Some("max".to_owned()),
        ..config.task(Task::Chat)
    };
    let error = task_model(&config, &task, &keys(), &cleanup).unwrap_err();
    for word in ["groq", "openai/gpt-oss-20b", "max"] {
        assert!(error.message.contains(word), "{word}: {}", error.message);
    }
    assert!(seen.lock().unwrap().is_empty());
}

/// Spec 560, slice 2: the layer marks a call whose arguments are not JSON for stage 3 (AC-22),
/// and Chat still runs such a call with no arguments, as it did before.
#[tokio::test]
async fn a_call_whose_arguments_are_not_json_reaches_chat_with_none() {
    let broken = json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0,
        "id": "c1", "type": "function",
        "function": {"name": "day_context", "arguments": "{\"range\":"}}]},
        "finish_reason": "tool_calls"}]});
    let (base, _) = serve(models(), sse(&[broken])).await;
    let model = hyperme_providers::llm::AnswersModel::new(
        hyperme_providers::llm::AnyModel::Chat(
            hyperme_providers::llm::OpenAiChat::new("groq", &base, "openai/gpt-oss-20b", KEY)
                .unwrap(),
        ),
        config::ReasoningWire::Omit,
    );
    let (events, mut received) = tokio::sync::mpsc::unbounded_channel();
    model
        .stream(
            &[Message::User("What is on today?".to_owned())],
            &[],
            events,
        )
        .await
        .unwrap();
    let call = received.recv().await.unwrap();
    assert_eq!(
        call,
        hyperme_core::chat::AnswerEvent::ToolCall {
            id: "c1".to_owned(),
            name: "day_context".to_owned(),
            arguments: json!({}),
        }
    );
}

/// What `AnswersModel` sends on for a chat-completions stream of `chunks`.
async fn answer_events(chunks: &[Value]) -> Vec<AnswerEvent> {
    let (base, _) = serve(models(), sse(chunks)).await;
    let model = hyperme_providers::llm::AnswersModel::new(
        hyperme_providers::llm::AnyModel::Chat(
            hyperme_providers::llm::OpenAiChat::new("groq", &base, "openai/gpt-oss-20b", KEY)
                .unwrap(),
        ),
        config::ReasoningWire::Omit,
    );
    let (events, mut received) = tokio::sync::mpsc::unbounded_channel();
    let messages = [Message::User("What is on today?".to_owned())];
    model.stream(&messages, &[], events).await.unwrap();
    let mut seen = Vec::new();
    while let Some(event) = received.recv().await {
        seen.push(event);
    }
    seen
}

/// Spec 922, AC-4 (R-11): a call whose arguments were cut off is followed by one `CutOff`, so the
/// agent does not run it; a whole call by none, or the agent would stop at its first read.
#[tokio::test]
async fn only_a_cut_off_call_says_so() {
    let whole = json!({"range": "today"});
    for (sent, arguments, cut_off) in [
        ("{\"range\":\"today\"}", whole, false),
        ("{\"range\":", json!({}), true),
    ] {
        let chunk = json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0,
            "id": "c1", "type": "function",
            "function": {"name": "day_context", "arguments": sent}}]},
            "finish_reason": "tool_calls"}]});
        let seen = answer_events(&[chunk]).await;
        let calls: Vec<_> = seen
            .into_iter()
            .filter(|e| matches!(e, AnswerEvent::ToolCall { .. } | AnswerEvent::CutOff))
            .collect();
        let mut expected = vec![AnswerEvent::ToolCall {
            id: "c1".to_owned(),
            name: "day_context".to_owned(),
            arguments,
        }];
        if cut_off {
            expected.push(AnswerEvent::CutOff);
        }
        assert_eq!(calls, expected, "{sent}");
    }
}

/// Spec 922, R-47: the tokens read from the cache and written to it reach the agent's cost, each
/// alone too, in an event after the usage, which stays as Chat reads it. With neither there is
/// no such event.
#[tokio::test]
async fn cached_tokens_reach_the_agent_when_there_are_any() {
    for (read, written) in [(60, 10), (60, 0), (0, 10), (0, 0)] {
        let text = json!({"choices": [{"index": 0, "delta": {"content": "Friday."},
            "finish_reason": "stop"}]});
        let usage = json!({"choices": [], "usage": {"prompt_tokens": 100, "completion_tokens": 5,
            "prompt_tokens_details": {"cached_tokens": read, "cache_write_tokens": written}}});
        let seen = answer_events(&[text, usage]).await;
        let counts: Vec<_> = seen
            .into_iter()
            .filter(|e| matches!(e, AnswerEvent::Usage { .. } | AnswerEvent::Cached { .. }))
            .collect();
        let mut expected = vec![AnswerEvent::Usage {
            tokens_in: 100,
            tokens_out: 5,
        }];
        if (read, written) != (0, 0) {
            expected.push(AnswerEvent::Cached { read, written });
        }
        assert_eq!(counts, expected, "{read} read, {written} written");
    }
}

/// AC-20 (R-7): a chat task on cleanup's provider and endpoint over chat completions shares
/// cleanup's host, so it finds the connection the key-down warm-up opened; a native protocol gets
/// its own.
#[test]
fn ac20_a_chat_task_on_cleanups_host_shares_it() {
    let config = Config::default();
    let keys = keys();
    let cleanup = cleanup_with_fallback(&config, &keys).unwrap();
    let chat = cleanup.main();
    let answers = task_model(&config, &config.task(Task::Chat), &keys, &cleanup).unwrap();
    assert!(answers.host().shares_connections_with(chat.host()));

    let config = self::config("[models.chat]\nprovider = \"openai\"\nmodel = \"gpt-6-luna\"\n");
    let cleanup = cleanup_with_fallback(&config, &keys).unwrap();
    let chat = cleanup.main();
    let answers = task_model(&config, &config.task(Task::Chat), &keys, &cleanup).unwrap();
    assert!(!answers.host().shares_connections_with(chat.host()));
}
