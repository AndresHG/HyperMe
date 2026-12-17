//! AssemblyAI streaming speech (v3) over WebSocket (issue #1043), ported from the closed PR 376
//! and the benchmark client in `spikes/flowbench` (PR #1035).
//!
//! Checked on 17 December 2026 against assemblyai.com/docs: the streaming API reference, and the
//! pages keyterms-prompting, message-sequence, common-session-errors-and-closures, rate-limits
//! and data-controls. The EU host `wss://streaming.eu.assemblyai.com/v3/ws`; the bare key in
//! `Authorization` (no `Bearer`); the settings as query parameters: `speech_model`, `encoding`
//! `pcm_s16le`, `sample_rate` (8000 to 96000), `language_detection` (it only reports each turn's
//! `language_code`; streaming is multilingual by default) and `keyterms_prompt`, a JSON array of
//! at most 100 terms ("requests with more than 100 keyterms return an error"), each at most 50
//! characters ("Keyterms longer than 50 characters are ignored"). No `language_codes` is sent
//! (Phase 1 R-10): it only biases. `Begin.configuration.model` is checked, since unknown
//! parameters are ignored. Audio goes in binary chunks of 20 to 1000 ms (outside that, close
//! 3007). `Turn` messages each supersede the last of their `turn_order`; a turn is complete when
//! `end_of_turn` and `turn_is_formatted` are both true. At the end, `ForceEndpoint` then
//! `Terminate`: "The server first flushes any in-flight messages, including the final (and
//! formatted) Turn", then `Termination`, then a close with 1000. Throughput "is throttled at ~1.25×
//! real time. If more than five minutes of audio is buffered ahead of processing, the session
//! closes with error 3007": audio sent in a burst (a Retry) is queued, not refused. Refusals:
//! an `Error` message `{"type":"Error","error_code":…,"error":…}`, then a close with the same
//! code; 1008 carries "Invalid API key", "Missing Authorization header", "API key is disabled",
//! "Insufficient funds" and "Too many concurrent sessions" (in fact new sessions per minute: 5
//! on the free plan). Billing is for the time the socket is open, so it is closed on every path.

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
use tokio::time::{Instant, timeout};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

use crate::speechmatics::{MAX_CHUNK_SAMPLES, SAMPLE_RATE};
use crate::ws::{self, Closer, Stream, auth_error, busy_error, dropped, provider_error};

/// How long to wait for `Begin`.
const BEGIN_TIMEOUT: Duration = Duration::from_secs(20);
/// How long to wait for `Termination` after the end of speech, on top of the audio still queued.
const FINAL_TIMEOUT: Duration = Duration::from_secs(30);
/// How much faster than real time AssemblyAI works through queued audio, at most.
const THROUGHPUT: f64 = 1.25;
/// The documented limits on key terms.
pub const MAX_KEYTERMS: usize = 100;
pub const MAX_KEYTERM_CHARS: usize = 50;
/// The key terms stop before their encoded form passes this many bytes of the query: 100 terms
/// of 50 accented characters, percent-encoded, would make a request line many servers refuse.
pub const MAX_KEYTERMS_QUERY_BYTES: usize = 4096;
/// Chunks must hold 20 to 1000 ms: audio waits until it has 50 ms, and the last piece is
/// padded with silence to 20 ms.
const MIN_SEND_SAMPLES: usize = SAMPLE_RATE as usize / 20;
const MIN_CHUNK_SAMPLES: usize = SAMPLE_RATE as usize / 50;
/// The vendor's name, for the messages it refuses with, whatever the catalogue entry is called.
const NAME: &str = "AssemblyAI";

