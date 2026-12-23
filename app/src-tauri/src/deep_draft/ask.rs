//! The question card (spec 507, R-22 to R-31): what the agent asks while it waits, and which key
//! of the user's answers it. Only decided here; `runtime` shows the card and keeps the keyboard,
//! and [`hyperme_core::deep::run::Run`] holds the order, the limits and the one answer to each.

use std::time::{Duration, Instant};

use hyperme_core::deep::Private;
use hyperme_core::deep::asks::{Answer, AskRequest, Asked, Question, Reply};
use hyperme_core::deep::web::Carried;
use hyperme_core::mail::deep::{shown, shown_exactly, shown_whole};

use super::Quick;
use crate::mail_draft::notice;
use crate::pill::{AskCall, AskOption, AskQuestion, AskView, CommandView, DraftNote, Working};

/// A key this soon after the card shows, or after another key, was meant for something else (R-27).
const GUARD: Duration = Duration::from_millis(500);

/// The most of a call's arguments the card shows before ⌘K (R-24).
const CUT_LINES: usize = 8;
const CUT_CHARS: usize = 400;

/// The most it shows at all. Nobody reads more, so nobody may allow it.
const MOST_CHARS: usize = 20_000;

/// Said on every ask (R-26).
const ASKED_BY: &str = "Asked by the agent; the mail it read may have shaped this";

/// Said on a tool HyperMe does not know (R-24).
const UNKNOWN: &str = "HyperMe can't tell whether this tool only reads";

/// The end of each line that says why the card has no `A`.
const REFUSE_IT: &str = "so you can't allow it. Refuse it and the agent goes on without it";

/// What the user does on the card. The page tells every key it gets while the card has the
/// keyboard, so that one typed fast is never an answer.
#[derive(Clone, PartialEq, Eq, serde::Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AskPress {
    /// A key that answers nothing: typing, or one held down.
    Other,
    /// `A`.
    Allow,
    Enter,
    Esc,
    Digit {
        n: u8,
    },
    /// The button that refuses, or leaves a question without an answer.
    Refuse,
    /// ⌘K, or its button.
    More,
    /// Not the user's: the end of a call's arguments has been in view.
    Seen,
    /// An option clicked, from 1.
    Pick {
        n: u8,
    },
    /// Their own words, or none for what is picked: Enter in the field, or the button.
    Send {
        text: String,
    },
}

impl AskPress {
    /// It came from the keyboard. One of these during a dictation is the dictation's.
    pub fn is_key(&self) -> bool {
        use AskPress::{Allow, Digit, Enter, Esc, Other};
        matches!(self, Other | Allow | Enter | Esc | Digit { .. })
    }
}

/// What a press comes to.
#[derive(Debug, PartialEq, Eq)]
pub enum Pressed {
    Nothing,
    /// The card changed.
    Draw,
    Reply(Reply),
}

/// A question as it shows, and its options with their descriptions.
type Shown = (DraftNote, Vec<(DraftNote, DraftNote)>);

/// The ask on the card.
pub struct Asking {
    /// The card's own number: a press for another card is dropped.
    pub id: u64,
    ask: AskRequest,
    title: String,
    questions: Vec<Shown>,
    /// The arguments of a tool, a line each.
    lines: Vec<DraftNote>,
    /// The arguments are longer than what it shows at all.
    too_long: bool,
    /// All of the arguments are on the card.
    whole: bool,
    /// And their end has been in view: the card scrolls, so being on it is not enough.
    seen: bool,
    /// Answers to the questions before this one.
    answers: Vec<Answer>,
    /// The options picked so far of a question that takes several.
    picked: Vec<usize>,
    /// None until the card is on the screen: nothing answers it before.
    shown_at: Option<Instant>,
    key_at: Option<Instant>,
    reply: Option<Reply>,
}

impl Asking {
    pub fn new(id: u64, project: &str, ask: AskRequest, quick: &Quick) -> Asking {
        let mut left = MOST_CHARS;
        let mut lines = match &ask.what {
            Asked::Questions(_) => Vec::new(),
            Asked::Tool { input, .. } => arguments(&input.0),
        };
        let too_long = lines.iter().map(|line| line.chars().count()).sum::<usize>() > MOST_CHARS;
        for line in &mut lines {
            *line = line.chars().take(left).collect();
            left -= line.chars().count();
        }
        let questions = match &ask.what {
            Asked::Questions(questions) => questions.0.iter().map(|q| of(quick, q)).collect(),
            Asked::Tool { .. } => Vec::new(),
        };
        Asking {
            id,
            ask,
            title: format!("The agent asks · Deep task · {}", shown(project)),
            questions,
            lines: lines.into_iter().map(|line| quick.marked(line)).collect(),
            too_long,
            whole: false,
            seen: false,
            answers: Vec::new(),
            picked: Vec::new(),
            shown_at: None,
            key_at: None,
            reply: None,
        }
    }

