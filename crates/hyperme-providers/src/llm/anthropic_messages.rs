//! The `anthropic-messages` client (spec 560, R-3, R-5, R-11, R-14, R-14a, R-16): Claude through
//! Anthropic's Messages API, so it can think before it answers.
//!
//! Checked against platform.claude.com/docs on 6 December 2026 ("Streaming messages", whose
//! examples send `anthropic-version: 2026-10-21`; the API reference; extended thinking; tool use):
//! - `POST /messages` with `x-api-key`, `anthropic-version: 2026-10-21` (which refuses
//!   `temperature`, `top_p` and `top_k`: none is sent), `model`, `max_tokens` (required),
//!   `system`, `messages`, tools as `{name, description, input_schema}`, `tool_choice`
//!   (`{type: "any"}` forces a call), `thinking` (`{type: "adaptive"}` with
//!   `output_config.effort`, `{type: "disabled"}`, or Sonnet 5.5's `{type: "between_tools"}`).
//! - A tool loop sends the assistant turn back whole: its thinking blocks (with their
//!   `signature`; `redacted_thinking` with its `data`) first, then its `tool_use` blocks, and the
//!   results as `tool_result` blocks in the next user turn (R-14a). What the model wrote before
//!   its calls goes back in that turn too. A later request keeps the tools defined beside those
//!   calls and may say `tool_choice: {type: "none"}` (the tool-use guide: `none` "prevents Claude
//!   from using any tools", and works on every model).
//! - Streamed events (`event:` name, and the same `type` in the `data:` payload):
//!   `message_start` (`message.usage.input_tokens`); `content_block_start` (`index`,
//!   `content_block` of type `text`, `tool_use` with `id` and `name`, `thinking`, or
//!   `redacted_thinking`, which arrives whole); `content_block_delta` (`text_delta.text`,
//!   `input_json_delta.partial_json`, `thinking_delta.thinking`, `signature_delta.signature`);
//!   `content_block_stop`; `message_delta` (`delta.stop_reason`, and `usage.output_tokens`,
//!   cumulative, thinking included; `stop_reason: "max_tokens"` is an answer cut off, an error);
//!   `message_stop` (a stream that closes before it was cut off, an error); `ping`; and `error`
//!   (`error.type`, `error.message`), which may come after the answer started.
//! - Not streamed: `content` blocks of those types, `stop_reason` and `usage`.
//! - An answer held to a form (`Output::Json`), checked 24 December 2026 ("Structured outputs", its
//!   troubleshooting page and "Stop reasons and fallback"): `output_config.format` as
//!   `{type: "json_schema", schema}`, beside `effort`; it takes no name. The JSON is good only with
//!   `end_turn`: `refusal`, `schema_enforcement_failed` (models later than Claude 5.5) and any
//!   other reason go out as they came.
//! - Prompt caching (spec 922, R-46; the prompt caching guide, checked on 24 December 2026):
//!   nothing is cached unless asked. `cache_control: {type: "ephemeral"}` at the top level marks
//!   the last block, and on the system block the tools and the system text; at most 4 marks. A
//!   write costs 1.25 times the input price and a read a tenth or less, for 5 minutes. A prompt
//!   under the model's minimum (512 tokens on the 5.5 models) is answered uncached, with no error.
//!   `usage.input_tokens` leaves out what was read (`cache_read_input_tokens`) and written
//!   (`cache_creation_input_tokens`): the whole prompt is the sum of the three.

use std::collections::BTreeMap;
use std::fmt;

use hyperme_core::config::ReasoningWire;
use hyperme_core::llm::{End, Event, LanguageModel, Message, Opaque, Output, Request, ToolChoice};
use hyperme_core::traits::Error;
use serde_json::{Value, json};

use super::{
    Body, arguments, cut_off, read_events, reported, send, test_request, unsendable, whole,
};
use crate::chat::ChatHost;

/// The output cap when a request sets none (the API requires one): room for thinking and a short
/// answer.
const MAX_TOKENS: u32 = 8192;

/// A Claude model behind the Messages API.
pub struct AnthropicMessages {
    host: ChatHost,
    model: String,
}

impl fmt::Debug for AnthropicMessages {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnthropicMessages")
            .field("host", &self.host)
            .field("model", &self.model)
            .finish()
    }
}

