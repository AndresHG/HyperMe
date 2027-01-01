//! The `openai-responses` client (spec 560, R-3, R-5, R-11a, R-14, R-61): OpenAI's own models
//! through the Responses API.
//!
//! Checked on 6 December 2026 against developers.openai.com (guides "Streaming API responses",
//! "Function calling" and "Reasoning") and the event and item types of the official
//! `openai-python` SDK (`src/openai/types/responses/`, main branch), since the streaming
//! reference page names events by class:
//! - `POST /responses` with `model`, `instructions`, `input` (messages `{role, content}`, and
//!   items `{type: "function_call", call_id, name, arguments}` and
//!   `{type: "function_call_output", call_id, output}`), function tools `{type: "function",
//!   name, description, parameters}`, `tool_choice: "required"`, `reasoning: {effort}`,
//!   `max_output_tokens`, `stream`.
//! - `store: false` on every request (R-61), so OpenAI keeps nothing; reasoning then comes back
//!   only as `encrypted_content` on `reasoning` items. `include: ["reasoning.encrypted_content"]`
//!   is sent as R-14 asks, only on a request that passes reasoning back in a tool loop (Chat and
//!   email: `Request::pass_back_reasoning`); cleanup, the classifier and stage 3 send none
//!   (issue #641). The create reference (checked 10 December 2026) lists it: "Includes an
//!   encrypted version of reasoning tokens in reasoning item outputs." The reasoning guide
//!   says `include` is now a legacy value the API still accepts and no longer requires. The
//!   guide: "pass back the reasoning items returned with the
//!   function calls along with the tool outputs", so a reasoning item goes back in `input` as it
//!   came, before its function calls.
//! - The conversation-state guide (checked 6 December 2026): "For stateless reasoning-model
//!   requests, preserve every item in the response's `output` array", and its `store: false`
//!   example replays `response.output` whole. The SDK's function-call input type makes `id`
//!   optional and `call_id` required, and some of the function-calling guide's examples replay a
//!   call without its `id`; none says that is safe with `store: false`. So a call goes back as it
//!   was returned, with its own `id` (`fc_…`): the client hands its item back opaque beside the
//!   call, and the next request takes the `id` from it.
//! - Streamed events (each `data:` payload names its `type`; a stream that closes before
//!   `response.completed` was cut off, an error): `response.output_text.delta`
//!   (`delta`); `response.output_item.done` (`item`: a `function_call` with `call_id`, `name`
//!   and the whole `arguments` string, or a `reasoning` item with `id`, `summary` and
//!   `encrypted_content`); `response.completed` (`response.usage` with `input_tokens` and
//!   `output_tokens`, reasoning counted as output); `response.failed` (`response.error` with
//!   `code` and `message`); `response.incomplete` (`response.incomplete_details.reason`);
//!   `error` (`code`, `message`). `response.function_call_arguments.delta` and `.done` are not
//!   needed: `response.output_item.done` carries the whole call. Others are skipped.
//! - Not streamed: the same `output` items, `status` (`completed`, `incomplete`, `failed`) and
//!   `usage`. With any other status, or none, the answer did not finish.
//! - An answer held to a form (`Output::Json`), checked 24 December 2026 (the guide "Structured
//!   Outputs" and the SDK's types): `text.format` as `{type: "json_schema", name, strict: true,
//!   schema}`. A refusal is a `refusal` part in the message's `content`
//!   (`response.refusal.delta` streamed) of a response that completes.
//! - Prompt caching (spec 922, R-46; the prompt caching guide, checked on 24 December 2026):
//!   automatic, so no field is sent; `prompt_cache_key` "is not needed to optimize caching" from
//!   GPT-5.6 on. `usage.input_tokens_details` holds `cached_tokens` and `cache_write_tokens`, both
//!   parts of `input_tokens`.

use std::fmt;

use hyperme_core::config::ReasoningWire;
use hyperme_core::llm::{End, Event, LanguageModel, Message, Opaque, Output, Request, ToolChoice};
use hyperme_core::traits::{Error, ErrorKind};
use serde_json::{Value, json};

use super::{
    Body, FILTERED, REFUSED, arguments, declined, read_events, reported, send, stopped,
    test_request, unsendable, whole,
};
use crate::chat::ChatHost;

/// A model behind the Responses API.
pub struct OpenAiResponses {
    host: ChatHost,
    model: String,
}

impl fmt::Debug for OpenAiResponses {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiResponses")
            .field("host", &self.host)
            .field("model", &self.model)
            .finish()
    }
}

