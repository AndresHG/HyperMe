//! Slice 4 of specs/27-voice-commands: stages 2 and 3 over the OpenAI-compatible client,
//! against a local chat server. Tests cite the slice's criteria on issue #279 (AC-4d to AC-4f,
//! AC-9). Since spec 560's slice 2 the models are the provider layer's chat completions client,
//! and every test here passes unchanged over it (AC-22). No test calls a paid API or needs a key.

use std::time::Duration;

use hyperme_core::commands::keywords::KeywordTable;
use hyperme_core::commands::stages::{
    CommandModel, Context, ModelAnswer, ReadBy, Stages, Understood,
};
use hyperme_core::commands::tools::{Refusal, ToolRegistry};
use hyperme_core::config::{Config, ReasoningWire};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::traits::ErrorKind;
use hyperme_providers::any;
use hyperme_providers::commands::StageModel;
use hyperme_providers::llm::{AnyModel, OpenAiChat};
use serde_json::{Value, json};

mod chat_server;
use chat_server::*;

const KEY: &str = "not-a-real-key-for-tests";

/// A chat completions model sending `reasoning_effort` `effort`, or no such field.
fn chat(provider: &str, endpoint: &str, model: &str, effort: Option<&str>) -> StageModel {
    let reasoning = effort.map_or(ReasoningWire::Omit, |e| ReasoningWire::Effort(e.to_owned()));
    StageModel::new(
        AnyModel::Chat(OpenAiChat::new(provider, endpoint, model, KEY).unwrap()),
        reasoning,
    )
}

fn model(endpoint: &str) -> StageModel {
    chat("groq", endpoint, "openai/gpt-oss-20b", Some("low"))
}

/// A chat answer with one tool call whose arguments are `arguments`, a JSON string.
fn tool_call(name: &str, arguments: &str) -> Answer {
    let body = json!({"choices": [{"index": 0, "message": {
        "role": "assistant",
        "tool_calls": [{"id": "c1", "type": "function",
            "function": {"name": name, "arguments": arguments}}],
    }}]});
    answer("200 OK", "application/json", &body.to_string())
}

fn text(content: &str) -> Answer {
    let body =
        json!({"choices": [{"index": 0, "message": {"role": "assistant", "content": content}}]});
    answer("200 OK", "application/json", &body.to_string())
}

/// The JSON body of a raw request the server saw.
fn body(request: &str) -> Value {
    let (_, body) = request.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(body).unwrap()
}

fn context() -> Context {
    Context {
        now: time::macros::datetime!(2026-11-26 09:00),
        rules: hyperme_core::tasks::DayRules::default(),
        time_zone: "Europe/Madrid".to_owned(),
        app: Some("Notes".to_owned()),
        dictionary: String::new(),
        selection: None,
    }
}

struct World {
    registry: ToolRegistry,
    table: KeywordTable,
}

fn world() -> World {
    World {
        registry: ToolRegistry::built_in(),
        table: KeywordTable::new(&Config::default().commands.keywords),
    }
}

fn stages<'a>(
    w: &'a World,
    classifier: &'a StageModel,
    fields: &'a StageModel,
) -> Stages<'a, StageModel, StageModel> {
    Stages {
        registry: &w.registry,
        table: &w.table,
        classifier,
        fields,
        fallback: None,
        joined: None,
        deadline: Duration::from_secs(4),
    }
}

/// AC-4e (R-9, R-30): the stage 3 request carries the model, the two messages, the narrowed
/// tools with their schemas, `tool_choice: required` and the reasoning effort, and nothing
/// else; the answer's call comes back parsed.
#[tokio::test]
async fn the_fields_request_carries_only_what_r30_allows() {
    let (base, requests) = serve(
        models(),
        tool_call("add_tasks", r#"{"tasks":[{"title":"Call the dentist"}]}"#),
    )
    .await;
    let fields = model(&base);
    let w = world();
    let understood = stages(&w, &fields, &fields)
        .understand("remind me to call the dentist", &context())
        .await;
    let Understood::Call { call, .. } = understood else {
        panic!("{understood:?}");
    };
    assert_eq!(call.arguments["tasks"][0]["title"], "Call the dentist");

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0].starts_with("POST /v1/chat/completions"),
        "{}",
        requests[0]
    );
    let sent = body(&requests[0]);
    let mut keys: Vec<&str> = sent
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "messages",
            "model",
            "reasoning_effort",
            "tool_choice",
            "tools"
        ]
    );
    assert_eq!(sent["model"], "openai/gpt-oss-20b");
    assert_eq!(sent["tool_choice"], "required");
    let tools: Vec<&str> = sent["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["function"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        tools,
        ["add_tasks", "update_task", "finish_task", "just_dictation"]
    );
    assert_eq!(sent["tools"][0]["type"], "function");
    assert_eq!(sent["tools"][0]["function"]["parameters"]["type"], "object");
    assert_eq!(sent["messages"][0]["role"], "system");
    assert_eq!(
        sent["messages"][1],
        json!({"role": "user", "content": "<command>remind me to call the dentist</command>"})
    );
}

