//! Soniox realtime transcription over WebSocket, streaming only.
//!
//! URL, authentication, the start request, `finalize` and the `<fin>` token were checked on
//! 30 November 2026 against <https://docs.soniox.com/stt/api-reference/websocket-api>,
//! <https://docs.soniox.com/stt/rt/manual-finalization> and
//! <https://docs.soniox.com/authentication/websocket-authentication>. The key goes in the
//! `Authorization` header: the `api_key` field of the start request stops working on
//! 15 January 2027.
//!
//! At key release the session sends 200 ms of silence (the docs ask for it before a manual
//! finalize), then `{"type": "finalize"}`, and ends on the `<fin>` token.

use anyhow::{Context, Result, bail};
use futures_util::SinkExt;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use super::ws::{self, LiveSocket, Step};
use super::{LiveSession, SpeechProvider, Transcript};
use crate::audio::{SAMPLE_RATE, pcm_bytes};

pub const KEY_ENV: &str = "SONIOX_API_KEY";
pub const DEFAULT_URL: &str = "wss://stt-rt.soniox.com/transcribe-websocket";
pub const DEFAULT_MODEL: &str = "stt-rt-v6";
const FIN: &str = "<fin>";
/// Silence sent before `finalize`, as the manual-finalization page advises.
const TAIL_SILENCE_MS: usize = 200;

pub struct SonioxSpeech {
    pub key: String,
    pub url: String,
    pub model: String,
    pub languages: Vec<String>,
    /// Dictionary terms, sent as `context.terms`.
    pub terms: Vec<String>,
    /// Restrict recognition to `languages` (`language_hints_strict`, best effort:
    /// <https://docs.soniox.com/stt/concepts/language-restrictions>, read 17 December 2026).
    pub strict: bool,
    pub trace: bool,
}

/// The start request: the first text frame of the session.
fn start_request(model: &str, languages: &[String], terms: &[String], strict: bool) -> Value {
    let mut start = json!({
        "model": model,
        "audio_format": "pcm_s16le",
        "sample_rate": SAMPLE_RATE,
        "num_channels": 1,
        "enable_language_identification": true,
    });
    if !languages.is_empty() {
        start["language_hints"] = json!(languages);
        if strict {
            start["language_hints_strict"] = json!(true);
        }
    }
    if !terms.is_empty() {
        start["context"] = json!({"terms": terms});
    }
    start
}

/// Collects final tokens until the `<fin>` token closes the finalization.
#[derive(Default)]
struct Collector {
    text: String,
    languages: Vec<String>,
}

impl Collector {
    fn on_event(&mut self, event: &str) -> Step {
        let Ok(value) = serde_json::from_str::<Value>(event) else {
            return Step::Continue;
        };
        if value.get("error_code").is_some() || value.get("error_type").is_some() {
            return Step::Failed(event.to_owned());
        }
        let mut fin = false;
        for token in value["tokens"].as_array().into_iter().flatten() {
            if token["is_final"].as_bool() != Some(true) {
                continue;
            }
            let text = token["text"].as_str().unwrap_or_default();
            if text == FIN {
                fin = true;
                continue;
            }
            self.text.push_str(text);
            if let Some(language) = token["language"].as_str()
                && !self.languages.iter().any(|l| l == language)
            {
                self.languages.push(language.to_owned());
            }
        }
        if fin || value["finished"].as_bool() == Some(true) {
            return Step::Done(Transcript {
                text: self.text.trim().to_owned(),
                languages: std::mem::take(&mut self.languages),
            });
        }
        Step::Continue
    }
}

impl SpeechProvider for SonioxSpeech {
    type Live = SonioxLive;

    async fn transcribe_file(&self, _label: &str, _wav: Vec<u8>) -> Result<Transcript> {
        bail!("the Soniox provider only streams (pipeline B)")
    }

    fn supports_upload(&self) -> bool {
        false
    }

    async fn open_live(&self, _label: &str) -> Result<SonioxLive> {
        let (mut sink, stream) =
            ws::connect(&self.url, "Authorization", &format!("Bearer {}", self.key)).await?;
        let start = start_request(&self.model, &self.languages, &self.terms, self.strict);
        sink.send(Message::text(start.to_string()))
            .await
            .context("sending the start request")?;
        let mut collector = Collector::default();
        let reader = ws::read_until_final(stream, self.trace, move |e| collector.on_event(e));
        Ok(SonioxLive(LiveSocket::new(sink, tokio::spawn(reader))))
    }
}

pub struct SonioxLive(LiveSocket);

impl LiveSession for SonioxLive {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<()> {
        self.0.send(Message::binary(pcm_bytes(pcm))).await
    }

    async fn finish(self) -> Result<Transcript> {
        let silence = vec![0i16; SAMPLE_RATE as usize * TAIL_SILENCE_MS / 1000];
        let finalize = json!({"type": "finalize"}).to_string();
        self.0
            .finish(
                vec![
                    Message::binary(pcm_bytes(&silence)),
                    Message::text(finalize),
                ],
                "finalize",
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_request_has_format_hints_and_terms() {
        let start = start_request(
            "stt-rt-v6",
            &["es".to_owned(), "en".to_owned()],
            &["HyperMe".to_owned()],
            true,
        );
        assert_eq!(start["model"], "stt-rt-v6");
        assert_eq!(start["audio_format"], "pcm_s16le");
        assert_eq!(start["sample_rate"], 24000);
        assert_eq!(start["num_channels"], 1);
        assert_eq!(start["language_hints"], json!(["es", "en"]));
        assert_eq!(start["context"]["terms"], json!(["HyperMe"]));
        assert_eq!(start["language_hints_strict"], true);
        assert!(start.get("api_key").is_none(), "the key goes in the header");
    }

    #[test]
    fn start_request_leaves_out_empty_hints_and_terms() {
        let start = start_request("m", &[], &[], true);
        assert!(start.get("language_hints").is_none());
        assert!(start.get("context").is_none());
        assert!(
            start.get("language_hints_strict").is_none(),
            "nothing to be strict about"
        );
    }

    #[test]
    fn final_tokens_are_joined_until_fin_and_partials_ignored() {
        let mut c = Collector::default();
        let first = r#"{"tokens":[{"text":"Hola","is_final":true,"language":"es"},{"text":" qué","is_final":false}],"final_audio_proc_ms":500}"#;
        assert_eq!(c.on_event(first), Step::Continue);
        let last = r#"{"tokens":[{"text":" tal","is_final":true,"language":"es"},{"text":"<fin>","is_final":true}]}"#;
        assert_eq!(
            c.on_event(last),
            Step::Done(Transcript {
                text: "Hola tal".to_owned(),
                languages: vec!["es".to_owned()],
            })
        );
    }

    #[test]
    fn errors_fail_with_their_body() {
        let error = r#"{"tokens":[],"error_code":401,"error_type":"unauthenticated","error_message":"bad key"}"#;
        assert_eq!(
            Collector::default().on_event(error),
            Step::Failed(error.to_owned())
        );
    }

    #[test]
    fn finished_without_fin_still_ends() {
        let mut c = Collector::default();
        c.on_event(r#"{"tokens":[{"text":"Hi","is_final":true}]}"#);
        let Step::Done(t) = c.on_event(r#"{"tokens":[],"finished":true}"#) else {
            panic!("expected Done");
        };
        assert_eq!(t.text, "Hi");
    }
}
