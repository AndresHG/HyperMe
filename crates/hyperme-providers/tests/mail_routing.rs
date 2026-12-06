//! Spec 381 slice 2, AC-18 (routing half; R-28, P-5): a request that holds mail goes only to the
//! answers provider, with the real client against two local OpenAI-compatible servers that
//! record requests. With a fallback provider set, none reaches it, also when the answers
//! provider fails. Synthetic mail only; no test calls a paid API or needs a key.

mod chat_server;

use std::path::Path;

use chat_server::*;
use hyperme_core::chat::Message;
use hyperme_core::config::{self, Config, DEFAULT_CONFIG, Role, Task};
use hyperme_core::mail::{self, MailParts};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::sync::ThreadMessage;
use hyperme_providers::any::{cleanup_with_fallback, task_model};

const KEY: &str = "not-a-real-key-for-tests";
const MARKER: &str = "zephyr-marker-1042";

/// Cleanup and answers both on `main` (the answers model shares the cleanup host there), and a
/// cleanup fallback `spare` at `spare`, with both switches on.
fn config(main: &str, spare: &str) -> Config {
    let base = DEFAULT_CONFIG
        .replace("v0_3 = false", "v0_3 = true")
        .replace(
            "provider = \"groq\"",
            &format!("provider = \"groq\"\nendpoint = \"{main}\""),
        );
    let text = format!(
        "{base}\n[providers.spare]\nname = \"Spare\"\nprotocol = \"openai-chat\"\n\
         endpoint = \"{spare}\"\nroles = [\"cleanup\"]\n"
    );
    let text = config::set_fallback(&text, Role::Cleanup, Some(("spare", "tiny"))).unwrap();
    Config::parse(&text, Path::new("config.toml")).unwrap()
}

fn keys() -> MemorySecretStore {
    let store = MemorySecretStore::default();
    for p in ["groq", "spare"] {
        store.set(p, KEY).unwrap();
    }
    store
}

fn request() -> Vec<Message> {
    let thread = [ThreadMessage {
        sender: "Alex Rivera <alex@example.test>".to_owned(),
        body: format!("Could you confirm the payment date? {MARKER}"),
        ..ThreadMessage::default()
    }];
    let wrapped = mail::wrap(&MailParts {
        messages: &thread,
        ..MailParts::default()
    });
    vec![
        Message::System(format!("Summarize the email. {}", wrapped.note)),
        Message::User(wrapped.mail.join("\n")),
    ]
}

fn chat_requests(seen: &std::sync::Mutex<Vec<String>>) -> Vec<String> {
    seen.lock()
        .unwrap()
        .iter()
        .filter(|r| !r.starts_with("GET /v1/models"))
        .cloned()
        .collect()
}

/// AC-18 (R-28): the answers provider answers the mail request; the fallback sees nothing.
#[tokio::test]
async fn ac18_a_mail_request_reaches_only_the_answers_provider() {
    let (main, main_seen) = serve(models(), streamed(&["Alex asks ", "for a date."])).await;
    let (spare, spare_seen) = serve(models(), streamed(&["never"])).await;
    let config = config(&main, &spare);
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    let model = task_model(&config, &config.task(Task::Email), &keys(), &cleanup).unwrap();
    let text = mail::ask(&model, &request()).await.unwrap();
    assert_eq!(text, "Alex asks for a date.");
    let sent = chat_requests(&main_seen);
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains(MARKER));
    assert!(
        !sent[0].contains("\"tools\""),
        "no tools offered: {}",
        sent[0]
    );
    assert!(chat_requests(&spare_seen).is_empty());
}

/// AC-18 (R-28, P-5): when the answers provider answers 500, the mail request fails with an
/// error that says no other provider was tried; it is sent once, and the fallback sees nothing.
/// AC-17 (R-30): the error body, which quotes the mail, stays out of the error.
#[tokio::test]
async fn ac18_a_failed_answers_provider_never_falls_back() {
    let (main, main_seen) = serve(
        models(),
        answer(
            "500 Internal Server Error",
            "text/plain",
            &format!("down, while reading: {MARKER}"),
        ),
    )
    .await;
    let (spare, spare_seen) = serve(models(), streamed(&["never"])).await;
    let config = config(&main, &spare);
    let cleanup = cleanup_with_fallback(&config, &keys()).unwrap();
    assert!(cleanup.fallback().is_some(), "a fallback is set");
    let model = task_model(&config, &config.task(Task::Email), &keys(), &cleanup).unwrap();
    let error = mail::ask(&model, &request()).await.unwrap_err();
    assert!(
        error.message.contains("no other provider was tried"),
        "{}",
        error.message
    );
    assert!(!error.message.contains(MARKER), "{}", error.message);
    assert_eq!(
        chat_requests(&main_seen).len(),
        1,
        "sent once, never retried"
    );
    assert!(chat_requests(&spare_seen).is_empty());
}
