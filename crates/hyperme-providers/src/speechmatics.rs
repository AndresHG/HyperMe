//! Speechmatics real-time transcription over WebSocket, ported from `spikes/flowbench`.
//!
//! Checked on 26 November 2026 against
//! <https://docs.speechmatics.com/api-ref/realtime-transcription-websocket>: `Authorization:
//! Bearer` on the handshake (a bad key is a 401 there, or close code 4001 / Error
//! `not_authorised`), `StartRecognition` with raw `pcm_s16le`, `model` `melia-1` needing
//! `language: "multi"`, binary AddAudio frames, `ForceEndOfUtterance` (answered with
//! `forced: true`) and `EndOfStream` with `last_seq_no`, then `EndOfTranscript`. Not stated
//! there: how `seq_no` is numbered; this counts binary frames, as flowbench did.

use std::fmt;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use hyperme_core::config;
use hyperme_core::traits::{Error, ErrorKind, LiveSession, SpeechProvider, Transcript};
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::{self, Message};

use crate::ws::{
    self, Closer, Sink, Stream, auth_error, busy_error, capitalised, dropped, provider_error,
};

/// The rate of the PCM the session expects: mono, 16-bit. Phase 0 measured at this rate.
pub const SAMPLE_RATE: u32 = 24_000;
/// R-3: audio goes out in chunks of at most 100 ms.
pub const MAX_CHUNK_SAMPLES: usize = SAMPLE_RATE as usize / 10;

/// Speechmatics warns that a session can take seconds to start.
const STARTED_TIMEOUT: Duration = Duration::from_secs(20);
/// How long to wait for the final transcript after the end of speech.
const FINAL_TIMEOUT: Duration = Duration::from_secs(30);
/// Close code for `not_authorised`.
const CLOSE_NOT_AUTHORISED: u16 = 4001;
/// Close code for `quota_exceeded`: the account has as many sessions open as its plan allows.
const CLOSE_QUOTA_EXCEEDED: u16 = 4005;
/// How long a finished session may take to send `EndOfTranscript` before it is closed anyway.
/// Until then Speechmatics still counts it against the sessions the plan allows at once.
const CLOSE_GRACE: Duration = Duration::from_secs(5);

/// The Speechmatics provider: opens one session per dictation.
pub struct Speechmatics {
    /// The provider name from the config, used in messages (R-21).
    provider: String,
    endpoint: String,
    model: String,
    key: String,
    /// Issue 1025: hint English and Spanish.
    english_and_spanish_only: bool,
}

impl fmt::Debug for Speechmatics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Speechmatics")
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl Speechmatics {
    /// `key` comes from the keychain; it is sent only in the handshake's header.
    pub fn new(config: &config::Speech, key: String) -> Self {
        Speechmatics {
            provider: config.provider.clone(),
            endpoint: config.endpoint.clone(),
            model: config.model.clone(),
            key,
            english_and_spanish_only: config.english_and_spanish_only,
        }
    }

    fn error(&self, kind: ErrorKind, what: impl fmt::Display) -> Error {
        provider_error(&self.provider, kind, what)
    }

    async fn connect(&self) -> Result<(Sink, Stream), Error> {
        ws::connect(&self.provider, &self.endpoint, &self.key).await
    }

    /// One attempt at a session, up to `RecognitionStarted`.
    async fn try_open(&self) -> Result<SpeechmaticsSession, Error> {
        let (sink, mut stream) = self.connect().await?;
        // From here on the socket closes with a Close frame on every path, including a
        // dictation cancelled while this future is still running.
        let mut sink = Closer(Some(sink));
        let start = start_recognition(&self.model, self.english_and_spanish_only).to_string();
        send_start(&self.provider, sink.get(), &mut stream, start).await?;
        // Audio sent before the session has started could be refused, so wait for it.
        let started = async {
            while let Some(message) = stream.next().await {
                match message {
                    Ok(Message::Text(event)) => {
                        let value: Value = serde_json::from_str(event.as_str()).unwrap_or_default();
                        match value["message"].as_str() {
                            Some("RecognitionStarted") => return Ok(()),
                            Some("Error") => return Err(server_error(&self.provider, &value)),
                            _ => {}
                        }
                    }
                    Ok(Message::Close(frame)) => {
                        return Err(closed_error(&self.provider, frame.as_ref()));
                    }
                    Ok(_) => {}
                    Err(e) => {
                        return Err(
                            self.error(ErrorKind::Network, format!("the connection dropped: {e}"))
                        );
                    }
                }
            }
            Err(self.error(
                ErrorKind::Network,
                "the connection closed before the session started",
            ))
        };
        timeout(STARTED_TIMEOUT, started)
            .await
            .unwrap_or_else(|_| {
                Err(self.error(ErrorKind::Network, "the session did not start in time"))
            })?;
        let provider = self.provider.clone();
        let reader = tokio::spawn(read_until_final(stream, provider.clone()));
        Ok(SpeechmaticsSession {
            provider,
            sink,
            reader: Some(reader),
            sent: 0,
        })
    }
}

