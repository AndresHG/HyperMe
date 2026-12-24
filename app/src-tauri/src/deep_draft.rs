//! Deep draft (specs/507-deep-runs-trial, slice 5): a reply written by a deep task in the user's
//! own Claude Code. ⌘↵ on a quick Draft's card shows the start card; Enter there starts the run;
//! its reply comes back as a Draft card, saved as any other. This is the one place where a deep
//! task meets mail: `hyperme_core::deep` knows nothing of it.

mod app;

use std::time::Duration;

use hyperme_core::config::DeepProject;
use hyperme_core::deep::asks::Asked;
use hyperme_core::deep::claude::SignIn;
use hyperme_core::deep::run::{Failure, Step as RunStep};
use hyperme_core::mail::deep::{DeepReply, marks, shown, shown_whole};
use hyperme_core::sync::ThreadMessage;

use crate::mail_draft::{Target, failed_view, notice};
use crate::pill::{CommandView, DraftNote, DraftNotes, Working};

#[cfg(test)]
pub use app::tests::marked_runs;
pub use app::{launch, main, pressed, quit};

/// The second button of a quick Draft's card.
pub const BUTTON: &str = "Deep task";

/// The line when one is asked for while one runs (R-6).
pub const ALREADY_RUNNING: &str = "A deep task is already running";

/// The line when macOS does not let go of Claude Code at its start (R-72).
const NOT_LET_GO: &str =
    "Deep tasks can't start safely on this version of macOS, so nothing was started.";

/// The most lines the running card shows, newest first.
const SHOWN_LINES: usize = 50;

/// Where a deep draft is.
pub enum Step {
    /// The start card: Enter starts the run it told of, Esc starts nothing (R-4, R-5).
    Start(Target, Box<Told>),
    /// It ended with nothing: Enter is Retry, which is the start card again.
    Failed(Target),
    /// The user stopped it, or closed its card: the same, and no failure.
    Stopped(Target),
}

impl Step {
    pub fn target(&self) -> &Target {
        match self {
            Step::Start(target, _) | Step::Failed(target) | Step::Stopped(target) => target,
        }
    }
}

/// What the start card told the user. When it is no longer so at Enter, the card shows again.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub project: DeepProject,
    pub sign_in: SignIn,
}

/// Whether Enter may start a run, from what is on this Mac now (R-11, R-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ready {
    Yes(SignIn),
    /// Claude Code is in none of the known folders.
    Missing,
    /// Not the program that passed the contract check: its version, when it says one.
    Unchecked(Option<String>),
    /// macOS would not let go of it (R-72).
    NotLetGo,
}

/// The start card (R-4). Without a main button Enter does nothing, so nothing can start.
pub fn start_view(project: &DeepProject, ready: &Ready) -> CommandView {
    let title = title(&project.name);
    let refused = |line: String| notice(&title, vec![line], None);
    let paid = match ready {
        Ready::Missing => {
            return refused(
                "Claude Code is not installed: get it at claude.com/claude-code, or write its \
                 path in the config (claude_path)"
                    .to_owned(),
            );
        }
        Ready::Unchecked(version) => {
            let version = version.as_deref().map(|v| format!(" {v}"));
            return refused(format!(
                "Claude Code{} is not checked yet",
                version.unwrap_or_default()
            ));
        }
        Ready::NotLetGo => return refused(NOT_LET_GO.to_owned()),
        Ready::Yes(SignIn::Nobody) => {
            return refused(
                "Sign in to Claude Code first: open Terminal and run claude once".into(),
            );
        }
        Ready::Yes(SignIn::Plan) => "Counts against your Claude plan".to_owned(),
        Ready::Yes(SignIn::Key) => format!("Up to ${:.2} on your API key", project.budget_usd),
        Ready::Yes(SignIn::Unknown) => format!(
            "Counts against your Claude account, up to ${:.2}",
            project.budget_usd
        ),
    };
    let mut lines = vec![
        "Runs in your Claude Code".to_owned(),
        paid,
        format!("{} min at most", project.time_limit_min),
    ];
    if project.keep_thread {
        lines.push("Keeps a thread you can open".to_owned());
    }
    notice(&title, lines, Some("Start"))
}

fn title(project: &str) -> String {
    format!("Deep task · {}", shown(project))
}

/// What the running card has shown so far (R-19), and what of it the result keeps (R-32).
/// Without a `Debug`: it holds what the agent asked for (R-37).
#[derive(Default)]
pub struct Watch {
    project: String,
    last: String,
    web: Vec<String>,
    refused: Vec<String>,
    /// Both, in the order they came.
    lines: Vec<String>,
}

impl Watch {
    pub fn new(project: &str) -> Watch {
        Watch {
            project: project.to_owned(),
            last: "Starting".to_owned(),
            ..Watch::default()
        }
    }

    /// Asked, sent or fetched: a tool shows by its name alone, what left for the web and what
    /// was refused in full.
    pub fn step(&mut self, step: &RunStep) {
        let (line, kept) = match step {
            RunStep::Tool(name) => {
                self.last = tool(name);
                return;
            }
            RunStep::Search(query) => (format!("Searched · {}", query.0), &mut self.web),
            RunStep::Fetch(address) => (format!("Opened · {}", address.0), &mut self.web),
            RunStep::Refused {
                tool: name,
                input,
                why,
            } => {
                let why = why.map_or("Claude Code refused it", |why| why.words());
                (refused(name, &input.0, why), &mut self.refused)
            }
        };
        let line = shown_whole(&line);
        kept.push(line.clone());
        self.lines.push(line);
    }

