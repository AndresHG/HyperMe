//! Deep draft (specs/507-deep-runs-trial, slice 5): a reply written by a deep task in the user's
//! own Claude Code. ⌘↵ on a quick Draft's card shows the start card; Enter there starts the run;
//! its reply comes back as a Draft card, saved as any other. This is the one place where a deep
//! task meets mail: `hyperme_core::deep` knows nothing of it.

mod app;
mod ask;
mod servers;

use std::time::Duration;

use hyperme_core::config::DeepProject;
use hyperme_core::deep::asks::{Asked, Reply};
use hyperme_core::deep::claude::SignIn;
use hyperme_core::deep::run::{Failure, Step as RunStep};
use hyperme_core::deep::servers::projects_name;
use hyperme_core::mail::deep::{DeepReply, marks, shown, shown_whole};
use hyperme_core::mail::draft::ReadForReply;
use hyperme_core::sync::ThreadMessage;

use crate::deep_check::NotUsed;
use crate::mail_draft::{self, DraftCard, Target, failed_view, notice};
use crate::pill::{CommandView, DraftNote, DraftNotes, Working};
use crate::voice_commands::{Said, Step as Command};

#[cfg(test)]
pub use app::tests::marked_runs;
pub use app::{installed, launch, main, pick, pressed, quit, with_servers};
pub use ask::{AskPress, Asking, Pressed};

/// The second button of a quick Draft's card.
pub const BUTTON: &str = "Deep task";

/// The start card's button and ⌘K for the project's own tool servers (R-67).
const SERVERS_BUTTON: &str = "Tool servers";

/// The line when one is asked for while one runs (R-6).
pub const ALREADY_RUNNING: &str = "A deep task is already running";

/// The line on the quick draft that comes back after a stop (R-20, R-45).
pub const STOPPED: &str = "Deep task stopped. Nothing was saved.";

/// Said after a dictation that came before the start card (AC-63).
const INTERRUPTED: &str = "The deep task didn't start, because you dictated first. Press Close to \
    go back to your draft, then Deep task to try again.";

/// The most lines the running card shows, newest first.
const SHOWN_LINES: usize = 50;

/// The quick draft a deep one was asked from, kept with its card until there is a reply to take
/// its place (R-45). In memory only, as any Draft.
pub struct Quick {
    card: Box<DraftCard>,
    view: Box<CommandView>,
}

impl Quick {
    /// `view`: its card as it is parked ([`crate::pill::parked_draft`]), so it holds no keys when
    /// it comes back.
    pub fn new(card: DraftCard, view: CommandView) -> Quick {
        Quick {
            card: Box::new(card),
            view: Box::new(CommandView { note: None, ..view }),
        }
    }

    fn target(&self) -> &Target {
        &self.card.target
    }

    pub fn account(&self) -> &str {
        &self.card.target.account
    }

    /// A line of the agent's, with what to look at twice in it: not in this mail, nor the user's.
    fn marked(&self, line: String) -> DraftNote {
        noted(line, &mail_draft::user_words(&self.card), &self.card.thread)
    }

    /// The same, asked again from the command card `serial` that is on the panel (Retry).
    pub fn shown_as(mut self, serial: u64) -> Quick {
        self.view.serial = serial;
        self
    }

    /// The same, with what its card says when it comes back by itself.
    fn noted(mut self, note: &str) -> Quick {
        self.view.note = Some(note.to_owned());
        self
    }

    /// The quick draft's own card again, as it was.
    pub fn back(self, said: Said) -> Next {
        let step = mail_draft::Step::Card(self.card);
        let said = Some(said);
        (Command::Mail { step, said }, *self.view)
    }

    /// The same after a stop.
    pub fn stopped(self, said: Said) -> Next {
        self.noted(STOPPED).back(said)
    }
}

type Next = (Command, CommandView);

/// Where a deep draft is, with the quick draft it was asked from.
pub enum Step {
    /// The start card: Enter starts the run it told of, Esc starts nothing (R-4, R-5).
    Start(Quick, Box<Told>),
    /// It ended with nothing: Enter is Retry, which is the start card again.
    Failed(Quick),
    /// A card that only says something: why nothing can start, or that the mail needs no reply.
    Says(Quick),
}

