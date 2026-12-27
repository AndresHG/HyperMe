//! The agent's turns in Chat (specs/922-hyper-agent, R-18, R-21, R-22, R-25): the question kept
//! in a thread marked as the agent's before anything is read, the calendar and the mail read
//! with the user's own accounts and the to-dos from the store, and the answer kept with what it used.
//! What a request says and how it ends is `hyperme_core::agent::request`'s.

use std::sync::{Mutex, PoisonError};

use hyperme_core::agent::access;
use hyperme_core::agent::calendar::{Calendar, read_of};
use hyperme_core::agent::label::Mark;
use hyperme_core::agent::mail::{Mail, reads_of};
use hyperme_core::agent::request::{Reply, Request, work_it_out};
use hyperme_core::agent::seen::Seen;
use hyperme_core::agent::todos::{Todos, read_todos};
use hyperme_core::chat::AnswerOutcome;
use hyperme_core::config::{AgentModel, Config, Task};
use hyperme_core::cost::TokenPrices;
use hyperme_core::scheduler::Clock;
use hyperme_core::traits::{DictationId, Error, ErrorKind};
use hyperme_platform::history::with_note;
use hyperme_platform::presence::MacClock;
use hyperme_providers::llm::AnswersModel;
use tauri::AppHandle;

use crate::calendar::ForAgent;
use crate::chats::{Pending, Setup, Threads, TurnKept, earlier_or_asking, setup, thread_message};
use crate::his_words::HisWords;
use crate::runtime::{with_history, with_history_mut};

/// A follow-up in the agent's thread with the switch off, or no fit model: nothing is sent, to
/// the agent's provider or to Chat's (R-22, R-48).
pub(crate) const OFF: &str =
    "Hyper cannot go on with this chat: working things out is off, or has no model";

/// A follow-up in a thread that read an account that is not in use any more, that was signed in again
/// since, or that is not known: what it holds could go to another account (R-19).
const ANOTHER_ACCOUNT: &str = "Hyper cannot go on with this chat: an account it read is not on \
now, or was signed in again";

/// What a request runs with.
struct Ready {
    setup: Setup<AnswersModel>,
    prices: TokenPrices,
    google: ForAgent,
    /// The address of each account with mail on, by its id, where it is known.
    addresses: Vec<(String, String)>,
    /// The open to-dos.
    todos: Vec<hyperme_core::tasks::Task>,
    /// The mirrors that make a to-do of a mail.
    mail_mirrors: Vec<String>,
}

/// The chat a request is answered in, as it is stored.
struct Kept<'a> {
    app: &'a AppHandle,
    thread: i64,
}

impl access::Thread for Kept<'_> {
    fn mark(&self) -> Result<Mark, String> {
        with_history(self.app, |h| h.mark(self.thread))
    }

    fn left(&self) -> Result<access::Stored, String> {
        with_history(self.app, |h| h.stored(self.thread))
    }

    fn reserve(&self, saw: &[String], new: &[String]) -> Result<bool, String> {
        with_history_mut(self.app, |h| h.reserve_words(self.thread, saw, new))
    }

    fn read_from(&self, source: &str, from_mail: bool) -> Result<(), String> {
        with_history_mut(self.app, |h| h.read_from(self.thread, source, from_mail))
    }

    fn gave(&self, source: &str) -> Result<(), String> {
        with_history_mut(self.app, |h| h.gave(self.thread, source))
    }
}

/// The agent's model as `config` stands, or why nothing may be asked of it.
pub(crate) fn fit(config: &Config) -> Result<AgentModel, &'static str> {
    config.agent().ok_or(OFF)
}

