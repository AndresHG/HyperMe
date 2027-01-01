//! Chat's threads for the pages (spec 271, R-8, R-12, R-13, R-19a, R-21, R-22): read and
//! written only through these commands, never kept in the web view's storage.

use hyperme_core::agent::label::Used;
use hyperme_core::agent::todos::TODOS;
use hyperme_platform::history::{Thread, Turn, TurnState};
use serde::Serialize;
use tauri::AppHandle;

use crate::his_words::HisWords;

/// The most threads one call returns.
const MAX_LIMIT: usize = 200;

/// One row of Chat's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "ChatThread")]
pub struct ThreadView {
    pub id: i64,
    pub started_ms: i64,
    pub updated_ms: i64,
    /// The thread's first question.
    pub question: String,
    pub turns: u32,
    /// A mail thread's sender and subject (spec 381 R-22): the list shows it for the question.
    pub title: Option<String>,
    /// Tied to a mail thread, or the agent's: its turns show as plain text, links not live (spec
    /// 381 R-27; spec 922, R-30).
    pub mail: bool,
}

impl From<Thread> for ThreadView {
    fn from(t: Thread) -> Self {
        ThreadView {
            id: t.id,
            started_ms: t.started_ms,
            updated_ms: t.updated_ms,
            question: t.question,
            turns: u32::try_from(t.turns).unwrap_or(u32::MAX),
            title: t.title,
            mail: t.mail || t.agent,
        }
    }
}

/// One question and its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "ChatTurn")]
pub struct TurnView {
    pub id: i64,
    pub asked_ms: i64,
    pub question: String,
    /// The answer alone, as Copy takes it.
    pub answer: Option<String>,
    /// What HyperMe itself says under the agent's answer, shown with it (spec 922, R-14).
    pub note: Option<String>,
    /// `asking`, `answered` or `failed`.
    pub state: String,
    /// Why the answer failed (R-24).
    pub message: Option<String>,
    pub model: Option<String>,
    /// The spoken question's audio is still kept (R-20).
    pub has_audio: bool,
    /// Its thread is tied to a mail thread (spec 381 R-27): plain text, no live link, no
    /// Regenerate on a draft's line. Taken from the thread, not the page's list.
    pub mail: bool,
    /// Its thread is the agent's (spec 922, R-22, R-30): plain text too, and no Switch model.
    pub agent: bool,
    /// What the agent's answer used, in its order (spec 922, R-21).
    pub used: Vec<crate::pill::UsedView>,
}

impl From<Turn> for TurnView {
    fn from(t: Turn) -> Self {
        TurnView {
            id: t.id,
            asked_ms: t.asked_ms,
            answer: t.answer,
            note: t.note,
            used: t.used.iter().map(Into::into).collect(),
            question: t.question,
            state: match t.state {
                TurnState::Asking => "asking",
                TurnState::Answered => "answered",
                TurnState::Failed => "failed",
            }
            .to_owned(),
            message: t.message,
            model: t.model,
            has_audio: t.has_audio,
            mail: false,
            agent: false,
        }
    }
}

/// Answers a day question on the Mac (R-6): the morning card's content now, shown as the day
/// card and kept as a thread with no model call. `from` is the dictation it was spoken in.
/// The router hands day questions here once questions reach Chat (spec 27 slice 8, Chat
/// slice 4), so nothing calls it yet.
pub async fn answer_day(
    app: &AppHandle,
    question: &str,
    from: Option<hyperme_core::traits::DictationId>,
) -> Result<i64, String> {
    let card = crate::tasks::day_card(app).await?;
    // Spec 381 R-31a: the thread keeps the mail part as its count only (`text`), and the card
    // shows the rows that fit the screen (R-7).
    let text = crate::pill::day_view(&card).text();
    let view = crate::pill::day_view_in(&card, crate::runtime::card_room(app));
    let thread = crate::runtime::with_history_mut(app, |h| {
        let (thread, _) = h.ask_answered(None, question, from, &text)?;
        // The day card shows its own content and takes no follow-up yet, so its thread needs
        // no open card: with Keep chats off it goes now (R-20).
        h.card_closed(thread)?;
        Ok(thread)
    })?;
    crate::runtime::show_question_card(app, crate::pill::Card::Morning(view), false);
    Ok(thread)
}

/// Runs Chat's read tools for the answers model: `day_context` from the task store and the
/// calendar cache. Search connectors join when the app can call a connector's tool (spec 27
/// slice 7); until then none is offered, so none is asked for.
struct AppTools(AppHandle);

impl hyperme_core::chat::ToolRunner for AppTools {
    async fn run(&self, tool: &str, arguments: &serde_json::Value) -> Result<String, String> {
        if tool != hyperme_core::chat::DAY_CONTEXT {
            return Err(format!("{tool} is not available"));
        }
        let range = arguments["range"].as_str().unwrap_or("today");
        crate::tasks::day_context(&self.0, range).await
    }
}

/// Where a question's turn is kept: the history store, or a test's own.
pub(crate) trait Threads {
    fn ask(
        &self,
        thread: Option<i64>,
        question: &str,
        from: Option<hyperme_core::traits::DictationId>,
    ) -> Result<(i64, i64), String>;
    /// The thread's answered turns, oldest first, leaving out `except` (a turn being
    /// regenerated), and at most the last `MAX_TURNS - 1` (R-11, R-14).
    fn earlier(
        &self,
        thread: i64,
        except: Option<i64>,
    ) -> Result<Vec<hyperme_core::chat::Earlier>, String>;
    fn answered(&self, turn: i64, text: &str, model: &str) -> Result<(), String>;
    /// `turn` as it is kept, if it still is.
    fn kept(&self, thread: i64, turn: i64) -> Option<Turn>;
    fn failed(&self, turn: i64, message: &str) -> Result<(), String>;
    /// Takes a turn back (an answer regenerated).
    fn take_back(&self, turn: i64) -> Result<(), String>;
    /// Ties a new thread to the mail thread it summarises (spec 381, R-22).
    fn tie_mail(
        &self,
        thread: i64,
        mail: &hyperme_platform::history::MailRef,
        title: &str,
    ) -> Result<(), String>;
}

/// What a new thread is, when it is not a plain question's.
pub(crate) enum About {
    /// A mail thread's summary (spec 381, R-22).
    Mail(crate::mail_summary::Asked),
    /// A request the router gave to the agent (spec 922, R-2).
    Agent,
}

/// A turn about mail (spec 381, R-22, R-23): the thread read once the turn is kept, then the
/// answers model with that read, wrapped, and no tools. The read lives only in this turn (R-14).
pub(crate) struct MailTurn<'a> {
    pub kind: hyperme_core::mail::summary::Kind,
    /// A new summary's thread: tied to its mail thread, with its title, once it exists.
    pub tie: Option<(hyperme_platform::history::MailRef, String)>,
    /// Reads the mail thread; its error holds no mail text (R-30).
    pub read: std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<Vec<hyperme_core::sync::ThreadMessage>, String>>
                + Send
                + 'a,
        >,
    >,
    pub today: time::Date,
}

/// Regenerate on the page and ⌘R on the card (review of PR 348): the old turn, which the model
/// did not see, goes only once the new answer has come; a failed or stopped one leaves it.
fn regenerated<T: Threads>(threads: &T, old: i64, answered: bool) -> Result<(), String> {
    if answered {
        threads.take_back(old)?;
    }
    Ok(())
}

pub(crate) fn earlier_of(
    turns: Vec<Turn>,
    except: Option<i64>,
) -> Vec<hyperme_core::chat::Earlier> {
    let earlier: Vec<hyperme_core::chat::Earlier> = turns
        .into_iter()
        .filter(|t| Some(t.id) != except)
        .filter_map(|t| {
            t.answer.map(|answer| hyperme_core::chat::Earlier {
                question: t.question,
                answer,
            })
        })
        .collect();
    // Bounded like the thread itself (R-11), so a request never carries more (R-14).
    let skip = earlier.len().saturating_sub(MAX_TURNS - 1);
    earlier.into_iter().skip(skip).collect()
}

/// [`earlier_of`] for the agent, whose answer goes on while the next question is said: one not
/// answered yet goes too, so "and before that?" has what it refers to (spec 922, R-2).
pub(crate) fn earlier_or_asking(
    turns: Vec<Turn>,
    except: Option<i64>,
) -> Vec<hyperme_core::chat::Earlier> {
    let turns = turns.into_iter().map(|mut t| {
        if t.state == TurnState::Asking {
            t.answer = Some(hyperme_core::agent::request::UNANSWERED.to_owned());
        }
        t
    });
    earlier_of(turns.collect(), except)
}

impl Threads for AppHandle {
    fn ask(
        &self,
        thread: Option<i64>,
        question: &str,
        from: Option<hyperme_core::traits::DictationId>,
    ) -> Result<(i64, i64), String> {
        crate::runtime::with_history_mut(self, |h| h.ask(thread, question, from))
    }
    fn earlier(
        &self,
        thread: i64,
        except: Option<i64>,
    ) -> Result<Vec<hyperme_core::chat::Earlier>, String> {
        crate::runtime::with_history(self, |h| h.turns(thread)).map(|t| earlier_of(t, except))
    }
    fn answered(&self, turn: i64, text: &str, model: &str) -> Result<(), String> {
        crate::runtime::with_history_mut(self, |h| h.answered(turn, text, Some(model)))?;
        crate::learn_questions::answered();
        Ok(())
    }
    fn kept(&self, thread: i64, turn: i64) -> Option<Turn> {
        match crate::numbered::number() {
            21 => None,
            22 => {
                let turns = crate::runtime::with_history(self, |h| h.turns(thread)).ok()?;
                turns.into_iter().find(|t| t.id != turn)
            }
            _ => {
                let turns = crate::runtime::with_history(self, |h| h.turns(thread)).ok()?;
                turns.into_iter().find(|t| t.id == turn)
            }
        }
    }
    fn failed(&self, turn: i64, message: &str) -> Result<(), String> {
        crate::runtime::with_history_mut(self, |h| h.turn_failed(turn, message))
    }
    fn take_back(&self, turn: i64) -> Result<(), String> {
        crate::runtime::with_history_mut(self, |h| h.delete_turn(turn))
    }
    fn tie_mail(
        &self,
        thread: i64,
        mail: &hyperme_platform::history::MailRef,
        title: &str,
    ) -> Result<(), String> {
        crate::runtime::with_history_mut(self, |h| h.tie_mail(thread, mail, title))?;
        // Anything kept under a reused id belonged to another thread (review of PR 521).
        crate::mail_summary::clear(thread);
        Ok(())
    }
}

/// What a question needs once it is kept: the model and the rest of R-14.
pub(crate) struct Setup<M> {
    pub model: M,
    /// The task, its provider and its reasoning level, for the trace (spec 560, R-62).
    pub task: hyperme_core::config::Task,
    pub provider: String,
    pub reasoning: Option<String>,
    pub rows: hyperme_core::commands::day::DayRows,
    pub context: hyperme_core::commands::stages::Context,
    pub deadline: std::time::Duration,
    pub idle: std::time::Duration,
}

/// The app's setup: the config, `task`'s model (chat, or email for a mail summary: spec 560,
/// R-23, Q-4) on the warm cleanup host when they share a provider, the dictionary line and the
/// Mac's date and time zone.
pub(crate) fn setup(
    app: &AppHandle,
    task: hyperme_core::config::Task,
    model: Option<&str>,
) -> Result<Setup<hyperme_providers::llm::AnswersModel>, String> {
    use hyperme_core::schedule::Zone;
    use hyperme_core::scheduler::Clock;
    use hyperme_platform::presence::MacClock;

    let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
    // Switch model (R-12; spec 560, R-26): the same provider with another of its models, for
    // this answer only, at the current level if it takes it, else its first.
    let resolved = match model {
        Some(model) => config.task_with_model(task, model),
        None => config.task(task),
    };
    let live = crate::runtime::live_providers(app)
        .ok_or("Questions need the speech and cleanup keys; add them in Settings")?;
    let model = hyperme_providers::any::task_model(
        &config,
        &resolved,
        &crate::settings::provider_keychain(),
        &live.cleanup,
    )
    .map_err(|e| e.message)?;
    let now = MacClock.now();
    let local = now.to_offset(MacClock.offset_at(now));
    let deadline = std::time::Duration::from_millis(config.answers.deadline_ms);
    Ok(Setup {
        model,
        task,
        provider: resolved.provider,
        reasoning: resolved.reasoning,
        rows: hyperme_core::commands::day::DayRows::new(&config.commands.day),
        context: hyperme_core::commands::stages::Context {
            now: time::PrimitiveDateTime::new(local.date(), local.time()),
            rules: crate::tasks::command_rules(app, &config),
            time_zone: hyperme_platform::presence::zone_name(),
            app: None,
            dictionary: crate::dictionary::current(app)
                .prompt_line(config.dictation.dictionary_prompt_cap as usize),
            selection: None,
        },
        deadline,
        idle: deadline,
    })
}

/// Answers `question` in `thread`, or in a new thread (R-14 to R-17, R-23, R-24): keeps the
/// question (moving the audio of `from`, the dictation it was spoken in), streams the answer to
/// `on_text`, and keeps the answer or the failure in the thread. `except` is a turn the model
/// does not see (Regenerate); `model` another model of the answers provider (Switch model,
/// R-12). With `about`, the first turn of a thread of its own kind. Returns the thread and
/// the outcome for the card, and the change the agent prepared.
#[allow(clippy::too_many_arguments)]
async fn answer_any(
    app: &AppHandle,
    thread: Option<i64>,
    except: Option<i64>,
    question: HisWords<'_>,
    from: Option<hyperme_core::traits::DictationId>,
    model: Option<&str>,
    about: Option<About>,
    on_thread: impl FnOnce(TurnKept),
    on_text: impl FnMut(&str) + Send,
) -> Result<
    (
        i64,
        hyperme_core::chat::AnswerOutcome,
        Option<crate::agent::Change>,
    ),
    String,
> {
    let kind = |id| crate::runtime::with_history(app, |h| kind_of(h, id));
    match about_of(about, thread, model, kind)? {
        Some(About::Agent) => {
            return crate::agent::answer(app, thread, except, question, from, on_thread, on_text)
                .await;
        }
        Some(About::Mail(asked)) => {
            return crate::mail_summary::answer(
                app,
                thread,
                except,
                question.as_str(),
                from,
                model,
                asked,
                on_thread,
                on_text,
            )
            .await
            .map(|(thread, outcome)| (thread, outcome, None));
        }
        None => {}
    }
    let tools = AppTools(app.clone());
    run_question(
        app,
        || setup(app, hyperme_core::config::Task::Chat, model),
        thread,
        except,
        question.as_str(),
        from,
        &tools,
        on_thread,
        on_text,
    )
    .await
    .map(|(thread, outcome)| (thread, outcome, None))
}

/// What `thread` is about, as it is kept: the agent's, a mail thread's, or Chat's own (`None`).
fn kind_of(
    history: &hyperme_platform::history::SqliteHistory,
    thread: i64,
) -> Result<Option<About>, hyperme_core::traits::Error> {
    if history.mark(thread)?.agent {
        return Ok(Some(About::Agent));
    }
    let mail = history.mail_ref(thread)?;
    Ok(mail.map(|mail| About::Mail(crate::mail_summary::Asked::FollowUp(mail))))
}

/// Who answers a question: a new thread's `about`, or what its `thread` is about (`kind`),
/// whatever way it is asked (typed, spoken, Regenerate, Switch model, Retry). A mail thread
/// re-reads the mail and offers no tools (spec 381 R-23a). The agent's thread goes to its model
/// and no other (spec 922 R-22), so Switch model is refused there. `None`: Chat.
fn about_of(
    about: Option<About>,
    thread: Option<i64>,
    model: Option<&str>,
    kind: impl FnOnce(i64) -> Result<Option<About>, String>,
) -> Result<Option<About>, String> {
    let about = match (about, thread) {
        (None, Some(id)) => kind(id)?,
        (about, _) => about,
    };
    if matches!(about, Some(About::Agent)) && model.is_some() {
        return Err("This chat stays on the model set for Hyper".to_owned());
    }
    Ok(about)
}

/// The thread's line for a failure: what failed and who, never the provider's error body,
/// which stays in the warnings file (review of PR 328).
pub(crate) fn thread_message(message: &str) -> String {
    match message.find("HTTP ") {
        Some(at) => match message[at..].find(':') {
            Some(colon) => message[..at + colon].to_owned(),
            None => message.to_owned(),
        },
        None => message.to_owned(),
    }
}

/// A question's turn once it is kept: its thread and the turn itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TurnKept {
    pub thread: i64,
    pub turn: i64,
}

/// A turn being answered. Dropped before it is settled, as when the card is closed while the
/// answer streams, it is kept as cancelled (R-23), never left waiting.
pub(crate) struct Pending<'a, T: Threads> {
    pub threads: &'a T,
    pub turn: i64,
    pub root: Option<tracing::Span>,
    pub settled: bool,
}

impl<T: Threads> Drop for Pending<'_, T> {
    fn drop(&mut self) {
        if self.settled {
            return;
        }
        if let Some(root) = &self.root {
            root.record("outcome", "cancelled");
        }
        let _ = self.threads.failed(self.turn, "Cancelled");
    }
}

/// The question's turn from start to end: kept first, so a setup failure (no key, no config)
/// still leaves the question and the failure in the thread (R-24).
#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_question<T, M, R>(
    threads: &T,
    setup: impl FnOnce() -> Result<Setup<M>, String>,
    thread: Option<i64>,
    except: Option<i64>,
    question: &str,
    from: Option<hyperme_core::traits::DictationId>,
    runner: &R,
    on_thread: impl FnOnce(TurnKept),
    on_text: impl FnMut(&str),
) -> Result<(i64, hyperme_core::chat::AnswerOutcome), String>
where
    T: Threads,
    M: hyperme_core::chat::AnswerModel + Sync,
    R: hyperme_core::chat::ToolRunner,
{
    run_turn(
        threads, setup, thread, except, question, from, runner, None, on_thread, on_text,
    )
    .await
}

