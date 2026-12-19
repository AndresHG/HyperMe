//! Spec 1037, AC-3 and AC-2: the requests of a voice command on the paths the joined call does
//! not touch stay byte for byte what they were before it. A stage 1 hit sends one stage 3
//! request (R-2); a stage 1 miss on an unscored Commands model sends the classifier request,
//! then stage 3 (R-1a). The expected requests live in `tests/golden/commands/`, captured from
//! `master` before slice 3; run with `HYPERME_BLESS=1` only when a change to these requests is
//! intended and reviewed.
//!
//! Against a local fake server only: no key is real and no paid API is called.

use std::path::{Path, PathBuf};
use std::time::Duration;

use hyperme_core::commands::keywords::KeywordTable;
use hyperme_core::commands::stages::{Context, Stages, Understood};
use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::config::{Config, ReasoningWire};
use hyperme_providers::commands::StageModel;
use hyperme_providers::llm::{AnthropicMessages, AnyModel, OpenAiChat};
use serde_json::{Value, json};

mod chat_server;
use chat_server::*;

const KEY: &str = "not-a-real-key-for-tests";

fn groq(endpoint: &str) -> StageModel {
    StageModel::new(
        AnyModel::Chat(OpenAiChat::new("groq", endpoint, "openai/gpt-oss-20b", KEY).unwrap()),
        ReasoningWire::Effort("low".to_owned()),
    )
}

fn haiku(endpoint: &str) -> StageModel {
    StageModel::new(
        AnyModel::Messages(
            AnthropicMessages::new("anthropic", endpoint, "claude-haiku-5-5", KEY).unwrap(),
        ),
        ReasoningWire::Adaptive("low".to_owned()),
    )
}

fn chat_call(name: &str, arguments: &str) -> Answer {
    let body = json!({"choices": [{"index": 0, "message": {
        "role": "assistant",
        "tool_calls": [{"id": "c1", "type": "function",
            "function": {"name": name, "arguments": arguments}}],
    }}]});
    answer("200 OK", "application/json", &body.to_string())
}

fn chat_text(content: &str) -> Answer {
    let body =
        json!({"choices": [{"index": 0, "message": {"role": "assistant", "content": content}}]});
    answer("200 OK", "application/json", &body.to_string())
}

fn messages_call(name: &str, input: Value) -> Answer {
    let body = json!({
        "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-haiku-5-5",
        "content": [
            {"type": "thinking", "thinking": "", "signature": "sig"},
            {"type": "tool_use", "id": "toolu_1", "name": name, "input": input},
        ],
        "stop_reason": "tool_use",
        "usage": {"input_tokens": 812, "output_tokens": 64},
    });
    answer("200 OK", "application/json", &body.to_string())
}

/// Thursday 26 November 2026, 09:00 in Europe/Madrid, a dictionary and a selection, so every
/// part of the prompt and the data is in the request.
fn context() -> Context {
    Context {
        now: time::macros::datetime!(2026-11-26 09:00),
        rules: hyperme_core::tasks::DayRules::default(),
        time_zone: "Europe/Madrid".to_owned(),
        app: Some("Notes".to_owned()),
        dictionary: "\n\nThe speaker's dictionary: HyperMe.".to_owned(),
        selection: Some("Quarterly report draft".to_owned()),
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

/// Stages as the app builds them for an unscored Commands model: no joined call.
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

/// A request as the server saw it, without the `host` line (its port changes each run) and
/// with the key masked; the body is kept byte for byte.
fn canonical(request: &str) -> String {
    let (head, body) = request.split_once("\r\n\r\n").unwrap();
    let head: Vec<String> = head
        .lines()
        .filter(|line| !line.to_lowercase().starts_with("host:"))
        .map(|line| line.replace(KEY, "<key>"))
        .collect();
    format!("{}\n\n{body}\n", head.join("\n"))
}

fn golden_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/commands")
        .join(name)
}

/// Compares the requests with the golden file, or writes it with `HYPERME_BLESS=1`.
fn golden(name: &str, requests: &[String]) {
    let text: String = requests
        .iter()
        .map(|r| canonical(r))
        .collect::<Vec<_>>()
        .join("\n----\n\n");
    let path = golden_path(name);
    if std::env::var_os("HYPERME_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &text).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}; write it with HYPERME_BLESS=1", path.display()));
    assert_eq!(text, want, "{name} differs from the golden file");
}

