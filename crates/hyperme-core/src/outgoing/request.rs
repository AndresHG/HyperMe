//! What Hyper's agent may put in the arguments of a read once it has read another source (spec 922,
//! R-19): his own words, and at most three others in the whole request.
//!
//! What it cannot catch: those three words can matter, a name or a code of a few figures; a word and
//! what it stands for look the same (reworded, spelled backwards, short words written as one); and
//! which of his words, ids or fixed choices the model sends, and in what order, says a little too.

use std::collections::HashSet;

use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use super::{Kept, Outgoing, decoded, is_date, plain, shown};

/// How many words he did not say may leave in one request.
const OTHERS: usize = 3;
/// How many letters and figures count as one word: more of them, joined, are several.
const LETTERS: usize = 16;
const FIGURES: usize = 4;
/// Marks beyond ASCII that people write. Any mark is free by itself, not a row of this many.
const MARKS: &str = "¿¡«»“”‘’–—€£";
const ROW: usize = 4;

/// Why a read may not leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// A connector the user added gets nothing after a read of another source.
    Added,
    /// More was read than can be compared.
    TooMuchRead,
    /// Percent-encoded more often than anyone does.
    Unreadable,
    /// It holds what the step would not show as it is: characters no one sees, odd spaces, letters
    /// that look like others, or too much.
    Hidden,
    Key,
    /// An email address or phone number that was read.
    Contact,
    /// Twenty characters in a row of what was read.
    Copied,
    /// More words he did not say than a request may send.
    TooManyWords,
}

/// A read the model asks for.
#[derive(Clone, Copy)]
pub struct ReadCall<'a> {
    /// Where it reads. The services of one account at one provider are one source.
    pub source: &'a str,
    /// Whether the user added the connector: it is none of HyperMe's own.
    pub added: bool,
    /// The JSON schema of the tool's arguments, whose names and fixed lists are not the model's words.
    pub schema: &'a Value,
    /// The arguments as the model wrote them, before our code or his settings fill in theirs.
    pub written: &'a Value,
}

impl std::fmt::Debug for ReadCall<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadCall")
            .field("source", &self.source)
            .field("added", &self.added)
            .finish_non_exhaustive()
    }
}

/// One request of his: his words, what was read for it, and what has left. Its `Debug` holds none
/// of it.
pub struct Request {
    his: String,
    /// His words and their characters, as they are compared.
    words: HashSet<String>,
    letters: HashSet<char>,
    /// None is a source nobody knows.
    read: Kept<Option<String>>,
    /// Each id with the source that returned it.
    ids: HashSet<(String, String)>,
    /// What the checked calls sent, and the words of it he did not say.
    sent: Vec<String>,
    others: Vec<String>,
}

impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Request")
            .field("read", &self.read.texts.len())
            .field("others", &self.others.len())
            .finish_non_exhaustive()
    }
}

impl Request {
    /// `his` is what he said or typed in this request, and nothing else: no selected text, no earlier
    /// turn.
    pub fn new(his: &str) -> Self {
        let his: String = decoded(his).0.nfkc().collect();
        let words = his.split(|c: char| !c.is_alphanumeric()).map(folded);
        Self {
            words: words.collect(),
            letters: his.chars().chain(his.chars().flat_map(plain)).collect(),
            his,
            read: Kept::default(),
            ids: HashSet::new(),
            sent: Vec::new(),
            others: Vec::new(),
        }
    }

    /// The model is given `text`, an error included. `source` is None when it cannot be told, as for
    /// an earlier answer. `ids` are those the source gave in it (an event's id, a guest's address), taken
    /// by our code from the fields that hold them, never found in what someone wrote.
    pub fn read(&mut self, source: Option<&str>, text: &str, ids: &[String]) {
        let source = source.map(str::to_owned);
        let tool = source.clone().unwrap_or_default();
        self.read.add(&source, tool, text);
        if let Some(source) = source {
            let ids = ids.iter().map(|id| (source.clone(), id.clone()));
            self.ids.extend(ids);
        }
    }

    /// Whether `call` may leave. Then it counts as sent, and the answer is what the model wrote in it,
    /// for the step to show: all but ids of that source and choices of the tool's own lists. A read that
    /// stays on the Mac is not to be asked about.
    pub fn check(&mut self, call: &ReadCall<'_>) -> Result<Vec<String>, Stopped> {
        let mut words = Vec::new();
        self.written(call.written, call.schema, call.source, &mut words);
        if self.read.full() {
            return Err(Stopped::TooMuchRead);
        }
        if self.elsewhere(call.source).next().is_none() {
            return Ok(words);
        }
        if call.added {
            return Err(Stopped::Added);
        }
        let others = self.others(call.source, &words)?;
        self.others.extend(others);
        self.sent.extend_from_slice(&words);
        Ok(words)
    }

    /// What was read anywhere but in `source`.
    fn elsewhere<'a>(&'a self, source: &'a str) -> impl Iterator<Item = &'a String> + Clone {
        let texts = self.read.texts.iter();
        texts
            .filter(move |(from, _)| from.as_deref() != Some(source))
            .map(|(_, text)| text)
    }

