//! Google Gemini live transcription (`gemini-3.5-transcribe-live`) over the Live API WebSocket,
//! streaming only.
//!
//! URL, setup message, manual activity detection and the transcription events were checked on
//! 30 November 2026 against <https://aistudio.google.com/docs/live-api/live-transcribe>. The page
//! documents 16 kHz PCM only, so the 24 kHz samples are resampled. It does not say which event
//! ends a turn after `activityEnd`; the session ends on `turnComplete` (or `generationComplete`)
//! once some input transcription has arrived.

use std::time::Duration;

use anyhow::{Context, Result, bail};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

use super::ws::{LiveSocket, Step, Stream};
use super::{LiveSession, SpeechProvider, Transcript};
use crate::audio::{SAMPLE_RATE, pcm_bytes};

pub const KEY_ENV: &str = "GEMINI_API_KEY";
pub const DEFAULT_URL: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
pub const DEFAULT_MODEL: &str = "gemini-3.5-transcribe-live";
const RATE: u32 = 16_000;
const SETUP_TIMEOUT: Duration = Duration::from_secs(15);

pub struct GeminiSpeech {
    pub key: String,
    pub url: String,
    pub model: String,
    /// Dictionary terms, sent as `customVocabulary`.
    pub terms: Vec<String>,
    pub trace: bool,
}

fn setup_message(model: &str, terms: &[String]) -> Value {
    let mut transcription = json!({"languageCodes": [], "mode": "VERBATIM"});
    if !terms.is_empty() {
        transcription["customVocabulary"] = json!(terms);
    }
    json!({"setup": {
        "model": format!("models/{model}"),
        "generationConfig": {"responseModalities": ["TEXT"]},
        "realtimeInputConfig": {"automaticActivityDetection": {"disabled": true}},
        "inputAudioTranscription": transcription,
    }})
}

/// 24 kHz to 16 kHz by linear interpolation: two output samples for every three input ones.
fn to_16k(pcm: &[i16]) -> Vec<i16> {
    let ratio = SAMPLE_RATE as f64 / RATE as f64;
    let out_len = (pcm.len() as f64 / ratio) as usize;
    (0..out_len)
        .map(|i| {
            let pos = i as f64 * ratio;
            let j = pos as usize;
            let frac = pos - j as f64;
            let a = pcm[j] as f64;
            let b = *pcm.get(j + 1).unwrap_or(&pcm[j]) as f64;
            (a + (b - a) * frac).round() as i16
        })
        .collect()
}

#[derive(Default)]
struct Collector {
    text: String,
    seen: bool,
}

impl Collector {
    fn on_event(&mut self, event: &str) -> Step {
        let Ok(value) = serde_json::from_str::<Value>(event) else {
            return Step::Continue;
        };
        if value.get("error").is_some() {
            return Step::Failed(event.to_owned());
        }
        let content = &value["serverContent"];
        if let Some(transcription) = content.get("inputTranscription") {
            self.seen = true;
            self.text
                .push_str(transcription["text"].as_str().unwrap_or_default());
        }
        let complete = content["turnComplete"].as_bool() == Some(true)
            || content["generationComplete"].as_bool() == Some(true);
        if complete && self.seen {
            return Step::Done(Transcript {
                text: self.text.trim().to_owned(),
                languages: vec![],
            });
        }
        Step::Continue
    }
}

/// The Live API may send its JSON in binary frames, so both kinds are read as text.
fn frame_text(message: Message) -> Option<String> {
    match message {
        Message::Text(text) => Some(text.as_str().to_owned()),
        Message::Binary(bytes) => String::from_utf8(bytes.to_vec()).ok(),
        _ => None,
    }
}

async fn read_until_final(mut stream: Stream, trace: bool) -> Result<Transcript> {
    let mut collector = Collector::default();
    while let Some(message) = stream.next().await {
        let message = message.context("streaming socket")?;
        if let Message::Close(frame) = message {
            bail!("the socket closed before the final transcript: {frame:?}");
        }
        let Some(event) = frame_text(message) else {
            continue;
        };
        if trace {
            let keys: Vec<String> = serde_json::from_str::<Value>(&event)
                .ok()
                .and_then(|v| v.as_object().map(|o| o.keys().cloned().collect()))
                .unwrap_or_default();
            eprintln!("    [stream] {keys:?}");
        }
        match collector.on_event(&event) {
            Step::Continue => {}
            Step::Done(transcript) => return Ok(transcript),
            Step::Failed(body) => bail!("the provider reported a failure: {body}"),
        }
    }
    bail!("the socket ended before the final transcript")
}

impl SpeechProvider for GeminiSpeech {
    type Live = GeminiLive;

    async fn transcribe_file(&self, _label: &str, _wav: Vec<u8>) -> Result<Transcript> {
        bail!("the Gemini provider only streams (pipeline B)")
    }

    fn supports_upload(&self) -> bool {
        false
    }