    /// The agent's name for the ask.
    pub fn agents_id(&self) -> &str {
        &self.ask.id
    }

    /// The ask, and what the user answered, if they did.
    pub fn ends(self) -> (Asked, Option<Reply>) {
        (self.ask.what, self.reply)
    }

    /// The card comes to the screen, now: also when it comes back.
    pub fn shows(&mut self, now: Instant) {
        self.shown_at = Some(now);
    }

    fn question(&self) -> Option<&Question> {
        match &self.ask.what {
            Asked::Questions(questions) => questions.0.get(self.answers.len()),
            Asked::Tool { .. } => None,
        }
    }

    /// A question still waits, so words spoken for it have a field to go to.
    pub fn takes_words(&self) -> bool {
        self.reply.is_none() && self.question().is_some()
    }

    fn is_tool(&self) -> bool {
        matches!(self.ask.what, Asked::Tool { .. })
    }

    /// More of the arguments waits behind ⌘K.
    fn cut(&self) -> bool {
        let chars: usize = self
            .lines
            .iter()
            .map(|line| line.text.chars().count())
            .sum();
        !self.whole && (self.lines.len() > CUT_LINES || chars > CUT_CHARS)
    }

    /// Whether the card offers `A`, now or once ⌘K has shown everything.
    fn may_allow(&self) -> bool {
        !self.too_long && matches!(&self.ask.what, Asked::Tool { carries: None, .. })
    }

    /// What `press` does at `now`. `held`: the card has the keyboard, which it gets by a click on it
    /// (R-27a). Once there is an answer, nothing does anything (R-22).
    pub fn press(&mut self, press: AskPress, held: bool, now: Instant) -> Pressed {
        let lately =
            |at: Option<Instant>| at.is_some_and(|at| now.saturating_duration_since(at) < GUARD);
        let quiet = !lately(self.key_at);
        if press.is_key() {
            self.key_at = Some(now);
        }
        if press == AskPress::Seen {
            if self.seen || self.cut() || !self.is_tool() {
                return Pressed::Nothing;
            }
            self.seen = true;
            return Pressed::Draw;
        }
        if self.reply.is_some() || self.shown_at.is_none() || lately(self.shown_at) {
            return Pressed::Nothing;
        }
        let done = match press {
            // Esc is the card's before a click too, from the card keys.
            AskPress::Esc | AskPress::Refuse => Pressed::Reply(Reply::Refuse),
            AskPress::Enter if held && self.is_tool() => Pressed::Reply(Reply::Refuse),
            AskPress::Enter if held => self.send(""),
            AskPress::Allow if held && quiet && self.may_allow() && !self.cut() && self.seen => {
                Pressed::Reply(Reply::Allow)
            }
            AskPress::Digit { n } if held && quiet => self.pick(n),
            AskPress::Pick { n } => self.pick(n),
            AskPress::Send { text } => self.send(&text),
            AskPress::More if self.cut() => {
                self.whole = true;
                // There is more to read before an answer.
                self.shown_at = Some(now);
                Pressed::Draw
            }
            _ => Pressed::Nothing,
        };
        let done = match done {
            Pressed::Reply(Reply::Answers(mut given)) => {
                self.answers.append(&mut given);
                self.picked.clear();
                self.shown_at = Some(now);
                match self.question() {
                    Some(_) => Pressed::Draw,
                    None => Pressed::Reply(Reply::Answers(std::mem::take(&mut self.answers))),
                }
            }
            done => done,
        };
        if let Pressed::Reply(reply) = &done {
            self.reply = Some(reply.clone());
        }
        done
    }

    /// The option `n`, from 1: the answer, or one more or less of several.
    fn pick(&mut self, n: u8) -> Pressed {
        let Some(question) = self.question() else {
            return Pressed::Nothing;
        };
        let at = usize::from(n).checked_sub(1);
        let Some(at) = at.filter(|at| *at < question.options.len()) else {
            return Pressed::Nothing;
        };
        if !question.several {
            return one(Answer::Picked(vec![at]));
        }
        match self.picked.iter().position(|picked| *picked == at) {
            Some(place) => {
                self.picked.remove(place);
            }
            None => {
                self.picked.push(at);
                self.picked.sort_unstable();
            }
        }
        Pressed::Draw
    }