/// Sends `StartRecognition`. Speechmatics may refuse right after the handshake, before it reads
/// anything: the send then fails with the reason waiting on the stream, and it beats "the
/// connection dropped". Generic over the socket so that a test can hold that moment still (#810).
async fn send_start(
    provider: &str,
    sink: &mut (impl futures_util::Sink<Message, Error = tungstenite::Error> + Unpin),
    stream: &mut (impl futures_util::Stream<Item = Result<Message, tungstenite::Error>> + Unpin),
    start: String,
) -> Result<(), Error> {
    let Err(e) = sink.send(Message::text(start)).await else {
        return Ok(());
    };
    Err(refusal(provider, stream)
        .await
        .unwrap_or_else(|| dropped(provider, e)))
}

/// An Error or Close frame already waiting on the stream, read for at most a moment.
async fn refusal(
    provider: &str,
    stream: &mut (impl futures_util::Stream<Item = Result<Message, tungstenite::Error>> + Unpin),
) -> Option<Error> {
    let read = async {
        while let Some(next) = stream.next().await {
            let Ok(message) = next else { break };
            match message {
                Message::Text(event) => {
                    let value: Value = serde_json::from_str(event.as_str()).unwrap_or_default();
                    if value["message"] == "Error" {
                        return Some(server_error(provider, &value));
                    }
                }
                Message::Close(frame) => return Some(closed_error(provider, frame.as_ref())),
                _ => {}
            }
        }
        None
    };
    timeout(Duration::from_millis(500), read)
        .await
        .ok()
        .flatten()
}

/// After the forced end of utterance the transcript is in hand, but the session is still
/// counted until Speechmatics sends `EndOfTranscript` and the socket closes. This waits for
/// that, off the dictation's path, then closes properly.
async fn close_after_transcript(mut sink: Sink, mut stream: Stream) {
    let _ = timeout(CLOSE_GRACE, async {
        while let Some(message) = stream.next().await {
            match message {
                Ok(Message::Text(event)) if event.as_str().contains("\"EndOfTranscript\"") => break,
                Ok(Message::Close(_)) | Err(_) => return,
                Ok(_) => {}
            }
        }
    })
    .await;
    let _ = timeout(Duration::from_secs(2), sink.send(Message::Close(None))).await;
}

/// The `StartRecognition` message: raw 16-bit PCM at [`SAMPLE_RATE`] and no partials. `multi`
/// lets the model detect the language (R-10); with `english_and_spanish_only` (issue 1025) the
/// labels are restricted to English and Spanish and transcription is biased toward them
/// (`language_hints`, used by melia-1 and oak-1, the models that take `multi`; checked on
/// 17 December 2026 against docs.speechmatics.com/speech-to-text/realtime/input).
fn start_recognition(model: &str, english_and_spanish_only: bool) -> Value {
    let mut config = json!({"model": model, "language": "multi"});
    if english_and_spanish_only {
        config["language_hints"] = json!(["en", "es"]);
    }
    json!({
        "message": "StartRecognition",
        "audio_format": {"type": "raw", "encoding": "pcm_s16le", "sample_rate": SAMPLE_RATE},
        "transcription_config": config,
    })
}