impl OpenAiResponses {
    /// A model on its own host (R-7). `key` comes from the keychain.
    pub fn new(provider: &str, endpoint: &str, model: &str, key: &str) -> Result<Self, Error> {
        Ok(Self::on(ChatHost::new(provider, endpoint, key)?, model))
    }

    /// A model on an existing host, sharing its connections: cleanup's, when the task is on the
    /// same provider and endpoint (R-7, AC-32).
    pub fn on(host: ChatHost, model: &str) -> Self {
        OpenAiResponses {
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
        // A call's own item came back opaque beside its call: it lends the call its `id`, so the
        // call is replayed as it was returned, and is not sent twice.
        let item_ids: Vec<(&Value, &Value)> = request
            .messages
            .iter()
            .filter_map(|m| match m {
                Message::Reasoning(item) if item.wire()["type"] == "function_call" => {
                    Some((&item.wire()["call_id"], &item.wire()["id"]))
                }
                _ => None,
            })
            .collect();
        let input: Vec<Value> = request
            .messages
            .iter()
            .filter_map(|m| match m {
                Message::User(text) => Some(json!({"role": "user", "content": text})),
                Message::Assistant(text) => Some(json!({"role": "assistant", "content": text})),
                Message::ToolCall {
                    id,
                    name,
                    arguments,
                } => {
                    let mut call = json!({"type": "function_call", "call_id": id, "name": name,
                        "arguments": arguments.to_string()});
                    if let Some((_, item_id)) = item_ids
                        .iter()
                        .find(|(call_id, item_id)| *call_id == id && item_id.is_string())
                    {
                        call["id"] = (*item_id).clone();
                    }
                    Some(call)
                }
                Message::ToolResult { id, content } => {
                    Some(json!({"type": "function_call_output", "call_id": id, "output": content}))
                }
                Message::Reasoning(item) if item.wire()["type"] == "function_call" => None,
                Message::Reasoning(item) => Some(item.wire().clone()),
            })
            .collect();
        let mut body = json!({
            "model": self.model,
            "input": input,
            "store": false,
        });
        // Only a tool loop passes thinking back (R-14); nothing else asks for it (issue #641).
        if request.pass_back_reasoning {
            body["include"] = json!(["reasoning.encrypted_content"]);
        }
        if !request.system.is_empty() {
            body["instructions"] = json!(request.system);
        }
        if request.stream {
            body["stream"] = json!(true);
        }
        match &request.reasoning {
            ReasoningWire::Omit => {}
            ReasoningWire::Effort(word) => body["reasoning"] = json!({ "effort": word }),
            other => return Err(unsendable(&self.host, &self.model, other)),
        }
        if !request.tools.is_empty() {
            body["tools"] = request
                .tools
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
            match request.tool_choice {
                ToolChoice::Auto => {}
                ToolChoice::Required => {
                    body["tool_choice"] = json!("required");
                    body["parallel_tool_calls"] = json!(false);
                }
                ToolChoice::None => body["tool_choice"] = json!("none"),
            }
        }
        if let Some(cap) = request.max_output_tokens {
            body["max_output_tokens"] = json!(cap);
        }
        Ok(body)
    }

    /// `fields` with the form the request asks for, if any.
    fn formed(&self, request: &Request<'_>, fields: Value) -> Result<Body, Error> {
        let Output::Json { name, schema } = request.output else {
            return Ok(Body::plain(fields));
        };
        let text = format!(
            r#"{{"format":{{"type":"json_schema","name":{},"strict":true,"schema":{schema}}}}}"#,
            json!(name)
        );
        Body::with_form(&self.host, fields, "text", text)
    }

    /// The events of one finished output item; whether it was a tool call.
    fn item(item: &Value, on_event: &mut (dyn FnMut(Event) + Send)) -> bool {
        match item["type"].as_str() {
            Some("function_call") => {
                // Its own item, with its `id`, so the next request replays it as returned.
                on_event(Event::Reasoning(Opaque::new(item.clone())));
                on_event(Event::ToolCall {
                    id: item["call_id"].as_str().unwrap_or_default().to_owned(),
                    name: item["name"].as_str().unwrap_or_default().to_owned(),
                    arguments: arguments(item["arguments"].as_str().unwrap_or_default()),
                });
                true
            }
            Some("reasoning") => {
                on_event(Event::Reasoning(Opaque::new(item.clone())));
                false
            }
            _ => false,
        }
    }

    /// Whether `response` is a required call its content filter stopped: an answer with no call,
    /// which stage 3 refuses, not a failure for the fallback (spec 27, "the fallback is for a
    /// failing provider, never for a bad answer"; issue #636). Elsewhere R-1d holds: an error.
    fn filtered_call(&self, request: &Request<'_>, response: &Value) -> bool {
        request.tool_choice == ToolChoice::Required
            && response["status"] == "incomplete"
            && response["incomplete_details"]["reason"] == FILTERED
    }

    /// The error of a failed or cut-off response, or `None` for one that completed (R-1d).
    fn unfinished(&self, response: &Value) -> Option<Error> {
        match response["status"].as_str() {
            Some("failed") => {
                let what = response["error"]["message"].as_str().unwrap_or("it failed");
                Some(reported(&self.host, &self.model, what))
            }
            Some("incomplete") => {
                let why = response["incomplete_details"]["reason"]
                    .as_str()
                    .unwrap_or("unknown");
                let what = format!("the answer was cut off ({why})");
                let mut error = stopped(&self.host, &self.model, &what);
                if why == "max_output_tokens" {
                    error.kind = ErrorKind::CutOff;
                }
                Some(error)
            }
            _ => None,
        }
    }
}

/// Why a completed answer ended.
fn finished(called: bool, refused: bool) -> End {
    if refused {
        End::Other(REFUSED.to_owned())
    } else if called {
        End::ToolUse
    } else {
        End::Stop
    }
}

fn usage(usage: &Value) -> Event {
    Event::Usage {
        input: usage["input_tokens"].as_u64().unwrap_or(0),
        cached: usage["input_tokens_details"]["cached_tokens"]
            .as_u64()
            .unwrap_or(0),
        cache_written: usage["input_tokens_details"]["cache_write_tokens"]
            .as_u64()
            .unwrap_or(0),
        output: usage["output_tokens"].as_u64().unwrap_or(0),
    }
}

impl LanguageModel for OpenAiResponses {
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
        let response = send(host, role, "responses", &body, &self.model, output).await?;
        if !request.stream {
            let answer = whole(&self.host, request.role, response).await?;
            if self.filtered_call(request, &answer) {
                on_event(usage(&answer["usage"]));
                on_event(Event::End(End::Other(FILTERED.to_owned())));
                return Ok(());
            }
            if let Some(error) = self.unfinished(&answer) {
                return Err(error);
            }
            let (mut called, mut refused) = (false, false);
            for item in answer["output"].as_array().into_iter().flatten() {
                if item["type"] == "message" {
                    let mut parts = item["content"].as_array().into_iter().flatten();
                    refused |= parts.any(|c| declined(request, &c["refusal"]));
                    let text: String = item["content"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|c| c["type"] == "output_text")
                        .filter_map(|c| c["text"].as_str())
                        .collect();
                    if !text.is_empty() {
                        on_event(Event::Text(text));
                    }
                }
                called |= Self::item(item, on_event);
            }
            on_event(usage(&answer["usage"]));
            // Not an error: commands, which read whole answers too, take such an answer as it is.
            let end = match answer["status"].as_str() {
                Some("completed") => finished(called, refused),
                status => End::Other(status.unwrap_or("no status").to_owned()),
            };
            on_event(Event::End(end));
            return Ok(());
        }
        let (mut called, mut refused) = (false, false);
        let (host, role, model) = (&self.host, request.role, self.model.as_str());
        read_events(host, role, model, true, response, |event| {
            match event["type"].as_str().unwrap_or_default() {
                "response.output_text.delta" => {
                    if let Some(text) = event["delta"].as_str().filter(|t| !t.is_empty()) {
                        on_event(Event::Text(text.to_owned()));
                    }
                }
                "response.output_item.done" => called |= Self::item(&event["item"], on_event),
                "response.refusal.delta" => refused |= declined(request, &event["delta"]),
                "response.completed" => {
                    on_event(usage(&event["response"]["usage"]));
                    on_event(Event::End(finished(called, refused)));
                    return Ok(true);
                }
                "response.incomplete" if self.filtered_call(request, &event["response"]) => {
                    on_event(usage(&event["response"]["usage"]));
                    on_event(Event::End(End::Other(FILTERED.to_owned())));
                    return Ok(true);
                }
                "response.failed" | "response.incomplete" => {
                    return Err(self.unfinished(&event["response"]).unwrap_or_else(|| {
                        stopped(&self.host, &self.model, "the response did not complete")
                    }));
                }
                "error" => {
                    let what = event["message"].as_str().unwrap_or("an error");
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
        // `tool_choice: "required"` is sent with tools, and the API enforces it.
        request.tool_choice == ToolChoice::Required && !request.tools.is_empty()
    }

    async fn warm(&self) -> Result<(), Error> {
        self.host.warm(super::ROLE, &self.model).await
    }

    async fn check(&self) -> Result<(), Error> {
        self.stream(&test_request(), &mut |_| {}).await
    }
}