/// AC-4d (R-8a, C-8): the classifier is a plain completion on the cleanup model, with no tools.
#[tokio::test]
async fn the_classifier_is_a_plain_completion() {
    let (base, requests) = serve(models(), text("tasks")).await;
    let classifier = model(&base);
    let answer = classifier
        .classify(
            "Pick one.",
            "<command>pasa lo del seguro al lunes</command>",
        )
        .await
        .unwrap();
    assert_eq!(answer, "tasks");
    let sent = body(&requests.lock().unwrap()[0]);
    assert!(sent.get("tools").is_none(), "{sent}");
    assert_eq!(sent["messages"][0]["content"], "Pick one.");
}

/// AC-4f: the host's schema refusal (HTTP 400 `tool_use_failed`, as Groq sends it) and
/// arguments that are not JSON are invalid answers, not failures.
#[tokio::test]
async fn refused_and_broken_calls_are_invalid() {
    let refused = answer(
        "400 Bad Request",
        "application/json",
        r#"{"error":{"message":"Failed to call a function.","type":"invalid_request_error","code":"tool_use_failed"}}"#,
    );
    let broken = tool_call("add_tasks", r#"{"tasks": [{"title": "Call"#);
    for reply in [refused, broken] {
        let (base, requests) = serve(models(), reply).await;
        let w = world();
        let tools: Vec<_> = ["add_tasks"]
            .iter()
            .filter_map(|n| w.registry.get(n))
            .collect();
        let answer = model(&base).call_tool("s", "u", &tools).await.unwrap();
        assert_eq!(answer, ModelAnswer::Invalid);
        drop(requests);
    }
}

/// AC-4f: an invalid answer is asked again once, then refused; two requests in all.
#[tokio::test]
async fn an_invalid_call_is_asked_once_more() {
    let (base, requests) = serve(models(), tool_call("add_tasks", "not json")).await;
    let fields = model(&base);
    let w = world();
    let understood = stages(&w, &fields, &fields)
        .understand("remind me to call the dentist", &context())
        .await;
    assert!(
        matches!(understood, Understood::Refused(Refusal::Malformed)),
        "{understood:?}"
    );
    assert_eq!(requests.lock().unwrap().len(), 2);
}

/// AC-9 (R-21): a 401 names the provider and never shows the key.
#[tokio::test]
async fn a_rejected_key_names_the_provider() {
    let (base, _) = serve(
        models(),
        answer(
            "401 Unauthorized",
            "application/json",
            &format!(r#"{{"error":"bad key {KEY}"}}"#),
        ),
    )
    .await;
    let fields = model(&base);
    let w = world();
    let understood = stages(&w, &fields, &fields)
        .understand("remind me to call the dentist", &context())
        .await;
    let Understood::Failed(error) = understood else {
        panic!("{understood:?}");
    };
    assert_eq!(error.kind, ErrorKind::Auth);
    assert!(error.message.starts_with("groq:"), "{}", error.message);
    assert!(!error.message.contains(KEY));
}

/// AC-9 (R-21): with a fallback set and the Commands provider answering 500, the fallback
/// answers inside the deadline.
#[tokio::test]
async fn the_fallback_answers_a_500() {
    let (main, _) = serve(
        models(),
        answer("500 Internal Server Error", "application/json", "{}"),
    )
    .await;
    let (other, _) = serve(
        models(),
        tool_call("add_tasks", r#"{"tasks":[{"title":"Call the dentist"}]}"#),
    )
    .await;
    let fields = model(&main);
    let fallback = chat("openai", &other, "gpt-6-luna", None);
    let w = world();
    let stages = Stages {
        fallback: Some(&fallback),
        joined: None,
        ..stages(&w, &fields, &fields)
    };
    let started = std::time::Instant::now();
    let understood = stages
        .understand("remind me to call the dentist", &context())
        .await;
    assert!(
        matches!(
            understood,
            Understood::Call {
                read_by: ReadBy::Fallback,
                ..
            }
        ),
        "{understood:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(4));
}

/// AC-9 (R-20): a server slower than the deadline gives "took too long".
#[tokio::test]
async fn a_slow_server_takes_too_long() {
    let mut slow = tool_call("just_dictation", "{}");
    slow.delay = Duration::from_secs(3);
    let (base, _) = serve(models(), slow).await;
    let fields = model(&base);
    let w = world();
    let stages = Stages {
        deadline: Duration::from_millis(300),
        ..stages(&w, &fields, &fields)
    };
    let understood = stages
        .understand("remind me to call the dentist", &context())
        .await;
    assert!(matches!(understood, Understood::TooLong), "{understood:?}");
}

/// Config (R-25, owner 29 November 2026): the default Commands model is Groq's gpt-oss-20b,
/// built from config with its key; the classifier is the cleanup model on cleanup's own host,
/// and the Commands model shares that host too, so both find the connection the cleanup warm-up
/// opened (C-8, R-34). No fallback is built when none is set.
#[test]
fn the_default_models_share_the_cleanup_host() {
    let config = Config::default();
    let task = config.task(hyperme_core::config::Task::Commands);
    assert_eq!(task.provider, "groq");
    assert_eq!(task.model, "openai/gpt-oss-20b");
    assert_eq!(config.commands.deadline_ms, 4000);
    let keys = MemorySecretStore::default();
    keys.set("groq", KEY).unwrap();
    let cleanup = any::cleanup_with_fallback(&config, &keys).unwrap();
    let models = any::command_models(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false),
        &keys,
        &cleanup,
    )
    .unwrap();
    let chat = cleanup.main();
    assert_eq!(models.fields.model(), "openai/gpt-oss-20b");
    assert_eq!(models.classifier.model(), config.cleanup.model);
    assert!(
        models
            .classifier
            .host()
            .shares_connections_with(chat.host())
    );
    assert!(models.fields.host().shares_connections_with(chat.host()));
    assert!(models.fallback.is_none());
}

/// R-34: a Commands model on another provider gets its own host, which `warm` opens ahead.
#[tokio::test]
async fn another_provider_gets_its_own_host_and_warms_it() {
    let (base, requests) = serve(models(), text("unused")).await;
    let mut config = Config::default();
    config.models.insert(
        "commands".to_owned(),
        hyperme_core::config::TaskModel {
            provider: Some("groq".to_owned()),
            model: Some("openai/gpt-oss-120b".to_owned()),
            endpoint: Some(base),
            reasoning: None,
        },
    );
    let keys = MemorySecretStore::default();
    keys.set("groq", KEY).unwrap();
    keys.set("openai", KEY).unwrap();
    let cleanup = any::cleanup_with_fallback(&config, &keys).unwrap();
    let models = any::command_models(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false),
        &keys,
        &cleanup,
    )
    .unwrap();
    let chat = cleanup.main();
    assert!(!models.fields.host().shares_connections_with(chat.host()));
    models.fields.warm().await.unwrap();
    assert!(requests.lock().unwrap()[0].starts_with("GET /v1/models"));
}

/// Issue #636, i3: arguments a server sends as a JSON object, not a string, reach stage 3 as
/// that object.
#[tokio::test]
async fn i3_object_arguments_pass_through() {
    let body = json!({"choices": [{"index": 0, "message": {
        "role": "assistant",
        "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "add_tasks",
            "arguments": {"tasks": [{"title": "Call the dentist"}]}}}],
    }, "finish_reason": "tool_calls"}]});
    let (base, _) = serve(
        models(),
        answer("200 OK", "application/json", &body.to_string()),
    )
    .await;
    let fields = model(&base);
    let w = world();
    let understood = stages(&w, &fields, &fields)
        .understand("remind me to call the dentist", &context())
        .await;
    let Understood::Call { call, .. } = understood else {
        panic!("{understood:?}");
    };
    assert_eq!(call.arguments["tasks"][0]["title"], "Call the dentist");
}