/// Marks the end of a prefix to cache, for the default 5 minutes.
fn cache_mark() -> Value {
    json!({"type": "ephemeral"})
}

/// The token counts of one answer, as the API names them. A stream sends them cumulative, so a
/// later count replaces an earlier one and a missing one leaves it.
#[derive(Default)]
struct Tokens {
    uncached: u64,
    read: u64,
    written: u64,
    output: u64,
}

impl Tokens {
    fn update(&mut self, usage: &Value) {
        for (count, field) in [
            (&mut self.uncached, "input_tokens"),
            (&mut self.read, "cache_read_input_tokens"),
            (&mut self.written, "cache_creation_input_tokens"),
            (&mut self.output, "output_tokens"),
        ] {
            *count = usage[field].as_u64().unwrap_or(*count);
        }
    }

    fn event(&self) -> Event {
        Event::Usage {
            input: self.uncached + self.read + self.written,
            cached: self.read,
            cache_written: self.written,
            output: self.output,
        }
    }
}

/// A content block while its pieces arrive.
enum Block {
    Text,
    ToolUse {
        id: String,
        name: String,
        json: String,
    },
    Thinking {
        thinking: String,
        signature: String,
    },
    /// A block that arrives whole and goes back as it came (`redacted_thinking`).
    Whole(Value),
}

impl AnthropicMessages {
    /// A model on its own host (R-7). `key` comes from the keychain.
    pub fn new(provider: &str, endpoint: &str, model: &str, key: &str) -> Result<Self, Error> {
        let host = ChatHost::anthropic(provider, endpoint, key)?;
        Ok(Self::on(host, model))
    }

    /// A model on an existing Messages host, sharing its connections: cleanup's, when the task
    /// is on the same provider and endpoint (R-7, AC-32).
    pub fn on(host: ChatHost, model: &str) -> Self {
        AnthropicMessages {
            host,
            model: model.to_owned(),
        }
    }

