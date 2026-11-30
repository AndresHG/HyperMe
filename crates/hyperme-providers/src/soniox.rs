//! Soniox real-time transcription over WebSocket (research track of 30 November 2026,
//! `docs/research/2026-11-30-speech-options.md`).
//!
//! Checked on 30 November 2026 against <https://docs.soniox.com/stt/api-reference/websocket-api>,
//! <https://docs.soniox.com/authentication/websocket-authentication>,
//! <https://docs.soniox.com/stt/rt/manual-finalization> and
//! <https://docs.soniox.com/stt/concepts/context>: `wss://stt-rt.soniox.com/transcribe-websocket`
//! (EU projects use the host `stt-rt.eu.soniox.com`), the key as `Authorization: Bearer` on the
//! handshake (the `api_key` field of the first message is deprecated and refused after
//! 15 January 2027), a first JSON message with `model`, `audio_format` `pcm_s16le`,
//! `sample_rate`, `num_channels`, `enable_language_identification` and `context.terms`, audio
//! as binary frames, `{"type": "finalize"}` answered by a final `<fin>` token, and an empty text
//! frame to end the stream, answered by `finished: true`. Errors come as a frame with
//! `error_code` and `error_type` (`unauthenticated` for a bad key, 429 for too many streams),
//! then the connection closes. Not stated there: which PCM sample rates are taken; this sends
//! 24 kHz, the app's rate. No language hints are sent (Phase 1 R-10): one model detects Spanish
//! and English in the same stream.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use hyperme_core::config;
use hyperme_core::traits::{Error, ErrorKind, LiveSession, SpeechProvider, Transcript};
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

use crate::speechmatics::{MAX_CHUNK_SAMPLES, SAMPLE_RATE};
use crate::ws::{self, Sink, Stream, auth_error, busy_error, dropped, provider_error};

/// How long to wait for the `<fin>` token after the end of speech.
const FINAL_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a finished stream may take to send `finished: true` before it is closed anyway.
const CLOSE_GRACE: Duration = Duration::from_secs(5);
/// The token that closes a manual finalization.
const FIN: &str = "<fin>";
/// The token endpoint detection inserts; not text.
const END: &str = "<end>";

/// The Soniox provider: opens one stream per dictation.
pub struct Soniox {
    /// The provider name from the config, used in messages (R-21).
    provider: String,
    endpoint: String,
    model: String,
    key: String,
    /// The dictionary's written forms, sent as `context.terms`.
    terms: Mutex<Vec<String>>,
}

impl fmt::Debug for Soniox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Soniox")
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl Soniox {
    /// `key` comes from the keychain; it is sent only in the handshake's header.
    pub fn new(config: &config::Speech, key: String) -> Self {
        Soniox {
            provider: config.provider.clone(),
            endpoint: config.endpoint.clone(),
            model: config.model.clone(),
            key,
            terms: Mutex::new(Vec::new()),
        }
    }
}

/// The first message: raw 16-bit PCM at [`SAMPLE_RATE`], the language of each token, and the
/// dictionary as custom terms when there is one.
pub fn start_request(model: &str, terms: &[String]) -> Value {
    let mut start = json!({
        "model": model,
        "audio_format": "pcm_s16le",
        "sample_rate": SAMPLE_RATE,
        "num_channels": 1,
        "enable_language_identification": true,
    });
    if !terms.is_empty() {
        start["context"] = json!({"terms": terms});
    }
    start
}

impl SpeechProvider for Soniox {
    type Session = SonioxSession;

    /// Soniox sends nothing until there is text, so this returns once the start request is
    /// out; a refusal (a bad key) reaches the next `send_audio` or `finish`.
    async fn open(&self) -> Result<SonioxSession, Error> {
        let (mut sink, stream) = ws::connect(&self.provider, &self.endpoint, &self.key).await?;
        let terms = self
            .terms
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let start = start_request(&self.model, &terms).to_string();
        if let Err(e) = sink.send(Message::text(start)).await {
            return Err(dropped(&self.provider, e));
        }
        let reader = tokio::spawn(read_until_final(stream, self.provider.clone()));
        Ok(SonioxSession {
            provider: self.provider.clone(),
            sink: Some(sink),
            reader: Some(reader),
        })
    }

    fn set_terms(&self, terms: &[String]) {
        *self.terms.lock().unwrap_or_else(PoisonError::into_inner) = terms.to_vec();
    }
}

/// The final transcript, and the read half when the stream still has to send `finished`.
type Read = (Result<Transcript, Error>, Option<Stream>);

