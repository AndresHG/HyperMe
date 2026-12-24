//! Reads one source and keeps what it says (spec 12, `intake.md`, R-59, R-60 and R-69): whether it may
//! be read now, one request, and the same question again before anything is saved. It knows no kind of
//! source, no switch and no clock: the app gives them.

use hyperme_core::commands::tools::Tool;
use hyperme_core::config::ReasoningWire;
use hyperme_core::knowledge::change::SourceKind;
use hyperme_core::knowledge::intake::{ABOUT_TOOL, Checked, No, ROOM, Source, TOOL};
use hyperme_core::knowledge::intake::{ask, check, schema};
use hyperme_core::llm::{Event, LanguageModel, Message, Output, Request, ToolChoice};
use serde_json::Value;

use crate::intake_store::{Ended, Folder, IntakeError, IntakeStore};
use crate::knowledge_store::{Disk, KnowledgeStore};

/// The most an answer may have, thinking included.
const ANSWER: u32 = 16_000;

/// A request that failed is made this many times in all, and then the user sees it.
const TRIES: u32 = 3;

/// What the user allows, asked anew each time and never kept.
pub trait Allows: Sync {
    /// `None` when that kind is off or the source is excluded; else whether its facts are shown first.
    fn show_first(&self, kind: SourceKind, source: &str) -> Option<bool>;

    /// The user dictates, a command runs, or the power is low.
    fn busy(&self) -> bool;
}

/// What learning may cost, over all kinds of source. In millionths of a dollar.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub month: i64,
    pub reads_a_day: u32,
}

/// The model's price, in dollars for a million tokens, which is millionths of a dollar for one.
#[derive(Debug, Clone, Copy)]
pub struct Price {
    pub input: f64,
    pub output: f64,
}

impl Price {
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "a count of tokens and a price"
    )]
    fn of(self, input: u64, output: u64) -> i64 {
        (input as f64 * self.input + output as f64 * self.output).ceil() as i64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Turned off or excluded, before the request or while it ran: nothing is saved.
    Off,
    Busy,
    /// The month's money or the day's reads are used up.
    Limit,
    Nothing(No),
    /// It may be tried again later.
    Failed,
    /// It was tried enough.
    GaveUp,
    /// How many of its facts are saved and how many wait. `more` when it did not all fit in one read.
    Read {
        saved: usize,
        waiting: usize,
        more: bool,
    },
}

/// Where learning writes, and with what it reads.
#[derive(Debug)]
pub struct Learning<'a, M, D: Disk> {
    pub model: &'a M,
    pub reasoning: ReasoningWire,
    pub price: Price,
    pub limits: Limits,
    pub store: &'a mut IntakeStore,
    pub folder: &'a mut KnowledgeStore<D>,
}