impl Step {
    fn into_quick(self) -> Quick {
        match self {
            Step::Start(quick, _) | Step::Failed(quick) | Step::Says(quick) => quick,
        }
    }

    pub fn target(&self) -> &Target {
        match self {
            Step::Start(quick, _) | Step::Failed(quick) | Step::Says(quick) => quick.target(),
        }
    }
}

/// What to show or park when the card of `step` goes: the quick draft of a deep one (R-45). Any
/// other step comes back as it is.
pub fn gives_back(step: Command) -> Result<Next, Box<Command>> {
    match step {
        Command::Mail {
            step: mail_draft::Step::Deep(step),
            said: Some(said),
        } => Ok(step.into_quick().back(said)),
        step => Err(Box::new(step)),
    }
}

/// The Draft to park when the card of `step` is replaced: the one on that card, with what was typed
/// in it, or the quick draft of a deep one.
pub fn parks(step: Command, on_card: Option<CommandView>) -> Result<Next, Box<Command>> {
    match on_card {
        Some(view) => Ok((step, view)),
        None => gives_back(step),
    }
}

/// A dictation runs as the card of `step` comes, which then never offers it: what to park, or the
/// step to end, and the card to show afterwards as information, in the place of the one on the panel
/// whose step is gone. A start card could no longer start anything, so it says that nothing ran.
pub fn interrupted(step: Command, view: CommandView) -> (Result<Next, Box<Command>>, Next) {
    let offers = matches!(
        &step,
        Command::Mail {
            step: mail_draft::Step::Deep(Step::Start(..)),
            ..
        }
    );
    let left = gives_back(step);
    let said = left.as_ref().err().and_then(|step| step.said());
    let view = match offers {
        true => notice(
            "No draft from the deep task",
            vec![INTERRUPTED.to_owned()],
            None,
        ),
        false => view,
    };
    let after = crate::voice_commands::passive(view, said);
    (left, after)
}

/// What the start card told the user. When it is no longer so at Enter, the card shows again.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    /// The config's, and which of them runs (R-4a).
    pub projects: Vec<DeepProject>,
    pub chosen: usize,
    /// What Claude Code answered when it was asked who is signed in.
    pub asked: SignIn,
    /// Who pays, as the card says: that answer, or what an earlier start said instead.
    pub sign_in: SignIn,
    /// What each project configured, in the same order.
    pub servers: Vec<servers::Found>,
}

impl Told {
    fn project(&self) -> &DeepProject {
        &self.projects[self.chosen]
    }

    fn servers(&self) -> Option<&servers::Found> {
        self.servers.get(self.chosen)
    }

    /// The start card, with what the chosen project's servers add to it.
    fn view(&self) -> CommandView {
        let mut view = start_view(&self.projects, self.chosen, &Ready::Yes(self.sign_in));
        if let Some(found) = self.servers().filter(|_| view.main.is_some()) {
            view.lines.extend(found.line());
            view.more = found.any().then(|| SERVERS_BUTTON.to_owned());
        }
        view
    }

    /// The project of the key `n`, from 1; the same one when there is none.
    fn pick(&mut self, n: u8) {
        if let Some(at) = usize::from(n).checked_sub(1)
            && at < self.projects.len()
        {
            self.chosen = at;
        }
    }

    /// The start card after the key `n`: the same card, which the user is looking at.
    fn picked(&mut self, n: u8) -> CommandView {
        self.pick(n);
        CommandView {
            by_hand: true,
            ..self.view()
        }
    }
}

/// Whether Enter may start a run, from what is on this Mac now (R-11, R-12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ready {
    Yes(SignIn),
    /// Claude Code is in none of the known folders.
    Missing,
    /// No check of it counts now. `updated`: it is another file than the one that passed.
    Unchecked {
        updated: bool,
    },
    /// Its check runs, for the page.
    Checking,
    /// A check, a task or macOS spoke against it.
    Not(NotUsed),
}

