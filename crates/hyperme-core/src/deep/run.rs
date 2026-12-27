//! One deep run from its start to its end (spec 507, section 7): what goes to it, how long it
//! may take, and which ask is on the card. It knows no agent's messages; an [`AgentAdapter`]
//! turns those into [`Effect`]s. Time is handed in, so nothing here waits.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use super::Private;
use super::asks::{AskRequest, Queue, Reply};
use super::policy::{Refusal, RunPolicy};
use super::result::ResultSchema;

/// One task for the agent. It says nothing of what kind of task it is.
#[derive(Debug, Clone)]
pub struct RunSpec {
    /// The agent's program, and the version of it that passed the contract check (R-12).
    pub program: PathBuf,
    pub version: String,
    pub account: Account,
    /// Files that name the user's MCP servers. HyperMe hands over the path and never opens
    /// them (R-9a).
    pub mcp_config: Vec<PathBuf>,
    /// The project's own servers among them, by their names in this run, with the host that a call
    /// reaches when it leaves this Mac ([`super::servers::in_run`]).
    pub project: BTreeMap<String, Option<Private<String>>>,
    pub model: String,
    pub max_usd: f64,
    pub max_turns: u32,
    /// Leaves the agent's own transcript on the Mac (R-39).
    pub keep_thread: bool,
    pub schema: ResultSchema,
    pub input: Vec<Part>,
    pub policy: RunPolicy,
}

/// The only things of the user's environment that a run gets (R-10).
#[derive(Debug, Clone)]
pub struct Account {
    pub home: PathBuf,
    pub user: String,
    pub language: String,
    pub temporary: PathBuf,
}

/// A piece of what the agent gets, as it gets it: fenced by the caller when it is not the
/// user's own (R-7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// HyperMe's own fixed words.
    Task(String),
    /// The text the task is about ([`super::web::Seen::material`]).
    Material(Private<String>),
    /// Anything else of the user's ([`super::web::Seen::given`]).
    Given(Private<String>),
}

/// How to start the agent. It holds none of the task's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// The whole environment: nothing is inherited.
    pub env: BTreeMap<String, String>,
    pub folder: PathBuf,
}

/// What an adapter can promise. A policy names what it needs, and a run whose adapter lacks
/// one is refused, not run with less (AC-66).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guards {
    /// Every call is decided before it runs.
    pub every_call: bool,
    /// The agent's own web calls are among them.
    pub web_seen: bool,
    /// A call that gets no decision does not run.
    pub blocks_on_failure: bool,
    /// The agent's questions reach the user.
    pub questions: bool,
}

impl RunPolicy {
    /// What the read-only policy cannot do without.
    pub fn needs(&self) -> Guards {
        Guards {
            every_call: true,
            web_seen: true,
            blocks_on_failure: true,
            questions: true,
        }
    }
}

impl Guards {
    fn cover(self, needed: Guards) -> bool {
        (self.every_call || !needed.every_call)
            && (self.web_seen || !needed.web_seen)
            && (self.blocks_on_failure || !needed.blocks_on_failure)
            && (self.questions || !needed.questions)
    }
}

/// Finds the real place of a path the agent wrote: links resolved, `~` and relative paths taken
/// as the agent takes them, a part that does not exist kept as written. None when it cannot be
/// told; the call is refused then.
pub type Resolve<'a> = &'a dyn Fn(&str) -> Option<PathBuf>;

/// One agent program's way of talking.
pub trait AgentAdapter {
    fn guards(&self) -> Guards;

    /// The policy the run is held to.
    fn needs(&self) -> Guards;

    /// How to start it, and the first lines to write. Nothing private is in either.
    fn open(&self) -> (Command, Vec<String>);

    /// Reads one line the agent printed.
    fn on_line(&mut self, line: &str, resolve: Resolve<'_>) -> Vec<Effect>;

    /// The lines that answer an open ask. None for one that is not open.
    fn answer(&mut self, id: &str, reply: &Reply) -> Vec<String>;

    /// The time of its last [`Effect::Wake`] has come.
    fn woken(&mut self) -> Vec<Effect> {
        Vec::new()
    }
}

/// What a line of the agent's asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Send(Private<String>),
    /// [`AgentAdapter::woken`] is to be called in this long. A new one replaces the last.
    Wake(Duration),
    /// The agent has read every file it was started with. Nothing of the task was given yet.
    Ready,
    /// The agent has the task and works.
    Started,
    Step(Step),
    Ask(AskRequest),
    /// The agent took an ask back; nothing is to be sent for it.
    Withdrawn(String),
    Done(Private<Value>),
    Failed(Failure),
}

