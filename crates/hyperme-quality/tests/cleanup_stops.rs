//! Issue #641, i3: a cleanup its provider stopped before the end (cut off at the output cap,
//! stopped by a content filter or a refusal, or a stream that closed with no end) pastes the raw
//! transcript, through the app's own engine (`replay_raw`) and the real cleanup client of each
//! protocol, against a local server.
//! Part of the answer has already streamed each time: it is never pasted. No key is real and no
//! paid API is called.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::dictation::Settings;
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_providers::any::cleanup_with_fallback;
use hyperme_quality::replay::replay_raw;
use hyperme_quality::set::Sample;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const RAW: &str = "eh hello team this is a test";

fn events(events: &[Value]) -> String {
    events.iter().map(|e| format!("data: {e}\n\n")).collect()
}

/// Serves `body` as a stream to every request on loopback; returns the base URL.
async fn serve(body: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let body = body.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                let _ = stream.read(&mut buf).await;
                let reply = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\n\
                     connection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes()).await;
                let _ = stream.shutdown().await;
            });
        }
    });
    base
}

fn config(provider: &str, model: &str, effort: &str, base: &str) -> Config {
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
    Config::parse(&text, Path::new("config.toml")).unwrap()
}

fn messages(stop: &str) -> String {
    events(&[
        json!({"type": "message_start", "message": {"usage": {"input_tokens": 9}}}),
        json!({"type": "content_block_start", "index": 0,
            "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 0,
            "delta": {"type": "text_delta", "text": "Hello team, this"}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": stop},
            "usage": {"output_tokens": 4}}),
        json!({"type": "message_stop"}),
    ])
}

fn chat(finish: &str) -> String {
    events(&[
        json!({"choices": [{"index": 0, "delta": {"content": "Hello team, this"}}]}),
        json!({"choices": [{"index": 0, "delta": {}, "finish_reason": finish}]}),
    ]) + "data: [DONE]\n\n"
}

fn responses(reason: &str) -> String {
    events(&[
        json!({"type": "response.output_text.delta", "delta": "Hello team, this"}),
        json!({"type": "response.incomplete", "response": {"status": "incomplete",
            "incomplete_details": {"reason": reason}}}),
    ])
}

#[tokio::test]
async fn i3_a_stopped_cleanup_pastes_the_raw_transcript() {
    let cases = [
        ("groq", "openai/gpt-oss-20b", "low", chat("length"), true),
        (
            "groq",
            "openai/gpt-oss-20b",
            "low",
            chat("content_filter"),
            true,
        ),
        (
            "openai",
            "gpt-6-luna",
            "low",
            responses("max_output_tokens"),
            true,
        ),
        (
            "openai",
            "gpt-6-luna",
            "low",
            responses("content_filter"),
            true,
        ),
        (
            "anthropic",
            "claude-haiku-5-5",
            "off",
            messages("max_tokens"),
            true,
        ),
        (
            "anthropic",
            "claude-haiku-5-5",
            "off",
            messages("refusal"),
            true,
        ),
        // The verifier of PR 829: a chat stream that closes with no end reason and no `[DONE]`.
        (
            "groq",
            "openai/gpt-oss-20b",
            "low",
            events(&[json!({"choices": [{"index": 0, "delta": {"content": "Hello team, this"}}]})]),
            true,
        ),
        // Both reviews of PR 829: a whole answer through the same server and config is pasted, so
        // the stops above fail for their own reason and not because no request got through.
        ("groq", "openai/gpt-oss-20b", "low", chat("stop"), false),
    ];
    let keys = MemorySecretStore::default();
    for p in ["groq", "openai", "anthropic"] {
        keys.set(p, "not-a-real-key-for-tests").unwrap();
    }
    for (provider, model, effort, stream, stopped) in cases {
        let base = serve(stream).await;
        let config = config(provider, model, effort, &base);
        let cleanup = cleanup_with_fallback(&config, &keys).unwrap();
        let settings = Settings {
            min_hold: Duration::from_millis(300),
            max_length: Duration::from_secs(60),
            double_tap: Duration::from_millis(400),
            short_words: 3,
            cleanup_deadline: Duration::from_millis(1500),
            sounds: false,
            dictionary: Default::default(),
            prompt_cap: hyperme_core::dictionary::PROMPT_CAP,
        };
        let samples = [Sample {
            name: "en-01".to_owned(),
            pcm: vec![0; 24_000],
        }];
        let raw: BTreeMap<String, String> = [("en-01".to_owned(), RAW.to_owned())].into();
        let results = replay_raw(
            &cleanup,
            settings,
            &samples,
            &BTreeMap::new(),
            &raw,
            Duration::ZERO,
            |_| {},
        )
        .await;
        let pasted = results[0].outcome.as_ref().unwrap();
        if !stopped {
            assert!(!pasted.fallback, "{provider}: {pasted:?}");
            assert_eq!(pasted.text, "Hello team, this", "{provider}");
            continue;
        }
        assert!(pasted.fallback, "{provider}: {pasted:?}");
        assert!(
            !pasted.text.contains("Hello team, this"),
            "{provider}: {pasted:?}"
        );
        assert!(
            pasted.text.contains("hello team this is a test"),
            "{provider}: {pasted:?}"
        );
    }
}