/// One streaming dictation. Dropping it closes the connection.
pub struct SonioxSession {
    provider: String,
    sink: Option<Sink>,
    reader: Option<JoinHandle<Read>>,
}

impl fmt::Debug for SonioxSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SonioxSession").finish_non_exhaustive()
    }
}

impl SonioxSession {
    fn ended(&self) -> Error {
        provider_error(
            &self.provider,
            ErrorKind::Other,
            "the session has already ended",
        )
    }

    async fn reader_result(&mut self) -> Read {
        let Some(mut reader) = self.reader.take() else {
            return (Err(self.ended()), None);
        };
        match timeout(FINAL_TIMEOUT, &mut reader).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => (
                Err(provider_error(
                    &self.provider,
                    ErrorKind::Other,
                    "the transcript reader stopped",
                )),
                None,
            ),
            Err(_) => {
                reader.abort();
                let error = provider_error(
                    &self.provider,
                    ErrorKind::Network,
                    format!("no final transcript within {} s", FINAL_TIMEOUT.as_secs()),
                );
                (Err(error), None)
            }
        }
    }

    async fn send(&mut self, message: Message) -> Result<(), Error> {
        let provider = self.provider.clone();
        let Some(sink) = self.sink.as_mut() else {
            return Err(self.ended());
        };
        sink.send(message).await.map_err(|e| dropped(&provider, e))
    }
}

impl LiveSession for SonioxSession {
    /// R-3: chunks of at most 100 ms.
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        for chunk in pcm.chunks(MAX_CHUNK_SAMPLES) {
            // Before the end of speech the reader only ends on a failure: report it rather
            // than stream into a dead session.
            if self.reader.as_ref().is_none_or(JoinHandle::is_finished) {
                let (result, _) = self.reader_result().await;
                return Err(match result {
                    Ok(_) => {
                        provider_error(&self.provider, ErrorKind::Other, "the session ended early")
                    }
                    Err(error) => error,
                });
            }
            let bytes: Vec<u8> = chunk.iter().flat_map(|s| s.to_le_bytes()).collect();
            self.send(Message::binary(bytes)).await?;
        }
        Ok(())
    }

    /// R-9: sends `finalize`, then the empty frame that ends the stream, and returns at the
    /// `<fin>` token. The stream's `finished` answer is awaited off the dictation's path.
    async fn finish(mut self) -> Result<Transcript, Error> {
        if self.reader.is_none() {
            return Err(self.ended());
        }
        let finalize = json!({"type": "finalize"}).to_string();
        for message in [Message::text(finalize), Message::text("")] {
            if let Err(error) = self.send(message).await {
                // If Soniox said why it hung up, the reader has the useful message.
                if !self.reader.as_ref().is_some_and(JoinHandle::is_finished) {
                    return Err(error);
                }
                break;
            }
        }
        let (result, rest) = self.reader_result().await;
        if let (Some(stream), Some(sink)) = (rest, self.sink.take()) {
            tokio::spawn(close_when_finished(sink, stream));
        }
        result
    }
}

impl Drop for SonioxSession {
    fn drop(&mut self) {
        if let Some(reader) = &self.reader {
            reader.abort();
        }
        let Some(mut sink) = self.sink.take() else {
            return;
        };
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                let _ = timeout(Duration::from_secs(2), sink.send(Message::Close(None))).await;
            });
        }
    }
}

/// Reads to `finished: true`, so the server can send all it has, then closes.
async fn close_when_finished(mut sink: Sink, mut stream: Stream) {
    let _ = timeout(CLOSE_GRACE, async {
        while let Some(Ok(message)) = stream.next().await {
            match message {
                Message::Text(event) if event.as_str().contains("\"finished\"") => break,
                Message::Close(_) => return,
                _ => {}
            }
        }
    })
    .await;
    let _ = timeout(Duration::from_secs(2), sink.send(Message::Close(None))).await;
}

async fn read_until_final(mut stream: Stream, provider: String) -> Read {
    let mut collector = Collector::default();
    while let Some(message) = stream.next().await {
        match message {
            Ok(Message::Text(event)) => match collector.on_event(event.as_str()) {
                Step::Continue => {}
                Step::Done(transcript, finished) => {
                    return (Ok(transcript), (!finished).then_some(stream));
                }
                Step::Failed(value) => return (Err(server_error(&provider, &value)), None),
            },
            Ok(Message::Close(_)) => break,
            Ok(_) => {}
            Err(e) => return (Err(dropped(&provider, e)), None),
        }
    }
    let error = provider_error(
        &provider,
        ErrorKind::Network,
        "the connection closed before the final transcript",
    );
    (Err(error), None)
}

