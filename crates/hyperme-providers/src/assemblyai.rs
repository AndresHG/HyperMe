//! AssemblyAI Universal Streaming (v3) over WebSocket (research track of 30 November 2026,
//! `docs/research/2026-11-30-speech-options.md`).
//!
//! Checked on 30 November 2026 against
//! <https://www.assemblyai.com/docs/api-reference/streaming-api/streaming-api>,
//! <https://assemblyai.com/docs/streaming/message-sequence.md>,
//! <https://assemblyai.com/docs/streaming/common-session-errors-and-closures.md>,
//! <https://assemblyai.com/docs/streaming/endpoints-and-data-zones.md> and
//! <https://www.assemblyai.com/docs/streaming/keyterms-prompting>:
//! `wss://streaming.assemblyai.com/v3/ws` (EU: `streaming.eu.assemblyai.com`), the bare key in
//! the `Authorization` header (no `Bearer`), the settings as query parameters (`speech_model`,
//! `encoding` `pcm_s16le`, `sample_rate` 8000 to 96000, `language_detection`, and
//! `keyterms_prompt` as a JSON array of at most 100 terms of at most 50 characters), a `Begin`
//! message whose `configuration.model` should be checked, since unknown parameters are ignored,
//! binary audio chunks of 20 to 1000 ms, `Turn` messages that each supersede the last of their
//! `turn_order`, complete when `end_of_turn` and `turn_is_formatted` are both true, then
//! `ForceEndpoint` and `Terminate`, answered by the last turn and `Termination`. A bad key closes
//! with 1008 "Unauthorized Connection: Invalid API key"; errors come as `{"type": "Error"}`
//! before the close. No `language_codes` is sent (Phase 1 R-10): the model code-switches across
//! its languages. Billing is per second the socket is open.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use hyperme_core::config;
use hyperme_core::traits::{Error, ErrorKind, LiveSession, SpeechProvider, Transcript};
use reqwest::Url;
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

use crate::speechmatics::{MAX_CHUNK_SAMPLES, SAMPLE_RATE};
use crate::ws::{self, Sink, Stream, auth_error, busy_error, dropped, provider_error};

/// How long to wait for `Begin`.
const BEGIN_TIMEOUT: Duration = Duration::from_secs(20);
/// How long to wait for `Termination` after the end of speech.
const FINAL_TIMEOUT: Duration = Duration::from_secs(30);
/// The documented limits on keyterms.
pub const MAX_KEYTERMS: usize = 100;
pub const MAX_KEYTERM_CHARS: usize = 50;
/// Chunks must hold 20 to 1000 ms: audio waits until it has 50 ms, and the last piece is
/// padded with silence to 20 ms.
const MIN_SEND_SAMPLES: usize = SAMPLE_RATE as usize / 20;
const MIN_CHUNK_SAMPLES: usize = SAMPLE_RATE as usize / 50;

/// The AssemblyAI provider: opens one session per dictation.
pub struct AssemblyAi {
    /// The provider name from the config, used in messages (R-21).
    provider: String,
    endpoint: String,
    model: String,
    key: String,
    /// The dictionary's written forms, sent as `keyterms_prompt`.
    terms: Mutex<Vec<String>>,
}

impl fmt::Debug for AssemblyAi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AssemblyAi")
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl AssemblyAi {
    /// `key` comes from the keychain; it is sent only in the handshake's header.
    pub fn new(config: &config::Speech, key: String) -> Self {
        AssemblyAi {
            provider: config.provider.clone(),
            endpoint: config.endpoint.clone(),
            model: config.model.clone(),
            key,
            terms: Mutex::new(Vec::new()),
        }
    }

    fn error(&self, kind: ErrorKind, what: impl fmt::Display) -> Error {
        provider_error(&self.provider, kind, what)
    }
}

/// The terms AssemblyAI takes: at most [`MAX_KEYTERMS`], each at most [`MAX_KEYTERM_CHARS`]
/// characters, without repeats. Longer terms would be ignored there; more would be refused.
pub fn keyterms(terms: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for term in terms {
        let term = term.trim();
        if term.is_empty() || term.chars().count() > MAX_KEYTERM_CHARS {
            continue;
        }
        if !kept.iter().any(|k| k == term) {
            kept.push(term.to_owned());
        }
        if kept.len() == MAX_KEYTERMS {
            break;
        }
    }
    kept
}

