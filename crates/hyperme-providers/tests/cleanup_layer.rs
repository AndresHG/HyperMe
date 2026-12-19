//! Spec 560, slice 3: cleanup and voice edits on the provider layer (AC-31, AC-32), built by
//! `any` from a config, against local servers. No key is real and no paid API is called.

mod chat_server;

use std::path::Path;
use std::sync::{Arc, Mutex};

use chat_server::*;
use hyperme_core::chat::Message;
use hyperme_core::commands::stages::CommandModel;
use hyperme_core::config::{Config, DEFAULT_CONFIG, Task};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::traits::{CleanupProvider, TextEditor};
use hyperme_providers::any::{self, cleanup_with_fallback, task_model};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;

const KEY: &str = "not-a-real-key-for-tests";

/// The three protocols, each with a catalogue provider, a model, a cleanup effort its menu
/// offers, and the path its requests go to.
const PROTOCOLS: [(&str, &str, &str, &str); 3] = [
    ("groq", "openai/gpt-oss-20b", "low", "/v1/chat/completions"),
    ("openai", "gpt-6-luna", "low", "/v1/responses"),
    ("anthropic", "claude-haiku-5-5", "off", "/v1/messages"),
];

/// The default config with `[cleanup]` on `provider`, `model` and `effort` at `base`, plus
/// `extra`.
fn config(provider: &str, model: &str, effort: &str, base: &str, extra: &str) -> Config {
    let text = DEFAULT_CONFIG
        .replacen(
            "provider = \"groq\"",
            &format!("provider = \"{provider}\"\nendpoint = \"{base}\""),
            1,
        )
        .replacen(
            "model = \"openai/gpt-oss-20b\"",
            &format!("model = \"{model}\""),
            1,
        )
        .replacen(
            "reasoning_effort = \"low\"",
            &format!("reasoning_effort = \"{effort}\""),
            1,
        );
    Config::parse(&format!("{text}\n{extra}"), Path::new("config.toml")).unwrap()
}

/// `[models.<task>]` on `provider` and `model` at `base`.
fn task_on(task: &str, provider: &str, model: &str, base: &str) -> String {
    format!(
        "[models.{task}]\nprovider = \"{provider}\"\nmodel = \"{model}\"\nendpoint = \"{base}\"\n"
    )
}

fn keys() -> MemorySecretStore {
    let store = MemorySecretStore::default();
    for p in ["groq", "openai", "anthropic"] {
        store.set(p, KEY).unwrap();
    }
    store
}

fn events(events: &[Value]) -> String {
    events.iter().map(|e| format!("data: {e}\n\n")).collect()
}

/// "Done." streamed the way the API at `path` streams it.
fn streamed_body(path: &str) -> String {
    match path {
        "/v1/responses" => events(&[
            json!({"type": "response.output_text.delta", "delta": "Done."}),
            json!({"type": "response.completed", "response": {"status": "completed",
                "usage": {"input_tokens": 9, "output_tokens": 2}}}),
        ]),
        "/v1/messages" => events(&[
            json!({"type": "message_start", "message": {"usage": {"input_tokens": 9}}}),
            json!({"type": "content_block_start", "index": 0,
                "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0,
                "delta": {"type": "text_delta", "text": "Done."}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"},
                "usage": {"output_tokens": 2}}),
            json!({"type": "message_stop"}),
        ]),
        _ => {
            events(&[json!({"choices": [{"index": 0, "delta": {"content": "Done."}}]})])
                + "data: [DONE]\n\n"
        }
    }
}