    /// An ask of the agent's, which this version always refuses.
    pub fn asked(&mut self, asked: &Asked) {
        let line = match asked {
            Asked::Questions(questions) => {
                let texts: Vec<&str> = questions.0.iter().map(|q| q.text.as_str()).collect();
                format!("A question, not answered · {}", texts.join(" "))
            }
            Asked::Tool { name, input, .. } => {
                refused(name, &input.0, "HyperMe can't ask you about it yet")
            }
        };
        let line = shown_whole(&line);
        self.refused.push(line.clone());
        self.lines.push(line);
    }

    /// The running card, `elapsed` into the run.
    pub fn view(&self, elapsed: Duration) -> CommandView {
        let seconds = elapsed.as_secs();
        let first = format!("{}:{:02} · {}", seconds / 60, seconds % 60, self.last);
        let lines = std::iter::once(first)
            .chain(self.lines.iter().rev().take(SHOWN_LINES).cloned())
            .collect();
        CommandView {
            working: Some(Working::Deep),
            ..notice(&title(&self.project), lines, None)
        }
    }

    /// What the result's card keeps besides the reply.
    pub fn notes(self, reply: &DeepReply) -> Notes {
        Notes {
            project: self.project,
            sources: reply.sources.clone(),
            questions: reply.questions.clone(),
            web: self.web,
            refused: self
                .refused
                .iter()
                .map(|line| line.strip_prefix(REFUSED).unwrap_or(line).to_owned())
                .collect(),
        }
    }
}

/// `Read`, or `mail · search` for a connector's tool.
fn tool(name: &str) -> String {
    shown(&match name.strip_prefix("mcp__") {
        Some(name) => name.replacen("__", " · ", 1),
        None => name.to_owned(),
    })
}

/// How the running card's line of a refusal starts; the result's list has it as its title.
const REFUSED: &str = "Refused · ";

/// A refused call. The reason comes before the arguments, which may be long and are cut.
fn refused(name: &str, input: &serde_json::Value, why: &str) -> String {
    let input = match input {
        serde_json::Value::Null => String::new(),
        input => format!(" · {input}"),
    };
    format!("{REFUSED}{} · {why}{input}", tool(name))
}

/// What a deep draft's card keeps under ⌘K (R-32), in memory only, as the mail is.
#[derive(Clone, PartialEq, Eq)]
pub struct Notes {
    project: String,
    sources: Vec<String>,
    questions: Vec<String>,
    web: Vec<String>,
    refused: Vec<String>,
}

impl Notes {
    pub fn title(&self) -> String {
        title(&self.project)
    }

    /// The lists that hold something, each line with what to look at twice in it.
    pub fn views(&self, said: &[&str], thread: &[ThreadMessage]) -> Vec<DraftNotes> {
        [
            ("Open questions", &self.questions),
            // The agent's words, apart from what HyperMe saw leave.
            ("Sources", &self.sources),
            ("On the web", &self.web),
            ("Refused", &self.refused),
        ]
        .into_iter()
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(title, lines)| DraftNotes {
            title: title.to_owned(),
            lines: lines
                .iter()
                .map(|line| {
                    let found = marks(line, said, thread);
                    let mut words: Vec<String> = Vec::new();
                    for (_, why) in &found {
                        if !words.iter().any(|word| word == why) {
                            words.push((*why).to_owned());
                        }
                    }
                    DraftNote {
                        text: line.clone(),
                        marked: found.into_iter().map(|(text, _)| text).collect(),
                        words,
                    }
                })
                .collect(),
        })
        .collect()
    }
}

/// A run that ended with nothing: its card, whose Retry shows the start card again.
pub fn failure_view(failure: Failure, project: &DeepProject) -> CommandView {
    let minutes = project.time_limit_min;
    let (title, line) = match failure {
        Failure::NoResult => (
            "The agent did not return a draft",
            "Nothing was saved.".to_owned(),
        ),
        Failure::Start { given: false } => (
            "No draft from the deep task",
            "Claude Code started in a way HyperMe does not know. Nothing was sent to it.".into(),
        ),
        Failure::Start { given: true } => (
            "No draft from the deep task",
            "Claude Code started in a way HyperMe does not know. HyperMe stopped it. It had \
             already been given the mail."
                .to_owned(),
        ),
        Failure::NeverAllowed => (
            "HyperMe stopped the deep task",
            "Claude Code made a call HyperMe had not allowed. Nothing was saved.".to_owned(),
        ),
        Failure::SecretShown => (
            "HyperMe stopped the deep task",
            "A search showed a file that may hold secrets. Nothing was saved.".to_owned(),
        ),
        Failure::Garbled => (
            "HyperMe stopped the deep task",
            "Claude Code wrote something HyperMe can't read. Nothing was saved.".to_owned(),
        ),
        Failure::Turns => (
            "No draft from the deep task",
            format!(
                "Stopped after {} steps. Nothing was saved.",
                project.max_turns
            ),
        ),
        Failure::Budget => (
            "No draft from the deep task",
            format!(
                "Stopped at the ${:.2} limit. Nothing was saved.",
                project.budget_usd
            ),
        ),
        Failure::Time => (
            "No draft from the deep task",
            format!("Stopped after {minutes} minutes. Nothing was saved."),
        ),
        Failure::Agent => (
            "No draft from the deep task",
            "Claude Code ended before it had a draft. Nothing was saved.".to_owned(),
        ),
    };
    failed_view(title, &line, true)
}

/// The run was stopped by the user, or drafts were turned off (R-20, R-46).
pub fn stopped_view() -> CommandView {
    notice("Stopped. Nothing was saved.", vec![], None)
}

#[cfg(test)]
mod tests;
