//! The provider layer's clients (specs/560-provider-layer, R-1 to R-9): one per protocol, each
//! implementing [`LanguageModel`], dispatched through [`AnyModel`] (spec 96, D-8: the trait
//! returns `impl Future`, so no trait objects), and [`AnswersModel`], the one implementation of
//! Chat's [`AnswerModel`] over them (D-2).
//!
//! Every client holds the key in a [`ChatHost`]: a sensitive header, no body read for a 401 or
//! 403, and errors that name the provider and never the key (R-8).

mod anthropic_messages;
mod openai_chat;
mod openai_responses;

use std::collections::BTreeMap;

use hyperme_core::chat::{self, AnswerEvent, AnswerModel};
use hyperme_core::commands::tools::Tool;
use hyperme_core::config::{ModelEntry, ReasoningWire};
use hyperme_core::llm::{Event, LanguageModel, Message, Output, Request, ToolChoice};
use hyperme_core::traits::{Error, ErrorKind};
use reqwest::StatusCode;
use serde::ser::{Serialize, SerializeMap, Serializer};
use serde_json::value::RawValue;
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;

pub use anthropic_messages::AnthropicMessages;
pub use openai_chat::OpenAiChat;
pub use openai_responses::OpenAiResponses;

use crate::chat::{ChatHost, says_too_long, too_long};
use crate::cleanup::SseLines;

/// What a task's host is for, in network errors.
pub(crate) const ROLE: &str = "tasks";

/// Posts `body` to `path` and passes a successful answer through. A rejected key's body is never
/// read: it can echo part of the key (R-8). Another failure's body is read for its message.
/// `role` names what the request is for in a network error, and `output` what it asks for.
async fn send(
    host: &ChatHost,
    role: &str,
    path: &str,
    body: &impl Serialize,
    model: &str,
    output: Output<'_>,
) -> Result<reqwest::Response, Error> {
    let response = host.post(role, path, body, model).await?;
    checked(host, response, model, output).await
}

/// Passes a successful answer through, as [`send`] does.
async fn checked(
    host: &ChatHost,
    response: reqwest::Response,
    model: &str,
    output: Output<'_>,
) -> Result<reqwest::Response, Error> {
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return Err(host.failure(status, "", model));
    }
    if !status.is_success() {
        host.note_limit(&response, model);
        let text = response.text().await.unwrap_or_default();
        if output != Output::Text {
            return Err(form_failure(host, status, &text, model));
        }
        return Err(host.failure(status, &host.redact(&text), model));
    }
    Ok(response)
}

/// The error for a request with a form that failed: the service's own message and nothing else of
/// the body, which can hold what the model wrote, the user's own matters.
fn form_failure(host: &ChatHost, status: StatusCode, body: &str, model: &str) -> Error {
    if too_long(status, body) {
        return host.too_long(Some(status), model);
    }
    let body: Value = serde_json::from_str(body).unwrap_or_default();
    let why = body["error"]["message"]
        .as_str()
        .unwrap_or("the service gave no reason");
    host.failure(status, &host.redact(why), model)
}

/// What a client posts: the request's fields, and beside them the one that asks for a form
/// (`Output::Json`), its schema as it was written. Without a form it is the fields alone, byte for
/// byte.
struct Body {
    fields: Value,
    form: Option<(&'static str, Box<RawValue>)>,
}

impl Body {
    fn plain(fields: Value) -> Self {
        Body { fields, form: None }
    }

    /// `fields` with `key` holding `json`, which has the schema in it. Fails, before anything is
    /// sent, when that is not JSON.
    fn with_form(
        host: &ChatHost,
        fields: Value,
        key: &'static str,
        json: String,
    ) -> Result<Self, Error> {
        let form = RawValue::from_string(json).map_err(|e| {
            host.error(
                ErrorKind::Other,
                format!("the form asked for is not JSON: {e}"),
            )
        })?;
        Ok(Body {
            fields,
            form: Some((key, form)),
        })
    }
}

impl Serialize for Body {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Some((key, form)) = &self.form else {
            return self.fields.serialize(serializer);
        };
        let mut map = serializer.serialize_map(None)?;
        for (name, value) in self.fields.as_object().into_iter().flatten() {
            map.serialize_entry(name, value)?;
        }
        map.serialize_entry(key, form)?;
        map.end()
    }
}

