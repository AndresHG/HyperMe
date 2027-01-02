//! Commands said to Hyper (specs/27-voice-commands, slice 6): the engine hands a named command
//! that is neither a question nor an edit to a [`CommandHandler`]. The handler, in the app, works
//! out what was meant (stages 1 to 3, within the deadline, R-20) and either takes it, leaving a
//! card the app shows once the dictation has ended (the done, choice, best-guess or ticket
//! card, or the "didn't understand" card), or hands it back as a question. It never hands
//! the words back to be pasted: words routed by the name or the command key are always a
//! command (R-23 as amended 5 December 2026), so [`Ran`] has no way to say "paste".
//!
//! Interactive cards never run inside the engine: the dictation ends as soon as the handler has
//! decided, so the next dictation is never held up by a card waiting for a key.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use super::keywords::KeywordTable;
use crate::config::Config;
use crate::traits::DictationId;

/// What the handler is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// The command with the name stripped ("remind me to call the dentist tomorrow").
    pub text: String,
    /// The whole transcript after the dictionary, name included: what Paste as text pastes
    /// (R-15, R-23).
    pub words: String,
    /// The dictation's history entry. The engine discards it once the handler has taken the
    /// command (the command's own history is slice 9) and keeps it on a failure.
    pub dictation: Option<DictationId>,
    /// The frontmost app's name (R-9, R-17).
    pub app: Option<String>,
    /// The selected text, when the app said what is selected and the words refer to it: what
    /// "this" means (R-17, [`super::refers`]). It goes
    /// only to the user's own Commands provider, like a voice edit's selection, and never with
    /// ⌘C.
    pub selection: Option<String>,
    /// Text was selected and the words may mean it, but do not say so: it stays on the Mac, and
    /// the card says it (#1567). Held in memory only, for the key on that card that includes it.
    pub left_out: Option<LeftOut>,
    /// The dictation's trace key, so the command log row finds its own trace (spec 27 R-29;
    /// review of PR 365). `None` outside a dictation (Retry).
    pub trace_key: Option<u64>,
    /// The words are a question, here only because [`CommandHandler::routes_question`] asked for
    /// it (spec 922, R-2a): when they come to no command, they are [`Ran::Question`].
    pub question: bool,
}

impl Command {
    /// The same command with the selected text that was left out: only for the user's own key on
    /// the card that says so (#1567).
    #[must_use]
    pub fn with_left_out(mut self) -> Self {
        if let Some(LeftOut(text)) = self.left_out.take() {
            self.selection = Some(text);
        }
        self
    }
}

/// Selected text that was not sent (#1567). Its `Debug` never shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct LeftOut(String);

impl LeftOut {
    pub fn new(text: impl Into<String>) -> Self {
        LeftOut(text.into())
    }
}

impl std::fmt::Debug for LeftOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LeftOut(…)")
    }
}

/// What the handler made of the command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ran {
    /// The handler took it; its card follows once the dictation has ended.
    Taken,
    /// A question: the engine hands it to the question handler.
    Question,
    /// A request for the agent (spec 922, R-2): the engine hands it to the question handler too,
    /// marked as the agent's.
    WorkItOut,
    /// The message names what failed (the provider, the deadline) and never holds a key. The
    /// engine keeps the dictation for Retry (R-21).
    Failed(String),
}

/// Works out a command. Implemented in the app; tests use fakes. It bounds itself with the
/// commands deadline (R-20); the engine also stops waiting at [`super::questions::BACKSTOP`].
/// Esc on the pill drops the future.
pub trait CommandHandler: Send + Sync {
    fn run(&self, command: Command) -> Pin<Box<dyn Future<Output = Ran> + Send + '_>>;

    /// Whether the answer card on screen is a mail thread's (spec 381 R-23): a draft's words
    /// then go to the router rather than ending as an edit with nothing selected.
    fn in_mail_thread(&self) -> bool {
        false
    }

    /// Whether `question` goes to [`run`](Self::run) first, because the agent might be the one
    /// to answer it (spec 922, R-2a). A question that comes to no command, whatever the reason,
    /// is then asked in Chat, as it is today.
    fn routes_question(&self, question: &str) -> bool {
        let _ = question;
        false
    }
}

/// Commands.
pub struct Commands {
    pub handler: Arc<dyn CommandHandler>,
    table: KeywordTable,
}

impl std::fmt::Debug for Commands {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Commands").finish_non_exhaustive()
    }
}

impl Commands {
    /// Commands for `config`.
    pub fn from_config(config: &Config, handler: Arc<dyn CommandHandler>) -> Commands {
        Commands {
            handler,
            table: KeywordTable::new(&config.commands.keywords),
        }
    }

    /// Whether words that read as an edit, said with nothing selected, go to the router anyway
    /// (spec 381 R-21, R-23): those a 0.3 row names, "summarize the mail from Alex" (the
    /// `mail` row), and a draft's words while a mail thread's answer card is open. The engine
    /// asks only when the app said nothing is selected (a `Route::Command`); a copy that found
    /// nothing still says "Select text first". A draft's words ("make it shorter") are also an
    /// edit's, so they win only when `proved_empty`, not in a secure field (security review of
    /// PR 521).
    pub fn wins_over_edit(&self, text: &str, proved_empty: bool) -> bool {
        let rows = self.table.rows_said(text);
        rows.contains(&crate::mail::summary::SUMMARY_ROW)
            || (proved_empty
                && rows.contains(&crate::mail::summary::DRAFT_REPLY)
                && self.handler.in_mail_thread())
    }

    /// Whether words said over a selection are a command rather than an edit (R-5): a keyword
    /// row other than questions matches ("create a ticket for this", "remind me about this").
    /// The engine asks only when the words do not read as an edit.
    pub fn is_command(&self, text: &str) -> bool {
        self.table
            .rows_said(text)
            .iter()
            // A draft in a mail thread is only for Chat (spec 381 R-23): over a selection its
            // words stay an edit, as before 0.3.
            .any(|row| *row != "question" && *row != crate::mail::summary::DRAFT_REPLY)
    }
}