async fn ready(app: &AppHandle) -> Result<Ready, String> {
    let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
    let agent = fit(&config)?;
    let google = crate::calendar::for_agent(app)?;
    let store = crate::tasks::task_store(app)?;
    let done = reads_of(&google.connector).and_then(|(pull, ..)| pull.done_label.clone());
    let accounts: Vec<String> = google.mail.iter().map(|a| a.id.clone()).collect();
    // Synchronous SQLite: off the async worker.
    let (todos, addresses) = tokio::task::spawn_blocking(move || {
        let address = |id: String| {
            let address = hyperme_core::mail::account_address(&*store, &id, done.as_deref())?;
            Some((id, address))
        };
        let addresses: Vec<_> = accounts.into_iter().filter_map(address).collect();
        store.open_now().map(|todos| (todos, addresses))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    let registry = crate::tasks::connector_registry(app)?;
    let pulls = registry.connectors().iter().flat_map(|c| &c.pulls);
    let mail = pulls.filter(|pull| pull.into == "mail" && pull.mirror);
    Ok(Ready {
        setup: setup(app, Task::Agent, None)?,
        prices: agent.prices,
        google,
        addresses,
        todos,
        mail_mirrors: mail.map(|pull| pull.server.clone()).collect(),
    })
}

/// [`ready`], for `thread`: refused when it holds something of an account not in use.
async fn ready_for(app: &AppHandle, thread: i64) -> Result<Ready, String> {
    let ready = ready(app).await?;
    let mark = with_history(app, |h| h.mark(thread))?;
    if mark.read_only_from(ready.google.in_use.iter().map(String::as_str)) {
        Ok(ready)
    } else {
        Err(ANOTHER_ACCOUNT.to_owned())
    }
}

/// Answers `question` with the agent, in its own `thread` or in a new one, as `chats::run_turn`
/// does for Chat: the question kept first, so whatever fails is in the thread too. Each step goes
/// to `on_text` as it starts; the answer that ends the stream takes their place. Dropped before
/// its end (Esc, another answer), it is kept as cancelled and nothing more is asked of anyone.
pub(crate) async fn answer(
    app: &AppHandle,
    thread: Option<i64>,
    except: Option<i64>,
    question: HisWords<'_>,
    from: Option<DictationId>,
    on_thread: impl FnOnce(TurnKept),
    on_text: impl FnMut(&str) + Send,
) -> Result<(i64, AnswerOutcome), String> {
    use hyperme_core::trace::{ANSWER, QUESTION};
    use tracing::Instrument;

    let is_new = thread.is_none();
    let earlier = match thread {
        Some(id) => earlier_or_asking(with_history(app, |h| h.turns(id))?, except),
        None => Vec::new(),
    };
    let (thread, turn) = Threads::ask(app, thread, question.as_str(), from)?;
    if is_new && let Err(why) = with_history_mut(app, |h| h.mark_agent(thread)) {
        let _ = app.failed(turn, "The chat could not be kept");
        return Err(why);
    }
    on_thread(TurnKept { thread, turn });
    let mut pending = Pending {
        threads: app,
        turn,
        root: None,
        settled: false,
    };
    let Ready {
        setup,
        prices,
        google,
        addresses,
        todos,
        mail_mirrors,
    } = match ready_for(app, thread).await {
        Ok(ready) => ready,
        Err(message) => {
            pending.settled = true;
            app.failed(turn, &message)?;
            let error = Error {
                kind: ErrorKind::Other,
                message,
            };
            return Ok((thread, AnswerOutcome::Failed(error)));
        }
    };
    let root = tracing::info_span!(
        QUESTION,
        turn_id = turn as u64,
        outcome = tracing::field::Empty,
        error_kind = tracing::field::Empty,
        task = setup.task.key(),
        task_provider = setup.provider.as_str(),
        task_model = hyperme_core::chat::AnswerModel::model(&setup.model),
        task_reasoning = setup.reasoning.as_deref().unwrap_or("provider default"),
    );
    pending.root = Some(root.clone());
    let span = tracing::info_span!(
        parent: &root,
        ANSWER,
        tokens_in = tracing::field::Empty,
        tokens_out = tracing::field::Empty,
    );

    let on_text = Mutex::new(on_text);
    let step = |line: &str| {
        let mut on_text = on_text.lock().unwrap_or_else(PoisonError::into_inner);
        (*on_text)(&format!("{line}\n"));
    };
    let seen = Seen::default();
    let connector = &google.connector;
    let reads = read_of(connector).zip(reads_of(connector));
    let reply = match reads.zip(read_todos()) {
        None => Reply::Failed(Error {
            kind: ErrorKind::Other,
            message: "This calendar and mail cannot be read".to_owned(),
        }),
        Some((((pull, tool), (mail_pull, ..)), todos_tool)) => {
            let now = MacClock.now();
            let rules = setup.context.rules;
            let (today, day_began_ms) = crate::tasks::today_of(&MacClock, &rules, now);
            let calendar = Calendar {
                pull,
                tool,
                accounts: google.calendar,
                now,
                today,
                zone: &MacClock,
                step: &step,
                seen: &seen,
            };
            let mail = Mail {
                pull: mail_pull,
                accounts: google.mail,
                addresses,
                now,
                zone: &MacClock,
                step: &step,
                seen: &seen,
            };
            let todos = Todos {
                tool: todos_tool,
                open: todos,
                mail: mail_mirrors,
                rules,
                today,
                day_began_ms,
                now,
                zone: &MacClock,
                step: &step,
                seen: &seen,
            };
            let request = Request {
                text: question.as_str(),
                earlier: &earlier,
                context: &setup.context,
            };
            work_it_out(
                &setup.model,
                prices,
                connector,
                (&calendar, &mail, &todos),
                &Kept { app, thread },
                &request,
            )
            .instrument(span.clone())
            .await
        }
    };
    pending.settled = true;
    match reply {
        Reply::Answered {
            text,
            note,
            used,
            tokens_in,
            tokens_out,
        } => {
            span.record("tokens_in", tokens_in);
            span.record("tokens_out", tokens_out);
            root.record("outcome", "answered");
            let model = hyperme_core::chat::AnswerModel::model(&setup.model);
            with_history_mut(app, |h| {
                h.agent_answered(turn, &text, model, &used, note.as_deref())
            })
            .or_else(|why| {
                app.failed(turn, "The answer could not be saved")?;
                Err(why)
            })?;
            let outcome = AnswerOutcome::Answered {
                text: with_note(&text, note.as_deref()),
                day_offered: false,
                day_called: false,
                tokens_in,
                tokens_out,
            };
            Ok((thread, outcome))
        }
        Reply::Failed(error) => {
            root.record("outcome", "failed");
            root.record(
                "error_kind",
                format!("{:?}", error.kind).to_lowercase().as_str(),
            );
            app.failed(turn, &thread_message(&error.message))?;
            Ok((thread, AnswerOutcome::Failed(error)))
        }
    }
}
