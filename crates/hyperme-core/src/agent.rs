//! The loop Chat, mail summaries and the agent share (specs/922-hyper-agent, R-8 to R-13).
//!
//! [`run`] asks the model, runs the read tools it calls, gives it what they returned and asks
//! again, until it answers or a limit ends it. What a reply leads to is decided by `next`, a
//! pure function; [`run`] only does it. What differs between its callers is in [`Params`]; there
//! is no second loop. Which tools are reads at all is [`access`]'s.
//!
//! Everything runs inside the future [`run`] returns and nothing is spawned, so dropping it
//! (Esc, or the card closed) starts nothing new and drops a late answer (R-13).

pub mod access;
pub mod calendar;
pub mod change;
mod check;
pub mod door;
pub mod handoff;
pub mod label;
pub mod mail;
pub mod request;
pub mod seen;
pub mod todos;

use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::Instant;

use self::change::Fit;
use crate::chat::{AnswerEvent, AnswerModel, Message, ToolRunner};
use crate::commands::tools::{Tool, ToolClass};
use crate::cost::{TokenPrices, Tokens};
use crate::traits::{Error, ErrorKind};

/// What a call to a tool that was not offered does. It never runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotOffered {
    /// The request fails. (A call that was cut off runs with no arguments, as Chat always did.)
    End,
    /// The model is told so and goes on; the same for a call that was cut off (R-11).
    TellModel,
}

/// What ends a request before the model does.
#[derive(Debug, Clone, Copy)]
pub enum Bounds {
    /// Chat's: how long the answer may keep the user waiting.
    Answer {
        /// From the start to the first word of the answer, tool rounds included.
        deadline: Duration,
        /// After the first word, the longest wait for the next piece; also the longest a tool
        /// runs.
        idle: Duration,
    },
    /// The agent's: what the whole request may take.
    Request(Limits),
}

/// The agent's limits. Each but `end` ends the reads: the model is asked once more, with no
/// tool, to say what it found and what is missing (R-9).
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Reads stop this long after the start, one that is running too.
    pub reads: Duration,
    /// The request ends this long after the start, whatever is happening.
    pub end: Duration,
    /// The most reads of a request; one more ends the reads, and those over it do not run.
    pub most_reads: usize,
    /// This many equal reads end the reads; the last of them does not run (R-11).
    pub equal_reads: usize,
    /// What the request may cost, in USD, by `prices` (R-47).
    pub usd: f64,
    pub prices: TokenPrices,
}

/// Where the callers of [`run`] differ.
#[derive(Debug, Clone, Copy)]
pub struct Params {
    /// The most requests to the model. The last one lets it call no tool, so it must answer.
    pub rounds: usize,
    pub bounds: Bounds,
    pub not_offered: NotOffered,
    /// Text shows as it arrives, and what the model wrote before a tool call is part of the
    /// answer. When false, it shows once its round has ended with no call, and the text of a
    /// round that calls a tool is never shown nor part of the answer (R-12).
    pub early_text: bool,
    /// An error keeps its kind and the model's name only, never the provider's words or a tool
    /// name the model chose, which may quote the request and so the mail (spec 381 R-30).
    pub about_mail: bool,
}

impl Params {
    /// The agent's (R-9, R-11, R-12, R-47). They need the model's prices, so a model the
    /// catalogue has no price for cannot run the agent: its cost could not be stopped.
    pub fn agent(prices: TokenPrices) -> Self {
        Params {
            rounds: 6,
            bounds: Bounds::Request(Limits {
                reads: Duration::from_secs(15),
                end: Duration::from_secs(20),
                most_reads: MOST_READS,
                equal_reads: 3,
                usd: 0.25,
                prices,
            }),
            not_offered: NotOffered::TellModel,
            early_text: false,
            about_mail: true,
        }
    }

    fn limits(&self) -> Option<&Limits> {
        match &self.bounds {
            Bounds::Answer { .. } => None,
            Bounds::Request(limits) => Some(limits),
        }
    }
}