/// An error frame. Its message is Soniox's own and never holds the key.
fn server_error(provider: &str, value: &Value) -> Error {
    let code = value["error_code"].as_u64().unwrap_or_default();
    let kind = value["error_type"].as_str().unwrap_or_default();
    if code == 401 || kind == "unauthenticated" {
        return auth_error(provider);
    }
    if code == 429 {
        return busy_error(provider);
    }
    let message = value["error_message"]
        .as_str()
        .unwrap_or("the request failed");
    provider_error(
        provider,
        ErrorKind::Other,
        format!("{code} {kind}: {message}"),
    )
}

/// What one server message means for the dictation.
#[derive(Debug, PartialEq)]
enum Step {
    Continue,
    /// The transcript, and whether the stream already said `finished`.
    Done(Transcript, bool),
    Failed(Value),
}

/// Collects final tokens until `<fin>` or the end of the stream.
#[derive(Default)]
struct Collector {
    text: String,
    /// Characters of final text per detected language.
    languages: HashMap<String, usize>,
}

impl Collector {
    fn on_event(&mut self, event: &str) -> Step {
        let Ok(value) = serde_json::from_str::<Value>(event) else {
            return Step::Continue;
        };
        if value.get("error_code").is_some_and(|c| !c.is_null()) {
            return Step::Failed(value);
        }
        for token in value["tokens"].as_array().into_iter().flatten() {
            if token["is_final"] != true {
                continue;
            }
            let text = token["text"].as_str().unwrap_or_default();
            match text {
                FIN => return self.done(false),
                END => {}
                _ => {
                    self.text.push_str(text);
                    if let Some(language) = token["language"].as_str() {
                        *self.languages.entry(language.to_owned()).or_default() +=
                            text.chars().count();
                    }
                }
            }
        }
        if value["finished"] == true {
            return self.done(true);
        }
        Step::Continue
    }

    fn done(&mut self, finished: bool) -> Step {
        let language = self
            .languages
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
            .map(|(language, _)| language.clone());
        Step::Done(
            Transcript {
                text: self.text.trim().to_owned(),
                language,
                via: None,
            },
            finished,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(text: &str, language: &str, is_final: bool) -> Value {
        json!({"text": text, "is_final": is_final, "language": language, "confidence": 0.9})
    }

    /// Final tokens only, spaced as Soniox sends them; `<end>` dropped; the language with the
    /// most text wins; `<fin>` ends the dictation before `finished`.
    #[test]
    fn final_tokens_make_the_text_until_fin() {
        let mut collector = Collector::default();
        let partial = json!({"tokens": [token("Hol", "es", false)]});
        let first = json!({"tokens": [token("Hola", "es", true), token(",", "es", true),
            token(" equipo", "es", true), token(" OK", "en", true)]});
        let last = json!({"tokens": [token(".", "es", true), token(END, "", true),
            token(FIN, "", true)]});
        assert_eq!(collector.on_event(&partial.to_string()), Step::Continue);
        assert_eq!(collector.on_event(&first.to_string()), Step::Continue);
        assert_eq!(
            collector.on_event(&last.to_string()),
            Step::Done(
                Transcript {
                    text: "Hola, equipo OK.".to_owned(),
                    language: Some("es".to_owned()),
                    via: None,
                },
                false
            )
        );
    }

    #[test]
    fn an_error_frame_fails_the_dictation() {
        let mut collector = Collector::default();
        let error = json!({"tokens": [], "error_code": 401, "error_type": "unauthenticated",
            "error_message": "Incorrect API key provided."});
        let Step::Failed(value) = collector.on_event(&error.to_string()) else {
            panic!("an error frame fails");
        };
        assert_eq!(server_error("soniox", &value).kind, ErrorKind::Auth);
    }

    /// R-10: no language hints; the dictionary goes in `context.terms`, and no context at all
    /// without one.
    #[test]
    fn start_request_is_the_documented_json() {
        let documented: Value = serde_json::from_str(
            r#"{"model": "stt-rt-v6", "audio_format": "pcm_s16le", "sample_rate": 24000,
                "num_channels": 1, "enable_language_identification": true,
                "context": {"terms": ["HyperMe", "Speechmatics"]}}"#,
        )
        .unwrap();
        let terms = ["HyperMe".to_owned(), "Speechmatics".to_owned()];
        assert_eq!(start_request("stt-rt-v6", &terms), documented);
        let plain = start_request("stt-rt-v6", &[]);
        assert!(plain.get("context").is_none());
        assert!(plain.get("language_hints").is_none());
        assert!(plain.get("api_key").is_none());
    }
}
