//! What the user asked, in their own words (specs/922-hyper-agent, R-19). The words of a question may
//! leave in the agent's searches, so a text of another origin (an answer, the selected text, something
//! that was read) must never be kept as one. [`HisWords`] can be made only here, from what holds a
//! question; the agent and the ways to it take nothing else.

use hyperme_core::commands::questions::Question;
use hyperme_platform::history::Turn;

use crate::pill::AnswerView;

/// A question as the user typed or said it.
#[derive(Clone, Copy)]
pub(crate) struct HisWords<'a> {
    text: &'a str,
    /// Said in the dictation that asks it, not typed or asked again.
    aloud: bool,
}

impl<'a> HisWords<'a> {
    /// What a box of HyperMe held when the user sent it, or the words of a command they gave. The one
    /// way in that takes any text: never call it with anything else.
    pub(crate) fn typed(text: &'a str) -> Self {
        Self { text, aloud: false }
    }

    /// A spoken question: the transcript, never the selection it came with.
    pub(crate) fn said(question: &'a Question) -> Self {
        Self {
            text: &question.text,
            aloud: true,
        }
    }

    /// The question of a kept turn, asked again: never its answer.
    pub(crate) fn again(turn: &'a Turn) -> Self {
        Self::typed(&turn.question)
    }

    /// The question an answer card shows as its title: never its text.
    pub(crate) fn on_card(card: &'a AnswerView) -> Self {
        Self::typed(&card.title)
    }

    pub(crate) fn as_str(self) -> &'a str {
        self.text
    }

    /// Whether a dictation asks it now: its stop key is then the last one that counts (spec 922, R-33).
    pub(crate) fn aloud(self) -> bool {
        self.aloud
    }
}
