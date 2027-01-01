//! The provider layer (specs/560-provider-layer, R-1 to R-3): one trait for language models,
//! [`LanguageModel`], taking one [`Request`], with one client per protocol in
//! `hyperme-providers` (`openai-chat`, `openai-responses`, `anthropic-messages`). The task traits
//! ([`crate::chat::AnswerModel`], [`crate::traits::CleanupProvider`], …) stay the engine's seams
//! and are implemented over it (D-2).

use std::fmt;
use std::future::Future;

use serde_json::Value;

use crate::commands::tools::Tool;
use crate::config::ReasoningWire;
use crate::traits::Error;

/// A model's thinking, as its provider needs it passed back in a tool loop: Anthropic's thinking
/// block with its signature, or OpenAI's reasoning item with its encrypted content (R-14).
///
/// It is never shown, stored or logged: it implements no `Serialize`, and its `Debug` prints no
/// content, so neither the thread store, the trace nor the log can hold it. Only a client puts it
/// back in the next request, through [`Opaque::wire`].
#[derive(Clone, PartialEq)]
pub struct Opaque(Value);

impl Opaque {
    /// The item as the provider sent it.
    pub fn new(item: Value) -> Self {
        Opaque(item)
    }

    /// The item as the provider wants it back: for the clients alone.
    pub fn wire(&self) -> &Value {
        &self.0
    }
}

impl fmt::Debug for Opaque {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Opaque(..)")
    }
}

/// One message of a request, in the order sent (R-1a). The system text is the request's own.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    User(String),
    Assistant(String),
    /// The model's tool call, sent back with its result.
    ToolCall {
        id: String,
        name: String,
        arguments: Value,
    },
    ToolResult {
        id: String,
        content: String,
    },
    /// Thinking to pass back, before the tool calls of the same turn (R-14, R-14a).
    Reasoning(Opaque),
}

/// Which tool the model may call when tools are offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolChoice {
    /// The model decides; the field is left out (every API's default).
    Auto,
    /// The model must call one tool, and only one where the API can say so: stage 3 of a voice
    /// command, which refuses several (spec 27, R-10). Such a request is never a tool loop.
    Required,
    /// The model may call none: the tools stay defined because earlier rounds' calls are in
    /// the request (Chat's last round).
    None,
}

/// The output wanted (R-1b, R-40). The Decisions spec may add "one of these choices" as a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output<'a> {
    Text,
    /// JSON held to a schema by the provider (spec 1293, 2-1b). It comes as [`Event::Text`], and is
    /// good only when the request ends with no error and [`End::Stop`]: a refusal ends with
    /// [`End::Other`], and so does an answer out of the form. Not
    /// every model can do it, and a server that does not know the field may ignore it, so who asks
    /// still reads the JSON with care. Ask for it whole (`stream: false`): Groq streams none.
    Json {
        /// Letters, digits, `_` and `-`, 64 at most (OpenAI's rule).
        name: &'a str,
        /// The JSON schema as text, sent as it is written: the model fills the fields in the
        /// schema's order, and a [`Value`] would sort them by name.
        schema: &'a str,
    },
}

/// One request to a language model (R-1).
#[derive(Debug, Clone)]
pub struct Request<'a> {
    pub system: String,
    pub messages: Vec<Message>,
    /// Offered to the model; empty offers none.
    pub tools: &'a [&'a Tool],
    pub tool_choice: ToolChoice,
    pub output: Output<'a>,
    /// What to send for reasoning on the model's protocol ([`crate::config::reasoning_wire`]).
    pub reasoning: ReasoningWire,
    /// A cap on output tokens; `None` sends the client's own (Anthropic requires one).
    pub max_output_tokens: Option<u32>,
    /// Streamed as server-sent events; else one answer, read whole.
    pub stream: bool,
    /// Ask a streamed answer for its token counts where the API needs asking (chat completions'
    /// `stream_options`). Cleanup asks none, so its request stays what it was before the layer
    /// (spec 560, AC-30); every task asks.
    pub usage: bool,
    /// Ask for the answer's reasoning items in a form a later request can pass back (Responses'
    /// `include: ["reasoning.encrypted_content"]`, R-14): only a tool loop needs them, Chat's
    /// and email's. Cleanup, the classifier and stage 3 ask none, so a model without reasoning
    /// is never sent it (issue #641). With tools offered it also marks the request as a round of
    /// a tool loop, which turns on prompt caching where it must be asked for and a write costs
    /// more (Anthropic; spec 922, R-46).
    pub pass_back_reasoning: bool,
    /// What the request is for, as a network error names it: "cleanup" or "tasks".
    pub role: &'static str,
}

/// Why an answer ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// The model finished.
    Stop,
    /// The model called tools and waits for their results.
    ToolUse,
    /// Another reason, in the provider's words: `tool_use_failed` when the host refused a
    /// required call against the tool's schema (Groq), with no call to read; `refusal` when the
    /// model declined; `schema_enforcement_failed` when a form was not kept (Anthropic
    /// and Groq).
    Other(String),
}

/// What a model answers, piece by piece (R-1c).
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Text(String),
    /// A whole tool call, its arguments parsed: `{}` when the model sent none, `Null` when what
    /// it sent is not JSON.
    ToolCall {
        id: String,
        name: String,
        arguments: Value,
    },
    /// An item to pass back in a tool loop: thinking (R-14), or on Responses a call's own item,
    /// replayed as it came.
    Reasoning(Opaque),
    /// Tokens, thinking counted as output. `input` is the whole prompt on every protocol, however
    /// the provider counts it; `cached` and `cache_written` are parts of it, never added to it, and
    /// 0 where the provider reports none (spec 922, R-46).
    Usage {
        input: u64,
        /// Read from the provider's prompt cache, at a lower price.
        cached: u64,
        /// Written to it, at a higher price on some providers.
        cache_written: u64,
        output: u64,
    },
    End(End),
}

/// A language model on one provider's protocol (R-1 to R-2). An error the provider reports after
/// the answer has started, a stream that closes before the protocol's last event, and an answer
/// the output cap cut off each end the request with an error naming the provider and the model
/// (R-1d).
pub trait LanguageModel {
    /// The provider's id from the config.
    fn provider(&self) -> &str;

    /// The model's name from the config.
    fn model(&self) -> &str;

    /// One request: each event goes to `on_event` as it arrives.
    fn stream(
        &self,
        request: &Request<'_>,
        on_event: &mut (dyn FnMut(Event) + Send),
    ) -> impl Future<Output = Result<(), Error>> + Send;

    /// Whether `request`, as this client sends it, forces the model to call a tool: a
    /// [`ToolChoice::Required`] the protocol can enforce. Where it cannot (Messages while the
    /// model thinks), the model may answer in words instead (issue #636; spec 560, R-4).
    fn forces_call(&self, request: &Request<'_>) -> bool;

    /// Opens the connection ahead of time.
    fn warm(&self) -> impl Future<Output = Result<(), Error>> + Send;

    /// Settings' Test: the key and the model together.
    fn check(&self) -> impl Future<Output = Result<(), Error>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AC-15 (R-14): the thinking never shows in a `Debug` print, so a log line or a trace of a
    /// message cannot hold it.
    #[test]
    fn opaque_reasoning_prints_no_content() {
        let thinking = Message::Reasoning(Opaque::new(
            serde_json::json!({"type": "thinking", "thinking": "secret plan", "signature": "sig"}),
        ));
        let shown = format!("{thinking:?}");
        assert!(!shown.contains("secret"), "{shown}");
        assert!(!shown.contains("sig"), "{shown}");
    }
}