/// Whether `refusal`, OpenAI's own field, says that the model declined to fill the form asked for.
/// Only a request with a form reads it, so a text answer is read as it always was.
fn declined(request: &Request<'_>, refusal: &Value) -> bool {
    request.output != Output::Text && refusal.as_str().is_some_and(|r| !r.is_empty())
}

/// A whole answer's JSON.
async fn whole(host: &ChatHost, role: &str, response: reqwest::Response) -> Result<Value, Error> {
    let text = response.text().await.map_err(|e| host.network(role, &e))?;
    serde_json::from_str(&text)
        .map_err(|_| host.error(ErrorKind::Other, "the answer was not the JSON expected"))
}

/// Reads a server-sent event stream, handing each `data:` payload, parsed, to `each`, until the
/// stream ends, `[DONE]` arrives, or `each` says it is done (`Ok(true)`). With `last_event`, a
/// protocol whose stream always ends with an event of its own (Anthropic's `message_stop`,
/// Responses' `response.completed`), a stream that closes before `each` says it is done was cut
/// off: an error naming the provider and `model` (R-1d). Without it, the answer says whether the
/// stream reached its end (`[DONE]`, or `each` said so) rather than just closing.
async fn read_events(
    host: &ChatHost,
    role: &str,
    model: &str,
    last_event: bool,
    mut response: reqwest::Response,
    mut each: impl FnMut(Value) -> Result<bool, Error>,
) -> Result<bool, Error> {
    let mut lines = SseLines::default();
    let mut closed = false;
    while !closed {
        let payloads = match response.chunk().await.map_err(|e| host.network(role, &e))? {
            Some(bytes) => lines.push(&bytes),
            // The stream closed: a last line with no newline after it is read too, so a
            // server that ends on a bare `data: [DONE]` still ends the answer whole.
            None => {
                closed = true;
                lines.push(b"\n")
            }
        };
        for data in payloads {
            if data == "[DONE]" {
                return Ok(true);
            }
            if data.is_empty() {
                continue;
            }
            let event: Value = serde_json::from_str(&data).map_err(|_| {
                host.error(ErrorKind::Other, "the stream sent a line that is not JSON")
            })?;
            if each(event)? {
                return Ok(true);
            }
        }
    }
    if last_event {
        return Err(stopped(host, model, "the answer ended early"));
    }
    Ok(false)
}

/// The error for an answer the output cap cut off (R-1d).
fn cut_off(host: &ChatHost, model: &str) -> Error {
    let what = "the answer was cut off at the token limit";
    host.error(ErrorKind::CutOff, format!("{model}: {what}"))
}

/// The error for a provider's error reported after the answer started (R-1d): it names the
/// provider (through the host) and the model.
fn stopped(host: &ChatHost, model: &str, what: &str) -> Error {
    host.error(ErrorKind::Other, format!("{model}: {}", host.redact(what)))
}

/// The error for a provider's own error event after the answer started (R-1d).
fn reported(host: &ChatHost, model: &str, what: &str) -> Error {
    if says_too_long(what) {
        return host.too_long(None, model);
    }
    stopped(
        host,
        model,
        &format!("the stream reported an error: {what}"),
    )
}

/// The error for a reasoning setting the protocol has no way to send: never dropped silently
/// (R-9).
fn unsendable(host: &ChatHost, model: &str, wire: &ReasoningWire) -> Error {
    host.error(
        ErrorKind::Other,
        format!("{model} cannot be sent the reasoning setting {wire:?} on this API"),
    )
}

/// Arguments sent as a JSON string, as OpenAI's APIs do: `{}` when empty, `Null` when not JSON,
/// so stage 3 can tell a broken call from one without fields (spec 27, AC-4f).
fn arguments(text: &str) -> Value {
    if text.trim().is_empty() {
        return json!({});
    }
    serde_json::from_str(text).unwrap_or(Value::Null)
}

/// The end reason a host gives a required call it refused against the tool's schema (Groq's
/// HTTP 400 `tool_use_failed`): an invalid answer, not a failure (spec 27, AC-4f).
pub const REFUSED_CALL: &str = "tool_use_failed";

/// The end reason of an answer that did not keep its form: Anthropic's own word, used for Groq's
/// failed request too.
pub const OUT_OF_FORM: &str = "schema_enforcement_failed";

/// What the body of Groq's failed request for such an answer holds: its message
/// (console.groq.com/docs/structured-outputs, 25 December 2026), or the field with what the model
/// wrote, which the documentation does not name and users' reports show.
const OUT_OF_FORM_SIGNS: [&str; 2] = ["does not match the expected schema", "failed_generation"];

