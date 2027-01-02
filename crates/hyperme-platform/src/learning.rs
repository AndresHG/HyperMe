//! Reads one source and keeps what it says (spec 12, `intake.md`, R-59, R-60 and R-69): whether it may
//! be read now, one request, and the same question again before anything is saved. The folder is held
//! before and after the request, never while the model answers (R-87). It knows no switch and no clock:
//! the app gives them.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use hyperme_core::commands::tools::Tool;
use hyperme_core::config::{FromQuestions, ReasoningWire};
use hyperme_core::knowledge::change::{SourceKind, Struck};
use hyperme_core::knowledge::intake::{ABOUT_TOOL, Checked, No, ROOM, Source, TOOL};
use hyperme_core::knowledge::intake::{Ask, ask, check, schema};
use hyperme_core::llm::{Event, LanguageModel, Message, Output, Request, ToolChoice};
use hyperme_core::traits::ErrorKind;
use serde_json::Value;

use crate::deleted;
use crate::intake_store::{Ended, Folder, IntakeError, IntakeStore};
use crate::knowledge_store::{Disk, KnowledgeStore, OnDisk};

/// The most an answer may have, thinking included.
const ANSWER: u32 = 16_000;

/// A request that failed is made this many times in all, and then the user sees it.
const TRIES: u32 = 3;

/// The longest a request may take, since nothing else is read meanwhile.
const LONGEST: Duration = Duration::from_secs(300);

/// The longest to wait for a connection (R-88).
const CONNECT: Duration = Duration::from_secs(10);

/// What the user allows, asked anew each time and never kept.
pub trait Allows: Sync {
    /// `None` when that kind is off or the source is excluded; else whether its facts are shown first.
    fn show_first(&self, kind: SourceKind, source: &str) -> Option<bool>;

    /// Whether the source is still there, with all these pieces.
    fn still_has(&self, kind: SourceKind, source: &str, pieces: &[&str]) -> bool;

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

/// The month's limit is less than one answer may cost, so no month has room for a read.
pub fn too_low(on: &FromQuestions) -> bool {
    on.month_usd < f64::from(ANSWER) * on.price.1 / 1e6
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
    /// Turned off, excluded or gone, before the request or while it ran: nothing is saved.
    Off,
    /// The user is busy, or there is no connection.
    Busy,
    /// The month's money is used up.
    Month,
    /// The day's reads are.
    Day,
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

/// Where learning writes, which it shares with "remember" and Undo: one of them at a time.
pub trait Place: Sync {
    type On: Disk;

    /// Runs `work` when nothing else is at the folder. It does not make the folder, nor ask whether it
    /// is there.
    fn turn<T>(
        &self,
        work: impl FnOnce(&mut IntakeStore, &mut KnowledgeStore<Self::On>) -> Result<T, IntakeError>,
    ) -> Result<T, IntakeError>;
}

/// The folder and what waits beside it, opened anew each turn.
#[derive(Debug, Clone)]
pub struct Home<'a> {
    /// Whoever writes in the folder holds it.
    pub turn: &'a Mutex<()>,
    pub folder: PathBuf,
    /// The name this Mac writes under.
    pub mac: String,
    /// The file of what waits.
    pub waiting: PathBuf,
}

impl Place for Home<'_> {
    type On = OnDisk;

    fn turn<T>(
        &self,
        work: impl FnOnce(&mut IntakeStore, &mut KnowledgeStore) -> Result<T, IntakeError>,
    ) -> Result<T, IntakeError> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let mut store = IntakeStore::open(&self.waiting)?;
        work(
            &mut store,
            &mut KnowledgeStore::new(&self.folder, &self.mac),
        )
    }
}

/// With what it reads, and where it writes.
#[derive(Debug)]
pub struct Learning<'a, M, P> {
    pub model: &'a M,
    pub reasoning: ReasoningWire,
    pub price: Price,
    pub limits: Limits,
    pub place: &'a P,
}

/// A request that may be made, with what the folder said then.
struct Ready {
    ask: Ask,
    folder: Folder,
    struck: HashSet<Struck>,
    /// The most it can cost.
    most: i64,
}

