//! AssemblyAI streaming speech (`assemblyai-rt`, issue #1043) against a local WebSocket server,
//! so the real client runs with no network and no key (AC-6). Ported from the closed PR 376.

mod common;

use std::path::Path;

use common::{Got, Reply, serve_greeting};
use hyperme_core::config::{Config, DEFAULT_CONFIG};
use hyperme_core::dictionary::{Dictionary, live};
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

fn keys() -> MemorySecretStore {
    let keys = MemorySecretStore::default();
    keys.set("assemblyai", KEY).unwrap();
    keys.set("groq", KEY).unwrap();
    keys
}

fn speech(endpoint: &str) -> AnySpeech {
    any::speech(&config(endpoint), &keys()).unwrap()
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

fn query(uri: &str) -> Vec<(String, String)> {
    let url = reqwest::Url::parse(&format!("ws://localhost{uri}")).unwrap();
    url.query_pairs().into_owned().collect()
}

fn get(pairs: &[(String, String)], key: &str) -> Option<String> {
    pairs.iter().find(|(n, _)| n == key).map(|(_, v)| v.clone())
}

/// AC-2, AC-3, AC-7: through the stack the app builds (`resolve`, then `with_dictionary`, a
/// fallback over a shared provider), the bare key goes in the Authorization header; the model,
/// PCM at 24 kHz, language detection and the dictionary's written forms, the name first, go in
/// the query, with no `language_codes`; audio goes in chunks of 50 to 100 ms, the last one
/// padded to 20 ms; `ForceEndpoint` then `Terminate`; the text is every turn at `Termination`.
#[tokio::test]
async fn streams_audio_with_the_dictionary_and_joins_the_turns_at_termination() {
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
    let config = config(&base);
    let dictionary = live(&Dictionary::parse("Zentrix: sun trix"));
    let providers = any::with_dictionary(any::resolve(&config, &keys()).unwrap(), &dictionary, 40);
    let mut session = providers.speech.open().await.unwrap();
    // 20 ms frames, as the microphone sends them: 7 frames is 140 ms.
    for _ in 0..7 {
        session.send_audio(&[5i16; 480]).await.unwrap();
    }
    let transcript = session.finish().await.unwrap();
    assert_eq!(transcript.text, "Ship it on Friday.");
    assert_eq!(transcript.language.as_deref(), Some("en"));

    let seen = server.await.unwrap();
    assert_eq!(seen.auth, KEY, "the bare key, no Bearer");
    let pairs = query(&seen.uri);
    assert_eq!(get(&pairs, "speech_model").as_deref(), Some(MODEL));
    assert_eq!(get(&pairs, "encoding").as_deref(), Some("pcm_s16le"));
    assert_eq!(get(&pairs, "sample_rate").as_deref(), Some("24000"));
    assert_eq!(get(&pairs, "language_detection").as_deref(), Some("true"));
    assert_eq!(get(&pairs, "language_codes"), None);
    let terms: Value = serde_json::from_str(&get(&pairs, "keyterms_prompt").unwrap()).unwrap();
    assert_eq!(terms, json!(["Hyper", "Zentrix"]));
    assert!(!seen.uri.contains(KEY));

    let ms: Vec<usize> = seen
        .binary_frames()
        .iter()
        .map(|f| f.len() / 2 / 24)
        .collect();
    // 60 ms once 50 ms is waiting, 60 ms again, then the last 20 ms on release.
    assert_eq!(ms, vec![60, 60, 20]);
    let messages: Vec<&Got> = seen
        .got
        .iter()
        .filter(|g| matches!(g, Got::Json(_)))
        .collect();
    assert!(typed(messages[0], "ForceEndpoint"));
    assert!(typed(messages[1], "Terminate"));
}

/// AC-7: Speechmatics takes no word list on melia-1 (issue 1021): the terms are ignored there,
/// and the same call on the provider the app builds does not fail.
#[test]
fn speechmatics_ignores_the_terms() {
    let config = Config::parse(DEFAULT_CONFIG, Path::new("config.toml")).unwrap();
    let speech = any::speech(&config, &{
        let keys = MemorySecretStore::default();
        keys.set("speechmatics", KEY).unwrap();
        keys
    })
    .unwrap();
    assert!(matches!(speech, AnySpeech::Speechmatics(_)));
    speech.set_terms(&["Hyper".to_owned()]);
}

/// AC-2: earlier turns, ended by pauses, stay in the text; a turn's formatted message arriving
/// late, after the next turn's partial, neither drops the next turn nor answers early.
#[tokio::test]
async fn turns_ended_by_pauses_are_kept_whatever_order_they_arrive_in() {
    let (base, _server) = serve_greeting(
        None,
        vec![
            begin(MODEL),
            turn(0, "first", false),
            Reply::Json(json!({"type": "Turn", "turn_order": 0, "end_of_turn": true,
                "turn_is_formatted": false, "transcript": "first"})),
            turn(1, "and then", false),
        ],
        |got| {
            if typed(got, "ForceEndpoint") {
                // Turn 0's formatted end comes late, after the release.
                vec![turn(0, "First.", true)]
            } else if typed(got, "Terminate") {
                vec![
                    turn(1, "And then the rest.", true),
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
    assert_eq!(
        session.finish().await.unwrap().text,
        "First. And then the rest."
    );
}

/// AC-4: the key, sessions and credit refusals, whether AssemblyAI says so in an `Error`
/// message or only in the close: each names the provider, never the key, and reads as the
/// notice Speechmatics' would.
#[tokio::test]
async fn refusals_read_as_key_busy_and_credit_errors() {
    for (reason, kind, words) in [
        (
            "Unauthorized Connection: Invalid API key",
            ErrorKind::Auth,
            "the key was rejected",
        ),
        (
            "Unauthorized Connection: API key is disabled",
            ErrorKind::Auth,
            "the key was rejected",
        ),
        (
            "Unauthorized Connection: Too many concurrent sessions",
            ErrorKind::Busy,
            "too many new sessions this minute",
        ),
        (
            "Unauthorized Connection: Insufficient funds",
            ErrorKind::Other,
            "out of credit",
        ),
    ] {
        for with_message in [false, true] {
            let mut greeting = Vec::new();
            if with_message {
                greeting.push(Reply::Json(
                    json!({"type": "Error", "error_code": 1008, "error": reason}),
                ));
            }
            greeting.push(Reply::CloseWith(1008, reason));
            let (base, _server) = serve_greeting(None, greeting, |_| vec![]).await;
            let error = speech(&base).open().await.unwrap_err();
            assert_eq!(error.kind, kind, "{reason}: {}", error.message);
            assert!(error.message.contains(words), "{}", error.message);
            assert!(!error.message.contains(KEY));
        }
    }
}

/// AC-2: unknown parameters are ignored there, so a session running another model is refused.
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

/// AC-4: an `Error` message during the dictation fails it with AssemblyAI's own words.
#[tokio::test]
async fn an_error_message_fails_the_dictation() {
    let (base, _server) = serve_greeting(None, vec![begin(MODEL)], |got| {
        if typed(got, "ForceEndpoint") {
            vec![
                Reply::Json(json!({"type": "Error", "error_code": 3005,
                    "error": "Session Cancelled: An error occurred"})),
                Reply::CloseWith(3005, "See Error message for details"),
            ]
        } else {
            vec![]
        }
    })
    .await;
    let session = speech(&base).open().await.unwrap();
    let error = session.finish().await.unwrap_err();
    assert!(error.message.contains("3005"), "{}", error.message);
    assert!(
        error.message.contains("Session Cancelled"),
        "{}",
        error.message
    );
}

/// AC-2: a dictation dropped before its end (Esc) closes the socket, which AssemblyAI bills
/// while it is open.
#[tokio::test]
async fn a_dropped_session_closes_its_socket() {
    let (base, server) = serve_greeting(None, vec![begin(MODEL)], |_| vec![]).await;
    let mut session = speech(&base).open().await.unwrap();
    session.send_audio(&[1i16; 2400]).await.unwrap();
    drop(session);
    let seen = tokio::time::timeout(std::time::Duration::from_secs(5), server)
        .await
        .expect("the server saw the socket end")
        .unwrap();
    assert_eq!(seen.got.last(), Some(&Got::Close));
}

/// AC-4 (gate answers, item 2): AssemblyAI bills while a socket is open, so a server that
/// never sends `Termination` fails the dictation after the final wait and the socket is closed.
/// The clock is paused only around `finish`, so the 30 s wait passes at once.
#[tokio::test]
async fn a_session_with_no_termination_fails_and_closes_its_socket() {
    let (base, server) = serve_greeting(None, vec![begin(MODEL)], |_| vec![]).await;
    let mut session = speech(&base).open().await.unwrap();
    session.send_audio(&[1i16; 2400]).await.unwrap();
    tokio::time::pause();
    let error = session.finish().await.unwrap_err();
    tokio::time::resume();
    assert!(error.to_string().contains("no final transcript"), "{error}");
    let seen = tokio::time::timeout(std::time::Duration::from_secs(5), server)
        .await
        .expect("the server saw the socket end")
        .unwrap();
    assert_eq!(seen.got.last(), Some(&Got::Close));
}

/// AC-4: the final wait counts the audio sent faster than real time, so a Retry of 50 s of saved
/// audio, sent at once, waits about 70 s instead of being cut off at 30 s.
#[tokio::test]
async fn the_final_wait_counts_the_audio_sent() {
    let (base, _server) = serve_greeting(None, vec![begin(MODEL)], |_| vec![]).await;
    let mut session = speech(&base).open().await.unwrap();
    session.send_audio(&vec![1i16; 50 * 24_000]).await.unwrap();
    tokio::time::pause();
    let error = session.finish().await.unwrap_err();
    tokio::time::resume();
    let seconds: u64 = error
        .message
        .split("within ")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{error}"));
    assert!((60..=70).contains(&seconds), "{error}");
}

/// AC-2: a last piece under 20 ms is padded with silence to 20 ms, the shortest chunk
/// AssemblyAI takes.
#[tokio::test]
async fn a_short_last_piece_is_padded_to_20_ms() {
    let (base, server) = serve_greeting(None, vec![begin(MODEL)], |got| {
        if typed(got, "Terminate") {
            vec![Reply::Json(json!({"type": "Termination"}))]
        } else {
            vec![]
        }
    })
    .await;
    let mut session = speech(&base).open().await.unwrap();
    session.send_audio(&[5i16; 1440]).await.unwrap();
    session.send_audio(&[5i16; 100]).await.unwrap();
    session.finish().await.unwrap();
    let seen = server.await.unwrap();
    let frames = seen.binary_frames();
    let last = frames.last().unwrap();
    assert_eq!(last.len(), 480 * 2, "20 ms at 24 kHz");
    assert!(last[200..].iter().all(|b| *b == 0), "padded with silence");
}

/// AC-4: an `Error` before `Begin` fails the opening with AssemblyAI's words at once, without
/// waiting for a close.
#[tokio::test]
async fn an_error_before_begin_fails_the_opening() {
    let (base, _server) = serve_greeting(
        None,
        vec![Reply::Json(
            json!({"type": "Error", "error_code": 3005, "error": "Model not available"}),
        )],
        |_| vec![],
    )
    .await;
    let error = speech(&base).open().await.unwrap_err();
    assert!(
        error.message.contains("Model not available"),
        "{}",
        error.message
    );
}

/// AC-4: when AssemblyAI ends the session mid-dictation, the next audio reports its reason,
/// not a dropped connection.
#[tokio::test]
async fn audio_after_the_session_ended_reports_why() {
    let (base, _server) = serve_greeting(
        None,
        vec![
            begin(MODEL),
            Reply::Json(json!({"type": "Error", "error_code": 3005,
                "error": "Session Cancelled: An error occurred"})),
            Reply::CloseWith(3005, "See Error message for details"),
        ],
        |_| vec![],
    )
    .await;
    let mut session = speech(&base).open().await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let error = session.send_audio(&[1i16; 2400]).await.unwrap_err();
    assert!(
        error.message.contains("Session Cancelled"),
        "{}",
        error.message
    );
}

/// AC-4: of an `Error` message and the close that follows, the clearer wins: a key refusal at
/// once; AssemblyAI's message over a close with no reason; a close's own reason over the message.
#[tokio::test]
async fn the_clearer_of_the_error_and_the_close_is_reported() {
    let session_error = |error: &'static str, close: Reply| {
        vec![
            Reply::Json(json!({"type": "Error", "error_code": 3005, "error": error})),
            close,
        ]
    };
    for (replies, words) in [
        (
            session_error("Invalid API key", Reply::CloseWith(1000, "bye")),
            "the key was rejected",
        ),
        (
            session_error("Session Cancelled", Reply::CloseWith(1011, "")),
            "Session Cancelled",
        ),
        (
            session_error(
                "Session Cancelled",
                Reply::CloseWith(1011, "Internal server failure"),
            ),
            "Internal server failure",
        ),
    ] {
        // After `Terminate` the client sends nothing more, so it reads the close.
        let mut replies = Some(replies);
        let (base, _server) = serve_greeting(None, vec![begin(MODEL)], move |got| {
            if typed(got, "Terminate") {
                replies.take().unwrap_or_default()
            } else {
                vec![]
            }
        })
        .await;
        let error = speech(&base)
            .open()
            .await
            .unwrap()
            .finish()
            .await
            .unwrap_err();
        assert!(error.message.contains(words), "{words}: {}", error.message);
    }
}

/// The provider and its session print without the key.
#[tokio::test]
async fn debug_output_never_holds_the_key() {
    let (base, _server) = serve_greeting(None, vec![begin(MODEL)], |_| vec![]).await;
    let speech = speech(&base);
    let session = speech.open().await.unwrap();
    let printed = format!("{speech:?}");
    assert!(
        printed.contains(MODEL) && !printed.contains(KEY),
        "{printed}"
    );
    let printed = format!("{session:?}");
    assert!(
        printed.contains("sent") && !printed.contains(KEY),
        "{printed}"
    );
}

/// AC-1: `resolve` builds AssemblyAI from the catalogue, with the AssemblyAI key only.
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

/// AC-1: the catalogue offers AssemblyAI for speech, on the EU host, after the recommended
/// one; the default config still chooses Speechmatics.
#[test]
fn the_catalogue_offers_assemblyai_and_speechmatics_stays_the_default() {
    let config = Config::parse(DEFAULT_CONFIG, Path::new("config.toml")).unwrap();
    assert_eq!(config.speech.provider, "speechmatics");
    let entry = config.provider("assemblyai").unwrap();
    assert_eq!(entry.endpoint, "wss://streaming.eu.assemblyai.com/v3/ws");
    assert_eq!(entry.models[0].id, MODEL);
    assert!(entry.key_url.as_deref().unwrap().starts_with("https://"));
    assert!(
        entry
            .data_url
            .as_deref()
            .unwrap()
            .starts_with("https://www.assemblyai.com/")
    );
    assert!(entry.data_note.is_some());
}