/// What Groq puts in that field, whole, when the token limit cut the answer (a user's report,
/// meta.discourse.org/t/402477).
const CUT_FORM: &str = "max completion tokens reached before generating a valid document";

/// The end reason of an answer its provider's content filter stopped: an answer, not a failure,
/// on a required call (issue #636).
pub const FILTERED: &str = "content_filter";

/// The end reason of an answer the model declined to give: Anthropic's own word, used for OpenAI's
/// `refusal` too.
pub const REFUSED: &str = "refusal";

/// A tool call while its pieces arrive.
#[derive(Default)]
struct Pending {
    id: String,
    name: String,
    arguments: String,
}

/// Fails before sending when `level` is not one the catalogue lists for the model (R-9). A model
/// the catalogue does not list takes any shared word (R-12).
pub fn check_level(
    provider: &str,
    model: &str,
    listed: Option<&ModelEntry>,
    level: Option<&str>,
) -> Result<(), Error> {
    let (Some(entry), Some(level)) = (listed, level) else {
        return Ok(());
    };
    if entry.takes(level) {
        return Ok(());
    }
    let takes = if entry.reasoning.is_empty() {
        "none".to_owned()
    } else {
        entry.reasoning.join(", ")
    };
    Err(Error {
        kind: ErrorKind::Other,
        message: format!(
            "{provider}: {model} takes no reasoning level {level}; it takes {takes}. Pick another \
             in config.toml"
        ),
    })
}

/// The Settings Test request every client sends: the key and the model together (R-2), not
/// streamed, with no reasoning field so the model's own default applies.
fn test_request() -> Request<'static> {
    Request {
        system: "Reply with OK.".to_owned(),
        messages: vec![Message::User("Test.".to_owned())],
        tools: &[],
        tool_choice: ToolChoice::Auto,
        output: Output::Text,
        reasoning: ReasoningWire::Omit,
        max_output_tokens: None,
        stream: false,
        usage: true,
        pass_back_reasoning: false,
        role: ROLE,
    }
}

/// A language model of any protocol the app has (R-3). A new protocol is one more variant here
/// (R-4).
#[derive(Debug)]
pub enum AnyModel {
    Chat(OpenAiChat),
    Responses(OpenAiResponses),
    Messages(AnthropicMessages),
}

impl AnyModel {
    /// Its host: shared with cleanup when it is the same provider and endpoint (R-7, AC-32).
    pub fn host(&self) -> &ChatHost {
        match self {
            AnyModel::Chat(m) => m.host(),
            AnyModel::Responses(m) => m.host(),
            AnyModel::Messages(m) => m.host(),
        }
    }

    /// `model` on the same protocol and host, sharing its connections and its key: a task or the
    /// classifier on cleanup's provider and endpoint finds the connection the key-down warm-up
    /// opened (R-7; spec 27, C-8, R-34).
    pub fn with_model(&self, model: &str) -> AnyModel {
        let host = self.host().clone();
        match self {
            AnyModel::Chat(_) => AnyModel::Chat(OpenAiChat::on(host, model)),
            AnyModel::Responses(_) => AnyModel::Responses(OpenAiResponses::on(host, model)),
            AnyModel::Messages(_) => AnyModel::Messages(AnthropicMessages::on(host, model)),
        }
    }
}

impl LanguageModel for AnyModel {
    fn provider(&self) -> &str {
        self.host().provider()
    }

    fn model(&self) -> &str {
        match self {
            AnyModel::Chat(m) => m.model(),
            AnyModel::Responses(m) => m.model(),
            AnyModel::Messages(m) => m.model(),
        }
    }

    async fn stream(
        &self,
        request: &Request<'_>,
        on_event: &mut (dyn FnMut(Event) + Send),
    ) -> Result<(), Error> {
        match self {
            AnyModel::Chat(m) => m.stream(request, on_event).await,
            AnyModel::Responses(m) => m.stream(request, on_event).await,
            AnyModel::Messages(m) => m.stream(request, on_event).await,
        }
    }

    fn forces_call(&self, request: &Request<'_>) -> bool {
        match self {
            AnyModel::Chat(m) => m.forces_call(request),
            AnyModel::Responses(m) => m.forces_call(request),
            AnyModel::Messages(m) => m.forces_call(request),
        }
    }

    async fn warm(&self) -> Result<(), Error> {
        self.host().warm(ROLE, LanguageModel::model(self)).await
    }