    async fn open_live(&self, _label: &str) -> Result<GeminiLive> {
        // The key goes in Google's `x-goog-api-key` header, never in the URL, where it could
        // land in a log or an error. Google documents the header for REST; on the Live socket it
        // is not documented either way (checked 7 December 2026), and is unverified on a live
        // handshake until the next run with a key.
        let (mut sink, mut stream) =
            super::ws::connect(&self.url, "x-goog-api-key", &self.key).await?;
        let setup = setup_message(&self.model, &self.terms);
        sink.send(Message::text(setup.to_string()))
            .await
            .context("sending setup")?;
        // Wait for setupComplete before any audio: the session is not ready until then.
        timeout(SETUP_TIMEOUT, async {
            while let Some(message) = stream.next().await {
                let message = message.context("streaming socket")?;
                if let Message::Close(frame) = message {
                    bail!("the socket closed during setup: {frame:?}");
                }
                if let Some(event) = frame_text(message) {
                    if event.contains("setupComplete") {
                        return Ok(());
                    }
                    if event.contains("\"error\"") {
                        bail!("setup failed: {event}");
                    }
                }
            }
            bail!("the socket ended during setup")
        })
        .await
        .context("no setupComplete in time")??;
        let start = json!({"realtimeInput": {"activityStart": {}}});
        sink.send(Message::text(start.to_string()))
            .await
            .context("sending activityStart")?;
        let reader = read_until_final(stream, self.trace);
        Ok(GeminiLive(LiveSocket::new(sink, tokio::spawn(reader))))
    }
}

pub struct GeminiLive(LiveSocket);

impl LiveSession for GeminiLive {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<()> {
        let event = json!({"realtimeInput": {"audio": {
            "data": STANDARD.encode(pcm_bytes(&to_16k(pcm))),
            "mimeType": format!("audio/pcm;rate={RATE}"),
        }}});
        self.0.send(Message::text(event.to_string())).await
    }

    async fn finish(self) -> Result<Transcript> {
        let end = json!({"realtimeInput": {"activityEnd": {}}});
        self.0
            .finish(vec![Message::text(end.to_string())], "activityEnd")
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stt::ws::testserver::{self, Got};

    /// Review of PR 377: the key travels in the `x-goog-api-key` header, never in the URL.
    #[tokio::test]
    async fn the_key_goes_in_a_header_not_the_url() {
        let (base, server) = testserver::serve(vec![], |got| match got {
            Got::Json(m) if m.get("setup").is_some() => vec![json!({"setupComplete": {}})],
            _ => vec![],
        })
        .await;
        let speech = GeminiSpeech {
            key: "test-key-123".to_owned(),
            url: format!("{base}/ws/live"),
            model: "gemini-3.5-transcribe-live".to_owned(),
            terms: vec![],
            trace: false,
        };
        drop(speech.open_live("clip").await.unwrap());
        let seen = server.await.unwrap();
        assert_eq!(seen.path_and_query, "/ws/live");
        assert_eq!(seen.auth, "test-key-123");
    }

    #[test]
    fn setup_turns_off_server_activity_detection_and_names_the_model() {
        let setup = setup_message("gemini-3.5-transcribe-live", &["HyperMe".to_owned()]);
        let s = &setup["setup"];
        assert_eq!(s["model"], "models/gemini-3.5-transcribe-live");
        assert_eq!(
            s["realtimeInputConfig"]["automaticActivityDetection"]["disabled"],
            true
        );
        assert_eq!(s["inputAudioTranscription"]["mode"], "VERBATIM");
        assert_eq!(
            s["inputAudioTranscription"]["customVocabulary"],
            json!(["HyperMe"])
        );
    }

    #[test]
    fn resampling_keeps_two_samples_in_three() {
        let pcm: Vec<i16> = (0..2400).map(|i| (i % 100) as i16).collect();
        assert_eq!(to_16k(&pcm).len(), 1600);
        assert_eq!(to_16k(&[0, 300, 600]), vec![0, 450]);
    }

    #[test]
    fn transcription_segments_are_appended_until_turn_complete() {
        let mut c = Collector::default();
        assert_eq!(
            c.on_event(r#"{"serverContent":{"interimInputTranscription":{"text":"Hol"}}}"#),
            Step::Continue
        );
        assert_eq!(
            c.on_event(r#"{"serverContent":{"inputTranscription":{"text":"Hola, "}}}"#),
            Step::Continue
        );
        c.on_event(r#"{"serverContent":{"inputTranscription":{"text":"equipo."}}}"#);
        assert_eq!(
            c.on_event(r#"{"serverContent":{"turnComplete":true}}"#),
            Step::Done(Transcript {
                text: "Hola, equipo.".to_owned(),
                languages: vec![],
            })
        );
    }

    #[test]
    fn turn_complete_before_any_transcription_keeps_waiting() {
        let mut c = Collector::default();
        assert_eq!(
            c.on_event(r#"{"serverContent":{"turnComplete":true}}"#),
            Step::Continue
        );
    }
}