/// The most reads of one request. Every prompt holds all the reads before it, and over 100,000
/// tokens a model may cost several times more than the catalogue says (Claude Haiku 5.5: five
/// times), which the cost stop would not see. A read is at most [`access::READ_LIMIT`], 16,000
/// characters: 8,000 tokens at 2 characters each, a dense text (JSON, ids; prose is lighter). So
/// 10 reads are 80,000 tokens, and 20,000 are left for the rules, the tools and the question.
const MOST_READS: usize = 80_000 * 2 / access::READ_LIMIT;

/// Which limit ended the reads or the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Rounds,
    Time,
    Cost,
    /// More reads than a request may make.
    Reads,
    /// The same read asked for too many times.
    Repeated,
}

/// A read that ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub tool: String,
    /// It gave an error or was too late, and the model was told so.
    pub failed: bool,
}

/// Something the model asked to create, edit, send or delete. Nothing was done: it waits for the
/// user's Enter (R-31).
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub tool: String,
    pub arguments: Value,
}

/// How a request ended.
#[derive(Debug)]
pub enum Outcome {
    Answered {
        text: String,
        /// The reads that ran, in order.
        ran: Vec<Ran>,
        /// The limit that ended the reads, and so what the model could ask for, if one did.
        stopped: Option<Stop>,
        tokens_in: u64,
        tokens_out: u64,
    },
    /// The model asked for these changes and none was done (R-31, R-34).
    Changes {
        /// In the order asked.
        changes: Vec<Change>,
        /// What the same reply asked of tools it was not offered, so the user hears of it too.
        /// The names are the model's own words and may quote what it read.
        not_offered: Vec<Change>,
        /// The reads that ran, in order.
        ran: Vec<Ran>,
        tokens_in: u64,
        tokens_out: u64,
    },
    /// A limit ended the request and the model gave no whole answer. The caller says which reads
    /// were made and which failed (R-9).
    Stopped {
        why: Stop,
        /// What the model had written of its answer when the time ended; often empty. Never the
        /// text of a round that called a tool or could have asked for a change (R-12).
        text: String,
        ran: Vec<Ran>,
    },
    /// The model failed, or called a tool it was not offered ([`NotOffered::End`]). The message
    /// names why.
    Failed(Error),
    /// No first word within the deadline.
    TooLong,
}

/// The error of an answer with no text.
pub(crate) fn no_answer() -> Error {
    Error {
        kind: ErrorKind::Other,
        message: "the model returned no answer".to_owned(),
    }
}

/// Sent before the agent's last round (R-9).
const LAST_ROUND: &str = "No more tools can be used for this request. Answer now with what you \
have, in the language of the question: say what you found and what is missing.";

/// A tool call of the model's.
struct Call {
    id: String,
    name: String,
    arguments: Value,
    /// Its arguments did not arrive whole.
    cut_off: bool,
}

/// A request while it runs.
struct State {
    start: Instant,
    /// The answer so far; without `early_text`, only the text of the round under way.
    text: String,
    /// The round under way offers no tool.
    last: bool,
    /// The round under way asked for a tool.
    called: bool,
    /// Every read that was let run, to know a repeated one.
    asked: Vec<(String, Value)>,
    ran: Vec<Ran>,
    tokens: Tokens,
    /// No title goes back any more: one did, or no round with tools is left for it.
    sent_back: bool,
    /// What ended the reads.
    stopped: Option<Stop>,
}

impl State {
    /// The limit reached at `now`, if one is.
    fn over(&self, limits: &Limits, now: Instant) -> Option<Stop> {
        if now >= self.start + limits.reads {
            Some(Stop::Time)
        } else if limits.prices.usd(&self.tokens) >= limits.usd {
            Some(Stop::Cost)
        } else {
            None
        }
    }
}