/// [`run_question`], or a turn about mail when `mail` is given (spec 381, R-22, R-23): the
/// same keeping, trace and outcome, with the thread read after the turn is kept and the answer
/// streamed with no tools.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_turn<T, M, R>(
    threads: &T,
    setup: impl FnOnce() -> Result<Setup<M>, String>,
    thread: Option<i64>,
    except: Option<i64>,
    question: &str,
    from: Option<hyperme_core::traits::DictationId>,
    runner: &R,
    mail: Option<MailTurn<'_>>,
    on_thread: impl FnOnce(TurnKept),
    mut on_text: impl FnMut(&str),
) -> Result<(i64, hyperme_core::chat::AnswerOutcome), String>
where
    T: Threads,
    M: hyperme_core::chat::AnswerModel + Sync,
    R: hyperme_core::chat::ToolRunner,
{
    use hyperme_core::chat::{AnswerOutcome, Answers, Question};
    use hyperme_core::trace::{ANSWER, FIRST_TOKEN, QUESTION};
    use hyperme_core::traits::{Error, ErrorKind};

    let earlier = match thread {
        Some(id) => threads.earlier(id, except)?,
        None => Vec::new(),
    };
    let (thread, turn) = threads.ask(thread, question, from)?;
    if let Some((mail_ref, title)) = mail.as_ref().and_then(|m| m.tie.as_ref()) {
        // The thread is a mail thread before anything else can ask in it (R-23a).
        if let Err(why) = threads.tie_mail(thread, mail_ref, title) {
            let _ = threads.failed(turn, "The chat could not be kept");
            return Err(why);
        }
    }
    on_thread(TurnKept { thread, turn });
    let mut pending = Pending {
        threads,
        turn,
        root: None,
        settled: false,
    };
    let setup = match setup() {
        Ok(setup) => setup,
        Err(message) => {
            pending.settled = true;
            threads.failed(turn, &message)?;
            let error = Error {
                kind: ErrorKind::Other,
                message,
            };
            return Ok((thread, AnswerOutcome::Failed(error)));
        }
    };
    // "The thread already used it" (R-15): an earlier question about the day.
    let day_used = earlier
        .iter()
        .any(|t| setup.rows.has_day_word(&t.question) || setup.rows.is_day_question(&t.question));
    let answers = Answers {
        model: &setup.model,
        day_rows: &setup.rows,
        search: Vec::new(),
        deadline: setup.deadline,
        idle: setup.idle,
    };
    let root = tracing::info_span!(
        QUESTION,
        turn_id = turn as u64,
        outcome = tracing::field::Empty,
        error_kind = tracing::field::Empty,
        day_context_offered = tracing::field::Empty,
        day_context_called = tracing::field::Empty,
        task = setup.task.key(),
        task_provider = setup.provider.as_str(),
        task_model = setup.model.model(),
        // No level set sends no reasoning field: the provider decides (R-11c).
        task_reasoning = setup.reasoning.as_deref().unwrap_or("provider default"),
    );
    pending.root = Some(root.clone());
    // The answer's span starts with the request, after a mail turn's read (spec 381 R-33).
    let answer_span = || {
        tracing::info_span!(
            parent: &root,
            ANSWER,
            tokens_in = tracing::field::Empty,
            tokens_out = tracing::field::Empty,
        )
    };
    let mut span = tracing::Span::none();
    let about_mail = mail.is_some();
    let mut read_failed = false;
    let mut first = true;
    let mut on_piece = |piece: &str| {
        if first {
            first = false;
            tracing::info!(name: FIRST_TOKEN, "first");
        }
        on_text(piece);
    };
    let outcome = {
        use tracing::Instrument;
        match mail {
            None => {
                let question = Question {
                    text: question,
                    earlier: &earlier,
                    day_used,
                    context: &setup.context,
                };
                span = answer_span();
                answers
                    .answer(&question, runner, &mut on_piece)
                    .instrument(span.clone())
                    .await
            }
            Some(mail) => match read_traced(mail.read, &root).await {
                // The deadline counts from the end of the read (spec 381 R-37).
                Err(why) => {
                    // `mail_summary::read_failure` logged it by its kind.
                    read_failed = true;
                    AnswerOutcome::Failed(Error {
                        kind: ErrorKind::Other,
                        message: why,
                    })
                }
                Ok(messages) => {
                    use hyperme_core::mail::{MailParts, summary};
                    let request = summary::request(&summary::SummaryAsk {
                        parts: MailParts {
                            messages: &messages,
                            words: Some(question),
                            earlier: &earlier,
                            last_draft: None,
                        },
                        kind: mail.kind,
                        today: mail.today,
                    });
                    span = answer_span();
                    answers
                        .answer_mail(request, &mut on_piece)
                        .instrument(span.clone())
                        .await
                }
            },
        }
    };
    pending.settled = true;
    let saved = match &outcome {
        AnswerOutcome::Answered {
            text,
            day_offered,
            day_called,
            tokens_in,
            tokens_out,
        } => {
            span.record("tokens_in", tokens_in);
            span.record("tokens_out", tokens_out);
            root.record("day_context_offered", day_offered);
            root.record("day_context_called", day_called);
            root.record("outcome", "answered");
            // A turn is never left waiting: if the answer cannot be kept, say so in the thread.
            threads
                .answered(turn, text, setup.model.model())
                .or_else(|e| {
                    threads.failed(turn, "The answer could not be saved")?;
                    Err(e)
                })
        }
        AnswerOutcome::Failed(error) => {
            let kind = format!("{:?}", error.kind).to_lowercase();
            root.record("outcome", "failed");
            root.record("error_kind", kind.as_str());
            if about_mail && !read_failed {
                // By its kind alone, never the provider's words (spec 381 R-30).
                tracing::warn!("mail summary: model_{kind}");
            }
            threads.failed(turn, &thread_message(&error.message))
        }
        AnswerOutcome::TooLong => {
            root.record("outcome", "failed");
            root.record("error_kind", "deadline");
            threads.failed(turn, "Took too long")
        }
    };
    drop(span);
    drop(root);
    saved?;
    Ok((thread, outcome))
}

/// A mail turn's thread read as its own span under `root` (spec 381 R-33): the messages read,
/// never their text.
async fn read_traced<F>(read: F, root: &tracing::Span) -> F::Output
where
    F: std::future::Future<Output = Result<Vec<hyperme_core::sync::ThreadMessage>, String>>,
{
    use tracing::Instrument;
    let span = tracing::info_span!(
        parent: root,
        hyperme_core::trace::MAIL_READ,
        messages = tracing::field::Empty,
    );
    let messages = read.instrument(span.clone()).await;
    if let Ok(messages) = &messages {
        span.record("messages", messages.len() as u64);
    }
    messages
}

/// The question handler the engine calls (spec 27 slice 8, PR 331): Chat answers it.
pub struct ChatQuestions(pub AppHandle);

impl hyperme_core::commands::questions::QuestionHandler for ChatQuestions {
    fn ask(
        &self,
        question: hyperme_core::commands::questions::Question,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = hyperme_core::commands::questions::Asked> + Send + '_>,
    > {
        Box::pin(async move {
            use hyperme_core::commands::questions::Asked;
            let asked = ask_from_voice(
                &self.0,
                HisWords::said(&question),
                question.dictation,
                &question.kept,
                question.work_it_out,
            );
            match asked.await {
                Ok(Spoken::Answered) => Asked::Answered,
                Ok(Spoken::Failed(message)) => Asked::Failed {
                    message,
                    kept: true,
                },
                Ok(Spoken::Cancelled) => Asked::Cancelled { kept: true },
                Err(message) => Asked::Failed {
                    message,
                    kept: false,
                },
            }
        })
    }
}

/// How a spoken question ended, kept in its thread in every case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spoken {
    Answered,
    Failed(String),
    Cancelled,
}

/// The one answer streaming at a time, from the card or the Chat page (review of PR 338):
/// taking the slot cancels the answer before it, so two streams never write into one thread.
#[derive(Debug, Default)]
pub(crate) struct Slot {
    current: Option<std::sync::Arc<tokio::sync::Notify>>,
    /// The answer holding the slot streams into the answer card, not the Chat page (#707).
    card: bool,
    /// The thread the Chat page's answer is in, when the page holds the slot and asked in a
    /// thread it had open (#707).
    page_thread: Option<i64>,
    /// The card's answer in the slot ends in Chat when another card takes its place, instead of
    /// stopping: the agent's, once its turn is kept (spec 922, R-2).
    goes_on: bool,
    /// The answer holding the slot is the agent's, on the card or the Chat page.
    agent: bool,
    /// The answers whose card was replaced and which end in Chat: the agent's alone.
    going_on: Vec<std::sync::Arc<tokio::sync::Notify>>,
}

impl Slot {
    /// Cancels the answer in flight, if any, and holds the slot for the Chat page's answer in
    /// `thread` (`None`: a new thread).
    pub(crate) fn take_page(&mut self, thread: Option<i64>) -> std::sync::Arc<tokio::sync::Notify> {
        self.take_as(false, thread)
    }

    /// [`Slot::take_page`], for an answer that streams into the answer card.
    pub(crate) fn take_card(&mut self) -> std::sync::Arc<tokio::sync::Notify> {
        self.take_as(true, None)
    }

    fn take_as(
        &mut self,
        card: bool,
        page_thread: Option<i64>,
    ) -> std::sync::Arc<tokio::sync::Notify> {
        match card {
            true => self.replace(),
            false => self.cancel(),
        }
        let mine = std::sync::Arc::new(tokio::sync::Notify::new());
        self.current = Some(mine.clone());
        self.card = card;
        self.page_thread = page_thread;
        self.goes_on = false;
        self.agent = false;
        mine
    }

    /// The answer `mine`, if it still holds the slot, is the agent's.
    pub(crate) fn is_agents(&mut self, mine: &std::sync::Arc<tokio::sync::Notify>) {
        self.agent = self.agent || self.holds(mine);
    }

    /// The answer `mine`, if it still holds the slot, ends in Chat once its card is replaced.
    pub(crate) fn let_go_on(&mut self, mine: &std::sync::Arc<tokio::sync::Notify>) {
        self.goes_on = self.goes_on || (self.card && self.holds(mine));
    }

    /// What the page says of its answer that was cancelled: another took the slot, or nothing did
    /// (the page left, its chat was deleted, or an account was disconnected).
    fn why_stopped(&self) -> &'static str {
        match self.current {
            Some(_) => "Stopped: another answer started",
            None => "Stopped",
        }
    }

    /// Whether `mine` lost its card to another and ends in Chat.
    fn goes_on(&self, mine: &std::sync::Arc<tokio::sync::Notify>) -> bool {
        self.going_on
            .iter()
            .any(|a| std::sync::Arc::ptr_eq(a, mine))
    }

    /// Another card takes the place of the one the answer in flight streams into: the answer
    /// goes on without a card, or stops.
    fn replace(&mut self) {
        if self.goes_on {
            self.going_on.extend(self.current.take());
        }
        self.cancel();
    }

    /// [`Slot::replace`], when the answer in flight streams into the card.
    pub(crate) fn replace_card(&mut self) {
        if self.card {
            self.replace();
        }
    }

    /// Cancels every answer, those that go on without a card too.
    pub(crate) fn cancel_all(&mut self) {
        self.cancel();
        self.cancel_going_on();
    }

    /// Cancels the agent's answers, and never one of Chat's own.
    pub(crate) fn cancel_agents(&mut self) {
        if self.agent {
            self.cancel();
        }
        self.cancel_going_on();
    }

    fn cancel_going_on(&mut self) {
        for answer in self.going_on.drain(..) {
            answer.notify_one();
        }
    }

    /// Whether the Chat page's answer streams in `thread` now (#707): an answer card of that
    /// thread closing must not take the thread, and the page's turn in it, away.
    pub(crate) fn page_asks_in(&self, thread: i64) -> bool {
        self.current.is_some() && !self.card && self.page_thread == Some(thread)
    }

    /// Cancels the answer in flight, if any.
    pub(crate) fn cancel(&mut self) {
        self.goes_on = false;
        if let Some(previous) = self.current.take() {
            previous.notify_one();
        }
    }

    /// The answer card closed: cancels the answer in flight only when it streams into the card. An
    /// answer the Chat page took the slot for streams on (#707): the card that closed was not its
    /// own.
    pub(crate) fn cancel_card(&mut self) {
        if self.card {
            self.cancel();
        }
    }

    /// Whether `mine` still holds the slot: an answer that lost it writes nothing more (#596).
    pub(crate) fn holds(&self, mine: &std::sync::Arc<tokio::sync::Notify>) -> bool {
        self.current
            .as_ref()
            .is_some_and(|c| std::sync::Arc::ptr_eq(c, mine))
    }

    /// The answer holding `mine` ended: the slot is free, unless another took it since.
    pub(crate) fn done(&mut self, mine: &std::sync::Arc<tokio::sync::Notify>) {
        self.going_on.retain(|a| !std::sync::Arc::ptr_eq(a, mine));
        if self
            .current
            .as_ref()
            .is_some_and(|c| std::sync::Arc::ptr_eq(c, mine))
        {
            self.current = None;
        }
    }
}

static IN_FLIGHT: std::sync::Mutex<Slot> = std::sync::Mutex::new(Slot {
    current: None,
    card: false,
    page_thread: None,
    goes_on: false,
    agent: false,
    going_on: Vec::new(),
});

fn slot() -> std::sync::MutexGuard<'static, Slot> {
    IN_FLIGHT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Holds the one answer slot for an answer whose first card `show` puts on screen, and only once
/// it has shown (#582): a card refused because a key's card was replaced cancels no answer in
/// flight, the newer card's own among them. `show` calls the hook it is given once the card has
/// shown, under the lock that showed it (#596): a close that comes after it finds this answer in
/// the slot, and the answer before it writes nothing more over the new card.
fn take_when_shown(
    slot: &std::sync::Mutex<Slot>,
    show: impl FnOnce(&mut dyn FnMut()) -> bool,
) -> Option<std::sync::Arc<tokio::sync::Notify>> {
    let mut mine = None;
    let shown = show(&mut || {
        mine = Some(
            slot.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .take_card(),
        );
    });
    mine.filter(|_| shown)
}

/// What an answer's stream sees of the panel, under the lock that changes it (#707).
pub(crate) trait PanelNow {
    /// The card on screen.
    fn card(&self) -> Option<&crate::pill::Card>;
    /// The panel's generation: every show and every close moves it on.
    fn generation(&self) -> u64;
}

/// The panel an answer card shows on (#707): the app's (`runtime`), or a fake in tests. Every
/// gate of a card's stream is decided here in chats, through these calls, and each runs under
/// the panel's lock.
pub(crate) trait AnswerPanel {
    /// A question's new card in place of the key's card `serial` (#582), or of whatever is on
    /// screen with `None`. `shown` runs under the lock once it has shown. Returns whether it did.
    fn show_new(
        &self,
        card: crate::pill::Card,
        serial: Option<u64>,
        shown: &mut dyn FnMut(crate::pill::CardAt),
    ) -> bool;
    /// An update of the answer card on screen, only while `may` holds. Returns whether it showed.
    fn show_update(
        &self,
        card: crate::pill::Card,
        may: &mut dyn FnMut(&dyn PanelNow) -> bool,
        shown: &mut dyn FnMut(crate::pill::CardAt),
    ) -> bool;
    /// Closes the card on screen only while `may` holds.
    fn close_when(&self, may: &mut dyn FnMut(&dyn PanelNow) -> bool);
    /// The card on screen and when it showed; with a key's `serial`, only while that key's card
    /// is the one on screen (#545).
    fn card_at(&self, serial: Option<u64>) -> Option<(crate::pill::Card, crate::pill::CardAt)>;
}

/// An update of the answer card, shown only while its answer `mine` still holds the slot,
/// checked under the lock that shows it (#596). Returns whether `mine` held the slot then: a
/// card closed or replaced cancels its answer under that lock, while "Open in Chat" takes the
/// card away and lets the answer stream on. When it shows, `on_card` becomes the card's (#707).
fn show_while_held<P: AnswerPanel + ?Sized>(
    panel: &P,
    slot: &std::sync::Mutex<Slot>,
    card: crate::pill::Card,
    mine: &std::sync::Arc<tokio::sync::Notify>,
    on_card: &std::sync::Mutex<crate::pill::CardAt>,
) -> bool {
    let mut held = false;
    panel.show_update(
        card,
        &mut |_| {
            held = slot
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .holds(mine);
            held
        },
        &mut |at| {
            *on_card
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = at
        },
    );
    held
}

/// "Copied, not pasted" under the answer card that showed at `mine` (#707): shown only while
/// that card is still the one on screen, checked under the lock that shows it, so the note
/// never lands on a newer answer's card.
fn show_note<P: AnswerPanel + ?Sized>(
    panel: &P,
    card: crate::pill::Card,
    mine: crate::pill::CardAt,
) -> bool {
    panel.show_update(
        card,
        &mut |now| mine.on_screen(now.generation()),
        &mut |_| {},
    )
}

/// The agent's card on screen, when its title is the person's `words`, which its "Paste as text"
/// sent (spec 922, R-13a): a click read after another card took its place finds none.
fn card_of_words<'c>(
    card: Option<&'c crate::pill::Card>,
    words: &str,
) -> Option<&'c crate::pill::AnswerView> {
    match card {
        Some(crate::pill::Card::Answer(view)) if view.by_agent && view.title == words => Some(view),
        _ => None,
    }
}

/// Closes the agent's card of these `words`, which stops an answer still coming, checked under the
/// lock that closes it. Returns whether it was there: only then are the words pasted, once.
fn close_for_words<P: AnswerPanel + ?Sized>(panel: &P, words: &str) -> bool {
    let mut closed = false;
    panel.close_when(&mut |now| {
        closed = card_of_words(now.card(), words).is_some();
        closed
    });
    closed
}

/// The agent's card of these `words`, for the note that they were only copied. An answer still coming
/// stops first, under the lock that shows "Stopped", so nothing it finds later takes the note away.
fn stop_for_words<P: AnswerPanel + ?Sized>(
    panel: &P,
    slot: &std::sync::Mutex<Slot>,
    words: &str,
) -> Option<(crate::pill::AnswerView, crate::pill::CardAt)> {
    use crate::pill::{AnswerState, answer_card, answer_unfinished, by_agent};
    // The card may learn its thread or be finished in between, each once: then it is read again.
    for _ in 0..3 {
        let (card, at) = panel.card_at(None)?;
        let view = card_of_words(Some(&card), words)?;
        if !answer_unfinished(view) {
            return Some((view.clone(), at));
        }
        let thread = view.thread;
        let stopped = by_agent(answer_card(
            thread,
            words,
            AnswerState::Failed("Stopped".to_owned()),
        ));
        let mut stopped_at = crate::pill::CardAt::default();
        let shown = panel.show_update(
            stopped.clone(),
            &mut |now| {
                let still = card_of_words(now.card(), words)
                    .is_some_and(|on| answer_unfinished(on) && on.thread == thread);
                if still {
                    slot.lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .cancel_card();
                }
                still
            },
            &mut |at| stopped_at = at,
        );
        if shown {
            return card_of_words(Some(&stopped), words).map(|view| (view.clone(), stopped_at));
        }
    }
    None
}

/// Closes the answer card that showed at `mine` while it still waits for its answer, checked
/// under the lock that closes it: its question was dropped (Esc to the engine, or its backstop;
/// review of PR 338), or its stream was cancelled from the Chat page (#707). Never a newer card,
/// nor a finished one.
fn close_unfinished<P: AnswerPanel + ?Sized>(panel: &P, mine: crate::pill::CardAt) {
    panel.close_when(&mut |now| {
        crate::pill::own_unfinished_answer(now.card(), now.generation(), mine)
    });
}

/// Closes the card on screen when one of its texts `has` what was forgotten (spec 12 R-130), checked
/// under the lock that closes it. An answer still coming into it stops.
pub(crate) fn close_saying<P: AnswerPanel + ?Sized>(panel: &P, has: &dyn Fn(&str) -> bool) {
    panel.close_when(&mut |now| now.card().is_some_and(|card| card.says(has)));
}

/// Runs `send` only while `mine` holds the slot, under the slot's lock (#707): an answer another
/// took the slot from sends nothing more. Returns whether it sent.
fn while_held(
    slot: &std::sync::Mutex<Slot>,
    mine: &std::sync::Arc<tokio::sync::Notify>,
    send: impl FnOnce(),
) -> bool {
    let slot = slot
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let held = slot.holds(mine);
    if held {
        send();
    }
    held
}

/// How a card answer ends once its last card was offered (#707): a Done card refused because a
/// close or another answer took the slot just as the answer came counts as stopped, and its
/// turn, kept as answered a moment before, is kept as cancelled, as a close a moment earlier
/// would have left it. A failure stays kept as it failed.
fn after_last_card<T: Threads>(threads: &T, turn: i64, held: bool, spoken: Spoken) -> Spoken {
    if held {
        return spoken;
    }
    if spoken == Spoken::Answered {
        let _ = threads.failed(turn, "Cancelled");
    }
    Spoken::Cancelled
}

/// Stops the answer streaming, whichever: the page left.
pub fn cancel_answer() {
    slot().cancel();
}

/// Stops every answer, the agent's that go on without a card too: threads are being deleted.
pub fn cancel_every_answer() {
    match crate::numbered::number() {
        6 => (),
        _ => {
            slot().cancel_all();
        }
    }
}

/// Stops the agent's answers, those that go on without a card too: an account they may read is
/// signed in again or turned off.
pub fn cancel_agent_answers() {
    slot().cancel_agents();
}

/// The answer card closed: an answer still streaming into the card stops, kept as cancelled; one
/// the Chat page streams goes on (#707).
pub fn cancel_card_answer() {
    slot().cancel_card();
}

/// Something took the answer card's place: as [`cancel_card_answer`], but the agent's answer goes
/// on and ends in Chat (spec 922, R-2).
pub fn replace_card_answer() {
    slot().replace_card();
}

/// The app a question was asked in, where ⌘↵ may paste its answer (review of PR 338).
static PASTE_TARGET: std::sync::Mutex<Option<i32>> = std::sync::Mutex::new(None);

/// The app the words on the card were said in, where "Paste as text" may paste them (spec 922,
/// R-13a). An answer asked again from its card leaves it as it is: nothing was said then.
static WORDS_TARGET: std::sync::Mutex<Option<i32>> = std::sync::Mutex::new(None);

/// `target` is the app in front now.
fn set_target(target: &std::sync::Mutex<Option<i32>>) {
    match crate::numbered::number() {
        79 => (),
        _ => {
            *target
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) =
                hyperme_platform::paste::macos::frontmost().map(|(pid, _)| pid);
        }
    }
}

/// Paste only into the app the question came from, and never with secure input on.
pub(crate) fn paste_allowed(target: Option<i32>, front: Option<i32>, secure: bool) -> bool {
    !secure && target.is_some() && target == front
}