impl<M: LanguageModel + Sync, P: Place> Learning<'_, M, P> {
    /// Reads what is new in a source. `at` is now, in RFC 3339. The app runs one at a time (R-69): the
    /// folder is free while the model answers, so two would send the same.
    pub async fn read(
        &self,
        source: &Source,
        allows: &impl Allows,
        at: &str,
    ) -> Result<Outcome, IntakeError> {
        let schema = schema();
        let look = |store: &mut IntakeStore, folder: &mut KnowledgeStore<P::On>| {
            self.look(store, folder, source, allows, &schema, at)
        };
        if let Err(outcome) = self.place.turn(look)? {
            return Ok(outcome);
        }
        match tokio::time::timeout(CONNECT, self.model.warm()).await {
            Err(_) => return Ok(Outcome::Busy),
            Ok(Err(error)) => match error.kind {
                ErrorKind::Network => return Ok(Outcome::Busy),
                kind @ (ErrorKind::Auth | ErrorKind::Limited) => return Ok(Outcome::Refused(kind)),
                // A server of the user's own may not have that request.
                _ => {}
            },
            Ok(Ok(())) => {}
        }
        // All of it again, since the user may have changed anything while it connected.
        let ready = self.place.turn(|store, folder| {
            let ready = match self.look(store, folder, source, allows, &schema, at)? {
                Ok(ready) => ready,
                Err(outcome) => return Ok(Err(outcome)),
            };
            // Counted before it is sent: a stop in the middle has cost money too.
            let call = store.call(&ready.ask.read, ready.most, at)?;
            Ok(Ok((ready, call)))
        })?;
        let (ready, call) = match ready {
            Ok(ready) => ready,
            Err(outcome) => return Ok(outcome),
        };
        // Once more, since counting it may have been slow: nothing is sent after the user's no.
        if allowed(allows, &ready.ask).is_none() {
            self.place.turn(|store, _| store.settle(call, 0, 0))?;
            return Ok(Outcome::Off);
        }
        let answer = answer(
            self.model,
            self.reasoning.clone(),
            &ready.ask,
            schema.clone(),
        );
        let (answer, used) = match tokio::time::timeout(LONGEST, answer).await {
            Ok(answer) => answer,
            Err(_) => (Err(ErrorKind::Network), None),
        };
        self.place.turn(|store, folder| {
            let most = ready.most;
            let allowed = allowed(allows, &ready.ask);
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
            let settled = store.settle(call, cost, tries);
            // What the user turned off or deleted meanwhile saves nothing.
            let Some(show_first) = allowed else {
                return settled.map(|()| Outcome::Off);
            };
            let kept = keep(store, folder, ready, answer, show_first, at);
            settled.and(kept)
        })
    }

    /// Whether there is something to ask, and may be asked now. Nothing is counted.
    fn look(
        &self,
        store: &mut IntakeStore,
        folder: &mut KnowledgeStore<P::On>,
        source: &Source,
        allows: &impl Allows,
        schema: &Value,
        at: &str,
    ) -> Result<Result<Ready, Outcome>, IntakeError> {
        if allows.show_first(source.kind, &source.id).is_none() {
            return Ok(Err(Outcome::Off));
        }
        // Said before the folder is read: most sources are looked at again with nothing new in them.
        let read = store.pieces(source.kind, &source.id)?;
        if source.pieces.iter().all(|piece| read.contains(&piece.id)) {
            return Ok(Err(Outcome::Nothing(No::NothingNew)));
        }
        let waiting = waiting(store)?;
        deleted::look(folder, at)?;
        let mut struck = folder.struck()?;
        struck.extend(store.discarded()?);
        let now = Folder::read(folder)?;
        let ask = match now.with(&struck, &waiting, |base| ask(source, &read, base, ROOM)) {
            Ok(ask) => ask,
            Err(no) => return Ok(Err(Outcome::Nothing(no))),
        };
        if allowed(allows, &ask).is_none() {
            return Ok(Err(Outcome::Off));
        }
        if source.kind == SourceKind::Question && !ask.names_somebody {
            store.keep(&ask, &[], "", at)?;
            return Ok(Err(Outcome::Nothing(No::NobodyKnown)));
        }
        if store.tries(&ask.read)? >= TRIES {
            return Ok(Err(Outcome::GaveUp));
        }
        // Not sooner: when nothing is left, there is nothing to come back for.
        if allows.busy() {
            return Ok(Err(Outcome::Busy));
        }
        // No token is shorter than a byte.
        let sent = [
            &ask.system,
            &ask.text,
            TOOL,
            ABOUT_TOOL,
            &schema.to_string(),
        ];
        let bytes: usize = sent.iter().map(|text| text.len()).sum();
        let most = self.price.of(bytes as u64, ANSWER.into());
        let (spent, reads) = store.spent(at)?;
        if spent.saturating_add(most) > self.limits.month {
            return Ok(Err(Outcome::Month));
        }
        if reads >= self.limits.reads_a_day {
            return Ok(Err(Outcome::Day));
        }
        Ok(Ok(Ready {
            ask,
            folder: now,
            struck,
            most,
        }))
    }

    /// The user's yes to facts that waited, and how many are saved by it. Those of a source that is off
    /// or excluded by now go on waiting.
    pub fn accept(
        &self,
        accepted: &[(String, Checked)],
        allows: &impl Allows,
        change: &str,
        at: &str,
    ) -> Result<usize, IntakeError> {
        let allowed = |(_, fact): &&(String, Checked)| {
            allows.show_first(fact.from.kind, &fact.from.id).is_some()
        };
        let accepted: Vec<_> = accepted.iter().filter(allowed).cloned().collect();
        self.place.turn(|store, folder| {
            store.accept(&accepted, change)?;
            store.finish(folder, at)
        })
    }
}

