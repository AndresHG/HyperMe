//! Reads one source and keeps what it says (spec 12, `intake.md`, R-59, R-60 and R-69): whether it may
//! be read now, one request, and the same question again before anything is saved. It knows no kind of
//! source, no switch and no clock: the app gives them.

use std::time::Duration;

use hyperme_core::commands::tools::Tool;
use hyperme_core::config::ReasoningWire;
use hyperme_core::knowledge::change::SourceKind;
use hyperme_core::knowledge::intake::{ABOUT_TOOL, Checked, No, ROOM, Source, TOOL};
use hyperme_core::knowledge::intake::{Ask, ask, check, schema};
use hyperme_core::llm::{Event, LanguageModel, Message, Output, Request, ToolChoice};
use hyperme_core::traits::ErrorKind;
use serde_json::Value;

use crate::intake_store::{Ended, Folder, IntakeError, IntakeStore};
use crate::knowledge_store::{Disk, KnowledgeStore};

/// The most an answer may have, thinking included.
const ANSWER: u32 = 16_000;

/// A request that failed is made this many times in all, and then the user sees it.
const TRIES: u32 = 3;

/// The longest a request may take, since nothing else can be saved meanwhile.
const LONGEST: Duration = Duration::from_secs(300);

/// What the user allows, asked anew each time and never kept.
pub trait Allows: Sync {
    /// `None` when that kind is off or the source is excluded; else whether its facts are shown first.
    fn show_first(&self, kind: SourceKind, source: &str) -> Option<bool>;

    /// The user dictates, a command runs, the power is low, or there is no connection.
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
    /// The provider refused the key, or its limit is reached: nothing was read or paid.
    Refused(ErrorKind),
    /// Its answer was longer than it may be; it is not tried again.
    CutOff,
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
        // No token is shorter than a byte.
        let sent = [
            &asked.system,
            &asked.text,
            TOOL,
            ABOUT_TOOL,
            &schema.to_string(),
        ];
        let bytes: usize = sent.iter().map(|text| text.len()).sum();
        let most = self.price.of(bytes as u64, ANSWER.into());
        let (spent, reads) = self.store.spent(at)?;
        if spent + most > self.limits.month || reads >= self.limits.reads_a_day {
            return Ok(Outcome::Limit);
        }
        // Counted before it is sent: a stop in the middle has cost money too.
        let call = self.store.call(&asked.read, most, at)?;
        let answer = answer(self.model, self.reasoning.clone(), &asked, schema);
        let (answer, used) = match tokio::time::timeout(LONGEST, answer).await {
            Ok(answer) => answer,
            Err(_) => (Err(ErrorKind::Network), None),
        };
        let allowed = allowed();
        let (cost, tries) = match &answer {
            // Nothing was read, so nothing is paid.
            Err(ErrorKind::Auth | ErrorKind::Limited) => (0, 0),
            // It would be cut off again.
            Err(ErrorKind::CutOff) => (most, TRIES),
            // What was dropped because the user said so may be read when they turn it on again.
            _ => (most, u32::from(allowed.is_some())),
        };
        let cost = used.map_or(cost, |(input, output)| self.price.of(input, output));
        // Looked at after the answer is kept: it is paid for.
        let settled = self.store.settle(call, cost, tries);

        // What the user turned off meanwhile saves nothing.
        let Some(show_first) = allowed else {
            return settled.map(|()| Outcome::Off);
        };
        let answer = match answer {
            Ok(answer) => answer,
            Err(kind @ (ErrorKind::Auth | ErrorKind::Limited)) => {
                return settled.map(|()| Outcome::Refused(kind));
            }
            Err(ErrorKind::CutOff) => {
                self.store.ended_badly(&asked, Ended::CutOff, at)?;
                return settled.map(|()| Outcome::CutOff);
            }
            Err(_) => None,
        };
        // As the folder is now, or as it was before when it cannot be read any more.
        let waiting = self.waiting()?;
        let struck = self.folder.struck().unwrap_or(struck);
        let now = Folder::read(self.folder).unwrap_or(now);
        let checked = answer.and_then(|answer| {
            now.with(&struck, &waiting, |base| {
                check(&asked, &answer, base, show_first).ok()
            })
        });
        let Some((good, _)) = checked else {
            self.store.ended_badly(&asked, Ended::Failed, at)?;
            return settled.map(|()| Outcome::Failed);
        };
        let facts: Vec<_> = good
            .into_iter()
            .enumerate()
            .map(|(n, fact)| (fact_id(&asked.read, n), fact))
            .collect();
        self.store
            .keep(&asked, &facts, &format!("read-{}", asked.read), at)?;
        settled?;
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
}

/// The arguments of the model's call, `None` when it made none, and the tokens it took.
async fn answer(
    model: &impl LanguageModel,
    reasoning: ReasoningWire,
    asked: &Ask,
    schema: Value,
) -> (Result<Option<Value>, ErrorKind>, Option<(u64, u64)>) {
    let Some(tool) = Tool::read_tool(TOOL, ABOUT_TOOL, schema) else {
        return (Ok(None), None);
    };
    let request = Request {
        system: asked.system.clone(),
        messages: vec![Message::User(asked.text.clone())],
        tools: &[&tool],
        tool_choice: ToolChoice::Required,
        output: Output::Text,
        reasoning,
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
        // Without its counts, a provider's words on what was used say nothing.
        Event::Usage { input, output } if input > 0 => used = Some((input, output)),
        _ => {}
    };
    let done = model.stream(&request, &mut on_event).await;
    (done.map(|()| answer).map_err(|error| error.kind), used)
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