/// A spoken question from the router (spec 27 slice 8; spec 271, R-1 to R-6): a day question
/// shows the day card (R-6); any other streams into the answer card, in the thread of the
/// answer card on screen when there is one (R-5). The answer and any failure are kept in the
/// thread either way. One the router gave to the agent (`agent`; spec 922, R-2) goes on in that
/// thread only when it is the agent's, and starts one of its own otherwise.
pub(crate) async fn ask_from_voice(
    app: &AppHandle,
    question: HisWords<'_>,
    from: Option<hyperme_core::traits::DictationId>,
    kept: &hyperme_core::commands::questions::Kept,
    agent: bool,
) -> Result<Spoken, String> {
    match crate::numbered::number() {
        23 => {
            let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
            set_target(&WORDS_TARGET);
            let rows = hyperme_core::commands::day::DayRows::new(&config.commands.day);
            let open = crate::runtime::open_answer_thread(app);
            if agent {
                // "Make it at six", with the card of a change up in the place of its answer's. With Keep chats
                // off that chat goes with its card, so there is none to go on in.
                let change = config
                    .history
                    .keep_chats
                    .then(|| crate::runtime::prepared_thread(app));
                let open = open.or(change.flatten());
                let (open, about) = (agents_thread(app, open), Some(About::Agent));
                return stream_into_card(app, open, None, question, from, kept, about, None).await;
            }
            if open.is_none() || rows.is_day_question(question.as_str()) {
                let answered = answer_day(app, question.as_str(), from).await;
                if answered.is_ok() {
                    kept.set();
                }
                return answered.map(|_| Spoken::Answered);
            }
            stream_into_card(app, open, None, question, from, kept, None, None).await
        }
        _ => {
            let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
            set_target(&WORDS_TARGET);
            let rows = hyperme_core::commands::day::DayRows::new(&config.commands.day);
            let open = crate::runtime::open_answer_thread(app);
            if agent {
                // "Make it at six", with the card of a change up in the place of its answer's. With Keep chats
                // off that chat goes with its card, so there is none to go on in.
                let change = config
                    .history
                    .keep_chats
                    .then(|| crate::runtime::prepared_thread(app));
                let open = open.or(change.flatten());
                let (open, about) = (agents_thread(app, open), Some(About::Agent));
                return stream_into_card(app, open, None, question, from, kept, about, None).await;
            }
            if open.is_none() && rows.is_day_question(question.as_str()) {
                let answered = answer_day(app, question.as_str(), from).await;
                if answered.is_ok() {
                    kept.set();
                }
                return answered.map(|_| Spoken::Answered);
            }
            stream_into_card(app, open, None, question, from, kept, None, None).await
        }
    }
}

/// `open` when it is the agent's thread: a request for the agent goes on there (spec 922, R-2).
pub(crate) fn agents_thread(app: &AppHandle, open: Option<i64>) -> Option<i64> {
    crate::runtime::with_history(app, |h| Ok(agents_of(h, open))).unwrap_or_default()
}

fn agents_of(history: &hyperme_platform::history::SqliteHistory, open: Option<i64>) -> Option<i64> {
    open.filter(|id| history.mark(*id).is_ok_and(|mark| mark.agent))
}

/// A summary on the answer card (spec 381, R-22): a new Chat thread tied to its mail thread,
/// streamed as a question's answer, holding the one answer slot. `words` are what was said;
/// `from` the dictation they were said in, whose audio moves to the thread.
pub async fn summary_into_card(
    app: &AppHandle,
    words: &str,
    from: Option<hyperme_core::traits::DictationId>,
    asked: crate::mail_summary::Asked,
) -> Result<Spoken, String> {
    stream_into_card(
        app,
        None,
        None,
        HisWords::typed(words),
        from,
        &Default::default(),
        Some(About::Mail(asked)),
        None,
    )
    .await
}

/// A summary asked by typing in Chat (spec 381 R-22; issue 644, AC-1): a new Chat thread tied
/// to its mail thread, streamed into the page as a question's answer. Returns the thread and
/// whether the summary came.
pub async fn summary_into_page(
    app: &AppHandle,
    words: &str,
    asked: crate::mail_summary::Asked,
) -> Result<(i64, bool), String> {
    match crate::numbered::number() {
        29 => Ok((0, false)),
        30 => Ok((0, true)),
        31 => Ok((1, false)),
        32 => Ok((1, true)),
        33 => Ok((-1, false)),
        34 => Ok((-1, true)),
        _ => {
            let words = HisWords::typed(words);
            ask_in_page(app, None, None, words, None, Some(About::Mail(asked))).await
        }
    }
}

/// A request typed after the name that the router gave to the agent (spec 922, R-2, R-6),
/// answered in the page: in `thread` when it is the agent's, else in a new one. Returns the
/// thread.
pub async fn work_it_out(
    app: &AppHandle,
    thread: Option<i64>,
    request: &str,
) -> Result<i64, String> {
    match crate::numbered::number() {
        17 => Ok(0),
        18 => Ok(1),
        19 => Ok(-1),
        _ => {
            let thread = agents_thread(app, thread);
            if let Some(id) = thread {
                turn_limit(crate::runtime::with_history(app, |h| h.turns(id))?.len())?;
            }
            let request = HisWords::typed(request);
            ask_in_page(app, thread, None, request, None, Some(About::Agent))
                .await
                .map(|(thread, _)| thread)
        }
    }
}

/// A follow-up typed in a mail thread that the router read as a question (spec 381, R-23):
/// answered in the page from the mail read again.
pub async fn ask_in_thread(app: &AppHandle, thread: i64, question: &str) -> Result<i64, String> {
    match crate::numbered::number() {
        35 => Ok(0),
        36 => Ok(1),
        37 => Ok(-1),
        _ => {
            let question = HisWords::typed(question);
            ask_in_page(app, Some(thread), None, question, None, None)
                .await
                .map(|(thread, _)| thread)
        }
    }
}

/// Closes its own unfinished answer card when the question is dropped (Esc to the engine, or its
/// backstop), so it never sits on "Thinking…" (review of PR 338). Only the card it showed
/// last (`on_card`), never a newer answer's (#707).
struct CloseIfDropped<'a, P: AnswerPanel + ?Sized> {
    panel: &'a P,
    on_card: &'a std::sync::Mutex<crate::pill::CardAt>,
    armed: bool,
}

impl<P: AnswerPanel + ?Sized> Drop for CloseIfDropped<'_, P> {
    fn drop(&mut self) {
        if self.armed {
            let mine = *self
                .on_card
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            close_unfinished(self.panel, mine);
        }
    }
}

/// The turns an answer card's stream made, for Keep chats off (spec 271, R-20; #707): a card
/// closing takes its thread only when every turn in it is one of these.
static CARD_TURNS: std::sync::Mutex<std::collections::BTreeSet<i64>> =
    std::sync::Mutex::new(std::collections::BTreeSet::new());

/// An answer streaming into the answer card, once its Thinking card has shown and it holds the
/// one answer slot (review of PR 338; #596, #707). It acts on the panel only through its own
/// card (`on_card`) and while it holds the slot (`cancel`).
struct CardStream<'a, P: AnswerPanel + ?Sized> {
    panel: &'a P,
    slot: &'a std::sync::Mutex<Slot>,
    made: &'a std::sync::Mutex<std::collections::BTreeSet<i64>>,
    question: &'a str,
    /// The agent answers: its card says so from the first moment (spec 922, R-13a).
    by_agent: bool,
    cancel: std::sync::Arc<tokio::sync::Notify>,
    /// The thread the card shows (0 until the question is kept in one).
    thread: std::sync::atomic::AtomicI64,
    turn: std::sync::atomic::AtomicI64,
    /// When this answer's card last showed: its card is the one on screen only while nothing
    /// has shown since (#707).
    on_card: std::sync::Mutex<crate::pill::CardAt>,
    text: std::sync::Mutex<String>,
    /// The engine no longer waits for this answer (the agent's, once its turn is kept): only the
    /// card can say that it failed.
    alone: std::sync::atomic::AtomicBool,
}

impl<'a, P: AnswerPanel + ?Sized> CardStream<'a, P> {
    /// Shows the Thinking card for `question` in `thread` (or a new one) in place of the key's
    /// card `serial` (⌘R; `None` otherwise), and takes the slot only once it has shown (#582): a
    /// refused ⌘R changes nothing. `None` when it did not show.
    fn begin(
        panel: &'a P,
        slot: &'a std::sync::Mutex<Slot>,
        made: &'a std::sync::Mutex<std::collections::BTreeSet<i64>>,
        thread: Option<i64>,
        question: &'a str,
        serial: Option<u64>,
        by_agent: bool,
    ) -> Option<Self> {
        let on_card = std::sync::Mutex::new(crate::pill::CardAt::default());
        let thread = thread.unwrap_or(0);
        let cancel = take_when_shown(slot, |taken| {
            panel.show_new(
                Self::card(
                    by_agent,
                    thread,
                    question,
                    crate::pill::AnswerState::Thinking,
                ),
                serial,
                &mut |at| {
                    *on_card
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = at;
                    taken();
                },
            )
        })?;
        Some(CardStream {
            panel,
            slot,
            made,
            question,
            by_agent,
            cancel,
            thread: std::sync::atomic::AtomicI64::new(thread),
            turn: std::sync::atomic::AtomicI64::new(0),
            on_card,
            text: std::sync::Mutex::new(String::new()),
            alone: std::sync::atomic::AtomicBool::new(false),
        })
    }

    fn card(
        by_agent: bool,
        thread: i64,
        question: &str,
        state: crate::pill::AnswerState,
    ) -> crate::pill::Card {
        let card = crate::pill::answer_card(thread, question, state);
        match by_agent {
            true => crate::pill::by_agent(card),
            false => card,
        }
    }

    fn show(&self, state: crate::pill::AnswerState) -> bool {
        let card = Self::card(
            self.by_agent,
            self.thread.load(std::sync::atomic::Ordering::Relaxed),
            self.question,
            state,
        );
        show_while_held(self.panel, self.slot, card, &self.cancel, &self.on_card)
    }

    /// The thread holds the question (and the dictation's audio) from here on: the card learns
    /// its thread at once, so ⌘O opens it rather than the newest (spec 391, R-29).
    fn kept(&self, kept: TurnKept) {
        use std::sync::atomic::Ordering;
        self.thread.store(kept.thread, Ordering::Relaxed);
        self.turn.store(kept.turn, Ordering::Relaxed);
        self.made
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(kept.turn);
        let _ = self.show(crate::pill::AnswerState::Thinking);
    }

    /// A piece of the answer, or the agent's next step (spec 922, section 8), shown while this
    /// answer holds the slot.
    fn text(&self, piece: &str) {
        let text = {
            let mut text = self
                .text
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            text.push_str(piece);
            text.clone()
        };
        let _ = self.show(match self.agents() {
            true => crate::pill::AnswerState::Working(text),
            false => crate::pill::AnswerState::Streaming(text),
        });
    }

