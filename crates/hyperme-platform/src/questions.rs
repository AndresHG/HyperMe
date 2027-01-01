//! What the user asks in Chat, as something to learn from (spec 12, `intake.md`, R-82 to R-90): which
//! questions, when, and what becomes of those whose chat is gone. How one is read is [`Learning`]'s; the
//! app gives the switch, the chats, the model and the clock.

use std::collections::HashSet;
use std::time::Duration;

use hyperme_core::config::FromQuestions;
use hyperme_core::knowledge::change::SourceKind;
use hyperme_core::knowledge::fact::fingerprint;
use hyperme_core::knowledge::intake::{No, Piece, Source};
use hyperme_core::llm::LanguageModel;
use hyperme_core::schedule::Zone;
use hyperme_core::traits::Error;
use time::format_description::well_known::Rfc3339;
use time::{PrimitiveDateTime, UtcDateTime};
use tokio::sync::Notify;

use crate::history::{SqliteHistory, Thread, ThreadId, TurnState};
use crate::learning::{Allows, Home, Learning, Limits, Outcome, Place, Price};

/// How long a chat is quiet before it is read, and how long until what could not be read is tried again.
pub const QUIET: Duration = Duration::from_secs(600);

/// Older chats are not looked at, in milliseconds.
const OLDEST: i64 = 30 * 24 * 60 * 60 * 1000;

/// A longer question is likely to hold somebody else's words.
const LONGEST: usize = 500;

/// What the app gives.
pub trait App: Zone + Sync {
    type Model: LanguageModel + Sync;

    /// The switch and all it needs, as the settings are now.
    fn on(&self) -> Option<FromQuestions>;
    fn model(&self, on: &FromQuestions) -> Option<Self::Model>;
    /// `None` when the folder was never made: then nobody is known.
    fn home(&self) -> Option<Home<'_>>;
    fn history<T>(
        &self,
        read: impl FnOnce(&SqliteHistory) -> Result<T, Error>,
    ) -> Result<T, String>;
    /// The user dictates, a command runs, or the power is low.
    fn busy(&self) -> bool;
    fn now(&self) -> UtcDateTime;
    /// How the last read ended, for the settings to say why it stopped (R-117).
    fn ended(&self, _: Outcome) {}
    /// Shorter in a test of the running app only.
    fn quiet(&self) -> Duration {
        QUIET
    }
}

/// Looks after the start and after each answer, for as long as the app runs. The only one that reads, so
/// that no chat is sent twice (R-69).
pub async fn run(app: &impl App, answered: &Notify) {
    let mut next = Some(app.quiet());
    loop {
        match next {
            Some(wait) => {
                let _ = tokio::time::timeout(wait, answered.notified()).await;
            }
            None => answered.notified().await,
        }
        // Without the error, which may name a file of the user's.
        next = look(app).await.unwrap_or_else(|_| {
            tracing::warn!("learning from questions stopped: a file could not be read or written");
            None
        });
    }
}

/// When a chat is looked at next, from how its read ended (R-85).
enum Next {
    /// There is more of it.
    Now,
    Later,
    Done,
    /// Nor any other chat, until then.
    Stop(Option<Duration>),
}

fn next(outcome: Outcome, quiet: Duration) -> Next {
    match outcome {
        Outcome::Read { more: true, .. } | Outcome::Nothing(No::NobodyKnown) => Next::Now,
        // Off, or the question deleted meanwhile: the chat may have others.
        Outcome::Failed | Outcome::Off => Next::Later,
        Outcome::Busy => Next::Stop(Some(quiet)),
        Outcome::Month | Outcome::Day | Outcome::Refused(_) => Next::Stop(None),
        Outcome::Nothing(_) | Outcome::CutOff | Outcome::GaveUp | Outcome::Read { .. } => {
            Next::Done
        }
    }
}

/// Reads what is new in the chats that are quiet, and says when to look again, if there is a reason to.
pub async fn look(app: &impl App) -> Result<Option<Duration>, String> {
    drop_gone(app)?;
    let Some(mut on) = app.on() else {
        return Ok(None);
    };
    let Some(home) = app.home() else {
        return Ok(None);
    };
    let now = millis(app.now());
    let threads = app.history(|history| history.threads(None, usize::MAX))?;
    let (mut again, mut quiet) = (None, Vec::new());
    for thread in threads {
        if thread.updated_ms < now - OLDEST {
            continue;
        }
        let since = u64::try_from(now - thread.updated_ms).unwrap_or(0);
        let left = app.quiet().saturating_sub(Duration::from_millis(since));
        if left.is_zero() {
            quiet.push(thread.id);
        } else {
            again = sooner(again, Some(left));
        }
    }
    // What a stop left to save.
    home.turn(|store, folder| store.finish(folder, &rfc3339(app)))
        .map_err(|error| error.to_string())?;
    let Some(mut model) = app.model(&on) else {
        return Ok(None);
    };
    for thread in quiet.into_iter().rev() {
        while let Some(source) = source(app, thread)? {
            // The user may have changed them during the read before.
            match app.on() {
                Some(now) if now == on => {}
                Some(now) => {
                    let Some(other) = app.model(&now) else {
                        return Ok(None);
                    };
                    (on, model) = (now, other);
                }
                None => return Ok(None),
            }
            let asked = Asked { app, on: &on };
            let learning = learning(&on, &model, &home);
            let outcome = learning.read(&source, &asked, &rfc3339(app)).await;
            let outcome = outcome.map_err(|error| error.to_string())?;
            tracing::debug!("a chat was looked at: {outcome:?}");
            app.ended(outcome);
            match next(outcome, app.quiet()) {
                Next::Now => {}
                Next::Later => {
                    again = sooner(again, Some(app.quiet()));
                    break;
                }
                Next::Done => break,
                Next::Stop(until) => return Ok(sooner(again, until)),
            }
        }
    }
    Ok(again)
}