/// The AssemblyAI provider: opens one session per dictation.
pub struct AssemblyAi {
    /// The provider name from the config, used in messages (R-21).
    provider: String,
    endpoint: String,
    model: String,
    key: String,
    /// The dictionary's written forms (#1043, AC-7), sent as `keyterms_prompt`.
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

/// The terms AssemblyAI takes (AC-2), in the order given: without repeats, terms over
/// [`MAX_KEYTERM_CHARS`] dropped (never cut short: a cut term would steer the model to a wrong
/// word), at most [`MAX_KEYTERMS`], and stopping before the query would pass
/// [`MAX_KEYTERMS_QUERY_BYTES`].
pub fn keyterms(terms: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for term in terms {
        let term = term.trim();
        if term.is_empty() || term.chars().count() > MAX_KEYTERM_CHARS {
            continue;
        }
        if kept.iter().any(|k| k == term) {
            continue;
        }
        kept.push(term.to_owned());
        if encoded_len(&kept) > MAX_KEYTERMS_QUERY_BYTES {
            kept.pop();
            break;
        }
        if kept.len() == MAX_KEYTERMS {
            break;
        }
    }
    kept
}

/// The bytes `terms` take in the query, as [`session_url`] writes them.
fn encoded_len(terms: &[String]) -> usize {
    let mut url = Url::parse("ws://h/").expect("a fixed URL parses");
    url.query_pairs_mut()
        .append_pair("keyterms_prompt", &json!(terms).to_string());
    url.query().map_or(0, str::len)
}

/// The session URL: the endpoint with the model, raw PCM at [`SAMPLE_RATE`], the language of
/// each turn, and the key terms when there are any.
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
        // The URL holds the dictionary: no error names it.
        let url = session_url(&self.endpoint, &self.model, &terms)
            .map_err(|e| self.error(ErrorKind::Other, format!("the endpoint is not valid: {e}")))?;
        let (sink, mut stream) = ws::connect_with(&self.provider, url.as_str(), &self.key).await?;
        // From here on the socket closes with a Close frame on every path, including a
        // dictation cancelled while this future is still running.
        let sink = Closer(Some(sink));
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
        timeout(BEGIN_TIMEOUT, begun).await.unwrap_or_else(|_| {
            Err(self.error(ErrorKind::Network, "the session did not start in time"))
        })?;
        let reader = tokio::spawn(read_until_final(stream, self.provider.clone()));
        Ok(AssemblyAiSession {
            provider: self.provider.clone(),
            sink,
            reader: Some(reader),
            pending: Vec::new(),
            opened: Instant::now(),
            sent: 0,
        })
    }

    fn set_terms(&self, terms: &[String]) {
        *self.terms.lock().unwrap_or_else(PoisonError::into_inner) = terms.to_vec();
    }
}

/// How long to wait for `Termination` (AC-4): [`FINAL_TIMEOUT`], plus the time AssemblyAI needs
/// for the audio sent faster than real time (`sent` beyond the time the session has been open),
/// at [`THROUGHPUT`]. A live dictation, sent as it was spoken, waits the plain 30 s; a Retry of
/// 120 s of saved audio, sent at once, about 126 s.
pub fn final_wait(sent: Duration, open_for: Duration) -> Duration {
    let backlog = sent.saturating_sub(open_for);
    FINAL_TIMEOUT + backlog.div_f64(THROUGHPUT)
}

/// One streaming dictation. Dropping it closes the connection.
pub struct AssemblyAiSession {
    provider: String,
    sink: Closer,
    reader: Option<JoinHandle<Result<Transcript, Error>>>,
    /// Audio waiting for a chunk of at least 50 ms.
    pending: Vec<i16>,
    opened: Instant,
    /// Samples sent, for [`final_wait`].
    sent: u64,
}

impl fmt::Debug for AssemblyAiSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AssemblyAiSession")
            .field("pending", &self.pending.len())
            .field("sent", &self.sent)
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

    fn reader_finished(&self) -> bool {
        self.reader.as_ref().is_none_or(JoinHandle::is_finished)
    }

    async fn reader_result(&mut self, wait: Duration) -> Result<Transcript, Error> {
        let Some(mut reader) = self.reader.take() else {
            return Err(self.ended());
        };
        match timeout(wait, &mut reader).await {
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
                    format!("no final transcript within {} s", wait.as_secs()),
                ))
            }
        }
    }

    /// Closes the socket: the Close frame goes out once, on a spawned task with a time limit
    /// ([`Closer`]), so a stuck socket never delays the dictation.
    fn close(&mut self) {
        drop(std::mem::replace(&mut self.sink, Closer(None)));
    }

    async fn send(&mut self, message: Message) -> Result<(), Error> {
        let provider = self.provider.clone();
        let Some(sink) = self.sink.0.as_mut() else {
            return Err(self.ended());
        };
        sink.send(message).await.map_err(|e| dropped(&provider, e))
    }

    async fn send_pcm(&mut self, pcm: &[i16]) -> Result<(), Error> {
        // Before the end of speech the reader only ends on a failure: report it rather than
        // stream into a dead session.
        if self.reader_finished() {
            let result = self.reader_result(Duration::ZERO).await;
            self.close();
            return Err(match result {
                Ok(_) => {
                    provider_error(&self.provider, ErrorKind::Other, "the session ended early")
                }
                Err(error) => error,
            });
        }
        let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.send(Message::binary(bytes)).await?;
        self.sent += pcm.len() as u64;
        Ok(())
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
    /// `Termination`, which comes after the final formatted turn, so every turn is in (AC-2).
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
                if !self.reader_finished() {
                    self.close();
                    return Err(error);
                }
                break;
            }
        }
        let sent = Duration::from_secs_f64(self.sent as f64 / f64::from(SAMPLE_RATE));
        let wait = final_wait(sent, self.opened.elapsed());
        let result = self.reader_result(wait).await;
        self.close();
        result
    }
}