    /// The answer is the agent's: only its turn, once kept, lets the engine go.
    fn agents(&self) -> bool {
        self.alone.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The whole answer's card: the agent's with what HyperMe adds and what it used, as they are
    /// kept (spec 922, R-14, R-21).
    fn whole<T: Threads>(&self, threads: &T, text: String) -> crate::pill::AnswerState {
        use crate::pill::AnswerState;
        use std::sync::atomic::Ordering;
        let turn = self.turn.load(Ordering::Relaxed);
        let kept = self
            .agents()
            .then(|| threads.kept(self.thread.load(Ordering::Relaxed), turn))
            .flatten();
        match kept {
            Some(Turn {
                answer: Some(text),
                note,
                used,
                ..
            }) => AnswerState::Worked {
                turn,
                text,
                note,
                used: used.iter().map(Into::into).collect(),
            },
            _ => AnswerState::Done(text),
        }
    }

    /// Runs `answer`, which reports through [`CardStream::kept`] and [`CardStream::text`], to its
    /// last card. Returns how it ended and its thread.
    async fn run<T: Threads>(
        &self,
        threads: &T,
        answer: impl std::future::Future<Output = Result<hyperme_core::chat::AnswerOutcome, String>>,
    ) -> Result<(Spoken, i64), String> {
        use crate::pill::AnswerState;
        use hyperme_core::chat::AnswerOutcome;
        use std::sync::atomic::Ordering;
        let mut guard = CloseIfDropped {
            panel: self.panel,
            on_card: &self.on_card,
            armed: true,
        };
        // Closing the card, or another answer taking the slot, drops this one, which keeps the
        // turn as cancelled (R-23). Its card, if still its own (the Chat page or Stop took the
        // slot), does not stay on Thinking or Streaming (#707); a card closed or replaced has
        // gone already.
        let result = tokio::select! {
            result = answer => result,
            () = self.cancel.notified() => {
                guard.armed = false;
                let mine = *self.on_card.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                close_unfinished(self.panel, mine);
                return Ok((Spoken::Cancelled, self.thread.load(Ordering::Relaxed)));
            }
        };
        guard.armed = false;
        let (state, spoken) = match result {
            Ok(AnswerOutcome::Answered { text, .. }) => {
                (self.whole(threads, text), Spoken::Answered)
            }
            Ok(AnswerOutcome::TooLong) => {
                let why = "Took too long".to_owned();
                (AnswerState::Failed(why.clone()), Spoken::Failed(why))
            }
            Ok(AnswerOutcome::Failed(error)) => {
                let why = short_failure(&error.message);
                (AnswerState::Failed(why.clone()), Spoken::Failed(why))
            }
            // Once the turn is kept, only keeping its end can fail; the thread says the same.
            Err(_) if self.agents() => {
                let why = "The answer could not be saved".to_owned();
                (AnswerState::Failed(why.clone()), Spoken::Failed(why))
            }
            Err(message) => {
                self.free();
                return Err(message);
            }
        };
        // Shown only while this answer holds the slot, then the slot is freed (#596). A card
        // closed or replaced just as the answer came has cancelled it: the answer counts as
        // stopped, and its turn is kept as cancelled (#707), so ⌘R never swaps the thread's
        // answer after its card was closed. The agent's, its card replaced, is whole in Chat.
        let held = self.show(state) || self.goes_on();
        self.free();
        let spoken = after_last_card(threads, self.turn.load(Ordering::Relaxed), held, spoken);
        Ok((spoken, self.thread.load(Ordering::Relaxed)))
    }

    /// The turn is kept and the engine is free (spec 922, R-2). With `ends_in_chat`, the answer
    /// goes on if another card takes this one's place.
    fn alone(&self, ends_in_chat: bool) {
        self.alone.store(true, std::sync::atomic::Ordering::Relaxed);
        if !ends_in_chat {
            return;
        }
        self.slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .let_go_on(&self.cancel);
    }

    fn goes_on(&self) -> bool {
        self.slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .goes_on(&self.cancel)
    }

    fn free(&self) {
        self.slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .done(&self.cancel);
    }
}

/// Streams the answer to `question` in `thread` (or a new one) into the answer card, holding the
/// one answer slot (review of PR 338). `except` is a turn the model does not see (⌘R's old
/// answer, still in the thread until the new one has come). `serial`: a key's card (⌘R), which
/// must still be on screen when the Thinking card takes its place (#582); `None` otherwise.
#[allow(clippy::too_many_arguments)]
async fn stream_into_card(
    app: &AppHandle,
    thread: Option<i64>,
    except: Option<i64>,
    question: HisWords<'_>,
    from: Option<hyperme_core::traits::DictationId>,
    kept_question: &hyperme_core::commands::questions::Kept,
    about: Option<About>,
    serial: Option<u64>,
) -> Result<Spoken, String> {
    match crate::numbered::number() {
        20 => {
            let title = question.as_str();
            let agent = matches!(about, Some(About::Agent)) || agents_thread(app, thread).is_some();
            let Some(stream) =
                CardStream::begin(app, &IN_FLIGHT, &CARD_TURNS, thread, title, serial, agent)
            else {
                return Err("No answer is showing".to_owned());
            };
            set_target(&PASTE_TARGET);
            // Spec 922 R-2: the agent's answer may take 20 s, so the engine is free once the turn is
            // kept. With Keep chats off no thread outlives its card, so a replaced card stops it.
            if agent {
                slot().is_agents(&stream.cancel);
            }
            let ends_in_chat =
                agent || crate::runtime::config(app).is_ok_and(|config| config.history.keep_chats);
            let answer = answer_any(
                app,
                thread,
                except,
                question,
                from,
                None,
                about,
                |kept| {
                    match agent {
                        true => kept_question.set_and_go_on(),
                        false => kept_question.set(),
                    }
                    stream.kept(kept);
                    if agent {
                        stream.alone(ends_in_chat);
                    }
                },
                |piece| stream.text(piece),
            );
            let mut change = None;
            let (spoken, shown) = stream
                .run(app, async {
                    answer.await.map(|(_, outcome, prepared)| {
                        change = prepared;
                        outcome
                    })
                })
                .await?;
            if spoken == Spoken::Cancelled {
                return Ok(spoken);
            }
            // A card opened in Chat while it streamed has gone (spec 391, R-29): Chat, if it shows this
            // thread, reads the finished turn.
            crate::home::refresh(app, &format!("chat/{shown}"));
            crate::agent::show_change(app, change);
            Ok(spoken)
        }
        _ => {
            let title = question.as_str();
            let agent = matches!(about, Some(About::Agent)) || agents_thread(app, thread).is_some();
            let Some(stream) =
                CardStream::begin(app, &IN_FLIGHT, &CARD_TURNS, thread, title, serial, agent)
            else {
                return Err("No answer is showing".to_owned());
            };
            set_target(&PASTE_TARGET);
            // Spec 922 R-2: the agent's answer may take 20 s, so the engine is free once the turn is
            // kept. With Keep chats off no thread outlives its card, so a replaced card stops it.
            if agent {
                slot().is_agents(&stream.cancel);
            }
            let ends_in_chat =
                agent && crate::runtime::config(app).is_ok_and(|config| config.history.keep_chats);
            let answer = answer_any(
                app,
                thread,
                except,
                question,
                from,
                None,
                about,
                |kept| {
                    match agent {
                        true => kept_question.set_and_go_on(),
                        false => kept_question.set(),
                    }
                    stream.kept(kept);
                    if agent {
                        stream.alone(ends_in_chat);
                    }
                },
                |piece| stream.text(piece),
            );
            let mut change = None;
            let (spoken, shown) = stream
                .run(app, async {
                    answer.await.map(|(_, outcome, prepared)| {
                        change = prepared;
                        outcome
                    })
                })
                .await?;
            if spoken == Spoken::Cancelled {
                return Ok(spoken);
            }
            // A card opened in Chat while it streamed has gone (spec 391, R-29): Chat, if it shows this
            // thread, reads the finished turn.
            crate::home::refresh(app, &format!("chat/{shown}"));
            crate::agent::show_change(app, change);
            Ok(spoken)
        }
    }
}

/// An answer card of `thread` closed or was replaced (spec 271, R-20): with Keep chats off its
/// thread goes with it, but only a thread whose every turn an answer card made (#707), while
/// the Chat page asks in it no question of its own and no other card of it is on screen
/// (`on_screen`). A thread the page answered in, or answers in now, stays, as the open thread
/// if it was: the page lets it go when it leaves the thread (`chat_close`).
pub fn card_thread_gone(
    history: &mut hyperme_platform::history::SqliteHistory,
    thread: i64,
    on_screen: Option<i64>,
) -> Result<(), hyperme_core::traits::Error> {
    card_thread_gone_in(&IN_FLIGHT, &CARD_TURNS, history, thread, on_screen)
}

fn card_thread_gone_in(
    slot: &std::sync::Mutex<Slot>,
    made: &std::sync::Mutex<std::collections::BTreeSet<i64>>,
    history: &mut hyperme_platform::history::SqliteHistory,
    thread: i64,
    on_screen: Option<i64>,
) -> Result<(), hyperme_core::traits::Error> {
    let page_asks = slot
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .page_asks_in(thread);
    let turns = history.turns(thread)?;
    let mut made = made
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let only_cards = turns.iter().all(|turn| made.contains(&turn.id));
    // The thread stays as it was, the open thread included: that is what keeps the page's
    // thread through the cleanup the next answer runs with Keep chats off.
    if page_asks || on_screen == Some(thread) || !only_cards {
        return Ok(());
    }
    history.card_closed(thread)?;
    for turn in &turns {
        made.remove(&turn.id);
    }
    Ok(())
}

/// The most turns a thread holds (R-11): Chat is for short exchanges, not a chat client.
pub const MAX_TURNS: usize = 20;

/// What the Chat page needs to know once (R-12, R-20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "ChatInfo")]
pub struct InfoView {
    /// Keep chats is on; off, the page says chats are not kept (R-20).
    pub keep_chats: bool,
    /// The chat task's provider and model, for Switch model.
    pub provider: String,
    pub model: String,
    /// The email task's, for Switch model in a mail thread (spec 560, R-26, Q-4).
    pub email_provider: String,
    pub email_model: String,
}

/// The Chat page's facts from the config: the chat and email tasks' models (R-26).
fn info_view(config: &hyperme_core::config::Config) -> InfoView {
    use hyperme_core::config::Task;
    let chat = config.task(Task::Chat);
    let email = config.task(Task::Email);
    InfoView {
        keep_chats: config.history.keep_chats,
        provider: chat.provider,
        model: chat.model,
        email_provider: email.provider,
        email_model: email.model,
    }
}

#[tauri::command(async)]
#[specta::specta]
pub fn chat_info(app: AppHandle) -> Result<InfoView, String> {
    let config = crate::runtime::config(&app).map_err(|e| e.to_string())?;
    Ok(info_view(&config))
}

/// The refusal of a turn past [`MAX_TURNS`] (R-11), or none.
fn turn_limit(turns: usize) -> Result<(), String> {
    if turns >= MAX_TURNS {
        Err("Start a new question to keep going".to_owned())
    } else {
        Ok(())
    }
}

/// Streams an answer into the Chat page: each piece as `chat://progress`, the turn kept as
/// usual, or a new summary's first turn when `summary` is given (issue 644). Returns the thread.
async fn ask_in_page(
    app: &AppHandle,
    thread: Option<i64>,
    except: Option<i64>,
    question: HisWords<'_>,
    model: Option<&str>,
    about: Option<About>,
) -> Result<(i64, bool), String> {
    match crate::numbered::number() {
        50 => {
            use tauri_specta::Event as _;
            // The same one answer slot as the card (review of PR 338): a page answer cancels a card's
            // still streaming, and the other way round.
            let cancel = slot().take_page(thread);
            if matches!(about, Some(About::Agent)) && agents_thread(app, thread).is_some() {
                slot().is_agents(&cancel);
            }
            let shown = std::sync::atomic::AtomicI64::new(thread.unwrap_or(0));
            let mut text = String::new();
            let answering = answer_any(
                app,
                thread,
                except,
                question,
                None,
                model,
                about,
                |kept| shown.store(kept.thread, std::sync::atomic::Ordering::Relaxed),
                |piece| {
                    text.push_str(piece);
                    let progress = crate::events::ChatProgress(
                        shown.load(std::sync::atomic::Ordering::Relaxed),
                        text.clone(),
                    );
                    // Home's Chat, and the quick sheet's Chat tab when asked from its box (spec 391,
                    // R-23); only while this answer holds the slot (#707).
                    while_held(&IN_FLIGHT, &cancel, || {
                        // Spec 1049 AC-10: the native panel's Chat, coalesced to one update a frame.
                        crate::quick_panel::mac::chat_progress(app, progress.0, &progress.1);
                        let _ = progress.clone().emit_to(app, crate::PILL);
                        let _ = progress.emit_to(app, crate::home::HOME);
                    });
                },
            );
            let result = tokio::select! {
                result = answering => result,
                () = cancel.notified() => return Err(slot().why_stopped().to_owned()),
            };
            slot().done(&cancel);
            let (thread, outcome, change) = result?;
            let answered = matches!(outcome, hyperme_core::chat::AnswerOutcome::Answered { .. });
            crate::agent::show_change(app, change);
            Ok((thread, answered))
        }
        38 => Ok((0, false)),
        39 => Ok((0, true)),
        40 => Ok((1, false)),
        41 => Ok((1, true)),
        42 => Ok((-1, false)),
        43 => Ok((-1, true)),
        _ => {
            use tauri_specta::Event as _;
            // The same one answer slot as the card (review of PR 338): a page answer cancels a card's
            // still streaming, and the other way round.
            let cancel = slot().take_page(thread);
            if matches!(about, Some(About::Agent)) || agents_thread(app, thread).is_some() {
                slot().is_agents(&cancel);
            }
            let shown = std::sync::atomic::AtomicI64::new(thread.unwrap_or(0));
            let mut text = String::new();
            let answering = answer_any(
                app,
                thread,
                except,
                question,
                None,
                model,
                about,
                |kept| shown.store(kept.thread, std::sync::atomic::Ordering::Relaxed),
                |piece| {
                    text.push_str(piece);
                    let progress = crate::events::ChatProgress(
                        shown.load(std::sync::atomic::Ordering::Relaxed),
                        text.clone(),
                    );
                    // Home's Chat, and the quick sheet's Chat tab when asked from its box (spec 391,
                    // R-23); only while this answer holds the slot (#707).
                    while_held(&IN_FLIGHT, &cancel, || {
                        // Spec 1049 AC-10: the native panel's Chat, coalesced to one update a frame.
                        crate::quick_panel::mac::chat_progress(app, progress.0, &progress.1);
                        let _ = progress.clone().emit_to(app, crate::PILL);
                        let _ = progress.emit_to(app, crate::home::HOME);
                    });
                },
            );
            let result = tokio::select! {
                result = answering => result,
                () = cancel.notified() => return Err(slot().why_stopped().to_owned()),
            };
            slot().done(&cancel);
            let (thread, outcome, change) = result?;
            let answered = matches!(outcome, hyperme_core::chat::AnswerOutcome::Answered { .. });
            crate::agent::show_change(app, change);
            Ok((thread, answered))
        }
    }
}

/// A question typed (or dictated into the field) in Chat: a follow-up in `thread`, or a new
/// thread (R-10, R-11). The answer streams as `chat://progress`. A mail summary typed outside
/// a mail thread runs as the command does (issue 644); `None` when
/// its card (a choice, "Read this thread?", no match) shows instead of a new thread.
#[tauri::command(async)]
#[specta::specta]
pub async fn chat_ask(
    app: AppHandle,
    thread: Option<i64>,
    text: String,
) -> Result<Option<i64>, String> {
    match crate::numbered::number() {
        66 => Ok(None),
        67 => Ok(Some(0)),
        68 => Ok(Some(1)),
        69 => Ok(Some(-1)),
        _ => {
            crate::runtime::asked_now(&app);
            let question = text.trim();
            if question.is_empty() {
                return Err("Type a question".to_owned());
            }
            let tied = thread.is_some_and(|id| crate::mail_summary::in_mail(&app, id).is_some());
            let mail = crate::runtime::config(&app)
                .is_ok_and(|config| crate::mail_summary::typed_is_mail(&config, tied, question));
            if mail
                && let Some(asked) =
                    crate::mail_summary::ask_typed_new(&app, thread, question).await
            {
                return asked;
            }
            ask(&app, thread, question).await.map(Some)
        }
    }
}

/// [`chat_ask`] once the words are known not to be a mail summary (the quick sheet's box has
/// routed them already): a follow-up in `thread`, or a new thread.
pub(crate) async fn ask(
    app: &AppHandle,
    thread: Option<i64>,
    question: &str,
) -> Result<i64, String> {
    match crate::numbered::number() {
        70 => Ok(0),
        71 => Ok(1),
        72 => Ok(-1),
        _ => {
            if let Some(id) = thread {
                let turns = crate::runtime::with_history(app, |h| h.turns(id))?;
                turn_limit(turns.len())?;
                // Spec 381 R-23, R-23b: in a mail thread the follow-up goes through the router first,
                // with its own words only.
                if let Some(in_mail) = crate::mail_summary::in_mail(app, id) {
                    return crate::mail_summary::ask_typed(app, in_mail, question).await;
                }
            }
            let question = HisWords::typed(question);
            ask_in_page(app, thread, None, question, None, None)
                .await
                .map(|(thread, _)| thread)
        }
    }
}

/// Regenerate, or Switch model with `model` (R-12): the thread's last question asked again, its
/// earlier answer taken back.
#[tauri::command(async)]
#[specta::specta]
pub async fn chat_regenerate(
    app: AppHandle,
    thread: i64,
    model: Option<String>,
) -> Result<i64, String> {
    match crate::numbered::number() {
        75 => Ok(0),
        76 => Ok(1),
        77 => Ok(-1),
        _ => {
            crate::runtime::asked_now(&app);
            if let Some(model) = &model {
                valid_model(model)?;
            }
            let turns = crate::runtime::with_history(&app, |h| h.turns(thread))?;
            let last = turns.last().ok_or("This chat has no question")?.clone();
            // Spec 381 R-23a: a draft's line in a mail thread is not an answer to ask again; a draft is
            // redone from a follow-up, so Regenerate is hidden there and refused here.
            if crate::runtime::with_history(&app, |h| h.mail_ref(thread))?.is_some() {
                crate::mail_summary::regenerable(last.answer.as_deref())?;
            }
            // The old answer stays until the new one has come, and the model does not see it (review
            // of PR 348); then it is taken back.
            let (thread, answered) = ask_in_page(
                &app,
                Some(thread),
                Some(last.id),
                HisWords::again(&last),
                model.as_deref(),
                None,
            )
            .await?;
            regenerated(&app, last.id, answered)?;
            Ok(thread)
        }
    }
}

/// A model name for Switch model (R-12): a plain name from the catalogue, never empty or with
/// control characters (review of PR 348).
fn valid_model(model: &str) -> Result<(), String> {
    let ok = !model.trim().is_empty()
        && model.len() <= 200
        && !model.chars().any(|c| c.is_control() || c.is_whitespace());
    if ok {
        Ok(())
    } else {
        Err("Pick a model from the list".to_owned())
    }
}

/// A link in an answer, to open in the browser: http or https only, no control characters
/// or spaces (R-18; review of PR 348).
fn web_link(url: &str) -> Result<&str, String> {
    let url = url.trim();
    let scheme = url.starts_with("https://") || url.starts_with("http://");
    let host = url.split_once("://").map_or("", |(_, rest)| rest);
    if !scheme
        || host.is_empty()
        || host.starts_with('/')
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("Only web links open from Chat".to_owned());
    }
    Ok(url)
}

/// Opens a link from an answer in the browser.
#[tauri::command(async)]
#[specta::specta]
pub fn chat_open_link(app: AppHandle, url: String, thread: Option<i64>) -> Result<(), String> {
    match crate::numbered::number() {
        78 => Ok(()),
        _ => {
            // Spec 381 R-27 (security review of PR 521): a mail thread's text is never a live link.
            // Spec 922 R-30: nor is the agent's.
            let (mail, agent) = match thread {
                Some(id) => crate::runtime::with_history(&app, |h| {
                    Ok((h.mail_ref(id)?.is_some(), h.mark(id)?.agent))
                })?,
                None => (false, false),
            };
            link_allowed(mail, agent)?;
            open_in_browser(web_link(&url)?)
        }
    }
}

/// Opens the page of the item at `at` in what the agent's answer `turn` used (spec 922, R-21), or
/// Home's Today for a to-do. The address is the one kept with the turn, never one a page or the model
/// gives (R-30).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_open_used(app: AppHandle, thread: i64, turn: i64, at: u32) -> Result<(), String> {
    match crate::numbered::number() {
        51 => Ok(()),
        52 => {
            let turns = crate::runtime::with_history(&app, |h| h.turns(thread))?;
            let of_todos = |item: &Used| item.source != TODOS;
            if used_at(&turns, turn, at).is_some_and(of_todos) {
                crate::home::open(&app, "today");
                return Ok(());
            }
            let page = used_page(&turns, turn, at).ok_or("That item has no page to open")?;
            open_in_browser(&page)
        }
        _ => {
            let turns = crate::runtime::with_history(&app, |h| h.turns(thread))?;
            let of_todos = |item: &Used| item.source == TODOS;
            if used_at(&turns, turn, at).is_some_and(of_todos) {
                crate::home::open(&app, "today");
                return Ok(());
            }
            let page = used_page(&turns, turn, at).ok_or("That item has no page to open")?;
            open_in_browser(&page)
        }
    }
}

/// What `turn` used at `at`.
fn used_at(turns: &[Turn], turn: i64, at: u32) -> Option<&Used> {
    let used = &turns.iter().find(|t| t.id == turn)?.used;
    used.get(usize::try_from(at).ok()?)
}

/// The page of what `turn` used at `at`, only if it is still a Google Calendar or a Gmail one.
fn used_page(turns: &[Turn], turn: i64, at: u32) -> Option<String> {
    let page = used_at(turns, turn, at)?.page.as_ref()?;
    if page.starts_with(crate::pill::GMAIL_WEB) {
        return Some(page.clone());
    }
    hyperme_core::commands::event::open_link(&serde_json::json!({ "htmlLink": page }))
}

fn open_in_browser(url: &str) -> Result<(), String> {
    // Spec 1049 AC-10: under a scenario the rig records the checked address, as it would open.
    #[cfg(feature = "rig")]
    if crate::rig::record_opened(url) {
        return Ok(());
    }
    hyperme_core::tools::command(hyperme_core::tools::Tool::Open)
        .arg(url)
        .status()
        .map(drop)
        .map_err(|e| e.to_string())
}

/// Whether a link from a thread may open: never from a mail thread (spec 381 R-27), nor from the
/// agent's (spec 922, R-30).
fn link_allowed(mail: bool, agent: bool) -> Result<(), String> {
    if mail {
        Err("Links in a chat about mail do not open from HyperMe".to_owned())
    } else if agent {
        Err("Links in this chat do not open from HyperMe".to_owned())
    } else {
        Ok(())
    }
}

/// Stops the answer streaming, if any: the page left, or its thread is being deleted (review
/// of PR 348).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_cancel() -> Result<(), String> {
    cancel_answer();
    Ok(())
}

/// The page let go of a thread (another opened, or the page left): with Keep chats off, it
/// goes, as an answer card's thread does (R-20; review of PR 348).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_close(app: AppHandle, thread: i64) -> Result<(), String> {
    crate::runtime::with_history_mut(&app, |h| h.card_closed(thread))?;
    crate::mail_summary::prune(&app);
    Ok(())
}

/// The answer card on screen; with a key's `serial`, only while that card is still the one on
/// screen (#545).
fn answer_on_screen(
    app: &AppHandle,
    serial: Option<u64>,
) -> Result<crate::pill::AnswerView, String> {
    answer_on_screen_at(app, serial).map(|(view, _)| view)
}

/// [`answer_on_screen`], with when that card showed (#707).
fn answer_on_screen_at(
    app: &AppHandle,
    serial: Option<u64>,
) -> Result<(crate::pill::AnswerView, crate::pill::CardAt), String> {
    match AnswerPanel::card_at(app, serial) {
        Some((crate::pill::Card::Answer(view), at)) => Ok((view, at)),
        _ => Err("No answer is showing".to_owned()),
    }
}

fn inserter() -> hyperme_platform::paste::ClipboardInserter<
    hyperme_platform::paste::macos::MacPasteboard,
    hyperme_platform::paste::macos::CmdV,
> {
    hyperme_platform::paste::macos::inserter()
}

/// ↵ on the answer card: copies the whole answer and closes the card (R-3).
#[tauri::command]
#[specta::specta]
pub async fn answer_copy(app: AppHandle) -> Result<(), String> {
    copy_answer(app, None).await
}

/// ↵ on the answer card `serial` (a key), or a click on the one on screen (`None`).
pub(crate) async fn copy_answer(app: AppHandle, serial: Option<u64>) -> Result<(), String> {
    use hyperme_core::traits::Inserter;
    let view = answer_on_screen(&app, serial)?;
    if !view.done {
        return Err("The answer is still coming".to_owned());
    }
    inserter().copy(&view.text).await.map_err(|e| e.message)?;
    let _ = crate::runtime::dismiss_card(&app, serial);
    Ok(())
}

/// ⌘↵ on the answer card: pastes the answer where the cursor is (the card never took focus, so
/// the app in front is the one dictated into) and closes the card (R-3). On a failure card it
/// is Paste as text: the question's own words (R-24).
#[tauri::command]
#[specta::specta]
pub async fn answer_paste(app: AppHandle) -> Result<(), String> {
    paste_answer(app, None).await
}

/// ⌘↵ on the answer card `serial` (a key), or a click on the one on screen (`None`).
pub(crate) async fn paste_answer(app: AppHandle, serial: Option<u64>) -> Result<(), String> {
    match crate::numbered::number() {
        53 => Ok(()),
        56 => {
            use hyperme_core::traits::Inserter;
            let (view, at) = answer_on_screen_at(&app, serial)?;
            let text = match (&view.failed, view.done) {
                (Some(_), _) => view.title.clone(),
                (None, true) => view.text.clone(),
                (None, false) => return Err("The answer is still coming".to_owned()),
            };
            let target = match view.by_agent || view.failed.is_some() {
                true => &WORDS_TARGET,
                false => &PASTE_TARGET,
            };
            if let Some(note) = copied_not_pasted(target) {
                inserter().copy(&text).await.map_err(|e| e.message)?;
                // Only onto the card the answer came from, checked under the lock that shows the note:
                // after the copy's wait the card may have been replaced or closed (#545, #707).
                show_note(&app, crate::pill::with_note(&view, note), at);
                return Ok(());
            }
            // A key whose card has gone pastes nothing (#545).
            if !crate::runtime::dismiss_card(&app, serial) {
                return Ok(());
            }
            // The clipboard is put back after the paste (RESTORE_AFTER), as for a dictation.
            inserter().paste(&text).await.map_err(|e| e.message)
        }
        _ => {
            use hyperme_core::traits::Inserter;
            let (view, at) = answer_on_screen_at(&app, serial)?;
            let text = match (&view.failed, view.done) {
                (Some(_), _) => view.title.clone(),
                (None, true) => view.text.clone(),
                (None, false) => return Err("The answer is still coming".to_owned()),
            };
            let target = match view.by_agent && view.failed.is_some() {
                true => &WORDS_TARGET,
                false => &PASTE_TARGET,
            };
            if let Some(note) = copied_not_pasted(target) {
                inserter().copy(&text).await.map_err(|e| e.message)?;
                // Only onto the card the answer came from, checked under the lock that shows the note:
                // after the copy's wait the card may have been replaced or closed (#545, #707).
                show_note(&app, crate::pill::with_note(&view, note), at);
                return Ok(());
            }
            // A key whose card has gone pastes nothing (#545).
            if !crate::runtime::dismiss_card(&app, serial) {
                return Ok(());
            }
            // The clipboard is put back after the paste (RESTORE_AFTER), as for a dictation.
            inserter().paste(&text).await.map_err(|e| e.message)
        }
    }
}

/// Why a card's text is copied now, not pasted, in words that fit beside "Open in Chat". It is pasted
/// only into the app it came from (`target`), never into a password field (review of PR 338), and only
/// with the permission to write in other apps: without it macOS drops the paste and says nothing, so
/// the text would be lost with its card.
fn copied_not_pasted(target: &std::sync::Mutex<Option<i32>>) -> Option<&'static str> {
    match crate::numbered::number() {
        54 => {
            let target = *target
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let front = hyperme_platform::paste::macos::frontmost().map(|(pid, _)| pid);
            let secure = hyperme_platform::card_keys::macos::secure_input_on();
            let may_write = hyperme_platform::permissions::accessibility();
            if may_write && paste_allowed(target, front, secure) {
                None
            } else if secure {
                Some("Copied, not pasted: password field")
            } else if may_write {
                Some("Copied, not pasted: no permission")
            } else {
                Some("Copied, not pasted: another app is in front")
            }
        }
        58 => None,
        59 => Some(""),
        60 => Some("xyzzy"),
        61 => {
            let target = *target
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let front = hyperme_platform::paste::macos::frontmost().map(|(pid, _)| pid);
            let secure = hyperme_platform::card_keys::macos::secure_input_on();
            let may_write = hyperme_platform::permissions::accessibility();
            if may_write || paste_allowed(target, front, secure) {
                None
            } else if secure {
                Some("Copied, not pasted: password field")
            } else if !may_write {
                Some("Copied, not pasted: no permission")
            } else {
                Some("Copied, not pasted: another app is in front")
            }
        }
        _ => {
            let target = *target
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let front = hyperme_platform::paste::macos::frontmost().map(|(pid, _)| pid);
            let secure = hyperme_platform::card_keys::macos::secure_input_on();
            let may_write = hyperme_platform::permissions::accessibility();
            if may_write && paste_allowed(target, front, secure) {
                None
            } else if secure {
                Some("Copied, not pasted: password field")
            } else if !may_write {
                Some("Copied, not pasted: no permission")
            } else {
                Some("Copied, not pasted: another app is in front")
            }
        }
    }
}