/// Issue #636, i5 (R-4): chat completions' `required` forces a call, so an answer in words is
/// no call, asked again once and refused as such.
#[tokio::test]
async fn i5_words_on_a_forced_call_are_no_call() {
    let (base, requests) = serve(models(), text("Sure, I will add that.")).await;
    let fields = model(&base);
    let w = world();
    let understood = stages(&w, &fields, &fields)
        .understand("remind me to call the dentist", &context())
        .await;
    assert!(
        matches!(understood, Understood::Refused(Refusal::NoCall)),
        "{understood:?}"
    );
    assert_eq!(requests.lock().unwrap().len(), 2);
}

/// Issue #636, i6: a Commands model that cannot be reached says "the commands host", as before
/// spec 560's slice 2, so the failure card reads as it did.
#[tokio::test]
async fn i6_an_unreachable_commands_host_says_commands() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    drop(listener);
    let fields = model(&base);
    let error = fields.call_tool("s", "u", &[]).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Network);
    assert!(
        error.message.contains("could not reach the commands host"),
        "{}",
        error.message
    );
    let error = fields.warm().await.unwrap_err();
    assert!(
        error.message.contains("the commands host"),
        "{}",
        error.message
    );
}

/// Issue #636, i2, from its review: chat completions' `finish_reason: content_filter` is an
/// invalid answer on stage 3, even with a call in it: asked again once, then refused, as on
/// Responses; never handed to the fallback.
#[tokio::test]
async fn i2_a_filtered_chat_answer_is_invalid() {
    let body = json!({"choices": [{"index": 0, "message": {
        "role": "assistant",
        "tool_calls": [{"id": "c1", "type": "function",
            "function": {"name": "add_tasks", "arguments": "{\"tasks\":[{\"title\":\"x\"}]}"}}],
    }, "finish_reason": "content_filter"}]});
    let (base, requests) = serve(
        models(),
        answer("200 OK", "application/json", &body.to_string()),
    )
    .await;
    let (spare, spare_requests) = serve(
        models(),
        tool_call("add_tasks", r#"{"tasks":[{"title":"y"}]}"#),
    )
    .await;
    let fields = model(&base);
    let fallback = model(&spare);
    let w = world();
    let understood = Stages {
        fallback: Some(&fallback),
        joined: None,
        ..stages(&w, &fields, &fields)
    }
    .understand("remind me to call the dentist", &context())
    .await;
    assert!(
        matches!(understood, Understood::Refused(Refusal::Malformed)),
        "{understood:?}"
    );
    assert_eq!(requests.lock().unwrap().len(), 2);
    assert!(spare_requests.lock().unwrap().is_empty());
}

/// Issue 868, AC-1 (R-21: "If this model fails, the language model's fallback answers"): a
/// Commands model on a provider with no key leaves the commands to the cleanup fallback, which
/// stands in for it as stage 3; with no fallback that can be built, the models fail to build and
/// say the key is missing (the card's reason, AC-2).
#[test]
fn issue868_a_commands_model_without_a_key_leaves_stage_3_to_the_fallback() {
    let mut config = Config::default();
    config.models.insert(
        "commands".to_owned(),
        hyperme_core::config::TaskModel {
            provider: Some("anthropic".to_owned()),
            model: Some("claude-haiku-5-5".to_owned()),
            endpoint: None,
            reasoning: None,
        },
    );
    let keys = MemorySecretStore::default();
    keys.set(config.key_account("groq"), KEY).unwrap();
    let cleanup = any::cleanup_with_fallback(&config, &keys).unwrap();
    let Err(error) = any::command_models(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false),
        &keys,
        &cleanup,
    ) else {
        panic!("no key and no fallback: nothing to run commands on");
    };
    assert_eq!(error.kind, ErrorKind::Auth, "{error:?}");

    config.cleanup.fallback = Some(hyperme_core::config::FallbackChoice {
        provider: "groq".to_owned(),
        model: "openai/gpt-oss-120b".to_owned(),
    });
    let cleanup = any::cleanup_with_fallback(&config, &keys).unwrap();
    let models = any::command_models(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false),
        &keys,
        &cleanup,
    )
    .unwrap();
    assert_eq!(models.fields.model(), "openai/gpt-oss-120b");
    assert!(models.fields_by_fallback);
    assert!(models.fallback.is_none(), "the fallback is not asked twice");

    // With the key, the Commands model is its own again.
    keys.set(config.key_account("anthropic"), KEY).unwrap();
    let models = any::command_models(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false),
        &keys,
        &cleanup,
    )
    .unwrap();
    assert_eq!(models.fields.model(), "claude-haiku-5-5");
    assert!(!models.fields_by_fallback);
    assert!(models.fallback.is_some());
}

