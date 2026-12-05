//! Stage 3 of a voice command over OpenAI's Responses API (issue #547, AC-1): the one OpenAI
//! API that calls tools while the model reasons. Chat Completions calls tools with
//! `gpt-6-luna` only at `reasoning_effort` none (its model page, checked 5 December 2026).
//!
//! API shape checked against developers.openai.com/api/docs/guides/function-calling and
//! guides/reasoning on 5 December 2026: `POST /responses` with `instructions`, `input`, function
//! tools (`type`, `name`, `description`, `parameters`), `tool_choice: "required"` and
//! `reasoning: {effort}`; the answer's `output` holds `function_call` items whose `arguments` is
//! a JSON string, and `usage` counts `input_tokens` and `output_tokens` (reasoning included).
//! `store: false`, so OpenAI keeps no copy of the command.

use std::fmt;

use hyperme_core::commands::stages::{CommandModel, ModelAnswer};
use hyperme_core::commands::tools::{Tool, ToolCall};
use hyperme_core::traits::Error;
use serde_json::{Value, json};

use crate::chat::ChatHost;
use crate::commands::{Meter, TokenUsage, arguments, exchange, unreadable};

/// A model behind the Responses API.
pub struct ResponsesModel {
    host: ChatHost,
    model: String,
    /// `None` (from `off`) leaves `reasoning` out; `none` is sent as written.
    effort: Option<String>,
    usage: Meter,
}

impl fmt::Debug for ResponsesModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResponsesModel")
            .field("host", &self.host)
            .field("model", &self.model)
            .field("effort", &self.effort)
            .finish_non_exhaustive()
    }
}

impl ResponsesModel {
    /// `key` comes from the keychain. `effort` is `off` or one of the model's
    /// `reasoning.effort` values.
    pub fn new(
        provider: &str,
        endpoint: &str,
        model: &str,
        effort: &str,
        key: &str,
    ) -> Result<Self, Error> {
        Ok(ResponsesModel {
            host: ChatHost::new(provider, endpoint, key)?,
            model: model.to_owned(),
            effort: (effort != "off").then(|| effort.to_owned()),
            usage: Meter::default(),
        })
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
            "instructions": system,
            "input": user,
            "store": false,
        });
        if let Some(effort) = &self.effort {
            body["reasoning"] = json!({ "effort": effort });
        }
        body
    }

    /// Sends `body`; the answer's JSON, its tokens counted.
    async fn send(&self, body: &Value) -> Result<Value, Error> {
        let (status, text) = exchange(&self.host, "responses", body).await?;
        if !status.is_success() {
            return Err(self.host.failure(status, &text, &self.model));
        }
        let answer: Value = serde_json::from_str(&text).map_err(|_| unreadable(&self.host))?;
        self.usage
            .add(&answer["usage"], "input_tokens", "output_tokens");
        Ok(answer)
    }
}

/// The `output` items of `kind`.
fn items<'a>(answer: &'a Value, kind: &'a str) -> impl Iterator<Item = &'a Value> + 'a {
    answer["output"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(move |item| item["type"] == kind)
}

impl CommandModel for ResponsesModel {
    async fn classify(&self, system: &str, user: &str) -> Result<String, Error> {
        let answer = self.send(&self.body(system, user)).await?;
        Ok(items(&answer, "message")
            .flat_map(|m| m["content"].as_array().into_iter().flatten())
            .filter(|c| c["type"] == "output_text")
            .filter_map(|c| c["text"].as_str())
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
                    "type": "function",
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.schema,
                })
            })
            .collect();
        body["tool_choice"] = json!("required");
        // One call per answer: stage 3 refuses several (R-10).
        body["parallel_tool_calls"] = json!(false);
        let answer = self.send(&body).await?;
        let mut calls = Vec::new();
        for call in items(&answer, "function_call") {
            let (Some(name), Some(arguments)) =
                (call["name"].as_str(), arguments(&call["arguments"]))
            else {
                return Ok(ModelAnswer::Invalid);
            };
            calls.push(ToolCall {
                name: name.to_owned(),
                arguments,
            });
        }
        // No call (an answer in words, or one cut off as `incomplete`): asked again once.
        if calls.is_empty() {
            return Ok(ModelAnswer::Invalid);
        }
        Ok(ModelAnswer::Calls(calls))
    }
}
