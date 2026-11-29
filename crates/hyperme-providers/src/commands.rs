//! The models of a voice command (specs/27-voice-commands, R-8a, R-9, R-21) over any host with
//! an OpenAI-compatible `/chat/completions` endpoint: the classifier on the cleanup role's
//! provider and the tool call on the Commands role's.
//!
//! Requests are not streamed: the card needs the whole call, and the stage timings of
//! `docs/results/2026-11-29-command-stages.md` were taken this way. API shapes checked against
//! Groq's tool use docs and OpenAI's function calling docs on 29 November 2026.

use std::fmt;
use std::time::Duration;

use hyperme_core::commands::stages::{CommandModel, ModelAnswer};
use hyperme_core::commands::tools::{Tool, ToolCall};
use hyperme_core::traits::{Error, ErrorKind};
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderValue};
use serde_json::{Value, json};

use crate::cleanup::{model_not_found, provider_error};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// One provider and model, for either stage.
pub struct ChatModel {
    http: reqwest::Client,
    /// The provider name from the config, used in messages (R-21).
    provider: String,
    /// Base URL, without a trailing slash.
    endpoint: String,
    model: String,
    /// `None` leaves `reasoning_effort` out of the request.
    reasoning_effort: Option<String>,
    /// Marked sensitive; `None` for a server that needs no key.
    auth: Option<HeaderValue>,
}

impl fmt::Debug for ChatModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChatModel")
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl ChatModel {
    /// `key` comes from the keychain; empty for a server that needs none. `reasoning_effort`
    /// `off` leaves the field out.
    pub fn new(
        provider: &str,
        endpoint: &str,
        model: &str,
        reasoning_effort: &str,
        key: &str,
    ) -> Result<Self, Error> {
        let auth = if key.is_empty() {
            None
        } else {
            let mut auth = HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| {
                provider_error(
                    provider,
                    ErrorKind::Auth,
                    "the key has characters a header cannot carry. Check it in Settings",
                )
            })?;
            auth.set_sensitive(true);
            Some(auth)
        };
        let http = reqwest::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .map_err(|e| {
                provider_error(
                    provider,
                    ErrorKind::Other,
                    format!("could not set up HTTP: {e}"),
                )
            })?;
        Ok(ChatModel {
            http,
            provider: provider.to_owned(),
            endpoint: endpoint.trim_end_matches('/').to_owned(),
            model: model.to_owned(),
            reasoning_effort: (reasoning_effort != "off").then(|| reasoning_effort.to_owned()),
            auth,
        })
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    fn body(&self, system: &str, user: &str) -> Value {
        let mut body = json!({
            "model": self.model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": user},
            ],
        });
        if let Some(effort) = &self.reasoning_effort {
            body["reasoning_effort"] = json!(effort);
        }
        body
    }

    /// Posts `body`; the status and the text of the answer, or a failure that never shows the
    /// key.
    async fn post(&self, body: &Value) -> Result<(StatusCode, String), Error> {
        let mut request = self
            .http
            .post(format!("{}/chat/completions", self.endpoint))
            .json(body);
        if let Some(auth) = &self.auth {
            request = request.header(AUTHORIZATION, auth.clone());
        }
        let response = request.send().await.map_err(|e| {
            // reqwest's message names the URL, which holds no key.
            provider_error(
                &self.provider,
                ErrorKind::Network,
                format!("could not reach the commands host: {e}"),
            )
        })?;
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            // The body of a 401 can echo part of the key, so it is not read.
            return Err(provider_error(
                &self.provider,
                ErrorKind::Auth,
                "the key was rejected. Check it in Settings",
            ));
        }
        let text = response.text().await.map_err(|e| {
            provider_error(
                &self.provider,
                ErrorKind::Network,
                format!("the answer broke off: {e}"),
            )
        })?;
        Ok((status, text))
    }

    fn failure(&self, status: StatusCode, body: &str) -> Error {
        if model_not_found(status, body) {
            return provider_error(
                &self.provider,
                ErrorKind::Other,
                format!(
                    "the model {} was not found. Pick another in Settings",
                    self.model
                ),
            );
        }
        let body: String = body.chars().take(300).collect();
        provider_error(
            &self.provider,
            ErrorKind::Other,
            format!("HTTP {status}: {}", body.trim()),
        )
    }

    fn unreadable(&self) -> Error {
        provider_error(
            &self.provider,
            ErrorKind::Other,
            "the answer was not the JSON expected",
        )
    }
}

impl CommandModel for ChatModel {
    async fn classify(&self, system: &str, user: &str) -> Result<String, Error> {
        let (status, text) = self.post(&self.body(system, user)).await?;
        if !status.is_success() {
            return Err(self.failure(status, &text));
        }
        let answer: Value = serde_json::from_str(&text).map_err(|_| self.unreadable())?;
        Ok(answer["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or_default()
            .to_owned())
    }

    async fn call_tool(
        &self,
        system: &str,
        user: &str,
        tools: &[&Tool],
    ) -> Result<ModelAnswer, Error> {
        let mut body = self.body(system, user);
        body["tools"] = tools
            .iter()
            .map(|tool| {
                json!({"type": "function", "function": {
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.schema,
                }})
            })
            .collect();
        body["tool_choice"] = json!("required");
        let (status, text) = self.post(&body).await?;
        // Groq checks the call against the schema and refuses a bad one this way.
        if status == StatusCode::BAD_REQUEST && text.contains("tool_use_failed") {
            return Ok(ModelAnswer::Invalid);
        }
        if !status.is_success() {
            return Err(self.failure(status, &text));
        }
        let answer: Value = serde_json::from_str(&text).map_err(|_| self.unreadable())?;
        let mut calls = Vec::new();
        let listed = answer["choices"][0]["message"]["tool_calls"].as_array();
        for call in listed.into_iter().flatten() {
            let function = &call["function"];
            let Some(name) = function["name"].as_str() else {
                return Ok(ModelAnswer::Invalid);
            };
            let arguments = match &function["arguments"] {
                Value::String(text) => match serde_json::from_str(text) {
                    Ok(arguments) => arguments,
                    Err(_) => return Ok(ModelAnswer::Invalid),
                },
                Value::Null => json!({}),
                other => other.clone(),
            };
            calls.push(ToolCall {
                name: name.to_owned(),
                arguments,
            });
        }
        Ok(ModelAnswer::Calls(calls))
    }
}