/// What the running line shows (R-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A tool at work: its name, never its input.
    Tool(String),
    Search(Private<String>),
    Fetch(Private<String>),
    /// A server that did not start, by name: its tools are refused (R-69).
    NotReady(String),
    /// A refused call. `why` is None when the agent program refused it itself, and `input` is
    /// null when the call could not be read.
    Refused {
        tool: String,
        input: Private<Value>,
        why: Option<Refusal>,
    },
}

/// Why a run ended with nothing. Holds no word of the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The program started in a way HyperMe does not know (R-12a).
    Start {
        given: bool,
    },
    /// It wrote something HyperMe cannot read (R-21a).
    Garbled,
    /// A call went through that was never allowed (R-13b).
    NeverAllowed,
    /// A result showed a file that may hold secrets (R-13d).
    SecretShown,
    /// No object, or one that does not fit (R-33).
    NoResult,
    Turns,
    Budget,
    Time,
    /// Nobody is signed in to the agent program, or not any more.
    SignIn,
    /// The user's plan or credits are used up.
    Limit,
    /// The agent program failed or ended by itself.
    Agent,
}

/// What the runner does, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Write(Private<String>),
    /// The files the agent was started with may go ([`Effect::Ready`]).
    Ready,
    /// Ends the agent's process group (R-20).
    Kill,
    /// Lets the agent end by itself: closes its input.
    Close,
    Show(AskRequest),
    Hide,
    Step(Step),
    Done(Private<Value>),
    Failed(Failure),
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Starting,
    Running,
    /// An ask is on the card.
    Waiting,
    Done,
    Stopped,
    Failed,
}

/// The adapter cannot promise what the policy needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unguarded;

/// A run. Every `now` is the time since it started.
#[derive(Debug)]
pub struct Run<A> {
    agent: A,
    state: State,
    limit: Duration,
    /// Time that counts: while no card was open (R-30).
    spent: Duration,
    seen_at: Duration,
    /// When the agent is to be woken.
    wake: Option<Duration>,
    asks: Queue,
}

impl<A: AgentAdapter> Run<A> {
    /// The run, how to start it and what to write first. Refused before anything starts when the
    /// adapter lacks a guard.
    pub fn start(agent: A, limit: Duration) -> Result<(Run<A>, Command, Vec<String>), Unguarded> {
        if !agent.guards().cover(agent.needs()) {
            return Err(Unguarded);
        }
        let (command, lines) = agent.open();
        let run = Run {
            agent,
            state: State::Starting,
            limit,
            spent: Duration::ZERO,
            seen_at: Duration::ZERO,
            wake: None,
            asks: Queue::default(),
        };
        Ok((run, command, lines))
    }

    pub fn state(&self) -> State {
        match self.state {
            State::Running if !self.asks.is_empty() => State::Waiting,
            state => state,
        }
    }

    fn over(&self) -> bool {
        matches!(self.state, State::Done | State::Stopped | State::Failed)
    }

    /// When [`Self::tick`] next has something to do.
    pub fn next_tick(&self) -> Option<Duration> {
        if self.over() {
            return None;
        }
        let hard = self.limit * 2;
        let next = match self.asks.ends() {
            Some(card) => card,
            None => self.seen_at + self.limit.saturating_sub(self.spent),
        };
        Some(next.min(hard).min(self.wake.unwrap_or(hard)))
    }

    /// Ends what ran out of time: the run, or the card (R-30, R-31). Or wakes the agent.
    pub fn tick(&mut self, now: Duration) -> Vec<Action> {
        if self.over() {
            return Vec::new();
        }
        let now = now.max(self.seen_at);
        if self.asks.is_empty() {
            self.spent += now - self.seen_at;
        }
        self.seen_at = now;
        if self.spent >= self.limit || now >= self.limit * 2 {
            return self.end(State::Failed, Action::Failed(Failure::Time));
        }
        if self.wake.is_some_and(|wake| now >= wake) {
            self.wake = None;
            let effects = self.agent.woken();
            return self.follow(effects);
        }
        match self.asks.front() {
            Some(ask) if self.asks.ends().is_some_and(|ends| now >= ends) => {
                let id = ask.id.clone();
                self.reply(&id, &Reply::Refuse)
            }
            _ => Vec::new(),
        }
    }

