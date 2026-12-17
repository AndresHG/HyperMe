//! Issue #1036: cleanup and commands survive a provider's rate limit or daily quota. A local
//! server answers as Groq does when a limit is reached: `429 Too Many Requests` with
//! `retry-after` in seconds (console.groq.com/docs/rate-limits, read 17 December 2026). The body
//! is a plausible one; Groq's page shows none.

mod chat_server;

use std::path::Path;
use std::time::{Duration, Instant};

use chat_server::*;
use hyperme_core::commands::keywords::KeywordTable;
use hyperme_core::commands::stages::{Context, Stages, Understood};
use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::config::{self, Config, DEFAULT_CONFIG, Role};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::traits::{CleanupProvider, ErrorKind};
use hyperme_providers::any::{cleanup_with_fallback, command_models};
use serde_json::json;

const KEY: &str = "not-a-real-key-for-tests";

/// Groq's answer when a limit is reached, with `retry-after` when `seconds` is given.
fn limited(seconds: Option<u64>) -> Answer {
    let body = r#"{"error":{"message":"Rate limit reached for model `openai/gpt-oss-20b` on requests per day (RPD): Limit 100, Used 100, Requested 1.","type":"requests","code":"rate_limit_exceeded"}}"#;
    let retry = seconds.map_or_else(String::new, |s| format!("retry-after: {s}\r\n"));
    Answer {
        delay: Duration::ZERO,
        response: format!(
            "HTTP/1.1 429 Too Many Requests\r\n{retry}content-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        ),
    }
}

/// The main cleanup and Commands models (Groq) at `main`; with `spare`, a fallback provider `spare` there.
fn config(main: &str, spare: Option<&str>) -> Config {
    // Cleanup and the default task model (the Commands model) both on `main`, as both are on
    // Groq's one endpoint by default: no request ever reaches a real provider.
    let base = DEFAULT_CONFIG.replace(
        "# endpoint = \"https://api.groq.com/openai/v1\"",
        &format!("endpoint = \"{main}\""),
    );
    assert_eq!(base.matches(main).count(), 2);
    let Some(spare) = spare else {
        return Config::parse(&base, Path::new("config.toml")).unwrap();
    };
    let text = format!(
        "{base}\n[providers.spare]\nname = \"Spare\"\nprotocol = \"openai-chat\"\n\
         endpoint = \"{spare}\"\nroles = [\"cleanup\"]\n"
    );
    let text = config::set_fallback(&text, Role::Cleanup, Some(("spare", "tiny"))).unwrap();
    Config::parse(&text, Path::new("config.toml")).unwrap()
}

fn keys() -> MemorySecretStore {
    let store = MemorySecretStore::default();
    store.set("groq", KEY).unwrap();
    store.set("spare", KEY).unwrap();
    store
}

/// Requests other than `GET /models` the server saw.
fn chats(seen: &std::sync::Mutex<Vec<String>>) -> usize {
    seen.lock()
        .unwrap()
        .iter()
        .filter(|r| !r.starts_with("GET /v1/models"))
        .count()
}

/// AC-1: a 429 from the main cleanup provider is cleaned by the fallback, well inside the
/// dictation's cleanup deadline, and the fallback is reported for the pill's "via".
#[tokio::test]
async fn ac1_a_429_is_cleaned_by_the_fallback_inside_the_deadline() {
    let (main, _) = serve(models(), limited(Some(60))).await;
    let (spare, _) = serve(models(), streamed(&["Hello ", "there."])).await;
    let config = config(&main, Some(&spare));
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let started = Instant::now();
    let mut text = String::new();
    cleanup
        .clean("hello there", None, &mut |p| text.push_str(p))
        .await
        .unwrap();
    assert_eq!(text, "Hello there.");
    assert_eq!(cleanup.fallback_used().unwrap().provider, "spare");
    assert!(started.elapsed() < Duration::from_millis(config.cleanup.deadline_ms));
}

/// AC-2: after a 429 with `retry-after`, later dictations go straight to the fallback: the main
/// provider gets no request until the wait is over.
#[tokio::test]
async fn ac2_while_the_limit_lasts_the_main_provider_is_not_asked() {
    let (main, main_seen) = serve(models(), limited(Some(60))).await;
    let (spare, _) = serve(models(), streamed(&["Fine."])).await;
    let cleanup = cleanup_with_fallback(&config(&main, Some(&spare)), &keys()).unwrap();
    for _ in 0..3 {
        let mut text = String::new();
        cleanup
            .clean("fine", None, &mut |p| text.push_str(p))
            .await
            .unwrap();
        assert_eq!(text, "Fine.");
        assert!(cleanup.fallback_used().is_some());
    }
    assert_eq!(chats(&main_seen), 1, "one 429, then no more requests");
}

/// AC-2: once `retry-after` has passed, the main provider is asked again and answers.
#[tokio::test]
async fn ac2_after_the_wait_the_main_provider_is_asked_again() {
    let (main, main_seen) =
        serve_in_turn(models(), vec![limited(Some(1)), streamed(&["Main."])]).await;
    let (spare, _) = serve(models(), streamed(&["Spare."])).await;
    let cleanup = cleanup_with_fallback(&config(&main, Some(&spare)), &keys()).unwrap();
    cleanup.clean("one", None, &mut |_| {}).await.unwrap();
    cleanup.clean("two", None, &mut |_| {}).await.unwrap();
    assert_eq!(chats(&main_seen), 1, "still waiting");
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let mut text = String::new();
    cleanup
        .clean("three", None, &mut |p| text.push_str(p))
        .await
        .unwrap();
    assert_eq!(text, "Main.");
    assert!(cleanup.fallback_used().is_none());
    assert_eq!(chats(&main_seen), 2);
}

/// AC-2: a 429 without `retry-after` sets no wait: no guessed pause, each dictation asks.
#[tokio::test]
async fn ac2_without_retry_after_each_dictation_asks_the_main_provider() {
    let (main, main_seen) = serve(models(), limited(None)).await;
    let (spare, _) = serve(models(), streamed(&["Fine."])).await;
    let cleanup = cleanup_with_fallback(&config(&main, Some(&spare)), &keys()).unwrap();
    cleanup.clean("one", None, &mut |_| {}).await.unwrap();
    cleanup.clean("two", None, &mut |_| {}).await.unwrap();
    assert_eq!(chats(&main_seen), 2);
}

/// AC-3 (provider side) and AC-5: with no fallback, a 429 is a `Limited` error naming the
/// provider and the limit in words (the first with its status, as spec 560 AC-4 asks), and while the limit lasts the next one comes back at once, with no
/// request.
#[tokio::test]
async fn ac5_with_no_fallback_the_error_says_the_limit_is_reached() {
    let (main, main_seen) = serve(models(), limited(Some(60))).await;
    let cleanup = cleanup_with_fallback(&config(&main, None), &keys()).unwrap();
    assert!(cleanup.fallback().is_none());
    for _ in 0..2 {
        let error = cleanup.clean("hello", None, &mut |_| {}).await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Limited);
        assert!(error.message.starts_with("groq:"), "{}", error.message);
        assert!(error.message.contains("limit"), "{}", error.message);
        assert!(
            error
                .message
                .contains("rate limit or quota for openai/gpt-oss-20b is reached"),
            "{}",
            error.message
        );
        assert!(!error.message.contains(KEY));
    }
    assert_eq!(chats(&main_seen), 1);
}