impl<M: LanguageModel + Sync, D: Disk> Learning<'_, M, D> {
    /// Reads what is new in a source. `at` is now, in RFC 3339. Only one runs at a time, since it
    /// holds the store.
    pub async fn read(
        &mut self,
        source: &Source,
        allows: &impl Allows,
        at: &str,
    ) -> Result<Outcome, IntakeError> {
        let allowed = || allows.show_first(source.kind, &source.id);
        if allowed().is_none() {
            return Ok(Outcome::Off);
        }
        if allows.busy() {
            return Ok(Outcome::Busy);
        }
        let read = self.store.pieces(source.kind, &source.id)?;
        let waiting = self.waiting()?;
        let struck = self.folder.struck()?;
        let now = Folder::read(self.folder)?;
        let asked = match now.with(&struck, &waiting, |base| ask(source, &read, base, ROOM)) {
            Ok(asked) => asked,
            Err(no) => return Ok(Outcome::Nothing(no)),
        };
        if self.store.tries(&asked.read)? >= TRIES {
            return Ok(Outcome::GaveUp);
        }
        let schema = schema();
        // A token has more than two letters, so it costs no more than this.
        let letters = asked.system.len() + asked.text.len() + schema.to_string().len();
        let most = self.price.of(letters as u64 / 2, ANSWER.into());
        let (spent, reads) = self.store.spent(at)?;
        if spent + most > self.limits.month || reads >= self.limits.reads_a_day {
            return Ok(Outcome::Limit);
        }
        // Counted before it is sent: a stop in the middle has cost money too.
        let call = self.store.call(&asked.read, most, at)?;
        let (answer, used) = self.answer(&asked.system, &asked.text, schema).await;
        if let Some((input, output)) = used {
            self.store.cost(call, self.price.of(input, output))?;
        }

        // What the user turned off meanwhile saves nothing.
        let Some(show_first) = allowed() else {
            return Ok(Outcome::Off);
        };
        let waiting = self.waiting()?;
        let struck = self.folder.struck()?;
        let now = Folder::read(self.folder)?;
        let checked = answer.and_then(|answer| {
            now.with(&struck, &waiting, |base| {
                check(&asked, &answer, base, show_first).ok()
            })
        });
        let Some((good, _)) = checked else {
            self.store.ended_badly(&asked, Ended::Failed, at)?;
            return Ok(Outcome::Failed);
        };
        let facts: Vec<_> = good
            .into_iter()
            .enumerate()
            .map(|(n, fact)| (fact_id(&asked.read, n), fact))
            .collect();
        self.store
            .keep(&asked, &facts, &format!("read-{}", asked.read), at)?;
        self.store.finish(self.folder, at)?;
        let mine = |(id, _): &&(String, Checked)| facts.iter().any(|(fact, _)| fact == id);
        let waiting = self.store.waiting()?.iter().filter(mine).count();
        Ok(Outcome::Read {
            saved: facts.len() - waiting,
            waiting,
            more: asked.rest > 0,
        })
    }

    /// The user's yes to facts that waited, and how many are saved by it. Those of a source that is off
    /// or excluded by now go on waiting.
    pub fn accept(
        &mut self,
        accepted: &[(String, Checked)],
        allows: &impl Allows,
        change: &str,
        at: &str,
    ) -> Result<usize, IntakeError> {
        let allowed = |(_, fact): &&(String, Checked)| {
            allows.show_first(fact.from.kind, &fact.from.id).is_some()
        };
        let accepted: Vec<_> = accepted.iter().filter(allowed).cloned().collect();
        self.store.accept(&accepted, change)?;
        self.store.finish(self.folder, at)
    }

    fn waiting(&self) -> Result<Vec<Checked>, IntakeError> {
        let all = self.store.waiting()?;
        Ok(all.into_iter().map(|(_, fact)| fact).collect())
    }

    /// The arguments of the model's call, `None` when it made none, and the tokens it took.
    async fn answer(
        &self,
        system: &str,
        text: &str,
        schema: Value,
    ) -> (Option<Value>, Option<(u64, u64)>) {
        let Some(tool) = Tool::read_tool(TOOL, ABOUT_TOOL, schema) else {
            return (None, None);
        };
        let request = Request {
            system: system.to_owned(),
            messages: vec![Message::User(text.to_owned())],
            tools: &[&tool],
            tool_choice: ToolChoice::Required,
            output: Output::Text,
            reasoning: self.reasoning.clone(),
            max_output_tokens: Some(ANSWER),
            stream: true,
            usage: true,
            pass_back_reasoning: false,
            role: "learning",
        };
        let (mut answer, mut used) = (None, None);
        let mut on_event = |event| match event {
            Event::ToolCall { arguments, .. } => {
                answer.get_or_insert(arguments);
            }
            Event::Usage { input, output } => used = Some((input, output)),
            _ => {}
        };
        let done = self.model.stream(&request, &mut on_event).await;
        (answer.filter(|_| done.is_ok()), used)
    }
}

/// Ten letters and digits, as a fact's id is: eight of the read's and two for which of its facts.
fn fact_id(read: &str, n: usize) -> String {
    let read = u64::from_str_radix(read.get(..16).unwrap_or_default(), 16).unwrap_or_default();
    let digits = |mut number: u64, len: usize| {
        let mut out = String::new();
        for _ in 0..len {
            out.extend(char::from_digit((number % 36) as u32, 36));
            number /= 36;
        }
        out
    };
    digits(read, 8) + &digits(n as u64, 2)
}