/// The session URL: the endpoint with the model, raw PCM at [`SAMPLE_RATE`], the language of
/// each turn, and the keyterms when there are any.
pub fn session_url(endpoint: &str, model: &str, terms: &[String]) -> Result<Url, String> {
    let mut url = Url::parse(endpoint).map_err(|e| e.to_string())?;
    {
        let mut query = url.query_pairs_mut();
        query
            .append_pair("speech_model", model)
            .append_pair("encoding", "pcm_s16le")
            .append_pair("sample_rate", &SAMPLE_RATE.to_string())
            .append_pair("language_detection", "true");
        let terms = keyterms(terms);
        if !terms.is_empty() {
            query.append_pair("keyterms_prompt", &json!(terms).to_string());
        }
    }
    Ok(url)
}

impl SpeechProvider for AssemblyAi {
    type Session = AssemblyAiSession;

    /// Waits for `Begin`, so Test fails on a bad key or a model the account cannot use (R-13).
    async fn open(&self) -> Result<AssemblyAiSession, Error> {
        let terms = self
            .terms
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let url = session_url(&self.endpoint, &self.model, &terms)
            .map_err(|e| self.error(ErrorKind::Other, format!("the endpoint is not valid: {e}")))?;
        let (mut sink, mut stream) =
            ws::connect_with(&self.provider, url.as_str(), &self.key).await?;
        let begun = async {
            while let Some(message) = stream.next().await {
                match message {
                    Ok(Message::Text(event)) => {
                        let value: Value = serde_json::from_str(event.as_str()).unwrap_or_default();
                        match value["type"].as_str() {
                            Some("Begin") => return self.check_model(&value),
                            Some("Error") => return Err(server_error(&self.provider, &value)),
                            _ => {}
                        }
                    }
                    Ok(Message::Close(frame)) => {
                        return Err(closed_error(&self.provider, frame.as_ref()));
                    }
                    Ok(_) => {}
                    Err(e) => return Err(dropped(&self.provider, e)),
                }
            }
            Err(self.error(
                ErrorKind::Network,
                "the connection closed before the session started",
            ))
        };
        let outcome = timeout(BEGIN_TIMEOUT, begun).await.unwrap_or_else(|_| {
            Err(self.error(ErrorKind::Network, "the session did not start in time"))
        });
        if let Err(error) = outcome {
            let _ = sink.send(Message::Close(None)).await;
            return Err(error);
        }
        let reader = tokio::spawn(read_until_final(stream, self.provider.clone()));
        Ok(AssemblyAiSession {
            provider: self.provider.clone(),
            sink: Some(sink),
            reader: Some(reader),
            pending: Vec::new(),
        })
    }

    fn set_terms(&self, terms: &[String]) {
        *self.terms.lock().unwrap_or_else(PoisonError::into_inner) = terms.to_vec();
    }
}

impl AssemblyAi {
    /// Unknown parameters are ignored, so a misspelt model would run the default one: refuse.
    fn check_model(&self, begin: &Value) -> Result<(), Error> {
        match begin["configuration"]["model"].as_str() {
            Some(model) if model != self.model => Err(self.error(
                ErrorKind::Other,
                format!("asked for {} but the session runs {model}", self.model),
            )),
            _ => Ok(()),
        }
    }
}

/// One streaming dictation. Dropping it closes the connection.
pub struct AssemblyAiSession {
    provider: String,
    sink: Option<Sink>,
    reader: Option<JoinHandle<Result<Transcript, Error>>>,
    /// Audio waiting for a chunk of at least 50 ms.
    pending: Vec<i16>,
}

impl fmt::Debug for AssemblyAiSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AssemblyAiSession")
            .field("pending", &self.pending.len())
            .finish_non_exhaustive()
    }
}

impl AssemblyAiSession {
    fn ended(&self) -> Error {
        provider_error(
            &self.provider,
            ErrorKind::Other,
            "the session has already ended",
        )
    }

