//! Chat's threads for the pages (spec 271, R-8, R-12, R-13, R-19a, R-21, R-22): read and
//! written only through these commands, never kept in the web view's storage. Behind the 0.2
//! preview switch: with it off, every command refuses.

use hyperme_platform::history::{Thread, Turn, TurnState};
use serde::Serialize;
use tauri::AppHandle;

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
}

impl From<Thread> for ThreadView {
    fn from(t: Thread) -> Self {
        ThreadView {
            id: t.id,
            started_ms: t.started_ms,
            updated_ms: t.updated_ms,
            question: t.question,
            turns: u32::try_from(t.turns).unwrap_or(u32::MAX),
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
    pub answer: Option<String>,
    /// `asking`, `answered` or `failed`.
    pub state: String,
    /// Why the answer failed (R-24).
    pub message: Option<String>,
    pub model: Option<String>,
    /// The spoken question's audio is still kept (R-20).
    pub has_audio: bool,
}

impl From<Turn> for TurnView {
    fn from(t: Turn) -> Self {
        TurnView {
            id: t.id,
            asked_ms: t.asked_ms,
            question: t.question,
            answer: t.answer,
            state: match t.state {
                TurnState::Asking => "asking",
                TurnState::Answered => "answered",
                TurnState::Failed => "failed",
            }
            .to_owned(),
            message: t.message,
            model: t.model,
            has_audio: t.has_audio,
        }
    }
}

/// Answers a day question on the Mac (R-6): the morning card's content now, shown as the day
/// card and kept as a thread with no model call. `from` is the dictation it was spoken in.
/// The router hands day questions here once questions reach Chat (spec 27 slice 8, Chat
/// slice 4), so nothing calls it yet.
#[allow(dead_code)]
pub async fn answer_day(
    app: &AppHandle,
    question: &str,
    from: Option<hyperme_core::traits::DictationId>,
) -> Result<i64, String> {
    preview_on(app)?;
    let view = crate::pill::day_view(&crate::tasks::day_card(app).await?);
    let text = view.text();
    let thread = crate::runtime::with_history_mut(app, |h| {
        let (thread, _) = h.ask_answered(None, question, from, &text)?;
        // The day card shows its own content and takes no follow-up yet, so its thread needs
        // no open card: with Keep chats off it goes now (R-20).
        h.card_closed(thread)?;
        Ok(thread)
    })?;
    crate::runtime::show_card(app, crate::pill::Card::Morning(view), false);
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

/// Answers `question` in `thread`, or in a new thread (R-14 to R-17, R-23, R-24): keeps the
/// question (moving the audio of `from`, the dictation it was spoken in), streams the answer to
/// `on_text`, and keeps the answer or the failure in the thread. Returns the thread and the
/// outcome for the card. The router hands questions here once they reach Chat (Chat slice 4,
/// spec 27 slice 8), so nothing calls it yet.
#[allow(dead_code)]
pub async fn answer(
    app: &AppHandle,
    thread: Option<i64>,
    question: &str,
    from: Option<hyperme_core::traits::DictationId>,
    mut on_text: impl FnMut(&str),
) -> Result<(i64, hyperme_core::chat::AnswerOutcome), String> {
    use hyperme_core::chat::{AnswerOutcome, Answers, Earlier, Question};
    use hyperme_core::schedule::Zone;
    use hyperme_core::scheduler::Clock;
    use hyperme_core::trace::{ANSWER, FIRST_TOKEN, QUESTION};
    use hyperme_platform::presence::MacClock;

    preview_on(app)?;
    let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
    // On the cleanup host when they share a provider, so the key-down warm-up serves the answer.
    let live = crate::runtime::live_providers(app)
        .ok_or("Questions need the speech and cleanup keys; add them in Settings")?;
    let model = hyperme_providers::any::answers_model(
        &config,
        &hyperme_platform::keychain::KeychainStore::new(),
        &live.cleanup,
    )
    .map_err(|e| e.message)?;
    let rows = hyperme_core::commands::day::DayRows::new(&config.commands.day);

    let earlier: Vec<Earlier> = match thread {
        Some(id) => crate::runtime::with_history(app, |h| h.turns(id))?
            .into_iter()
            .filter_map(|t| {
                t.answer.map(|answer| Earlier {
                    question: t.question,
                    answer,
                })
            })
            .collect(),
        None => Vec::new(),
    };
    // "The thread already used it" (R-15): an earlier question about the day.
    let day_used = earlier
        .iter()
        .any(|t| rows.has_day_word(&t.question) || rows.is_day_question(&t.question));
    let (thread, turn) = crate::runtime::with_history_mut(app, |h| h.ask(thread, question, from))?;

    let now = MacClock.now();
    let local = now.to_offset(MacClock.offset_at(now));
    let dictionary = crate::dictionary::current(app)
        .prompt_line(config.dictation.dictionary_prompt_cap as usize);
    let context = hyperme_core::commands::stages::Context {
        now: time::PrimitiveDateTime::new(local.date(), local.time()),
        time_zone: hyperme_platform::presence::zone_name(),
        app: None,
        dictionary,
        selection: None,
    };
    let answers = Answers {
        model: &model,
        day_rows: &rows,
        search: Vec::new(),
        deadline: std::time::Duration::from_millis(config.answers.deadline_ms),
    };
    let root = tracing::info_span!(
        QUESTION,
        turn_id = turn as u64,
        outcome = tracing::field::Empty,
        error_kind = tracing::field::Empty,
        day_context_offered = tracing::field::Empty,
        day_context_called = tracing::field::Empty,
        answers_provider = config.answers.provider.as_str(),
        answers_model = config.answers.model.as_str(),
    );
    let span = tracing::info_span!(
        parent: &root,
        ANSWER,
        tokens_in = tracing::field::Empty,
        tokens_out = tracing::field::Empty,
    );
    let mut first = true;
    let outcome = {
        use tracing::Instrument;
        let question = Question {
            text: question,
            earlier: &earlier,
            day_used,
            context: &context,
        };
        answers
            .answer(&question, &AppTools(app.clone()), |piece| {
                if first {
                    first = false;
                    tracing::info!(name: FIRST_TOKEN, "first");
                }
                on_text(piece);
            })
            .instrument(span.clone())
            .await
    };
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
            crate::runtime::with_history_mut(app, |h| {
                // A turn is never left waiting: if the answer cannot be kept, say so in the
                // thread.
                h.answered(turn, text, Some(model.model())).or_else(|e| {
                    h.turn_failed(turn, "The answer could not be saved")?;
                    Err(e)
                })
            })
        }
        AnswerOutcome::Failed(error) => {
            root.record("outcome", "failed");
            root.record(
                "error_kind",
                format!("{:?}", error.kind).to_lowercase().as_str(),
            );
            let message = error.message.clone();
            crate::runtime::with_history_mut(app, |h| h.turn_failed(turn, &message))
        }
        AnswerOutcome::TooLong => {
            root.record("outcome", "failed");
            root.record("error_kind", "deadline");
            crate::runtime::with_history_mut(app, |h| h.turn_failed(turn, "Took too long"))
        }
    };
    drop(span);
    drop(root);
    saved?;
    Ok((thread, outcome))
}

fn preview_on(app: &AppHandle) -> Result<(), String> {
    gate(crate::runtime::config(app).ok().as_deref())
}

/// Every Chat command and answer path refuses with the 0.2 preview off, or with no config.
fn gate(config: Option<&hyperme_core::config::Config>) -> Result<(), String> {
    if hyperme_core::preview::v0_2_or_off(config) {
        Ok(())
    } else {
        Err("Chat is part of the 0.2 preview".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use hyperme_core::config::Config;

    /// The 0.2 preview gate (docs/plans/2026-11-29-v0-2.md): off by default, on when set; a
    /// config that does not load counts as off.
    #[test]
    fn chat_refuses_without_the_preview() {
        let mut config = Config::default();
        assert_eq!(
            super::gate(Some(&config)).unwrap_err(),
            "Chat is part of the 0.2 preview"
        );
        assert!(super::gate(None).is_err());
        config.preview.v0_2 = true;
        assert!(super::gate(Some(&config)).is_ok());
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
    preview_on(&app)?;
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
    preview_on(&app)?;
    crate::runtime::with_history(&app, |h| {
        h.search_threads(&query, before, limit.min(MAX_LIMIT))
    })
    .map(|threads| threads.into_iter().map(ThreadView::from).collect())
}

/// The turns of one thread, oldest first.
#[tauri::command(async)]
#[specta::specta]
pub fn chat_turns(app: AppHandle, thread: i64) -> Result<Vec<TurnView>, String> {
    preview_on(&app)?;
    crate::runtime::with_history(&app, |h| h.turns(thread))
        .map(|turns| turns.into_iter().map(TurnView::from).collect())
}

/// Deletes a thread with its turns and audio (R-12, R-21).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_delete(app: AppHandle, thread: i64) -> Result<(), String> {
    preview_on(&app)?;
    crate::runtime::with_history_mut(&app, |h| h.delete_thread(thread))
}

/// **Clear chats**: every thread and its audio; dictations stay (R-19a).
#[tauri::command(async)]
#[specta::specta]
pub fn chat_clear(app: AppHandle) -> Result<(), String> {
    preview_on(&app)?;
    crate::runtime::with_history_mut(&app, |h| h.clear_chats())
}
