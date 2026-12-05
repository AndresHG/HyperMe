//! The models of a voice command (specs/27-voice-commands, R-8a, R-9, R-21) over any host with
//! an OpenAI-compatible `/chat/completions` endpoint: the classifier on the cleanup role's
//! provider and the tool call on the Commands role's.
//!
//! Requests are not streamed: the card needs the whole call, and the stage timings of
//! `docs/results/2026-11-29-command-stages.md` were taken this way. API shapes checked against
//! Groq's tool use docs and OpenAI's function calling docs on 29 November 2026.
//!
//! Stage 3 can also run on OpenAI's Responses API and Anthropic's Messages API, which call tools
//! while the model reasons ([`ResponsesModel`], [`MessagesModel`]; issue #547). [`FieldsModel`]
//! picks one by the provider's protocol, as the cleanup providers do (spec 96, D-8).

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use hyperme_core::commands::stages::{CommandModel, ModelAnswer};
use hyperme_core::commands::tools::{Tool, ToolCall};
use hyperme_core::traits::Error;
use reqwest::StatusCode;
use serde_json::{Value, json};

use crate::chat::ChatHost;
use crate::cleanup::ChatCleanup;

pub use crate::messages::MessagesModel;
pub use crate::responses::ResponsesModel;

/// The role named in network errors.
pub(crate) const ROLE: &str = "commands";

/// Tokens a model's answers reported, added up since it was built: what a command costs
/// (issue #547, AC-3). Never on the dictation path; the bench reads it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TokenUsage {
    pub input: u64,
    pub output: u64,
}

/// The running count behind [`TokenUsage`].
#[derive(Debug, Default)]
pub(crate) struct Meter {
    input: AtomicU64,
    output: AtomicU64,
}

impl Meter {
    /// Adds `usage[input]` and `usage[output]` from an answer's `usage` object, if there.
    pub(crate) fn add(&self, usage: &Value, input: &str, output: &str) {
        self.input
            .fetch_add(usage[input].as_u64().unwrap_or(0), Ordering::Relaxed);
        self.output
            .fetch_add(usage[output].as_u64().unwrap_or(0), Ordering::Relaxed);
    }

    pub(crate) fn get(&self) -> TokenUsage {
        TokenUsage {
            input: self.input.load(Ordering::Relaxed),
            output: self.output.load(Ordering::Relaxed),
        }
    }
}

/// Posts `body` to `path` on `host`; the status and the text of the answer.
pub(crate) async fn exchange(
    host: &ChatHost,
    path: &str,
    body: &Value,
) -> Result<(StatusCode, String), Error> {
    let response = host.post(ROLE, path, body).await?;
    let status = response.status();
    let text = response.text().await.map_err(|e| host.network(ROLE, &e))?;
    Ok((status, text))
}

/// The error for an answer that is not the JSON expected.
pub(crate) fn unreadable(host: &ChatHost) -> Error {
    host.error(
        hyperme_core::traits::ErrorKind::Other,
        "the answer was not the JSON expected",
    )
}

/// Arguments sent as a JSON string, as OpenAI's APIs do; `None` when they are not JSON.
pub(crate) fn arguments(value: &Value) -> Option<Value> {
    match value {
        Value::String(text) => serde_json::from_str(text).ok(),
        Value::Null => Some(json!({})),
        other => Some(other.clone()),
    }
}

/// One provider and model, for either stage.
pub struct ChatModel {
    /// Shared with cleanup when on the same host, so its warm connection serves the command.
    host: ChatHost,
    model: String,
    /// `None` leaves `reasoning_effort` out of the request.
    pub(crate) reasoning_effort: Option<String>,
    usage: Meter,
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
            usage: Meter::default(),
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

    /// Tokens of the classify and tool-call answers so far (AC-3).
    pub fn usage(&self) -> TokenUsage {
        self.usage.get()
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
        exchange(&self.host, "chat/completions", body).await
    }

    /// Reads a successful answer and counts its tokens.
    fn read(&self, text: &str) -> Result<Value, Error> {
        let answer: Value = serde_json::from_str(text).map_err(|_| unreadable(&self.host))?;
        self.usage
            .add(&answer["usage"], "prompt_tokens", "completion_tokens");
        Ok(answer)
    }
}

impl CommandModel for ChatModel {
    async fn classify(&self, system: &str, user: &str) -> Result<String, Error> {
        let (status, text) = self.post(&self.body(system, user)).await?;
        if !status.is_success() {
            return Err(self.host.failure(status, &text, &self.model));
        }
        let answer = self.read(&text)?;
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
        let answer = self.read(&text)?;
        let mut calls = Vec::new();
        let listed = answer["choices"][0]["message"]["tool_calls"].as_array();
        for call in listed.into_iter().flatten() {
            let function = &call["function"];
            let Some(name) = function["name"].as_str() else {
                return Ok(ModelAnswer::Invalid);
            };
            let Some(arguments) = arguments(&function["arguments"]) else {
                return Ok(ModelAnswer::Invalid);
            };
            calls.push(ToolCall {
                name: name.to_owned(),
                arguments,
            });
        }
        Ok(ModelAnswer::Calls(calls))
    }
}

/// Stage 3's model on whichever protocol its provider speaks (spec 96, D-8: an enum, not a
/// trait object, since the trait returns `impl Future`).
#[derive(Debug)]
pub enum FieldsModel {
    Chat(ChatModel),
    Responses(ResponsesModel),
    Messages(MessagesModel),
}

impl FieldsModel {
    pub fn model(&self) -> &str {
        match self {
            FieldsModel::Chat(m) => m.model(),
            FieldsModel::Responses(m) => m.model(),
            FieldsModel::Messages(m) => m.model(),
        }
    }

    pub fn host(&self) -> &ChatHost {
        match self {
            FieldsModel::Chat(m) => m.host(),
            FieldsModel::Responses(m) => m.host(),
            FieldsModel::Messages(m) => m.host(),
        }
    }

    /// Opens the connection ahead of time (R-34).
    pub async fn warm(&self) -> Result<(), Error> {
        self.host().warm(ROLE, self.model()).await
    }

    /// Tokens of its answers so far (AC-3).
    pub fn usage(&self) -> TokenUsage {
        match self {
            FieldsModel::Chat(m) => m.usage(),
            FieldsModel::Responses(m) => m.usage(),
            FieldsModel::Messages(m) => m.usage(),
        }
    }
}

impl CommandModel for FieldsModel {
    async fn classify(&self, system: &str, user: &str) -> Result<String, Error> {
        match self {
            FieldsModel::Chat(m) => m.classify(system, user).await,
            FieldsModel::Responses(m) => m.classify(system, user).await,
            FieldsModel::Messages(m) => m.classify(system, user).await,
        }
    }

    async fn call_tool(
        &self,
        system: &str,
        user: &str,
        tools: &[&Tool],
    ) -> Result<ModelAnswer, Error> {
        match self {
            FieldsModel::Chat(m) => m.call_tool(system, user, tools).await,
            FieldsModel::Responses(m) => m.call_tool(system, user, tools).await,
            FieldsModel::Messages(m) => m.call_tool(system, user, tools).await,
        }
    }
}