impl Drop for AssemblyAiSession {
    fn drop(&mut self) {
        // An abandoned session must not keep reading in the background; `Closer` closes it.
        if let Some(reader) = &self.reader {
            reader.abort();
        }
    }
}

async fn read_until_final(mut stream: Stream, provider: String) -> Result<Transcript, Error> {
    let mut collector = Collector::default();
    // A refusal's `Error` message comes before its close; the close's reason is read too, and
    // the clearer of the two wins (AC-4).
    let mut refused: Option<Error> = None;
    while let Some(message) = stream.next().await {
        match message {
            Ok(Message::Text(event)) => match collector.on_event(event.as_str()) {
                Step::Continue => {}
                Step::Done(transcript) => return Ok(transcript),
                Step::Failed(value) => {
                    let error = server_error(&provider, &value);
                    if error.kind != ErrorKind::Other {
                        return Err(error);
                    }
                    refused = Some(error);
                }
            },
            Ok(Message::Close(frame)) => {
                let closed = closed_error(&provider, frame.as_ref());
                return Err(match refused {
                    Some(error) if closed.kind == ErrorKind::Network => error,
                    Some(error) if closed.message.contains("See Error message") => error,
                    _ => closed,
                });
            }
            Ok(_) => {}
            Err(e) => return Err(refused.unwrap_or_else(|| dropped(&provider, e))),
        }
    }
    Err(refused.unwrap_or_else(|| {
        provider_error(
            &provider,
            ErrorKind::Network,
            "the connection closed before the final transcript",
        )
    }))
}

/// AssemblyAI's own refusal texts, from an `Error` message or a close (AC-4): the key, the
/// sessions a minute, and the account's credit read as the notices Speechmatics' do.
fn refusal(provider: &str, text: &str) -> Option<Error> {
    if [
        "Invalid API key",
        "Missing Authorization header",
        "API key is disabled",
    ]
    .iter()
    .any(|t| text.contains(t))
    {
        return Some(auth_error(provider));
    }
    if text.contains("Too many concurrent sessions") {
        return Some(busy_error(NAME, "too many new sessions this minute"));
    }
    if text.contains("Insufficient funds") {
        return Some(provider_error(
            provider,
            ErrorKind::Other,
            "the account is out of credit. Add credit on AssemblyAI's site",
        ));
    }
    None
}

/// An `Error` message. Its text is AssemblyAI's own and never holds the key.
fn server_error(provider: &str, value: &Value) -> Error {
    let text = value["error"].as_str().unwrap_or("the session failed");
    if let Some(error) = refusal(provider, text) {
        return error;
    }
    let code = value["error_code"].as_u64().unwrap_or_default();
    provider_error(provider, ErrorKind::Other, format!("{code}: {text}"))
}

