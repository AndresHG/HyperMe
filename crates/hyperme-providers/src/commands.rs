//! The models of a voice command (specs/27-voice-commands, R-8a, R-9, R-21) over the provider
//! layer (specs/560-provider-layer, slice 2): the classifier on the cleanup role's provider and
//! the tool call on the commands task's, each on whichever protocol its provider speaks through
//! the layer's clients ([`AnyModel`]). This is the one implementation of the engine's
//! [`CommandModel`] (D-2).
//!
//! Requests are not streamed: the card needs the whole call, and the stage timings of
//! `docs/results/2026-11-29-command-stages.md` were taken this way. Stage 3 asks for one
//! required call ([`ToolChoice::Required`]); each client sends it its own way (chat completions
//! `tool_choice: "required"`; Responses the same with `parallel_tool_calls: false`; Messages a
//! forced tool only without thinking, else the model's choice, and an answer without a call is
//! asked again once: spec 27, R-10; spec 560, R-15).

use std::sync::atomic::{AtomicU64, Ordering};

use hyperme_core::commands::stages::{CommandModel, ModelAnswer};
use hyperme_core::commands::tools::{Tool, ToolCall};
use hyperme_core::config::ReasoningWire;
use hyperme_core::llm::{End, Event, LanguageModel, Message, Output, Request, ToolChoice};
use hyperme_core::traits::Error;

use crate::chat::ChatHost;
use crate::llm::{AnyModel, FILTERED, REFUSED_CALL};

/// What a command's requests are for, in a network error: "could not reach the commands host",
/// the words the failure card showed before spec 560's slice 2 (issue #636).
const ROLE: &str = "commands";

/// Tokens a model's answers reported, added up since it was built: what a command costs
/// (issue #547, AC-3). Never on the dictation path; the bench reads it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TokenUsage {
    pub input: u64,
    pub output: u64,
}

/// The running count behind [`TokenUsage`].
#[derive(Debug, Default)]
struct Meter {
    input: AtomicU64,
    output: AtomicU64,
}

impl Meter {
    fn add(&self, input: u64, output: u64) {
        self.input.fetch_add(input, Ordering::Relaxed);
        self.output.fetch_add(output, Ordering::Relaxed);
    }

    fn get(&self) -> TokenUsage {
        TokenUsage {
            input: self.input.load(Ordering::Relaxed),
            output: self.output.load(Ordering::Relaxed),
        }
    }
}

/// One answer, read whole.
#[derive(Default)]
struct Answer {
    text: String,
    calls: Vec<(String, serde_json::Value)>,
    /// The host refused the call against the tool's schema, or its content filter stopped it.
    refused: bool,
    /// The request forced a call (the client's word, [`LanguageModel::forces_call`]).
    forced: bool,
}

/// A model for stage 2 or stage 3, with what it sends for reasoning (spec 560, R-11 to R-11c).
#[derive(Debug)]
pub struct StageModel {
    /// On cleanup's provider and endpoint it holds cleanup's host, whatever the protocol, so the
    /// connection the key-down warm-up opened serves the command (C-8, R-34; spec 560, R-7).
    model: AnyModel,
    reasoning: ReasoningWire,
    usage: Meter,
}

impl StageModel {
    pub fn new(model: AnyModel, reasoning: ReasoningWire) -> Self {
        StageModel {
            model,
            reasoning,
            usage: Meter::default(),
        }
    }

    /// The layer's client underneath.
    pub fn inner(&self) -> &AnyModel {
        &self.model
    }

    pub fn model(&self) -> &str {
        LanguageModel::model(&self.model)
    }

    pub fn host(&self) -> &ChatHost {
        self.model.host()
    }

    /// What it sends for reasoning.
    pub fn reasoning(&self) -> &ReasoningWire {
        &self.reasoning
    }

    /// Tokens of the classify and tool-call answers so far (AC-3).
    pub fn usage(&self) -> TokenUsage {
        self.usage.get()
    }

    /// Opens the connection ahead of time (R-34). Needed only when this host is not cleanup's,
    /// which the cleanup warm-up on key-down already opens.
    pub async fn warm(&self) -> Result<(), Error> {
        self.host().warm(ROLE, self.model()).await
    }

    /// One request with `user`'s words, read whole, its tokens counted.
    async fn ask(
        &self,
        system: &str,
        user: &str,
        tools: &[&Tool],
        tool_choice: ToolChoice,
    ) -> Result<Answer, Error> {
        let request = Request {
            system: system.to_owned(),
            messages: vec![Message::User(user.to_owned())],
            tools,
            tool_choice,
            output: Output::Text,
            reasoning: self.reasoning.clone(),
            max_output_tokens: None,
            stream: false,
            usage: true,
            pass_back_reasoning: false,
            role: ROLE,
        };
        let mut answer = Answer {
            forced: self.model.forces_call(&request),
            ..Answer::default()
        };
        let mut read = |event: Event| match event {
            Event::Text(text) => answer.text.push_str(&text),
            Event::ToolCall {
                name, arguments, ..
            } => answer.calls.push((name, arguments)),
            Event::Usage { input, output, .. } => self.usage.add(input, output),
            Event::End(End::Other(reason)) if reason == REFUSED_CALL || reason == FILTERED => {
                answer.refused = true;
            }
            Event::Reasoning(_) | Event::End(_) => {}
        };
        self.model.stream(&request, &mut read).await?;
        Ok(answer)
    }
}

impl CommandModel for StageModel {
    async fn classify(&self, system: &str, user: &str) -> Result<String, Error> {
        Ok(self.ask(system, user, &[], ToolChoice::Auto).await?.text)
    }

    async fn call_tool(
        &self,
        system: &str,
        user: &str,
        tools: &[&Tool],
    ) -> Result<ModelAnswer, Error> {
        let answer = self.ask(system, user, tools, ToolChoice::Required).await?;
        if answer.refused {
            return Ok(ModelAnswer::Invalid);
        }
        let mut calls = Vec::new();
        for (name, arguments) in answer.calls {
            // No name, or arguments that are not JSON: nothing of it is kept.
            if name.is_empty() || arguments.is_null() {
                return Ok(ModelAnswer::Invalid);
            }
            calls.push(ToolCall { name, arguments });
        }
        // Words instead of a call. Where the client could not force the call (Messages while the
        // model thinks) that is invalid and asked again once, as #547 built it; where it forced
        // one, no call is refused as no call (spec 560, R-4: the client says, not its protocol).
        if calls.is_empty() && !answer.forced {
            return Ok(ModelAnswer::Invalid);
        }
        Ok(ModelAnswer::Calls(calls))
    }
}
