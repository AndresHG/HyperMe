//! The models of a voice command (specs/27-voice-commands, R-8a, R-9, R-21) over any host with
//! an OpenAI-compatible `/chat/completions` endpoint: the classifier on the cleanup role's
//! provider and the tool call on the Commands role's.
//!
//! Requests are not streamed: the card needs the whole call, and the stage timings of
//! `docs/results/2026-11-29-command-stages.md` were taken this way. API shapes checked against
//! Groq's tool use docs and OpenAI's function calling docs on 29 November 2026.

use std::fmt;

use hyperme_core::commands::stages::{CommandModel, ModelAnswer};
use hyperme_core::commands::tools::{Tool, ToolCall};
use hyperme_core::traits::Error;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::chat::ChatHost;
use crate::cleanup::ChatCleanup;

/// The role named in network errors.
const ROLE: &str = "commands";

/// One provider and model, for either stage.
pub struct ChatModel {
    /// Shared with cleanup when on the same host, so its warm connection serves the command.
    host: ChatHost,
    model: String,
    /// `None` leaves `reasoning_effort` out of the request.
    pub(crate) reasoning_effort: Option<String>,
}

impl fmt::Debug for ChatModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChatModel")
            .field("host", &self.host)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl ChatModel {
    /// A model on its own host. `key` comes from the keychain; empty for a server that needs
    /// none. `reasoning_effort` `off` leaves the field out.
    pub fn new(
        provider: &str,
        endpoint: &str,
        model: &str,
        reasoning_effort: &str,
        key: &str,
    ) -> Result<Self, Error> {
        Ok(Self::on(
            ChatHost::new(provider, endpoint, key)?,
            model,
            reasoning_effort,
        ))
    }

    /// A model on an existing host, sharing its connections.
    pub fn on(host: ChatHost, model: &str, reasoning_effort: &str) -> Self {
        ChatModel {
            host,
            model: model.to_owned(),
            reasoning_effort: (reasoning_effort != "off").then(|| reasoning_effort.to_owned()),
        }
    }

    /// The classifier (C-8): the cleanup provider's model on its own, warm host.
    pub fn classifier_for(cleanup: &ChatCleanup) -> Self {
        Self::on(
            cleanup.host().clone(),
            cleanup.model(),
            cleanup.reasoning_effort(),
        )
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn host(&self) -> &ChatHost {
        &self.host
    }

    /// Opens the connection ahead of time (R-34). Needed only when this host is not cleanup's,
    /// which the cleanup warm-up on key-down already opens.
    pub async fn warm(&self) -> Result<(), Error> {
        self.host.warm(ROLE, &self.model).await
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

    /// Posts `body`; the status and the text of the answer.
    async fn post(&self, body: &Value) -> Result<(StatusCode, String), Error> {
        let response = self.host.post_chat(ROLE, body).await?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|e| self.host.network(ROLE, &e))?;
        Ok((status, text))
    }

    fn unreadable(&self) -> Error {
        self.host.error(
            hyperme_core::traits::ErrorKind::Other,
            "the answer was not the JSON expected",
        )
    }
}

impl CommandModel for ChatModel {
    async fn classify(&self, system: &str, user: &str) -> Result<String, Error> {
        let (status, text) = self.post(&self.body(system, user)).await?;
        if !status.is_success() {
            return Err(self.host.failure(status, &text, &self.model));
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
            return Err(self.host.failure(status, &text, &self.model));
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
