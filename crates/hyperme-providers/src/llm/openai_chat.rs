//! The `openai-chat` client (spec 560, R-3, R-11b, R-11c): OpenAI's chat completions API as Groq,
//! OpenRouter, Gemini's compatibility endpoint and servers on this Mac speak it.
//!
//! Checked against OpenAI's and Groq's chat completions docs on 29 November 2026 (Chat's answers
//! model, `answers.rs`, whose streaming this takes over) and again for this layer on 6 December
//! 2026:
//! - `POST /chat/completions` with `model`, `messages` (`system`, `user`, `assistant` with
//!   `tool_calls`, `tool` with `tool_call_id`), `tools` as `{type: "function", function: {name,
//!   description, parameters}}`, `tool_choice` (`"required"`, `"none"`), `reasoning_effort`,
//!   `max_tokens`; the calls of one turn in one assistant message, with its text as `content`.
//! - Streamed: `stream: true` with `stream_options.include_usage`; each `data:` chunk carries
//!   `choices[0].delta.content` (text), `delta.reasoning` (thinking, skipped: these APIs never
//!   ask for it back), `delta.tool_calls[]` with arguments in pieces by `index`, and
//!   `choices[0].finish_reason` (`length`: the output cap cut it off, an error); a last chunk
//!   holds `usage` (`prompt_tokens`, `completion_tokens`, thinking included); `data: [DONE]` ends
//!   it, and a stream without it ends as it always did. A chunk with `error` is an error after
//!   the answer started (R-1d).
//! - Not streamed: `choices[0].message.content`, `.tool_calls`, `.finish_reason`, and `usage`.
//! - A required call Groq's schema check refuses (its tool use docs, 29 November 2026) is an
//!   HTTP 400 whose body holds `tool_use_failed`: the answer ends with that reason and no call.
//! - An answer held to a form (`Output::Json`), checked 24 December 2026 (OpenAI's create
//!   reference; the structured-outputs pages of Groq and OpenRouter): `response_format` as
//!   `{type: "json_schema", json_schema: {name, strict: true, schema}}`. A refusal comes in
//!   `message.refusal` (`delta.refusal` streamed) and may finish with `stop`. Groq streams no
//!   form. OpenRouter drops the field for a model that cannot do it, unless
//!   `provider.require_parameters` is true: then it refuses the request.
//! - Prompt caching (spec 922, R-46; checked on 24 December 2026 in OpenAI's, Groq's, OpenRouter's
//!   and Gemini's caching guides): automatic for OpenAI's, Groq's and Gemini's models, so no field
//!   is sent. `usage.prompt_tokens_details` holds `cached_tokens` and, on OpenAI and OpenRouter,
//!   `cache_write_tokens`, both parts of `prompt_tokens` (OpenRouter shows that only by its
//!   example). Gemini's compatibility page names no
//!   cached count: without one it reads as 0. OpenRouter's Qwen models cache only blocks marked
//!   `cache_control`; that is not sent, since the other hosts here do not document it.

use std::fmt;

use hyperme_core::config::ReasoningWire;
use hyperme_core::llm::{End, Event, LanguageModel, Message, Output, Request, ToolChoice};
use hyperme_core::traits::Error;
use reqwest::StatusCode;
use serde_json::{Value, json};

use super::{
    Body, CUT_FORM, Calls, OUT_OF_FORM, OUT_OF_FORM_SIGNS, REFUSED, REFUSED_CALL, arguments,
    checked, cut_off, declined, form_failure, read_events, reported, stopped, test_request,
    unsendable, whole,
};
use crate::chat::ChatHost;

/// A model behind chat completions.
pub struct OpenAiChat {
    host: ChatHost,
    model: String,
}

impl fmt::Debug for OpenAiChat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiChat")
            .field("host", &self.host)
            .field("model", &self.model)
            .finish()
    }
}

impl OpenAiChat {
    /// A model on its own host. `key` comes from the keychain; empty for a server that needs
    /// none.
    pub fn new(provider: &str, endpoint: &str, model: &str, key: &str) -> Result<Self, Error> {
        Ok(Self::on(ChatHost::new(provider, endpoint, key)?, model))
    }