/// The classifier's whole answer, "dictation", the way the API at `path` answers.
fn whole_answer(path: &str) -> Answer {
    let body = match path {
        "/v1/responses" => json!({"status": "completed", "output": [{"type": "message",
            "content": [{"type": "output_text", "text": "dictation"}]}],
            "usage": {"input_tokens": 9, "output_tokens": 1}}),
        "/v1/messages" => json!({"content": [{"type": "text", "text": "dictation"}],
            "stop_reason": "end_turn", "usage": {"input_tokens": 9, "output_tokens": 1}}),
        _ => json!({"choices": [{"message": {"content": "dictation"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 9, "completion_tokens": 1}}),
    };
    answer("200 OK", "application/json", &body.to_string())
}

fn body(request: &str) -> Value {
    serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap()
}

/// AC-31 (R-5, R-35 removed): on every protocol the cleanup, the voice edit, Settings' Test and
/// the classifier go to the provider's own API, never to `/chat/completions` on `openai` or
/// `anthropic`; the classifier sends cleanup's own reasoning there.
#[tokio::test]
async fn ac31_cleanup_edit_test_and_classifier_use_the_providers_own_api() {
    for (provider, model, effort, path) in PROTOCOLS {
        let stream = answer("200 OK", "text/event-stream", &streamed_body(path));
        let (base, seen) = serve_in_turn(
            models(),
            vec![stream.clone(), stream.clone(), stream, whole_answer(path)],
        )
        .await;
        let config = config(provider, model, effort, &base, "");
        let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
        cleanup.warm().await.unwrap();
        let mut text = String::new();
        cleanup
            .clean("eh hello", None, &mut |p| text.push_str(p))
            .await
            .unwrap();
        cleanup
            .edit("shorter", "A long text.", None, &mut |p| text.push_str(p))
            .await
            .unwrap();
        cleanup.main().check().await.unwrap();
        assert_eq!(text, "Done.Done.", "{provider}");
        let models = any::command_models(
            &config,
            &hyperme_core::config::automatic_commands(&config, &|_| false),
            &keys(),
            &cleanup,
        )
        .unwrap();
        let class = models.classifier.classify("Rules.", "hello").await.unwrap();
        assert_eq!(class, "dictation", "{provider}");

        let seen = seen.lock().unwrap();
        let posts: Vec<&String> = seen.iter().filter(|r| r.starts_with("POST")).collect();
        assert_eq!(posts.len(), 4, "{provider}: {seen:?}");
        for request in &posts {
            assert!(
                request.starts_with(&format!("POST {path} ")),
                "{provider}: {request}"
            );
        }
        let classifier = body(posts[3]);
        assert_eq!(classifier["model"], model);
        match provider {
            "anthropic" => assert_eq!(classifier["thinking"], json!({"type": "disabled"})),
            "openai" => assert_eq!(classifier["reasoning"], json!({"effort": "low"})),
            _ => assert_eq!(classifier["reasoning_effort"], "low"),
        }
    }
}

/// AC-32 (R-7): on every protocol, the commands and chat tasks on cleanup's provider and
/// endpoint share cleanup's one HTTP client, so the classifier and both tasks find the
/// connection the key-down warm-up opened; on another endpoint a task gets its own.
#[test]
fn ac32_tasks_on_cleanups_provider_share_its_client_on_every_protocol() {
    for (provider, model, effort, _) in PROTOCOLS {
        let base = "http://127.0.0.1:9/v1";
        let extra = format!(
            "{}{}",
            task_on("commands", provider, model, base),
            task_on("chat", provider, model, base)
        );
        let config = config(provider, model, effort, base, &extra);
        let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
        let host = cleanup.main().host();
        let models = any::command_models(
            &config,
            &hyperme_core::config::automatic_commands(&config, &|_| false),
            &keys(),
            &cleanup,
        )
        .unwrap();
        assert!(models.classifier.host().shares_connections_with(host));
        assert!(
            models.fields.host().shares_connections_with(host),
            "{provider}"
        );
        let chat = task_model(&config, &config.task(Task::Chat), &keys(), &cleanup).unwrap();
        assert!(chat.host().shares_connections_with(host), "{provider}");

        let elsewhere = task_on("chat", provider, model, "http://127.0.0.1:10/v1");
        let config = self::config(provider, model, effort, base, &elsewhere);
        let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
        let chat = task_model(&config, &config.task(Task::Chat), &keys(), &cleanup).unwrap();
        assert!(
            !chat.host().shares_connections_with(cleanup.main().host()),
            "{provider}"
        );
    }
}

/// A server that keeps each connection open for the next request: `GET /v1/models` gets the
/// model list and anything else `stream`, each with its length and no `connection: close`. It
/// records each request with the number of the connection it came on.
async fn keep_alive(stream: String) -> (String, Arc<Mutex<Vec<(usize, String)>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    tokio::spawn(async move {
        let mut connection = 0;
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            connection += 1;
            let (stream, log, at) = (stream.clone(), log.clone(), connection);
            tokio::spawn(async move {
                loop {
                    let request = read_request(&mut socket).await;
                    if request.is_empty() {
                        return;
                    }
                    let (kind, body) = if request.starts_with("GET /v1/models") {
                        ("application/json", r#"{"data":[]}"#.to_owned())
                    } else {
                        ("text/event-stream", stream.clone())
                    };
                    log.lock().unwrap().push((at, request));
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n\r\n{body}",
                        body.len()
                    );
                    if socket.write_all(reply.as_bytes()).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    (base, seen)
}

/// AC-32 (R-7; spec 27, R-34): on every protocol the cleanup request goes out on the connection
/// the key-down warm-up opened, with no second handshake, and a chat task on the same provider
/// and endpoint takes it after cleanup.
#[tokio::test]
async fn ac32_cleanup_and_a_task_keep_the_warm_up_connection() {
    for (provider, model, effort, path) in PROTOCOLS {
        let (base, seen) = keep_alive(streamed_body(path)).await;
        let config = config(
            provider,
            model,
            effort,
            &base,
            &task_on("chat", provider, model, &base),
        );
        let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
        cleanup.warm().await.unwrap();
        cleanup.clean("eh hello", None, &mut |_| {}).await.unwrap();
        let chat = task_model(&config, &config.task(Task::Chat), &keys(), &cleanup).unwrap();
        let answer = hyperme_core::mail::ask(&chat, &[Message::User("Hi?".to_owned())])
            .await
            .unwrap();
        assert_eq!(answer, "Done.", "{provider}");

        let seen = seen.lock().unwrap();
        let order: Vec<(usize, &str)> = seen
            .iter()
            .map(|(at, r)| (*at, r.split(' ').nth(1).unwrap_or_default()))
            .collect();
        assert_eq!(
            order,
            [(1, "/v1/models"), (1, path), (1, path)],
            "{provider}: one connection for the warm-up, cleanup and the task"
        );
    }
}

/// AC-32 (R-7): no host follows a redirect, Bearer hosts included: a cleanup answered with a
/// redirect fails, and the place it points to sees nothing, so no second request costs the
/// dictation time and no key travels on.
#[tokio::test]
async fn ac32_cleanup_follows_no_redirect() {
    let (elsewhere, elsewhere_seen) = serve(models(), streamed(&["Moved."])).await;
    let redirect = Answer {
        delay: std::time::Duration::ZERO,
        response: format!(
            "HTTP/1.1 307 Temporary Redirect\r\nlocation: {elsewhere}/chat/completions\r\n\
             content-length: 0\r\nconnection: close\r\n\r\n"
        ),
    };
    let (base, _) = serve(models(), redirect).await;
    let config = config("groq", "openai/gpt-oss-20b", "low", &base, "");
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let error = cleanup
        .clean("eh hello", None, &mut |_| {})
        .await
        .unwrap_err();
    assert!(error.message.contains("307"), "{}", error.message);
    assert!(elsewhere_seen.lock().unwrap().is_empty());
}

/// Issue #641, i4 (R-14): on Responses, cleanup, the voice edit and the classifier ask for no
/// reasoning items to pass back (`include`): none of them is a tool loop, and a model without
/// reasoning may refuse it. Chat, which passes them back, still asks (`answers.rs`, AC-11).
#[tokio::test]
async fn i4_cleanup_edit_and_classifier_send_no_include_on_responses() {
    let path = "/v1/responses";
    let stream = answer("200 OK", "text/event-stream", &streamed_body(path));
    let (base, seen) =
        serve_in_turn(models(), vec![stream.clone(), stream, whole_answer(path)]).await;
    let config = config("openai", "gpt-6-luna", "low", &base, "");
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    cleanup.clean("eh hello", None, &mut |_| {}).await.unwrap();
    cleanup
        .edit("shorter", "A long text.", None, &mut |_| {})
        .await
        .unwrap();
    let models = any::command_models(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false),
        &keys(),
        &cleanup,
    )
    .unwrap();
    models.classifier.classify("Rules.", "hello").await.unwrap();
    let seen = seen.lock().unwrap();
    let posts: Vec<Value> = seen
        .iter()
        .filter(|r| r.starts_with("POST"))
        .map(|r| body(r))
        .collect();
    assert_eq!(posts.len(), 3, "{seen:?}");
    for sent in &posts {
        assert!(sent.get("include").is_none(), "{sent}");
        assert_eq!(sent["store"], false);
    }
}

/// Issue #641, i5: a Claude model typed by hand, outside the catalogue, gets no `thinking` field
/// in cleanup (a value it may not take, such as `disabled`, is a refused request); a catalogue
/// model keeps its own. What such a model thinks never reaches the cleaned text.
#[tokio::test]
async fn i5_an_unlisted_claude_model_gets_no_thinking_field_and_its_thinking_stays_out() {
    let thinking = events(&[
        json!({"type": "message_start", "message": {"usage": {"input_tokens": 9}}}),
        json!({"type": "content_block_start", "index": 0,
            "content_block": {"type": "thinking", "thinking": "", "signature": ""}}),
        json!({"type": "content_block_delta", "index": 0,
            "delta": {"type": "thinking_delta", "thinking": "The user said eh; drop it."}}),
        json!({"type": "content_block_delta", "index": 0,
            "delta": {"type": "signature_delta", "signature": "sig"}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "content_block_start", "index": 1,
            "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 1,
            "delta": {"type": "text_delta", "text": "Hello."}}),
        json!({"type": "content_block_stop", "index": 1}),
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"},
            "usage": {"output_tokens": 20}}),
        json!({"type": "message_stop"}),
    ]);
    let (base, seen) = serve(models(), answer("200 OK", "text/event-stream", &thinking)).await;
    let config = config("anthropic", "claude-typed-9", "off", &base, "");
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let mut text = String::new();
    cleanup
        .clean("eh hello", None, &mut |p| text.push_str(p))
        .await
        .unwrap();
    assert_eq!(text, "Hello.");
    let sent = body(
        seen.lock()
            .unwrap()
            .iter()
            .find(|r| r.starts_with("POST"))
            .unwrap(),
    );
    assert_eq!(sent["model"], "claude-typed-9");
    assert!(sent.get("thinking").is_none(), "{sent}");

    let (base, seen) = serve(models(), answer("200 OK", "text/event-stream", &thinking)).await;
    let config = self::config("anthropic", "claude-haiku-5-5", "off", &base, "");
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    cleanup.clean("eh hello", None, &mut |_| {}).await.unwrap();
    let sent = body(
        seen.lock()
            .unwrap()
            .iter()
            .find(|r| r.starts_with("POST"))
            .unwrap(),
    );
    assert_eq!(sent["thinking"], json!({"type": "disabled"}));
}

/// Issue #641, i6: `off` means no reasoning field for cleanup's words, and the commands fallback
/// takes cleanup's fallback words: a Responses model with no effort list sends no `reasoning`
/// (Luna's first listed effort, `none`, is held by `reasoning_commands.rs`, AC-23).
#[tokio::test]
async fn i6_a_fallback_with_no_effort_list_sends_no_reasoning() {
    let call = json!({"status": "completed", "output": [{"type": "function_call", "id": "fc_1",
        "call_id": "call_1", "name": "add_tasks", "arguments": "{\"tasks\":[{\"title\":\"x\"}]}"}],
        "usage": {"input_tokens": 9, "output_tokens": 1}});
    let (spare, seen) = serve(
        models(),
        answer("200 OK", "application/json", &call.to_string()),
    )
    .await;
    let mut config = config(
        "groq",
        "openai/gpt-oss-20b",
        "low",
        "http://127.0.0.1:9/v1",
        "",
    );
    config.cleanup.fallback = Some(hyperme_core::config::FallbackChoice {
        provider: "openai".to_owned(),
        model: "gpt-typed-1".to_owned(),
    });
    config.providers.get_mut("openai").unwrap().endpoint = spare;
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let models = any::command_models(
        &config,
        &hyperme_core::config::automatic_commands(&config, &|_| false),
        &keys(),
        &cleanup,
    )
    .unwrap();
    let fallback = models.fallback.expect("the fallback is built");
    let registry = hyperme_core::commands::tools::ToolRegistry::built_in();
    let tools: Vec<_> = registry.get("add_tasks").into_iter().collect();
    fallback.call_tool("s", "u", &tools).await.unwrap();
    let sent = body(
        seen.lock()
            .unwrap()
            .iter()
            .find(|r| r.starts_with("POST"))
            .unwrap(),
    );
    assert_eq!(sent["model"], "gpt-typed-1");
    assert!(sent.get("reasoning").is_none(), "{sent}");
}

/// Issue #641, i8 (R-8): the key-down warm-up on Anthropic, `GET /v1/models`, sends the key as
/// `x-api-key` with the API version, and no `authorization` header.
#[tokio::test]
async fn i8_the_anthropic_warm_up_sends_x_api_key_and_no_authorization() {
    let (base, seen) = serve(models(), answer("200 OK", "text/event-stream", "")).await;
    let config = config("anthropic", "claude-haiku-5-5", "off", &base, "");
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    cleanup.warm().await.unwrap();
    let seen = seen.lock().unwrap();
    let warm = seen
        .iter()
        .find(|r| r.starts_with("GET /v1/models"))
        .expect("the warm-up asked for the models");
    let head = warm
        .split_once("\r\n\r\n")
        .map_or(warm.as_str(), |h| h.0)
        .to_lowercase();
    assert!(head.contains(&format!("x-api-key: {KEY}")), "{head}");
    assert!(head.contains("anthropic-version: "), "{head}");
    assert!(!head.contains("authorization:"), "{head}");
}

/// Issue #641, i3 (spec 151, R-25): a voice edit the output cap cut off, on each protocol, is an
/// error, so the engine keeps the selection instead of pasting half an edit.
#[tokio::test]
async fn i3_a_cut_off_edit_is_an_error_on_every_protocol() {
    for (provider, model, effort, path) in PROTOCOLS {
        let (base, _) = serve(
            models(),
            answer("200 OK", "text/event-stream", &cut_off(path)),
        )
        .await;
        let config = config(provider, model, effort, &base, "");
        let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
        let result = cleanup
            .edit("shorter", "A long text.", None, &mut |_| {})
            .await;
        assert!(result.is_err(), "{provider}: {result:?}");
        let mut text = String::new();
        let result = cleanup
            .clean("eh hello", None, &mut |p| text.push_str(p))
            .await;
        assert!(result.is_err(), "{provider}: {result:?}");
    }
}

/// "Half" streamed, then the answer cut off at the output cap, the way the API at `path` says so.
fn cut_off(path: &str) -> String {
    match path {
        "/v1/responses" => events(&[
            json!({"type": "response.output_text.delta", "delta": "Half"}),
            json!({"type": "response.incomplete", "response": {"status": "incomplete",
                "incomplete_details": {"reason": "max_output_tokens"}}}),
        ]),
        "/v1/messages" => events(&[
            json!({"type": "message_start", "message": {"usage": {"input_tokens": 9}}}),
            json!({"type": "content_block_start", "index": 0,
                "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0,
                "delta": {"type": "text_delta", "text": "Half"}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "message_delta", "delta": {"stop_reason": "max_tokens"},
                "usage": {"output_tokens": 8192}}),
            json!({"type": "message_stop"}),
        ]),
        _ => {
            events(&[
                json!({"choices": [{"index": 0, "delta": {"content": "Half"}}]}),
                json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "length"}]}),
            ]) + "data: [DONE]\n\n"
        }
    }
}

