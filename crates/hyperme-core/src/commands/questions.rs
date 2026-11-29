//! Questions said to Hyper (specs/27-voice-commands, R-13 "Read", R-18; spec 271): the engine
//! routes a command that is a question to a [`QuestionHandler`] and does not answer it itself.
//! The handler lives in the app (the Chat thread, the day question, the answer card); the engine
//! only hands over the words and ends the dictation with a state the pill knows.
//!
//! Given to the engine only while the 0.2 preview switch is on, like voice edits.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use super::keywords::{KeywordTable, Stage1};
use super::tools::{ToolClass, ToolRegistry};
use crate::config::Config;
use crate::traits::DictationId;

/// What the handler is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The question with the name stripped ("what's on today").
    pub text: String,
    /// The dictation's history entry, while its audio is still there. The handler copies what
    /// it keeps (the audio moves to the thread, spec 27 R-28 as amended); the engine discards the
    /// entry once [`QuestionHandler::ask`] returns, so a question leaves no history item. `None`
    /// when the history could not be written.
    pub dictation: Option<DictationId>,
    /// The selected text, when the app said what is selected: what "this" means (R-17).
    pub selection: Option<String>,
    /// The frontmost app's name.
    pub app: Option<String>,
}

/// How the question ended, for the pill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The answer is shown (the handler's card); the pill says "Answered".
    Answered,
    /// The message names what failed and never holds a key.
    Failed(String),
    /// The user closed it before the answer.
    Cancelled,
}

/// Answers a question. Implemented in the app; tests use fakes. Esc on the pill drops the
/// future, which cancels the question.
pub trait QuestionHandler: Send + Sync {
    fn ask(&self, question: Question) -> Pin<Box<dyn Future<Output = Asked> + Send + '_>>;
}

/// Questions, while the 0.2 preview is on: the handler, and what tells a question apart.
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
    /// Questions for `config`, or `None` while the 0.2 preview switch is off.
    pub fn from_config(config: &Config, handler: Arc<dyn QuestionHandler>) -> Option<Questions> {
        crate::preview::v0_2(config).then(|| Questions {
            handler,
            table: KeywordTable::new(&config.commands.keywords),
            registry: ToolRegistry::built_in(),
        })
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
