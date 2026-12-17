//! AssemblyAI streaming (v3) over WebSocket, streaming only.
//!
//! Checked on 17 December 2026 against
//! <https://assemblyai.com/docs/streaming/api-spec/streaming-websocket.md>: the EU host
//! `wss://streaming.eu.assemblyai.com/v3/ws`, the bare key in `Authorization` (no `Bearer`), the
//! settings as query parameters (`speech_model`, one of `assemblyai-stt-3-7-realtime`,
//! `assemblyai-stt-3-7-realtime-agent` or `universal-3-6-pro`; `encoding=pcm_s16le`;
//! `sample_rate`; `language_detection`, which only reports each turn's language; and
//! `keyterms_prompt`, at most 100 terms), audio chunks of 20 to 1000 ms, a `Begin` message whose
//! `configuration.model` must match the model asked for (unknown parameters are ignored), `Turn`
//! messages that supersede the last of their `turn_order`, and `ForceEndpoint` then `Terminate`,
//! answered by the last turn and `Termination`. No `language_codes` is sent: it only biases, and
//! without it the model code-switches. Billing is per second the socket is open. Ported from the
//! app-side client of the closed PR 376.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::sync::oneshot;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

use super::ws::{self, LiveSocket, Step};
use super::{LiveSession, SpeechProvider, Transcript};
use crate::audio::{SAMPLE_RATE, pcm_bytes};

pub const KEY_ENV: &str = "ASSEMBLYAI_API_KEY";
pub const DEFAULT_URL: &str = "wss://streaming.eu.assemblyai.com/v3/ws";
pub const DEFAULT_MODEL: &str = "assemblyai-stt-3-7-realtime";
/// The documented limit on keyterms.
const MAX_KEYTERMS: usize = 100;
/// Chunks must hold at least 20 ms: a shorter last piece is padded with silence.
const MIN_CHUNK_SAMPLES: usize = SAMPLE_RATE as usize / 50;
const BEGIN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);

pub struct AssemblyAiSpeech {
    pub key: String,
    pub url: String,
    pub model: String,
    /// Dictionary terms, sent as `keyterms_prompt`.
    pub terms: Vec<String>,
    pub trace: bool,
    /// Wait for the session's `Termination` before `finish` returns (slower; for checking the
    /// account's limit on sessions in a row, not for timing).
    pub wait_close: bool,
}

/// The session URL: model, raw PCM at our rate, each turn's language, and the keyterms.
fn session_url(base: &str, model: &str, terms: &[String]) -> String {
    let separator = if base.contains('?') { '&' } else { '?' };
    let mut url = format!(
        "{base}{separator}speech_model={}&encoding=pcm_s16le&sample_rate={SAMPLE_RATE}\
         &language_detection=true",
        ws::encode(model)
    );
    let terms: Vec<&String> = terms.iter().take(MAX_KEYTERMS).collect();
    if !terms.is_empty() {
        url.push_str("&keyterms_prompt=");
        url.push_str(&ws::encode(&json!(terms).to_string()));
    }
    url
}

/// Keeps the newest text of each turn. The first formatted end of turn after the key release
/// (the answer to `ForceEndpoint`, what the app would paste) goes out on `early` at once; the
/// reading goes on to `Termination`, so the session ends on the provider's side and does not
/// count against its concurrent-session limit while the next dictation opens.
#[derive(Default)]
struct Collector {
    turns: BTreeMap<u64, String>,
    languages: Vec<String>,
    released: Arc<AtomicBool>,
    early: Option<oneshot::Sender<Transcript>>,
}

impl Collector {
    fn on_event(&mut self, event: &str) -> Step {
        let Ok(value) = serde_json::from_str::<Value>(event) else {
            return Step::Continue;
        };
        match value["type"].as_str().unwrap_or_default() {
            "Turn" => {
                let order = value["turn_order"].as_u64().unwrap_or_default();
                let text = value["transcript"].as_str().unwrap_or_default().trim();
                // A formatted end of turn replaces anything earlier; a partial only fills a gap.
                let ended = value["end_of_turn"].as_bool() == Some(true)
                    && value["turn_is_formatted"].as_bool() == Some(true);
                if ended || !text.is_empty() {
                    self.turns.insert(order, text.to_owned());
                }
                if let Some(language) = value["language_code"].as_str()
                    && ended
                    && !self.languages.iter().any(|l| l == language)
                {
                    self.languages.push(language.to_owned());
                }
                if ended
                    && self.released.load(Ordering::SeqCst)
                    && let Some(early) = self.early.take()
                {
                    let _ = early.send(self.transcript());
                }
                Step::Continue
            }
            "Termination" => self.done(),
            "Error" => Step::Failed(event.to_owned()),
            _ => Step::Continue,
        }
    }

