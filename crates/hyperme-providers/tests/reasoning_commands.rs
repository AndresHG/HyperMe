//! Stage 3 of a voice command (specs/27-voice-commands) over OpenAI's Responses API and
//! Anthropic's Messages API, so the Commands model can reason (issue #547, AC-1 to AC-7).
//! Against a local server; no test calls a paid API or needs a key.
//!
//! Since spec 560's slice 2 the models are the provider layer's clients (AC-22): the effort
//! words became the layer's [`ReasoningWire`], the Messages requests carry the layer's
//! `anthropic-version` (R-16), and the input goes as the layer's one user message.

use std::time::Duration;

use hyperme_core::commands::keywords::KeywordTable;
use hyperme_core::commands::stages::{
    CommandModel, Context, ModelAnswer, ReadBy, Stages, Understood,
};
use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::config::{Config, ReasoningWire, Task, TaskModel};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::traits::ErrorKind;
use hyperme_providers::any;
use hyperme_providers::commands::{StageModel, TokenUsage};
use hyperme_providers::llm::{AnthropicMessages, AnyModel, OpenAiChat, OpenAiResponses};
use serde_json::{Value, json};

mod chat_server;
use chat_server::*;

const KEY: &str = "not-a-real-key-for-tests";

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

/// The JSON body of a raw request the server saw.
fn body(request: &str) -> Value {
    let (_, body) = request.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(body).unwrap()
}

/// The request's header lines, lower-cased.
fn head(request: &str) -> String {
    request.split_once("\r\n\r\n").unwrap().0.to_lowercase()
}

fn ok(body: Value) -> Answer {
    answer("200 OK", "application/json", &body.to_string())
}

/// A Responses answer: a reasoning item, then one function call.
fn responses_call(name: &str, arguments: &str) -> Answer {
    ok(json!({
        "id": "resp_1", "object": "response", "status": "completed",
        "output": [
            {"type": "reasoning", "id": "rs_1", "summary": []},
            {"type": "function_call", "id": "fc_1", "call_id": "call_1",
             "name": name, "arguments": arguments, "status": "completed"},
        ],
        "usage": {"input_tokens": 700, "output_tokens": 90,
                  "output_tokens_details": {"reasoning_tokens": 40}},
    }))
}

/// A Messages answer: a thinking block, then one tool use.
fn messages_call(name: &str, input: Value) -> Answer {
    ok(json!({
        "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-haiku-5-5",
        "content": [
            {"type": "thinking", "thinking": "", "signature": "sig"},
            {"type": "tool_use", "id": "toolu_1", "name": name, "input": input},
        ],
        "stop_reason": "tool_use",
        "usage": {"input_tokens": 812, "output_tokens": 64},
    }))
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

/// Stage 3 alone: the words hit the tasks row, so stage 2 is never asked.
async fn understand<'a, F: CommandModel + Sync>(w: &'a World, fields: &'a F) -> Understood<'a> {
    Stages {
        registry: &w.registry,
        table: &w.table,
        classifier: fields,
        fields,
        fallback: None,
        joined: None,
        deadline: Duration::from_secs(4),
    }
    .understand("remind me to call the dentist", &context())
    .await
}

/// OpenAI's word, as `reasoning.effort` or `reasoning_effort`.
fn effort(word: &str) -> ReasoningWire {
    ReasoningWire::Effort(word.to_owned())
}

/// Anthropic's adaptive thinking at `level`.
fn adaptive(level: &str) -> ReasoningWire {
    ReasoningWire::Adaptive(level.to_owned())
}

fn responses(endpoint: &str, reasoning: ReasoningWire) -> StageModel {
    StageModel::new(
        AnyModel::Responses(
            OpenAiResponses::new("openai-responses", endpoint, "gpt-6-luna", KEY).unwrap(),
        ),
        reasoning,
    )
}

fn messages(endpoint: &str, reasoning: ReasoningWire) -> StageModel {
    StageModel::new(
        AnyModel::Messages(
            AnthropicMessages::new("anthropic-messages", endpoint, "claude-haiku-5-5", KEY)
                .unwrap(),
        ),
        reasoning,
    )
}

/// AC-1: the Responses request carries the instructions, the input, the function tools,
/// `tool_choice: required`, `store: false` and the effort; the call comes back parsed.
#[tokio::test]
async fn responses_sends_tools_with_reasoning_and_reads_the_call() {
    let (base, requests) = serve(
        models(),
        responses_call("add_tasks", r#"{"tasks":[{"title":"Call the dentist"}]}"#),
    )
    .await;
    let fields = responses(&base, effort("low"));
    let w = world();
    let understood = understand(&w, &fields).await;
    let Understood::Call { call, .. } = understood else {
        panic!("{understood:?}");
    };
    assert_eq!(call.tool.name, "add_tasks");
    assert_eq!(call.arguments["tasks"][0]["title"], "Call the dentist");

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0].starts_with("POST /v1/responses"),
        "{}",
        requests[0]
    );
    assert!(head(&requests[0]).contains(&format!("authorization: bearer {KEY}")));
    let sent = body(&requests[0]);
    assert_eq!(sent["model"], "gpt-6-luna");
    assert_eq!(sent["reasoning"], json!({"effort": "low"}));
    assert_eq!(sent["tool_choice"], "required");
    assert_eq!(sent["parallel_tool_calls"], false);
    assert_eq!(sent["store"], false);
    assert!(sent["instructions"].as_str().unwrap().contains("tool"));
    assert_eq!(sent["input"][0]["role"], "user");
    assert!(
        sent["input"][0]["content"]
            .as_str()
            .unwrap()
            .contains("call the dentist")
    );
    let tools = sent["tools"].as_array().unwrap();
    assert!(tools.iter().all(|t| t["type"] == "function"));
    let add = tools.iter().find(|t| t["name"] == "add_tasks").unwrap();
    assert!(add["description"].is_string());
    assert_eq!(add["parameters"]["type"], "object");
    // R-30: no field beyond what the stage needs.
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
            "input",
            "instructions",
            "model",
            "parallel_tool_calls",
            "reasoning",
            "store",
            "tool_choice",
            "tools"
        ]
    );
}