    /// Their own words, else the options picked.
    fn send(&mut self, text: &str) -> Pressed {
        if self.question().is_none() {
            return Pressed::Nothing;
        }
        if !text.trim().is_empty() {
            return one(Answer::Typed(Private(text.to_owned())));
        }
        if self.picked.is_empty() {
            return Pressed::Nothing;
        }
        one(Answer::Picked(self.picked.clone()))
    }

    pub fn view(&self, held: bool) -> CommandView {
        let at = self.answers.len();
        let question =
            self.question()
                .zip(self.questions.get(at))
                .map(|(question, (text, options))| AskQuestion {
                    text: text.clone(),
                    options: options
                        .iter()
                        .enumerate()
                        .map(|(at, (label, description))| AskOption {
                            label: label.clone(),
                            description: description.clone(),
                            picked: self.picked.contains(&at),
                        })
                        .collect(),
                    several: question.several,
                    at: at as u32 + 1,
                    of: self.questions.len() as u32,
                });
        let mut lines = vec![ASKED_BY.to_owned()];
        let call = match &self.ask.what {
            Asked::Questions(_) => None,
            Asked::Tool { name, carries, .. } => {
                lines.push(UNKNOWN.to_owned());
                let (server, tool) = parts(name);
                Some(AskCall {
                    server,
                    tool,
                    arguments: self.arguments(),
                    cut: self.cut(),
                    seen: self.seen,
                    warning: match (carries, self.too_long) {
                        (Some(carries), _) => Some(warning(*carries)),
                        (None, true) => {
                            Some(format!("This is too long to show whole, {REFUSE_IT}"))
                        }
                        (None, false) => None,
                    },
                    may_allow: self.may_allow(),
                })
            }
        };
        CommandView {
            working: Some(Working::Deep),
            ask: Some(Box::new(AskView {
                id: self.id,
                held,
                question,
                call,
            })),
            ..notice(&self.title, lines, None)
        }
    }

    /// The arguments as they show now.
    fn arguments(&self) -> Vec<DraftNote> {
        if !self.cut() {
            return self.lines.clone();
        }
        let mut left = CUT_CHARS;
        let mut kept = Vec::new();
        for line in self.lines.iter().take(CUT_LINES) {
            if left == 0 {
                break;
            }
            let text: String = line.text.chars().take(left).collect();
            left -= text.chars().count();
            let marked = line.marked.iter().filter(|marked| text.contains(*marked));
            kept.push(DraftNote {
                marked: marked.cloned().collect(),
                text,
                words: line.words.clone(),
            });
        }
        kept
    }
}

fn of(quick: &Quick, question: &Question) -> Shown {
    let options = question.options.iter().map(|option| {
        (
            quick.marked(shown_whole(&option.label)),
            quick.marked(shown_whole(&option.description)),
        )
    });
    (quick.marked(shown_whole(&question.text)), options.collect())
}

fn one(answer: Answer) -> Pressed {
    Pressed::Reply(Reply::Answers(vec![answer]))
}

/// The server and the tool of `mcp__server__tool`; a name of another shape is all tool.
fn parts(name: &str) -> (String, String) {
    let (server, tool) = name
        .strip_prefix("mcp__")
        .and_then(|name| name.split_once("__"))
        .unwrap_or(("", name));
    (shown_exactly(server), shown_exactly(tool))
}

/// Each argument on a line of its own, its value as JSON: a text keeps its quotes and shows its
/// line ends, so it can't pass for another argument.
fn arguments(input: &serde_json::Value) -> Vec<String> {
    match input.as_object() {
        Some(fields) => fields
            .iter()
            .map(|(name, value)| {
                let name = serde_json::Value::from(name.as_str());
                shown_exactly(&format!("{name}: {value}"))
            })
            .collect(),
        None => vec![shown_exactly(&input.to_string())],
    }
}

/// Why the card has no `A` (R-24).
fn warning(carries: Carried) -> String {
    let what = match carries {
        Carried::Material => "This sends words from the mail",
        Carried::Given => "This sends words you wrote",
        Carried::Contact => "This sends an address or a phone number from the mail",
        Carried::Key => "This sends what looks like a key",
        Carried::Read => "This sends text the agent has read",
    };
    format!("{what}, {REFUSE_IT}")
}

#[cfg(test)]
mod tests;
