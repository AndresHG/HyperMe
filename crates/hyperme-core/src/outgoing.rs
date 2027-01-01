//! What may leave in a call's arguments: the comparison the deep runs (spec 507, R-14a to R-14c)
//! and Hyper's own agent (spec 922, R-19) share. It finds copied text, addresses and keys, however
//! they are spelled, and cannot find text that was reworded. Which texts are compared, and which words
//! may go all the same, is the caller's.

use std::collections::{BTreeMap, HashSet};

use percent_encoding::percent_decode_str;
use serde_json::Value;
use unicode_general_category::{GeneralCategory, get_general_category};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

mod request;

pub use request::*;

/// Copied text is this many characters of it, or more.
const COPIED: usize = 20;
/// The least that is left of [`COPIED`] characters without the spaces between them.
const LEAST: usize = COPIED / 2;
/// The most of a run of characters that is compared: a few letters fold to more than one.
const MOST: usize = COPIED + 4;
/// How much read text is kept to compare, before the forms [`readings`] adds, a few times as
/// much at worst. Past it nothing more may leave.
pub(crate) const KEPT: usize = 20 * 1024 * 1024;
/// How many digits a phone number has, and how many of its last ones tell it apart.
const PHONE: std::ops::RangeInclusive<usize> = 7..=15;
const PHONE_END: usize = 8;

/// The start of keys and tokens whose maker marks them (R-14a).
pub(crate) const KEY_STARTS: &[&str] = &[
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "rk_test_",
    "whsec_",
    "gsk_",
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xoxa-",
    "xoxb-",
    "xoxp-",
    "xoxr-",
    "xoxs-",
    "xoxe-",
    "xapp-",
    "AKIA",
    "ASIA",
    "AIza",
    "ya29.",
    "eyJ",
    "npm_",
    "pypi-",
    "hf_",
    "lin_api_",
    "lin_oauth_",
    "SG.",
    "GOCSPX-",
    "dop_v1_",
    "xkeysib-",
    "shpat_",
    "AGE-SECRET-KEY-",
];

/// Those of [`KEY_STARTS`] that ordinary words and names end in too (`task-`, `network_live_`, `keyJson`).
const WORD_ENDS: &[&str] = &[
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "rk_test_",
    "ghs_",
    "ghu_",
    "xapp-",
    "AKIA",
    "ASIA",
    "ya29.",
    "eyJ",
    "npm_",
    "pypi-",
    "lin_api_",
    "lin_oauth_",
    "SG.",
];

/// What was read, each text in every form a copy of it may take, with where it came from.
pub(crate) struct Kept<S> {
    pub(crate) texts: Vec<(S, String)>,
    pub(crate) bytes: usize,
    /// The end of what each tool answered so far: a file read a few lines at a time is one text.
    ends: BTreeMap<String, String>,
}

impl<S> Default for Kept<S> {
    fn default() -> Self {
        Self {
            texts: Vec::new(),
            bytes: 0,
            ends: BTreeMap::new(),
        }
    }
}

impl<S: Clone> Kept<S> {
    /// Keeps what `tool` answered in each of its `forms`, unless there is more than can be kept.
    pub(crate) fn add(
        &mut self,
        from: &S,
        tool: String,
        text: &str,
        forms: fn(&str) -> Vec<String>,
    ) {
        self.bytes = self.bytes.saturating_add(text.len());
        if self.full() {
            return;
        }
        for text in forms(text) {
            self.texts.push((from.clone(), text));
        }
        let end = self.ends.entry(tool).or_default();
        let seam = format!("{end}\n{}", first(text));
        *end = last(&format!("{end}\n{}", last(text))).to_owned();
        for text in forms(&seam) {
            self.texts.push((from.clone(), text));
        }
    }

    /// Whether more was read than is kept to compare.
    pub(crate) fn full(&self) -> bool {
        self.bytes > KEPT
    }
}

/// How much of two answers is put together where they meet, in characters.
const SEAM: usize = 1024;