/// The start card (R-4), with several projects to choose from when there are (R-4a). Without a
/// main button Enter does nothing, so nothing can start.
pub fn start_view(projects: &[DeepProject], chosen: usize, ready: &Ready) -> CommandView {
    let project = &projects[chosen];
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
        Ready::Unchecked { updated } => {
            let why = match updated {
                true => "was updated just now",
                false => "is not checked yet",
            };
            return refused(format!(
                "Claude Code {why}. Press Deep task again to check it."
            ));
        }
        Ready::Checking => {
            return refused(
                "Claude Code is being checked. Press Deep task again in a moment.".to_owned(),
            );
        }
        Ready::Not(why) => return notice(&title, why.lines(), None),
        Ready::Yes(SignIn::Nobody) => {
            return refused(
                "Sign in to Claude Code first: open Terminal and run claude once".into(),
            );
        }
        Ready::Yes(SignIn::Plan) => "Counts against your Claude plan".to_owned(),
        // Claude Code keeps this limit, and can go a little over it.
        Ready::Yes(SignIn::Key) => {
            format!("Stops at about ${:.2} on your API key", project.budget_usd)
        }
        Ready::Yes(SignIn::Unknown) => format!(
            "Counts against your Claude account; stops at about ${:.2}",
            project.budget_usd
        ),
    };
    let mut lines = vec![
        "Runs in your Claude Code".to_owned(),
        paid,
        // The clock stops while a card of the agent's is open, up to twice the limit (R-30).
        format!(
            "Up to {} min, or {} if it asks you something",
            project.time_limit_min,
            project.time_limit_min * 2
        ),
    ];
    if project.keep_thread {
        lines.push("Keeps a thread you can open".to_owned());
    }
    let several = projects.len() > 1;
    let names = projects.iter().map(|project| shown(&project.name));
    CommandView {
        options: names.filter(|_| several).collect(),
        chosen: several.then_some(chosen as u8 + 1),
        ..notice(&title, lines, Some("Start"))
    }
}

/// The card while Claude Code is checked before a deep task, and why (specs/507-check-it, R-18).
/// `asks`: macOS may ask before it opens it (R-17).
fn checking_view(updated: bool, asks: bool) -> CommandView {
    let why = match updated {
        true => "It was updated.",
        false => "HyperMe checks it once each time it opens.",
    };
    let mut lines = vec![why.to_owned()];
    if asks {
        lines.push("If macOS asks, press Open.".to_owned());
    }
    CommandView {
        working: Some(Working::Deep),
        ..notice("Checking Claude Code first", lines, None)
    }
}

/// How to go on when a task has no account to use. A key in Claude Code's settings opens it with no
/// question, so to run it is not enough.
const SIGN_IN_THERE: &str = "Open Terminal, run claude, type /login there and sign in";

/// The line when a task would have used the account `uses`, and the card had said `told` (spec
/// 507-check-it, R-3a).
fn other_account(told: SignIn, uses: SignIn) -> String {
    let name = |account| match account {
        SignIn::Plan => Some("your Claude plan"),
        SignIn::Key => Some("your API key"),
        SignIn::Nobody | SignIn::Unknown => None,
    };
    let why = match (name(uses), name(told)) {
        (Some(uses), Some(told)) => format!("Claude Code would use {uses}, not {told}"),
        (Some(uses), None) => format!("Claude Code would use {uses}"),
        (None, _) if uses == SignIn::Nobody => {
            "Claude Code has no account it can use for a deep task".to_owned()
        }
        (None, _) => "HyperMe does not know which account Claude Code would use".to_owned(),
    };
    format!("{why}. Nothing was sent to it.")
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
    /// The calls the user allowed.
    allowed: Vec<String>,
    /// All of them, in the order they came.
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
            RunStep::NotReady(name) => {
                let name = projects_name(name).unwrap_or(name);
                let line = format!("{name} did not start, so its tools aren't used");
                (line, &mut self.refused)
            }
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

    /// An ask of the agent's is over, with the user's answer, if they gave one.
    pub fn asked(&mut self, asked: &Asked, reply: Option<&Reply>) {
        let (line, kept) = match (asked, reply) {
            (Asked::Questions(questions), reply) => {
                let texts: Vec<&str> = questions.0.iter().map(|q| q.text.as_str()).collect();
                let texts = texts.join(" ");
                match reply {
                    Some(Reply::Answers(_)) => (format!("You answered · {texts}"), None),
                    _ => (
                        format!("A question, not answered · {texts}"),
                        Some(&mut self.refused),
                    ),
                }
            }
            (Asked::Tool { name, input, .. }, Some(Reply::Allow)) => (
                format!("{ALLOWED}{} · {}", tool(name), input.0),
                Some(&mut self.allowed),
            ),
            (Asked::Tool { name, input, .. }, _) => (
                refused(name, &input.0, "you did not allow it"),
                Some(&mut self.refused),
            ),
        };
        let line = shown_whole(&line);
        if let Some(kept) = kept {
            kept.push(line.clone());
        }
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
        let bare = |lines: &[String], start: &str| -> Vec<String> {
            let bare = |line: &String| line.strip_prefix(start).unwrap_or(line).to_owned();
            lines.iter().map(bare).collect()
        };
        Notes {
            project: self.project,
            sources: reply.sources.clone(),
            questions: reply.questions.clone(),
            web: self.web,
            allowed: bare(&self.allowed, ALLOWED),
            refused: bare(&self.refused, REFUSED),
        }
    }
}

