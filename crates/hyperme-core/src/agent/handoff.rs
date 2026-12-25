//! Whether a request goes to the user's own Claude Code or Codex (specs/922-hyper-agent, R-36 to
//! R-39, R-44): one function over typed signals and an ordered list of small rules. A new rule is
//! one item of `RULES` and one row of its table test.
//!
//! Only `his_words` can say [`Handoff::Go`], and only from what he said, so [`Signals`] has no
//! place for text that was read. Every other rule can only propose, which waits for his Enter.

use serde::Deserialize;

use super::Stop;
use crate::commands::keywords;
use crate::commands::route::{Route, route};
use crate::dictionary::key;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    ClaudeCode,
    Codex,
}

/// The names he calls them by, folded; one that holds another comes first.
const AGENTS: &[(&str, Agent)] = &[
    ("claude code", Agent::ClaudeCode),
    ("claude", Agent::ClaudeCode),
    ("codex", Agent::Codex),
];

/// The phrases that are an order when they open the request, right after the name Hyper (R-36);
/// `{}` is the agent's name. They ship with the app and are never in the saved config (#575).
///
/// `true`: the phrase is a whole sentence ("que lo haga Codex"), so the task comes after a colon or
/// a semicolon. Otherwise it goes on from the phrase ("tell Codex to …").
const PHRASES: &[(&str, bool)] = &[
    ("que lo haga {}", true),
    ("pásaselo a {}", true),
    ("let {} do it", true),
    ("have {} do it", true),
    ("pass it to {}", true),
    ("pásale a {} que", false),
    ("dile a {} que", false),
    ("pídele a {} que", false),
    ("have {} look", false),
    ("have {} do", false),
    ("tell {} to", false),
    ("ask {} to", false),
];

/// Words after a phrase that are no task by themselves: "tell Claude to do it, please".
const NO_TASK: &[&str] = &[
    "do", "it", "this", "that", "at", "into", "please", "lo", "haga", "mire", "a", "esto", "eso",
    "por", "favor",
];

/// Words that point at something said elsewhere. With one among the first [`POINTS_WITHIN`] words
/// ("tell Codex to do it tomorrow"), what follows is not the task.
const POINTING: &[&str] = &[
    "it", "this", "that", "these", "those", "them", "lo", "esto", "eso",
];
const POINTS_WITHIN: usize = 5;

/// Words that take an order back or put it off with no pause before them ("… or not"). Only a
/// second net: what follows a pause never needs to be known ([`one_sentence`]).
const TAKEN_BACK: &[&str] = &[
    "or not",
    "better not",
    "never mind",
    "forget it",
    "wait",
    "maybe",
    "later",
    "tomorrow",
    "o no",
    "mejor no",
    "olvídalo",
    "espera",
    "quizá",
    "quizás",
    "a lo mejor",
    "luego",
    "más tarde",
    "mañana",
];

/// What a task needs and Hyper cannot do itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    Form,
    Shell,
    Code,
    Files,
    ManyItems,
}

/// Information a first try did not find (R-38).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// Only he can say it.
    HeKnows,
    /// A project or its files could hold it.
    InAProject,
}

/// One rule of his, a line in the config (R-44): a project's name, some words of the task, or
/// both, and "propose". It has no way to say "go".
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub project: Option<String>,
    pub task: Option<String>,
    pub then: Then,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Then {
    Propose,
}

impl Rule {
    /// All it names is in his words. A rule that names nothing matches nothing.
    fn matches(&self, said: &str) -> bool {
        let mut named = [&self.project, &self.task].into_iter().flatten().peekable();
        named.peek().is_some() && named.all(|words| keywords::holds(said, words))
    }
}

/// What is known of a request.
#[derive(Debug, Clone, Copy, Default)]
pub struct Signals<'a> {
    /// His own words, whole, with the name Hyper: the transcript, or what he typed. Never text
    /// that was read, selected or written by a model.
    pub said: &'a str,
    pub rules: &'a [Rule],
    pub needs: Option<Need>,
    /// What ended the reads.
    pub stopped: Option<Stop>,
    /// The model called a tool that does not exist.
    pub missing_tool: bool,
    pub missing: Option<Missing>,
    /// The model's own `hand_over`.
    pub model_asks: bool,
}

/// Why it is proposed; the card says it (R-41).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// He named the agent for it, but not as a clear order that opens the request.
    HeSaid(Agent),
    HisRule,
    Needs(Need),
    /// The time or the rounds were used up.
    UsedUp,
    /// The same call again and again, or a tool that does not exist.
    Tool,
    InAProject,
    ModelAsked,
}

