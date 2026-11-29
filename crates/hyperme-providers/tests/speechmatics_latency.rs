//! Key-down to recording and key release to text with the real Speechmatics client, against a
//! loopback server that answers at once, so each number is the app's own work. Run by hand:
//! `cargo test --release -p hyperme-providers --test speechmatics_latency -- --ignored --nocapture`.
//! Results in `docs/results/2026-11-29-speech-concurrent-sessions.md`.

use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use hyperme_core::config;
use hyperme_core::dictation::{Engine, Event, Parts, Settings, Status, fixed};
use hyperme_core::traits::{
    CleanupProvider, DictationId, Error, ErrorKind, FocusInfo, History, Inserter, Microphone,
    Sound, Sounds,
};
use hyperme_providers::speechmatics::Speechmatics;
use serde_json::{Value, json};
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

const DICTATIONS: usize = 300;

async fn server() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("ws://{}/v2", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            tokio::spawn(async move {
                let Ok(mut socket) = accept_async(tcp).await else {
                    return;
                };
                while let Some(Ok(message)) = socket.next().await {
                    let Message::Text(text) = message else {
                        if message.is_close() {
                            return;
                        }
                        continue;
                    };
                    let value: Value = serde_json::from_str(text.as_str()).unwrap();
                    let replies = match value["message"].as_str().unwrap_or_default() {
                        "StartRecognition" => vec![json!({"message": "RecognitionStarted"})],
                        "ForceEndOfUtterance" => vec![
                            json!({"message": "AddTranscript", "results": [{"type": "word",
                                "alternatives": [{"content": "hello", "language": "en"}]}]}),
                            json!({"message": "EndOfUtterance", "forced": true}),
                        ],
                        "EndOfStream" => vec![json!({"message": "EndOfTranscript"})],
                        _ => vec![],
                    };
                    for reply in replies {
                        if socket.send(Message::text(reply.to_string())).await.is_err() {
                            return;
                        }
                    }
                }
            });
        }
    });
    base
}

fn percentile(sorted: &[u128], p: f64) -> u128 {
    sorted[((sorted.len() as f64 - 1.0) * p).round() as usize]
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run by hand"]
async fn key_down_to_recording_and_release_to_text() {
    let base = server().await;
    let mut speech = config::Config::default().speech;
    speech.endpoint = base;
    let (events, events_rx) = tokio::sync::mpsc::channel(64);
    let (status_tx, mut status) = tokio::sync::mpsc::unbounded_channel();
    let mut settings = Settings::from_config(&config::Config::default());
    settings.min_hold = Duration::ZERO;
    settings.short_words = 0;
    let parts = Parts {
        mic: NoMic,
        providers: fixed(
            Speechmatics::new(&speech, "not-a-real-key".to_owned()),
            Echo,
        ),
        inserter: Paste,
        focus: NoFocus,
        history: NoHistory,
        sounds: Silent,
    };
    tokio::spawn(Engine::new(parts, settings, status_tx).run(events_rx));

    let (mut down, mut release) = (Vec::new(), Vec::new());
    for _ in 0..DICTATIONS {
        let pressed = Instant::now();
        events.send(Event::KeyDown).await.unwrap();
        while !matches!(status.recv().await.unwrap(), Status::Recording) {}
        down.push(pressed.elapsed().as_micros());
        events.send(Event::Audio(vec![3; 2400])).await.unwrap();
        // The session is open before release, as in a real dictation of a few seconds.
        tokio::time::sleep(Duration::from_millis(20)).await;
        let released = Instant::now();
        events.send(Event::KeyUp).await.unwrap();
        loop {
            match status.recv().await.unwrap() {
                Status::Done { .. } => break,
                Status::Failed { message, .. } => panic!("{message}"),
                _ => {}
            }
        }
        release.push(released.elapsed().as_micros());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    down.sort_unstable();
    release.sort_unstable();
    for (name, v) in [
        ("key-down to recording", &down),
        ("release to text", &release),
    ] {
        println!(
            "{name}: p50 {} us, p90 {} us, p99 {} us (n = {})",
            percentile(v, 0.5),
            percentile(v, 0.9),
            percentile(v, 0.99),
            v.len()
        );
    }
}

struct NoMic;
impl Microphone for NoMic {
    fn start(&mut self) -> Result<(), Error> {
        Ok(())
    }
    fn stop(&mut self) {}
}

struct Echo;
impl CleanupProvider for Echo {
    async fn warm(&self) -> Result<(), Error> {
        Ok(())
    }
    async fn clean(
        &self,
        raw: &str,
        _app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        on_text(raw);
        Ok(())
    }
}

impl hyperme_core::traits::TextEditor for Echo {
    async fn edit(
        &self,
        _instruction: &str,
        _selection: &str,
        _app: Option<&str>,
        _on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), Error> {
        unreachable!("no edits here")
    }
}

struct Paste;
impl Inserter for Paste {
    async fn paste(&mut self, _text: &str) -> Result<(), Error> {
        Ok(())
    }
    async fn copy(&mut self, _text: &str) -> Result<(), Error> {
        Ok(())
    }
}

struct NoFocus;
impl FocusInfo for NoFocus {
    fn frontmost_app(&self) -> Option<String> {
        None
    }
    fn secure_input(&self) -> bool {
        false
    }
}

struct NoHistory;
impl History for NoHistory {
    fn begin(&mut self, _app: Option<&str>) -> Result<DictationId, Error> {
        Err(Error {
            kind: ErrorKind::Device,
            message: "no history here".to_owned(),
        })
    }
    fn append(&mut self, _id: DictationId, _pcm: &[i16]) -> Result<(), Error> {
        Ok(())
    }
    fn done(
        &mut self,
        _id: DictationId,
        _text: &str,
        _transcript: &str,
        _language: Option<&str>,
    ) -> Result<(), Error> {
        Ok(())
    }
    fn failed(&mut self, _id: DictationId, _message: &str) -> Result<(), Error> {
        Ok(())
    }
    fn discard(&mut self, _id: DictationId) -> Result<(), Error> {
        Ok(())
    }
    fn audio(&self, _id: DictationId) -> Result<Vec<i16>, Error> {
        Ok(Vec::new())
    }
    fn app(&self, _id: DictationId) -> Result<Option<String>, Error> {
        Ok(None)
    }
    fn replace_text(
        &mut self,
        _id: DictationId,
        _text: &str,
        _language: Option<&str>,
    ) -> Result<(), Error> {
        Ok(())
    }
}

struct Silent;
impl Sounds for Silent {
    fn play(&self, _sound: Sound) {}
}