    pub fn on_line(&mut self, now: Duration, line: &str, resolve: Resolve<'_>) -> Vec<Action> {
        // What the agent said may change what it is woken for: the mail is not given while an answer
        // about its servers waits to be read (R-69). The next tick wakes it.
        let wake = self.wake.take();
        let mut actions = self.tick(now);
        if self.over() {
            return actions;
        }
        self.wake = wake;
        let effects = self.agent.on_line(line, resolve);
        actions.extend(self.follow(effects));
        actions
    }

    fn follow(&mut self, effects: Vec<Effect>) -> Vec<Action> {
        let mut actions = Vec::new();
        for effect in effects {
            match effect {
                Effect::Send(line) => actions.push(Action::Write(line)),
                Effect::Wake(after) => self.wake = Some(self.seen_at + after),
                Effect::Ready => actions.push(Action::Ready),
                Effect::Started => self.state = State::Running,
                Effect::Step(step) => actions.push(Action::Step(step)),
                Effect::Ask(ask) => {
                    if self.asks.push(ask.clone(), self.seen_at) {
                        actions.push(Action::Show(ask));
                    }
                }
                Effect::Withdrawn(id) => actions.extend(self.close(&id)),
                Effect::Done(result) => {
                    actions.extend(self.end(State::Done, Action::Done(result)));
                    return actions;
                }
                Effect::Failed(failure) => {
                    actions.extend(self.end(State::Failed, Action::Failed(failure)));
                    return actions;
                }
            }
        }
        actions
    }

    /// The user's answer to the ask on the card. One for another ask is dropped (R-21a).
    pub fn answer(&mut self, now: Duration, id: &str, reply: &Reply) -> Vec<Action> {
        let mut actions = self.tick(now);
        if self.asks.front().is_some_and(|ask| ask.id == id) {
            actions.extend(self.reply(id, reply));
        }
        actions
    }

    /// Esc on the running line (R-20).
    pub fn stop(&mut self) -> Vec<Action> {
        if self.over() {
            return Vec::new();
        }
        self.end(State::Stopped, Action::Stopped)
    }

    /// The agent's process is gone.
    pub fn exited(&mut self) -> Vec<Action> {
        if self.over() {
            return Vec::new();
        }
        self.end(State::Failed, Action::Failed(Failure::Agent))
    }

    fn reply(&mut self, id: &str, reply: &Reply) -> Vec<Action> {
        let mut actions = self.write(id, reply);
        actions.extend(self.close(id));
        actions
    }

    fn write(&mut self, id: &str, reply: &Reply) -> Vec<Action> {
        let lines = self.agent.answer(id, reply);
        lines
            .into_iter()
            .map(|line| Action::Write(Private(line)))
            .collect()
    }

    /// Takes an ask away, and shows the next if it was on the card.
    fn close(&mut self, id: &str) -> Vec<Action> {
        if !self.asks.take(id, self.seen_at) {
            return Vec::new();
        }
        let next = self.asks.front().cloned().map(Action::Show);
        std::iter::once(Action::Hide).chain(next).collect()
    }

    /// Every open ask is refused first, so none is left without an answer (R-22).
    fn end(&mut self, state: State, last: Action) -> Vec<Action> {
        self.state = state;
        let open = self.asks.drain();
        let mut actions: Vec<Action> = open
            .iter()
            .flat_map(|id| self.write(id, &Reply::Refuse))
            .collect();
        if !open.is_empty() {
            actions.push(Action::Hide);
        }
        actions.push(if state == State::Done {
            Action::Close
        } else {
            Action::Kill
        });
        actions.push(last);
        actions
    }
}

/// The folders a program of the user's is looked for in, and where the agent's own MCP servers
/// find theirs (R-10, R-11): never a shell's `PATH`.
pub fn install_folders(home: &Path) -> Vec<PathBuf> {
    std::iter::once(home.join(".local/bin"))
        .chain(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(PathBuf::from))
        .collect()
}

#[cfg(test)]
mod tests;
