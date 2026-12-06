//! AssemblyAI streaming speech (`assemblyai-rt`) against a local WebSocket server, so the real
//! client runs with no network and no key. Research track of 30 November 2026
//! (`docs/research/2026-11-30-speech-options.md`); AC-n are in the pull request.

mod common;

use std::path::Path;

use common::{Got, Reply, serve_greeting};
use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::secrets::{MemorySecretStore, SecretStore};
use hyperme_core::traits::{ErrorKind, LiveSession, SpeechProvider};
use hyperme_providers::any::{self, AnySpeech};
use serde_json::{Value, json};

const KEY: &str = "not-a-real-key-for-tests";
const MODEL: &str = "assemblyai-stt-3-7-realtime";

/// The default config with AssemblyAI speech at `endpoint`.
fn config(endpoint: &str) -> Config {
    let text = DEFAULT_CONFIG
        .replacen(
            "provider = \"speechmatics\"",
            "provider = \"assemblyai\"",
            1,
        )
        .replacen(
            "model = \"melia-1\"",
            &format!("model = \"{MODEL}\"\nendpoint = \"{endpoint}\""),
            1,
        );
    Config::parse(&text, Path::new("config.toml")).unwrap()
}

fn speech(endpoint: &str) -> AnySpeech {
    let keys = MemorySecretStore::default();
    keys.set("assemblyai", KEY).unwrap();
    any::speech(&config(endpoint), &keys).unwrap()
}

fn begin(model: &str) -> Reply {
    Reply::Json(json!({"type": "Begin", "id": "test", "expires_at": 0,
        "configuration": {"model": model}}))
}

fn turn(order: u64, text: &str, end: bool) -> Reply {
    Reply::Json(
        json!({"type": "Turn", "turn_order": order, "end_of_turn": end,
        "turn_is_formatted": end, "transcript": text, "language_code": "en"}),
    )
}

fn typed(got: &Got, kind: &str) -> bool {
    matches!(got, Got::Json(v) if v["type"] == kind)
}

/// AC-4: the bare key in the Authorization header; model, PCM at 24 kHz, language detection
/// and the dictionary as keyterms in the query; audio in chunks of 50 to 100 ms, the last one
/// padded to 20 ms; `ForceEndpoint` then `Terminate`, and the text is every ended turn, in
/// order, at `Termination`.
#[tokio::test]
async fn streams_audio_and_joins_the_turns_at_termination() {
    let (base, server) = serve_greeting(None, vec![begin(MODEL)], |got| {
        if typed(got, "ForceEndpoint") {
            vec![turn(1, "Ship it on Friday.", true)]
        } else if typed(got, "Terminate") {
            vec![
                turn(2, "", true),
                Reply::Json(json!({"type": "Termination", "audio_duration_seconds": 1})),
            ]
        } else {
            vec![]
        }
    })
    .await;
    let speech = speech(&base);
    speech.set_terms(&["HyperMe".to_owned(), "Soniox".to_owned()]);
    let mut session = speech.open().await.unwrap();
    // 20 ms frames, as the microphone sends them: 7 frames is 140 ms.
    for _ in 0..7 {
        session.send_audio(&[5i16; 480]).await.unwrap();
    }
    let transcript = session.finish().await.unwrap();
    assert_eq!(transcript.text, "Ship it on Friday.");
    assert_eq!(transcript.language.as_deref(), Some("en"));

    let seen = server.await.unwrap();
    assert_eq!(seen.auth, KEY, "the bare key, no Bearer");
    let query: Vec<(String, String)> = url_pairs(&seen.uri);
    let get = |k: &str| query.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    assert_eq!(get("speech_model").as_deref(), Some(MODEL));
    assert_eq!(get("encoding").as_deref(), Some("pcm_s16le"));
    assert_eq!(get("sample_rate").as_deref(), Some("24000"));
    assert_eq!(get("language_detection").as_deref(), Some("true"));
    let terms: Value = serde_json::from_str(&get("keyterms_prompt").unwrap()).unwrap();
    assert_eq!(terms, json!(["HyperMe", "Soniox"]));
    assert!(!seen.uri.contains(KEY));

    let frames = seen.binary_frames();
    let ms: Vec<usize> = frames.iter().map(|f| f.len() / 2 / 24).collect();
    // 60 ms once 50 ms is waiting, 60 ms again, then the last 20 ms on release.
    assert_eq!(ms, vec![60, 60, 20]);
    assert!(ms.iter().all(|&m| (20..=100).contains(&m)));
    let messages: Vec<&Got> = seen
        .got
        .iter()
        .filter(|g| matches!(g, Got::Json(_)))
        .collect();
    assert!(typed(messages[0], "ForceEndpoint"));
    assert!(typed(messages[1], "Terminate"));
}