/// The default config with `[models.commands]` on Haiku at `low`, its measured level (spec
/// 1037), and the Groq and, when `anthropic`, the Anthropic keys.
fn haiku_picked(anthropic: bool) -> (Config, MemorySecretStore) {
    let mut config = Config::default();
    config.models.insert(
        "commands".to_owned(),
        hyperme_core::config::TaskModel {
            provider: Some("anthropic".to_owned()),
            model: Some("claude-haiku-5-5".to_owned()),
            endpoint: None,
            reasoning: Some("low".to_owned()),
        },
    );
    let keys = MemorySecretStore::default();
    keys.set(config.key_account("groq"), KEY).unwrap();
    if anthropic {
        keys.set(config.key_account("anthropic"), KEY).unwrap();
    }
    (config, keys)
}

fn built(config: &Config, keys: &MemorySecretStore) -> any::CommandModels {
    let cleanup = any::cleanup_with_fallback(config, keys).unwrap();
    any::command_models(
        config,
        &hyperme_core::config::automatic_commands(config, &|_| false),
        keys,
        &cleanup,
    )
    .unwrap()
}

/// Spec 1037, AC-6b (R-1, R-24): a measured Commands model whose provider has no key is
/// replaced by the cleanup fallback (issue 868), and that stand-in never gets the joined call:
/// its commands run today's split.
#[test]
fn a_stand_in_for_an_unbuilt_commands_model_runs_todays_split() {
    let (mut config, keys) = haiku_picked(false);
    config.cleanup.fallback = Some(hyperme_core::config::FallbackChoice {
        provider: "groq".to_owned(),
        model: "openai/gpt-oss-120b".to_owned(),
    });
    let models = built(&config, &keys);
    assert!(models.fields_by_fallback);
    assert!(models.score.is_some(), "the configured model is measured");
    assert!(models.joined().is_none(), "a stand-in is unscored");
}

