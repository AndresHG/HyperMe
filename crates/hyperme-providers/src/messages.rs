//! Stage 3 of a voice command over Anthropic's Messages API (issue #547, AC-2), so a Claude
//! model can think before it fills the fields. The OpenAI compatibility layer ignores
//! `reasoning_effort`, so it cannot.
//!
//! Checked against platform.claude.com/docs on 5 December 2026:
//! - `POST /messages` with `x-api-key` and `anthropic-version`, `system`, `max_tokens`, and
//!   tools as `name`, `description`, `input_schema`; the answer's `content` holds `tool_use`
//!   blocks with `input` as an object, and `usage` counts `input_tokens` and `output_tokens`
//!   (thinking is billed as output).
//! - Claude Haiku 5.5 and Sonnet 5.5 refuse a thinking budget (`budget_tokens`, a 400). How much
//!   they think is `output_config.effort` with `thinking: {type: "adaptive"}`.
//! - A forced tool (`tool_choice` `any` or `tool`) skips thinking on Haiku 5.5 and is refused on
//!   Sonnet 5.5, so a request that thinks lets the model choose (`auto`); stage 3's prompt says
//!   to call a tool, and an answer without one is invalid and asked again once (R-10).
//! - Haiku 5.5 turns thinking off with `{type: "disabled"}` (then the tool is forced); Sonnet 5.5
//!   refuses that and turns it off with `{type: "between_tools"}`.
//!
//! The effort names map to those settings, so the catalogue, not the code, says which a model
//! takes (spec 96, R-2): `off`, `between-tools`, or an effort such as `low`.

use std::fmt;

use hyperme_core::commands::stages::{CommandModel, ModelAnswer};
use hyperme_core::commands::tools::{Tool, ToolCall};
use hyperme_core::traits::Error;
use serde_json::{Value, json};

use crate::chat::ChatHost;
use crate::commands::{Meter, TokenUsage, exchange, unreadable};

/// Room for the thinking and the call. A command's call is a few hundred tokens; thinking at a
/// low or medium effort stays well under this. An answer cut off here has no `tool_use`, so it
/// is invalid and asked again once.
const MAX_TOKENS: u32 = 8192;

/// How a request thinks, from the configured effort.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Thinking {
    /// `off`: no thinking, the tool forced.
    Off,
    /// `between-tools`: Sonnet 5.5's way to think only between tool calls.
    BetweenTools,
    /// Adaptive thinking at this effort.
    Effort(String),
    /// No `thinking` field: the model's own default (spec 560, R-11c).
    Unset,
}

/// A Claude model behind the Messages API.
pub struct MessagesModel {
    host: ChatHost,
    model: String,
    thinking: Thinking,
    usage: Meter,
}

impl fmt::Debug for MessagesModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MessagesModel")
            .field("host", &self.host)
            .field("model", &self.model)
            .field("thinking", &self.thinking)
            .finish_non_exhaustive()
    }
}

impl MessagesModel {
    /// `key` comes from the keychain. `effort` is `off`, `between-tools`, or an effort.
    pub fn new(
        provider: &str,
        endpoint: &str,
        model: &str,
        effort: &str,
        key: &str,
    ) -> Result<Self, Error> {
        let thinking = match effort {
            "off" => Thinking::Off,
            "between-tools" => Thinking::BetweenTools,
            effort => Thinking::Effort(effort.to_owned()),
        };
        Ok(MessagesModel {
            host: ChatHost::anthropic(provider, endpoint, key)?,
            model: model.to_owned(),
            thinking,
            usage: Meter::default(),
        })
    }

    /// Sends no `thinking` field, so the model's own default applies: a task with no level set
    /// (spec 560, R-11c).
    pub fn leave_thinking_to_provider(mut self) -> Self {
        self.thinking = Thinking::Unset;
        self
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn host(&self) -> &ChatHost {
        &self.host
    }

    pub fn usage(&self) -> TokenUsage {
        self.usage.get()
    }

    fn body(&self, system: &str, user: &str) -> Value {
        let mut body = json!({
            "model": self.model,
            "max_tokens": MAX_TOKENS,
            "system": system,
            "messages": [{"role": "user", "content": user}],
        });
        match &self.thinking {
            Thinking::Off => body["thinking"] = json!({"type": "disabled"}),
            Thinking::BetweenTools => body["thinking"] = json!({"type": "between_tools"}),
            Thinking::Effort(effort) => {
                body["thinking"] = json!({"type": "adaptive"});
                body["output_config"] = json!({ "effort": effort });
            }
            Thinking::Unset => {}
        }
        body
    }

    /// Sends `body`; the answer's JSON, its tokens counted.
    async fn send(&self, body: &Value) -> Result<Value, Error> {
        let (status, text) = exchange(&self.host, "messages", body).await?;
        if !status.is_success() {
            return Err(self.host.failure(status, &text, &self.model));
        }
        let answer: Value = serde_json::from_str(&text).map_err(|_| unreadable(&self.host))?;
        self.usage
            .add(&answer["usage"], "input_tokens", "output_tokens");
        Ok(answer)
    }
}

/// The `content` blocks of `kind`.
fn blocks<'a>(answer: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    answer["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(move |block| block["type"] == kind)
}

impl CommandModel for MessagesModel {
    async fn classify(&self, system: &str, user: &str) -> Result<String, Error> {
        let answer = self.send(&self.body(system, user)).await?;
        Ok(blocks(&answer, "text")
            .filter_map(|b| b["text"].as_str())
            .collect())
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
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.schema,
                })
            })
            .collect();
        // One call per answer: stage 3 refuses several (R-10).
        body["tool_choice"] = match self.thinking {
            Thinking::Off => json!({"type": "any", "disable_parallel_tool_use": true}),
            _ => json!({"type": "auto", "disable_parallel_tool_use": true}),
        };
        let answer = self.send(&body).await?;
        let mut calls = Vec::new();
        for block in blocks(&answer, "tool_use") {
            let Some(name) = block["name"].as_str() else {
                return Ok(ModelAnswer::Invalid);
            };
            calls.push(ToolCall {
                name: name.to_owned(),
                arguments: block["input"].clone(),
            });
        }
        // Words instead of a call: the model chose no tool, which stage 3 never wants.
        if calls.is_empty() {
            return Ok(ModelAnswer::Invalid);
        }
        Ok(ModelAnswer::Calls(calls))
    }
}
