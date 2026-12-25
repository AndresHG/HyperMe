//! The loop Chat, mail summaries and the agent share (specs/922-hyper-agent, R-8).
//!
//! [`run`] asks the model, runs the read tools it calls, gives it what they returned and asks
//! again, until it answers or a limit ends it. What differs between its callers is in [`Params`];
//! there is no second loop.

use std::time::Duration;

use tokio::sync::mpsc;

use crate::chat::{AnswerEvent, AnswerModel, Message, ToolRunner};
use crate::commands::tools::Tool;
use crate::traits::{Error, ErrorKind};

/// What a call to a tool that was not offered does. It never runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotOffered {
    /// The request fails.
    End,
    /// The model is told so and goes on.
    TellModel,
}

/// Where the callers of [`run`] differ.
#[derive(Debug, Clone, Copy)]
pub struct Params {
    /// The most requests to the model. The last one lets it call no tool, so it must answer.
    pub rounds: usize,
    /// From the start to the first word of the answer, tool rounds included.
    pub deadline: Duration,
    /// After the first word, the longest wait for the next piece; also the longest a tool runs.
    pub idle: Duration,
    pub not_offered: NotOffered,
    /// Text shows as it arrives, and what the model wrote before a tool call is part of the
    /// answer. When false, it shows once its round has ended with no call, and the text of a
    /// round that calls a tool is never shown nor part of the answer.
    pub early_text: bool,
    /// A provider's failure keeps its kind and the model's name only, never its words, which may
    /// quote the request and so the mail (spec 381 R-30).
    pub about_mail: bool,
}

/// How a request ended.
#[derive(Debug)]
pub enum Outcome {
    Answered {
        text: String,
        /// The tools that ran, in order.
        ran: Vec<String>,
        tokens_in: u64,
        tokens_out: u64,
    },
    /// The model failed, or called a tool it was not offered ([`NotOffered::End`]). The message
    /// names why.
    Failed(Error),
    /// No first word within the deadline.
    TooLong,
}

/// Takes one request to its answer: the model streams, the offered `tools` it calls run through
/// `runner`, and the last round offers none. Each piece of text to show goes to `on_text`.
pub async fn run<M: AnswerModel + Sync>(
    model: &M,
    mut messages: Vec<Message>,
    tools: &[&Tool],
    params: Params,
    runner: &impl ToolRunner,
    mut on_text: impl FnMut(&str),
) -> Outcome {
    let deadline = tokio::time::Instant::now() + params.deadline;
    let (mut text, mut ran) = (String::new(), Vec::new());
    let (mut tokens_in, mut tokens_out) = (0, 0);
    for round in 0..params.rounds {
        // The last round lets the model call no tool, so it must answer.
        let last = round + 1 == params.rounds;
        let offered: &[&Tool] = if last { &[] } else { tools };
        let round_start = text.len();
        let (sender, mut events) = mpsc::unbounded_channel();
        let (produced, calls, reasoning) = {
            let produce = async {
                if last {
                    model.stream_last(&messages, tools, sender).await
                } else {
                    model.stream(&messages, offered, sender).await
                }
            };
            tokio::pin!(produce);
            let mut produced: Option<Result<(), Error>> = None;
            let mut calls = Vec::new();
            let mut reasoning = Vec::new();
            loop {
                // Until the first word, the deadline from the start holds, tool rounds
                // included; after it, each piece must follow the last within `idle`.
                let started = !text.is_empty();
                let until = if started {
                    tokio::time::Instant::now() + params.idle
                } else {
                    deadline
                };
                let next = tokio::time::timeout_at(until, events.recv());
                tokio::select! {
                    result = &mut produce, if produced.is_none() => produced = Some(result),
                    event = next => match event {
                        Err(_) if started => return Outcome::Failed(Error {
                            kind: ErrorKind::Network,
                            message: "the answer stopped coming".to_owned(),
                        }),
                        Err(_) => return Outcome::TooLong,
                        Ok(None) => break,
                        Ok(Some(AnswerEvent::Text(piece))) => {
                            if params.early_text {
                                on_text(&piece);
                            }
                            text.push_str(&piece);
                        }
                        Ok(Some(AnswerEvent::ToolCall { id, name, arguments })) => {
                            calls.push((id, name, arguments));
                        }
                        Ok(Some(AnswerEvent::Usage { tokens_in: i, tokens_out: o })) => {
                            tokens_in += i;
                            tokens_out += o;
                        }
                        Ok(Some(AnswerEvent::Reasoning(item))) => reasoning.push(item),
                    },
                }
            }
            let produced = match produced {
                Some(result) => result,
                None => produce.await,
            };
            (produced, calls, reasoning)
        };
        if let Err(error) = produced {
            if params.about_mail {
                return Outcome::Failed(Error {
                    kind: error.kind,
                    message: format!(
                        "The answers model ({}) failed ({})",
                        model.model(),
                        crate::mail::kind_words(error.kind)
                    ),
                });
            }
            return Outcome::Failed(error);
        }
        if calls.is_empty() {
            break;
        }
        // The round goes back as one turn: its thinking first, then its calls, then their
        // results, so a client can group them as its API needs (spec 560, R-14, R-14a).
        messages.extend(reasoning.into_iter().map(Message::Reasoning));
        // What the model wrote before its calls belongs to the same turn. Blank lines alone
        // are not sent: the Messages API refuses a text block of whitespace.
        if !text[round_start..].trim().is_empty() {
            messages.push(Message::Assistant(text[round_start..].to_owned()));
        }
        if !params.early_text {
            text.truncate(round_start);
        }
        let mut results = Vec::new();
        for (id, name, arguments) in calls {
            let tool = offered.iter().find(|t| t.name == name);
            let content = match tool {
                None if params.not_offered == NotOffered::TellModel => {
                    "That tool is not available; answer without it.".to_owned()
                }
                None => {
                    // With no tool offered (a request about mail), the name is the model's and
                    // may be the mail's: it is not repeated (spec 381 R-30).
                    let message = if tools.is_empty() {
                        "the answers model asked for a tool, and this request offers none"
                            .to_owned()
                    } else {
                        format!("the answers model asked for {name}, which a question cannot use")
                    };
                    return Outcome::Failed(Error {
                        kind: ErrorKind::Other,
                        message,
                    });
                }
                Some(tool) if !tool.accepts(&arguments) => {
                    "The arguments did not fit the tool's schema; answer without it.".to_owned()
                }
                Some(_) => {
                    ran.push(name.clone());
                    match tokio::time::timeout(params.idle, runner.run(&name, &arguments)).await {
                        Ok(Ok(content)) => content,
                        Ok(Err(why)) => format!("The tool failed: {why}"),
                        Err(_) => "The tool took too long; answer without it.".to_owned(),
                    }
                }
            };
            messages.push(Message::ToolCall {
                id: id.clone(),
                name,
                arguments,
            });
            results.push(Message::ToolResult { id, content });
        }
        messages.extend(results);
    }
    if text.trim().is_empty() {
        return Outcome::Failed(Error {
            kind: ErrorKind::Other,
            message: "the model returned no answer".to_owned(),
        });
    }
    if !params.early_text {
        on_text(&text);
    }
    Outcome::Answered {
        text,
        ran,
        tokens_in,
        tokens_out,
    }
}