fn context() -> Context {
    Context {
        now: time::macros::datetime!(2026-12-17 09:00),
        rules: hyperme_core::tasks::DayRules::default(),
        time_zone: "Europe/Madrid".to_owned(),
        app: Some("Notes".to_owned()),
        dictionary: String::new(),
        selection: None,
    }
}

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

/// AC-4, stage 2: a 429 from the classifier (the cleanup model) is answered by the cleanup
/// fallback, where before it failed the command at once.
#[tokio::test]
async fn ac4_the_classifier_falls_back_on_a_429() {
    let (main, main_seen) = serve(models(), limited(Some(60))).await;
    let (spare, spare_seen) = serve(models(), text("dictation")).await;
    let config = config(&main, Some(&spare));
    let keys = keys();
    let cleanup = cleanup_with_fallback(&config, &keys).unwrap();
    let m = command_models(&config, &keys, &cleanup).unwrap();
    let (registry, table) = (
        ToolRegistry::built_in(),
        KeywordTable::new(&config.commands.keywords),
    );
    let stages = Stages {
        registry: &registry,
        table: &table,
        classifier: &m.classifier,
        fields: &m.fields,
        fallback: m.fallback.as_ref(),
        deadline: Duration::from_secs(4),
    };
    let understood = stages
        .understand("the weather looks nice this morning", &context())
        .await;
    assert!(matches!(understood, Understood::Paste), "{understood:?}");
    assert_eq!(chats(&main_seen), 1);
    assert_eq!(chats(&spare_seen), 1);
}

