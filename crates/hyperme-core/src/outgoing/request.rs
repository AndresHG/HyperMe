//! What Hyper's agent may put in the arguments of a read once it has read another source (spec 922,
//! R-19): his own words, and at most three others in the whole request.
//!
//! What it cannot catch:
//! - Three words can matter: a name, a password nobody marked, a code of up to twelve figures, or part
//!   of a phone number or an address.
//! - Within those three words, text that is reworded, reordered, misspelled or backwards, and a passage
//!   of three words whose rest is his own, sent by itself. A word is up to 16 letters, so up to 48
//!   leave; words written as one are found from [`JOINED`] letters on.
//! - The order of his own words, each as often as he said it: some 22 bits in a search of ten words.
//!   Beside a word that is not his, one of [`FORMS`], under 5 bits each time.
//! - Which ids, fixed choices, switches and optional fields the model sends, and how many calls it makes.
//! - Of addresses it knows email ones; a street or a short link is words like any other.

use std::collections::{HashMap, HashSet};

use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use super::{Kept, Outgoing, decoded, emails, is_date, phones, plain, shown};

/// How many words he did not say may leave in one request.
const OTHERS: usize = 3;
/// How many letters and figures count as one word: more of them, joined, are several.
const LETTERS: usize = 16;
const FIGURES: usize = 4;
/// How many letters in a row that are in what was read only across two words are words written as one.
/// Below it are `together` (to get her) and `mediodía`.
const JOINED: usize = 9;
/// What may stand beside a word that is not his, once. Between two of his, a space or what he wrote.
const FORMS: &[&str] = &[
    "-", "_", ".", "/", "@", ":", "'", "\u{2019}", "+", "#", "\"", "\u{b7}", "\u{b0}", ", ", ": ",
    " #", " -", " \"", "\" ", ":\"", "://", ":>", ":<", ":>=", ":<=", "..", " \u{b0}",
];