/// Issue #641, i3, with the reviews of PR 823: a cleanup or edit its provider stopped for another
/// reason than finishing (chat completions' `content_filter`, Messages' `refusal`) is an error
/// too, so the raw transcript is pasted instead of a part of the answer.
#[tokio::test]
async fn i3_a_filtered_cleanup_is_an_error() {
    let chat = events(&[
        json!({"choices": [{"index": 0, "delta": {"content": "Half"}}]}),
        json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "content_filter"}]}),
    ]) + "data: [DONE]\n\n";
    let messages = events(&[
        json!({"type": "message_start", "message": {"usage": {"input_tokens": 9}}}),
        json!({"type": "content_block_start", "index": 0,
            "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 0,
            "delta": {"type": "text_delta", "text": "Half"}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": "refusal"},
            "usage": {"output_tokens": 3}}),
        json!({"type": "message_stop"}),
    ]);
    for (provider, model, effort, stream) in [
        ("groq", "openai/gpt-oss-20b", "low", chat),
        ("anthropic", "claude-haiku-5-5", "off", messages),
    ] {
        let (base, _) = serve(models(), answer("200 OK", "text/event-stream", &stream)).await;
        let config = config(provider, model, effort, &base, "");
        let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
        let result = cleanup.clean("eh hello", None, &mut |_| {}).await;
        assert!(result.is_err(), "{provider}: {result:?}");
        let result = cleanup
            .edit("shorter", "A long text.", None, &mut |_| {})
            .await;
        assert!(result.is_err(), "{provider}: {result:?}");
    }
}

