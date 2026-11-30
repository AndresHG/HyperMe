//! Speech as one upload on key release: an OpenAI-compatible `/audio/transcriptions` endpoint,
//! for Groq's Whisper (research track of 30 November 2026,
//! `docs/research/2026-11-30-speech-options.md`). It does not stream: the session keeps the
//! audio and sends it whole when the key is released.
//!
//! Checked on 30 November 2026 against <https://console.groq.com/docs/speech-to-text> and
//! <https://console.groq.com/docs/api-reference>: `POST {base}/audio/transcriptions`, Bearer
//! auth, multipart fields `file`, `model`, `prompt` (at most 224 tokens, "to guide the model's
//! style or specify how to spell unfamiliar words"), `response_format` and `temperature`; WAV is
//! taken and resampled to 16 kHz mono on the server; at most 25 MB on the free tier; billed
//! for at least 10 s a request. Not stated there: whether `verbose_json` names the language;
//! this reads `language` when it does. No `language` is sent (Phase 1 R-10).

use std::fmt;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use hyperme_core::config;
use hyperme_core::traits::{Error, ErrorKind, LiveSession, SpeechProvider, Transcript};
use reqwest::StatusCode;
use serde_json::Value;

use crate::speechmatics::SAMPLE_RATE;
use crate::ws::{auth_error, provider_error};

/// The whole request, upload and answer, for a dictation of up to a minute; longer ones get a
/// second more for each [`BYTES_PER_EXTRA_SECOND`] of audio.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const BYTES_PER_EXTRA_SECOND: usize = 250_000;
/// Groq takes files up to 25 MB on the free tier: about 8 minutes at 24 kHz.
pub const MAX_UPLOAD_BYTES: usize = 24 * 1024 * 1024;
/// Whisper's prompt holds 224 tokens. Unusual names can run under two characters a token, so
/// the list stops at whole names within this many characters.
pub const PROMPT_MAX_CHARS: usize = 300;
const BOUNDARY: &str = "hyperme-upload-7d1f0c4b9a";

/// The upload provider: one request per dictation, on key release.
pub struct Upload {
    /// The provider name from the config, used in messages (R-21).
    provider: String,
    url: String,
    model: String,
    key: String,
    /// The prompt made of the dictionary's written forms.
    prompt: Mutex<String>,
    /// Shared by every dictation, so the connection is kept between them.
    http: reqwest::Client,
}

impl fmt::Debug for Upload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Upload")
            .field("url", &self.url)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl Upload {
    /// `key` comes from the keychain; it is sent only in the request's header.
    pub fn new(config: &config::Speech, key: String) -> Result<Self, Error> {
        let http = reqwest::Client::builder().build().map_err(|e| {
            provider_error(
                &config.provider,
                ErrorKind::Other,
                format!("could not start the HTTP client: {e}"),
            )
        })?;
        Ok(Upload {
            provider: config.provider.clone(),
            url: format!(
                "{}/audio/transcriptions",
                config.endpoint.trim_end_matches('/')
            ),
            model: config.model.clone(),
            key,
            prompt: Mutex::new(String::new()),
            http,
        })
    }
}

/// The names as a prompt: "Names: A, B, C." with whole names up to [`PROMPT_MAX_CHARS`], or
/// empty without any.
pub fn prompt(terms: &[String]) -> String {
    let mut names = String::new();
    for term in terms.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        let extra = if names.is_empty() { 0 } else { 2 } + term.len();
        if "Names: .".len() + names.len() + extra > PROMPT_MAX_CHARS {
            break;
        }
        if !names.is_empty() {
            names.push_str(", ");
        }
        names.push_str(term);
    }
    if names.is_empty() {
        names
    } else {
        format!("Names: {names}.")
    }
}