/// AC-3 (R-2): a stage 1 hit sends the same stage 3 request as before the joined call, byte
/// for byte, on chat completions and on Anthropic's Messages API.
#[tokio::test]
async fn a_stage_1_hit_sends_the_request_it_sent_before() {
    let w = world();

    let (base, seen) = serve(
        models(),
        chat_call("add_tasks", r#"{"tasks":[{"title":"Call the dentist"}]}"#),
    )
    .await;
    let model = groq(&base);
    let understood = stages(&w, &model, &model)
        .understand("remind me to call the dentist", &context())
        .await;
    assert!(
        matches!(understood, Understood::Call { .. }),
        "{understood:?}"
    );
    golden("hit_chat.txt", &seen.lock().unwrap());

    let (base, seen) = serve(
        models(),
        messages_call(
            "add_tasks",
            json!({"tasks": [{"title": "Call the dentist"}]}),
        ),
    )
    .await;
    let model = haiku(&base);
    let understood = stages(&w, &model, &model)
        .understand("remind me to call the dentist", &context())
        .await;
    assert!(
        matches!(understood, Understood::Call { .. }),
        "{understood:?}"
    );
    golden("hit_messages.txt", &seen.lock().unwrap());
}

/// AC-2 (R-1a): on an unscored Commands model a stage 1 miss sends the classifier request to
/// the cleanup model, then stage 3 to the Commands model, as before the joined call.
#[tokio::test]
async fn an_unmeasured_commands_model_keeps_the_classifier() {
    let w = world();
    let (cleanup_base, cleanup_seen) = serve(models(), chat_text("tasks")).await;
    let (fields_base, fields_seen) = serve(
        models(),
        chat_call(
            "update_task",
            r#"{"task":"the car insurance","day":"Monday"}"#,
        ),
    )
    .await;
    let classifier = groq(&cleanup_base);
    let fields = groq(&fields_base);
    let understood = stages(&w, &classifier, &fields)
        .understand("pasa lo del seguro del coche al lunes", &context())
        .await;
    assert!(
        matches!(understood, Understood::Call { .. }),
        "{understood:?}"
    );
    golden("miss_classifier.txt", &cleanup_seen.lock().unwrap());
    golden("miss_fields.txt", &fields_seen.lock().unwrap());
}

/// Spec 1037, AC-1 and R-3 on the wire: with a measured Commands model on Anthropic, a stage 1
/// miss sends one Messages request, with the words and the selection, to the Commands host, and
/// the cleanup host receives nothing.
#[tokio::test]
async fn a_joined_miss_reaches_only_the_commands_host() {
    use hyperme_core::commands::stages::Joined;
    let w = world();
    let (cleanup_base, cleanup_seen) = serve(models(), chat_text("tasks")).await;
    let (fields_base, fields_seen) = serve(
        models(),
        messages_call(
            "update_task",
            json!({"task": "the car insurance", "day": "Monday"}),
        ),
    )
    .await;
    let classifier = groq(&cleanup_base);
    let fields = haiku(&fields_base);
    let understood = Stages {
        joined: Some(Joined { rescue: None }),
        ..stages(&w, &classifier, &fields)
    }
    .understand("pasa lo del seguro del coche al lunes", &context())
    .await;
    assert!(
        matches!(understood, Understood::Call { .. }),
        "{understood:?}"
    );
    assert!(cleanup_seen.lock().unwrap().is_empty());
    let seen = fields_seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert!(seen[0].starts_with("POST /v1/messages"), "{}", seen[0]);
    assert!(seen[0].contains("pasa lo del seguro del coche al lunes"));
    assert!(seen[0].contains("Quarterly report draft"));
    assert!(seen[0].contains("\"name\":\"answer\""), "every row's tools");
}
