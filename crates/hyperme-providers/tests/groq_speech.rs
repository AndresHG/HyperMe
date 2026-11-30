//! Groq's Whisper as one upload on key release (`openai-transcribe`) against a local HTTP
//! server, so the real client runs with no network and no key. Research track of
//! 30 November 2026 (`docs/research/2026-11-30-speech-options.md`); AC-n are in the pull
//! request.

mod chat_server;

use std::path::Path;

use chat_server::{answer, models, serve};
use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::traits::{ErrorKind, LiveSession, SpeechProvider};
use hyperme_providers::any::{self, AnySpeech};

const KEY: &str = "not-a-real-key-for-tests";

/// The default config with Groq speech at `endpoint`.
fn config(endpoint: &str) -> Config {
    let text = DEFAULT_CONFIG
        .replacen(
            "provider = \"speechmatics\"",
            "provider = \"groq-speech\"",
            1,
        )
        .replacen(
            "model = \"melia-1\"",
            &format!("model = \"whisper-large-v3-turbo\"\nendpoint = \"{endpoint}\""),
            1,
        );
    Config::parse(&text, Path::new("config.toml")).unwrap()
}

/// D-2: Groq speech uses the Groq key the cleanup uses.
fn speech(endpoint: &str) -> AnySpeech {
    let keys = MemorySecretStore::default();
    keys.set("groq", KEY).unwrap();
    any::speech(&config(endpoint), &keys).unwrap()
}

/// AC-6: nothing goes out until the release; then one multipart POST to
/// `/audio/transcriptions` with the Bearer key, the model, `verbose_json`, the dictionary as
/// the prompt and the audio as a 24 kHz WAV; the answer's text and language come back.
#[tokio::test]
async fn uploads_the_dictation_on_release() {
    let (base, requests) = serve(
        models(),
        answer(
            "200 OK",
            "application/json",
            r#"{"text":" Hola HyperMe. ","language":"spanish","x_groq":{"id":"req"}}"#,
        ),
    )
    .await;
    let speech = speech(&base);
    speech.set_terms(&["HyperMe".to_owned()]);
    let mut session = speech.open().await.unwrap();
    session.send_audio(&[9i16; 4800]).await.unwrap();
    session.send_audio(&[9i16; 2400]).await.unwrap();
    assert!(
        requests.lock().unwrap().is_empty(),
        "nothing before release"
    );
    let transcript = session.finish().await.unwrap();
    assert_eq!(transcript.text, "Hola HyperMe.");
    assert_eq!(transcript.language.as_deref(), Some("es"));

    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert!(
        request.starts_with("POST /v1/audio/transcriptions"),
        "{request}"
    );
    assert!(
        request
            .to_lowercase()
            .contains(&format!("authorization: bearer {KEY}"))
    );
    for field in [
        "name=\"model\"\r\n\r\nwhisper-large-v3-turbo\r\n",
        "name=\"response_format\"\r\n\r\nverbose_json\r\n",
        "name=\"prompt\"\r\n\r\nNames: HyperMe.\r\n",
        "filename=\"dictation.wav\"",
        "Content-Type: audio/wav",
    ] {
        assert!(request.contains(field), "missing {field}");
    }
    assert!(!request.contains("name=\"language\""), "R-10: no language");
    // 7200 samples of 16-bit audio after the 44-byte header.
    assert!(request.contains("RIFF") && request.contains("WAVEfmt "));
}

/// AC-6: an empty dictation sends nothing (Groq bills at least 10 s a request).
#[tokio::test]
async fn no_audio_sends_no_request() {
    let (base, requests) = serve(models(), answer("500 Error", "text/plain", "")).await;
    let session = speech(&base).open().await.unwrap();
    assert_eq!(session.finish().await.unwrap().text, "");
    assert!(requests.lock().unwrap().is_empty());
}

/// AC-6: a 401 is a key error without the answer's body, which can echo part of the key; a
/// 429 is Busy; other refusals give the status and Groq's message.
#[tokio::test]
async fn refusals_name_the_provider_and_not_the_key() {
    let body = format!(r#"{{"error":{{"message":"Invalid API Key {KEY}"}}}}"#);
    let (base, _) = serve(
        models(),
        answer("401 Unauthorized", "application/json", &body),
    )
    .await;
    let mut session = speech(&base).open().await.unwrap();
    session.send_audio(&[1i16; 480]).await.unwrap();
    let error = session.finish().await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Auth, "{}", error.message);
    assert!(
        error.message.starts_with("groq-speech"),
        "{}",
        error.message
    );
    assert!(!error.message.contains(KEY));

    let (base, _) = serve(
        models(),
        answer(
            "429 Too Many Requests",
            "application/json",
            r#"{"error":{"message":"Rate limit reached"}}"#,
        ),
    )
    .await;
    let mut session = speech(&base).open().await.unwrap();
    session.send_audio(&[1i16; 480]).await.unwrap();
    let error = session.finish().await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Busy, "{}", error.message);
    assert!(error.message.contains("429"), "{}", error.message);
}

/// AC-3: `resolve` builds Groq speech from the catalogue with the one Groq key.
#[test]
fn resolve_builds_groq_speech_with_the_groq_key() {
    let keys = MemorySecretStore::default();
    let config = config("https://api.groq.com/openai/v1");
    assert!(any::resolve(&config, &keys).is_err());
    keys.set("groq", KEY).unwrap();
    let providers = any::resolve(&config, &keys).unwrap();
    assert!(matches!(**providers.speech.main(), AnySpeech::Upload(_)));
    assert_eq!(config.key_account("groq-speech"), "groq");
}

/// AC-6 (review): a dictation past Groq's 25 MB limit fails at once with a clear reason,
/// without uploading.
#[tokio::test]
async fn a_dictation_past_the_size_limit_is_not_uploaded() {
    let (base, requests) = serve(models(), answer("200 OK", "application/json", "{}")).await;
    let mut session = speech(&base).open().await.unwrap();
    // Nine minutes at 24 kHz.
    session
        .send_audio(&vec![0i16; 9 * 60 * 24_000])
        .await
        .unwrap();
    let error = session.finish().await.unwrap_err();
    assert!(error.message.contains("too long"), "{}", error.message);
    assert!(requests.lock().unwrap().is_empty());
}