    pub fn host(&self) -> &ChatHost {
        &self.host
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    fn body(&self, request: &Request<'_>) -> Result<Value, Error> {
        let mut messages: Vec<Value> = Vec::new();
        // Consecutive thinking and tool calls make one assistant turn; consecutive results one
        // user turn (R-14a).
        let mut push_block = |role: &str, block: Value| match messages.last_mut() {
            Some(last) if last["role"] == role && last["content"].is_array() => {
                if let Some(content) = last["content"].as_array_mut() {
                    content.push(block);
                }
            }
            _ => messages.push(json!({"role": role, "content": [block]})),
        };
        for m in &request.messages {
            match m {
                Message::User(text) => push_block("user", json!({"type": "text", "text": text})),
                Message::Assistant(text) => {
                    push_block("assistant", json!({"type": "text", "text": text}));
                }
                Message::Reasoning(item) => push_block("assistant", item.wire().clone()),
                Message::ToolCall {
                    id,
                    name,
                    arguments,
                } => push_block(
                    "assistant",
                    json!({"type": "tool_use", "id": id, "name": name, "input": arguments}),
                ),
                Message::ToolResult { id, content } => push_block(
                    "user",
                    json!({"type": "tool_result", "tool_use_id": id, "content": content}),
                ),
            }
        }
        let mut body = json!({
            "model": self.model,
            "max_tokens": request.max_output_tokens.unwrap_or(MAX_TOKENS),
            "messages": messages,
        });
        // Only a tool loop reads back what it caches. A request of one round (cleanup, a command's
        // stages, mail, which offers no tools) would pay for a write and never read it. The loop's
        // first round asks too: that write is what the second one reads.
        let in_loop = request.pass_back_reasoning && !request.tools.is_empty();
        if in_loop && request.tool_choice == ToolChoice::Auto {
            body["cache_control"] = cache_mark();
        }
        if !request.system.is_empty() {
            // The last round's `tool_choice` drops the cached messages but not the tools and the
            // system text, so these have a mark of their own, the only one that round sends.
            body["system"] = if in_loop {
                json!([{"type": "text", "text": request.system, "cache_control": cache_mark()}])
            } else {
                json!(request.system)
            };
        }
        if request.stream {
            body["stream"] = json!(true);
        }
        match &request.reasoning {
            ReasoningWire::Omit => {}
            ReasoningWire::Disabled => body["thinking"] = json!({"type": "disabled"}),
            ReasoningWire::BetweenTools => body["thinking"] = json!({"type": "between_tools"}),
            ReasoningWire::Adaptive(level) => {
                body["thinking"] = json!({"type": "adaptive"});
                body["output_config"] = json!({ "effort": level });
            }
            other @ ReasoningWire::Effort(_) => {
                return Err(unsendable(&self.host, &self.model, other));
            }
        }
        if !request.tools.is_empty() {
            body["tools"] = request
                .tools
                .iter()
                .map(|tool| {
                    json!({
                        "name": tool.name,
                        "description": tool.description,
                        "input_schema": tool.schema,
                    })
                })
                .collect();
            // A forced tool skips or refuses thinking, so only a request that does not think
            // forces one; one that thinks lets the model choose, and stage 3 asks again once
            // when it calls none (spec 27, R-10; R-15). Either way, one call at most.
            match request.tool_choice {
                ToolChoice::Required if self.forces_call(request) => {
                    body["tool_choice"] = json!({"type": "any", "disable_parallel_tool_use": true});
                }
                ToolChoice::Required => {
                    body["tool_choice"] =
                        json!({"type": "auto", "disable_parallel_tool_use": true});
                }
                ToolChoice::Auto => {}
                // The tools stay defined beside earlier calls; the model may call none.
                ToolChoice::None => body["tool_choice"] = json!({"type": "none"}),
            }
        }
        Ok(body)
    }

    /// `fields` with the form the request asks for, if any, beside the effort already there.
    fn formed(&self, request: &Request<'_>, mut fields: Value) -> Result<Body, Error> {
        let Output::Json { schema, .. } = request.output else {
            return Ok(Body::plain(fields));
        };
        let effort = match fields["output_config"].take()["effort"].take() {
            Value::Null => String::new(),
            effort => format!(r#""effort":{effort},"#),
        };
        if let Some(fields) = fields.as_object_mut() {
            fields.remove("output_config");
        }
        let config = format!(r#"{{{effort}"format":{{"type":"json_schema","schema":{schema}}}}}"#);
        Body::with_form(&self.host, fields, "output_config", config)
    }

    /// The event of one whole content block.
    fn block(block: &Value, on_event: &mut (dyn FnMut(Event) + Send)) {
        match block["type"].as_str() {
            Some("text") => {
                if let Some(text) = block["text"].as_str().filter(|t| !t.is_empty()) {
                    on_event(Event::Text(text.to_owned()));
                }
            }
            Some("tool_use") => on_event(Event::ToolCall {
                id: block["id"].as_str().unwrap_or_default().to_owned(),
                name: block["name"].as_str().unwrap_or_default().to_owned(),
                arguments: if block["input"].is_object() {
                    block["input"].clone()
                } else {
                    json!({})
                },
            }),
            Some("thinking" | "redacted_thinking") => {
                on_event(Event::Reasoning(Opaque::new(block.clone())));
            }
            _ => {}
        }
    }
}

/// Why the answer ended, or `None` when the output cap cut it off.
fn end(reason: &str) -> Option<End> {
    match reason {
        "end_turn" | "stop_sequence" => Some(End::Stop),
        "tool_use" => Some(End::ToolUse),
        "max_tokens" => None,
        other => Some(End::Other(other.to_owned())),
    }
}

impl LanguageModel for AnthropicMessages {
    fn provider(&self) -> &str {
        self.host.provider()
    }

    fn model(&self) -> &str {
        &self.model
    }

    async fn stream(
        &self,
        request: &Request<'_>,
        on_event: &mut (dyn FnMut(Event) + Send),
    ) -> Result<(), Error> {
        let body = self.formed(request, self.body(request)?)?;
        let (host, role, output) = (&self.host, request.role, request.output);
        let response = send(host, role, "messages", &body, &self.model, output).await?;
        if !request.stream {
            let answer = whole(&self.host, request.role, response).await?;
            for block in answer["content"].as_array().into_iter().flatten() {
                Self::block(block, on_event);
            }
            let mut tokens = Tokens::default();
            tokens.update(&answer["usage"]);
            on_event(tokens.event());
            if let Some(reason) = answer["stop_reason"].as_str() {
                let end = end(reason).ok_or_else(|| cut_off(&self.host, &self.model))?;
                on_event(Event::End(end));
            }
            return Ok(());
        }
        let mut blocks: BTreeMap<u64, Block> = BTreeMap::new();
        let mut tokens = Tokens::default();
        let mut finished = None;
        let (host, role, model) = (&self.host, request.role, self.model.as_str());
        read_events(host, role, model, true, response, |event| {
            let index = event["index"].as_u64().unwrap_or(0);
            match event["type"].as_str().unwrap_or_default() {
                "message_start" => tokens.update(&event["message"]["usage"]),
                "content_block_start" => {
                    let start = &event["content_block"];
                    let block = match start["type"].as_str() {
                        Some("tool_use") => Block::ToolUse {
                            id: start["id"].as_str().unwrap_or_default().to_owned(),
                            name: start["name"].as_str().unwrap_or_default().to_owned(),
                            json: String::new(),
                        },
                        Some("thinking") => Block::Thinking {
                            thinking: start["thinking"].as_str().unwrap_or_default().to_owned(),
                            signature: start["signature"].as_str().unwrap_or_default().to_owned(),
                        },
                        Some("redacted_thinking") => Block::Whole(start.clone()),
                        _ => Block::Text,
                    };
                    blocks.insert(index, block);
                }
                "content_block_delta" => {
                    let delta = &event["delta"];
                    match (delta["type"].as_str(), blocks.get_mut(&index)) {
                        (Some("text_delta"), _) => {
                            if let Some(text) = delta["text"].as_str().filter(|t| !t.is_empty()) {
                                on_event(Event::Text(text.to_owned()));
                            }
                        }
                        (Some("input_json_delta"), Some(Block::ToolUse { json, .. })) => {
                            json.push_str(delta["partial_json"].as_str().unwrap_or_default());
                        }
                        (Some("thinking_delta"), Some(Block::Thinking { thinking, .. })) => {
                            thinking.push_str(delta["thinking"].as_str().unwrap_or_default());
                        }
                        (Some("signature_delta"), Some(Block::Thinking { signature, .. })) => {
                            signature.push_str(delta["signature"].as_str().unwrap_or_default());
                        }
                        _ => {}
                    }
                }
                "content_block_stop" => match blocks.remove(&index) {
                    Some(Block::ToolUse { id, name, json }) => on_event(Event::ToolCall {
                        id,
                        name,
                        arguments: arguments(&json),
                    }),
                    Some(Block::Thinking {
                        thinking,
                        signature,
                    }) => on_event(Event::Reasoning(Opaque::new(json!({
                        "type": "thinking",
                        "thinking": thinking,
                        "signature": signature,
                    })))),
                    Some(Block::Whole(block)) => on_event(Event::Reasoning(Opaque::new(block))),
                    Some(Block::Text) | None => {}
                },
                "message_delta" => {
                    if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                        finished =
                            Some(end(reason).ok_or_else(|| cut_off(&self.host, &self.model))?);
                    }
                    // Cumulative, so the last one counts.
                    tokens.update(&event["usage"]);
                }
                "message_stop" => {
                    on_event(tokens.event());
                    if let Some(end) = finished.take() {
                        on_event(Event::End(end));
                    }
                    return Ok(true);
                }
                "error" => {
                    let what = event["error"]["message"].as_str().unwrap_or("an error");
                    return Err(reported(&self.host, &self.model, what));
                }
                _ => {}
            }
            Ok(false)
        })
        .await?;
        Ok(())
    }

    fn forces_call(&self, request: &Request<'_>) -> bool {
        // A forced tool (`{type: "any"}`) only for a request that does not think.
        request.tool_choice == ToolChoice::Required
            && request.reasoning == ReasoningWire::Disabled
            && !request.tools.is_empty()
    }

    async fn warm(&self) -> Result<(), Error> {
        self.host.warm(super::ROLE, &self.model).await
    }

    async fn check(&self) -> Result<(), Error> {
        self.stream(&test_request(), &mut |_| {}).await
    }
}