fn url_pairs(uri: &str) -> Vec<(String, String)> {
    let url = reqwest::Url::parse(&format!("ws://localhost{uri}")).unwrap();
    url.query_pairs().into_owned().collect()
}

/// AC-4: earlier turns, ended by pauses, stay in the text.
#[tokio::test]
async fn turns_ended_by_pauses_are_kept() {
    let (base, _server) = serve_greeting(
        None,
        vec![
            begin(MODEL),
            turn(0, "First.", false),
            turn(0, "First.", true),
        ],
        |got| {
            if typed(got, "Terminate") {
                vec![
                    turn(1, "Second.", true),
                    Reply::Json(json!({"type": "Termination"})),
                ]
            } else {
                vec![]
            }
        },
    )
    .await;
    let session = speech(&base).open().await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(session.finish().await.unwrap().text, "First. Second.");
}

/// AC-5: a bad key closes with 1008 before `Begin`: a key error that names the provider and
/// not the key; too many sessions is Busy.
#[tokio::test]
async fn refusals_at_the_start_are_key_and_busy_errors() {
    let (base, _server) = serve_greeting(
        None,
        vec![Reply::CloseWith(
            1008,
            "Unauthorized Connection: Invalid API key",
        )],
        |_| vec![],
    )
    .await;
    let error = speech(&base).open().await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Auth, "{}", error.message);
    assert!(error.message.starts_with("assemblyai"), "{}", error.message);
    assert!(!error.message.contains(KEY));

    let (base, _server) = serve_greeting(
        None,
        vec![Reply::CloseWith(1008, "Too many concurrent sessions")],
        |_| vec![],
    )
    .await;
    let error = speech(&base).open().await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Busy, "{}", error.message);
}

/// AC-5: unknown parameters are ignored there, so a session running another model is refused
/// rather than benchmarked under the wrong name.
#[tokio::test]
async fn a_session_on_another_model_is_refused() {
    let (base, _server) = serve_greeting(None, vec![begin("universal-3-6-pro")], |_| vec![]).await;
    let error = speech(&base).open().await.unwrap_err();
    assert!(
        error.message.contains("universal-3-6-pro"),
        "{}",
        error.message
    );
}

/// AC-5: an `Error` message during the dictation fails it with AssemblyAI's own words.
#[tokio::test]
async fn an_error_message_fails_the_dictation() {
    let (base, _server) = serve_greeting(None, vec![begin(MODEL)], |got| {
        if typed(got, "ForceEndpoint") {
            vec![
                Reply::Json(json!({"type": "Error", "error_code": 3005,
                    "error": "Session Cancelled: An error occurred"})),
                Reply::CloseWith(3005, "Session Cancelled"),
            ]
        } else {
            vec![]
        }
    })
    .await;
    let session = speech(&base).open().await.unwrap();
    let error = session.finish().await.unwrap_err();
    assert!(error.message.contains("3005"), "{}", error.message);
}

/// AC-3: `resolve` builds AssemblyAI from the catalogue, with the AssemblyAI key.
#[test]
fn resolve_builds_assemblyai_with_its_key() {
    let keys = MemorySecretStore::default();
    keys.set("groq", KEY).unwrap();
    let config = config("wss://streaming.eu.assemblyai.com/v3/ws");
    assert!(any::resolve(&config, &keys).is_err());
    keys.set("assemblyai", KEY).unwrap();
    let providers = any::resolve(&config, &keys).unwrap();
    assert!(matches!(
        **providers.speech.main(),
        AnySpeech::AssemblyAi(_)
    ));
}
