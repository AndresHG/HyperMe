//! The router (spec 27, R-1 to R-6): decides from the transcript, the command key and whether
//! text is selected whether a dictation is pasted, edits the selection, or is a command.
//!
//! It runs on the transcript after the dictionary (spec 93), whose default entry turns the
//! name's misheard forms (listed in [`crate::dictionary::name_term`]) into [`NAME`] (R-4). So
//! the router only looks for [`NAME`] itself, and for the program's full name [`FULL_NAME`]
//! (issue 722: the owner, 8 December 2026, "Yes, both names"). Removing a heard form on the Dictionary page stops
//! that form routing only for forms the user added; the built-in ones always apply (issue 607).
//! Speech also writes the name in forms no list holds ("Kyper", "Haipper"), so a first word with
//! the name's sound counts as the name too ([`sounds_like_name`], issue 1021), and the full name
//! as speech writes it ("Hyper-me", "Hyper me, …") counts as [`FULL_NAME`] (issue 969).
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
/// AC-2). Written as one word or as "Hyper-me"; heard as two words it counts only as "Hyper me,"
/// with a pause mark right after "me" ([`after_me`], issue 969), since "me" starts many Spanish
/// commands ("Hyper, me apuntas …", "Hyper me apuntas …").
pub const FULL_NAME: &str = "HyperMe";

/// Real words with the name's sound pattern ([`sounds_like_name`]), which stay dictation (issue
/// 1021): every word the pattern matches, besides the name's own forms, in `/usr/share/dict/words`
/// and in LibreOffice's hunspell lists `es_ES`, `en_US` and `en_GB` (17 December 2026), and the
/// words and names the two reviews of PR 1022 found (kyber, Kippur, Ibar and others).
const NAME_SHAPED_WORDS: &[&str] = &[
    "cypre", "gibber", "giber", "gipper", "gypper", "hipper", "jibber", "jipper", "kibber",
    "kipper", "cyber", "cybers", "ciber", "cibers", "kyber", "kybers", "hipar", "jaipur", "kippur",
    "hibor", "kiper", "kaiber", "ibar", "ibor", "ipar", "iber", "gyber", "eibar", "gibar",
];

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
        None if command_key => transcript[after_please(transcript, 0)..]
            .trim_start_matches(is_separator)
            .trim_end(),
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
    let full = [key(FULL_NAME), "hyper-me".to_owned()];
    let mut from = 0;
    for _ in 0..FIRST_WORDS {
        let (start, end) = next_word(transcript, from)?;
        let word = key(&transcript[start..end]);
        // A near form counts only after a greeting or before a pause mark, as one says a name
        // ("Kyper, apunta …"); "Cyber Monday deals …" has neither (issue 1021, AC-3).
        let near = sounds_like_name(&word) && (from > 0 || pause_after(transcript, end));
        let short = word == key(NAME) || near;
        if short || full.contains(&word) {
            let end = if short {
                after_me(transcript, end)
            } else {
                end
            };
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

/// Whether a folded word has the name's sound (issue 1021, AC-3): an optional opening h, j, k, g
/// or c; then ai, ay, ae, ei, ey, i or y; then p, pp, b or bb; then er, ers, ar, or, ir, ur or
/// re. That covers the listed forms ("Jaiper", "Aiper", "Hayper") and those no list holds
/// ("Kyper", "Haipper", "Hyber"). [`after_name`] takes it as the name only after a greeting or
/// before a pause mark. Edit distance was weighed and dropped: one edit from the forms also
/// reaches piper, viper, wiper and hiker, two edits reach 418 English words. Real words of the
/// pattern's shape are left out ([`NAME_SHAPED_WORDS`]).
fn sounds_like_name(word: &str) -> bool {
    if NAME_SHAPED_WORDS.contains(&word) {
        return false;
    }
    let rest = word.strip_prefix(['h', 'j', 'k', 'g', 'c']).unwrap_or(word);
    let Some(rest) = ["ai", "ay", "ae", "ei", "ey", "i", "y"]
        .iter()
        .find_map(|n| rest.strip_prefix(n))
    else {
        return false;
    };
    let Some(rest) = ["pp", "bb", "p", "b"]
        .iter()
        .find_map(|c| rest.strip_prefix(c))
    else {
        return false;
    };
    ["er", "ers", "ar", "or", "ir", "ur", "re"].contains(&rest)
}

/// Whether a pause mark (a separator that is not a space) comes right after byte `end`.
fn pause_after(text: &str, end: usize) -> bool {
    text[end..]
        .chars()
        .next()
        .is_some_and(|c| !c.is_whitespace() && is_separator(c))
}

/// Skips the "me" of the full name heard as two words, "Hyper me, …" (issue 969, AC-4): only
/// when nothing but spaces comes between the two words and a pause mark follows "me", so a
/// Spanish "Hyper, me apuntas …" or "Hyper me apuntas …" keeps its "me".
fn after_me(text: &str, from: usize) -> usize {
    let Some((start, end)) = next_word(text, from) else {
        return from;
    };
    if key(&text[start..end]) == "me"
        && text[from..start].trim().is_empty()
        && pause_after(text, end)
    {
        end
    } else {
        from
    }
}

/// Skips a "please" or "por favor" right after the name ("Hyper por favor, apunta leche"), or first
/// with the command key.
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
