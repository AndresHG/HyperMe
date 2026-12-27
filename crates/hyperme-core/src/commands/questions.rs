//! Questions said to Hyper (specs/27-voice-commands, R-13 "Read", R-18; spec 271): the engine
//! routes a command that is a question to a [`QuestionHandler`] and does not answer it itself.
//! The handler lives in the app (the Chat thread, the day question, the answer card); the engine
//! only hands over the words and ends the dictation with a state the pill knows.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::keywords::{KeywordTable, Stage1};
use super::tools::{ToolClass, ToolRegistry};
use crate::config::Config;
use crate::traits::DictationId;

/// Set by the handler once its thread holds the question (words and audio), so the engine
/// knows it even when it drops the handler's future on Esc or at the [`BACKSTOP`]: it then
/// discards the history entry instead of keeping a second copy for Retry (review of PR 338).
#[derive(Debug, Clone, Default)]
pub struct Kept {
    held: Arc<AtomicBool>,
    goes_on: Arc<AtomicBool>,
}

impl Kept {
    /// The handler holds the question now.
    pub fn set(&self) {
        self.held.store(true, Ordering::SeqCst);
    }

    pub fn get(&self) -> bool {
        self.held.load(Ordering::SeqCst)
    }

    /// [`Kept::set`], and the answer goes on without the engine, which is free to record again:
    /// the agent's, which may take 20 s (spec 922, R-2).
    pub fn set_and_go_on(&self) {
        self.set();
        self.goes_on.store(true, Ordering::SeqCst);
    }

    pub fn goes_on(&self) -> bool {
        self.goes_on.load(Ordering::SeqCst)
    }
}

impl PartialEq for Kept {
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}

impl Eq for Kept {}

/// What the handler is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The question with the name stripped ("what's on today").
    pub text: String,
    /// The dictation's history entry, while its audio is still there. A handler that keeps the
    /// question copies what it needs (the audio moves to the thread, spec 27 R-28 as amended)
    /// and says so in [`Asked`]; only then does the engine discard the entry, so a question the
    /// handler has leaves no history item, and one it does not have is never lost. `None` when
    /// the history could not be written.
    pub dictation: Option<DictationId>,
    /// The selected text, when the app said what is selected and the words refer to it: what
    /// "this" means (R-17, [`super::refers`]).
    pub selection: Option<String>,
    /// The frontmost app's name.
    pub app: Option<String>,
    /// The handler sets it once its thread holds the question.
    pub kept: Kept,
    /// The router gave it to the agent, not to Chat (spec 922, R-2).
    pub work_it_out: bool,
}

/// How the question ended, for the pill, and whether the handler kept it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The answer is shown (the handler's card) and the question is kept in its thread; the
    /// pill says "Answered".
    Answered,
    /// The message names what failed and never holds a key. `kept`: the handler holds the
    /// question (its words and audio) in its thread, failure included.
    Failed { message: String, kept: bool },
    /// The user closed it before the answer. `kept` as for `Failed`.
    Cancelled { kept: bool },
}

impl Asked {
    /// The handler holds the question, so the engine may discard the history entry.
    pub fn kept(&self) -> bool {
        match self {
            Asked::Answered => true,
            Asked::Failed { kept, .. } | Asked::Cancelled { kept } => *kept,
        }
    }
}

/// How long the engine waits for a handler before it gives up (R-20, a backstop only). The
/// handler bounds itself (spec 271: 6 s to the first word, and between words), so this is
/// longer than any streamed answer.
pub const BACKSTOP: std::time::Duration = std::time::Duration::from_secs(120);

/// Answers a question. Implemented in the app; tests use fakes. Esc on the pill drops the
/// future, which cancels the question; so does the engine's [`BACKSTOP`]. A dropped question
/// counts as kept only if the handler set [`Question::kept`] before it was dropped. One kept with
/// [`Kept::set_and_go_on`] goes on by itself: from then on only the handler's own cancel, or the
/// backstop, ends it.
pub trait QuestionHandler: Send + Sync {
    fn ask(&self, question: Question) -> Pin<Box<dyn Future<Output = Asked> + Send + '_>>;
}

/// Questions: the handler, and what tells a question apart.
pub struct Questions {
    pub handler: Arc<dyn QuestionHandler>,
    table: KeywordTable,
    registry: ToolRegistry,
}

impl std::fmt::Debug for Questions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Questions").finish_non_exhaustive()
    }
}

impl Questions {
    /// Questions for `config`.
    pub fn from_config(config: &Config, handler: Arc<dyn QuestionHandler>) -> Questions {
        Questions {
            handler,
            table: KeywordTable::new(&config.commands.keywords),
            registry: ToolRegistry::built_in(),
        }
    }

    /// Whether `command` (the name stripped) is a question: stage 1 picks a keyword row whose
    /// tools only read (`answer`, `today`; R-8, R-13). Until the full command path (spec 27
    /// slice 6, PR B), a question the keywords miss is pasted as a dictation.
    pub fn is_question(&self, command: &str) -> bool {
        match self.table.stage1(&self.registry, command) {
            Stage1::Hit { tools, .. } => {
                let mut read = tools
                    .iter()
                    .filter(|name| name.as_str() != "just_dictation")
                    .filter_map(|name| self.registry.get(name))
                    .peekable();
                read.peek().is_some() && read.all(|tool| tool.class == ToolClass::Read)
            }
            Stage1::Miss { .. } => false,
        }
    }
}