    fn transcript(&self) -> Transcript {
        Transcript {
            text: self
                .turns
                .values()
                .filter(|t| !t.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" "),
            languages: self.languages.clone(),
        }
    }

    fn done(&mut self) -> Step {
        Step::Done(self.transcript())
    }
}

impl SpeechProvider for AssemblyAiSpeech {
    type Live = AssemblyAiLive;

    async fn transcribe_file(&self, _label: &str, _wav: Vec<u8>) -> Result<Transcript> {
        bail!("the AssemblyAI provider only streams (pipeline B)")
    }

    fn supports_upload(&self) -> bool {
        false
    }

    /// Waits for `Begin`, and refuses a session that runs another model than the one asked for.
    async fn open_live(&self, _label: &str) -> Result<AssemblyAiLive> {
        let url = session_url(&self.url, &self.model, &self.terms);
        let (sink, mut stream) = ws::connect(&url, "Authorization", &self.key).await?;
        let begun = async {
            while let Some(message) = stream.next().await {
                match message.context("streaming socket")? {
                    Message::Text(event) => {
                        let value: Value = serde_json::from_str(event.as_str()).unwrap_or_default();
                        match value["type"].as_str() {
                            Some("Begin") => return Ok(value),
                            Some("Error") => bail!("the provider reported a failure: {event}"),
                            _ => {}
                        }
                    }
                    Message::Close(frame) => bail!("the socket closed before Begin: {frame:?}"),
                    _ => {}
                }
            }
            bail!("the socket ended before Begin")
        };
        let begin = timeout(BEGIN_TIMEOUT, begun)
            .await
            .context("the session did not start in time")??;
        if let Some(model) = begin["configuration"]["model"].as_str()
            && model != self.model
        {
            bail!("asked for {} but the session runs {model}", self.model);
        }
        let released = Arc::new(AtomicBool::new(false));
        let (early, answer) = oneshot::channel();
        let mut collector = Collector {
            released: released.clone(),
            early: Some(early),
            ..Collector::default()
        };
        let reader = ws::read_until_final(stream, self.trace, move |e| collector.on_event(e));
        Ok(AssemblyAiLive(
            LiveSocket::new(sink, tokio::spawn(reader)),
            released,
            answer,
            self.wait_close,
        ))
    }
}

/// The socket, and the flag set at key release.
pub struct AssemblyAiLive(
    LiveSocket,
    Arc<AtomicBool>,
    oneshot::Receiver<Transcript>,
    bool,
);

impl LiveSession for AssemblyAiLive {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<()> {
        let mut chunk = pcm.to_vec();
        if chunk.len() < MIN_CHUNK_SAMPLES {
            chunk.resize(MIN_CHUNK_SAMPLES, 0);
        }
        self.0.send(Message::binary(pcm_bytes(&chunk))).await
    }

    /// Returns the first formatted turn after release; the session runs on to `Termination` in
    /// the background. If the reader ends first (`Termination` or a failure), that is the answer.
    async fn finish(self) -> Result<Transcript> {
        let AssemblyAiLive(socket, released, answer, wait_close) = self;
        released.store(true, Ordering::SeqCst);
        let force = json!({"type": "ForceEndpoint"}).to_string();
        let terminate = json!({"type": "Terminate"}).to_string();
        let mut rest = tokio::spawn(socket.finish(
            vec![Message::text(force), Message::text(terminate)],
            "ForceEndpoint",
        ));
        let transcript = tokio::select! {
            Ok(transcript) = answer => transcript,
            joined = &mut rest => return joined.context("the session task stopped")?,
        };
        if wait_close {
            // The answer is in; the session's own end is waited for, its outcome ignored.
            let _ = rest.await;
        }
        Ok(transcript)
    }
}

#[cfg(test)]
mod tests {
    use super::ws::testserver::{self, Got};
    use super::*;

    #[test]
    fn the_url_carries_model_format_detection_and_terms_as_a_json_list() {
        let url = session_url(DEFAULT_URL, DEFAULT_MODEL, &["HyperMe".to_owned()]);
        assert_eq!(
            url,
            "wss://streaming.eu.assemblyai.com/v3/ws?speech_model=assemblyai-stt-3-7-realtime\
             &encoding=pcm_s16le&sample_rate=24000&language_detection=true\
             &keyterms_prompt=%5B%22HyperMe%22%5D"
        );
        assert!(!session_url(DEFAULT_URL, "m", &[]).contains("keyterms"));
    }

