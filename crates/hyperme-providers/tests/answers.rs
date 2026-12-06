//! Spec 271 slice 3 (#312): the answers model over the OpenAI-compatible client, streamed,
//! against a local chat server. No test calls a paid API or needs a key.

use hyperme_core::chat::{AnswerEvent, AnswerModel, Message};
use hyperme_core::commands::tools::Tool;
use hyperme_core::traits::ErrorKind;
use hyperme_providers::commands::ChatModel;
use serde_json::{Value, json};

mod chat_server;
use chat_server::*;

const KEY: &str = "not-a-real-key-for-tests";

fn model(endpoint: &str) -> ChatModel {
    ChatModel::new("groq", endpoint, "openai/gpt-oss-20b", "low", KEY).unwrap()
}

fn body(request: &str) -> Value {
    let (_, body) = request.split_once("\r\n\r\n").unwrap();
    serde_json::from_str(body).unwrap()
}

fn sse(chunks: &[Value]) -> Answer {
    let mut text = String::new();
    for chunk in chunks {
        text.push_str(&format!("data: {chunk}\n\n"));
    }
    text.push_str("data: [DONE]\n\n");
    answer("200 OK", "text/event-stream", &text)
}

async fn run(
    model: &ChatModel,
    messages: &[Message],
    tools: &[&Tool],
) -> (Vec<AnswerEvent>, Result<(), hyperme_core::traits::Error>) {
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let result = model.stream(messages, tools, sender).await;
    let mut events = Vec::new();
    while let Ok(event) = receiver.try_recv() {
        events.push(event);
    }
    (events, result)
}

fn day_tool() -> Tool {
    Tool::read_tool(
        "day_context",
        "The day.",
        json!({"type": "object", "properties": {"range": {"type": "string"}}, "required": ["range"]}),
    )
    .unwrap()
}

/// AC-1 (provider half): text streams piece by piece, reasoning is skipped, and the usage at
/// the end is reported; the request streams, asks for usage, and offers no tool when none is
/// given.
#[tokio::test]
async fn an_answer_streams_with_its_usage() {
    let (base, seen) = serve(
        models(),
        sse(&[
            json!({"choices": [{"index": 0, "delta": {"reasoning": "Think."}}]}),
            json!({"choices": [{"index": 0, "delta": {"content": "Li"}}]}),
            json!({"choices": [{"index": 0, "delta": {"content": "ma."}}]}),
            json!({"choices": [], "usage": {"prompt_tokens": 42, "completion_tokens": 3}}),
        ]),
    )
    .await;
    let messages = [
        Message::System("Rules.".to_owned()),
        Message::User("<question>Capital of Peru?</question>".to_owned()),
    ];
    let (events, result) = run(&model(&base), &messages, &[]).await;
    result.unwrap();
    assert_eq!(
        events,
        [
            AnswerEvent::Text("Li".to_owned()),
            AnswerEvent::Text("ma.".to_owned()),
            AnswerEvent::Usage {
                tokens_in: 42,
                tokens_out: 3
            },
        ]
    );
    let sent = body(&seen.lock().unwrap()[0]);
    assert_eq!(sent["stream"], true);
    assert_eq!(sent["stream_options"]["include_usage"], true);
    assert_eq!(sent["model"], "openai/gpt-oss-20b");
    assert!(sent.get("tools").is_none());
    assert_eq!(
        sent["messages"][1]["content"],
        "<question>Capital of Peru?</question>"
    );
}