/// AC-4, stage 3: a 429 from the Commands model goes to the fallback, and while the limit lasts
/// the next command sends the limited model nothing.
#[tokio::test]
async fn ac4_stage_three_skips_the_limited_model() {
    let (main, main_seen) = serve(models(), limited(Some(60))).await;
    let (spare, _) = serve(
        models(),
        tool_call("add_tasks", r#"{"tasks":[{"title":"Call the dentist"}]}"#),
    )
    .await;
    let config = config(&main, Some(&spare));
    let keys = keys();
    let cleanup = cleanup_with_fallback(&config, &keys).unwrap();
    let m = command_models(&config, &keys, &cleanup).unwrap();
    let (registry, table) = (
        ToolRegistry::built_in(),
        KeywordTable::new(&config.commands.keywords),
    );
    let stages = Stages {
        registry: &registry,
        table: &table,
        classifier: &m.classifier,
        fields: &m.fields,
        fallback: m.fallback.as_ref(),
        deadline: Duration::from_secs(4),
    };
    for _ in 0..2 {
        let understood = stages
            .understand("remind me to call the dentist", &context())
            .await;
        assert!(
            matches!(
                understood,
                Understood::Call {
                    by_fallback: true,
                    ..
                }
            ),
            "{understood:?}"
        );
    }
    assert_eq!(chats(&main_seen), 1);
}

/// AC-4: the classifier shares cleanup's host, so a 429 that cleanup met stops the classifier's
/// request too: the command is classified by the fallback, and the limited model gets nothing.
#[tokio::test]
async fn ac4_a_limit_met_by_cleanup_holds_for_the_classifier() {
    let (main, main_seen) = serve(models(), limited(Some(60))).await;
    let (spare, _) = serve_in_turn(models(), vec![streamed(&["Hi."]), text("dictation")]).await;
    let config = config(&main, Some(&spare));
    let keys = keys();
    let cleanup = cleanup_with_fallback(&config, &keys).unwrap();
    cleanup.clean("hi", None, &mut |_| {}).await.unwrap();
    let m = command_models(&config, &keys, &cleanup).unwrap();
    let (registry, table) = (
        ToolRegistry::built_in(),
        KeywordTable::new(&config.commands.keywords),
    );
    let stages = Stages {
        registry: &registry,
        table: &table,
        classifier: &m.classifier,
        fields: &m.fields,
        fallback: m.fallback.as_ref(),
        deadline: Duration::from_secs(4),
    };
    let understood = stages
        .understand("the weather looks nice this morning", &context())
        .await;
    assert!(matches!(understood, Understood::Paste), "{understood:?}");
    assert_eq!(chats(&main_seen), 1, "only cleanup's 429");
}

/// The critic's case: `retry-after` as a decimal is a wait; zero, a date or junk is none.
#[tokio::test]
async fn retry_after_takes_seconds_only() {
    for (value, waits) in [
        ("1.5", true),
        ("0", false),
        ("Wed, 17 Dec 2026 10:00:00 GMT", false),
        ("soon", false),
    ] {
        let mut reply = limited(None);
        reply.response =
            reply
                .response
                .replacen("\r\n", &format!("\r\nretry-after: {value}\r\n"), 1);
        let (main, main_seen) = serve(models(), reply).await;
        let cleanup = cleanup_with_fallback(&config(&main, None), &keys()).unwrap();
        for _ in 0..2 {
            let _ = cleanup.clean("hello", None, &mut |_| {}).await;
        }
        assert_eq!(chats(&main_seen), if waits { 1 } else { 2 }, "{value}");
    }
}