/// Spec 1037, R-24, R-5: the joined call is set for a measured Commands model, with the cleanup
/// fallback as its rescue when one is built, else the cleanup model when the catalogue lists it
/// with tools; an unmeasured model has none.
#[test]
fn the_joined_call_names_its_rescue() {
    let (config, keys) = haiku_picked(true);
    let models = built(&config, &keys);
    let joined = models.joined().expect("measured");
    let rescue = joined.rescue.expect("Groq's gpt-oss-20b calls tools");
    assert_eq!(rescue.by, ReadBy::Cleanup);
    assert_eq!(rescue.model.model(), "openai/gpt-oss-20b");

    let (mut config, keys) = haiku_picked(true);
    config.cleanup.fallback = Some(hyperme_core::config::FallbackChoice {
        provider: "groq".to_owned(),
        model: "openai/gpt-oss-120b".to_owned(),
    });
    let models = built(&config, &keys);
    let rescue = models.joined().unwrap().rescue.unwrap();
    assert_eq!(rescue.by, ReadBy::Fallback);
    assert_eq!(rescue.model.model(), "openai/gpt-oss-120b");

    // A cleanup model the catalogue does not list with tools is no rescue, even when another
    // model of its provider calls tools (R-5; the mutants run of PR 1097).
    let (mut config, keys) = haiku_picked(true);
    config.cleanup.model = "llama-3.1-8b-instant".to_owned();
    let models = built(&config, &keys);
    assert!(models.joined().expect("measured").rescue.is_none());

    // At a level it was not measured at, Haiku is unscored: no joined call (R-1a).
    let (mut config, keys) = haiku_picked(true);
    config.models.get_mut("commands").unwrap().reasoning = Some("medium".to_owned());
    assert!(built(&config, &keys).joined().is_none());
}

/// Spec 1037, R-9: the command key opens the Commands host ahead of time only for the joined
/// call on a host that is not cleanup's; an unmeasured model, or one on cleanup's own host, is
/// left to the engine's cleanup warm-up.
#[test]
fn the_command_key_warms_only_a_measured_model_on_its_own_host() {
    let (config, keys) = haiku_picked(true);
    assert!(built(&config, &keys).warms_on_command_key());

    let (mut config, keys) = haiku_picked(true);
    config.models.get_mut("commands").unwrap().reasoning = Some("medium".to_owned());
    assert!(!built(&config, &keys).warms_on_command_key(), "unmeasured");

    let (mut config, keys) = haiku_picked(true);
    config.cleanup.provider = "anthropic".to_owned();
    config.cleanup.model = "claude-haiku-5-5".to_owned();
    config.cleanup.endpoint = config.provider("anthropic").unwrap().endpoint.clone();
    config.cleanup.reasoning_effort = "off".to_owned();
    let models = built(&config, &keys);
    assert!(models.joined().is_some());
    assert!(!models.warms_on_command_key(), "cleanup's own host");
}