impl SpeechProvider for Speechmatics {
    type Session = SpeechmaticsSession;

    /// A refusal for want of a free slot (`quota_exceeded`) is not retried: a slot stays
    /// taken about 10 s after its connection opens (measured 30 November 2026), so the speech
    /// fallback opens at once if there is one, and otherwise the dictation ends with Retry.
    async fn open(&self) -> Result<SpeechmaticsSession, Error> {
        self.try_open().await
    }
}

/// What the reader ends with: the final transcript, and the read half when the session still
/// has to reach `EndOfTranscript`.
type Read = (Result<Transcript, Error>, Option<Stream>);

/// One streaming dictation. Dropping it closes the connection.
pub struct SpeechmaticsSession {
    provider: String,
    sink: Closer,
    /// Ends with the final transcript, and the read half when the session still has to reach
    /// `EndOfTranscript`. `None` once its result has been taken.
    reader: Option<JoinHandle<Read>>,
    /// Binary frames sent, for `EndOfStream`'s `last_seq_no`.
    sent: u64,
}

impl fmt::Debug for SpeechmaticsSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpeechmaticsSession")
            .field("sent", &self.sent)
            .finish_non_exhaustive()
    }
}

impl SpeechmaticsSession {
    fn reader_finished(&self) -> bool {
        self.reader.as_ref().is_some_and(JoinHandle::is_finished)
    }