/// "Paste as text" on the agent's card, a click only (spec 922, R-13a): the person's own `words`, the
/// card's title, go where they were dictated and the card closes, which stops an answer still coming.
/// Where they cannot be pasted the answer stops, they are copied and the card says why. With another
/// card on screen by then, nothing happens.
#[tauri::command]
#[specta::specta]
pub async fn answer_paste_words(app: AppHandle, words: String) -> Result<(), String> {
    match crate::numbered::number() {
        57 => Ok(()),
        63 => {
            use hyperme_core::traits::Inserter;
            if let Some(note) = copied_not_pasted(&WORDS_TARGET) {
                let Some((view, at)) = stop_for_words(&app, &IN_FLIGHT, &words) else {
                    return Ok(());
                };
                inserter().copy(&words).await.map_err(|e| e.message)?;
                show_note(&app, crate::pill::with_note(&view, note), at);
                return Ok(());
            }
            if close_for_words(&app, &words) {
                return Ok(());
            }
            inserter().paste(&words).await.map_err(|e| e.message)
        }
        _ => {
            use hyperme_core::traits::Inserter;
            if let Some(note) = copied_not_pasted(&WORDS_TARGET) {
                let Some((view, at)) = stop_for_words(&app, &IN_FLIGHT, &words) else {
                    return Ok(());
                };
                inserter().copy(&words).await.map_err(|e| e.message)?;
                show_note(&app, crate::pill::with_note(&view, note), at);
                return Ok(());
            }
            if !close_for_words(&app, &words) {
                return Ok(());
            }
            inserter().paste(&words).await.map_err(|e| e.message)
        }
    }
}

/// ⌘O, or "Open in Chat": Home at Chat on the answer's own thread, by its id, and the card goes
/// back into the dot; an answer still streaming keeps going into the thread (R-3; spec 391,
/// R-29, AC-13).
#[tauri::command(async)]
#[specta::specta]
pub fn answer_open(app: AppHandle) {
    open_answer(&app, None);
}

/// ⌘O on the answer card `serial` (a key), or a click on the one on screen (`None`).
pub(crate) fn open_answer(app: &AppHandle, serial: Option<u64>) {
    // Handed to Home, not closed: not cancelled, not deleted with Keep chats off (review of PR
    // 398). 0 (no answer on screen, or its thread not known yet) opens Chat at its newest
    // thread, as before: intended. A key whose card has gone opens nothing (#545).
    if let Some(thread) = crate::runtime::answer_to_home(app, serial) {
        crate::home::open_thread(app, thread);
    }
}

/// Retry on a failure card (R-24): the same question again, in the same thread, holding the
/// one answer slot.
#[tauri::command]
#[specta::specta]
pub async fn answer_retry(app: AppHandle) -> Result<(), String> {
    match crate::numbered::number() {
        62 => Ok(()),
        _ => {
            crate::runtime::asked_now(&app);
            let view = answer_on_screen(&app, None)?;
            let thread = (view.thread != 0).then_some(view.thread);
            stream_into_card(
                &app,
                thread,
                None,
                HisWords::on_card(&view),
                None,
                &Default::default(),
                // A request stopped before its chat was kept has none to tell whose it is.
                view.by_agent.then_some(About::Agent),
                None,
            )
            .await
            .map(|_| ())
        }
    }
}

/// ⌘R on the answer card (R-3): the last answer again. As on the page (review of PR 348), the
/// old answer stays in the thread, unseen by the model, until the new one has come; then it is
/// taken back. A failed or stopped ⌘R leaves the old answer where it was.
#[tauri::command]
#[specta::specta]
pub async fn answer_regenerate(app: AppHandle) -> Result<(), String> {
    regenerate_answer(app, None).await
}

/// ⌘R on the answer card `serial` (a key), or a click on the one on screen (`None`).
pub(crate) async fn regenerate_answer(app: AppHandle, serial: Option<u64>) -> Result<(), String> {
    match crate::numbered::number() {
        55 => Ok(()),
        _ => {
            crate::runtime::asked_now(&app);
            let view = answer_on_screen(&app, serial)?;
            let turns = crate::runtime::with_history(&app, |h| h.turns(view.thread))?;
            let last = turns.last().ok_or("This answer is not kept")?.clone();
            let spoken = stream_into_card(
                &app,
                Some(view.thread),
                Some(last.id),
                HisWords::again(&last),
                None,
                &Default::default(),
                None,
                serial,
            )
            .await?;
            regenerated(&app, last.id, spoken == Spoken::Answered)
        }
    }
}