/// What Hyper asks him.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// He gave the order with no task.
    WhatToHandOver(Agent),
    /// Something only he knows (R-38).
    WhatHeKnows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handoff {
    /// Hyper goes on by itself.
    Stay,
    Ask(Question),
    /// A card that waits for his Enter.
    Propose(Reason),
    /// He ordered it: it opens without asking.
    Go(Agent),
}

/// First match first (R-37).
const RULES: &[fn(&Signals<'_>) -> Option<Handoff>] = &[
    his_words, his_rules, needs, used_up, bad_tool, missing, model_asks,
];

/// What to do with a request.
pub fn decide(signals: &Signals<'_>) -> Handoff {
    RULES
        .iter()
        .find_map(|rule| rule(signals))
        .unwrap_or(Handoff::Stay)
}

/// The project a hand-over is for (R-39): the one of `projects` he named, or the only one there
/// is. Of "Faro" and "Faro Web", the longer when he says it. `None`: the card asks, also after
/// [`Handoff::Go`].
pub fn project<'a>(said: &str, projects: &[&'a str]) -> Option<&'a str> {
    let named: Vec<&str> = projects
        .iter()
        .copied()
        .filter(|name| keywords::holds(said, name))
        .collect();
    let part_of_another = |name: &str| {
        let mut others = named.iter().filter(|other| other.len() > name.len());
        others.any(|other| keywords::holds(other, name))
    };
    let named: Vec<&str> = named
        .iter()
        .copied()
        .filter(|name| !part_of_another(name))
        .collect();
    match (named.as_slice(), projects) {
        ([one], _) | ([], [one]) => Some(*one),
        _ => None,
    }
}

fn his_words(signals: &Signals<'_>) -> Option<Handoff> {
    // The router's own check of the name (#617). Words with no name before them, as with the
    // command key, are never an order.
    let (text, named) = match route(signals.said, false, false) {
        Route::Command { text } => (text, true),
        _ => (signals.said.trim().to_owned(), false),
    };
    if let Some((agent, task)) = opening(&text) {
        return Some(match task {
            Task::None => Handoff::Ask(Question::WhatToHandOver(agent)),
            Task::Clear if named && !signals.said.contains(['?', '¿']) => Handoff::Go(agent),
            _ => Handoff::Propose(Reason::HeSaid(agent)),
        });
    }
    closing(&text).map(|agent| Handoff::Propose(Reason::HeSaid(agent)))
}

fn his_rules(signals: &Signals<'_>) -> Option<Handoff> {
    let mut rules = signals.rules.iter().filter(|r| r.matches(signals.said));
    rules.next().map(|rule| match rule.then {
        Then::Propose => Handoff::Propose(Reason::HisRule),
    })
}

fn needs(signals: &Signals<'_>) -> Option<Handoff> {
    let need = signals.needs?;
    Some(Handoff::Propose(Reason::Needs(need)))
}

/// Not the cost limit: R-37 does not name it.
fn used_up(signals: &Signals<'_>) -> Option<Handoff> {
    match signals.stopped? {
        Stop::Time | Stop::Rounds | Stop::Reads => Some(Handoff::Propose(Reason::UsedUp)),
        Stop::Cost | Stop::Repeated => None,
    }
}

fn bad_tool(signals: &Signals<'_>) -> Option<Handoff> {
    let bad = signals.missing_tool || signals.stopped == Some(Stop::Repeated);
    bad.then_some(Handoff::Propose(Reason::Tool))
}

fn missing(signals: &Signals<'_>) -> Option<Handoff> {
    Some(match signals.missing? {
        Missing::HeKnows => Handoff::Ask(Question::WhatHeKnows),
        Missing::InAProject => Handoff::Propose(Reason::InAProject),
    })
}

fn model_asks(signals: &Signals<'_>) -> Option<Handoff> {
    signals
        .model_asks
        .then_some(Handoff::Propose(Reason::ModelAsked))
}

/// What comes after a phrase that opens the request.
enum Task {
    None,
    Clear,
    /// Words that may not be a task, or may take the order back.
    Unclear,
}

/// The agent and the task when one of [`PHRASES`] opens `text`.
fn opening(text: &str) -> Option<(Agent, Task)> {
    phrases().find_map(|(phrase, whole, agent)| {
        let task = task(after(text, &phrase)?, whole);
        Some((agent, task))
    })
}

