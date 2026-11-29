//! Speechmatics' limit on sessions at once (`quota_exceeded`), against a local server that
//! counts sessions the way the owner's history shows Speechmatics does: a session that ends
//! with a Close frame frees its place at once, while one whose socket is simply dropped keeps
//! counting for a while. On 29 November 2026 the installed app failed 21 of 51 dictations of
//! the speed test with `quota_exceeded`, each about a second after the previous dictation
//! ended (free plan: 2 sessions at once, docs.speechmatics.com/speech-to-text/realtime/limits).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use hyperme_core::config;
use hyperme_core::traits::{ErrorKind, LiveSession, SpeechProvider};
use hyperme_providers::speechmatics::Speechmatics;
use serde_json::{Value, json};
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

const KEY: &str = "not-a-real-key-for-tests";

/// How long a dropped session keeps its place: longer than the client's one retry.
const LINGER: Duration = Duration::from_secs(5);

/// How long the server takes from a place given to `RecognitionStarted`.
const START_DELAY: Duration = Duration::from_millis(200);

/// How a refused session is told.
#[derive(Clone, Copy)]
enum Refuse {
    /// An `Error` message of type `quota_exceeded`, then close code 4005, as the docs list.
    ErrorThenClose,
    /// Close code 4005 alone.
    CloseOnly,
}

/// A Speechmatics stand-in that allows `limit` sessions at once. `active` counts the sessions
/// holding a place; tests may take places themselves, as the user's other devices would.
struct Server {
    base: String,
    active: Arc<AtomicUsize>,
    refused: Arc<AtomicUsize>,
}

async fn server(limit: usize, refuse: Refuse) -> Server {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("ws://{}/v2", listener.local_addr().unwrap());
    let active = Arc::new(AtomicUsize::new(0));
    let refused = Arc::new(AtomicUsize::new(0));
    let (a, r) = (Arc::clone(&active), Arc::clone(&refused));
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let (active, refused) = (Arc::clone(&a), Arc::clone(&r));
            tokio::spawn(async move {
                let Ok(socket) = accept_async(tcp).await else {
                    return;
                };
                session(socket, limit, refuse, active, refused).await;
            });
        }
    });
    Server {
        base,
        active,
        refused,
    }
}

async fn session(
    mut socket: tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>,
    limit: usize,
    refuse: Refuse,
    active: Arc<AtomicUsize>,
    refused: Arc<AtomicUsize>,
) {
    let mut holding = false;
    let mut clean = false;
    while let Some(Ok(message)) = socket.next().await {
        let value: Value = match message {
            Message::Text(text) => serde_json::from_str(text.as_str()).unwrap(),
            Message::Close(_) => {
                clean = true;
                break;
            }
            _ => continue,
        };
        let reply = |v: Value| Message::text(v.to_string());
        match value["message"].as_str().unwrap_or_default() {
            "StartRecognition" => {
                let taken = active.fetch_add(1, Ordering::SeqCst) < limit;
                if !taken {
                    active.fetch_sub(1, Ordering::SeqCst);
                    refused.fetch_add(1, Ordering::SeqCst);
                    if let Refuse::ErrorThenClose = refuse {
                        let error = json!({"message": "Error", "type": "quota_exceeded",
                            "reason": "Concurrent Quota Exceeded"});
                        let _ = socket.send(reply(error)).await;
                    }
                    let frame = CloseFrame {
                        code: CloseCode::from(4005),
                        reason: "quota_exceeded".into(),
                    };
                    let _ = socket.send(Message::Close(Some(frame))).await;
                    return;
                }
                holding = true;
                // Speechmatics takes a moment to start a session.
                tokio::time::sleep(START_DELAY).await;
                let started = json!({"message": "RecognitionStarted", "id": "test"});
                let _ = socket.send(reply(started)).await;
            }
            "ForceEndOfUtterance" => {
                let words = json!({"message": "AddTranscript", "results": [
                    {"type": "word", "alternatives": [{"content": "hola", "language": "es"}]}]});
                let _ = socket.send(reply(words)).await;
                let forced = json!({"message": "EndOfUtterance", "forced": true});
                let _ = socket.send(reply(forced)).await;
            }
            "EndOfStream" => {
                // Speechmatics finishes the audio it has before the end of transcript.
                tokio::time::sleep(Duration::from_millis(100)).await;
                let end = json!({"message": "EndOfTranscript"});
                let _ = socket.send(reply(end)).await;
            }
            _ => {}
        }
    }
    if holding {
        if !clean {
            tokio::time::sleep(LINGER).await;
        }
        active.fetch_sub(1, Ordering::SeqCst);
    }
}

