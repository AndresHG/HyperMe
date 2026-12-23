//! Voice edits of the selection (specs/151-voice-edits): the rules that need no model and no
//! OS, so they are tested on every platform. Whether a dictation is an edit at all is the spec
//! 27 router's call ([`crate::commands::route`], spec 151 R-2 to R-5, amended 29 November 2026).
//!
//! - [`length`]: the selection's size against the limit (R-10).
//! - [`deadline`]: how long the edit may take, growing with the selection (R-24).
//! - [`fit`]: the model's answer made ready to paste: the not-an-edit marker (R-16), quotes or
//!   a code fence the model wrapped it in (R-11), and the selection's outer white space (R-14).

use std::time::Duration;

use crate::config;

/// What the edit prompt answers when the instruction is not a change to the selection (R-16).
pub const MARKER: &str = "<<NOT_AN_EDIT>>";

/// The words in a text: runs of characters between white space.
pub fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// Whether a selection may be sent (R-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    /// Within the limit, with its word count for the deadline and the timing line.
    Fits(usize),
    /// Over the limit: never sent. The count is for the pill's message.
    TooLong(usize),
}

/// The selection's length against `edit.max_words` (R-10).
pub fn length(selection: &str, edit: &config::Edit) -> Length {
    let n = words(selection);
    if n as u64 > edit.max_words {
        Length::TooLong(n)
    } else {
        Length::Fits(n)
    }
}

/// The edit's deadline for a selection of `words` words (R-24): the base, plus the per-100-words
/// share, at most the cap.
pub fn deadline(words: usize, edit: &config::Edit) -> Duration {
    grown(
        words,
        edit.deadline_ms,
        edit.deadline_ms_per_100_words,
        edit.deadline_max_ms,
    )
}

/// A deadline that grows with the text: `base_ms`, plus `per_100_ms` for each 100 words, at most
/// `max_ms`. A dictation's cleanup shares it (#1233 AC-8).
pub(crate) fn grown(words: usize, base_ms: u64, per_100_ms: u64, max_ms: u64) -> Duration {
    let grown = base_ms.saturating_add((words as u64).saturating_mul(per_100_ms) / 100);
    Duration::from_millis(grown.min(max_ms))
}

/// What the model's answer comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The replacement, ready to paste.
    Text(String),
    /// The model judged the instruction is not an edit of the selection (R-16).
    NotAnEdit,
    /// Nothing came back: never pasted (R-25).
    Empty,
}

/// Pairs of quotes a model may wrap its whole answer in.
const QUOTES: &[(char, char)] = &[
    ('"', '"'),
    ('\'', '\''),
    ('“', '”'),
    ('‘', '’'),
    ('«', '»'),
    ('`', '`'),
];

/// Makes the model's `answer` ready to paste over `selection`.
///
/// The marker is an exact match on the trimmed answer. One pair of wrapping quotes, or one code
/// fence, is dropped only when the selection was not wrapped the same way. Then the selection's
/// leading and trailing white space replaces the answer's, so a selected line with its newline
/// is replaced by a line with its newline (R-14).
pub fn fit(answer: &str, selection: &str) -> Answer {
    let trimmed = answer.trim();
    if trimmed == MARKER {
        return Answer::NotAnEdit;
    }
    // A selection of only white space has nothing to edit; its outer space would be the whole
    // of it twice (review of PR 320). The engine never sends one; this guards the rule itself.
    if selection.trim().is_empty() {
        return Answer::Empty;
    }
    let inner = selection.trim();
    let mut text = trimmed;
    if !inner.starts_with("```")
        && let Some(body) = unfence(text)
    {
        text = body;
    } else if let Some(body) = unquote(text).filter(|_| unquote(inner).is_none()) {
        text = body;
    }
    let text = text.trim();
    if text.is_empty() {
        return Answer::Empty;
    }
    let lead = &selection[..selection.len() - selection.trim_start().len()];
    let trail = &selection[selection.trim_end().len()..];
    Answer::Text(format!("{lead}{text}{trail}"))
}

/// The body of a text that is one code fence, with or without a language after the opening.
fn unfence(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("```")?.strip_suffix("```")?;
    let (first, body) = rest.split_once('\n')?;
    // The opening line may name a language ("```markdown"); anything else is not a fence.
    first
        .chars()
        .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        .then_some(body)
}

/// The inside of a text wrapped in one pair of quotes, when no other quote of that kind is in
/// it ("He said "no" and "yes"" is not wrapped).
fn unquote(text: &str) -> Option<&str> {
    QUOTES.iter().find_map(|&(open, close)| {
        let inside = text.strip_prefix(open)?.strip_suffix(close)?;
        (!inside.contains(open) && !inside.contains(close)).then_some(inside)
    })
}

/// Whether a command said with nothing selected reads as an edit: its first word is one of
/// `verbs` ("make this shorter", "traduce esto"), folded as the dictionary folds. Interim, until
/// spec 27's command path takes every command (spec 151 R-4; coordinator, 29 November 2026).
pub fn reads_as_edit(command: &str, verbs: &[String]) -> bool {
    command
        .split(|c: char| !c.is_alphanumeric())
        .find(|w| !w.is_empty())
        .is_some_and(|first| {
            let first = crate::dictionary::key(first);
            verbs.iter().any(|v| crate::dictionary::key(v) == first)
        })
}