    async fn reader_result(&mut self) -> Read {
        let Some(mut reader) = self.reader.take() else {
            let error = provider_error(
                &self.provider,
                ErrorKind::Other,
                "the session has already ended",
            );
            return (Err(error), None);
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

    /// Closes a failed session: the Close frame goes out once, on a spawned task with a time
    /// limit ([`Closer`]), so a stuck socket never delays showing the failure.
    fn close(&mut self) {
        drop(std::mem::replace(&mut self.sink, Closer(None)));
    }

    /// The write half, or the error for a session already closed.
    fn sink(&mut self) -> Result<&mut Sink, Error> {
        let provider = &self.provider;
        self.sink.0.as_mut().ok_or_else(|| {
            provider_error(provider, ErrorKind::Other, "the session has already ended")
        })
    }

    async fn send_frame(&mut self, pcm: &[i16]) -> Result<(), Error> {
        // Before the end of speech the reader only ends on a failure: report it rather than
        // stream into a dead session.
        if self.reader.is_none() || self.reader_finished() {
            let (result, _) = self.reader_result().await;
            self.close();
            return Err(match result {
                Ok(_) => {
                    provider_error(&self.provider, ErrorKind::Other, "the session ended early")
                }
                Err(error) => error,
            });
        }
        let bytes: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
        self.sink()?
            .send(Message::binary(bytes))
            .await
            .map_err(|e| {
                provider_error(
                    &self.provider,
                    ErrorKind::Network,
                    format!("the connection dropped: {e}"),
                )
            })?;
        self.sent += 1;
        Ok(())
    }
}

impl LiveSession for SpeechmaticsSession {
    /// R-3: split into chunks of at most 100 ms, so audio buffered while the session opened
    /// still goes out in small frames.
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        for chunk in pcm.chunks(MAX_CHUNK_SAMPLES) {
            self.send_frame(chunk).await?;
        }
        Ok(())
    }

    /// R-9: sends ForceEndOfUtterance, then EndOfStream, and waits for the forced end of
    /// utterance or EndOfTranscript, whichever comes first.
    async fn finish(mut self) -> Result<Transcript, Error> {
        if self.reader.is_none() {
            return Err(provider_error(
                &self.provider,
                ErrorKind::Other,
                "the session has already ended",
            ));
        }
        let force = json!({"message": "ForceEndOfUtterance"}).to_string();
        let end = json!({"message": "EndOfStream", "last_seq_no": self.sent}).to_string();
        for message in [force, end] {
            if let Err(e) = self.sink()?.send(Message::text(message)).await {
                // If the provider said why it hung up, the reader has the useful message.
                if !self.reader_finished() {
                    return Err(provider_error(
                        &self.provider,
                        ErrorKind::Network,
                        format!("the connection dropped: {e}"),
                    ));
                }
                break;
            }
        }
        let (result, rest) = self.reader_result().await;
        if result.is_err() {
            self.close();
        } else if let (Some(stream), Some(sink)) = (rest, self.sink.0.take()) {
            // The text goes to cleanup now; the session closes once Speechmatics is done.
            tokio::spawn(close_after_transcript(sink, stream));
        }
        result
    }
}

impl Drop for SpeechmaticsSession {
    fn drop(&mut self) {
        // An abandoned session must not keep reading in the background.
        if let Some(reader) = &self.reader {
            reader.abort();
        }
    }
}

/// Reads to the final transcript. After a forced end of utterance the read half comes back
/// too, since `EndOfTranscript` is still to come; after `EndOfTranscript` or a failure the
/// session is over and only needs its Close frame.
async fn read_until_final(mut stream: Stream, provider: String) -> Read {
    let mut collector = Collector::default();
    while let Some(message) = stream.next().await {
        match message {
            Ok(Message::Text(event)) => match collector.on_event(event.as_str()) {
                Step::Continue => {}
                Step::Done(transcript) => {
                    let rest = (!event.as_str().contains("\"EndOfTranscript\"")).then_some(stream);
                    return (Ok(transcript), rest);
                }
                Step::Failed(value) => return (Err(server_error(&provider, &value)), None),
            },
            Ok(Message::Close(frame)) => {
                return (Err(closed_error(&provider, frame.as_ref())), None);
            }
            Ok(_) => {}
            Err(e) => {
                let error = provider_error(
                    &provider,
                    ErrorKind::Network,
                    format!("the connection dropped: {e}"),
                );
                return (Err(error), None);
            }
        }
    }
    let error = provider_error(
        &provider,
        ErrorKind::Network,
        "the connection dropped before the final transcript",
    );
    (Err(error), None)
}

/// An `Error` event from the server.
fn server_error(provider: &str, value: &Value) -> Error {
    let kind = value["type"].as_str().unwrap_or("unknown_error");
    if kind == "not_authorised" {
        return auth_error(provider);
    }
    if kind == "quota_exceeded" {
        return busy_error(&capitalised(provider), "too many sessions at once");
    }
    let reason = value["reason"].as_str().unwrap_or_default();
    provider_error(provider, ErrorKind::Other, format!("{kind}: {reason}"))
}

/// A Close frame before the final transcript.
fn closed_error(provider: &str, frame: Option<&tungstenite::protocol::CloseFrame>) -> Error {
    match frame {
        Some(frame) if frame.code == CloseCode::from(CLOSE_NOT_AUTHORISED) => auth_error(provider),
        Some(frame) if frame.code == CloseCode::from(CLOSE_QUOTA_EXCEEDED) => {
            busy_error(&capitalised(provider), "too many sessions at once")
        }
        Some(frame) => provider_error(
            provider,
            ErrorKind::Network,
            format!(
                "the connection closed before the final transcript (code {})",
                u16::from(frame.code)
            ),
        ),
        None => provider_error(
            provider,
            ErrorKind::Network,
            "the connection closed before the final transcript",
        ),
    }
}

/// What one server event means for the dictation.
#[derive(Debug, PartialEq)]
enum Step {
    Continue,
    Done(Transcript),
    Failed(Value),
}

/// Collects final transcripts until the forced end of utterance or the end of transcript.
#[derive(Default)]
struct Collector {
    text: String,
    language: Option<String>,
    /// The last piece opens the next word, so no space follows it.
    glue_next: bool,
}

impl Collector {
    fn on_event(&mut self, event: &str) -> Step {
        let Ok(value) = serde_json::from_str::<Value>(event) else {
            return Step::Continue;
        };
        match value["message"].as_str().unwrap_or_default() {
            "AddTranscript" => {
                match value["results"].as_array().filter(|r| !r.is_empty()) {
                    Some(results) => {
                        for result in results {
                            self.push_result(result);
                        }
                    }
                    // No word list: take the formatted text as it is.
                    None => self.push_text(
                        value["metadata"]["transcript"].as_str().unwrap_or_default(),
                        false,
                    ),
                }
                Step::Continue
            }
            "LanguageInfo" => {
                if self.language.is_none() {
                    self.language = value["language"].as_str().map(str::to_owned);
                }
                Step::Continue
            }
            // Only the utterance ended by our ForceEndOfUtterance closes the dictation.
            "EndOfUtterance" if value["forced"].as_bool() == Some(true) => self.done(),
            "EndOfTranscript" => self.done(),
            "Error" => Step::Failed(value),
            _ => Step::Continue,
        }
    }