/// `None` when it may not be read, or its source has no longer what is sent; else whether its facts are
/// shown first.
fn allowed(allows: &impl Allows, ask: &Ask) -> Option<bool> {
    let (kind, source) = (ask.kind(), ask.source_id());
    let there = allows.still_has(kind, source, &ask.pieces());
    allows.show_first(kind, source).filter(|_| there)
}

/// Keeps a paid answer, checked against the folder as it is now.
fn keep<D: Disk>(
    store: &mut IntakeStore,
    folder: &mut KnowledgeStore<D>,
    ready: Ready,
    answer: Result<Option<Value>, ErrorKind>,
    show_first: bool,
    at: &str,
) -> Result<Outcome, IntakeError> {
    let ask = ready.ask;
    let answer = match answer {
        Ok(answer) => answer,
        Err(kind @ (ErrorKind::Auth | ErrorKind::Limited)) => return Ok(Outcome::Refused(kind)),
        Err(ErrorKind::CutOff) => {
            store.ended_badly(&ask, Ended::CutOff, at)?;
            return Ok(Outcome::CutOff);
        }
        Err(_) => None,
    };
    // Or as it was before, when it cannot be read any more.
    let waiting = waiting(store)?;
    // A line deleted while the model answered. What this cannot do, `finish` says below.
    let _ = deleted::look(folder, at);
    let mut struck = folder.struck().unwrap_or(ready.struck);
    struck.extend(store.discarded()?);
    let now = Folder::read(folder).unwrap_or(ready.folder);
    let checked = answer.and_then(|answer| {
        now.with(&struck, &waiting, |base| {
            check(&ask, &answer, base, show_first).ok()
        })
    });
    let Some((good, _)) = checked else {
        store.ended_badly(&ask, Ended::Failed, at)?;
        return Ok(Outcome::Failed);
    };
    let facts: Vec<_> = good
        .into_iter()
        .enumerate()
        .map(|(n, fact)| (fact_id(&ask.read, n), fact))
        .collect();
    store.keep(&ask, &facts, &format!("read-{}", ask.read), at)?;
    store.finish(folder, at)?;
    let mine = |(id, _): &&(String, Checked)| facts.iter().any(|(fact, _)| fact == id);
    let waiting = store.waiting()?.iter().filter(mine).count();
    Ok(Outcome::Read {
        saved: facts.len() - waiting,
        waiting,
        more: ask.rest > 0,
    })
}

fn waiting(store: &IntakeStore) -> Result<Vec<Checked>, IntakeError> {
    let all = store.waiting()?;
    Ok(all.into_iter().map(|(_, fact)| fact).collect())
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
        Event::Usage { input, output, .. } if input > 0 => used = Some((input, output)),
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