/// The first [`SEAM`] characters of a text.
fn first(text: &str) -> &str {
    let end = text.char_indices().nth(SEAM);
    end.map_or(text, |(at, _)| &text[..at])
}

/// The last ones, and one more.
fn last(text: &str) -> &str {
    let start = text.char_indices().rev().nth(SEAM);
    start.map_or(text, |(at, _)| &text[at..])
}

/// Whether nobody sees a character, or sees only a gap: what Unicode says a screen may ignore
/// (Default_Ignorable_Code_Point), the empty Braille pattern, the mark of an object, and by kind every
/// format, control, private or unassigned one, which fonts draw as nothing or not. Text can be
/// written in them. Spaces and line breaks are not among them.
pub fn unseen(c: char) -> bool {
    matches!(c,
        '\u{34F}' | '\u{115F}' | '\u{1160}' | '\u{17B4}' | '\u{17B5}' | '\u{180B}'..='\u{180F}'
        | '\u{2800}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FFA0}' | '\u{FFFC}'
        | '\u{E0000}'..='\u{E0FFF}')
        || (!c.is_whitespace()
            && matches!(
                get_general_category(c),
                GeneralCategory::Control
                    | GeneralCategory::Format
                    | GeneralCategory::PrivateUse
                    | GeneralCategory::Unassigned
            ))
}

/// Whether text holds what the user may not see on a card, each accent joined to its letter first.
/// By what is known to show, not by what is known to hide: a review found over fifty characters
/// that pile up on one place and are no marks to Unicode.
fn hides(text: &str) -> bool {
    text.nfc().any(|c| unseen(c) || !shows_by_itself(c))
}

/// Whether a character always takes a place of its own: the letters of Latin, Greek, Cyrillic,
/// Chinese, Japanese and Korean, figures, signs and emoji, and no mark that goes on another.
/// The other scripts are written with such marks, and are left out.
fn shows_by_itself(c: char) -> bool {
    let known = matches!(c,
        '\0'..='\u{24F}' | '\u{370}'..='\u{52F}' | '\u{1E00}'..='\u{1FFF}'
        | '\u{2010}'..='\u{205E}' | '\u{2070}'..='\u{20CF}' | '\u{2100}'..='\u{27BF}'
        | '\u{2900}'..='\u{2BFF}' | '\u{3001}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}'
        | '\u{AC00}'..='\u{D7A3}' | '\u{FF01}'..='\u{FF60}' | '\u{FFFD}' | '\u{1F000}'..='\u{1FAFF}'
        | '\u{20000}'..='\u{323AF}');
    let mark = matches!(
        get_general_category(c),
        GeneralCategory::NonspacingMark
            | GeneralCategory::EnclosingMark
            | GeneralCategory::SpacingMark
    );
    c.is_whitespace() || (known && !mark)
}

/// Every string and number of a call's arguments, then the names of its fields: a text split
/// over two arguments stays in one piece, if their names stand in its order.
pub(crate) fn strings(value: &Value) -> Vec<String> {
    let (mut out, mut names) = parts(value);
    out.append(&mut names);
    out
}

/// The strings and numbers, and the names.
fn parts(value: &Value) -> (Vec<String>, Vec<String>) {
    fn walk(value: &Value, out: &mut Vec<String>, names: &mut Vec<String>) {
        match value {
            Value::String(text) => out.push(text.clone()),
            Value::Number(number) => out.push(number.to_string()),
            Value::Array(items) => items.iter().for_each(|item| walk(item, out, names)),
            Value::Object(fields) => {
                for (name, item) in fields {
                    names.push(name.clone());
                    walk(item, out, names);
                }
            }
            Value::Null | Value::Bool(_) => {}
        }
    }
    let (mut out, mut names) = (Vec::new(), Vec::new());
    walk(value, &mut out, &mut names);
    (out, names)
}