/// Mono 16-bit PCM at [`SAMPLE_RATE`] as a WAV file.
pub fn wav(pcm: &[i16]) -> Vec<u8> {
    let data = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for sample in pcm {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// The multipart body: the WAV, the model, `verbose_json` for the language, temperature 0, and
/// the prompt when there is one.
fn body(model: &str, prompt: &str, audio: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(audio.len() + 1024);
    let mut field = |name: &str, value: &str| {
        out.extend_from_slice(
            format!(
                "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    };
    field("model", model);
    field("response_format", "verbose_json");
    field("temperature", "0");
    if !prompt.is_empty() {
        field("prompt", prompt);
    }
    out.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"dictation.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
        )
        .as_bytes(),
    );
    out.extend_from_slice(audio);
    out.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    out
}

/// The language as a code: Whisper names it ("spanish") where OpenAI's API does.
fn language_code(language: &str) -> Option<String> {
    let language = language.trim().to_lowercase();
    match language.as_str() {
        "" => None,
        "spanish" => Some("es".to_owned()),
        "english" => Some("en".to_owned()),
        code if code.len() == 2 => Some(code.to_owned()),
        _ => None,
    }
}

impl SpeechProvider for Upload {
    type Session = UploadSession;

    /// Nothing goes out until the key is released.
    async fn open(&self) -> Result<UploadSession, Error> {
        Ok(UploadSession {
            provider: self.provider.clone(),
            url: self.url.clone(),
            model: self.model.clone(),
            key: self.key.clone(),
            prompt: self
                .prompt
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
            http: self.http.clone(),
            pcm: Vec::new(),
        })
    }

    fn set_terms(&self, terms: &[String]) {
        *self.prompt.lock().unwrap_or_else(PoisonError::into_inner) = prompt(terms);
    }
}

/// One dictation: the audio so far.
pub struct UploadSession {
    provider: String,
    url: String,
    model: String,
    key: String,
    prompt: String,
    http: reqwest::Client,
    pcm: Vec<i16>,
}

impl fmt::Debug for UploadSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadSession")
            .field("samples", &self.pcm.len())
            .finish_non_exhaustive()
    }
}

impl LiveSession for UploadSession {
    async fn send_audio(&mut self, pcm: &[i16]) -> Result<(), Error> {
        self.pcm.extend_from_slice(pcm);
        Ok(())
    }

    /// R-9: uploads the audio and returns the transcript. No audio, no request.
    async fn finish(self) -> Result<Transcript, Error> {
        if self.pcm.is_empty() {
            return Ok(Transcript {
                text: String::new(),
                language: None,
                via: None,
            });
        }
        let provider = &self.provider;
        let audio = wav(&self.pcm);
        if audio.len() > MAX_UPLOAD_BYTES {
            return Err(provider_error(
                provider,
                ErrorKind::Other,
                "the dictation is too long to upload (about 8 minutes at most)",
            ));
        }
        let minute = 60 * SAMPLE_RATE as usize * 2;
        let extra = audio.len().saturating_sub(minute) / BYTES_PER_EXTRA_SECOND;
        let response = self
            .http
            .post(&self.url)
            .timeout(REQUEST_TIMEOUT + Duration::from_secs(extra as u64))
            .bearer_auth(&self.key)
            .header(
                "Content-Type",
                format!("multipart/form-data; boundary={BOUNDARY}"),
            )
            .body(body(&self.model, &self.prompt, &audio))
            .send()
            .await
            .map_err(|e| {
                let what = if e.is_timeout() {
                    "the request timed out".to_owned()
                } else {
                    format!("could not connect: {}", e.without_url())
                };
                provider_error(provider, ErrorKind::Network, what)
            })?;
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED {
            return Err(auth_error(provider));
        }
        let text = response.text().await.map_err(|e| {
            provider_error(
                provider,
                ErrorKind::Network,
                format!("the connection dropped: {}", e.without_url()),
            )
        })?;
        let value: Value = serde_json::from_str(&text).unwrap_or_default();
        if !status.is_success() {
            let message = value["error"]["message"]
                .as_str()
                .unwrap_or("the request failed");
            let kind = if status == StatusCode::TOO_MANY_REQUESTS {
                ErrorKind::Busy
            } else {
                ErrorKind::Other
            };
            return Err(provider_error(
                provider,
                kind,
                format!("HTTP {}: {message}", status.as_u16()),
            ));
        }
        let Some(transcript) = value["text"].as_str() else {
            return Err(provider_error(
                provider,
                ErrorKind::Other,
                "the answer has no text",
            ));
        };
        Ok(Transcript {
            text: transcript.trim().to_owned(),
            language: value["language"].as_str().and_then(language_code),
            via: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_keeps_whole_names_within_the_limit() {
        assert_eq!(prompt(&[]), "");
        let names = ["HyperMe".to_owned(), " Soniox ".to_owned()];
        assert_eq!(prompt(&names), "Names: HyperMe, Soniox.");
        let many: Vec<String> = (0..200).map(|n| format!("Name{n:03}")).collect();
        let long = prompt(&many);
        assert!(long.len() <= PROMPT_MAX_CHARS, "{}", long.len());
        assert!(long.ends_with('.') && !long.contains(", ."), "{long}");
    }

    #[test]
    fn whisper_language_names_become_codes() {
        assert_eq!(language_code("Spanish").as_deref(), Some("es"));
        assert_eq!(language_code("english").as_deref(), Some("en"));
        assert_eq!(language_code("es").as_deref(), Some("es"));
        assert_eq!(language_code("klingon"), None);
    }

    #[test]
    fn wav_header_is_mono_16_bit_at_the_app_rate() {
        let file = wav(&[1, -1]);
        assert_eq!(file.len(), 48);
        assert_eq!(&file[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(file[24..28].try_into().unwrap()), 24_000);
        assert_eq!(&file[44..], &[1, 0, 0xff, 0xff]);
    }
}
