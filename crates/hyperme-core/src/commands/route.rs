//! The router (spec 27, R-1 to R-6): decides from the transcript, the command key and whether
//! text is selected whether a dictation is pasted, edits the selection, or is a command.
//!
//! It runs on the transcript after the dictionary (spec 93), whose default entry turns the
//! name's misheard forms (listed in [`crate::dictionary::name_term`]) into [`NAME`] (R-4). So
//! the router only looks for [`NAME`] itself, and for the program's full name [`FULL_NAME`]
//! (issue 722: the owner, 8 December 2026, "Yes, both names"). Removing a heard form on the Dictionary page stops
//! that form routing only for forms the user added; the built-in ones always apply (issue 607).
//! A pure function that reads at most the first few words: well under 1 ms (R-6).

use crate::dictionary::{NAME, key};

/// What a dictation is routed to (R-1 to R-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Pasted as today (R-3).
    Dictation,
    /// A voice edit of the selection (R-5, spec 151): the instruction, the name stripped.
    ///
    /// Until stage 1 exists (slice 3), every command with a selection is an edit, as in spec
    /// 151, R-2. Stage 1 then sends one it does not read as an edit on as a command with the
    /// selection as context (R-5, R-17).
    Edit { instruction: String },
    /// A command (R-1, R-2): what was said after the name and any greeting.
    Command { text: String },
}

/// Words that may come before the name in the first three words (R-2): "Hey Hyper", "Oye
/// Hyper", "OK Hyper". Folded: lower case, no accents.
const GREETINGS: &[&str] = &[
    "hey", "hi", "hello", "ok", "okay", "oh", "eh", "ey", "oye", "hola",
];

/// The program's full name, which starts a command as [`NAME`] does, spoken or typed (issue 722,
/// AC-2). One word only: "Hyper me" heard as two is not the name, since "me" starts many Spanish
/// commands ("Hyper, me apuntas …").
pub const FULL_NAME: &str = "HyperMe";

/// How many words the name may come within (R-2).
const FIRST_WORDS: usize = 3;

/// Characters dropped between the name and the command: the comma or pause after it (spec 151,
/// R-5). An opening "¿" or "¡" stays with the command.
fn is_separator(c: char) -> bool {
    c.is_whitespace() || matches!(c, ',' | '.' | ':' | ';' | '!' | '-' | '–' | '—' | '…')
}

/// Routes a dictation. `transcript` is the text after the dictionary has run; `command_key` is
/// whether the command key was held; `selection` is whether text was selected (R-6).
pub fn route(transcript: &str, command_key: bool, selection: bool) -> Route {
    let text = match after_name(transcript) {
        Some(rest) => rest,
        None if command_key => transcript.trim(),
        None => return Route::Dictation,
    };
    // Nothing asked for (the name alone, or the key over silence): paste what was said, so
    // nothing is lost and no empty command or edit goes on.
    if text.is_empty() {
        return Route::Dictation;
    }
    let text = text.to_owned();
    if selection {
        Route::Edit { instruction: text }
    } else {
        Route::Command { text }
    }
}

/// The text after the name ([`NAME`] or [`FULL_NAME`]) when the name comes in the first [`FIRST_WORDS`] words with only
/// greetings before it, with any "please" or "por favor" after it and the separators around
/// them dropped (R-2). `None` when the name is not there (R-3).
fn after_name(transcript: &str) -> Option<&str> {
    let names = [key(NAME), key(FULL_NAME)];
    let mut from = 0;
    for _ in 0..FIRST_WORDS {
        let (start, end) = next_word(transcript, from)?;
        let word = key(&transcript[start..end]);
        if names.contains(&word) {
            let end = after_please(transcript, end);
            return Some(
                transcript[end..]
                    .trim_start_matches(is_separator)
                    .trim_end(),
            );
        }
        if !GREETINGS.contains(&word.as_str()) {
            return None;
        }
        from = end;
    }
    None
}

/// Skips a "please" or "por favor" right after the name ("Hyper por favor, apunta leche").
fn after_please(text: &str, from: usize) -> usize {
    let word_at = |from| next_word(text, from).map(|(s, e)| (key(&text[s..e]), e));
    match word_at(from) {
        Some((w, end)) if w == "please" => end,
        Some((w, end)) if w == "por" => match word_at(end) {
            Some((w, end)) if w == "favor" => end,
            _ => from,
        },
        _ => from,
    }
}

/// The byte range of the next word at or after `from`: letters and digits, with a hyphen or
/// apostrophe inside it ("hyper-local", "Hyper's") kept, so those are not the name.
fn next_word(text: &str, from: usize) -> Option<(usize, usize)> {
    let rest = &text[from..];
    let start = from + rest.find(char::is_alphanumeric)?;
    let mut end = start;
    let mut chars = text[start..].char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let inside = matches!(c, '-' | '\'' | '’')
            && chars
                .peek()
                .is_some_and(|&(_, next)| next.is_alphanumeric());
        if !c.is_alphanumeric() && !inside {
            break;
        }
        end = start + at + c.len_utf8();
    }
    Some((start, end))
}