/// The same, each also percent-decoded when that changes it, since a tool may do so.
pub(crate) fn texts(value: &Value) -> Vec<String> {
    let mut texts = strings(value);
    let more: Vec<String> = texts
        .iter()
        .map(|text| (decoded(text).0, text))
        .filter(|(decoded, text)| decoded != *text)
        .map(|(decoded, _)| decoded)
        .collect();
    texts.extend(more);
    texts
}

/// Percent-encoded more often than anyone does.
#[derive(Debug)]
pub(crate) struct Unreadable;

/// The arguments of a call that leaves the program, ready to compare.
pub(crate) struct Outgoing {
    /// Each string, percent-decoded.
    pub(crate) texts: Vec<String>,
    /// The plain form (`Ａ` as `A`) of each that has another, to look for keys in besides `texts`: not
    /// instead, since a plain form can also join words to a key. An accent stands after its letter.
    folded: Vec<String>,
    /// The site a fetch of a deep run opens, or nothing.
    pub(crate) site: String,
    /// All of them joined, so text split over two arguments in this order is still found: without case or
    /// spacing.
    pub(crate) plain: Vec<char>,
    /// It [`hides`] something, as written or decoded.
    pub(crate) hidden: bool,
}

impl Outgoing {
    pub(crate) fn new(input: &Value) -> Result<Outgoing, Unreadable> {
        Self::of(&strings(input))
    }

    fn of(strings: &[String]) -> Result<Outgoing, Unreadable> {
        let mut texts = Vec::new();
        let mut hidden = false;
        for text in strings {
            hidden |= hides(text);
            let (text, whole) = decoded(text);
            hidden |= hides(&text);
            if !whole {
                return Err(Unreadable);
            }
            texts.push(text);
        }
        let plain: Vec<char> = texts
            .iter()
            .flat_map(|text| text.chars())
            .flat_map(plain)
            .filter(|c| !spacing(*c))
            .collect();
        let folded = texts
            .iter()
            .filter_map(|text| {
                let folded: String = text.nfkd().collect();
                (folded != *text).then_some(folded)
            })
            .collect();
        Ok(Outgoing {
            texts,
            folded,
            site: String::new(),
            plain,
            hidden,
        })
    }

    /// The first of `texts` that a copy in it comes from. The words of `excused` may go, wherever else
    /// they stand; what goes on past them may not.
    pub(crate) fn copied<'t, K>(
        &self,
        texts: impl Iterator<Item = (K, &'t String)> + Clone,
        excused: &[String],
    ) -> Option<K> {
        Self::any_copied(&[(std::slice::from_ref(self), excused)], texts)
    }

    /// The same for any of several, each by itself and each group with its own excused words, in one
    /// pass over `texts`.
    pub(crate) fn any_copied<'t, K>(
        groups: &[(&[Outgoing], &[String])],
        texts: impl Iterator<Item = (K, &'t String)> + Clone,
    ) -> Option<K> {
        // Twice: as written, since a table or a password has few letters, and by letters and digits
        // alone, since any mark may stand between words in an address (`the-first-words`).
        let written: fn(char) -> bool = |c| !spacing(c);
        [written, char::is_alphanumeric]
            .into_iter()
            .find_map(|compared| {
                let compared_of = |sent: &Outgoing| -> Vec<char> {
                    let sent = sent.plain.iter().copied();
                    sent.filter(|c| compared(*c)).collect()
                };
                let groups: Vec<(Vec<Vec<char>>, &[String])> = groups
                    .iter()
                    .map(|(all, excused)| (all.iter().map(compared_of).collect(), *excused))
                    .collect();
                let mut wanted: HashSet<&[char]> = HashSet::new();
                for (all, excused) in &groups {
                    let mut own: HashSet<&[char]> =
                        all.iter().flat_map(|sent| runs(sent)).collect();
                    for text in *excused {
                        let text: Vec<char> = decoded(text).0.chars().flat_map(plain).collect();
                        let text: Vec<char> = text.into_iter().filter(|c| compared(*c)).collect();
                        for words in runs(&text) {
                            own.remove(words);
                        }
                    }
                    wanted.extend(own);
                }
                texts
                    .clone()
                    .find(|(_, text)| shares_run(&wanted, text, compared))
                    .map(|(from, _)| from)
            })
    }

