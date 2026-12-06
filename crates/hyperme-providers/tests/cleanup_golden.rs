//! Spec 560, AC-5 (R-24, R-35): for every catalogue provider that can clean, the cleanup and
//! voice-edit requests stay byte for byte what they were before the provider layer, including
//! on `openai` and `anthropic` through `/chat/completions`. The expected requests live in
//! `tests/golden/cleanup/`, captured from the code before spec 560; run with
//! `HYPERME_BLESS=1` only when a change to these requests is intended and reviewed.
//!
//! Against a local fake server only: no key is real and no paid API is called.

mod chat_server;

use std::path::{Path, PathBuf};

use chat_server::*;
use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::traits::{CleanupProvider, TextEditor};
use hyperme_providers::any;

const KEY: &str = "not-a-real-key-for-tests";

/// Each catalogue provider that can clean, with one of its models and an effort its cleanup
/// menu offers today.
const PROVIDERS: &[(&str, &str, &str)] = &[
    ("groq", "openai/gpt-oss-20b", "low"),
    ("openai", "gpt-6-luna", "low"),
    ("anthropic", "claude-haiku-5-5", "off"),
    ("openrouter", "openai/gpt-6-luna", "none"),
    ("gemini", "gemini-3.5-flash-lite", "off"),
    ("local", "llama3.2", "off"),
];

/// The default config with `[cleanup]` on `provider`, `model` and `effort`, at `base`.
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

fn golden(provider: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/cleanup")
        .join(format!("{provider}.txt"))
}

/// AC-5: the cleanup and the voice edit on each provider send exactly the golden requests.
#[tokio::test]
async fn ac5_cleanup_and_edit_requests_are_unchanged_for_every_provider() {
    for &(provider, model, effort) in PROVIDERS {
        let (base, seen) = serve(models(), streamed(&["Done."])).await;
        let config = config(provider, model, effort, &base);
        let keys = MemorySecretStore::default();
        if config.provider(provider).unwrap().key_required {
            keys.set(config.key_account(provider), KEY).unwrap();
        }
        let cleanup = any::cleanup(&config, &keys)
            .unwrap()
            .with_dictionary("\n\nThe speaker's terms: HyperMe, Speechmatics.");
        cleanup
            .clean("eh hello team see you tomorrow", Some("Slack"), &mut |_| {})
            .await
            .unwrap();
        cleanup
            .edit(
                "make it shorter",
                "A long sentence here.",
                Some("Mail"),
                &mut |_| {},
            )
            .await
            .unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 2, "{provider}: {seen:?}");
        let got = format!(
            "# cleanup\n{}\n# edit\n{}",
            canonical(&seen[0]),
            canonical(&seen[1])
        );
        let path = golden(provider);
        if std::env::var_os("HYPERME_BLESS").is_some() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &got).unwrap();
        }
        let want =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(got, want, "{provider}: the request changed");
    }
}
