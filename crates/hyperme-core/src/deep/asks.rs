//! What the agent asks the user while it waits: its own questions, and tools HyperMe does not
//! know (spec 507, R-21 to R-31). One shows at a time, in order.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use serde_json::Value;

use super::Private;
use super::web::Carried;

/// How long a card waits before it is answered as Esc (R-31).
pub const CARD_LIMIT: Duration = Duration::from_secs(10 * 60);

/// One ask, waiting for exactly one answer.
#[derive(Debug, Clone, PartialEq)]
pub struct AskRequest {
    /// The agent's name for it.
    pub id: String,
    pub what: Asked,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// Answered together, once the last has an answer.
    Questions(Private<Vec<Question>>),
    /// A tool nobody listed that its server says only reads, with its whole arguments.
    Tool {
        name: String,
        input: Private<Value>,
        /// What private thing the arguments hold: then the card offers no way to allow it.
        carries: Option<Carried>,
        /// The host its words go to, for a server of the project's that is not on this Mac (R-71).
        leaves_to: Option<Private<String>>,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub struct Question {
    pub text: String,
    /// Empty when only a typed answer will do.
    pub options: Vec<Choice>,
    pub several: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub description: String,
}

/// The agent's words, which may be the task's (R-37).
impl fmt::Debug for Question {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(private)")
    }
}

impl fmt::Debug for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(private)")
    }
}

/// The user's answer to one question: options by place, or their own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Picked(Vec<usize>),
    Typed(Private<String>),
}

/// The user's answer to an ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Esc, Enter on a tool, the time limit, or the end of the run.
    Refuse,
    /// This one call (R-18).
    Allow,
    /// One for each question, in order.
    Answers(Vec<Answer>),
}

/// The questions of an AskUserQuestion call. None when they are not of a shape the card can
/// show: they are refused then (R-23).
pub fn questions(input: &Value) -> Option<Vec<Question>> {
    let listed = input.get("questions")?.as_array()?;
    let questions: Vec<Question> = listed.iter().map(question).collect::<Option<_>>()?;
    // The answers go back by the question's text, so two alike could not be told apart.
    let alike =
        (1..questions.len()).any(|at| questions[..at].iter().any(|q| q.text == questions[at].text));
    ((1..=4).contains(&questions.len()) && !alike).then_some(questions)
}

fn question(value: &Value) -> Option<Question> {
    let text = value.get("question")?.as_str()?.to_owned();
    let options = match value.get("options") {
        None => Vec::new(),
        Some(options) => options
            .as_array()?
            .iter()
            .map(|option| {
                Some(Choice {
                    label: option.get("label")?.as_str()?.to_owned(),
                    description: match option.get("description") {
                        None => String::new(),
                        Some(text) => text.as_str()?.to_owned(),
                    },
                })
            })
            .collect::<Option<_>>()?,
    };
    let several = match value.get("multiSelect") {
        None => false,
        Some(several) => several.as_bool()?,
    };
    (!text.trim().is_empty() && matches!(options.len(), 0 | 2..=4)).then_some(Question {
        text,
        options,
        several,
    })
}

impl Question {
    /// The answer as the agent gets it. None when it does not answer this question.
    pub fn answered(&self, answer: &Answer) -> Option<String> {
        match answer {
            Answer::Typed(Private(text)) => (!text.trim().is_empty()).then(|| text.clone()),
            Answer::Picked(places) => {
                if places.is_empty() || (places.len() > 1 && !self.several) {
                    return None;
                }
                let labels: Option<Vec<&str>> = places
                    .iter()
                    .map(|place| Some(self.options.get(*place)?.label.as_str()))
                    .collect();
                Some(labels?.join(", "))
            }
        }
    }
}

/// The asks of a run: the first is on the card, the others wait behind it (R-28).
#[derive(Debug, Default)]
pub struct Queue {
    waiting: VecDeque<AskRequest>,
    /// When the first came to the card.
    since: Duration,
}

impl Queue {
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// The one on the card.
    pub fn front(&self) -> Option<&AskRequest> {
        self.waiting.front()
    }

    /// When the one on the card has waited long enough.
    pub fn ends(&self) -> Option<Duration> {
        self.front().map(|_| self.since + CARD_LIMIT)
    }

    /// Adds an ask. Whether it goes to the card at once.
    pub fn push(&mut self, ask: AskRequest, now: Duration) -> bool {
        self.waiting.push_back(ask);
        let first = self.waiting.len() == 1;
        if first {
            self.since = now;
        }
        first
    }

    /// Takes an ask out. Whether it was the one on the card.
    pub fn take(&mut self, id: &str, now: Duration) -> bool {
        let first = self.front().is_some_and(|ask| ask.id == id);
        self.waiting.retain(|ask| ask.id != id);
        if first {
            self.since = now;
        }
        first
    }

    /// Every ask's id, in order, leaving none.
    pub fn drain(&mut self) -> Vec<String> {
        self.waiting.drain(..).map(|ask| ask.id).collect()
    }
}

#[cfg(test)]
mod tests;