    #[test]
    fn turns_are_joined_in_order_with_the_newest_text_of_each() {
        let mut c = Collector::default();
        let turn = |order: u64, text: &str, ended: bool| {
            json!({"type": "Turn", "turn_order": order, "transcript": text,
                "end_of_turn": ended, "turn_is_formatted": ended, "language_code": "es"})
            .to_string()
        };
        assert_eq!(c.on_event(&turn(0, "hola", false)), Step::Continue);
        c.on_event(&turn(0, "Hola, equipo.", true));
        c.on_event(&turn(1, "mañana a las", false));
        let done = c.on_event(&json!({"type": "Termination"}).to_string());
        assert_eq!(
            done,
            Step::Done(Transcript {
                text: "Hola, equipo. mañana a las".to_owned(),
                languages: vec!["es".to_owned()],
            })
        );
    }

    #[test]
    fn after_release_the_first_formatted_turn_is_the_answer_and_reading_goes_on() {
        let (early, mut answer) = oneshot::channel();
        let mut c = Collector {
            early: Some(early),
            ..Collector::default()
        };
        let ended = |order: u64, text: &str| {
            json!({"type": "Turn", "turn_order": order, "transcript": text,
                "end_of_turn": true, "turn_is_formatted": true})
            .to_string()
        };
        assert_eq!(
            c.on_event(&ended(0, "Hola.")),
            Step::Continue,
            "before release"
        );
        assert!(answer.try_recv().is_err(), "nothing before release");
        c.released.store(true, Ordering::SeqCst);
        assert_eq!(c.on_event(&ended(1, "Adiós.")), Step::Continue);
        assert_eq!(answer.try_recv().unwrap().text, "Hola. Adiós.");
        assert!(matches!(
            c.on_event(&json!({"type": "Termination"}).to_string()),
            Step::Done(_)
        ));
    }

    #[tokio::test]
    async fn a_session_checks_the_model_streams_and_ends_on_termination() {
        let begin = json!({"type": "Begin", "id": "s", "configuration": {"model": DEFAULT_MODEL}});
        let (base, server) = testserver::serve(vec![begin], |got| match got {
            Got::Binary(_) => vec![],
            Got::Json(event) if event["type"] == "ForceEndpoint" => vec![json!({"type": "Turn",
                "turn_order": 0, "transcript": "Hola.", "end_of_turn": true,
                "turn_is_formatted": true, "language_code": "es"})],
            Got::Json(event) if event["type"] == "Terminate" => {
                vec![json!({"type": "Termination"})]
            }
            other => panic!("unexpected client message: {other:?}"),
        })
        .await;
        let stt = AssemblyAiSpeech {
            key: "test-key".to_owned(),
            url: format!("{base}/v3/ws"),
            model: DEFAULT_MODEL.to_owned(),
            terms: vec![],
            trace: false,
            wait_close: false,
        };
        let mut live = stt.open_live("es-01").await.unwrap();
        live.send_audio(&[1]).await.unwrap();
        assert_eq!(live.finish().await.unwrap().text, "Hola.");
        let seen = server.await.unwrap();
        assert_eq!(seen.auth, "test-key", "the bare key, no Bearer");
        assert_eq!(
            seen.got[0],
            Got::Binary(
                vec![0; MIN_CHUNK_SAMPLES * 2]
                    .into_iter()
                    .enumerate()
                    .map(|(i, b)| if i == 0 { 1 } else { b })
                    .collect()
            ),
            "a short chunk is padded to 20 ms"
        );
    }

    #[tokio::test]
    async fn a_session_running_another_model_is_refused() {
        let begin = json!({"type": "Begin", "configuration": {"model": "universal-3-6-pro"}});
        let (base, _server) = testserver::serve(vec![begin], |_| vec![]).await;
        let stt = AssemblyAiSpeech {
            key: "k".to_owned(),
            url: format!("{base}/v3/ws"),
            model: DEFAULT_MODEL.to_owned(),
            terms: vec![],
            trace: false,
            wait_close: false,
        };
        let err = stt.open_live("es-01").await.err().unwrap();
        assert!(
            format!("{err:#}").contains("runs universal-3-6-pro"),
            "{err:#}"
        );
    }
}