    /// The private keys in it, and the tokens their maker marks.
    pub(crate) fn marked_keys(&self) -> Vec<&str> {
        let mut found = Vec::new();
        let written = self.texts.iter().map(|text| (text, false));
        for (text, folded) in written.chain(self.folded.iter().map(|text| (text, true))) {
            found.extend(text.find("-----BEGIN").map(|at| &text[at..]));
            for start in KEY_STARTS {
                found.extend(text.match_indices(start).filter_map(|(at, _)| {
                    let mut before = text[..at].chars().rev();
                    // In a plain form the accent of a word's last letter stands between them (`Gdańsk-`).
                    let before = before.find(|c| !(folded && is_combining_mark(*c)));
                    let after = &text[at + start.len()..];
                    let tail = &after[..after.find(|c| !key_letter(c)).unwrap_or(after.len())];
                    let after_a_word = before.is_some_and(char::is_alphanumeric);
                    let key = if after_a_word && WORD_ENDS.contains(start) {
                        tail.split(|c: char| !c.is_ascii_alphanumeric())
                            .any(is_key_body)
                    } else {
                        // Small letters alone are words: `sk-bratislava`, `hf_transfer`.
                        tail.len() >= 8
                            && tail.contains(|c: char| c.is_ascii_digit() || c.is_ascii_uppercase())
                    };
                    key.then(|| &text[at..at + start.len() + tail.len()])
                }));
            }
        }
        found
    }

    /// The long random strings in them: a key with no mark, or an id.
    pub(crate) fn random(&self) -> Vec<&str> {
        self.texts
            .iter()
            .chain(&self.folded)
            .flat_map(|text| {
                text.split(|c| !key_letter(c))
                    .chain(text.split(|c| !(key_letter(c) || c == '/')))
                    // Words joined to a key (`release-notes-<key>`) would make it change less.
                    .chain(text.split(|c: char| !c.is_ascii_alphanumeric()))
            })
            .filter(|piece| is_random(piece))
            .collect()
    }
}

/// Every run of [`LEAST`] to [`MOST`] characters, to look up.
fn runs(sent: &[char]) -> impl Iterator<Item = &[char]> {
    (LEAST..=MOST).flat_map(move |length| sent.windows(length))
}

/// Letters of a key or token.
fn key_letter(c: char) -> bool {
    c.is_ascii_alphanumeric() || "+_=-".contains(c)
}

/// How many digits and letters a piece has, and how often it changes between capitals, small letters
/// and digits.
fn look(piece: &str) -> (usize, usize, usize) {
    let class = |c: char| match c {
        'a'..='z' => 1,
        'A'..='Z' => 2,
        '0'..='9' => 3,
        _ => 0,
    };
    let classes: Vec<u8> = piece.chars().map(class).collect();
    let digits = classes.iter().filter(|c| **c == 3).count();
    let letters = classes.iter().filter(|c| matches!(c, 1 | 2)).count();
    let changes = classes
        .windows(2)
        .filter(|pair| pair[0] != pair[1] && pair[0] != 0 && pair[1] != 0)
        .count();
    (digits, letters, changes)
}

/// Long, and changing as words do not.
fn is_random(piece: &str) -> bool {
    let (digits, letters, changes) = look(piece);
    let length = piece.chars().count();
    length >= 32
        && letters >= 4
        && ((digits >= 4 && changes * 5 >= length) || changes * 5 >= length * 2)
}