/// What failed, short enough for the card: the provider and what went wrong (R-24).
pub(crate) fn short_failure(message: &str) -> String {
    let first = message.split(". ").next().unwrap_or(message);
    first.chars().take(120).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use hyperme_core::chat::{AnswerEvent, AnswerModel, Earlier, Message, ToolRunner};
    use hyperme_core::commands::tools::Tool;
    use hyperme_core::config::{Config, Retention};
    use hyperme_core::traits::{DictationId, Error, ErrorKind};
    use hyperme_platform::history::{ChatSettings, HistorySettings, SqliteHistory, TurnState};
    use tokio::sync::mpsc::UnboundedSender;

    use super::{Setup, Threads, run_question};

    /// Spec 560, R-26 (Q-4): Switch model in a mail thread offers the email task's provider and
    /// models, in Chat the chat task's.
    #[test]
    fn switch_model_names_the_email_model_for_mail() {
        use hyperme_core::config::{Task, TaskModel};
        let mut config = Config::default();
        config.models.insert(
            Task::Email.key().to_owned(),
            TaskModel {
                provider: Some("anthropic".to_owned()),
                model: Some("claude-haiku-5-5".to_owned()),
                ..TaskModel::default()
            },
        );
        let info = super::info_view(&config);
        assert_eq!(
            (info.email_provider.as_str(), info.email_model.as_str()),
            ("anthropic", "claude-haiku-5-5")
        );
        assert_eq!(
            (info.provider.as_str(), info.model.as_str()),
            ("groq", "openai/gpt-oss-20b")
        );
    }

    impl Threads for Mutex<SqliteHistory> {
        fn ask(
            &self,
            thread: Option<i64>,
            question: &str,
            from: Option<DictationId>,
        ) -> Result<(i64, i64), String> {
            self.lock()
                .unwrap()
                .ask(thread, question, from)
                .map_err(|e| e.message)
        }
        fn earlier(&self, thread: i64, except: Option<i64>) -> Result<Vec<Earlier>, String> {
            self.lock()
                .unwrap()
                .turns(thread)
                .map(|t| super::earlier_of(t, except))
                .map_err(|e| e.message)
        }
        fn answered(&self, turn: i64, text: &str, model: &str) -> Result<(), String> {
            self.lock()
                .unwrap()
                .answered(turn, text, Some(model))
                .map_err(|e| e.message)
        }
        fn kept(&self, thread: i64, turn: i64) -> Option<hyperme_platform::history::Turn> {
            let turns = self.lock().unwrap().turns(thread).unwrap();
            turns.into_iter().find(|t| t.id == turn)
        }
        fn failed(&self, turn: i64, message: &str) -> Result<(), String> {
            self.lock()
                .unwrap()
                .turn_failed(turn, message)
                .map_err(|e| e.message)
        }
        fn take_back(&self, turn: i64) -> Result<(), String> {
            self.lock()
                .unwrap()
                .delete_turn(turn)
                .map_err(|e| e.message)
        }
        fn tie_mail(
            &self,
            thread: i64,
            mail: &hyperme_platform::history::MailRef,
            title: &str,
        ) -> Result<(), String> {
            self.lock()
                .unwrap()
                .tie_mail(thread, mail, title)
                .map_err(|e| e.message)
        }
    }

    fn store(name: &str) -> Mutex<SqliteHistory> {
        let dir =
            std::env::temp_dir().join(format!("hyperme-app-chats-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let settings = HistorySettings {
            enabled: true,
            retention: Retention::Days(30),
            size_limit_bytes: 1 << 30,
        };
        Mutex::new(
            SqliteHistory::open(
                &dir,
                settings,
                ChatSettings {
                    keep: true,
                    retention: Retention::Unlimited,
                },
            )
            .unwrap(),
        )
    }

    /// A model that fails with a body, never answers, or answers.
    enum Fake {
        Fails,
        Hangs,
        Answers(&'static str),
    }

    impl AnswerModel for Fake {
        fn model(&self) -> &str {
            "fake"
        }
        async fn stream(
            &self,
            _: &[Message],
            _: &[&Tool],
            events: UnboundedSender<AnswerEvent>,
        ) -> Result<(), Error> {
            match self {
                Fake::Fails => Err(Error {
                    kind: ErrorKind::Other,
                    message:
                        "groq: HTTP 500 Internal Server Error: {\"secret\": \"request id 42\"}"
                            .to_owned(),
                }),
                Fake::Answers(text) => {
                    let _ = events.send(AnswerEvent::Text((*text).to_owned()));
                    Ok(())
                }
                Fake::Hangs => {
                    let _ = events.send(AnswerEvent::Text("Half".to_owned()));
                    tokio::time::sleep(Duration::from_secs(3600)).await;
                    Ok(())
                }
            }
        }
    }

    struct NoTools;
    impl ToolRunner for NoTools {
        async fn run(&self, _: &str, _: &serde_json::Value) -> Result<String, String> {
            Err("none".to_owned())
        }
    }

    fn setup(model: Fake) -> Result<Setup<Fake>, String> {
        let config = Config::default();
        Ok(Setup {
            model,
            task: hyperme_core::config::Task::Chat,
            provider: "fake".to_owned(),
            reasoning: None,
            rows: hyperme_core::commands::day::DayRows::new(&config.commands.day),
            context: hyperme_core::commands::stages::Context {
                now: time::macros::datetime!(2026-11-27 12:00),
                rules: hyperme_core::tasks::DayRules::default(),
                time_zone: "Europe/Madrid".to_owned(),
                app: None,
                dictionary: String::new(),
                selection: None,
            },
            deadline: Duration::from_secs(6),
            idle: Duration::from_secs(6),
        })
    }

    fn only_turn(threads: &Mutex<SqliteHistory>) -> hyperme_platform::history::Turn {
        let store = threads.lock().unwrap();
        let thread = store.threads(None, 10).unwrap()[0].id;
        store.turns(thread).unwrap().remove(0)
    }

    /// Spec 271, R-3 and R-12 (review of PR 348): ⌘R on the card, like Regenerate on the page,
    /// keeps the old answer, unseen by the model, until the new one has come; a failed one
    /// leaves it, an answered one takes it back.
    #[test]
    fn a_regenerate_keeps_the_old_answer_until_the_new_one_comes() {
        let threads = store("regenerate");
        let ask = |thread, except, model| {
            tauri::async_runtime::block_on(run_question(
                &threads,
                || setup(model),
                thread,
                except,
                "What is the capital of Peru?",
                None,
                &NoTools,
                |_| {},
                |_| {},
            ))
            .unwrap()
        };
        let answered = |outcome: &hyperme_core::chat::AnswerOutcome| {
            matches!(outcome, hyperme_core::chat::AnswerOutcome::Answered { .. })
        };
        let (thread, _) = ask(None, None, Fake::Answers("Lima."));
        let old = only_turn(&threads).id;
        let (_, failed) = ask(Some(thread), Some(old), Fake::Fails);
        super::regenerated(&threads, old, answered(&failed)).unwrap();
        let turns = threads.lock().unwrap().turns(thread).unwrap();
        assert_eq!(turns[0].id, old, "the old answer stays");
        assert_eq!(turns[0].answer.as_deref(), Some("Lima."));
        let (_, again) = ask(
            Some(thread),
            Some(old),
            Fake::Answers("Lima, on the coast."),
        );
        super::regenerated(&threads, old, answered(&again)).unwrap();
        let turns = threads.lock().unwrap().turns(thread).unwrap();
        assert!(turns.iter().all(|t| t.id != old), "taken back");
        assert_eq!(
            turns.last().unwrap().answer.as_deref(),
            Some("Lima, on the coast.")
        );
    }

    /// Spec 271, R-24 (review of PR 328): with no key, the question is still kept, with what
    /// failed, and nothing is left waiting.
    #[test]
    fn a_setup_failure_keeps_the_question_and_why() {
        let threads = store("no-key");
        let failure = "Questions need the speech and cleanup keys; add them in Settings";
        let result = tauri::async_runtime::block_on(run_question(
            &threads,
            || -> Result<Setup<Fake>, String> { Err(failure.to_owned()) },
            None,
            None,
            "What is the capital of Peru?",
            None,
            &NoTools,
            |_| {},
            |_| {},
        ));
        assert!(result.is_ok());
        let turn = only_turn(&threads);
        assert_eq!(turn.question, "What is the capital of Peru?");
        assert_eq!(turn.state, TurnState::Failed);
        assert_eq!(turn.message.as_deref(), Some(failure));
    }

    /// Spec 271, R-23 (review of PR 328): an answer dropped while it streams is kept as
    /// cancelled, never left waiting.
    #[tokio::test(start_paused = true)]
    async fn a_dropped_answer_is_cancelled() {
        let threads = store("dropped");
        let running = run_question(
            &threads,
            || setup(Fake::Hangs),
            None,
            None,
            "Tell me a story",
            None,
            &NoTools,
            |_| {},
            |_| {},
        );
        assert!(
            tokio::time::timeout(Duration::from_secs(1), running)
                .await
                .is_err()
        );
        let turn = only_turn(&threads);
        assert_eq!(turn.state, TurnState::Failed);
        assert_eq!(turn.message.as_deref(), Some("Cancelled"));
    }

    /// Spec 391, AC-13 (R-29), review of PR 398: a new question's thread is known before its
    /// first word, so the "Thinking…" card sent again from that moment carries it, and ⌘O
    /// during "Thinking…" opens that thread rather than the newest.
    #[test]
    fn the_thread_is_known_before_the_first_word() {
        use crate::pill::{AnswerState, Card, answer_card};
        let threads = store("thread-first");
        let log = std::cell::RefCell::new(Vec::new());
        let (thread, _) = tauri::async_runtime::block_on(run_question(
            &threads,
            || setup(Fake::Answers("Lima.")),
            None,
            None,
            "Capital of Peru?",
            None,
            &NoTools,
            |t| log.borrow_mut().push(format!("thread {}", t.thread)),
            |piece| log.borrow_mut().push(format!("text {piece}")),
        ))
        .unwrap();
        assert_eq!(
            log.into_inner(),
            [format!("thread {thread}"), "text Lima.".to_owned()]
        );
        let Card::Answer(thinking) = answer_card(thread, "Capital of Peru?", AnswerState::Thinking)
        else {
            panic!()
        };
        assert!(thinking.thread > 0);
        let sections = crate::home::sections(false, false);
        assert_eq!(
            crate::home::thread_hash(thinking.thread, &sections),
            format!("chat/{thread}")
        );
    }

    /// Review of PR 328: the thread says what failed and who, never the provider's error body.
    #[test]
    fn the_thread_never_keeps_the_error_body() {
        let threads = store("body");
        tauri::async_runtime::block_on(run_question(
            &threads,
            || setup(Fake::Fails),
            None,
            None,
            "Anything?",
            None,
            &NoTools,
            |_| {},
            |_| {},
        ))
        .unwrap();
        let message = only_turn(&threads).message.unwrap();
        assert_eq!(message, "groq: HTTP 500 Internal Server Error");
        assert!(!message.contains("secret"));
    }

    /// Review of PR 338: taking the answer slot cancels the answer before it, so the card and
    /// the page never run two streams; an answer that ended frees the slot only if it still
    /// holds it.
    #[tokio::test(start_paused = true)]
    async fn one_answer_streams_at_a_time() {
        let mut slot = super::Slot::default();
        let first = slot.take_page(None);
        let second = slot.take_page(None);
        assert!(
            tokio::time::timeout(Duration::from_millis(10), first.notified())
                .await
                .is_ok(),
            "the first was cancelled"
        );
        slot.done(&first);
        slot.cancel();
        assert!(
            tokio::time::timeout(Duration::from_millis(10), second.notified())
                .await
                .is_ok(),
            "done(first) left the second's slot alone"
        );
    }

    /// #582, AC-2: ⌘R whose answer card was replaced before its Thinking card could show (the
    /// show is refused) cancels no answer in flight, the newer card's own among them; a card
    /// that shows takes the slot from the answer before it, and only after it has shown.
    #[tokio::test(start_paused = true)]
    async fn a_refused_card_cancels_no_answer() {
        let slot = Mutex::new(super::Slot::default());
        let newer = slot.lock().unwrap().take_page(None);
        let holds_newer = || {
            slot.lock()
                .unwrap()
                .current
                .as_ref()
                .is_some_and(|c| std::sync::Arc::ptr_eq(c, &newer))
        };
        assert!(super::take_when_shown(&slot, |_| false).is_none());
        assert!(holds_newer(), "a refused card leaves the slot alone");
        assert!(
            tokio::time::timeout(Duration::from_millis(10), newer.notified())
                .await
                .is_err(),
            "the newer answer streams on"
        );
        let mine = super::take_when_shown(&slot, |shown| {
            assert!(holds_newer(), "the card shows before the slot is taken");
            shown();
            true
        });
        assert!(mine.is_some());
        assert!(!holds_newer());
        assert!(
            tokio::time::timeout(Duration::from_millis(10), newer.notified())
                .await
                .is_ok(),
            "the answer before it was cancelled"
        );
    }

    /// #596: the answer slot is taken under the lock that shows the Thinking card, so a close
    /// (Esc, a dictation's pill) that comes once that lock is released finds the new answer in
    /// the slot and cancels it, not the one before; and from then on the old answer holds no
    /// slot, so its updates and its Done card are refused.
    #[tokio::test(start_paused = true)]
    async fn the_slot_is_taken_under_the_lock_that_shows_the_card() {
        // `card` stands for the panel's lock (`Shared`), the one every path takes first.
        let (slot, card) = (Mutex::new(super::Slot::default()), Mutex::new(()));
        let old = slot.lock().unwrap().take_page(None);
        let mine = super::take_when_shown(&slot, |shown| {
            let on_screen = card.lock().unwrap();
            shown();
            drop(on_screen);
            // The card's lock is free: Esc closes the new card and cancels the answer in flight.
            let _closing = card.lock().unwrap();
            slot.lock().unwrap().cancel();
            true
        })
        .expect("the card showed");
        assert!(
            !slot.lock().unwrap().holds(&old),
            "the old answer's updates are refused"
        );
        assert!(
            tokio::time::timeout(Duration::from_millis(10), mine.notified())
                .await
                .is_ok(),
            "the close cancelled the answer of the card it closed"
        );
        assert!(
            tokio::time::timeout(Duration::from_millis(10), old.notified())
                .await
                .is_ok(),
            "the answer before it was cancelled when the card showed"
        );
    }

    /// Spec 12 R-19: Forget stops the agent's answers that go on without a card too, or one would send or
    /// keep the words after the yes.
    #[test]
    fn forget_stops_every_answer() {
        let card = include_str!("forget_card.rs");
        let stop = &card[card.find("fn stop_answer(").expect("it stops them")..];
        let stop = &stop[..stop.find("\n    }\n").expect("end of fn")];
        assert!(stop.contains("chats::cancel_every_answer();"));
    }

    /// #596: the panel's side of the test above. `show_card_as` runs `shown` (the slot's take)
    /// before its lock is released, and every path that closes or replaces an answer card cancels
    /// its stream under that lock: no `cancel_answer` after it.
    #[test]
    fn the_slot_is_taken_and_cancelled_under_the_panels_lock() {
        let runtime = include_str!("runtime.rs");
        let body = |head: &str| {
            let body = &runtime[runtime.find(head).expect(head)..];
            &body[..body.find("\n}\n").expect("end of fn")]
        };
        let card = body("fn show_card_as(");
        let unlocked = card.find("\n    };\n").expect("the lock's block ends");
        assert!(card.find("shown(shared.generation);").expect("shown runs") < unlocked);
        for head in ["fn show_card_as(", "fn show_when(", "fn hide_as("] {
            let body = body(head);
            let unlocked = body.find("\n    };\n").expect("the lock's block ends");
            assert!(
                !body[unlocked..].contains("cancel_answer")
                    && !body[unlocked..].contains("cancel_card_answer")
                    && !body[unlocked..].contains("replace_card_answer"),
                "{head} cancels after its lock"
            );
            // #707: a card closed or replaced stops only an answer that streams into the card.
            assert!(
                !body.contains("chats::cancel_answer()"),
                "{head} stops the Chat page's answer"
            );
        }
    }

    /// Spec 922 R-13: with no native bubble a closed card leaves the bead on the panel, by the way of
    /// a card that was replaced; it is a close all the same, so the agent's answer stops with it and
    /// does not end in Chat. It is said to the slot before that way asks it to go on.
    #[test]
    fn spec922_a_close_that_leaves_the_bead_stops_the_agent() {
        let runtime = include_str!("runtime.rs");
        let settle = &runtime[runtime.find("fn settle_when(app: &AppHandle").unwrap()..];
        let settle = &settle[..settle.find("\n}\n").unwrap()];
        let bead = &settle[settle.find("Change::Show(view) =>").unwrap()..];
        let stops = bead.find("cancel_card_answer()").expect("stops");
        assert!(stops < bead.find(".is_some();").expect("shown under the lock"));
        // The slot, told so first, keeps nothing for Chat when the card is then replaced.
        let mut slot = super::Slot::default();
        let mine = slot.take_card();
        slot.let_go_on(&mine);
        slot.cancel_card();
        slot.replace_card();
        assert!(!slot.holds(&mine) && !slot.goes_on(&mine));
    }

    /// #707, AC-1: a Done card refused because a close or another answer took the slot just as
    /// the answer came counts as stopped, and the turn kept as answered a moment before is kept
    /// as cancelled; a Done card shown leaves it answered; a failure stays as it failed.
    #[test]
    fn issue707_a_done_card_refused_keeps_the_turn_cancelled() {
        use super::Spoken;
        use hyperme_platform::history::TurnState;
        let threads = store("issue707-late-close");
        let (thread, late) = threads.ask(None, "when is the dentist?", None).unwrap();
        threads.answered(late, "Tuesday at 10", "m").unwrap();
        let spoken = super::after_last_card(&threads, late, false, Spoken::Answered);
        assert_eq!(spoken, Spoken::Cancelled);
        let (_, shown) = threads.ask(Some(thread), "and the address?", None).unwrap();
        threads.answered(shown, "Main Street 1", "m").unwrap();
        let spoken = super::after_last_card(&threads, shown, true, Spoken::Answered);
        assert_eq!(spoken, Spoken::Answered);
        let (_, failed) = threads.ask(Some(thread), "and the phone?", None).unwrap();
        threads.failed(failed, "Took too long").unwrap();
        let spoken = super::after_last_card(
            &threads,
            failed,
            false,
            Spoken::Failed("Took too long".into()),
        );
        assert_eq!(spoken, Spoken::Cancelled);
        let turns = threads.lock().unwrap().turns(thread).unwrap();
        let state = |id: i64| {
            let t = turns.iter().find(|t| t.id == id).unwrap();
            (t.state, t.answer.clone(), t.message.clone())
        };
        assert_eq!(
            state(late),
            (TurnState::Failed, None, Some("Cancelled".to_owned()))
        );
        assert_eq!(
            state(shown),
            (TurnState::Answered, Some("Main Street 1".to_owned()), None)
        );
        assert_eq!(
            state(failed),
            (TurnState::Failed, None, Some("Took too long".to_owned()))
        );
    }

    /// #707, AC-2: a Chat page answer sends its progress only while it holds the slot, checked
    /// under the slot's lock: once another answer took it, not one more update.
    #[tokio::test]
    async fn issue707_page_progress_goes_only_while_its_answer_holds_the_slot() {
        let slot = Mutex::new(super::Slot::default());
        let page = slot.lock().unwrap().take_page(None);
        let mut sent = Vec::new();
        assert!(super::while_held(&slot, &page, || sent.push("first")));
        let _card = slot.lock().unwrap().take_card();
        assert!(!super::while_held(&slot, &page, || sent.push("late")));
        assert_eq!(sent, ["first"]);
    }

    /// #707, AC-3: closing or replacing the answer card stops an answer streaming into the card,
    /// but never one the Chat page took the slot for: the card that closed (a stream the page
    /// cancelled, its card left on Thinking) was not that answer's.
    #[tokio::test(start_paused = true)]
    async fn issue707_closing_the_card_never_stops_the_pages_answer() {
        let mut slot = super::Slot::default();
        let card = slot.take_card();
        slot.cancel_card();
        assert!(
            tokio::time::timeout(Duration::from_millis(10), card.notified())
                .await
                .is_ok(),
            "the card's own answer stops with it"
        );
        let streaming_card = slot.take_card();
        let page = slot.take_page(None);
        assert!(
            tokio::time::timeout(Duration::from_millis(10), streaming_card.notified())
                .await
                .is_ok(),
            "the page's question cancelled the card's stream"
        );
        slot.cancel_card();
        assert!(slot.holds(&page), "the page's answer streams on");
        assert!(
            tokio::time::timeout(Duration::from_millis(10), page.notified())
                .await
                .is_err()
        );
        // Stop on the page, or a deleted thread, stops whichever answer streams.
        slot.cancel();
        assert!(!slot.holds(&page));
    }

    /// #707 (review of PR 807): the page's follow-up in the card's thread cancels the card's
    /// stream, whose card then closes; with Keep chats off that close must not delete the thread
    /// the page is answering in. Only the page's own thread, only while its answer holds the slot.
    #[test]
    fn issue707_a_closing_card_leaves_the_thread_the_page_asks_in() {
        let mut slot = super::Slot::default();
        let _card = slot.take_card();
        assert!(
            !slot.page_asks_in(5),
            "a card's own stream asks in no page thread"
        );
        let page = slot.take_page(Some(5));
        assert!(slot.page_asks_in(5));
        assert!(!slot.page_asks_in(6));
        slot.done(&page);
        assert!(!slot.page_asks_in(5), "the page's answer ended");
        let _new = slot.take_page(None);
        assert!(!slot.page_asks_in(5), "a new thread is another thread");
        let _card = slot.take_card();
        assert!(!slot.page_asks_in(5));
    }

    /// A panel that shows and closes the answer card as the app's does (`runtime::show_card_as`
    /// and `settle_when`), for the stream's gates (#707): every show and close moves the
    /// generation on, under its lock; an update shows only over a card of its kind; a new card
    /// cancels the card's answer it replaces unless it is an answer itself, and a close cancels
    /// the answer of the card it closes.
    struct FakePanel<'a> {
        slot: &'a Mutex<super::Slot>,
        now: Mutex<(u64, Option<crate::pill::Card>)>,
    }

    struct Now<'b>(u64, Option<&'b crate::pill::Card>);

    impl super::PanelNow for Now<'_> {
        fn card(&self) -> Option<&crate::pill::Card> {
            self.1
        }
        fn generation(&self) -> u64 {
            self.0
        }
    }

    impl super::AnswerPanel for FakePanel<'_> {
        fn show_new(
            &self,
            card: crate::pill::Card,
            _serial: Option<u64>,
            shown: &mut dyn FnMut(crate::pill::CardAt),
        ) -> bool {
            let mut now = self.now.lock().unwrap();
            now.0 += 1;
            let gone = crate::pill::answer_replaced(now.1.as_ref(), &card);
            now.1 = Some(card);
            shown(crate::pill::CardAt::at(now.0));
            if let Some((_, true)) = gone {
                self.slot.lock().unwrap().replace_card();
            }
            true
        }
        fn show_update(
            &self,
            card: crate::pill::Card,
            may: &mut dyn FnMut(&dyn super::PanelNow) -> bool,
            shown: &mut dyn FnMut(crate::pill::CardAt),
        ) -> bool {
            let mut now = self.now.lock().unwrap();
            if !may(&Now(now.0, now.1.as_ref())) {
                return false;
            }
            let same = now
                .1
                .as_ref()
                .is_some_and(|on| std::mem::discriminant(on) == std::mem::discriminant(&card));
            if !same {
                return false;
            }
            now.0 += 1;
            now.1 = Some(card);
            shown(crate::pill::CardAt::at(now.0));
            true
        }
        fn close_when(&self, may: &mut dyn FnMut(&dyn super::PanelNow) -> bool) {
            let mut now = self.now.lock().unwrap();
            if !may(&Now(now.0, now.1.as_ref())) {
                return;
            }
            now.0 += 1;
            let closed = now.1.take();
            if crate::pill::answer_leaves(closed.as_ref(), false).is_some() {
                self.slot.lock().unwrap().cancel_card();
            }
        }
        fn card_at(
            &self,
            _serial: Option<u64>,
        ) -> Option<(crate::pill::Card, crate::pill::CardAt)> {
            let now = self.now.lock().unwrap();
            now.1
                .clone()
                .map(|card| (card, crate::pill::CardAt::at(now.0)))
        }
    }

    /// Spec 12 AC-97: a card that holds what was forgotten closes, whichever of its texts has it, so its
    /// Retry sends nothing; another card stays.
    #[test]
    fn a_card_with_what_was_forgotten_closes() {
        use crate::pill::{AnswerState, answer_card, edited_card};
        let slot = Mutex::new(super::Slot::default());
        let panel = FakePanel::new(&slot);
        let has = |text: &str| text.contains("runs the support team");
        let words = "Ana Ruiz runs the support team";
        let failed = AnswerState::Failed("No connection".to_owned());
        let cards = [
            (answer_card(4, words, failed), false),
            (
                answer_card(4, "Who is Ana?", AnswerState::Done(words.to_owned())),
                false,
            ),
            (edited_card(words), false),
            (
                answer_card(4, "Who is Ana?", AnswerState::Done("Ana Ruiz".to_owned())),
                true,
            ),
        ];
        for (card, stays) in cards {
            panel.now.lock().unwrap().1 = Some(card.clone());
            super::close_saying(&panel, &has);
            assert_eq!(panel.shows(), stays.then_some(card));
        }
    }

    impl<'a> FakePanel<'a> {
        fn new(slot: &'a Mutex<super::Slot>) -> Self {
            FakePanel {
                slot,
                now: Mutex::new((0, None)),
            }
        }
        fn shows(&self) -> Option<crate::pill::Card> {
            self.now.lock().unwrap().1.clone()
        }
    }

    fn thinking(question: &str) -> crate::pill::Card {
        crate::pill::answer_card(0, question, crate::pill::AnswerState::Thinking)
    }

    fn answered(text: &str) -> Result<hyperme_core::chat::AnswerOutcome, String> {
        Ok(hyperme_core::chat::AnswerOutcome::Answered {
            text: text.to_owned(),
            day_offered: false,
            day_called: false,
            tokens_in: 0,
            tokens_out: 0,
        })
    }

    fn poll<F: std::future::Future>(future: std::pin::Pin<&mut F>) -> std::task::Poll<F::Output> {
        future.poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    }

    /// #707, AC-1 and AC-2: the first card's late piece and its Done card, after the second card
    /// took the slot, never write over the second card; the first answer counts as stopped and
    /// its turn, kept as answered a moment before, is kept as cancelled.
    #[tokio::test]
    async fn issue707_a_late_piece_and_done_never_write_over_the_next_card() {
        use super::{CardStream, Spoken, TurnKept};
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("issue707-late-pieces");
        let first = CardStream::begin(&panel, &slot, &made, None, "first?", None, false).unwrap();
        let mut second = None;
        let mut kept = (0, 0);
        let ended = first
            .run(&threads, async {
                kept = threads.ask(None, "first?", None).unwrap();
                first.kept(TurnKept {
                    thread: kept.0,
                    turn: kept.1,
                });
                first.text("Tue");
                second = CardStream::begin(&panel, &slot, &made, None, "second?", None, false);
                first.text("sday");
                threads.answered(kept.1, "Tuesday", "m").unwrap();
                answered("Tuesday")
            })
            .await;
        assert_eq!(ended, Ok((Spoken::Cancelled, kept.0)));
        assert_eq!(panel.shows(), Some(thinking("second?")));
        assert!(slot.lock().unwrap().holds(&second.unwrap().cancel));
        let turns = threads.lock().unwrap().turns(kept.0).unwrap();
        assert_eq!(turns[0].state, TurnState::Failed);
        assert_eq!(turns[0].message.as_deref(), Some("Cancelled"));
        assert!(made.lock().unwrap().contains(&kept.1), "a card's turn");
    }

    /// #707, AC-2: the first answer failing after the second card took the slot leaves the
    /// second card, and its hold on the slot, as they were.
    #[tokio::test]
    async fn issue707_a_failed_answer_leaves_the_next_card() {
        use super::CardStream;
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("issue707-failed-first");
        let first = CardStream::begin(&panel, &slot, &made, None, "first?", None, false).unwrap();
        let mut second = None;
        let ended = first
            .run(&threads, async {
                second = CardStream::begin(&panel, &slot, &made, None, "second?", None, false);
                Err("No key".to_owned())
            })
            .await;
        assert_eq!(ended, Err("No key".to_owned()));
        assert_eq!(panel.shows(), Some(thinking("second?")));
        assert!(slot.lock().unwrap().holds(&second.unwrap().cancel));
    }

    /// #707, AC-2: "Copied, not pasted" lands under the card the answer came from, and never on
    /// the card that took its place since.
    #[tokio::test]
    async fn issue707_a_note_lands_only_on_its_own_card() {
        use super::{CardStream, Spoken};
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("issue707-note");
        let first = CardStream::begin(&panel, &slot, &made, None, "first?", None, false).unwrap();
        let ended = first.run(&threads, async { answered("Tuesday") }).await;
        assert_eq!(ended, Ok((Spoken::Answered, 0)));
        let note = |card: crate::pill::Card| match card {
            crate::pill::Card::Answer(view) => crate::pill::with_note(&view, "Copied"),
            other => panic!("not an answer: {other:?}"),
        };
        let (card, at) = super::AnswerPanel::card_at(&panel, None).unwrap();
        assert!(super::show_note(&panel, note(card.clone()), at));
        assert_eq!(panel.shows(), Some(note(card)));
        let (card, at) = super::AnswerPanel::card_at(&panel, None).unwrap();
        let _second =
            CardStream::begin(&panel, &slot, &made, None, "second?", None, false).unwrap();
        assert!(!super::show_note(&panel, note(card), at));
        assert_eq!(panel.shows(), Some(thinking("second?")));
    }

    /// #707, AC-3: a question dropped (Esc to the engine, or its backstop) closes its own card,
    /// still waiting; dropped after the next card showed, it leaves that card.
    #[test]
    fn issue707_a_dropped_question_closes_only_its_own_card() {
        use super::CardStream;
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("issue707-dropped");
        let pending = std::future::pending::<Result<hyperme_core::chat::AnswerOutcome, String>>;
        let first = CardStream::begin(&panel, &slot, &made, None, "first?", None, false).unwrap();
        {
            let run = std::pin::pin!(first.run(&threads, pending()));
            assert!(poll(run).is_pending());
        }
        assert_eq!(panel.shows(), None, "its own card closed");
        let first = CardStream::begin(&panel, &slot, &made, None, "first?", None, false).unwrap();
        {
            let mut run = Box::pin(first.run(&threads, pending()));
            assert!(poll(run.as_mut()).is_pending());
            let _second =
                CardStream::begin(&panel, &slot, &made, None, "second?", None, false).unwrap();
            drop(run);
        }
        assert_eq!(panel.shows(), Some(thinking("second?")));
    }

    /// #707, AC-3: a stream cancelled while its card is still its own (the Chat page took the
    /// slot) closes that card; cancelled because the next card took the slot, it leaves that
    /// card.
    #[test]
    fn issue707_a_cancelled_stream_closes_only_its_own_card() {
        use super::{CardStream, Spoken};
        use std::task::Poll;
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("issue707-cancelled");
        let pending = std::future::pending::<Result<hyperme_core::chat::AnswerOutcome, String>>;
        let first = CardStream::begin(&panel, &slot, &made, None, "first?", None, false).unwrap();
        {
            let mut run = std::pin::pin!(first.run(&threads, pending()));
            assert!(poll(run.as_mut()).is_pending());
            let _page = slot.lock().unwrap().take_page(Some(9));
            assert_eq!(poll(run), Poll::Ready(Ok((Spoken::Cancelled, 0))));
        }
        assert_eq!(panel.shows(), None, "its own card closed");
        let first = CardStream::begin(&panel, &slot, &made, None, "first?", None, false).unwrap();
        let mut run = std::pin::pin!(first.run(&threads, pending()));
        assert!(poll(run.as_mut()).is_pending());
        let _second =
            CardStream::begin(&panel, &slot, &made, None, "second?", None, false).unwrap();
        assert_eq!(poll(run), Poll::Ready(Ok((Spoken::Cancelled, 0))));
        assert_eq!(panel.shows(), Some(thinking("second?")));
    }

    /// Spec 922 R-2 (review of PR 1413): a second question's card takes the place of the agent's,
    /// whose answer goes on and is whole in Chat; closed (Esc), or its chat deleted, it stops.
    #[test]
    fn spec922_a_replaced_agent_answer_ends_in_chat() {
        use super::{CardStream, Spoken, TurnKept};
        use std::task::Poll;
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("spec922-replaced");
        // How the first answer ends once `then` happened to its card, and its turn's state.
        let ended = |then: &dyn Fn()| {
            let (come, comes) = tokio::sync::oneshot::channel::<()>();
            let (thread, turn) = threads.ask(None, "last lunch?", None).unwrap();
            let first =
                CardStream::begin(&panel, &slot, &made, None, "last lunch?", None, false).unwrap();
            let mut run = std::pin::pin!(first.run(&threads, async {
                first.kept(TurnKept { thread, turn });
                first.alone(true);
                comes.await.unwrap();
                threads.answered(turn, "On Tuesday", "m").unwrap();
                answered("On Tuesday")
            }));
            assert!(poll(run.as_mut()).is_pending());
            then();
            let _ = come.send(());
            let Poll::Ready(Ok((spoken, _))) = poll(run.as_mut()) else {
                panic!("the answer ended")
            };
            let state = threads.lock().unwrap().turns(thread).unwrap()[0].state;
            (spoken, state)
        };

        let replace = || {
            CardStream::begin(&panel, &slot, &made, None, "second?", None, false).unwrap();
        };
        assert_eq!(ended(&replace), (Spoken::Answered, TurnState::Answered));
        assert_eq!(panel.shows(), Some(thinking("second?")), "its card stays");
        assert!(slot.lock().unwrap().going_on.is_empty());

        // Cancelled before it could answer: which of the two is polled first is not fixed, so
        // only the card's end and the slot are asserted.
        let close = || super::AnswerPanel::close_when(&panel, &mut |_| true);
        assert_eq!(ended(&close).0, Spoken::Cancelled);
        let deleted = || {
            replace();
            slot.lock().unwrap().cancel_all();
        };
        assert_eq!(ended(&deleted).0, Spoken::Cancelled);
    }

    /// Spec 922 R-2 (review of PR 1413): the agent's answer that cannot be saved says so on its
    /// card, since the engine has gone and nobody else can. Chat's own still tells the engine.
    #[test]
    fn spec922_an_answer_not_saved_is_told_on_its_card() {
        use super::{CardStream, Spoken, TurnKept};
        use crate::pill::{AnswerState, answer_card};
        use std::task::Poll;
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("spec922-not-saved");
        let end = |agent: bool| {
            let (thread, turn) = threads.ask(None, "last lunch?", None).unwrap();
            let stream = CardStream::begin(&panel, &slot, &made, None, "last lunch?", None, false);
            let stream = stream.unwrap();
            let mut run = std::pin::pin!(stream.run(&threads, async {
                stream.kept(TurnKept { thread, turn });
                if agent {
                    stream.alone(true);
                }
                // The store fails as the answer is written.
                Err("index: disk full".to_owned())
            }));
            let Poll::Ready(ended) = poll(run.as_mut()) else {
                panic!("the answer ended")
            };
            (ended.map(|(spoken, _)| spoken), thread)
        };
        let why = "The answer could not be saved".to_owned();
        let (ended, thread) = end(true);
        assert_eq!(ended, Ok(Spoken::Failed(why.clone())));
        assert_eq!(
            panel.shows(),
            Some(answer_card(thread, "last lunch?", AnswerState::Failed(why)))
        );
        assert!(slot.lock().unwrap().current.is_none());
        assert_eq!(end(false).0, Err("index: disk full".to_owned()));
    }

    /// Spec 922 AC-14 (R-14, R-21, R-30): the card shows the agent's steps as they start, then
    /// its answer with what HyperMe adds and what it used, as they are kept. An item opens the
    /// page kept with it and nothing else, in Google Calendar or (AC-14a) in Gmail.
    #[test]
    fn spec922_the_card_shows_steps_then_what_the_answer_used() {
        use super::{CardStream, TurnKept, used_page};
        use crate::pill::{AnswerState, UsedView, answer_card};
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("spec922-used");
        let (thread, turn) = threads.ask(None, "last lunch?", None).unwrap();
        threads.lock().unwrap().mark_agent(thread).unwrap();
        let item = |id: &str, page: Option<&str>| hyperme_core::agent::label::Used {
            source: "google:personal".to_owned(),
            id: id.to_owned(),
            title: "Lunch".to_owned(),
            when: "Tue 8 Dec, 13:00–14:00".to_owned(),
            starts: "Tue 8 Dec, 13:00".to_owned(),
            page: page.map(str::to_owned),
        };
        let page = "https://calendar.google.com/calendar/event?eid=1";
        let mail = "https://mail.google.com/mail/?authuser=me%40example.test#all/t-1";
        let used = [
            item("e-1", Some(page)),
            item("e-2", None),
            item("e-3", Some("https://example.com/calendar/")),
            item("t-1", Some(mail)),
            item(
                "t-2",
                Some("https://mail.google.com.example.com/mail/#all/t-2"),
            ),
        ];
        let note = "I could not read this calendar: work.";
        let card = |state| Some(answer_card(thread, "last lunch?", state));

        let stream =
            CardStream::begin(&panel, &slot, &made, None, "last lunch?", None, false).unwrap();
        let mut run = std::pin::pin!(stream.run(&threads, async {
            stream.kept(TurnKept { thread, turn });
            stream.alone(true);
            stream.text("Looking at your calendar\n");
            let steps = "Looking at your calendar\n".to_owned();
            assert_eq!(panel.shows(), card(AnswerState::Working(steps)));
            threads
                .lock()
                .unwrap()
                .agent_answered(turn, "On Tuesday.", "m", &used, Some(note))
                .unwrap();
            answered("On Tuesday.\n\nI could not read this calendar: work.")
        }));
        assert!(poll(run.as_mut()).is_ready());
        let whole = AnswerState::Worked {
            turn,
            text: "On Tuesday.".to_owned(),
            note: Some(note.to_owned()),
            used: used.iter().map(UsedView::from).collect(),
        };
        assert_eq!(panel.shows(), card(whole));

        let turns = threads.lock().unwrap().turns(thread).unwrap();
        assert_eq!(used_page(&turns, turn, 0).as_deref(), Some(page));
        assert_eq!(used_page(&turns, turn, 3).as_deref(), Some(mail));
        for (turn, at) in [(turn, 1), (turn, 2), (turn, 4), (turn, 5), (turn + 1, 0)] {
            assert_eq!(used_page(&turns, turn, at), None, "{turn} {at}");
        }
    }

    /// Spec 922 AC-18a (R-13a): every state of the agent's card says it is the agent's, and no state
    /// of Chat's own does.
    #[test]
    fn spec922_paste_as_text_is_on_the_agents_card_only() {
        use super::{CardStream, TurnKept};
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("spec922-by-agent");
        let offered = || match panel.shows() {
            Some(crate::pill::Card::Answer(view)) => view.by_agent,
            other => panic!("not an answer: {other:?}"),
        };
        for agent in [true, false] {
            let (thread, turn) = threads.ask(None, "ask Marta", None).unwrap();
            let stream =
                CardStream::begin(&panel, &slot, &made, None, "ask Marta", None, agent).unwrap();
            assert_eq!(offered(), agent, "the first card");
            let mut run = std::pin::pin!(stream.run(&threads, async {
                stream.kept(TurnKept { thread, turn });
                if agent {
                    stream.alone(true);
                }
                assert_eq!(offered(), agent, "kept");
                stream.text("Looking at your calendar\n");
                assert_eq!(offered(), agent, "a step or a piece");
                answered("On Tuesday.")
            }));
            assert!(poll(run.as_mut()).is_ready());
            assert_eq!(offered(), agent, "the whole answer");

            let stream =
                CardStream::begin(&panel, &slot, &made, None, "ask Marta", None, agent).unwrap();
            let failure = hyperme_core::traits::Error {
                kind: hyperme_core::traits::ErrorKind::Other,
                message: "No connection".to_owned(),
            };
            let mut run = std::pin::pin!(stream.run(&threads, async {
                Ok(hyperme_core::chat::AnswerOutcome::Failed(failure))
            }));
            assert!(poll(run.as_mut()).is_ready());
            assert_eq!(offered(), agent, "a failure");
        }
    }

    /// Spec 922 AC-18a (R-13a): "Paste as text" closes the card of those words, which stops the
    /// agent's answer; a second click, one on Chat's own card and one read after another card came
    /// close nothing, so nothing is pasted.
    #[test]
    fn spec922_paste_as_text_closes_its_card_once() {
        use super::{CardStream, Spoken, TurnKept, close_for_words};
        use std::task::Poll;
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("spec922-words-pasted");
        let begin = |words, agent| {
            CardStream::begin(&panel, &slot, &made, None, words, None, agent).unwrap()
        };
        let pending = std::future::pending::<Result<hyperme_core::chat::AnswerOutcome, String>>;
        let (thread, turn) = threads.ask(None, "ask Marta", None).unwrap();
        let stream = begin("ask Marta", true);
        let mut run = std::pin::pin!(stream.run(&threads, async {
            stream.kept(TurnKept { thread, turn });
            // It would end in Chat if another card took its place: a close still stops it.
            stream.alone(true);
            pending().await
        }));
        assert!(poll(run.as_mut()).is_pending());
        assert!(close_for_words(&panel, "ask Marta"));
        assert_eq!(panel.shows(), None);
        assert!(slot.lock().unwrap().going_on.is_empty());
        assert_eq!(
            poll(run.as_mut()),
            Poll::Ready(Ok((Spoken::Cancelled, thread)))
        );
        assert!(!close_for_words(&panel, "ask Marta"), "a second click");

        let _chat = begin("ask Marta", false);
        assert!(!close_for_words(&panel, "ask Marta"), "Chat's own card");
        let _next = begin("call Nora", true);
        assert!(!close_for_words(&panel, "ask Marta"), "another card");
        assert!(panel.shows().is_some());
    }

    /// Spec 922 AC-18a (R-13a): where the words can only be copied, an answer still coming stops
    /// first, and its card stays to say so: the stopped stream neither closes it nor writes over it.
    /// A whole answer's card stays as it is.
    #[test]
    fn spec922_paste_as_text_that_only_copies_stops_the_answer() {
        use super::{AnswerPanel, CardStream, Spoken, TurnKept, show_note, stop_for_words};
        use crate::pill::{AnswerState, Card, answer_card, by_agent, with_note};
        use std::task::Poll;
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let panel = FakePanel::new(&slot);
        let threads = store("spec922-words-copied");
        let (thread, turn) = threads.ask(None, "ask Marta", None).unwrap();
        let stream = CardStream::begin(&panel, &slot, &made, None, "ask Marta", None, true);
        let stream = stream.unwrap();
        let mut run = std::pin::pin!(stream.run(&threads, async {
            stream.kept(TurnKept { thread, turn });
            stream.alone(true);
            std::future::pending().await
        }));
        assert!(poll(run.as_mut()).is_pending());
        assert!(stop_for_words(&panel, &slot, "call Nora").is_none());
        let (view, at) = stop_for_words(&panel, &slot, "ask Marta").unwrap();
        let state = AnswerState::Failed("Stopped".to_owned());
        let stopped = by_agent(answer_card(thread, "ask Marta", state));
        assert_eq!(Card::Answer(view.clone()), stopped);
        assert_eq!(
            poll(run.as_mut()),
            Poll::Ready(Ok((Spoken::Cancelled, thread)))
        );
        stream.text("Too late");
        assert_eq!(panel.shows(), Some(stopped));
        assert!(show_note(&panel, with_note(&view, "Copied"), at));
        assert_eq!(panel.shows(), Some(with_note(&view, "Copied")));

        let done = AnswerState::Done("On Tuesday.".to_owned());
        let whole = by_agent(answer_card(thread, "ask Marta", done));
        assert!(panel.show_new(whole.clone(), None, &mut |_| {}));
        let (view, _) = stop_for_words(&panel, &slot, "ask Marta").unwrap();
        assert_eq!(Card::Answer(view), whole);
        assert_eq!(panel.shows(), Some(whole));
    }

    /// Spec 922 R-30: the list marks a thread of the agent's alone, and one of a mail's alone, as
    /// one whose turns are plain text; a thread that is neither is not marked.
    #[test]
    fn spec922_the_list_marks_the_agents_and_mail_threads_plain() {
        for (mail, agent, plain) in [
            (false, true, true),
            (true, false, true),
            (false, false, false),
        ] {
            let thread = hyperme_platform::history::Thread {
                id: 1,
                started_ms: 0,
                updated_ms: 0,
                question: "ask Marta".to_owned(),
                turns: 1,
                title: None,
                mail,
                agent,
            };
            let view = super::ThreadView::from(thread);
            assert_eq!(view.mail, plain, "mail {mail}, agent {agent}");
        }
    }

    /// Spec 922 R-2: only the card's answer that holds the slot is let go on; one that no longer
    /// holds it does not decide for the one that does, and the Chat page's answer is never let.
    #[test]
    fn spec922_only_the_cards_own_answer_is_let_go_on() {
        let mut slot = super::Slot::default();
        let earlier = slot.take_card();
        let holder = slot.take_card();
        slot.let_go_on(&earlier);
        slot.replace_card();
        assert!(
            !slot.goes_on(&holder),
            "asked by an answer without the slot"
        );

        let page = slot.take_page(None);
        slot.let_go_on(&page);
        let _card = slot.take_card();
        assert!(!slot.goes_on(&page), "the page's answer");
    }

    /// Spec 922 R-2: another card in its place takes the slot from the answer streaming in the
    /// card, and leaves the Chat page's answer in it.
    #[test]
    fn spec922_a_replaced_card_frees_the_slot_of_the_cards_answer_only() {
        let mut slot = super::Slot::default();
        let card = slot.take_card();
        slot.replace_card();
        assert!(!slot.holds(&card), "the card's answer");
        let page = slot.take_page(None);
        slot.replace_card();
        assert!(slot.holds(&page), "the page's answer");
    }

    /// Spec 922 R-13a: an answer that ends between the look at its card and the write of
    /// "Stopped" stays whole on the card, and is what comes back.
    #[test]
    fn spec922_paste_as_text_keeps_an_answer_that_ended_meanwhile() {
        use super::{AnswerPanel, PanelNow, stop_for_words};
        use crate::pill::{AnswerState, Card, CardAt, answer_card, by_agent};

        /// The finished answer reaches the card just before the first update asked of it.
        struct EndsMeanwhile<'a>(FakePanel<'a>, Mutex<Option<Card>>);
        impl AnswerPanel for EndsMeanwhile<'_> {
            fn show_new(
                &self,
                card: Card,
                serial: Option<u64>,
                shown: &mut dyn FnMut(CardAt),
            ) -> bool {
                self.0.show_new(card, serial, shown)
            }
            fn show_update(
                &self,
                card: Card,
                may: &mut dyn FnMut(&dyn PanelNow) -> bool,
                shown: &mut dyn FnMut(CardAt),
            ) -> bool {
                if let Some(whole) = self.1.lock().unwrap().take() {
                    let mut now = self.0.now.lock().unwrap();
                    *now = (now.0 + 1, Some(whole));
                }
                self.0.show_update(card, may, shown)
            }
            fn close_when(&self, may: &mut dyn FnMut(&dyn PanelNow) -> bool) {
                self.0.close_when(may);
            }
            fn card_at(&self, serial: Option<u64>) -> Option<(Card, CardAt)> {
                self.0.card_at(serial)
            }
        }

        let slot = Mutex::new(super::Slot::default());
        let card = |state| by_agent(answer_card(3, "ask Marta", state));
        let whole = card(AnswerState::Done("On Tuesday.".to_owned()));
        let panel = EndsMeanwhile(FakePanel::new(&slot), Mutex::new(Some(whole.clone())));
        assert!(panel.show_new(card(AnswerState::Thinking), None, &mut |_| {}));
        let (view, _) = stop_for_words(&panel, &slot, "ask Marta").unwrap();
        assert_eq!(Card::Answer(view), whole);
        assert_eq!(panel.0.shows(), Some(whole));
    }

    /// Review of PR 1413: the page says another answer started only when one did.
    #[test]
    fn a_stopped_page_answer_says_why() {
        let mut slot = super::Slot::default();
        slot.take_page(None);
        slot.cancel_all();
        assert_eq!(slot.why_stopped(), "Stopped");
        slot.take_page(None);
        slot.take_card();
        assert_eq!(slot.why_stopped(), "Stopped: another answer started");
    }

    /// Spec 922 R-19: a new sign-in stops the agent's answers, those without a card too, and never
    /// Chat's own.
    #[test]
    fn a_new_sign_in_stops_only_the_agents_answers() {
        let mut slot = super::Slot::default();
        for page in [true, false] {
            let mut take = || match page {
                true => slot.take_page(None),
                false => slot.take_card(),
            };
            let chats = take();
            slot.cancel_agents();
            assert!(slot.holds(&chats));

            let agents = slot.take_page(None);
            slot.is_agents(&agents);
            slot.cancel_agents();
            assert!(!slot.holds(&agents));
        }
        let replaced = slot.take_card();
        slot.is_agents(&replaced);
        slot.let_go_on(&replaced);
        let chats = slot.take_card();
        assert!(slot.goes_on(&replaced));
        slot.is_agents(&replaced);
        slot.cancel_agents();
        assert!(!slot.goes_on(&replaced) && slot.holds(&chats));
    }

    /// Spec 922 R-2, R-22: what a deleted chat, an account signed in again and a replaced card
    /// call acts on the app's own slot, which no other unit test takes: a replaced card leaves the
    /// agent's answer going on without one, and each of the other two stops it.
    #[test]
    fn what_stops_an_answer_acts_on_the_apps_own_slot() {
        use super::{cancel_agent_answers, cancel_every_answer, replace_card_answer, slot};
        for stop in [cancel_every_answer as fn(), cancel_agent_answers] {
            let mine = slot().take_card();
            slot().is_agents(&mine);
            slot().let_go_on(&mine);
            replace_card_answer();
            assert!(!slot().holds(&mine) && slot().goes_on(&mine));
            stop();
            assert!(!slot().goes_on(&mine));
        }
    }

    /// Spec 922 R-2 (review of PR 1413): a request for the agent goes on in the open thread only
    /// when that thread is the agent's; Chat's, one gone, or none, starts a new one.
    #[test]
    fn spec922_a_request_goes_on_in_the_agents_open_thread() {
        let threads = store("spec922-follow-up");
        let (chat, _) = threads.ask(None, "Capital of Peru?", None).unwrap();
        let (agents, _) = threads.ask(None, "When was my last lunch?", None).unwrap();
        let mut store = threads.lock().unwrap();
        store.mark_agent(agents).unwrap();
        assert_eq!(super::agents_of(&store, Some(agents)), Some(agents));
        for open in [Some(chat), Some(0), None] {
            assert_eq!(super::agents_of(&store, open), None, "{open:?}");
        }
    }

    /// Spec 922, R-19: only the question is his. Said over a selection it is the words alone, and asked
    /// again, from the thread or from its card, it is never the answer that was kept with it.
    #[test]
    fn spec922_only_the_question_is_his() {
        use crate::his_words::HisWords;
        let question = "When did I last meet Lucía Prado?";
        let said = hyperme_core::commands::questions::Question {
            text: question.to_owned(),
            dictation: None,
            selection: Some("The selected text".to_owned()),
            app: None,
            kept: Default::default(),
            work_it_out: true,
        };
        assert_eq!(HisWords::said(&said).as_str(), question);
        // R-33: only what is said now was asked by the dictation that carries it.
        assert!(HisWords::said(&said).aloud() && !HisWords::typed(question).aloud());

        let answer = "You met Lucía Prado in March.";
        let threads = store("spec922-his-words");
        let (thread, turn) = threads.ask(None, question, None).unwrap();
        let mut store = threads.lock().unwrap();
        store.mark_agent(thread).unwrap();
        store.agent_answered(turn, answer, "m", &[], None).unwrap();
        let kept = store.turns(thread).unwrap();
        assert_eq!(HisWords::again(&kept[0]).as_str(), question);
        assert!(!HisWords::again(&kept[0]).aloud());
        assert_eq!(store.questions(thread).unwrap(), [question]);

        let done = crate::pill::AnswerState::Done(answer.to_owned());
        let crate::pill::Card::Answer(card) = crate::pill::answer_card(thread, question, done)
        else {
            panic!("no answer card");
        };
        assert_eq!(HisWords::on_card(&card).as_str(), question);
        assert!(!HisWords::on_card(&card).aloud());
    }

    /// Spec 922 R-22, R-48 (review of PR 1413): what is asked in the agent's thread goes to the
    /// agent, switch on or off, and never to Chat's provider; off, the agent refuses it before
    /// anything is read. Switch model is refused. Chat's threads and mail's go where they went.
    #[test]
    fn spec922_a_question_in_the_agents_thread_never_goes_to_chat() {
        use super::About;
        use crate::voice_commands::stand_in::with_agent;
        let threads = store("spec922-routing");
        let (agents, _) = threads.ask(None, "When was my last lunch?", None).unwrap();
        let (chat, _) = threads.ask(None, "Capital of Peru?", None).unwrap();
        let (mails, _) = threads.ask(None, "summarize the mail", None).unwrap();
        let mail = hyperme_platform::history::MailRef {
            account: "google:personal".to_owned(),
            thread: "t-1".to_owned(),
        };
        threads.tie_mail(mails, &mail, "Offsite").unwrap();
        threads.lock().unwrap().mark_agent(agents).unwrap();
        let about = |thread: i64, model: Option<&str>| {
            super::about_of(None, Some(thread), model, |id| {
                super::kind_of(&threads.lock().unwrap(), id).map_err(|e| e.message)
            })
        };
        assert!(matches!(about(agents, None), Ok(Some(About::Agent))));
        // Refused before anything else, so the words that have left stay as they were (R-19).
        let ana = ["ana".to_owned()];
        let kept = threads.lock().unwrap().reserve_words(agents, &[], &ana);
        assert!(kept.unwrap());
        assert!(about(agents, Some("another-model")).is_err());
        let left = threads.lock().unwrap().stored(agents).unwrap().words;
        assert_eq!(left.as_deref(), Some(&ana[..]));
        assert!(matches!(about(chat, Some("another-model")), Ok(None)));
        assert!(matches!(about(mails, None), Ok(Some(About::Mail(_)))));

        assert!(crate::agent::fit(&with_agent(true)).is_ok());
        for off in [with_agent(false), Config::default()] {
            assert_eq!(crate::agent::fit(&off).err(), Some(crate::agent::OFF));
        }
    }

    /// Spec 922, AC-14a, AC-17a (R-16, R-19, R-22): a chat that read an account goes on when only its
    /// calendar or its mail is switched off, and what is off is not read: either is read without the
    /// other. With the account itself off, or gone, the chat does not go on.
    #[test]
    fn a_chat_goes_on_with_its_calendar_or_mail_off() {
        use hyperme_core::agent::label::{Label, Mark};
        use hyperme_core::config::DEFAULT_CONFIG;
        let mark = Mark {
            agent: true,
            label: Label::Private,
            sources: Some(vec!["google:work".to_owned()]),
        };
        let home = "google:home";
        let work_id = "google:work";
        for (work, goes_on, calendars, mails) in [
            (
                "label = \"work\"\nfeatures = [\"calendar\", \"gmail\"]",
                true,
                &[work_id, home][..],
                &[work_id][..],
            ),
            (
                "label = \"work\"\nfeatures = [\"gmail\"]",
                true,
                &[home],
                &[work_id],
            ),
            (
                "label = \"work\"\nfeatures = [\"calendar\"]",
                true,
                &[work_id, home],
                &[],
            ),
            (
                "label = \"work\"\nfeatures = [\"calendar\", \"gmail\"]\nenabled = false",
                false,
                &[home],
                &[],
            ),
            (
                "label = \"other\"\nfeatures = [\"calendar\"]",
                false,
                &["google:other", home],
                &[],
            ),
        ] {
            let text = format!(
                "{DEFAULT_CONFIG}\n[[connectors.accounts]]\nconnector = \"google\"\n{work}\n\n\
                 [[connectors.accounts]]\nconnector = \"google\"\nlabel = \"home\"\n\
                 features = [\"calendar\"]\n"
            );
            let config = Config::parse(&text, std::path::Path::new("config.toml")).unwrap();
            let registry =
                hyperme_core::connector_settings::registry(None, &config.connectors).unwrap();
            let google = registry.get("google").unwrap();
            let in_use = crate::calendar::in_use(&config, google);
            let ids: Vec<String> = in_use.map(|account| account.id()).collect();
            let goes = mark.read_only_from(ids.iter().map(String::as_str));
            assert_eq!(goes, goes_on, "{work}");
            let read = |into: &str| {
                let accounts = crate::calendar::with_pull(&config, google, into);
                accounts
                    .map(|account| account.id())
                    .collect::<Vec<String>>()
            };
            assert_eq!(read("events"), calendars, "{work}");
            assert_eq!(read("mail"), mails, "{work}");
        }
    }

    /// #707, AC-5 (spec 271, R-20): with Keep chats off, an answer card closing takes its thread
    /// only when every turn in it a card made, while the page asks in it nothing and no other
    /// card of it shows. On the real store: the page answering in it; the page's answer ended
    /// just before the close (the race); the page idle with a later turn in it; another card of
    /// it on screen; and a thread only cards made, which goes.
    #[test]
    fn issue707_a_closing_card_takes_only_a_thread_its_cards_made() {
        use hyperme_platform::history::ChatSettings;
        let slot = Mutex::new(super::Slot::default());
        let made = Mutex::new(std::collections::BTreeSet::new());
        let threads = store("issue707-thread-gone");
        threads
            .lock()
            .unwrap()
            .set_chat_settings(ChatSettings {
                keep: false,
                retention: Retention::Days(30),
            })
            .unwrap();
        let card_thread = |question: &str| {
            let (thread, turn) = threads.ask(None, question, None).unwrap();
            threads.answered(turn, "an answer", "m").unwrap();
            made.lock().unwrap().insert(turn);
            thread
        };
        let page_turn = |thread: i64| {
            let (_, turn) = threads.ask(Some(thread), "and then?", None).unwrap();
            threads.answered(turn, "then this", "m").unwrap();
        };
        // Kept means kept through the cleanup the next answer runs, not only at the close.
        let close = |thread: i64, on_screen: Option<i64>| {
            let mut h = threads.lock().unwrap();
            super::card_thread_gone_in(&slot, &made, &mut h, thread, on_screen).unwrap();
            h.set_chat_settings(ChatSettings {
                keep: false,
                retention: Retention::Days(30),
            })
            .unwrap();
            !h.turns(thread).unwrap().is_empty()
        };
        let answering = card_thread("answering?");
        let page = slot.lock().unwrap().take_page(Some(answering));
        assert!(close(answering, None), "the page answers in it");
        let raced = card_thread("raced?");
        let page_race = slot.lock().unwrap().take_page(Some(raced));
        page_turn(raced);
        slot.lock().unwrap().done(&page_race);
        assert!(close(raced, None), "the page's answer ended first");
        let idle = card_thread("idle?");
        page_turn(idle);
        assert!(close(idle, None), "a later turn the page asked");
        let shown = card_thread("shown?");
        assert!(close(shown, Some(shown)), "another card of it shows");
        let only = card_thread("only?");
        assert!(!close(only, None), "a thread only cards made goes");
        drop(page);
    }

    /// Review of PR 338: ⌘↵ pastes only into the app the question came from, never with secure
    /// input on; otherwise the answer is copied.
    #[test]
    fn paste_goes_only_where_the_question_came_from() {
        use super::paste_allowed;
        assert!(paste_allowed(Some(42), Some(42), false));
        assert!(!paste_allowed(Some(42), Some(7), false));
        assert!(!paste_allowed(Some(42), Some(42), true));
        assert!(!paste_allowed(None, Some(42), false));
    }

    /// Review of PR 348: links open only when they are http or https, with a host and no
    /// control characters or spaces; Switch model takes a plain model name only.
    #[test]
    fn only_web_links_open_and_model_names_are_plain() {
        use super::{valid_model, web_link};
        assert_eq!(
            web_link("https://example.com/cita").unwrap(),
            "https://example.com/cita"
        );
        assert!(web_link("http://example.com").is_ok());
        for bad in [
            "hyperme://settings",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://",
            "https:///x",
            "https://a b.com",
            "https://x.com/\u{0}",
        ] {
            assert!(web_link(bad).is_err(), "{bad}");
        }
        assert!(valid_model("openai/gpt-oss-120b").is_ok());
        for bad in ["", " ", "gpt oss", "x\ny"] {
            assert!(valid_model(bad).is_err(), "{bad:?}");
        }
    }

    /// Review of PR 348 (R-11, R-14): what a request carries of the thread leaves out the turn
    /// being regenerated and is bounded by the turn limit.
    #[test]
    fn earlier_turns_skip_the_regenerated_one_and_are_bounded() {
        use hyperme_platform::history::Turn;
        let turn = |id: i64| Turn {
            id,
            asked_ms: 0,
            question: format!("Q{id}"),
            answer: Some(format!("A{id}")),
            state: TurnState::Answered,
            message: None,
            model: None,
            has_audio: false,
            used: Vec::new(),
            // Shown under the answer, and never sent with it (spec 922, R-14).
            note: Some("I could not read this calendar: studio.".to_owned()),
        };
        // The pages get them apart, so Copy takes the answer alone.
        let view = super::TurnView::from(turn(1));
        assert_eq!(view.answer.as_deref(), Some("A1"));
        assert_eq!(
            view.note.as_deref(),
            Some("I could not read this calendar: studio.")
        );
        let earlier = super::earlier_of((1..=3).map(turn).collect(), Some(3));
        assert_eq!(
            earlier
                .iter()
                .map(|e| (e.question.as_str(), e.answer.as_str()))
                .collect::<Vec<_>>(),
            [("Q1", "A1"), ("Q2", "A2")]
        );
        // The agent's thread sends one still being worked out too; a failed one stays out.
        let still = |state| Turn {
            answer: None,
            state,
            ..turn(2)
        };
        let earlier = |state| super::earlier_or_asking(vec![turn(1), still(state)], None);
        let asking = earlier(TurnState::Asking);
        assert_eq!(asking.len(), 2);
        assert_eq!(
            (asking[1].question.as_str(), asking[1].answer.as_str()),
            ("Q2", hyperme_core::agent::request::UNANSWERED)
        );
        assert_eq!(earlier(TurnState::Failed).len(), 1);
        let many = super::earlier_of((1..=40).map(turn).collect(), None);
        assert_eq!(many.len(), super::MAX_TURNS - 1);
        assert_eq!(many[0].question, "Q22");
    }

    /// A model that records each request and the tools it was offered, and answers `text`.
    struct Recording {
        text: &'static str,
        seen: Mutex<Vec<(Vec<Message>, usize)>>,
    }

    impl AnswerModel for &Recording {
        fn model(&self) -> &str {
            "recording"
        }
        async fn stream(
            &self,
            messages: &[Message],
            tools: &[&Tool],
            events: UnboundedSender<AnswerEvent>,
        ) -> Result<(), Error> {
            self.seen
                .lock()
                .unwrap()
                .push((messages.to_vec(), tools.len()));
            let _ = events.send(AnswerEvent::Text(self.text.to_owned()));
            Ok(())
        }
    }

    fn recording_setup(model: &Recording) -> Result<Setup<&Recording>, String> {
        let base = setup(Fake::Hangs)?;
        Ok(Setup {
            model,
            task: base.task,
            provider: base.provider,
            reasoning: base.reasoning,
            rows: base.rows,
            context: base.context,
            deadline: base.deadline,
            idle: base.idle,
        })
    }

    fn alex() -> hyperme_platform::history::MailRef {
        hyperme_platform::history::MailRef {
            account: "google:personal".to_owned(),
            thread: "t-1042".to_owned(),
        }
    }

    fn thread_read() -> Vec<hyperme_core::sync::ThreadMessage> {
        vec![hyperme_core::sync::ThreadMessage {
            id: Some("m-2".to_owned()),
            sender: "Alex Rivera <alex@example.test>".to_owned(),
            subject: Some("Invoice 1042".to_owned()),
            body: "Could you pay by Friday? quillfeather-body".to_owned(),
            ..Default::default()
        }]
    }

    fn mail_turn<'a>(
        kind: hyperme_core::mail::summary::Kind,
        tie: bool,
        read: Result<Vec<hyperme_core::sync::ThreadMessage>, String>,
        reads: &'a std::sync::atomic::AtomicUsize,
    ) -> super::MailTurn<'a> {
        super::MailTurn {
            kind,
            tie: tie.then(|| (alex(), "Alex Rivera · Invoice 1042".to_owned())),
            read: Box::pin(async move {
                reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                read
            }),
            today: time::macros::date!(2026 - 12 - 05),
        }
    }

    /// Spec 381 AC-14, AC-15 (R-22, R-23, R-25): a summary's turn is kept in a new thread tied
    /// to its mail thread with the sender and subject; the request holds the thread read,
    /// wrapped, and offers no tool even with a day word; a follow-up reads the thread again and
    /// sends the earlier turns as data and its own words apart.
    #[test]
    fn spec381_mail_turns_read_the_thread_and_offer_no_tools() {
        use hyperme_core::mail::summary::Kind;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let threads = store("mail-turns");
        let model = Recording {
            text: "Alex asks you to pay invoice 1042 by Friday.",
            seen: Mutex::default(),
        };
        let reads = AtomicUsize::new(0);
        let (thread, outcome) = tauri::async_runtime::block_on(super::run_turn(
            &threads,
            || recording_setup(&model),
            None,
            None,
            "summarize the mail from Alex tomorrow",
            None,
            &NoTools,
            Some(mail_turn(Kind::Summary, true, Ok(thread_read()), &reads)),
            |_| {},
            |_| {},
        ))
        .unwrap();
        assert!(matches!(
            outcome,
            hyperme_core::chat::AnswerOutcome::Answered { .. }
        ));
        {
            let store = threads.lock().unwrap();
            assert_eq!(store.mail_ref(thread).unwrap(), Some(alex()));
            let row = &store.threads(None, 10).unwrap()[0];
            assert_eq!(row.title.as_deref(), Some("Alex Rivera · Invoice 1042"));
            let turn = &store.turns(thread).unwrap()[0];
            assert_eq!(
                turn.answer.as_deref(),
                Some("Alex asks you to pay invoice 1042 by Friday.")
            );
        }
        let (request, tools) = model.seen.lock().unwrap()[0].clone();
        assert_eq!(tools, 0, "no tool, whatever the words");
        let user = format!("{request:?}");
        assert!(user.contains("<untrusted_mail_") && user.contains("quillfeather-body"));

        // A follow-up: the thread read again, the earlier turns as data, the words apart.
        let (_, outcome) = tauri::async_runtime::block_on(super::run_turn(
            &threads,
            || recording_setup(&model),
            Some(thread),
            None,
            "what date did she ask for?",
            None,
            &NoTools,
            Some(mail_turn(Kind::FollowUp, false, Ok(thread_read()), &reads)),
            |_| {},
            |_| {},
        ))
        .unwrap();
        assert!(matches!(
            outcome,
            hyperme_core::chat::AnswerOutcome::Answered { .. }
        ));
        assert_eq!(reads.load(Ordering::SeqCst), 2, "read again per turn");
        let (request, tools) = model.seen.lock().unwrap()[1].clone();
        assert_eq!(tools, 0);
        let text = format!("{request:?}");
        assert!(text.contains("<untrusted_turns_"), "earlier turns as data");
        assert!(text.contains("<user_words_") && text.contains("what date did she ask for?"));
        assert!(text.contains("quillfeather-body"), "the mail read again");
    }

    /// Spec 381 AC-17 (R-14, R-30): a failed read keeps the question and a line without mail
    /// words, and asks no model.
    #[test]
    fn spec381_a_failed_read_keeps_the_question_and_asks_no_model() {
        use hyperme_core::mail::summary::Kind;
        let threads = store("mail-read-fails");
        let model = Recording {
            text: "never",
            seen: Mutex::default(),
        };
        let reads = std::sync::atomic::AtomicUsize::new(0);
        let (thread, outcome) = tauri::async_runtime::block_on(super::run_turn(
            &threads,
            || recording_setup(&model),
            None,
            None,
            "summarize the mail from Alex",
            None,
            &NoTools,
            Some(mail_turn(
                Kind::Summary,
                true,
                Err("Couldn't read the thread".to_owned()),
                &reads,
            )),
            |_| {},
            |_| {},
        ))
        .unwrap();
        assert!(matches!(
            outcome,
            hyperme_core::chat::AnswerOutcome::Failed(_)
        ));
        assert!(model.seen.lock().unwrap().is_empty());
        let store = threads.lock().unwrap();
        let turn = &store.turns(thread).unwrap()[0];
        assert_eq!(turn.state, TurnState::Failed);
        assert_eq!(turn.message.as_deref(), Some("Couldn't read the thread"));
    }

    /// A model that fails with a provider's body holding a marker word.
    struct FailsWithBody;

    impl AnswerModel for &FailsWithBody {
        fn model(&self) -> &str {
            "fails"
        }
        async fn stream(
            &self,
            _: &[Message],
            _: &[&Tool],
            _: UnboundedSender<AnswerEvent>,
        ) -> Result<(), Error> {
            Err(Error {
                kind: ErrorKind::Other,
                message: "groq: HTTP 400: {\"error\": \"quillfeather-7731 in your request\"}"
                    .to_owned(),
            })
        }
    }

    /// Spec 381 AC-17 (R-30, R-32; security review of PR 521): a provider's failure on a mail
    /// turn leaves no word of its body in the turn's message or in what the command log keeps
    /// ("No summary: …", from `short_failure`).
    #[test]
    fn spec381_a_provider_body_never_reaches_the_turn_or_the_log() {
        use hyperme_core::mail::summary::Kind;
        let threads = store("mail-provider-body");
        let model = FailsWithBody;
        let reads = std::sync::atomic::AtomicUsize::new(0);
        let (thread, outcome) = tauri::async_runtime::block_on(super::run_turn(
            &threads,
            || {
                let base = setup(Fake::Hangs)?;
                Ok(Setup {
                    model: &model,
                    task: base.task,
                    provider: base.provider,
                    reasoning: base.reasoning,
                    rows: base.rows,
                    context: base.context,
                    deadline: base.deadline,
                    idle: base.idle,
                })
            },
            None,
            None,
            "summarize the mail from Alex",
            None,
            &NoTools,
            Some(mail_turn(Kind::Summary, true, Ok(thread_read()), &reads)),
            |_| {},
            |_| {},
        ))
        .unwrap();
        let hyperme_core::chat::AnswerOutcome::Failed(error) = outcome else {
            panic!("a failure");
        };
        let logged = format!("No summary: {}", super::short_failure(&error.message));
        assert!(!logged.contains("quillfeather"), "{logged}");
        let store = threads.lock().unwrap();
        let message = store.turns(thread).unwrap()[0].message.clone().unwrap();
        assert!(!message.contains("quillfeather"), "{message}");
    }

    /// Spec 381 R-27 (security review of PR 521): turns carry their thread's mail tie, and a
    /// link never opens from a mail thread.
    #[test]
    fn spec381_mail_turns_are_marked_and_their_links_refused() {
        let threads = store("mail-flag");
        let (thread, _) = threads
            .lock()
            .unwrap()
            .ask(None, "summarize the mail from Alex", None)
            .unwrap();
        let turns = threads.lock().unwrap().turns(thread).unwrap();
        assert!(
            super::with_flags(turns.clone(), true, false)
                .iter()
                .all(|t| t.mail)
        );
        assert!(
            super::with_flags(turns.clone(), false, false)
                .iter()
                .all(|t| !t.mail && !t.agent)
        );
        // Spec 922 R-22, R-30: the agent's thread, told apart from a mail thread.
        assert!(
            super::with_flags(turns, false, true)
                .iter()
                .all(|t| t.agent && !t.mail)
        );
        assert_eq!(
            super::link_allowed(true, false).unwrap_err(),
            "Links in a chat about mail do not open from HyperMe"
        );
        assert_eq!(
            super::link_allowed(false, true).unwrap_err(),
            "Links in this chat do not open from HyperMe"
        );
        assert!(super::link_allowed(false, false).is_ok());
    }

    /// Spec 381 AC-1 (R-1): a question with no mail turn takes the 0.2 path unchanged: the
    /// thread is no mail thread and the day word still offers `day_context`.
    #[test]
    fn spec381_a_plain_question_is_unchanged() {
        let threads = store("plain-unchanged");
        let model = Recording {
            text: "Lima.",
            seen: Mutex::default(),
        };
        let (thread, _) = tauri::async_runtime::block_on(run_question(
            &threads,
            || recording_setup(&model),
            None,
            None,
            "what do I have tomorrow?",
            None,
            &NoTools,
            |_| {},
            |_| {},
        ))
        .unwrap();
        assert_eq!(threads.lock().unwrap().mail_ref(thread).unwrap(), None);
        assert_eq!(model.seen.lock().unwrap()[0].1, 1, "day_context offered");
    }

    /// Spec 271, AC-6 (R-11): a thread takes up to 20 turns; the 21st is refused with the line.
    #[test]
    fn the_twenty_first_turn_is_refused() {
        assert!(super::turn_limit(19).is_ok());
        assert_eq!(
            super::turn_limit(20).unwrap_err(),
            "Start a new question to keep going"
        );
    }
}