fn learning<'a, M, P>(on: &FromQuestions, model: &'a M, place: &'a P) -> Learning<'a, M, P> {
    #[expect(clippy::cast_possible_truncation, reason = "a sum of money")]
    let month = (on.month_usd * 1e6) as i64;
    Learning {
        model,
        reasoning: on.reasoning.clone(),
        price: Price {
            input: on.price.0,
            output: on.price.1,
        },
        limits: Limits {
            month,
            reads_a_day: on.reads_a_day,
        },
        place,
    }
}

/// Takes away what waits from chats that are gone or no longer kept, whether the switch is on or not
/// (R-90). The app also calls it when the user deletes one.
pub fn drop_gone(app: &impl App) -> Result<(), String> {
    let Some(home) = app.home().filter(|home| home.waiting.exists()) else {
        return Ok(());
    };
    home.turn(|store, _| {
        // Asked in the turn, so that a chat begun meanwhile is not taken for one that is gone.
        match chats(app) {
            Ok(kept) => store.drop_gone(SourceKind::Question, |id| kept.contains(id)),
            Err(_) => {
                tracing::warn!("the chats could not be read");
                Ok(())
            }
        }
    })
    .map_err(|error| error.to_string())
}

/// The chats that are there and kept, as sources.
pub(crate) fn chats(app: &impl App) -> Result<HashSet<String>, String> {
    app.history(|history| {
        let threads = history.threads(None, usize::MAX)?;
        let kept = threads.iter().filter(|thread| may_read(history, thread));
        Ok(kept.map(source_id).collect())
    })
}

/// The number of a source's chat.
pub(crate) fn chat_of(source: &str) -> Option<ThreadId> {
    source.split('-').next()?.parse().ok()
}

/// What the user allows of their questions. Each fact is shown first, whatever else is set (R-89).
struct Asked<'a, A> {
    app: &'a A,
    /// What the read began with.
    on: &'a FromQuestions,
}

impl<A: App> Allows for Asked<'_, A> {
    fn show_first(&self, kind: SourceKind, _: &str) -> Option<bool> {
        (kind == SourceKind::Question && self.app.on().is_some()).then_some(true)
    }

    fn still_has(&self, _: SourceKind, id: &str, pieces: &[&str]) -> bool {
        let now = chat_of(id).and_then(|thread| source(self.app, thread).ok().flatten());
        now.is_some_and(|now| {
            now.id == id
                && pieces
                    .iter()
                    .all(|sent| now.pieces.iter().any(|piece| piece.id == *sent))
        })
    }

    /// Also when the user has just named another provider or another limit: this read would still go to
    /// the one before.
    fn busy(&self) -> bool {
        self.app.busy() || self.app.on().as_ref() != Some(self.on)
    }
}

/// Mail stays out, and so does what the user does not keep. The agent's chats too: they may hold mail
/// and calendar, and what they may teach is not decided (spec 922, R-50).
fn may_read(history: &SqliteHistory, thread: &Thread) -> bool {
    history.keeps_chats() && !thread.mail && !thread.agent
}

/// A deleted chat's number is given to another, so it is not enough.
fn source_id(thread: &Thread) -> String {
    format!("{}-{}", thread.id, thread.started_ms)
}

/// The questions of a chat that may be read (R-84), `None` when there is none. No answer is among them.
fn source(app: &impl App, thread: i64) -> Result<Option<Source>, String> {
    let Some(on) = app.on() else {
        return Ok(None);
    };
    let found = app.history(|history| {
        let thread = history.thread(thread)?;
        let thread = thread.filter(|t| may_read(history, t) && t.started_ms > on.since_ms);
        thread
            .map(|thread| Ok((source_id(&thread), history.turns(thread.id)?)))
            .transpose()
    })?;
    let Some((id, turns)) = found else {
        return Ok(None);
    };
    let mut pieces: Vec<Piece> = Vec::new();
    for turn in turns {
        let text = turn.question.trim();
        // The same words asked again, or answered again, are the same piece.
        let id = fingerprint(text);
        if turn.state != TurnState::Answered
            || text.contains(['\n', '\r'])
            || text.chars().count() > LONGEST
            || pieces.iter().any(|piece| piece.id == id)
        {
            continue;
        }
        let at = UtcDateTime::from_unix_timestamp_nanos(i128::from(turn.asked_ms) * 1_000_000)
            .map_err(|error| error.to_string())?;
        let at = at.to_offset(app.offset_at(at));
        pieces.push(Piece {
            id,
            at: PrimitiveDateTime::new(at.date(), at.time()),
            who: None,
            mine: true,
            text: text.to_owned(),
        });
    }
    Ok((!pieces.is_empty()).then(|| Source {
        kind: SourceKind::Question,
        id,
        // No word of it: the log keeps the title.
        title: "Chat".to_owned(),
        people: Vec::new(),
        stays: false,
        pieces,
    }))
}

fn sooner(a: Option<Duration>, b: Option<Duration>) -> Option<Duration> {
    a.into_iter().chain(b).min()
}

fn millis(at: UtcDateTime) -> i64 {
    i64::try_from(at.unix_timestamp_nanos() / 1_000_000).unwrap_or(i64::MAX)
}

pub fn rfc3339(app: &impl App) -> String {
    app.now().format(&Rfc3339).unwrap_or_default()
}