/// Letters and digits that a marked key has after its mark, and the rest of a word or a title does not
/// (`ReleaseNotes2026`, a date, a number): they change more, or have capitals
/// and no small letters.
fn is_key_body(piece: &str) -> bool {
    let (digits, letters, changes) = look(piece);
    let length = piece.len();
    let capitals = letters > 0 && !piece.contains(|c: char| c.is_ascii_lowercase());
    length >= 16
        && (capitals || changes * 5 >= length * 2 || (digits >= 4 && changes * 3 >= length))
}

/// Percent-decoded until nothing changes, and whether that came to an end.
pub(crate) fn decoded(text: &str) -> (String, bool) {
    let mut text = text.to_owned();
    for _ in 0..5 {
        let next = percent_decode_str(&text).decode_utf8_lossy().into_owned();
        if next == text {
            return (text, true);
        }
        text = next;
    }
    let whole = percent_decode_str(&text).decode_utf8_lossy() == text;
    (text, whole)
}

/// The forms of a result's text that a copy of it may take: as it came; without what Read
/// (`12\ttext`) and Grep (`file:12:text`, `file-12-text`, `12:text`) put before each line; and
/// each of them without the escapes of JSON (`\n`, `\u00f1`).
pub(crate) fn readings(text: &str) -> Vec<String> {
    /// Where the text after each `<mark><number><mark>` starts, and where the mark is.
    fn marks(line: &str, mark: char) -> Vec<(usize, usize)> {
        line.match_indices(mark)
            .filter_map(|(at, _)| {
                let rest = &line[at + 1..];
                let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
                (digits > 0 && rest[digits..].starts_with(mark)).then_some((at, at + digits + 2))
            })
            .collect()
    }
    /// The start of the text after a number that opens the line, when one of `ends` follows it.
    fn number(line: &str, ends: &str) -> Option<usize> {
        let rest = line.trim_start();
        let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let end = after.chars().next().filter(|c| ends.contains(*c))?;
        (after.len() < rest.len()).then(|| line.len() - after.len() + end.len_utf8())
    }
    // A name may hold `-2-` and a text `10:20:30`, so no one rule finds every start.
    let rules: [fn(&str) -> Option<usize>; 5] = [
        |line| number(line, "\t→"),
        |line| number(line, ":-"),
        |line| {
            let mut all = marks(line, ':');
            all.extend(marks(line, '-'));
            all.into_iter().min().map(|(_, start)| start)
        },
        |line| {
            let colon = marks(line, ':').first().copied();
            colon
                .or(marks(line, '-').last().copied())
                .map(|(_, start)| start)
        },
        |line| {
            let colon = line.find(':').unwrap_or(line.len());
            let dash = marks(&line[..colon], '-').pop();
            dash.or(marks(line, ':').first().copied())
                .map(|(_, start)| start)
        },
    ];
    let mut texts = vec![text.to_owned()];
    for rule in rules {
        let lines: Vec<&str> = text
            .lines()
            .map(|line| &line[rule(line).unwrap_or(0)..])
            .collect();
        let more = lines.join("\n");
        if more.len() + 1 < text.len() && !texts.contains(&more) {
            texts.push(more);
        }
    }
    let plain: Vec<String> = texts.iter().filter_map(|text| unescaped(text)).collect();
    texts.extend(plain);
    texts
}

/// Without the escapes of JSON, also of JSON in a string of JSON. None when there are none.
pub(crate) fn unescaped(text: &str) -> Option<String> {
    let once = |text: &str| {
        let mut out = String::with_capacity(text.len());
        let mut units: Vec<u16> = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find('\\') {
            if at > 0 {
                out.push_str(&String::from_utf16_lossy(&std::mem::take(&mut units)));
            }
            out.push_str(&rest[..at]);
            let after = &rest[at + 1..];
            let unit = after
                .strip_prefix('u')
                .and_then(|hex| u16::from_str_radix(hex.get(..4)?, 16).ok());
            if let Some(unit) = unit {
                units.push(unit);
                rest = &after[5..];
                continue;
            }
            out.push_str(&String::from_utf16_lossy(&std::mem::take(&mut units)));
            let Some(c) = after.chars().next() else {
                out.push('\\');
                rest = "";
                break;
            };
            match c {
                'n' | 'r' | 't' | 'b' | 'f' => out.push('\n'),
                '"' | '/' | '\\' => out.push(c),
                c => out.extend(['\\', c]),
            }
            rest = &after[c.len_utf8()..];
        }
        out.push_str(&String::from_utf16_lossy(&units));
        out.push_str(rest);
        out
    };
    let mut plain = text.contains('\\').then(|| once(text))?;
    for _ in 0..2 {
        if plain.contains('\\') {
            plain = once(&plain);
        }
    }
    (plain != text).then_some(plain)
}