    async fn reader_result(&mut self) -> Result<Transcript, Error> {
        let Some(mut reader) = self.reader.take() else {
            return Err(self.ended());
        };
        match timeout(FINAL_TIMEOUT, &mut reader).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(provider_error(
                &self.provider,
                ErrorKind::Other,
                "the transcript reader stopped",
            )),
            Err(_) => {
                reader.abort();
                Err(provider_error(
                    &self.provider,
                    ErrorKind::Network,
                    format!("no final transcript within {} s", FINAL_TIMEOUT.as_secs()),
                ))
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

    async fn send_pcm(&mut self, pcm: &[i16]) -> Result<(), Error> {
        // Before the end of speech the reader only ends on a failure: report it rather than
        // stream into a dead session.
        if self.reader.as_ref().is_none_or(JoinHandle::is_finished) {
            let result = self.reader_result().await;
            return Err(match result {
                Ok(_) => {
                    provider_error(&self.provider, ErrorKind::Other, "the session ended early")
                }
                Err(error) => error,
            });
        }
        let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.send(Message::binary(bytes)).await
    }
}

impl LiveSession for AssemblyAiSession {
    /// R-3: chunks of 50 to 100 ms; less waits for the next call.
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        self.pending.extend_from_slice(pcm);
        while self.pending.len() >= MIN_SEND_SAMPLES {
            let take = self.pending.len().min(MAX_CHUNK_SAMPLES);
            let chunk: Vec<i16> = self.pending.drain(..take).collect();
            self.send_pcm(&chunk).await?;
        }
        Ok(())
    }

    /// R-9: sends the rest of the audio, `ForceEndpoint` and `Terminate`, and waits for
    /// `Termination`, so every turn is in.
    async fn finish(mut self) -> Result<Transcript, Error> {
        if self.reader.is_none() {
            return Err(self.ended());
        }
        if !self.pending.is_empty() {
            let mut rest = std::mem::take(&mut self.pending);
            if rest.len() < MIN_CHUNK_SAMPLES {
                rest.resize(MIN_CHUNK_SAMPLES, 0);
            }
            self.send_pcm(&rest).await?;
        }
        let force = json!({"type": "ForceEndpoint"}).to_string();
        let terminate = json!({"type": "Terminate"}).to_string();
        for message in [force, terminate] {
            if let Err(error) = self.send(Message::text(message)).await {
                // If AssemblyAI said why it hung up, the reader has the useful message.
                if !self.reader.as_ref().is_some_and(JoinHandle::is_finished) {
                    return Err(error);
                }
                break;
            }
        }
        let result = self.reader_result().await;
        if let Some(mut sink) = self.sink.take() {
            let _ = timeout(Duration::from_secs(2), sink.send(Message::Close(None))).await;
        }
        result
    }
}

impl Drop for AssemblyAiSession {
    fn drop(&mut self) {
        if let Some(reader) = &self.reader {
            reader.abort();
        }
        // Billing runs while the socket is open: close an abandoned one.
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

async fn read_until_final(mut stream: Stream, provider: String) -> Result<Transcript, Error> {
    let mut collector = Collector::default();
    while let Some(message) = stream.next().await {
        match message {
            Ok(Message::Text(event)) => match collector.on_event(event.as_str()) {
                Step::Continue => {}
                Step::Done(transcript) => return Ok(transcript),
                Step::Failed(value) => return Err(server_error(&provider, &value)),
            },
            Ok(Message::Close(frame)) => return Err(closed_error(&provider, frame.as_ref())),
            Ok(_) => {}
            Err(e) => return Err(dropped(&provider, e)),
        }
    }
    Err(provider_error(
        &provider,
        ErrorKind::Network,
        "the connection closed before the final transcript",
    ))
}

/// An `Error` message. Its text is AssemblyAI's own and never holds the key.
fn server_error(provider: &str, value: &Value) -> Error {
    let code = value["error_code"].as_u64().unwrap_or_default();
    let text = value["error"].as_str().unwrap_or("the session failed");
    provider_error(provider, ErrorKind::Other, format!("{code}: {text}"))
}

/// A Close frame before `Termination`. 1008 carries the key and rate-limit refusals.
fn closed_error(provider: &str, frame: Option<&CloseFrame>) -> Error {
    let Some(frame) = frame else {
        return provider_error(
            provider,
            ErrorKind::Network,
            "the connection closed before the final transcript",
        );
    };
    let reason = frame.reason.as_str();
    if reason.contains("API key") || reason.contains("Authorization header") {
        return auth_error(provider);
    }
    if reason.contains("Too many concurrent sessions") {
        return busy_error(provider);
    }
    let code = u16::from(frame.code);
    if reason.is_empty() {
        return provider_error(
            provider,
            ErrorKind::Network,
            format!("the connection closed before the final transcript (code {code})"),
        );
    }
    provider_error(provider, ErrorKind::Other, format!("{code}: {reason}"))
}

#[derive(Debug, PartialEq)]
enum Step {
    Continue,
    Done(Transcript),
    Failed(Value),
}

/// Keeps the best message of each turn until `Termination`.
#[derive(Default)]
struct Collector {
    /// Each turn's transcript by `turn_order`, with its rank: 0 partial, 1 ended, 2 ended and
    /// formatted.
    turns: BTreeMap<u64, (String, u8)>,
    language: Option<String>,
}

impl Collector {
    fn on_event(&mut self, event: &str) -> Step {
        let Ok(value) = serde_json::from_str::<Value>(event) else {
            return Step::Continue;
        };
        match value["type"].as_str().unwrap_or_default() {
            "Turn" => {
                let order = value["turn_order"].as_u64().unwrap_or_default();
                let ended = value["end_of_turn"] == true;
                // Partial, ended, ended and formatted: a message never replaces a better one,
                // and a turn with no ended message by `Termination` keeps its last partial.
                let rank = u8::from(ended) + u8::from(ended && value["turn_is_formatted"] == true);
                let text = value["transcript"].as_str().unwrap_or_default().trim();
                if !self.turns.get(&order).is_some_and(|(_, r)| *r > rank) {
                    self.turns.insert(order, (text.to_owned(), rank));
                }
                if ended && self.language.is_none() && !text.is_empty() {
                    self.language = value["language_code"].as_str().map(str::to_owned);
                }
                Step::Continue
            }
            "Termination" => {
                let text = self
                    .turns
                    .values()
                    .map(|(text, _)| text.as_str())
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                Step::Done(Transcript {
                    text,
                    language: self.language.take(),
                    via: None,
                })
            }
            "Error" => Step::Failed(value),
            _ => Step::Continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(order: u64, text: &str, end: bool, formatted: bool) -> String {
        json!({"type": "Turn", "turn_order": order, "end_of_turn": end,
            "turn_is_formatted": formatted, "transcript": text, "language_code": "es"})
        .to_string()
    }

    /// Each turn keeps its formatted end over its partials, the forced empty turn adds nothing,
    /// a turn that never ended keeps its last partial, and `Termination` joins them in order.
    #[test]
    fn ended_turns_are_joined_at_termination() {
        let mut collector = Collector::default();
        for event in [
            turn(0, "hola equipo", false, false),
            turn(0, "Hola, equipo.", true, true),
            turn(1, "mañana a las", false, false),
            turn(1, "mañana a las diez", true, false),
            turn(1, "Mañana a las diez.", true, true),
            turn(2, "", true, true),
            turn(3, "y luego", false, false),
        ] {
            assert_eq!(collector.on_event(&event), Step::Continue);
        }
        assert_eq!(
            collector.on_event(r#"{"type":"Termination","audio_duration_seconds":3}"#),
            Step::Done(Transcript {
                text: "Hola, equipo. Mañana a las diez. y luego".to_owned(),
                language: Some("es".to_owned()),
                via: None,
            })
        );
    }

    /// R-10: no `language_codes`; keyterms as a JSON array, within the documented limits.
    #[test]
    fn session_url_carries_the_documented_parameters() {
        let mut terms: Vec<String> = (0..120).map(|n| format!("Name{n}")).collect();
        terms.insert(0, "x".repeat(51));
        terms.insert(1, "Name0".to_owned());
        let url = session_url(
            "wss://streaming.eu.assemblyai.com/v3/ws",
            "assemblyai-stt-3-7-realtime",
            &terms,
        )
        .unwrap();
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        let get = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("speech_model"), Some("assemblyai-stt-3-7-realtime"));
        assert_eq!(get("encoding"), Some("pcm_s16le"));
        assert_eq!(get("sample_rate"), Some("24000"));
        assert_eq!(get("language_detection"), Some("true"));
        assert_eq!(get("language_codes"), None);
        let sent: Vec<String> = serde_json::from_str(get("keyterms_prompt").unwrap()).unwrap();
        assert_eq!(sent.len(), MAX_KEYTERMS);
        assert_eq!(sent[0], "Name0");
        assert!(sent.iter().all(|t| t.chars().count() <= MAX_KEYTERM_CHARS));
        let plain = session_url("wss://x/v3/ws", "m", &[]).unwrap();
        assert!(!plain.as_str().contains("keyterms_prompt"));
    }
}