/// Why a read may not leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// A connector the user added gets nothing after a read of another source.
    Added,
    /// More was read than can be compared.
    TooMuchRead,
    /// Percent-encoded more often than anyone does.
    Unreadable,
    /// It holds what the step would not show as it is: characters no one sees, odd spaces or marks,
    /// letters that look like others, or too much.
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
    /// His words, as they are compared, with how often he said each; their characters; and what he
    /// put between them.
    words: HashMap<String, usize>,
    letters: HashSet<char>,
    forms: HashSet<String>,
    /// None is a source nobody knows.
    read: Kept<Option<String>>,
    /// Each id with the source that returned it.
    ids: HashSet<(String, String)>,
    /// What the checked calls sent, and the words of it he did not say.
    sent: Vec<String>,
    others: Vec<String>,
    /// What each call added: its text without the words that had left before.
    added: Vec<String>,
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
        let his = latin(&decoded(his).0);
        let mut words = HashMap::new();
        for word in his.split(|c: char| !c.is_alphanumeric()) {
            *words.entry(folded(word)).or_default() += 1;
        }
        let forms = his.split(char::is_alphanumeric).chain([" "]);
        Self {
            words,
            letters: his.chars().chain(his.chars().flat_map(plain)).collect(),
            forms: forms.map(str::to_owned).collect(),
            his,
            read: Kept::default(),
            ids: HashSet::new(),
            sent: Vec::new(),
            others: Vec::new(),
            added: Vec::new(),
        }
    }

    /// The model is given `text`, an error included. `source` is None when it cannot be told, as for
    /// an earlier answer. `ids` are those the source gave in it (an event's id, a guest's address), taken
    /// by our code from the fields that hold them, never found in what someone wrote.
    pub fn read(&mut self, source: Option<&str>, text: &str, ids: &[String]) {
        let source = source.map(str::to_owned);
        let tool = source.clone().unwrap_or_default();
        self.read.add(&source, tool, &latin(text));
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
        let (text, others) = self.others(call.source, &words)?;
        if !others.is_empty() {
            let new = self.added(&text);
            self.added.push(new);
        }
        self.others.extend(others);
        self.sent.push(text);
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
                        let text = item.as_str().filter(|text| !text.is_empty());
                        out.push(text.map_or_else(|| item.to_string(), str::to_owned));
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

    /// What `written` sends as one text, and the words in it that he did not say and that have not
    /// left yet.
    fn others(&self, source: &str, written: &[String]) -> Result<(String, Vec<String>), Stopped> {
        let raw = Outgoing::of(written).map_err(|_| Stopped::Unreadable)?;
        let texts: Vec<String> = raw.texts.iter().map(|text| latin(text)).collect();
        let own = Outgoing::of(&texts).map_err(|_| Stopped::Unreadable)?;
        if raw.hidden
            || !shown(written)
            || !shown(&raw.texts)
            || !texts.iter().all(|text| self.is_clear(text))
        {
            return Err(Stopped::Hidden);
        }
        let mut keys = own.marked_keys();
        keys.extend(own.random());
        if keys.iter().any(|key| !self.his.contains(key)) {
            return Err(Stopped::Key);
        }
        let text = texts.join(" ");
        if self.contact(source, &text) {
            return Err(Stopped::Contact);
        }
        if self.copied(source, &text) || self.joined(source, &text) {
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
        // A copy may leave in slices too, the last one first. Each added a word, so they are few.
        if !others.is_empty() && !self.added.is_empty() {
            let mut slices = self.added.clone();
            slices.push(self.added(&text));
            if orders(&slices).iter().any(|text| self.copied(source, text)) {
                return Err(Stopped::Copied);
            }
        }
        Ok((text, others))
    }

    fn is_his(&self, word: &str) -> bool {
        self.words.contains_key(&folded(word))
    }

    /// Whether a text shows what it is. A letter of another alphabet can stand for one of ours, so
    /// only his are let through; and marks, which spell as well as letters do, only in a few forms.
    fn is_clear(&self, text: &str) -> bool {
        let letter = |c: char| plain(c).all(|c| c.is_ascii() || self.letters.contains(&c));
        let mut rest = text;
        // The start and the end are as if beside a word of his.
        let mut his = true;
        while let Some(at) = rest.find(char::is_alphanumeric) {
            let (form, after) = rest.split_at(at);
            let end = after.find(|c: char| !c.is_alphanumeric());
            let (word, after) = after.split_at(end.unwrap_or(after.len()));
            let next = self.is_his(word);
            if !self.has_form(form, his && next) || !word.chars().all(letter) {
                return false;
            }
            (rest, his) = (after, next);
        }
        self.has_form(rest, his)
    }

    fn has_form(&self, form: &str, between_his: bool) -> bool {
        form.is_empty() || self.forms.contains(form) || (!between_his && FORMS.contains(&form))
    }

    /// Whether 20 characters in a row of `text` are a copy, but for his own words.
    fn copied(&self, source: &str, text: &str) -> bool {
        let mut his = self.his_parts(text);
        his.push(self.his.clone());
        let read = self.elsewhere(source).map(|text| ((), text));
        // What cannot be compared counts as one.
        !Outgoing::of(&[text.to_owned()]).is_ok_and(|text| text.copied(read, &his).is_none())
    }

    /// Whether `text` writes words that were read as one: `safeisblue`.
    fn joined(&self, source: &str, text: &str) -> bool {
        let mut rows: Vec<String> = Vec::new();
        for word in text.split(|c: char| !c.is_alphanumeric()) {
            if !self.is_his(word) {
                let letters: Vec<char> = folded(word).chars().collect();
                rows.extend(
                    letters
                        .windows(JOINED)
                        .map(|row| row.iter().collect::<String>()),
                );
            }
        }
        if rows.is_empty() {
            return false;
        }
        let read: Vec<String> = self.elsewhere(source).map(|text| words_of(text)).collect();
        rows.retain(|row| !read.iter().any(|text| text.contains(row)));
        read.iter().any(|text| {
            let text = text.replace(' ', "");
            rows.iter().any(|row| text.contains(row))
        })
    }

    /// Whether `text`, with what left before, tells an email address or phone number that was read, its
    /// parts in any order and with any marks. One made of his own words alone may go.
    fn contact(&self, source: &str, text: &str) -> bool {
        let all = folded(&format!("{} {text}", self.sent.join(" ")));
        let rows = |part: fn(&char) -> bool| -> HashSet<(String, bool)> {
            let rows = all.split(|c: char| !part(&c));
            rows.filter(|row| !row.is_empty())
                .map(|row| (row.to_owned(), self.words.contains_key(row)))
                .collect()
        };
        let words = rows(|c| c.is_alphanumeric());
        let figures = rows(char::is_ascii_digit);
        let one = |text: &str| folded(text).replace(|c: char| c.is_whitespace() || c == '+', "");
        let (sent, his) = (one(text), one(&self.his));
        let his_figures: String = his.chars().filter(char::is_ascii_digit).collect();
        self.elsewhere(source).any(|text| {
            let text = folded(&decoded(text).0);
            emails(&text).iter().any(|email| {
                let letters: String = email.chars().filter(|c| c.is_alphanumeric()).collect();
                (sent.contains(email) && !his.contains(email)) || spells(&words, &letters, false)
            }) || phones(&text)
                .iter()
                .any(|phone| !his_figures.contains(phone) && spells(&figures, phone, true))
        })
    }

    /// A text without the words that left before.
    fn added(&self, text: &str) -> String {
        let mut new = String::new();
        for piece in text.split_inclusive(|c: char| !c.is_alphanumeric()) {
            let word = piece.trim_end_matches(|c: char| !c.is_alphanumeric());
            let left = !word.is_empty()
                && !self.is_his(word)
                && pieces(word).iter().all(|piece| self.others.contains(piece));
            new.push_str(if left { " " } else { piece });
        }
        new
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

    /// Everything in a text that is not his, a word at a time: `x-ray` is two, and a date is one. A
    /// word of his more often than he said it is not his: `the the a the` could spell anything.
    fn count(&self, text: &str) -> Vec<String> {
        let mut used: HashMap<String, usize> = HashMap::new();
        let mut is_his = |word: &str| {
            let word = folded(word);
            let said = self.words.get(&word).copied().unwrap_or_default();
            let used = used.entry(word).or_default();
            *used += 1;
            *used <= said
        };
        let mut words = Vec::new();
        for chunk in text.split(|c: char| !(c.is_alphanumeric() || "-/".contains(c))) {
            let runs = chunk.split(['-', '/']).filter(|run| !run.is_empty());
            let runs: Vec<&str> = runs.collect();
            let others = runs.iter().filter(|run| !is_his(run));
            let others: Vec<String> = others.flat_map(|run| pieces(run)).collect();
            let figures = chunk.len() <= "2026-12-24".len() && !chunk.contains(char::is_alphabetic);
            if !others.is_empty() && figures && is_date(&runs) {
                words.push(chunk.to_owned());
            } else {
                words.extend(others);
            }
        }
        words
    }
}

/// Text with its characters in one form: `ﬁ` as `fi`, and the Latin letters that Unicode does not take
/// apart as people type them without the key (`Søren`, `Łukasz`).
fn latin(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.nfkc() {
        match c {
            'ø' => out.push('o'),
            'Ø' => out.push('O'),
            'ł' => out.push('l'),
            'Ł' => out.push('L'),
            'đ' | 'ð' => out.push('d'),
            'Đ' | 'Ð' => out.push('D'),
            'ħ' => out.push('h'),
            'Ħ' => out.push('H'),
            'æ' => out.push_str("ae"),
            'Æ' => out.push_str("AE"),
            'œ' => out.push_str("oe"),
            'Œ' => out.push_str("OE"),
            'þ' => out.push_str("th"),
            'Þ' => out.push_str("TH"),
            c => out.push(c),
        }
    }
    out
}

/// Text as it is compared.
fn folded(text: &str) -> String {
    text.chars().flat_map(plain).collect()
}

/// The words of a read text, as they are compared, with spaces between them.
fn words_of(text: &str) -> String {
    let word = |c: char| if c.is_alphanumeric() { c } else { ' ' };
    folded(&decoded(text).0).chars().map(word).collect()
}

/// `slices` as one text, in every order.
fn orders(slices: &[String]) -> Vec<String> {
    if slices.len() < 2 {
        return slices.to_vec();
    }
    let mut all = Vec::new();
    for (at, first) in slices.iter().enumerate() {
        let rest = [&slices[..at], &slices[at + 1..]].concat();
        all.extend(orders(&rest).iter().map(|rest| format!("{first} {rest}")));
    }
    all
}

/// Whether `rows`, each as often as needed, put `target` together, at least one of them not his (the
/// flag of his is true). One that is not his may start before it, and end past it when `past`.
fn spells(rows: &HashSet<(String, bool)>, target: &str, past: bool) -> bool {
    // Up to where it can be put together, with his rows alone and with another.
    let mut ends = vec![[false; 2]; target.len() + 1];
    ends[0][0] = true;
    for (at, _) in target.char_indices() {
        for other in [false, true] {
            if !ends[at][usize::from(other)] {
                continue;
            }
            let rest = &target[at..];
            for (row, his) in rows {
                let starts = row.char_indices().map(|(start, _)| start);
                let starts = starts.take(if at == 0 && !his { row.len() } else { 1 });
                for row in starts.map(|start| &row[start..]) {
                    if rest.starts_with(row) {
                        ends[at + row.len()][usize::from(other || !his)] = true;
                    } else if past && !his && row.starts_with(rest) {
                        return true;
                    }
                }
            }
        }
    }
    ends[target.len()][1]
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