/// R-15: a streamed tool call, its arguments in pieces, comes back whole; tool calls and their
/// results go back to the model in the shape the API expects.
#[tokio::test]
async fn a_streamed_tool_call_is_put_together() {
    let (base, seen) = serve(
        models(),
        sse(&[
            json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "id": "call_9", "type": "function", "function": {"name": "day_context", "arguments": ""}}]}}]}),
            json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "function": {"arguments": "{\"range\":"}}]}}]}),
            json!({"choices": [{"index": 0, "delta": {"tool_calls": [{"index": 0, "function": {"arguments": "\"today\"}"}}]}}]}),
        ]),
    )
    .await;
    let tool = day_tool();
    let messages = [
        Message::User("<question>What's after lunch?</question>".to_owned()),
        Message::ToolCall {
            id: "call_1".to_owned(),
            name: "day_context".to_owned(),
            arguments: json!({"range": "today"}),
        },
        Message::ToolResult {
            id: "call_1".to_owned(),
            content: "{\"days\":[]}".to_owned(),
        },
    ];
    let (events, result) = run(&model(&base), &messages, &[&tool]).await;
    result.unwrap();
    assert_eq!(
        events,
        [AnswerEvent::ToolCall {
            id: "call_9".to_owned(),
            name: "day_context".to_owned(),
            arguments: json!({"range": "today"}),
        }]
    );
    let sent = body(&seen.lock().unwrap()[0]);
    assert_eq!(sent["tools"][0]["function"]["name"], "day_context");
    assert_eq!(sent["messages"][1]["role"], "assistant");
    assert_eq!(sent["messages"][1]["tool_calls"][0]["id"], "call_1");
    assert_eq!(
        sent["messages"][1]["tool_calls"][0]["function"]["arguments"],
        "{\"range\":\"today\"}"
    );
    assert_eq!(sent["messages"][2]["role"], "tool");
    assert_eq!(sent["messages"][2]["tool_call_id"], "call_1");
}

/// R-24: a rejected key is an Auth failure that never echoes the body; another failure names
/// the provider.
#[tokio::test]
async fn failures_name_the_provider_and_never_the_key() {
    let (base, _) = serve(
        models(),
        answer(
            "401 Unauthorized",
            "application/json",
            &format!("{{\"error\":\"bad key {KEY}\"}}"),
        ),
    )
    .await;
    let (_, result) = run(&model(&base), &[Message::User("hi".to_owned())], &[]).await;
    let error = result.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Auth);
    assert!(!error.message.contains(KEY));

    let (base, _) = serve(
        models(),
        answer("500 Internal Server Error", "text/plain", "boom"),
    )
    .await;
    let (_, result) = run(&model(&base), &[Message::User("hi".to_owned())], &[]).await;
    let error = result.unwrap_err();
    assert!(
        error.message.to_lowercase().contains("groq"),
        "{}",
        error.message
    );
}

/// R-25 (PRD Q-11; review of PR 328): the default answers model is on the cleanup provider, so
/// it shares the cleanup host and finds the connection the key-down warm-up opened; on another
/// provider it gets its own host.
#[test]
fn the_default_answers_model_shares_the_cleanup_host() {
    use hyperme_core::config::{Config, Task};
    use hyperme_core::secrets::{MemorySecretStore, SecretStore};
    use hyperme_providers::any;
    let config = Config::default();
    let keys = MemorySecretStore::default();
    keys.set("groq", KEY).unwrap();
    let cleanup = any::cleanup_with_fallback(&config, &keys).unwrap();
    let any::AnyCleanup::Chat(chat) = cleanup.main();
    let chat_task = config.task(Task::Chat);
    let answers = any::task_model(&config, &chat_task, &keys, &cleanup).unwrap();
    assert_eq!(answers.model(), chat_task.model);
    assert!(answers.host().shares_connections_with(chat.host()));

    let other = config.task_with_model(Task::Chat, "gpt-6-luna");
    let other = hyperme_core::config::ResolvedTask {
        provider: "openai".to_owned(),
        endpoint: "https://api.openai.com/v1".to_owned(),
        ..other
    };
    keys.set("openai", KEY).unwrap();
    let answers = any::task_model(&config, &other, &keys, &cleanup).unwrap();
    assert!(!answers.host().shares_connections_with(chat.host()));
}