    async fn check(&self) -> Result<(), Error> {
        match self {
            AnyModel::Chat(m) => m.check().await,
            AnyModel::Responses(m) => m.check().await,
            AnyModel::Messages(m) => m.check().await,
        }
    }
}

/// Chat's answers model over the layer (D-2): a task's model with the reasoning its level sends
/// (R-11 to R-11c). Chat and email use it (R-23).
#[derive(Debug)]
pub struct AnswersModel {
    model: AnyModel,
    reasoning: ReasoningWire,
}

impl AnswersModel {
    pub fn new(model: AnyModel, reasoning: ReasoningWire) -> Self {
        AnswersModel { model, reasoning }
    }

    pub fn inner(&self) -> &AnyModel {
        &self.model
    }

    /// The model alone, for what sends its own reasoning.
    pub fn into_inner(self) -> AnyModel {
        self.model
    }

    pub fn host(&self) -> &ChatHost {
        self.model.host()
    }

    /// What it sends for reasoning.
    pub fn reasoning(&self) -> &ReasoningWire {
        &self.reasoning
    }
}

/// A thread's messages as a request's system text and messages.
fn from_thread(messages: &[chat::Message]) -> (String, Vec<Message>) {
    let mut system = Vec::new();
    let mut out = Vec::new();
    for m in messages {
        match m {
            chat::Message::System(text) => system.push(text.as_str()),
            chat::Message::User(text) => out.push(Message::User(text.clone())),
            chat::Message::Assistant(text) => out.push(Message::Assistant(text.clone())),
            chat::Message::ToolCall {
                id,
                name,
                arguments,
            } => out.push(Message::ToolCall {
                id: id.clone(),
                name: name.clone(),
                arguments: arguments.clone(),
            }),
            chat::Message::ToolResult { id, content } => out.push(Message::ToolResult {
                id: id.clone(),
                content: content.clone(),
            }),
            chat::Message::Reasoning(item) => out.push(Message::Reasoning(item.clone())),
        }
    }
    (system.join("\n\n"), out)
}

impl AnswerModel for AnswersModel {
    fn model(&self) -> &str {
        LanguageModel::model(&self.model)
    }

    async fn stream(
        &self,
        messages: &[chat::Message],
        tools: &[&Tool],
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        self.ask(messages, tools, ToolChoice::Auto, events).await
    }

    async fn stream_last(
        &self,
        messages: &[chat::Message],
        tools: &[&Tool],
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        // The tools stay defined beside earlier rounds' calls; the model may call none (R-14a).
        self.ask(messages, tools, ToolChoice::None, events).await
    }
}

impl AnswersModel {
    async fn ask(
        &self,
        messages: &[chat::Message],
        tools: &[&Tool],
        tool_choice: ToolChoice,
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        let (system, messages) = from_thread(messages);
        let request = Request {
            system,
            messages,
            tools,
            tool_choice,
            output: Output::Text,
            reasoning: self.reasoning.clone(),
            max_output_tokens: None,
            stream: true,
            usage: true,
            // A tool loop passes the thinking back with its calls (R-14).
            pass_back_reasoning: true,
            role: ROLE,
        };
        let mut forward = |event: Event| {
            // What only the agent reads goes in an event of its own, so Chat's stay as they were.
            let beside = match &event {
                Event::ToolCall { arguments, .. } if arguments.is_null() => {
                    Some(AnswerEvent::CutOff)
                }
                Event::Usage {
                    cached,
                    cache_written,
                    ..
                } if cached + cache_written > 0 => Some(AnswerEvent::Cached {
                    read: *cached,
                    written: *cache_written,
                }),
                _ => None,
            };
            let event = match event {
                Event::Text(text) => AnswerEvent::Text(text),
                Event::ToolCall {
                    id,
                    name,
                    arguments,
                } => AnswerEvent::ToolCall {
                    id,
                    name,
                    // Chat runs a call whose arguments are not JSON with none, as it always did.
                    arguments: if arguments.is_null() {
                        json!({})
                    } else {
                        arguments
                    },
                },
                Event::Reasoning(item) => AnswerEvent::Reasoning(item),
                Event::Usage { input, output, .. } => AnswerEvent::Usage {
                    tokens_in: input,
                    tokens_out: output,
                },
                Event::End(_) => return,
            };
            let _ = events.send(event);
            if let Some(beside) = beside {
                let _ = events.send(beside);
            }
        };
        self.model.stream(&request, &mut forward).await
    }
}

/// Tool calls by the index they stream under, in order.
type Calls = BTreeMap<u64, Pending>;
