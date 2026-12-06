//! Soniox real-time speech (`soniox-rt`) against a local WebSocket server, so the real client
//! runs with no network and no key. Research track of 30 November 2026
//! (`docs/research/2026-11-30-speech-options.md`); AC-n are in the pull request.

mod common;

use std::path::Path;

use common::{Got, Reply, serve};
use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::traits::{ErrorKind, LiveSession, SpeechProvider};
use hyperme_providers::any::{self, AnySpeech};
use serde_json::{Value, json};

const KEY: &str = "not-a-real-key-for-tests";

/// The default config with Soniox speech at `endpoint`.
fn config(endpoint: &str) -> Config {
    let text = DEFAULT_CONFIG
        .replacen("provider = \"speechmatics\"", "provider = \"soniox\"", 1)
        .replacen(
            "model = \"melia-1\"",
            &format!("model = \"stt-rt-v6\"\nendpoint = \"{endpoint}\""),
            1,
        );
    Config::parse(&text, Path::new("config.toml")).unwrap()
}

fn speech(endpoint: &str) -> AnySpeech {
    let keys = MemorySecretStore::default();
    keys.set("soniox", KEY).unwrap();
    any::speech(&config(endpoint), &keys).unwrap()
}

fn tokens(list: &[(&str, &str)]) -> Value {
    let tokens: Vec<Value> = list
        .iter()
        .map(|(text, language)| json!({"text": text, "is_final": true, "language": language}))
        .collect();
    json!({"tokens": tokens})
}

/// AC-1: the key goes in the handshake's Bearer header, never in a message; the start request
/// names the model, raw PCM at 24 kHz and the dictionary as `context.terms`; audio goes out as
/// binary frames of at most 100 ms; `finalize` then the empty frame end the dictation, and the
/// text is the final tokens up to `<fin>`.
#[tokio::test]
async fn streams_audio_and_returns_the_final_tokens() {
    let (base, server) = serve(None, |got| match got {
        Got::Json(v) if v["type"] == "finalize" => vec![
            Reply::Json(json!({"tokens": [{"text": "Hol", "is_final": false}]})),
            Reply::Json(tokens(&[
                ("Hola", "es"),
                (" HyperMe", "es"),
                (".", "es"),
                ("<fin>", ""),
            ])),
        ],
        Got::Text(t) if t.is_empty() => {
            vec![Reply::Json(json!({"tokens": [], "finished": true}))]
        }
        _ => vec![],
    })
    .await;
    let speech = speech(&base);
    speech.set_terms(&["HyperMe".to_owned()]);
    let mut session = speech.open().await.unwrap();
    session.send_audio(&vec![3i16; 7200]).await.unwrap(); // 300 ms at 24 kHz.
    let transcript = session.finish().await.unwrap();
    assert_eq!(transcript.text, "Hola HyperMe.");
    assert_eq!(transcript.language.as_deref(), Some("es"));

    let seen = server.await.unwrap();
    assert_eq!(seen.auth, format!("Bearer {KEY}"));
    let Got::Json(start) = &seen.got[0] else {
        panic!("the start request comes first: {:?}", seen.got[0]);
    };
    assert_eq!(start["model"], "stt-rt-v6");
    assert_eq!(start["audio_format"], "pcm_s16le");
    assert_eq!(start["sample_rate"], 24000);
    assert_eq!(start["context"]["terms"], json!(["HyperMe"]));
    assert!(start.get("api_key").is_none());
    assert!(!start.to_string().contains(KEY));
    let frames = seen.binary_frames();
    assert_eq!(frames.len(), 3);
    assert!(frames.iter().all(|f| f.len() <= 2400 * 2));
    let tail: Vec<&Got> = seen.got.iter().skip(4).collect();
    assert_eq!(tail[0], &Got::Json(json!({"type": "finalize"})));
    assert_eq!(tail[1], &Got::Text(String::new()));
}

/// AC-2: a bad key, refused in an error frame after the handshake, is a key error that names
/// the provider and not the key.
#[tokio::test]
async fn an_unauthenticated_error_frame_is_a_key_error() {
    let (base, _server) = serve(None, |got| match got {
        Got::Json(v) if v["model"].is_string() => vec![
            Reply::Json(json!({"tokens": [], "error_code": 401,
                "error_type": "unauthenticated",
                "error_message": "Incorrect API key provided."})),
            Reply::Close(1000),
        ],
        _ => vec![],
    })
    .await;
    let mut session = speech(&base).open().await.unwrap();
    // The refusal arrives on the reader; the next call reports it.
    let mut error = None;
    for _ in 0..50 {
        if let Err(e) = session.send_audio(&[0i16; 480]).await {
            error = Some(e);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let error = error.expect("the refusal reaches send_audio");
    assert_eq!(error.kind, ErrorKind::Auth, "{}", error.message);
    assert!(error.message.starts_with("soniox"), "{}", error.message);
    assert!(!error.message.contains(KEY));
}

/// AC-2: too many streams at once is Busy, so the speech fallback can take over.
#[tokio::test]
async fn too_many_streams_is_busy() {
    let (base, _server) = serve(None, |got| match got {
        Got::Json(v) if v["type"] == "finalize" => vec![Reply::Json(
            json!({"tokens": [], "error_code": 429, "error_type": "limit_exceeded",
                "error_message": "max_concurrent_connections_reached"}),
        )],
        _ => vec![],
    })
    .await;
    let session = speech(&base).open().await.unwrap();
    let error = session.finish().await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Busy, "{}", error.message);
}

/// AC-3: `resolve` builds Soniox from the catalogue, with the Soniox key.
#[test]
fn resolve_builds_soniox_with_its_key() {
    let keys = MemorySecretStore::default();
    keys.set("groq", KEY).unwrap();
    let config = config("wss://stt-rt.soniox.com/transcribe-websocket");
    let missing = any::resolve(&config, &keys).unwrap_err();
    assert!(missing.message.contains("soniox"), "{}", missing.message);
    keys.set("soniox", KEY).unwrap();
    let providers = any::resolve(&config, &keys).unwrap();
    assert!(matches!(**providers.speech.main(), AnySpeech::Soniox(_)));
}