    /// A model on an existing host, sharing its connections: cleanup's, when the task is on the
    /// same provider and endpoint (R-7, AC-32).
    pub fn on(host: ChatHost, model: &str) -> Self {
        OpenAiChat {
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
        let mut messages = Vec::new();
        if !request.system.is_empty() {
            messages.push(json!({"role": "system", "content": request.system}));
        }
        for m in &request.messages {
            match m {
                Message::User(text) => messages.push(json!({"role": "user", "content": text})),
                Message::Assistant(text) => {
                    messages.push(json!({"role": "assistant", "content": text}));
                }
                Message::ToolCall {
                    id,
                    name,
                    arguments,
                } => {
                    let call = json!({"id": id, "type": "function",
                        "function": {"name": name, "arguments": arguments.to_string()}});
                    // The calls of one turn go in one assistant message, with what the model wrote
                    // before them as its content. An assistant text right before a call is always
                    // that turn's: an earlier turn's answer is followed by a question.
                    match messages.last_mut() {
                        Some(last) if last["role"] == "assistant" => {
                            match last["tool_calls"].as_array_mut() {
                                Some(calls) => calls.push(call),
                                None => last["tool_calls"] = json!([call]),
                            }
                        }
                        _ => messages.push(
                            json!({"role": "assistant", "content": null, "tool_calls": [call]}),
                        ),
                    }
                }
                Message::ToolResult { id, content } => {
                    messages.push(json!({"role": "tool", "tool_call_id": id, "content": content}));
                }
                // These APIs never ask for the thinking back, and this client never emits it.
                Message::Reasoning(_) => {}
            }
        }
        let mut body = json!({"model": self.model, "messages": messages});
        if request.stream {
            body["stream"] = json!(true);
            if request.usage {
                body["stream_options"] = json!({"include_usage": true});
            }
        }
        match &request.reasoning {
            ReasoningWire::Omit => {}
            ReasoningWire::Effort(word) => body["reasoning_effort"] = json!(word),
            other => return Err(unsendable(&self.host, &self.model, other)),
        }
        if !request.tools.is_empty() {
            body["tools"] = request
                .tools
                .iter()
                .map(|tool| {
                    json!({"type": "function", "function": {
                        "name": tool.name,
                        "description": tool.description,
                        "parameters": tool.schema,
                    }})
                })
                .collect();
            match request.tool_choice {
                ToolChoice::Auto => {}
                ToolChoice::Required => body["tool_choice"] = json!("required"),
                ToolChoice::None => body["tool_choice"] = json!("none"),
            }
        }
        if let Some(cap) = request.max_output_tokens {
            body["max_tokens"] = json!(cap);
        }
        Ok(body)
    }

    /// `fields` with the form the request asks for, if any.
    fn formed(&self, request: &Request<'_>, mut fields: Value) -> Result<Body, Error> {
        let Output::Json { name, schema } = request.output else {
            return Ok(Body::plain(fields));
        };
        // Else a model that cannot keep to a form answers in words, and nothing says so.
        if self.host.provider() == OPENROUTER {
            fields["provider"] = json!({"require_parameters": true});
        }
        let format = format!(
            r#"{{"type":"json_schema","json_schema":{{"name":{},"strict":true,"schema":{schema}}}}}"#,
            json!(name)
        );
        Body::with_form(&self.host, fields, "response_format", format)
    }
}

/// OpenRouter's id in the catalogue.
const OPENROUTER: &str = "openrouter";

/// Why the answer ended, or `None` when the output cap cut it off.
fn end(reason: &str) -> Option<End> {
    match reason {
        "stop" => Some(End::Stop),
        "tool_calls" => Some(End::ToolUse),
        "length" => None,
        other => Some(End::Other(other.to_owned())),
    }
}

fn usage(usage: &Value) -> Event {
    Event::Usage {
        input: usage["prompt_tokens"].as_u64().unwrap_or(0),
        cached: usage["prompt_tokens_details"]["cached_tokens"]
            .as_u64()
            .unwrap_or(0),
        cache_written: usage["prompt_tokens_details"]["cache_write_tokens"]
            .as_u64()
            .unwrap_or(0),
        output: usage["completion_tokens"].as_u64().unwrap_or(0),
    }
}

impl LanguageModel for OpenAiChat {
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
        let response = self
            .host
            .post(request.role, "chat/completions", &body, &self.model)
            .await?;
        // Groq checks a required call against the schema and refuses a bad one this way: an
        // answer with no call to read (spec 27, AC-4f), not a failure.
        if self.forces_call(request) && response.status() == StatusCode::BAD_REQUEST {
            let text = response.text().await.unwrap_or_default();
            if text.contains(REFUSED_CALL) {
                on_event(Event::End(End::Other(REFUSED_CALL.to_owned())));
                return Ok(());
            }
            let text = self.host.redact(&text);
            return Err(self
                .host
                .failure(StatusCode::BAD_REQUEST, &text, &self.model));
        }
        // Groq fails the request when the answer did not keep its form. A rejected key and a rate
        // limit stay with `checked`.
        let status = response.status();
        if request.output != Output::Text
            && !status.is_success()
            && !matches!(
                status,
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
            )
        {
            let text = response.text().await.unwrap_or_default();
            let body: Value = serde_json::from_str(&text).unwrap_or_default();
            if body["error"]["failed_generation"] == CUT_FORM {
                return Err(cut_off(&self.host, &self.model));
            }
            if OUT_OF_FORM_SIGNS.iter().any(|sign| text.contains(sign)) {
                on_event(Event::End(End::Other(OUT_OF_FORM.to_owned())));
                return Ok(());
            }
            return Err(form_failure(&self.host, status, &text, &self.model));
        }
        let response = checked(&self.host, response, &self.model, request.output).await?;
        if !request.stream {
            let answer = whole(&self.host, request.role, response).await?;
            let message = &answer["choices"][0]["message"];
            if let Some(text) = message["content"].as_str().filter(|t| !t.is_empty()) {
                on_event(Event::Text(text.to_owned()));
            }
            for call in message["tool_calls"].as_array().into_iter().flatten() {
                let function = &call["function"];
                on_event(Event::ToolCall {
                    id: call["id"].as_str().unwrap_or_default().to_owned(),
                    name: function["name"].as_str().unwrap_or_default().to_owned(),
                    // A nonstandard server may send an object; it passes through (issue #636).
                    arguments: match &function["arguments"] {
                        Value::Object(_) => function["arguments"].clone(),
                        other => arguments(other.as_str().unwrap_or_default()),
                    },
                });
            }
            if answer["usage"].is_object() {
                on_event(usage(&answer["usage"]));
            }
            // A whole answer is read in one piece, so one with no `finish_reason` is taken as
            // finished; only a stream can close part way (cleanup always streams).
            let mut finished = None;
            if let Some(reason) = answer["choices"][0]["finish_reason"].as_str() {
                finished = Some(end(reason).ok_or_else(|| cut_off(&self.host, &self.model))?);
            }
            if declined(request, &message["refusal"]) {
                finished = Some(End::Other(REFUSED.to_owned()));
            }
            if let Some(end) = finished {
                on_event(Event::End(end));
            }
            return Ok(());
        }
        let mut calls = Calls::new();
        let mut finished = None;
        let mut refused = false;
        // The stream ends with a chunk whose `finish_reason` is set, then `[DONE]`. A stream that
        // closes with neither stopped before the end (issue #641). `[DONE]` alone still ends an
        // answer whole: the docs promise it, not a `finish_reason` on the last chunk.
        let (host, role, model) = (&self.host, request.role, self.model.as_str());
        let done = read_events(host, role, model, false, response, |chunk| {
            if let Some(error) = chunk.get("error") {
                let what = error["message"].as_str().unwrap_or("an error");
                return Err(reported(&self.host, &self.model, what));
            }
            let choice = &chunk["choices"][0];
            let delta = &choice["delta"];
            if let Some(text) = delta["content"].as_str().filter(|t| !t.is_empty()) {
                on_event(Event::Text(text.to_owned()));
            }
            refused |= declined(request, &delta["refusal"]);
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
            if let Some(reason) = choice["finish_reason"].as_str() {
                finished = Some(end(reason).ok_or_else(|| cut_off(&self.host, &self.model))?);
            }
            if chunk["usage"].is_object() {
                on_event(usage(&chunk["usage"]));
            }
            Ok(false)
        })
        .await?;
        if !done && finished.is_none() {
            return Err(stopped(&self.host, &self.model, "the answer ended early"));
        }
        if refused {
            finished = Some(End::Other(REFUSED.to_owned()));
        }
        for pending in calls.into_values() {
            on_event(Event::ToolCall {
                id: pending.id,
                name: pending.name,
                arguments: arguments(&pending.arguments),
            });
        }
        if let Some(end) = finished {
            on_event(Event::End(end));
        }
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