    /// Adds one word or punctuation mark. Joining `metadata.transcript` pieces glued words
    /// together across messages in flowbench's first run, so the text is built from the words.
    fn push_result(&mut self, result: &Value) {
        let alternative = &result["alternatives"][0];
        if self.language.is_none() {
            self.language = alternative["language"].as_str().map(str::to_owned);
        }
        let content = alternative["content"].as_str().unwrap_or_default();
        let attaches = result["attaches_to"].as_str().unwrap_or_default();
        let punctuation = result["type"] == "punctuation";
        // Punctuation sticks to the word before it unless it opens the next one (¿, ¡).
        let glue_before = punctuation && attaches != "next";
        self.push_text(content, glue_before);
        self.glue_next = punctuation && attaches == "next";
    }

    fn push_text(&mut self, piece: &str, glue_before: bool) {
        let piece = piece.trim();
        if piece.is_empty() {
            return;
        }
        if !self.text.is_empty() && !glue_before && !self.glue_next {
            self.text.push(' ');
        }
        self.text.push_str(piece);
        self.glue_next = false;
    }

    fn done(&mut self) -> Step {
        Step::Done(Transcript {
            text: self.text.trim().to_owned(),
            language: self.language.take(),
            via: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the plan's limit (code 4005) reads as busy; any other close is a dropped
    /// connection (PR 367).
    #[test]
    fn only_the_quota_close_reads_as_busy() {
        let frame = |code: u16| tungstenite::protocol::CloseFrame {
            code: CloseCode::from(code),
            reason: "".into(),
        };
        let kind = |code| closed_error("speechmatics", Some(&frame(code))).kind;
        assert_eq!(kind(CLOSE_QUOTA_EXCEEDED), ErrorKind::Busy);
        assert_eq!(kind(1011), ErrorKind::Network);
    }

    /// Speechmatics refuses right after the handshake and hangs up before it reads
    /// `StartRecognition`, so the send fails with the refusal still to be read: the user is told
    /// the provider is busy, not that the connection was lost (review of PR 367). Over a socket in
    /// memory, which keeps what was written before the other end went; a real socket's reset may
    /// throw it away first (#810).
    #[tokio::test]
    async fn a_refusal_before_start_recognition_is_still_busy() {
        use tokio_tungstenite::WebSocketStream;
        use tungstenite::protocol::{CloseFrame, Role};

        let error = json!({"message": "Error", "type": "quota_exceeded"}).to_string();
        let close = CloseFrame {
            code: CloseCode::from(CLOSE_QUOTA_EXCEEDED),
            reason: "quota_exceeded".into(),
        };
        let busy = "Speechmatics is busy: too many sessions at once. Try again.";
        for (refusal, kind, words) in [
            (Some(Message::text(error)), ErrorKind::Busy, busy),
            (Some(Message::Close(Some(close))), ErrorKind::Busy, busy),
            // Gone without a word: nothing better than a dropped connection is known.
            (
                None,
                ErrorKind::Network,
                "speechmatics: the connection dropped: ",
            ),
        ] {
            let (near, far) = tokio::io::duplex(1024);
            let mut server = WebSocketStream::from_raw_socket(far, Role::Server, None).await;
            if let Some(refusal) = refusal {
                server.send(refusal).await.unwrap();
            }
            drop(server);
            let client = WebSocketStream::from_raw_socket(near, Role::Client, None).await;
            let (mut sink, mut stream) = client.split();
            let sent = send_start("speechmatics", &mut sink, &mut stream, "{}".to_owned()).await;
            let error = sent.unwrap_err();
            assert_eq!(error.kind, kind);
            assert!(error.message.starts_with(words), "{}", error.message);
        }
    }

    #[test]
    fn words_are_spaced_and_punctuation_attached_across_messages() {
        let word =
            |w: &str| json!({"type": "word", "alternatives": [{"content": w, "language": "es"}]});
        let mark = |m: &str, to: &str| json!({"type": "punctuation", "attaches_to": to, "alternatives": [{"content": m}]});
        let mut collector = Collector::default();
        let first = json!({"message": "AddTranscript",
            "results": [word("Ok"), mark(",", "previous"), word("creo"), word("que"), word("está")]});
        let second = json!({"message": "AddTranscript",
            "results": [word("grabando"), mark(".", "previous"), mark("¿", "next"), word("Sí"), mark("?", "previous")]});
        let natural = json!({"message": "EndOfUtterance", "metadata": {}});
        for event in [&first, &natural, &second] {
            assert_eq!(collector.on_event(&event.to_string()), Step::Continue);
        }
        let forced = json!({"message": "EndOfUtterance", "forced": true});
        assert_eq!(
            collector.on_event(&forced.to_string()),
            Step::Done(Transcript {
                text: "Ok, creo que está grabando. ¿Sí?".to_owned(),
                language: Some("es".to_owned()),
                via: None,
            })
        );
    }

    #[test]
    fn transcript_without_words_uses_the_formatted_text() {
        let mut collector = Collector::default();
        let event =
            json!({"message": "AddTranscript", "metadata": {"transcript": "Hola."}, "results": []});
        collector.on_event(&event.to_string());
        let Step::Done(transcript) = collector.on_event(r#"{"message":"EndOfTranscript"}"#) else {
            panic!("EndOfTranscript ends the dictation");
        };
        assert_eq!(transcript.text, "Hola.");
    }

    /// AC-7 (R-10): `multi` lets the model detect the language; with the switch off (issue 1025,
    /// AC-3) no languages are hinted.
    #[test]
    fn start_recognition_names_no_language() {
        let start = start_recognition("melia-1", false);
        assert_eq!(
            start["audio_format"],
            json!({"type": "raw", "encoding": "pcm_s16le", "sample_rate": 24000})
        );
        let config = &start["transcription_config"];
        assert_eq!(config["language"], "multi");
        assert!(config.get("language_hints").is_none());
        assert!(config.get("enable_partials").is_none());
    }

    /// Issue 1021, AC-1 and AC-2: real-time melia-1 refuses `additional_vocab` ("Realtime
    /// rejects additional_vocab", Speechmatics' custom dictionary page, 17 December 2026), so the
    /// session open sends exactly the model and `multi`, and no word list that would end it.
    #[test]
    fn start_recognition_sends_no_word_list() {
        let config = &start_recognition("melia-1", false)["transcription_config"];
        assert_eq!(config, &json!({"model": "melia-1", "language": "multi"}));
    }

    /// Issue 1025, AC-1: by default the session expects English and Spanish (R-10 as amended),
    /// and nothing else in the config changes: still `multi`, still no word list.
    #[test]
    fn issue1025_start_recognition_hints_english_and_spanish() {
        let config = &start_recognition("melia-1", true)["transcription_config"];
        assert_eq!(
            config,
            &json!({"model": "melia-1", "language": "multi", "language_hints": ["en", "es"]})
        );
    }
}