fn speech(endpoint: &str) -> Speechmatics {
    let mut config = config::Config::default().speech;
    config.endpoint = endpoint.to_owned();
    Speechmatics::new(&config, KEY.to_owned())
}

/// Waits until the server has freed every place, or `within` passes.
async fn freed(server: &Server, within: Duration) -> bool {
    let until = Instant::now() + within;
    while Instant::now() < until {
        if server.active.load(Ordering::SeqCst) == 0 {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    server.active.load(Ordering::SeqCst) == 0
}

/// One dictation needs one place, and gives it back as soon as it is done: dictations a
/// moment apart never meet the limit, even a limit of one.
#[tokio::test]
async fn dictations_in_a_row_never_hold_two_sessions() {
    let server = server(1, Refuse::ErrorThenClose).await;
    let speech = speech(&server.base);
    for _ in 0..3 {
        let mut session = speech.open().await.expect("a place is free");
        session.send_audio(&[1i16; 4800]).await.unwrap();
        let transcript = session.finish().await.unwrap();
        assert_eq!(transcript.text, "hola");
        // The end of transcript follows within a moment; the place is free soon after.
        assert!(
            freed(&server, Duration::from_millis(1500)).await,
            "the finished session still holds its place"
        );
    }
    assert_eq!(server.refused.load(Ordering::SeqCst), 0);
}

/// A cancelled dictation (Esc, a short tap) gives its place back at once.
#[tokio::test]
async fn a_cancelled_dictation_frees_its_session() {
    let server = server(1, Refuse::ErrorThenClose).await;
    let speech = speech(&server.base);
    let mut session = speech.open().await.unwrap();
    session.send_audio(&[1i16; 2400]).await.unwrap();
    drop(session);
    assert!(
        freed(&server, Duration::from_millis(1500)).await,
        "the cancelled session still holds its place"
    );
    let session = speech.open().await.expect("the place is free again");
    session.finish().await.unwrap();
}

/// A dictation cancelled while its session is still opening gives the place back too.
#[tokio::test]
async fn a_dictation_cancelled_while_opening_frees_its_session() {
    let server = server(1, Refuse::ErrorThenClose).await;
    let speech = speech(&server.base);
    // Polled until the server has given it a place, then dropped before it finishes opening.
    let mut open = Box::pin(speech.open());
    let placed = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            tokio::select! {
                _ = &mut open => return false,
                () = tokio::time::sleep(Duration::from_millis(1)) => {
                    if server.active.load(Ordering::SeqCst) == 1 {
                        return true;
                    }
                }
            }
        }
    })
    .await;
    assert_eq!(
        placed,
        Ok(true),
        "the session was still opening when dropped"
    );
    drop(open);
    assert!(
        freed(&server, Duration::from_millis(1500)).await,
        "the half-open session still holds its place"
    );
}

/// The place is taken by something else (another device on the same key) for a moment: the
/// session opens on its one retry, so the dictation goes through.
#[tokio::test]
async fn a_busy_provider_is_tried_once_more() {
    let server = server(1, Refuse::ErrorThenClose).await;
    server.active.fetch_add(1, Ordering::SeqCst);
    let active = Arc::clone(&server.active);
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(400)).await;
        active.fetch_sub(1, Ordering::SeqCst);
    });
    let session = speech(&server.base)
        .open()
        .await
        .expect("opens on the retry");
    session.finish().await.unwrap();
    assert_eq!(server.refused.load(Ordering::SeqCst), 1);
}

/// Still busy after the retry: the error says so in plain words, and is not "connection lost".
#[tokio::test]
async fn a_provider_still_busy_says_so() {
    for refuse in [Refuse::ErrorThenClose, Refuse::CloseOnly] {
        let server = server(1, refuse).await;
        server.active.fetch_add(1, Ordering::SeqCst);
        let error = speech(&server.base).open().await.unwrap_err();
        assert_eq!(error.kind, ErrorKind::Busy);
        assert_eq!(
            error.message,
            "Speechmatics is busy: too many sessions at once. Try again."
        );
        assert_eq!(
            server.refused.load(Ordering::SeqCst),
            2,
            "one retry, no more"
        );
    }
}