/// Spaces, and the `+` that stands for one in an address.
fn spacing(c: char) -> bool {
    c.is_whitespace() || c == '+'
}

/// A character as it is compared: without case or accent, full-width and other forms made
/// plain, and nothing for one that no one sees, which could hide a copy.
pub(crate) fn plain(c: char) -> impl Iterator<Item = char> {
    use GeneralCategory::{Control, EnclosingMark, Format, NonspacingMark, SpacingMark};
    let ascii = c.is_ascii().then(|| c.to_ascii_lowercase());
    let other = (!c.is_ascii()).then(|| {
        std::iter::once(c)
            .nfkd()
            .flat_map(char::to_uppercase)
            .flat_map(char::to_lowercase)
            .map(ascii_digit)
    });
    ascii
        .into_iter()
        .chain(other.into_iter().flatten())
        .filter(|c| {
            c.is_whitespace()
                || c.is_ascii_graphic()
                || !(matches!(*c, '\u{115f}' | '\u{1160}' | '\u{2800}')
                    || matches!(
                        get_general_category(*c),
                        Control | Format | NonspacingMark | SpacingMark | EnclosingMark
                    ))
        })
}

/// `٣` as `3`: every script has its ten digits in a row.
fn ascii_digit(c: char) -> char {
    let is_digit = |c| get_general_category(c) == GeneralCategory::DecimalNumber;
    if c.is_ascii() || !is_digit(c) {
        return c;
    }
    let before =
        (1..10).take_while(|back| char::from_u32(u32::from(c) - back).is_some_and(is_digit));
    char::from_digit(before.count() as u32, 10).unwrap_or(c)
}

/// Whether [`COPIED`] characters in a row of `text` are in `runs`. A stretch of spaces counts
/// as one character, and is not compared.
fn shares_run(runs: &HashSet<&[char]>, text: &str, compared: fn(char) -> bool) -> bool {
    if runs.is_empty() {
        return false;
    }
    // How the runs begin, by the low bits of two characters: nearly every place of a text begins none, and
    // is passed over without hashing its run.
    let pair = |run: &[char]| ((run[0] as usize & 127) << 7) | (run[1] as usize & 127);
    let mut begins = vec![false; 1 << 14];
    for run in runs {
        begins[pair(run)] = true;
    }
    let text = decoded(text).0;
    // The characters compared, and where each character of the text starts among them. Kept
    // for a stretch of the text at a time, so a long text costs little memory.
    let mut run: Vec<char> = Vec::new();
    let mut starts: Vec<usize> = Vec::new();
    let mut space_before = false;
    let hit = |letters: &[char], starts: &[usize]| {
        (0..starts.len().saturating_sub(COPIED - 1)).any(|at| {
            let two = letters.get(starts[at]..starts[at] + 2);
            if !two.is_some_and(|two| begins[pair(two)]) {
                return false;
            }
            // Further on where few of them are compared, as in a table of figures.
            let enough = starts.partition_point(|start| *start < starts[at] + LEAST);
            let end = enough.max(at + COPIED);
            let end = starts.get(end).copied().unwrap_or(letters.len());
            let run = &letters[starts[at]..end.min(starts[at] + MOST)];
            run.len() >= LEAST && runs.contains(run)
        })
    };
    for c in text.chars() {
        let mut letters = plain(c).peekable();
        if letters.peek().is_none() {
            continue;
        }
        let space = c.is_whitespace();
        if space && space_before {
            continue;
        }
        space_before = space;
        starts.push(run.len());
        run.extend(letters.filter(|c| compared(*c)));
        if starts.len() == 1 << 16 {
            if hit(&run, &starts) {
                return true;
            }
            // What a run that starts here may still need.
            let last = run.len().saturating_sub(MOST);
            let keep = starts.partition_point(|start| *start < last);
            let keep = keep.min(starts.len() - COPIED);
            let from = starts[keep];
            run.drain(..from);
            starts.drain(..keep);
            starts.iter_mut().for_each(|start| *start -= from);
        }
    }
    hit(&run, &starts)
}