/// A Close frame before `Termination`.
fn closed_error(provider: &str, frame: Option<&CloseFrame>) -> Error {
    let Some(frame) = frame else {
        return provider_error(
            provider,
            ErrorKind::Network,
            "the connection closed before the final transcript",
        );
    };
    let reason = frame.reason.as_str();
    if let Some(error) = refusal(provider, reason) {
        return error;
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
                // whatever order they arrive in, and a turn with no ended message by
                // `Termination` keeps its last partial.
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

    fn joined(events: &[String]) -> String {
        let mut collector = Collector::default();
        for event in events {
            assert_eq!(collector.on_event(event), Step::Continue);
        }
        match collector.on_event(r#"{"type":"Termination"}"#) {
            Step::Done(transcript) => transcript.text,
            other => panic!("Termination ends the dictation: {other:?}"),
        }
    }

    /// AC-2: each turn keeps its formatted end over its partials, the forced empty turn adds
    /// nothing, a turn that never ended keeps its last partial, and `Termination` joins them in
    /// order, with the first ended turn's language.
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

    /// AC-2, the orderings the design passes named: a late formatted message never replaces a
    /// later word, and a turn's formatted end arriving after the next turn's words keeps both.
    #[test]
    fn late_messages_never_lose_a_turn() {
        // Turn 0's formatted end comes after turn 1's partial.
        assert_eq!(
            joined(&[
                turn(0, "hola", true, false),
                turn(1, "a las diez", false, false),
                turn(0, "Hola.", true, true),
                turn(1, "A las diez.", true, true),
            ]),
            "Hola. A las diez."
        );
        // A late partial does not undo an ended turn.
        assert_eq!(
            joined(&[turn(0, "Hola.", true, true), turn(0, "hol", false, false)]),
            "Hola."
        );
        // Nothing said after a natural end: the forced turn is empty and adds nothing.
        assert_eq!(
            joined(&[turn(0, "Hola.", true, true), turn(1, "", true, true)]),
            "Hola."
        );
    }

    /// AC-2: a turn keeps its best message whatever order they come in: an ended message over
    /// a partial, a formatted end over an unformatted one, and among partials the last.
    #[test]
    fn a_turn_keeps_its_best_message() {
        assert_eq!(
            joined(&[turn(0, "hola", true, false), turn(0, "hol", false, false)]),
            "hola"
        );
        assert_eq!(
            joined(&[turn(0, "Hola.", true, true), turn(0, "hola", true, false)]),
            "Hola."
        );
        assert_eq!(
            joined(&[turn(0, "hol", false, false), turn(0, "hola", false, false)]),
            "hola"
        );
    }

    /// AC-2: the dictation's language is the first ended turn with words: not an empty forced
    /// turn's, and not a later turn's.
    #[test]
    fn the_language_is_the_first_ended_turn_with_words() {
        let spoken = |order: u64, text: &str, language: &str| {
            json!({"type": "Turn", "turn_order": order, "end_of_turn": true,
                "turn_is_formatted": true, "transcript": text, "language_code": language})
            .to_string()
        };
        let language = |events: &[String]| {
            let mut collector = Collector::default();
            for event in events {
                collector.on_event(event);
            }
            match collector.on_event(r#"{"type":"Termination"}"#) {
                Step::Done(transcript) => transcript.language,
                other => panic!("Termination ends the dictation: {other:?}"),
            }
        };
        let es = Some("es".to_owned());
        assert_eq!(
            language(&[spoken(0, "", "en"), spoken(1, "Hola.", "es")]),
            es
        );
        assert_eq!(
            language(&[spoken(0, "Hola.", "es"), spoken(1, "Hello.", "en")]),
            es
        );
    }

    /// AC-2: terms over 50 characters are dropped, not cut; repeats once; at most 100; and the
    /// encoded query stays under its cap even for long accented terms.
    #[test]
    fn keyterms_keep_within_the_documented_limits() {
        let mut terms: Vec<String> = vec!["x".repeat(51), "Zentrix".into(), "Zentrix".into()];
        terms.extend((0..120).map(|n| format!("Name{n}")));
        let kept = keyterms(&terms);
        assert_eq!(kept[0], "Zentrix");
        assert_eq!(kept.len(), MAX_KEYTERMS);
        assert!(kept.iter().all(|t| t.chars().count() <= MAX_KEYTERM_CHARS));

        let accented: Vec<String> = (0..100)
            .map(|n| format!("{n:02}{}", "áéíóúñ".repeat(8)))
            .collect();
        let kept = keyterms(&accented);
        assert!(!kept.is_empty() && kept.len() < 100, "{}", kept.len());
        assert!(encoded_len(&kept) <= MAX_KEYTERMS_QUERY_BYTES);
        assert!(kept.iter().all(|t| accented.contains(t)), "never cut short");
    }

    /// AC-3: no `language_codes`; the terms as a JSON array; none when there are none.
    #[test]
    fn session_url_carries_the_documented_parameters() {
        let url = session_url(
            "wss://streaming.eu.assemblyai.com/v3/ws",
            "assemblyai-stt-3-7-realtime",
            &["Hyper".to_owned()],
        )
        .unwrap();
        let pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();
        let get = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        assert_eq!(get("language_codes"), None);
        assert_eq!(get("keyterms_prompt"), Some(r#"["Hyper"]"#));
        let plain = session_url("wss://x/v3/ws", "m", &[]).unwrap();
        assert!(!plain.as_str().contains("keyterms_prompt"));
    }

    /// AC-4: the final wait grows with audio sent faster than real time, not with audio sent as
    /// it was spoken, so a stuck live dictation still fails at 30 s and a Retry is not cut off.
    #[test]
    fn the_final_wait_grows_with_the_backlog_only() {
        let s = Duration::from_secs;
        assert_eq!(final_wait(s(120), s(121)), s(30), "a live dictation");
        assert_eq!(final_wait(s(120), Duration::ZERO), s(30 + 96), "a Retry");
    }
}
