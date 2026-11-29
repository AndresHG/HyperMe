//! The answers model of Chat (specs/271-chat, R-14 to R-16, R-24) over any host with an
//! OpenAI-compatible `/chat/completions` endpoint, streamed as server-sent events.
//!
//! Text arrives in `delta.content`, reasoning in `delta.reasoning` (skipped), tool calls in
//! `delta.tool_calls` with their arguments in pieces by `index`, and the token usage in a last
//! chunk when `stream_options.include_usage` is set. Shapes checked against OpenAI's and Groq's
//! chat completions streaming docs on 29 November 2026.

use std::collections::BTreeMap;

use hyperme_core::chat::{AnswerEvent, AnswerModel, Message};
use hyperme_core::commands::tools::Tool;
use hyperme_core::traits::{Error, ErrorKind};
use reqwest::StatusCode;
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;

use crate::cleanup::SseLines;
use crate::commands::ChatModel;

/// The role named in network errors.
const ROLE: &str = "answers";

/// A tool call while its pieces arrive.
#[derive(Default)]
struct Pending {
    id: String,
    name: String,
    arguments: String,
}

fn message(m: &Message) -> Value {
    match m {
        Message::System(text) => json!({"role": "system", "content": text}),
        Message::User(text) => json!({"role": "user", "content": text}),
        Message::Assistant(text) => json!({"role": "assistant", "content": text}),
        Message::ToolCall {
            id,
            name,
            arguments,
        } => json!({"role": "assistant", "content": null, "tool_calls": [{
            "id": id, "type": "function",
            "function": {"name": name, "arguments": arguments.to_string()},
        }]}),
        Message::ToolResult { id, content } => {
            json!({"role": "tool", "tool_call_id": id, "content": content})
        }
    }
}

impl ChatModel {
    fn answers_body(&self, messages: &[Message], tools: &[&Tool]) -> Value {
        let mut body = json!({
            "model": ChatModel::model(self),
            "messages": messages.iter().map(message).collect::<Vec<_>>(),
            "stream": true,
            "stream_options": {"include_usage": true},
        });
        if let Some(effort) = &self.reasoning_effort {
            body["reasoning_effort"] = json!(effort);
        }
        if !tools.is_empty() {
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
        }
        body
    }
}

impl AnswerModel for ChatModel {
    fn model(&self) -> &str {
        // The inherent method: the model name from config.
        ChatModel::model(self)
    }

    async fn stream(
        &self,
        messages: &[Message],
        tools: &[&Tool],
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        let host = self.host();
        let mut response = host
            .post_chat(ROLE, &self.answers_body(messages, tools))
            .await?;
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            // The body of a 401 can echo part of the key, so it is not read.
            return Err(host.failure(status, "", ChatModel::model(self)));
        }
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(host.failure(status, &body, ChatModel::model(self)));
        }
        let mut lines = SseLines::default();
        let mut calls: BTreeMap<u64, Pending> = BTreeMap::new();
        'read: while let Some(bytes) = response.chunk().await.map_err(|e| host.network(ROLE, &e))? {
            for data in lines.push(&bytes) {
                if data == "[DONE]" {
                    break 'read;
                }
                if data.is_empty() {
                    continue;
                }
                let chunk: Value = serde_json::from_str(&data).map_err(|_| {
                    host.error(ErrorKind::Other, "the stream sent a line that is not JSON")
                })?;
                if let Some(error) = chunk.get("error") {
                    let what = error["message"].as_str().unwrap_or("an error").to_owned();
                    return Err(host.error(
                        ErrorKind::Other,
                        format!("the stream reported an error: {what}"),
                    ));
                }
                let delta = &chunk["choices"][0]["delta"];
                if let Some(text) = delta["content"].as_str().filter(|t| !t.is_empty()) {
                    let _ = events.send(AnswerEvent::Text(text.to_owned()));
                }
                for call in delta["tool_calls"].as_array().into_iter().flatten() {
                    let pending = calls
                        .entry(call["index"].as_u64().unwrap_or(0))
                        .or_default();
                    if let Some(id) = call["id"].as_str() {
                        id.clone_into(&mut pending.id);
                    }
                    if let Some(name) = call["function"]["name"].as_str() {
                        pending.name.push_str(name);
                    }
                    if let Some(piece) = call["function"]["arguments"].as_str() {
                        pending.arguments.push_str(piece);
                    }
                }
                if let Some(usage) = chunk.get("usage").filter(|u| u.is_object()) {
                    let _ = events.send(AnswerEvent::Usage {
                        tokens_in: usage["prompt_tokens"].as_u64().unwrap_or(0),
                        tokens_out: usage["completion_tokens"].as_u64().unwrap_or(0),
                    });
                }
            }
        }
        for pending in calls.into_values() {
            let arguments = if pending.arguments.trim().is_empty() {
                json!({})
            } else {
                serde_json::from_str(&pending.arguments).unwrap_or_else(|_| json!({}))
            };
            let _ = events.send(AnswerEvent::ToolCall {
                id: pending.id,
                name: pending.name,
                arguments,
            });
        }
        Ok(())
    }
}