/// The task in `rest`. It is clear only as one sentence with no pause in it, so whatever he adds
/// after one to take the order back or put it off makes Hyper ask, without knowing the words. One
/// word ("no") is no clear task, and neither is one that names an agent ("… or Codex").
fn task(rest: &str, whole: bool) -> Task {
    if no_task(rest) {
        return Task::None;
    }
    let pointed = if whole {
        Some(rest)
    } else {
        after_pointing(rest)
    };
    if let Some(rest) = pointed {
        return match rest.trim_start().strip_prefix([':', ';']) {
            Some(rest) => task(rest, false),
            None => Task::Unclear,
        };
    }
    let taken_back = TAKEN_BACK.iter().any(|words| keywords::holds(rest, words));
    let names_agent = AGENTS.iter().any(|(name, _)| keywords::holds(rest, name));
    let one_word = !rest.trim().contains(char::is_whitespace);
    if one_sentence(rest) && !(taken_back || names_agent || one_word) {
        Task::Clear
    } else {
        Task::Unclear
    }
}

/// What follows the first pointing word, when one is near the start.
fn after_pointing(rest: &str) -> Option<&str> {
    let mut rest = rest;
    for _ in 0..POINTS_WITHIN {
        rest = &rest[rest.find(char::is_alphanumeric)?..];
        let end = rest
            .find(|c: char| !c.is_alphanumeric())
            .unwrap_or(rest.len());
        let word = key(&rest[..end]);
        rest = &rest[end..];
        if POINTING.contains(&word.as_str()) {
            return Some(rest);
        }
    }
    None
}

/// Whether `text` has no mark but one at its end: no comma, full stop, question, quotation or new
/// line. One inside a word or a number ("don't", "2.3") is no pause.
fn one_sentence(text: &str) -> bool {
    let text = text.trim();
    let text = text.strip_suffix(['.', '!']).unwrap_or(text);
    text.char_indices().all(|(at, c)| {
        if c.is_alphanumeric() || (c.is_whitespace() && c != '\n') {
            return true;
        }
        let before = text[..at].chars().next_back();
        let after = text[at + c.len_utf8()..].chars().next();
        let between = |is: fn(char) -> bool| before.is_some_and(is) && after.is_some_and(is);
        match c {
            '\'' | '’' | '-' | '/' | '_' => between(char::is_alphanumeric),
            '.' => between(|c| c.is_ascii_digit()),
            _ => false,
        }
    })
}

/// The agent when `text` ends with a whole phrase, joined to what comes before it: "update the
/// libraries and pass it to Codex". In "I don't want que lo haga Codex" nothing joins it.
fn closing(text: &str) -> Option<Agent> {
    let starts = text
        .char_indices()
        .filter(|&(at, c)| c.is_alphanumeric() && !text[..at].ends_with(char::is_alphanumeric));
    let joined = |before: &str| {
        let before = before.trim_end();
        let last = before.rsplit(char::is_whitespace).next().map(key);
        before.ends_with([',', '.', ';', '—', '–'])
            || last.is_some_and(|word| word == "y" || word == "and")
    };
    starts
        .filter(|&(at, _)| joined(&text[..at]))
        .find_map(|(at, _)| {
            phrases()
                .filter(|(_, whole, _)| *whole)
                .find(|(phrase, _, _)| after(&text[at..], phrase).is_some_and(no_task))
                .map(|(_, _, agent)| agent)
        })
}

/// Every phrase with every agent's name in it.
fn phrases() -> impl Iterator<Item = (String, bool, Agent)> {
    PHRASES.iter().flat_map(|&(phrase, whole)| {
        AGENTS
            .iter()
            .map(move |&(name, agent)| (phrase.replace("{}", name), whole, agent))
    })
}

/// What is left of `text` after `phrase`, when `text` opens with it: the same words, whatever their
/// case and accents, with nothing but spaces between them. A pause inside a phrase ("tell Claude,
/// to be honest, …") makes it another sentence.
fn after<'a>(text: &'a str, phrase: &str) -> Option<&'a str> {
    let mut rest = text;
    for (n, word) in phrase.split(' ').enumerate() {
        if n > 0 {
            rest = rest.trim_start();
        }
        let end = rest
            .find(|c: char| !c.is_alphanumeric())
            .unwrap_or(rest.len());
        if key(&rest[..end]) != key(word) {
            return None;
        }
        rest = &rest[end..];
    }
    Some(rest)
}

fn no_task(rest: &str) -> bool {
    rest.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .all(|word| NO_TASK.contains(&key(word).as_str()))
}