/// Issue #641, i3, from the verifier of PR 829: a chat-completions stream that closes with no
/// `finish_reason` and no `[DONE]` stopped before the end, so cleanup and an edit fail rather than
/// paste "Half" as a whole answer. With `[DONE]`, the documented end of the stream, an answer
/// with no `finish_reason` still counts as whole, so a loosely compatible server is not failed.
#[tokio::test]
async fn i3_a_chat_stream_that_closes_without_an_end_is_an_error() {
    let half = events(&[json!({"choices": [{"index": 0, "delta": {"content": "Half"}}]})]);
    let (base, _) = serve(models(), answer("200 OK", "text/event-stream", &half)).await;
    let config = self::config("groq", "openai/gpt-oss-20b", "low", &base, "");
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let result = cleanup.clean("eh hello", None, &mut |_| {}).await;
    assert!(result.is_err(), "{result:?}");
    let result = cleanup
        .edit("shorter", "A long text.", None, &mut |_| {})
        .await;
    assert!(result.is_err(), "{result:?}");

    let done = half + "data: [DONE]\n\n";
    let (base, _) = serve(models(), answer("200 OK", "text/event-stream", &done)).await;
    let config = self::config("groq", "openai/gpt-oss-20b", "low", &base, "");
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let mut text = String::new();
    cleanup
        .clean("eh hello", None, &mut |p| text.push_str(p))
        .await
        .unwrap();
    assert_eq!(text, "Half");

    // The second review of PR 829: a last line with no newline after it is still read, so a
    // server that ends on a bare `data: [DONE]` is not failed.
    let bare = events(&[json!({"choices": [{"index": 0, "delta": {"content": "Half"}}]})])
        + "data: [DONE]";
    let (base, _) = serve(models(), answer("200 OK", "text/event-stream", &bare)).await;
    let config = self::config("groq", "openai/gpt-oss-20b", "low", &base, "");
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let mut text = String::new();
    cleanup
        .clean("eh hello", None, &mut |p| text.push_str(p))
        .await
        .unwrap();
    assert_eq!(text, "Half");
}