/// What one call of a reply gets.
#[derive(Debug, Clone, Copy)]
enum Step {
    Read,
    /// A change that does not run and goes back for another title.
    Title,
    /// It does not run, and the model is told this.
    Refuse(&'static str),
}

/// What a reply that calls tools leads to.
enum Next {
    /// One step for each call, in order, and what ends the reads, if something does.
    Steps(Vec<Step>, Option<Stop>),
    /// The changes, and the calls of the same reply to tools that were not offered.
    Propose(Vec<Change>, Vec<Change>),
    Fail(Error),
}

/// What the model hears of a change whose title is not in the user's words.
const TITLE_BACK: &str = "Not done: the title has words the user did not write in this chat. Ask for \
every change again, with a title only in the user's own words.";

/// The next step after a reply with `calls`, of which only `offered` may run; `tools` are those
/// of earlier rounds too, and `fits` says of each call whether it may be proposed, if it is a
/// change. Only a tool of the read class is ever a [`Step::Read`].
fn next(
    calls: &[Call],
    fits: &[Fit],
    offered: &[&Tool],
    tools: &[&Tool],
    params: &Params,
    state: &State,
    now: Instant,
) -> Next {
    let tell = params.not_offered == NotOffered::TellModel;
    let limits = params.limits();
    let mut stop = limits.and_then(|limits| state.over(limits, now));
    let mut asked: Vec<(&str, &Value)> = state.asked.iter().map(|(n, a)| (n.as_str(), a)).collect();
    let (mut steps, mut changes) = (Vec::new(), Vec::new());
    let (mut broken_change, mut title_back) = (false, false);
    let mut unknown = Vec::new();
    for (call, fit) in calls.iter().zip(fits) {
        let asked_for = || Change {
            tool: call.name.clone(),
            arguments: call.arguments.clone(),
        };
        let Some(tool) = offered.iter().find(|t| t.name == call.name) else {
            if !tell {
                return Next::Fail(not_offered(&call.name, tools, params.about_mail));
            }
            unknown.push(asked_for());
            steps.push(Step::Refuse(
                "That tool is not available; answer without it.",
            ));
            continue;
        };
        let reads = tool.class == ToolClass::Read;
        let fits = tool.accepts(&call.arguments)
            && !(tell && call.cut_off)
            && (reads || *fit != Fit::Unreadable);
        steps.push(if !fits {
            broken_change |= !reads;
            Step::Refuse("The arguments did not fit the tool's schema; answer without it.")
        } else if !reads && *fit == Fit::Title && !state.sent_back {
            title_back = true;
            changes.push(asked_for());
            Step::Title
        } else if !reads {
            changes.push(asked_for());
            Step::Refuse(
                "Not done: another change of the same reply did not fit its schema. Ask for all of \
                 them again.",
            )
        } else {
            asked.push((call.name.as_str(), &call.arguments));
            let equal = asked.iter().filter(|a| Some(*a) == asked.last()).count();
            if let (None, Some(limits)) = (stop, limits) {
                if equal >= limits.equal_reads {
                    stop = Some(Stop::Repeated);
                } else if asked.len() > limits.most_reads {
                    stop = Some(Stop::Reads);
                }
            }
            if stop.is_some() {
                Step::Refuse("Not read: no more reads in this request.")
            } else {
                Step::Read
            }
        });
    }
    // With the reads ended the next round has no tool to ask again with, so the caller asks the user.
    title_back &= stop.is_none();
    // Every change of the reply or none, so none is dropped in silence (R-34).
    if changes.is_empty() || broken_change || title_back {
        Next::Steps(steps, stop)
    } else {
        Next::Propose(changes, unknown)
    }
}

/// The error of a call to a tool that was not offered. A request about mail never repeats the
/// name: it is the model's and may be the mail's (spec 381 R-30).
fn not_offered(name: &str, tools: &[&Tool], about_mail: bool) -> Error {
    let message = if tools.is_empty() {
        "the answers model asked for a tool, and this request offers none".to_owned()
    } else if about_mail {
        "the answers model asked for a tool it was not offered".to_owned()
    } else {
        format!("the answers model asked for {name}, which a question cannot use")
    };
    Error {
        kind: ErrorKind::Other,
        message,
    }
}

/// Does `step` for `call`: what the model is told, and the read when one ran.
async fn settle(
    call: &Call,
    step: Step,
    params: &Params,
    start: Instant,
    runner: &impl ToolRunner,
) -> (String, Option<Ran>) {
    match step {
        Step::Read => {}
        Step::Title => return (TITLE_BACK.to_owned(), None),
        Step::Refuse(why) => return (why.to_owned(), None),
    }
    let until = match &params.bounds {
        Bounds::Answer { idle, .. } => Instant::now() + *idle,
        Bounds::Request(limits) => start + limits.reads,
    };
    let result = tokio::time::timeout_at(until, runner.run(&call.name, &call.arguments)).await;
    let failed = !matches!(result, Ok(Ok(_)));
    let mut content = match result {
        Ok(Ok(content)) => content,
        Ok(Err(why)) => format!("The tool failed: {why}"),
        Err(_) => "The tool took too long; answer without it.".to_owned(),
    };
    // Several reads may run at once, so the agent's name the one that failed (R-10).
    if failed && params.limits().is_some() {
        content = format!("{}: {content}", call.name);
    }
    let ran = Ran {
        tool: call.name.clone(),
        failed,
    };
    (content, Some(ran))
}

/// Takes one request to its end: the model streams, the offered `tools` it calls run through
/// `runner`, and the last round offers none. Each piece of text to show goes to `on_text`.
pub async fn run<M: AnswerModel + Sync>(
    model: &M,
    messages: Vec<Message>,
    tools: &[&Tool],
    params: Params,
    runner: &impl ToolRunner,
    on_text: impl FnMut(&str),
) -> Outcome {
    let mut state = State {
        start: Instant::now(),
        text: String::new(),
        last: false,
        called: false,
        asked: Vec::new(),
        ran: Vec::new(),
        tokens: Tokens::default(),
        sent_back: false,
        stopped: None,
    };
    let only_reads = tools.iter().all(|tool| tool.class == ToolClass::Read);
    let end = params.limits().map(|limits| state.start + limits.end);
    let rounds = rounds(model, messages, tools, &params, runner, on_text, &mut state);
    let Some(end) = end else {
        return rounds.await;
    };
    // The end holds over everything, a stream that trickles and a read that hangs included.
    let ended = tokio::time::timeout_at(end, rounds).await;
    ended.unwrap_or_else(|_| Outcome::Stopped {
        why: Stop::Time,
        // A round with a change on offer may have been about to ask for one: its "Added it" is
        // not given (R-12). With only reads on offer the text is the start of the answer.
        text: if !state.called && (state.last || only_reads) {
            state.text
        } else {
            String::new()
        },
        ran: state.ran,
    })
}

async fn rounds<M: AnswerModel + Sync>(
    model: &M,
    mut messages: Vec<Message>,
    tools: &[&Tool],
    params: &Params,
    runner: &impl ToolRunner,
    mut on_text: impl FnMut(&str),
    state: &mut State,
) -> Outcome {
    'rounds: for round in 0..params.rounds {
        // The last round lets the model call no tool, so it must answer.
        let mut last = round + 1 == params.rounds;
        if let Some(limits) = params.limits() {
            state.stopped = state
                .stopped
                .or_else(|| state.over(limits, Instant::now()))
                .or_else(|| last.then_some(Stop::Rounds));
            last = state.stopped.is_some();
            if last {
                messages.push(Message::User(LAST_ROUND.to_owned()));
            }
        }
        state.last = last;
        state.called = false;
        let open: Vec<&Tool> = tools
            .iter()
            .copied()
            .filter(|t| !runner.closed(t))
            .collect();
        let offered: &[&Tool] = if last { &[] } else { &open };
        let round_start = state.text.len();
        let (sender, mut events) = mpsc::unbounded_channel();
        let (produced, calls, reasoning) = {
            let produce = async {
                if last {
                    model.stream_last(&messages, &open, sender).await
                } else {
                    model.stream(&messages, offered, sender).await
                }
            };
            tokio::pin!(produce);
            let mut produced: Option<Result<(), Error>> = None;
            let mut calls: Vec<Call> = Vec::new();
            let mut reasoning = Vec::new();
            loop {
                let started = !state.text.is_empty();
                let until = match &params.bounds {
                    // Until the first word, the deadline from the start holds, tool rounds
                    // included; after it, each piece must follow the last within `idle`.
                    Bounds::Answer { idle, .. } if started => Some(Instant::now() + *idle),
                    Bounds::Answer { deadline, .. } => Some(state.start + *deadline),
                    // A round that may still ask for reads and has written nothing is cut when
                    // the reads stop, so the last round has its time. Text may be the answer:
                    // it goes on, to the end of the request at most.
                    Bounds::Request(limits) => {
                        (!last && !started).then(|| state.start + limits.reads)
                    }
                };
                let next = async {
                    match until {
                        Some(until) => tokio::time::timeout_at(until, events.recv()).await,
                        None => Ok(events.recv().await),
                    }
                };
                tokio::select! {
                    result = &mut produce, if produced.is_none() => produced = Some(result),
                    event = next => match event {
                        Err(_) if params.limits().is_some() => {
                            state.stopped = Some(Stop::Time);
                            continue 'rounds;
                        }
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
                            state.text.push_str(&piece);
                        }
                        Ok(Some(AnswerEvent::ToolCall { id, name, arguments })) => {
                            state.called = true;
                            calls.push(Call { id, name, arguments, cut_off: false });
                        }
                        Ok(Some(AnswerEvent::CutOff)) => {
                            if let Some(call) = calls.last_mut() {
                                call.cut_off = true;
                            }
                        }
                        Ok(Some(AnswerEvent::Usage { tokens_in, tokens_out })) => {
                            state.tokens.input += tokens_in;
                            state.tokens.output += tokens_out;
                        }
                        Ok(Some(AnswerEvent::Cached { read, written })) => {
                            state.tokens.cached += read;
                            state.tokens.cache_written += written;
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
        let fits: Vec<Fit> = calls
            .iter()
            .map(|call| runner.fit(&call.name, &call.arguments))
            .collect();
        // The next round is the last, with no tool.
        state.sent_back |= round + 2 >= params.rounds;
        let steps = match next(&calls, &fits, offered, tools, params, state, Instant::now()) {
            Next::Fail(error) => return Outcome::Failed(error),
            Next::Propose(changes, not_offered) => {
                return Outcome::Changes {
                    changes,
                    not_offered,
                    ran: std::mem::take(&mut state.ran),
                    tokens_in: state.tokens.input,
                    tokens_out: state.tokens.output,
                };
            }
            Next::Steps(steps, stop) => {
                state.stopped = state.stopped.or(stop);
                state.sent_back |= steps.iter().any(|step| matches!(step, Step::Title));
                steps
            }
        };
        // The round goes back as one turn: its thinking first, then its calls, then their
        // results, so a client can group them as its API needs (spec 560, R-14, R-14a).
        messages.extend(reasoning.into_iter().map(Message::Reasoning));
        // What the model wrote before its calls belongs to the same turn. Blank lines alone
        // are not sent: the Messages API refuses a text block of whitespace.
        if !state.text[round_start..].trim().is_empty() {
            messages.push(Message::Assistant(state.text[round_start..].to_owned()));
        }
        if !params.early_text {
            state.text.truncate(round_start);
        }
        if last {
            break;
        }
        {
            let reads = calls.iter().zip(&steps);
            let reads = reads.filter(|(_, step)| matches!(step, Step::Read));
            let names: Vec<&str> = reads.map(|(call, _)| call.name.as_str()).collect();
            runner.together(&names);
        }
        // The reads of one reply run at the same time; their results keep the calls' order.
        let mut settling = Vec::new();
        for (call, step) in calls.iter().zip(steps) {
            if matches!(step, Step::Read) {
                state
                    .asked
                    .push((call.name.clone(), call.arguments.clone()));
            }
            settling.push(settle(call, step, params, state.start, runner));
        }
        let settled = futures_util::future::join_all(settling).await;
        let mut results = Vec::new();
        for (call, (content, ran)) in calls.into_iter().zip(settled) {
            state.ran.extend(ran);
            messages.push(Message::ToolCall {
                id: call.id.clone(),
                name: call.name,
                arguments: call.arguments,
            });
            results.push(Message::ToolResult {
                id: call.id,
                content,
            });
        }
        messages.extend(results);
    }
    let text = std::mem::take(&mut state.text);
    let ran = std::mem::take(&mut state.ran);
    if text.trim().is_empty() {
        return match state.stopped {
            Some(why) => Outcome::Stopped {
                why,
                text: String::new(),
                ran,
            },
            None => Outcome::Failed(no_answer()),
        };
    }
    if !params.early_text {
        on_text(&text);
    }
    Outcome::Answered {
        text,
        ran,
        stopped: state.stopped,
        tokens_in: state.tokens.input,
        tokens_out: state.tokens.output,
    }
}