    /// The texts of a call that the model made up.
    fn written(&self, value: &Value, schema: &Value, source: &str, out: &mut Vec<String>) {
        let text = match value {
            Value::Null | Value::Bool(_) => return,
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            Value::Array(items) => {
                for (at, item) in items.iter().enumerate() {
                    if items[..at].contains(item) {
                        // `[true, false, false, true]` could spell anything.
                        out.push(
                            item.as_str()
                                .map_or_else(|| item.to_string(), str::to_owned),
                        );
                    } else {
                        self.written(item, &schema["items"], source, out);
                    }
                }
                return;
            }
            Value::Object(fields) => {
                for (name, item) in fields {
                    let known = &schema["properties"][name.as_str()];
                    if known.is_null() {
                        out.push(name.clone());
                    }
                    self.written(item, known, source, out);
                }
                return;
            }
        };
        let choice = schema["enum"]
            .as_array()
            .is_some_and(|list| list.contains(value));
        if !choice && !self.ids.contains(&(source.to_owned(), text.clone())) {
            out.push(text);
        }
    }

    /// The words in `written` that he did not say and that have not left yet.
    fn others(&self, source: &str, written: &[String]) -> Result<Vec<String>, Stopped> {
        let own = Outgoing::of(written).map_err(|_| Stopped::Unreadable)?;
        let text = joined(&own);
        if !shown(written) || !shown(&own.texts) || !text.chars().all(|c| self.is_clear(c)) {
            return Err(Stopped::Hidden);
        }
        let mut keys = own.marked_keys();
        keys.extend(own.random());
        if keys.iter().any(|key| !self.his.contains(key)) {
            return Err(Stopped::Key);
        }
        // With what left before, on both sides: a number may go out in two calls, its end first.
        let all = [self.sent.as_slice(), written, self.sent.as_slice()].concat();
        let all = Outgoing::of(&all).map_err(|_| Stopped::Unreadable)?;
        if all.contact(self.elsewhere(source), &self.his) {
            return Err(Stopped::Contact);
        }
        let mut his = self.his_parts(&text);
        his.push(self.his.clone());
        let read = self.elsewhere(source).map(|text| ((), text));
        if own.copied(read, &his).is_some() {
            return Err(Stopped::Copied);
        }
        // A word that already left says nothing new, once in each call.
        let mut before = self.others.clone();
        let mut others = self.count(&text);
        others.retain(|word| {
            let known = before.iter().position(|before| before == word);
            known.map(|at| before.swap_remove(at)).is_none()
        });
        if self.others.len() + others.len() > OTHERS {
            return Err(Stopped::TooManyWords);
        }
        Ok(others)
    }

    fn is_his(&self, word: &str) -> bool {
        self.words.contains(&folded(word))
    }

    /// Whether a character is what it looks like: one of his, or a plain letter, figure or mark. A
    /// letter of another alphabet can stand for one of ours, so it is not.
    fn is_clear(&self, c: char) -> bool {
        let mut letters = plain(c).peekable();
        self.letters.contains(&c)
            || MARKS.contains(c)
            || (letters.peek().is_some()
                && letters.all(|c| c.is_ascii() || self.letters.contains(&c)))
    }

    /// The stretches of a text that are all his words, in any order.
    fn his_parts(&self, text: &str) -> Vec<String> {
        let mut parts = vec![String::new()];
        for piece in text.split_inclusive(|c: char| !c.is_alphanumeric()) {
            let word = piece.trim_end_matches(|c: char| !c.is_alphanumeric());
            match parts.last_mut() {
                Some(part) if word.is_empty() || self.is_his(word) => part.push_str(piece),
                _ => parts.push(String::new()),
            }
        }
        parts
    }

    /// Everything in a text that is not his, a word at a time: `x-ray` is two, and a date is one.
    fn count(&self, text: &str) -> Vec<String> {
        let mut words = Vec::new();
        for chunk in text.split(|c: char| !(c.is_alphanumeric() || "-/".contains(c))) {
            let runs = chunk.split(['-', '/']).filter(|run| !run.is_empty());
            let runs: Vec<&str> = runs.collect();
            let others = runs.iter().filter(|run| !self.is_his(run));
            let others: Vec<String> = others.flat_map(|run| pieces(run)).collect();
            let figures = chunk.len() <= "2026-12-24".len() && !chunk.contains(char::is_alphabetic);
            if !others.is_empty() && figures && is_date(&runs) {
                words.push(chunk.to_owned());
            } else {
                words.extend(others);
            }
        }
        // Dots and dashes spell too.
        for marks in text.split(char::is_alphanumeric) {
            let marks: Vec<char> = marks.chars().filter(|c| !c.is_whitespace()).collect();
            words.extend(
                marks
                    .chunks_exact(ROW)
                    .map(|row| row.iter().collect::<String>()),
            );
        }
        words
    }
}

/// The texts of a call as one, its characters in one form: `ﬁ` as `fi`, `⒜` as `(a)`.
fn joined(outgoing: &Outgoing) -> String {
    outgoing.texts.join(" ").nfkc().collect()
}

/// A word as it is compared.
fn folded(word: &str) -> String {
    word.chars().flat_map(plain).collect()
}

/// The words one row of letters and figures counts as, so that neither words written as one
/// (`MeetAnaAtNoon`) nor a code (`TWVldCBBbmE`) pass for a word.
fn pieces(run: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut before: Option<char> = None;
    for c in run.chars() {
        let most = if c.is_numeric() { FIGURES } else { LETTERS };
        let turns = before.is_none_or(|before| {
            before.is_numeric() != c.is_numeric() || (before.is_lowercase() && c.is_uppercase())
        });
        before = Some(c);
        match words.last_mut() {
            Some(word) if !turns && word.chars().count() < most => word.extend(plain(c)),
            _ => words.push(plain(c).collect()),
        }
    }
    words
}