/// The email addresses in a text that [`plain`] made, as [`Outgoing`] would hold them: up to the
/// second part of the host, which every longer copy holds too (`bo@x.io.Thanks`).
pub(crate) fn emails(text: &str) -> Vec<String> {
    let part = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    text.match_indices('@')
        .filter_map(|(at, _)| {
            let before = &text[..at];
            let name = before
                .rfind(|c| !part(c))
                .map_or(before, |i| &before[i..])
                .trim_start_matches(|c: char| !c.is_alphanumeric());
            let mut host = text[at + 1..].split(|c: char| !(c.is_alphanumeric() || c == '-'));
            let (site, end) = (host.next()?, host.next()?);
            let dot = text[at + 1 + site.len()..].starts_with('.');
            (dot && !name.is_empty() && !site.is_empty() && !end.is_empty()).then(|| {
                // `ana+oss@` reaches Ana without its tag too.
                let short = name.split('+').next().unwrap_or_default();
                [name, short].map(|name| {
                    format!("{name}@{site}.{end}")
                        .chars()
                        .filter(|c| !spacing(*c))
                        .collect()
                })
            })
        })
        .flatten()
        .collect()
}

/// The digits that tell apart each number of a text that could be a phone's: every row of
/// groups that is long enough, since what stands beside a phone may be a number too. A date is
/// none.
pub(crate) fn phones(text: &str) -> Vec<String> {
    let between = |c: char| {
        c.is_whitespace()
            || "./()+,·\u{2212}".contains(c)
            || get_general_category(c) == GeneralCategory::DashPunctuation
    };
    let mut found = Vec::new();
    for run in text.split(|c: char| !(c.is_ascii_digit() || between(c))) {
        let groups: Vec<&str> = run
            .split(|c: char| !c.is_ascii_digit())
            .filter(|group| !group.is_empty())
            .collect();
        for from in 0..groups.len() {
            let mut digits = String::new();
            for (to, group) in groups.iter().enumerate().skip(from) {
                digits.push_str(group);
                if digits.len() > *PHONE.end() {
                    break;
                }
                if digits.len() < *PHONE.start() || is_date(&groups[from..=to]) {
                    continue;
                }
                // `+34600112233`: the country's code may be left out of the copy. When it is a
                // group of its own, the row that starts after it is found by itself.
                let glued = digits.len() - groups[from].len() < *PHONE.start();
                let start = if glued {
                    digits.len().saturating_sub(PHONE_END)
                } else {
                    0
                };
                found.push(digits[start..].to_owned());
            }
        }
    }
    found
}

/// `2026 12 22` or `22 12 2026`, with a month and a day that exist.
fn is_date(groups: &[&str]) -> bool {
    let number = |group: &str| group.parse::<u32>().unwrap_or(0);
    let year = |g: &str| g.len() == 4 && (g.starts_with("19") || g.starts_with("20"));
    let day_and_month = |a: &str, b: &str| {
        let (a, b) = (number(a), number(b));
        (1..=31).contains(&a) && (1..=31).contains(&b) && a.min(b) <= 12
    };
    match groups {
        [a, b, c] => (year(a) && day_and_month(b, c)) || (year(c) && day_and_month(a, b)),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