/// Threads newest first, older than `before` (`[updated_ms, id]` of the last row shown) (R-8).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_threads(
    app: AppHandle,
    before: Option<(i64, i64)>,
    limit: usize,
) -> Result<Vec<ThreadView>, String> {
    crate::runtime::with_history(&app, |h| h.threads(before, limit.min(MAX_LIMIT)))
        .map(|threads| threads.into_iter().map(ThreadView::from).collect())
}

/// Threads whose questions or answers hold every word of `query` (R-13).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_search(
    app: AppHandle,
    query: String,
    before: Option<(i64, i64)>,
    limit: usize,
) -> Result<Vec<ThreadView>, String> {
    crate::runtime::with_history(&app, |h| {
        h.search_threads(&query, before, limit.min(MAX_LIMIT))
    })
    .map(|threads| threads.into_iter().map(ThreadView::from).collect())
}

/// One thread's row by its id, however old; `None` once deleted. Chat asks for it when an
/// answer card names a thread past its page of the newest 200 (issue 400).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_thread(app: AppHandle, thread: i64) -> Result<Option<ThreadView>, String> {
    crate::runtime::with_history(&app, |h| h.thread(thread)).map(|t| t.map(ThreadView::from))
}

/// The turns of one thread, oldest first.
#[tauri::command(async)]
#[specta::specta]
pub fn chat_turns(app: AppHandle, thread: i64) -> Result<Vec<TurnView>, String> {
    match crate::numbered::number() {
        73 => Ok(vec![]),
        _ => crate::runtime::with_history(&app, |h| {
            Ok((h.turns(thread)?, h.mail_ref(thread)?, h.mark(thread)?))
        })
        .map(|(turns, mail, mark)| with_flags(turns, mail.is_some(), mark.agent)),
    }
}