/// AC-1: `off` leaves `reasoning` out; `none` is sent as written.
#[tokio::test]
async fn responses_effort_off_sends_no_reasoning() {
    let answer = responses_call("add_tasks", r#"{"tasks":[{"title":"x"}]}"#);
    let (base, requests) = serve(models(), answer).await;
    let w = world();
    understand(&w, &responses(&base, ReasoningWire::Omit)).await;
    understand(&w, &responses(&base, effort("none"))).await;
    let requests = requests.lock().unwrap();
    assert!(body(&requests[0]).get("reasoning").is_none());
    assert_eq!(body(&requests[1])["reasoning"], json!({"effort": "none"}));
}

/// AC-1: arguments that are not JSON make the answer invalid, and it is asked again once.
#[tokio::test]
async fn responses_bad_arguments_are_invalid_and_asked_again() {
    let (base, requests) = serve(models(), responses_call("add_tasks", "{not json")).await;
    let w = world();
    let model = responses(&base, effort("low"));
    let understood = understand(&w, &model).await;
    assert!(
        matches!(understood, Understood::Refused(_)),
        "{understood:?}"
    );
    assert_eq!(requests.lock().unwrap().len(), 2);
}

/// AC-2: Anthropic's headers, never a Bearer one; system, max_tokens, tools with
/// `input_schema`; thinking off forces the tool.
#[tokio::test]
async fn messages_off_forces_the_tool_without_thinking() {
    let (base, requests) = serve(
        models(),
        messages_call(
            "add_tasks",
            json!({"tasks": [{"title": "Call the dentist"}]}),
        ),
    )
    .await;
    let w = world();
    let model = messages(&base, ReasoningWire::Disabled);
    let understood = understand(&w, &model).await;
    let Understood::Call { call, .. } = understood else {
        panic!("{understood:?}");
    };
    assert_eq!(call.arguments["tasks"][0]["title"], "Call the dentist");

    let requests = requests.lock().unwrap();
    assert!(
        requests[0].starts_with("POST /v1/messages"),
        "{}",
        requests[0]
    );
    let head = head(&requests[0]);
    assert!(head.contains(&format!("x-api-key: {KEY}")), "{head}");
    assert!(head.contains("anthropic-version: 2026-10-21"), "{head}");
    assert!(!head.contains("authorization:"), "{head}");
    let sent = body(&requests[0]);
    assert_eq!(sent["model"], "claude-haiku-5-5");
    assert!(sent["system"].as_str().unwrap().contains("tool"));
    assert!(sent["max_tokens"].as_u64().unwrap() >= 1024);
    assert_eq!(sent["messages"][0]["role"], "user");
    assert!(
        sent["messages"][0]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("call the dentist")
    );
    let add = sent["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "add_tasks")
        .unwrap();
    assert_eq!(add["input_schema"]["type"], "object");
    assert!(add["description"].is_string());
    assert_eq!(sent["thinking"], json!({"type": "disabled"}));
    assert_eq!(
        sent["tool_choice"],
        json!({"type": "any", "disable_parallel_tool_use": true})
    );
    assert!(sent.get("output_config").is_none());
}

/// AC-2: an effort turns adaptive thinking on with `output_config.effort` and leaves the
/// choice of tool to the model, since a forced tool skips (Haiku 5.5) or refuses (Sonnet 5.5)
/// thinking; `between-tools` is Sonnet 5.5's way to turn thinking off.
#[tokio::test]
async fn messages_effort_thinks_and_lets_the_model_choose() {
    let (base, requests) = serve(
        models(),
        messages_call("add_tasks", json!({"tasks": [{"title": "x"}]})),
    )
    .await;
    let w = world();
    understand(&w, &messages(&base, adaptive("low"))).await;
    understand(&w, &messages(&base, ReasoningWire::BetweenTools)).await;
    let requests = requests.lock().unwrap();
    let low = body(&requests[0]);
    assert_eq!(low["thinking"], json!({"type": "adaptive"}));
    assert_eq!(low["output_config"], json!({"effort": "low"}));
    assert_eq!(
        low["tool_choice"],
        json!({"type": "auto", "disable_parallel_tool_use": true})
    );
    let between = body(&requests[1]);
    assert_eq!(between["thinking"], json!({"type": "between_tools"}));
    assert!(between.get("output_config").is_none());
    assert_eq!(between["tool_choice"]["type"], "auto");
}

/// AC-2: an answer in words, with no tool use, is invalid and asked again once.
#[tokio::test]
async fn messages_without_a_tool_use_is_invalid() {
    let words = ok(json!({
        "id": "msg_1", "type": "message", "role": "assistant",
        "content": [{"type": "text", "text": "Sure, I will add that."}],
        "stop_reason": "end_turn", "usage": {"input_tokens": 10, "output_tokens": 5},
    }));
    let (base, requests) = serve(models(), words).await;
    let model = messages(&base, adaptive("low"));
    assert!(matches!(
        model.call_tool("s", "u", &[]).await.unwrap(),
        ModelAnswer::Invalid
    ));
    let w = world();
    let understood = understand(&w, &model).await;
    assert!(
        matches!(understood, Understood::Refused(_)),
        "{understood:?}"
    );
    assert_eq!(requests.lock().unwrap().len(), 3);
}

/// AC-3: each model adds up the tokens its answers report.
#[tokio::test]
async fn every_fields_model_counts_tokens() {
    let w = world();

    let (base, _) = serve(
        models(),
        responses_call("add_tasks", r#"{"tasks":[{"title":"x"}]}"#),
    )
    .await;
    let r = responses(&base, effort("low"));
    understand(&w, &r).await;
    understand(&w, &r).await;
    assert_eq!(
        r.usage(),
        TokenUsage {
            input: 1400,
            output: 180
        }
    );

    let (base, _) = serve(
        models(),
        messages_call("add_tasks", json!({"tasks": [{"title": "x"}]})),
    )
    .await;
    let m = messages(&base, adaptive("low"));
    understand(&w, &m).await;
    assert_eq!(
        m.usage(),
        TokenUsage {
            input: 812,
            output: 64
        }
    );

    let chat_answer = ok(json!({
        "choices": [{"index": 0, "message": {"role": "assistant", "tool_calls": [
            {"id": "c1", "type": "function",
             "function": {"name": "add_tasks", "arguments": "{\"tasks\":[{\"title\":\"x\"}]}"}}]}}],
        "usage": {"prompt_tokens": 500, "completion_tokens": 30, "total_tokens": 530},
    }));
    let (base, _) = serve(models(), chat_answer).await;
    let c = StageModel::new(
        AnyModel::Chat(OpenAiChat::new("openai", &base, "gpt-6-luna", KEY).unwrap()),
        effort("none"),
    );
    understand(&w, &c).await;
    assert_eq!(
        c.usage(),
        TokenUsage {
            input: 500,
            output: 30
        }
    );
}

/// AC-4: a failure names its HTTP status; a rejected key never shows the body; the key is in
/// no error and no `Debug` print.
#[tokio::test]
async fn failures_name_the_status_and_never_the_key() {
    let limited = answer(
        "429 Too Many Requests",
        "application/json",
        r#"{"type":"error","error":{"type":"rate_limit_error","message":"slow down"}}"#,
    );
    let (base, _) = serve(models(), limited).await;
    let error = messages(&base, ReasoningWire::Disabled)
        .call_tool("s", "u", &[])
        .await
        .unwrap_err();
    assert!(error.message.contains("429"), "{}", error.message);
    let (base, _) = serve(
        models(),
        answer("429 Too Many Requests", "application/json", "{}"),
    )
    .await;
    let error = responses(&base, effort("low"))
        .call_tool("s", "u", &[])
        .await
        .unwrap_err();
    assert!(error.message.contains("429"), "{}", error.message);

    let echo = format!(r#"{{"error":{{"message":"bad key {KEY}"}}}}"#);
    for status in ["401 Unauthorized", "403 Forbidden"] {
        let rejected = answer(status, "application/json", &echo);
        let (base, _) = serve(models(), rejected).await;
        for error in [
            messages(&base, ReasoningWire::Disabled)
                .call_tool("s", "u", &[])
                .await
                .unwrap_err(),
            responses(&base, ReasoningWire::Omit)
                .call_tool("s", "u", &[])
                .await
                .unwrap_err(),
        ] {
            assert_eq!(error.kind, ErrorKind::Auth);
            assert!(!error.message.contains(KEY), "{}", error.message);
        }
    }
    // Any other failure shows at most 300 characters of its body.
    let long = "x".repeat(1000);
    let (base, _) = serve(
        models(),
        answer("500 Internal Server Error", "text/plain", &long),
    )
    .await;
    let error = messages(&base, ReasoningWire::Disabled)
        .call_tool("s", "u", &[])
        .await
        .unwrap_err();
    assert!(error.message.contains("500"));
    assert!(error.message.len() < 400, "{}", error.message.len());
    assert!(!format!("{:?}", messages(&base, ReasoningWire::Disabled)).contains(KEY));
    assert!(!format!("{:?}", responses(&base, ReasoningWire::Omit)).contains(KEY));
}

/// A config whose commands task is `provider`'s `model` at `level`, at `endpoint` (spec 560:
/// `[models.commands]`).
fn config_with(provider: &str, model: &str, level: &str, endpoint: &str) -> Config {
    let mut config = Config::default();
    config.models.insert(
        "commands".to_owned(),
        TaskModel {
            provider: Some(provider.to_owned()),
            model: Some(model.to_owned()),
            endpoint: Some(endpoint.to_owned()),
            reasoning: Some(level.to_owned()),
        },
    );
    config
}

fn keys(config: &Config) -> MemorySecretStore {
    let keys = MemorySecretStore::default();
    for provider in ["openai", "anthropic", "groq", "speechmatics"] {
        keys.set(config.key_account(provider), KEY).unwrap();
    }
    keys
}

/// AC-5 and AC-6, as amended by spec 560 (R-30): Claude's and OpenAI's own APIs are the
/// `anthropic` and `openai` entries, on their keys, and Settings' Test runs against each.
#[tokio::test]
async fn settings_test_runs_on_both_protocols() {
    let (base, requests) = serve(
        models(),
        messages_call("just_dictation", json!({"text": "test"})),
    )
    .await;
    let config = config_with("anthropic", "claude-haiku-5-5", "off", &base);
    any::check_commands(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false).task,
        &keys(&config),
    )
    .unwrap()
    .await
    .unwrap();
    assert!(requests.lock().unwrap()[0].starts_with("POST /v1/messages"));

    let (base, requests) = serve(
        models(),
        responses_call("just_dictation", r#"{"text":"test"}"#),
    )
    .await;
    let config = config_with("openai", "gpt-6-luna", "low", &base);
    any::check_commands(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false).task,
        &keys(&config),
    )
    .unwrap()
    .await
    .unwrap();
    assert!(requests.lock().unwrap()[0].starts_with("POST /v1/responses"));
}

/// Spec 560, R-11, R-11a and R-11c (slice 1a's mapping onto the existing clients): a task's
/// shared level reaches each API its own way. `off` is `disabled` on Haiku, `between_tools` on
/// Sonnet and `reasoning.effort: none` on Luna; a level is adaptive thinking or
/// `reasoning.effort`; no level sends no thinking field.
#[tokio::test]
async fn shared_levels_reach_each_api_its_own_way() {
    let sent = async |provider: &str, model: &str, level: &str, answer: Answer| {
        let (base, requests) = serve(models(), answer).await;
        let config = config_with(provider, model, level, &base);
        any::check_commands(
            &config,
            &hyperme_core::config::automatic_commands(&config, &|_| false).task,
            &keys(&config),
        )
        .unwrap()
        .await
        .unwrap();
        body(&requests.lock().unwrap()[0])
    };
    let claude = || messages_call("just_dictation", json!({"text": "test"}));
    let luna = || responses_call("just_dictation", r#"{"text":"test"}"#);

    let haiku_off = sent("anthropic", "claude-haiku-5-5", "off", claude()).await;
    assert_eq!(haiku_off["thinking"], json!({"type": "disabled"}));
    let sonnet_off = sent("anthropic", "claude-sonnet-5-5", "off", claude()).await;
    assert_eq!(sonnet_off["thinking"], json!({"type": "between_tools"}));
    let haiku_low = sent("anthropic", "claude-haiku-5-5", "low", claude()).await;
    assert_eq!(haiku_low["thinking"], json!({"type": "adaptive"}));
    assert_eq!(haiku_low["output_config"]["effort"], "low");
    // No level at all: a default model without one, which no override changes (R-21b would
    // give an override the model's first level).
    let (base, requests) = serve(models(), claude()).await;
    let mut config = Config::default();
    config.models.insert(
        "default".to_owned(),
        TaskModel {
            provider: Some("anthropic".to_owned()),
            model: Some("claude-haiku-5-5".to_owned()),
            endpoint: Some(base),
            reasoning: None,
        },
    );
    any::check_commands(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false).task,
        &keys(&config),
    )
    .unwrap()
    .await
    .unwrap();
    let unset = body(&requests.lock().unwrap()[0]);
    assert!(unset.get("thinking").is_none(), "{unset}");

    let luna_off = sent("openai", "gpt-6-luna", "off", luna()).await;
    assert_eq!(luna_off["reasoning"]["effort"], "none");
    let luna_medium = sent("openai", "gpt-6-luna", "medium", luna()).await;
    assert_eq!(luna_medium["reasoning"]["effort"], "medium");
}

/// AC-7: the default Commands model is unchanged.
#[test]
fn the_default_commands_model_is_unchanged() {
    let task = Config::default().task(Task::Commands);
    assert_eq!(task.provider, "groq");
    assert_eq!(task.model, "openai/gpt-oss-20b");
    assert_eq!(task.reasoning.as_deref(), Some("low"));
}

/// The app's wiring: a Commands provider on another protocol builds that model, with the
/// cleanup fallback beside it.
#[test]
fn command_models_builds_the_protocol_named() {
    let config = config_with(
        "anthropic",
        "claude-haiku-5-5",
        "low",
        "https://api.anthropic.com/v1",
    );
    let keys = keys(&config);
    let providers = any::resolve(&config, &keys).unwrap();
    let models = any::command_models(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false),
        &keys,
        &providers.cleanup,
    )
    .unwrap();
    assert!(matches!(models.fields.inner(), AnyModel::Messages(_)));
    assert_eq!(models.fields.model(), "claude-haiku-5-5");
}

/// Issue #547, review, as amended by spec 560 (R-10, R-13): each model lists the levels it
/// takes in the shared words, and the config refuses another, naming the section, the model and
/// its levels; Sonnet's and Luna's `off` are their own ways of not thinking.
#[test]
fn levels_are_the_ones_the_model_takes() {
    let config = Config::default();
    let model = |provider: &str, id: &str| config.listed_model(provider, id).unwrap().clone();
    let sonnet = model("anthropic", "claude-sonnet-5-5");
    assert_eq!(sonnet.reasoning, ["off", "low", "medium", "high"]);
    assert_eq!(sonnet.reasoning_off.as_deref(), Some("between_tools"));
    // Sonnet 5.6 cannot stop thinking, and costs what 5.5 does.
    let newer = model("anthropic", "claude-sonnet-5-6");
    assert_eq!(newer.reasoning, ["low", "medium", "high"]);
    assert_eq!(newer.reasoning_off, None);
    assert_eq!(newer.price_input_per_million_usd, Some(2.0));
    assert_eq!(newer.price_output_per_million_usd, Some(10.0));
    let luna = model("openai", "gpt-6-luna");
    assert_eq!(luna.reasoning, ["off", "low", "medium", "high"]);
    assert_eq!(luna.reasoning_off.as_deref(), Some("none"));
    // gpt-oss cannot stop thinking; cleanup's menu keeps "off" first, as before.
    let oss = model("groq", "openai/gpt-oss-20b");
    assert_eq!(oss.reasoning, ["low", "medium", "high"]);
    assert_eq!(oss.cleanup_efforts()[0], "off");

    let with_level = |provider: &str, model: &str, level: &str| {
        Config::parse(
            &format!(
                "{}\n[models.commands]\nprovider = \"{provider}\"\nmodel = \"{model}\"\n\
                 reasoning = \"{level}\"\n",
                hyperme_core::config::DEFAULT_CONFIG
            ),
            std::path::Path::new("config.toml"),
        )
    };
    let refused = with_level("anthropic", "claude-sonnet-5-5", "xhigh")
        .unwrap_err()
        .to_string();
    assert!(refused.contains("models.commands.reasoning"), "{refused}");
    assert!(refused.contains("off, low, medium, high"), "{refused}");
    assert!(with_level("groq", "openai/gpt-oss-20b", "off").is_err());
    assert!(with_level("anthropic", "claude-sonnet-5-5", "off").is_ok());
    assert!(with_level("anthropic", "claude-sonnet-5-6", "off").is_err());
}

/// Spec 560, AC-23 (R-24a), amending R-21 as #547 built it: the commands fallback speaks the
/// protocol of the cleanup fallback's provider, so a failing Commands model reaches Claude
/// through Messages (thinking off, as cleanup's fallback runs it) and OpenAI through Responses
/// (Luna's `none`), never through chat completions.
#[tokio::test]
async fn ac23_the_commands_fallback_speaks_its_providers_protocol() {
    let cases = [
        (
            "anthropic",
            "claude-haiku-5-5",
            messages_call(
                "add_tasks",
                json!({"tasks": [{"title": "Call the dentist"}]}),
            ),
        ),
        (
            "openai",
            "gpt-6-luna",
            responses_call("add_tasks", r#"{"tasks":[{"title":"Call the dentist"}]}"#),
        ),
    ];
    for (provider, model, spare_answer) in cases {
        let (claude, _) = serve(
            models(),
            answer("500 Internal Server Error", "application/json", "{}"),
        )
        .await;
        let (spare, spare_requests) = serve(models(), spare_answer).await;
        let mut config = config_with("anthropic", "claude-haiku-5-5", "off", &claude);
        config.cleanup.fallback = Some(hyperme_core::config::FallbackChoice {
            provider: provider.to_owned(),
            model: model.to_owned(),
        });
        config.providers.get_mut(provider).unwrap().endpoint = spare;
        let keys = keys(&config);
        let cleanup = any::cleanup_with_fallback(&config, &keys).unwrap();
        let models = any::command_models(
            &config,
            &hyperme_core::config::automatic_commands(&config, &|_| false),
            &keys,
            &cleanup,
        )
        .unwrap();
        assert!(matches!(models.fields.inner(), AnyModel::Messages(_)));

        let w = world();
        let understood = Stages {
            registry: &w.registry,
            table: &w.table,
            classifier: &models.classifier,
            fields: &models.fields,
            fallback: models.fallback.as_ref(),
            joined: None,
            deadline: Duration::from_secs(4),
        }
        .understand("remind me to call the dentist", &context())
        .await;
        let Understood::Call { read_by, .. } = understood else {
            panic!("{provider}: {understood:?}");
        };
        assert_eq!(read_by, ReadBy::Fallback, "{provider}");
        let requests = spare_requests.lock().unwrap();
        let sent = body(&requests[0]);
        if provider == "anthropic" {
            assert!(
                requests[0].starts_with("POST /v1/messages"),
                "{}",
                requests[0]
            );
            assert!(head(&requests[0]).contains("anthropic-version: 2026-10-21"));
            assert_eq!(sent["thinking"], json!({"type": "disabled"}));
            assert_eq!(sent["tool_choice"]["type"], "any");
        } else {
            assert!(
                requests[0].starts_with("POST /v1/responses"),
                "{}",
                requests[0]
            );
            assert_eq!(sent["reasoning"], json!({"effort": "none"}));
            assert_eq!(sent["store"], false);
        }
    }
}

/// Spec 560, AC-23 (R-54), as amended by spec 1037 (R-11, R-16): the Commands row set to the
/// default's provider, model and level keeps `[models.commands]` as a pick, and the row's Test
/// then asks the picked model, not the override that was there.
#[tokio::test]
async fn ac23_test_asks_the_picked_model_once_the_row_picks_the_default() {
    let (base, requests) = serve(
        models(),
        messages_call("just_dictation", json!({"text": "test"})),
    )
    .await;
    let shipped = "provider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\nreasoning = \"low\"\n";
    assert!(hyperme_core::config::DEFAULT_CONFIG.contains(shipped));
    let text = hyperme_core::config::DEFAULT_CONFIG.replacen(
        shipped,
        &format!(
            "provider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\nreasoning = \"low\"\n\
             endpoint = \"{base}\"\n"
        ),
        1,
    ) + &format!(
        "\n[models.commands]\nprovider = \"anthropic\"\nmodel = \"claude-sonnet-5-5\"\n\
         reasoning = \"off\"\nendpoint = \"{base}\"\n"
    );
    let out = hyperme_core::config::choose_provider(
        &text,
        hyperme_core::config::Role::Commands,
        "anthropic",
        "claude-haiku-5-5",
    )
    .unwrap();
    let out = hyperme_core::config::set_task_reasoning(&out, Task::Commands, "low").unwrap();
    assert!(out.contains("\n[models.commands]"), "{out}");
    let config = Config::parse(&out, std::path::Path::new("config.toml")).unwrap();
    assert!(config.models.contains_key("commands"));
    any::check_commands(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false).task,
        &keys(&config),
    )
    .unwrap()
    .await
    .unwrap();
    let sent = body(&requests.lock().unwrap()[0]);
    assert_eq!(sent["model"], "claude-haiku-5-5");
    assert_eq!(sent["output_config"], json!({"effort": "low"}));
}

/// A Responses answer in words, with no call.
fn responses_words() -> Answer {
    ok(json!({
        "id": "resp_1", "object": "response", "status": "completed",
        "output": [{"type": "message", "role": "assistant",
                    "content": [{"type": "output_text", "text": "Sure, I will add that."}]}],
        "usage": {"input_tokens": 10, "output_tokens": 5},
    }))
}

/// Issue #636, i2 (spec 27: the fallback is for a failing provider, never for a bad answer):
/// a Responses answer cut off by its content filter on stage 3's required call is an invalid
/// answer, asked again once of the same model and then refused; the fallback is never asked.
#[tokio::test]
async fn i2_a_filtered_required_call_is_invalid_and_never_reaches_the_fallback() {
    let filtered = ok(json!({
        "id": "resp_1", "object": "response", "status": "incomplete",
        "incomplete_details": {"reason": "content_filter"},
        "output": [],
        "usage": {"input_tokens": 10, "output_tokens": 0},
    }));
    let (base, requests) = serve(models(), filtered).await;
    let (spare, spare_requests) = serve(
        models(),
        responses_call("add_tasks", r#"{"tasks":[{"title":"x"}]}"#),
    )
    .await;
    let fields = responses(&base, effort("low"));
    let w = world();
    let tools: Vec<_> = ["add_tasks"]
        .iter()
        .filter_map(|n| w.registry.get(n))
        .collect();
    assert_eq!(
        fields.call_tool("s", "u", &tools).await.unwrap(),
        ModelAnswer::Invalid
    );
    let fallback = responses(&spare, effort("low"));
    let understood = Stages {
        registry: &w.registry,
        table: &w.table,
        classifier: &fields,
        fields: &fields,
        fallback: Some(&fallback),
        joined: None,
        deadline: Duration::from_secs(4),
    }
    .understand("remind me to call the dentist", &context())
    .await;
    assert!(
        matches!(understood, Understood::Refused(_)),
        "{understood:?}"
    );
    assert_eq!(requests.lock().unwrap().len(), 3, "one test call, then two");
    assert!(spare_requests.lock().unwrap().is_empty());
}

/// Issue #636, i2 (R-1d): the same filter on a request that is not a required call, a Settings
/// Test here, still fails naming the provider and the model.
#[tokio::test]
async fn i2_a_filtered_answer_elsewhere_still_fails() {
    let filtered = ok(json!({
        "id": "resp_1", "object": "response", "status": "incomplete",
        "incomplete_details": {"reason": "content_filter"}, "output": [],
    }));
    let (base, _) = serve(models(), filtered).await;
    let model = OpenAiResponses::new("openai-responses", &base, "gpt-6-luna", KEY).unwrap();
    let error = hyperme_core::llm::LanguageModel::check(&model)
        .await
        .unwrap_err();
    assert!(
        error.message.contains("openai-responses") && error.message.contains("gpt-6-luna"),
        "{}",
        error.message
    );
}

/// Issue #636, i5 (R-4): the wrapper asks the client whether its required call was forced.
/// Responses sends `tool_choice: "required"` and Messages without thinking a forced tool, so
/// words there are no call; Messages while thinking lets the model choose, so words are
/// invalid. Both are asked again once and refused.
#[tokio::test]
async fn i5_words_are_no_call_where_the_call_was_forced() {
    use hyperme_core::commands::tools::Refusal;
    let messages_words = ok(json!({
        "id": "msg_1", "type": "message", "role": "assistant",
        "content": [{"type": "text", "text": "Sure, I will add that."}],
        "stop_reason": "end_turn", "usage": {"input_tokens": 10, "output_tokens": 5},
    }));
    let (r_base, r_requests) = serve(models(), responses_words()).await;
    let (m_base, m_requests) = serve(models(), messages_words).await;
    let forced = [
        responses(&r_base, effort("low")),
        messages(&m_base, ReasoningWire::Disabled),
    ];
    let w = world();
    let tools: Vec<_> = ["add_tasks"]
        .iter()
        .filter_map(|n| w.registry.get(n))
        .collect();
    for model in &forced {
        assert_eq!(
            model.call_tool("s", "u", &tools).await.unwrap(),
            ModelAnswer::Calls(Vec::new()),
            "{}",
            model.model()
        );
        let w = world();
        let understood = understand(&w, model).await;
        assert!(
            matches!(understood, Understood::Refused(Refusal::NoCall)),
            "{}: {understood:?}",
            model.model()
        );
    }
    assert_eq!(r_requests.lock().unwrap().len(), 3);
    assert_eq!(m_requests.lock().unwrap().len(), 3);
    let thinking = messages(&m_base, adaptive("low"));
    let w = world();
    let understood = understand(&w, &thinking).await;
    assert!(
        matches!(understood, Understood::Refused(Refusal::Malformed)),
        "{understood:?}"
    );
}

/// Every log line's fields, as the log would see them.
#[derive(Clone, Default)]
struct Logged(std::sync::Arc<std::sync::Mutex<String>>);

struct Fields(std::sync::Arc<std::sync::Mutex<String>>);

impl tracing::field::Visit for Fields {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        let line = format!("{}={value:?} ", field.name());
        self.0.lock().unwrap().push_str(&line);
    }
}

impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for Logged {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        event.record(&mut Fields(self.0.clone()));
        self.0.lock().unwrap().push('\n');
    }
}

/// Issue #636, i4 (R-24a, R-8): a cleanup fallback that cannot be built for commands is still
/// skipped, and one log line names its provider and the error's kind, never the key: a missing
/// key, and a key that cannot be sent at all.
#[test]
fn i4_a_fallback_that_cannot_be_built_is_logged_without_the_key() {
    use tracing_subscriber::layer::SubscriberExt;
    let sentinel = "sk-sentinel-636";
    for key in [None, Some(format!("{sentinel}\nbroken"))] {
        let mut config = Config::default();
        config.cleanup.fallback = Some(hyperme_core::config::FallbackChoice {
            provider: "openai".to_owned(),
            model: "gpt-6-luna".to_owned(),
        });
        let store = MemorySecretStore::default();
        store.set(config.key_account("groq"), KEY).unwrap();
        if let Some(key) = &key {
            store.set(config.key_account("openai"), key).unwrap();
        }
        let logged = Logged::default();
        let _guard =
            tracing::subscriber::set_default(tracing_subscriber::registry().with(logged.clone()));
        let cleanup = any::cleanup_with_fallback(&config, &store).unwrap();
        let built = any::command_models(
            &config,
            &hyperme_core::config::automatic_commands(&config, &|_| false),
            &store,
            &cleanup,
        )
        .unwrap();
        assert!(built.fallback.is_none());
        let log = logged.0.lock().unwrap().clone();
        let lines: Vec<&str> = log.lines().filter(|l| l.contains("fallback")).collect();
        assert_eq!(lines.len(), 1, "{log}");
        assert!(lines[0].contains("openai"), "{log}");
        assert!(lines[0].contains("kind=Auth"), "{log}");
        assert!(!log.contains(sentinel), "{log}");
    }
}

/// Issue #636, i2, from its review: a streamed required call stopped by the content filter
/// ends with the filter's reason, not an error, as the whole answer does.
#[tokio::test]
async fn i2_a_streamed_filtered_required_call_ends_with_the_filter() {
    use hyperme_core::llm::{End, Event, LanguageModel, Message, Output, Request, ToolChoice};
    let stream = [
        json!({"type": "response.created", "response": {"status": "in_progress"}}),
        json!({"type": "response.incomplete", "response": {"status": "incomplete",
            "incomplete_details": {"reason": "content_filter"},
            "usage": {"input_tokens": 10, "output_tokens": 0}}}),
    ]
    .iter()
    .map(|e| format!("data: {e}\n\n"))
    .collect::<String>();
    let (base, _) = serve(models(), answer("200 OK", "text/event-stream", &stream)).await;
    let model = OpenAiResponses::new("openai-responses", &base, "gpt-6-luna", KEY).unwrap();
    let w = world();
    let tools: Vec<_> = ["add_tasks"]
        .iter()
        .filter_map(|n| w.registry.get(n))
        .collect();
    let request = Request {
        system: "s".to_owned(),
        messages: vec![Message::User("u".to_owned())],
        tools: &tools,
        tool_choice: ToolChoice::Required,
        output: Output::Text,
        reasoning: effort("low"),
        max_output_tokens: None,
        stream: true,
        usage: true,
        pass_back_reasoning: false,
        role: "commands",
    };
    let mut events = Vec::new();
    model
        .stream(&request, &mut |e| events.push(e))
        .await
        .unwrap();
    assert_eq!(
        events.last(),
        Some(&Event::End(End::Other("content_filter".to_owned())))
    );
}