/// `Read`, or `mail · search` for a connector's tool.
fn tool(name: &str) -> String {
    let parts = name
        .strip_prefix("mcp__")
        .and_then(|name| name.split_once("__"));
    shown(&match parts {
        // A project's server by the name the project gave it, not the run's.
        Some((server, tool)) => {
            format!("{} · {tool}", projects_name(server).unwrap_or(server))
        }
        None => name.strip_prefix("mcp__").unwrap_or(name).to_owned(),
    })
}

/// How the running card's line of a refusal starts; the result's list has it as its title.
const REFUSED: &str = "Refused · ";

/// The same of a call the user allowed.
const ALLOWED: &str = "You allowed · ";

/// A line of the agent's, with what to look at twice in it and why (R-32).
fn noted(line: String, said: &[&str], thread: &[ThreadMessage]) -> DraftNote {
    let found = marks(&line, said, thread);
    let mut words: Vec<String> = Vec::new();
    for (_, why) in &found {
        if !words.iter().any(|word| word == why) {
            words.push((*why).to_owned());
        }
    }
    DraftNote {
        text: line,
        marked: found.into_iter().map(|(text, _)| text).collect(),
        words,
    }
}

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
    allowed: Vec<String>,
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
            ("You allowed", &self.allowed),
            ("Refused", &self.refused),
        ]
        .into_iter()
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(title, lines)| DraftNotes {
            title: title.to_owned(),
            lines: lines
                .iter()
                .map(|line| noted(line.clone(), said, thread))
                .collect(),
        })
        .collect()
    }
}

/// A run that ended with nothing: its card, whose Retry shows the start card again.
pub fn failure_view(failure: Failure, project: &DeepProject) -> CommandView {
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
            "A search showed a file that may hold secrets. What it showed may already have gone to \
             Anthropic. Nothing was saved."
                .to_owned(),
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
            "Stopped at its time limit. Nothing was saved.".to_owned(),
        ),
        Failure::SignIn => (
            "No draft from the deep task",
            "Sign in to Claude Code first: open Terminal and run claude once. Nothing was saved."
                .to_owned(),
        ),
        Failure::Limit => (
            "No draft from the deep task",
            "The limit of your plan or key is reached. Use the quick draft for now. Nothing was \
             saved."
                .to_owned(),
        ),
        Failure::Agent => (
            "No draft from the deep task",
            "Claude Code ended before it had a draft. Nothing was saved.".to_owned(),
        ),
    };
    failed_view(title, &line, true)
}

/// The mail needs no reply (R-44): a quick draft's card for it, with the agent's reason as its own
/// words, and what left for the web or was refused, which has no other card to be on.
pub fn no_reply_view(read: &ReadForReply, why: &str, watch: Watch) -> CommandView {
    let mut view = mail_draft::no_reply_view(&read.fields, &read.thread, None);
    view.lines.push(format!("Claude Code says: {why}"));
    view.lines.extend(watch.lines);
    view
}

/// Drafts were turned off while it ran (R-46).
pub fn stopped_view() -> CommandView {
    notice("Stopped. Nothing was saved.", vec![], None)
}

#[cfg(test)]
mod tests;