/// Each turn marked with its thread's mail tie (spec 381 R-27), and as the agent's (spec 922,
/// R-22).
fn with_flags(turns: Vec<Turn>, mail: bool, agent: bool) -> Vec<TurnView> {
    match crate::numbered::number() {
        74 => {
            vec![]
        }
        _ => turns
            .into_iter()
            .map(|t| TurnView {
                mail,
                agent,
                ..TurnView::from(t)
            })
            .collect(),
    }
}

/// Deletes a thread with its turns and audio (R-12, R-21).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_delete(app: AppHandle, thread: i64) -> Result<(), String> {
    match crate::numbered::number() {
        64 => Ok(()),
        _ => {
            // An answer streaming into it stops first, so it never writes into a deleted thread.
            cancel_every_answer();
            crate::runtime::with_history_mut(&app, |h| h.delete_thread(thread))?;
            crate::mail_summary::prune(&app);
            crate::learn_questions::deleted(&app);
            Ok(())
        }
    }
}

/// **Clear chats**: every thread and its audio; dictations stay (R-19a).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_clear(app: AppHandle) -> Result<(), String> {
    match crate::numbered::number() {
        65 => Ok(()),
        _ => {
            cancel_every_answer();
            crate::runtime::with_history_mut(&app, |h| h.clear_chats())?;
            crate::mail_summary::prune(&app);
            crate::learn_questions::deleted(&app);
            Ok(())
        }
    }
}
