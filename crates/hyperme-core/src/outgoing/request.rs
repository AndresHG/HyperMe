//! What Hyper's agent may put in the arguments of a read once it has read another source (spec 922,
//! R-19): his own words, and at most three others in the whole request. The model's own text never
//! leaves: [`Request::check`] writes it again, each word in one spelling, and returns that.
//!
//! What it cannot catch:
//! - Three words can matter: a name, a password nobody marked, a code of up to twelve figures, or part
//!   of a phone number or an address.
//! - Those words may be reworded, misspelled or backwards text, or several short words written as one: a
//!   word is up to 16 letters, so up to 48 leave. From [`JOINED`] letters on, words
//!   that were read are found when written as one.
//! - Three words of a passage whose other words are his, when he said those and they go by themselves.
//! - Which of his own words go, each as often as he said it, and their order (some 22 bits in a search
//!   of ten), where the one pair of quotes stands (6 bits), and whether a word keeps its marks or its
//!   operator, with which of `<`, `>`, `<=` and `>=`. The same of the others that have left already.
//! - Which ids, fixed choices, switches and optional fields the model sends, the order of a list, and
//!   how many calls it makes.
//! - An address with letters added at its end (`ana@acme.comx`), as the words it has.
//! - A passage reordered inside one call, or split over two fields in the wrong order; and one that is
//!   completed over calls of which one adds no new word, or over three that repeat a word which left before.
//! - Of addresses it knows email ones; a street or a short link is words like any other.
//!
//! What it stops though it is harmless: a name of twenty characters or more that was read (the model
//! should try the surname), two words that were read written as one (`MacBookPro` for MacBook Pro), and a
//! time of day in a field, which is more than three words: our code is to make those.
//!
//! Its cost: most is worked out once, when a source is read; a check then goes over what was read
//! twice, with its marks and without. What the request has sent before is looked for in the same passes: at
//! most three calls add a word, and there are six orders of them, in two forms each. After ten full reads
//! that took seconds in a build that is not optimised; `a_check_at_the_full_size` measures it in a release
//! build. The caller (slice 6) must run `read` and `check` off the async worker, in `spawn_blocking`.

use std::collections::{HashMap, HashSet};

use serde_json::Value;
use unicode_normalization::UnicodeNormalization;

use super::{Kept, Outgoing, decoded, emails, is_date, parts, phones, plain, unescaped, unseen};

/// How many words he did not say may leave in one request.
const OTHERS: usize = 3;
/// How many letters and figures count as one word: more of them, joined, are several.
const LETTERS: usize = 16;
const FIGURES: usize = 4;
/// How many letters in a row that are in what was read only across two words are words written as one.
/// Below it are `together` (to get her) and `mediodía`.
const JOINED: usize = 9;
/// How many characters of other sources are compared: past them nothing leaves. A request reads 10 times
/// at most, 16,000 characters each, which is 160,000. Twice that, so that earlier answers and the errors
/// of a source fit too.
const COMPARED: usize = 2 * 10 * 16_000;
/// What a search may ask for by name, as `from:marco`. Each costs a word, as any other.
const OPERATORS: &[&str] = &[
    "from", "to", "subject", "label", "is", "in", "author", "assignee", "state", "status", "type",
    "after", "before", "created", "updated", "closed",
];
/// What may stand between an operator and a figure.
const SIGNS: &[&str] = &[">", "<", ">=", "<="];
/// The marks a word that was read may keep (`C++`, `R&D`), which make it another word, and those that
/// only join (`sign-in`).
const MARKS: &str = "+#&\u{b0}";
const JOINS: &str = "-_./'\u{2019}\u{b7}";

/// Why a read may not leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// A connector the user added gets nothing after a read of another source.
    Added,
    /// More was read than can be compared.
    TooMuchRead,
    /// Percent-encoded more often than anyone does.
    Unreadable,
    /// A field, a list or an object that the tool's schema does not have.
    Field,
    /// Letters of another alphabet, which can stand for ours, in a word he did not say.
    Letters,
    Key,
    /// An email address or phone number that was read.
    Contact,
    /// Twenty characters in a row of what was read, or words of it written as one.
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

/// The arguments of a call that may leave: these are to be sent, never the ones the model wrote.
#[derive(Clone, PartialEq)]
pub struct Allowed(Value);

impl Allowed {
    /// To send, once our code and his settings have filled in theirs.
    pub fn into_arguments(self) -> Value {
        self.0
    }

    /// Every text and number in them, for the step to show.
    pub fn words(&self) -> Vec<String> {
        parts(&self.0).0
    }
}

impl std::fmt::Debug for Allowed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Allowed").finish_non_exhaustive()
    }
}

/// One request of his: his words, what was read for it, and what has left. Its `Debug` holds none
/// of it.
pub struct Request {
    said: String,
    /// His words, and what he wrote with marks (`C++`), as they are compared: how he wrote each first,
    /// and how often he said it.
    his: HashMap<String, (String, usize)>,
    /// None is a source nobody knows.
    read: Kept<Option<String>>,
    found: Vec<(Option<String>, Found)>,
    /// How many characters each read gave.
    sizes: Vec<(Option<String>, usize)>,
    /// The first spelling of each word that was read with accents, and with marks, by its [`key`].
    accented: HashMap<String, String>,
    marked: HashMap<String, String>,
    /// Each id with the source that returned it.
    ids: HashSet<(String, String)>,
    /// What the checked calls sent, and the words of it he did not say.
    sent: Vec<String>,
    others: Vec<String>,
    /// The words of each call that added one, at most [`OTHERS`] calls: all of them, and without those of
    /// the others that had left before.
    added: Vec<[String; 2]>,
}

impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Request")
            .field("read", &self.read.texts.len())
            .field("others", &self.others.len())
            .finish_non_exhaustive()
    }
}

/// What is looked for in a read text, worked out once.
struct Found {
    /// Its words as they are compared, with spaces between them, and without.
    words: String,
    joined: String,
    /// The letters and figures of each email address.
    emails: Vec<String>,
    phones: Vec<String>,
}

impl Found {
    fn new(text: &str) -> Self {
        let text = folded(&decoded(text).0);
        let word = |c: char| if c.is_alphanumeric() { c } else { ' ' };
        let words: String = text.chars().map(word).collect();
        // What stands beside a date is no part of a phone number.
        let tokens = text.split_whitespace();
        let dateless = tokens.map(|token| date(bare(token)).map_or(token, |_| "x"));
        Self {
            joined: words.replace(' ', ""),
            words,
            emails: emails(&text).iter().map(|email| letters(email)).collect(),
            phones: phones(&dateless.collect::<Vec<_>>().join(" ")),
        }
    }
}

/// What a call sends, while it is written again.
#[derive(Default)]
struct Sent {
    texts: Vec<String>,
    /// Its words as they are compared.
    words: Vec<String>,
}

impl Request {
    /// `his` is what he said or typed in this request, and nothing else: no selected text, no earlier
    /// turn.
    pub fn new(his: &str) -> Self {
        let said = clean(his);
        let mut his: HashMap<String, (String, usize)> = HashMap::new();
        for token in said.split_whitespace().map(bare) {
            let whole = token
                .contains(|c: char| !c.is_alphanumeric())
                .then_some(token);
            for word in runs(token).chain(whole) {
                his.entry(folded(word)).or_insert((word.to_owned(), 0)).1 += 1;
            }
        }
        Self {
            said,
            his,
            read: Kept::default(),
            found: Vec::new(),
            sizes: Vec::new(),
            accented: HashMap::new(),
            marked: HashMap::new(),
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
        if let Some(source) = &source {
            let ids = ids.iter().map(|id| (source.clone(), id.clone()));
            self.ids.extend(ids);
        }
        let before = self.read.texts.len();
        let tool = source.clone().unwrap_or_default();
        // No line numbers before its lines, as the deep runs' own tools put.
        let forms = |text: &str| {
            let plain = unescaped(text);
            std::iter::once(text.to_owned()).chain(plain).collect()
        };
        self.read.add(&source, tool, &folded(text), forms);
        self.sizes.push((source.clone(), text.chars().count()));
        let same = self.sizes.iter().filter(|(from, _)| *from == source);
        if same.map(|(_, size)| size).sum::<usize>() > COMPARED {
            return;
        }
        for (_, text) in &self.read.texts[before..] {
            self.found.push((source.clone(), Found::new(text)));
        }
        for token in clean(text).split_whitespace().map(bare) {
            for run in runs(token).filter(|run| !run.is_ascii()) {
                let first = self.accented.entry(folded(run));
                first.or_insert_with(|| run.to_lowercase());
            }
            let mark = |c: char| MARKS.contains(c) || JOINS.contains(c);
            if token.contains(mark) && token.chars().all(|c| c.is_alphanumeric() || mark(c)) {
                let first = self.marked.entry(key(&folded(token)));
                first.or_insert_with(|| token.to_lowercase());
            }
        }
    }

    /// Whether `call` may leave, and what of it: only the answer is to be sent and shown. Then it counts
    /// as sent. Before another source is read nothing is changed. A read that stays on the Mac is not to
    /// be asked about.
    pub fn check(&mut self, call: &ReadCall<'_>) -> Result<Allowed, Stopped> {
        if self.read.full() {
            return Err(Stopped::TooMuchRead);
        }
        let mut sizes = elsewhere(&self.sizes, call.source).peekable();
        if sizes.peek().is_none() {
            return Ok(Allowed(call.written.clone()));
        }
        if call.added {
            return Err(Stopped::Added);
        }
        if sizes.sum::<usize>() > COMPARED {
            return Err(Stopped::TooMuchRead);
        }
        let mut sent = Sent::default();
        let arguments = self.rewritten(call.written, call.schema, call.source, &mut sent)?;
        let text = latin(&sent.texts.join(" "));
        if self.contact(call.source, &text) {
            return Err(Stopped::Contact);
        }
        let (others, new) = self.others(&sent.words);
        let fits = self.others.len() + others.len() <= OTHERS;
        let mut compared = vec![vec![text.clone()]];
        let mut slices = self.added.clone();
        if fits && !others.is_empty() {
            // A copy may leave in slices too, the last one first. Each added a word, so they are few.
            slices.push([sent.words.join(" "), new]);
            // Whole, a word that left before is in its place (`from ana`, `release from mark`, `velez`);
            // without it, it does not part the rest (`release from mark`, `from velez`).
            let forms = [0, 1].map(|form| {
                let slices: Vec<String> = slices.iter().map(|slice| slice[form].clone()).collect();
                orders(&slices)
            });
            if slices.len() > 1 {
                compared.push(forms.concat());
            }
        }
        if self.copied(call.source, &compared) || self.joined(call.source, &text) {
            return Err(Stopped::Copied);
        }
        if !fits {
            return Err(Stopped::TooManyWords);
        }
        self.added = slices;
        self.others.extend(others);
        self.sent.push(text);
        Ok(Allowed(arguments))
    }

    /// The arguments written again. Ids of the source, choices of the tool's own lists, switches and
    /// figures have one spelling already; a list holds each thing once.
    fn rewritten(
        &self,
        value: &Value,
        schema: &Value,
        source: &str,
        sent: &mut Sent,
    ) -> Result<Value, Stopped> {
        let choices = schema["enum"].as_array();
        let id = |id: &str| self.ids.contains(&(source.to_owned(), id.to_owned()));
        match value {
            _ if choices.is_some_and(|choices| choices.contains(value)) => {}
            Value::Null | Value::Bool(_) => {}
            Value::Number(number) => {
                let number = number.to_string();
                if !id(&number) {
                    sent.words.extend(runs(&number).map(folded));
                    sent.texts.push(number);
                }
            }
            Value::String(text) if id(text) => {}
            Value::String(text) => {
                let text = self.text(text, sent)?;
                sent.texts.push(text.clone());
                return Ok(Value::String(text));
            }
            Value::Array(_) | Value::Object(_) if schema.is_null() => return Err(Stopped::Field),
            Value::Array(items) => {
                let mut once = Vec::new();
                for item in items {
                    let item = self.rewritten(item, &schema["items"], source, sent)?;
                    if !once.contains(&item) {
                        once.push(item);
                    }
                }
                return Ok(Value::Array(once));
            }
            Value::Object(fields) => {
                let mut known = serde_json::Map::new();
                for (name, item) in fields {
                    let schema = &schema["properties"][name.as_str()];
                    if schema.is_null() {
                        return Err(Stopped::Field);
                    }
                    known.insert(name.clone(), self.rewritten(item, schema, source, sent)?);
                }
                return Ok(Value::Object(known));
            }
        }
        Ok(value.clone())
    }

    /// A text written again: its words with one space between them, and one pair of quotes at most.
    fn text(&self, text: &str, sent: &mut Sent) -> Result<String, Stopped> {
        let raw = Outgoing::of(&[text.to_owned()]).map_err(|_| Stopped::Unreadable)?;
        let mut keys = raw.marked_keys();
        keys.extend(raw.random());
        if keys.iter().any(|key| !self.said.contains(key)) {
            return Err(Stopped::Key);
        }
        let text = clean(&raw.texts.concat()).replace(['\u{201c}', '\u{201d}'], "\"");
        let parts: Vec<&str> = text.split('"').collect();
        let quoted = parts.len() == 3 && parts[1].contains(char::is_alphanumeric);
        let mut out = String::new();
        for (at, part) in parts.into_iter().enumerate() {
            // `from:"Marco Ruiz"`
            let asked = operator(part).filter(|_| quoted && at == 0);
            let (part, name) = asked.map_or((part, None), |(part, name)| (part, Some(name)));
            let mut words = Vec::new();
            for token in part.split_whitespace() {
                words.push(self.token(bare(token), sent)?);
            }
            if let Some(name) = name {
                sent.words.push(name.to_owned());
                words.push(format!("{name}:"));
            }
            words.retain(|word| !word.is_empty());
            let mut words = words.join(" ");
            if quoted && at == 1 {
                words = format!("\"{words}\"");
            }
            // Only an operator ends in this mark.
            if !out.is_empty() && !out.ends_with(':') && !words.is_empty() {
                out.push(' ');
            }
            out.push_str(&words);
        }
        Ok(out)
    }

    /// What stands between two spaces, written again: as he wrote it first, or in small letters, with
    /// accents only where it was read so. Its marks stay when he wrote it so, when it was read so, in a
    /// date, and after an operator.
    fn token(&self, token: &str, sent: &mut Sent) -> Result<String, Stopped> {
        let whole = folded(token);
        if let Some((spelling, _)) = self.his.get(&whole) {
            sent.words.push(whole);
            return Ok(spelling.clone());
        }
        if let Some((name, value)) = token.split_once(':') {
            let name = folded(name);
            let bare_value = bare(value.trim_start_matches(['<', '>', '=']));
            if OPERATORS.contains(&name.as_str()) && bare_value.contains(char::is_alphanumeric) {
                let figure = bare_value.starts_with(|c: char| c.is_ascii_digit());
                let sign = SIGNS.iter().rfind(|sign| value.starts_with(**sign));
                let sign = sign.filter(|_| figure).unwrap_or(&"");
                sent.words.push(name.clone());
                let value = self.token(bare_value, sent)?;
                return Ok(format!("{name}:{sign}{value}"));
            }
        }
        if let Some(date) = date(token) {
            sent.words.push(date.clone());
            return Ok(date);
        }
        let (mut words, mut all_his) = (Vec::new(), true);
        for word in runs(token).map(folded) {
            if let Some((spelling, _)) = self.his.get(&word) {
                words.push(spelling.clone());
            } else if word.is_ascii() {
                words.push(self.accented.get(&word).unwrap_or(&word).clone());
                all_his = false;
            } else {
                return Err(Stopped::Letters);
            }
            sent.words.push(word);
        }
        let marked = self.marked.get(&key(&whole));
        let kept = |marked: &str| !all_his || marked.contains(|c: char| MARKS.contains(c));
        let marked =
            marked.filter(|marked| !words.is_empty() && kept(marked) && folded(marked) == whole);
        if let (Some(marked), Some(last)) = (marked, sent.words.last_mut()) {
            // `C++` is another word than `C`, but `#48213` is the number.
            let number = whole.strip_prefix('#');
            let number = number.is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()));
            if !number {
                last.push_str(&marks(marked));
            }
            return Ok(marked.clone());
        }
        Ok(words.join(" "))
    }

    /// Those of a call's words that he did not say and that have not left yet, one for each time, and
    /// the same with his between them. A word of his more often than he said it is not his: `the the a
    /// the` could spell anything.
    fn others(&self, words: &[String]) -> (Vec<String>, String) {
        let mut used: HashMap<&str, usize> = HashMap::new();
        let mut before = self.others.clone();
        let (mut others, mut new) = (Vec::new(), Vec::new());
        for word in words {
            let used = used.entry(word).or_default();
            *used += 1;
            let mut added = self.his.get(word).is_some_and(|(_, said)| *used <= *said);
            let pieces = match date(word) {
                _ if added => Vec::new(),
                Some(date) => vec![date],
                None => pieces(word),
            };
            for piece in pieces {
                // A word that already left says nothing new, once in each call.
                if let Some(at) = before.iter().position(|before| *before == piece) {
                    before.swap_remove(at);
                } else {
                    others.push(piece);
                    added = true;
                }
            }
            if added {
                new.push(word.as_str());
            }
        }
        (others, new.join(" "))
    }

    fn is_his(&self, word: &str) -> bool {
        self.his.contains_key(&folded(word))
    }

    /// Whether 20 characters in a row of a text of `groups` are a copy, but for his own words in that
    /// group.
    fn copied(&self, source: &str, groups: &[Vec<String>]) -> bool {
        let mut ready: Vec<(Vec<Outgoing>, Vec<String>)> = Vec::new();
        for texts in groups {
            let mut his: Vec<String> = texts.iter().flat_map(|text| self.his_parts(text)).collect();
            his.push(latin(&self.said));
            let texts = texts
                .iter()
                .map(|text| Outgoing::of(std::slice::from_ref(text)));
            // What cannot be compared counts as one.
            match texts.collect::<Result<Vec<_>, _>>() {
                Ok(texts) => ready.push((texts, his)),
                Err(_) => return true,
            }
        }
        let groups: Vec<(&[Outgoing], &[String])> = ready
            .iter()
            .map(|(texts, his)| (texts.as_slice(), his.as_slice()))
            .collect();
        let read = elsewhere(&self.read.texts, source).map(|text| ((), text));
        Outgoing::any_copied(&groups, read).is_some()
    }

    /// Whether `text` writes words that were read as one: `safeisblue`.
    fn joined(&self, source: &str, text: &str) -> bool {
        let mut rows: Vec<String> = Vec::new();
        for word in text.split(|c: char| !c.is_alphanumeric()) {
            if !self.is_his(word) {
                let word: Vec<char> = folded(word).chars().collect();
                rows.extend(
                    word.windows(JOINED)
                        .map(|row| row.iter().collect::<String>()),
                );
            }
        }
        let read = || elsewhere(&self.found, source);
        rows.retain(|row| !read().any(|read| read.words.contains(row)));
        read().any(|read| rows.iter().any(|row| read.joined.contains(row)))
    }

    /// Whether `text`, with what left before, tells an email address or phone number that was read, its
    /// parts in any order. One made of his own words alone may go.
    fn contact(&self, source: &str, text: &str) -> bool {
        let all = folded(&format!("{} {text}", self.sent.join(" ")));
        let rows = |part: fn(&char) -> bool| -> HashSet<(String, bool)> {
            let rows = all.split(|c: char| !part(&c));
            rows.filter(|row| !row.is_empty())
                .map(|row| (row.to_owned(), self.his.contains_key(row)))
                .collect()
        };
        let words = rows(|c| c.is_alphanumeric());
        let figures = rows(char::is_ascii_digit);
        let his: String = folded(&self.said);
        let his: String = his.chars().filter(char::is_ascii_digit).collect();
        elsewhere(&self.found, source).any(|read| {
            let mut phones = read.phones.iter().filter(|phone| !his.contains(*phone));
            read.emails.iter().any(|email| spells(&words, email, false))
                || phones.any(|phone| spells(&figures, phone, true))
        })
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
}

/// What was read anywhere but in `source`.
fn elsewhere<'a, T>(
    read: &'a [(Option<String>, T)],
    source: &'a str,
) -> impl Iterator<Item = &'a T> + Clone {
    read.iter()
        .filter(move |(from, _)| from.as_deref() != Some(source))
        .map(|(_, kept)| kept)
}

/// The operator that a text ends with, and what stands before it.
fn operator(text: &str) -> Option<(&str, &'static str)> {
    let text = text.strip_suffix(':')?;
    let (before, last) = text.rsplit_once(char::is_whitespace).unwrap_or(("", text));
    let last = folded(bare(last));
    let name = OPERATORS.iter().find(|name| **name == last)?;
    Some((before, *name))
}

/// Text without what no one sees, its characters in one form: `ﬁ` as `fi`.
fn clean(text: &str) -> String {
    text.nfkc().filter(|c| !unseen(*c)).collect()
}

/// A word without the marks of the sentence around it.
fn bare(token: &str) -> &str {
    token.trim_matches(|c: char| {
        ",.;:!?()[]{}<>\"'\u{ab}\u{bb}\u{201c}\u{201d}\u{2018}\u{2019}\u{bf}\u{a1}".contains(c)
    })
}

/// The rows of letters and figures in a text.
fn runs(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|run| !run.is_empty())
}

/// A date, with one mark between its parts.
fn date(token: &str) -> Option<String> {
    let parts: Vec<&str> = token.split(['-', '/', '.']).collect();
    let figures = |part: &&str| part.len() <= 4 && part.bytes().all(|c| c.is_ascii_digit());
    (parts.iter().all(figures) && is_date(&parts)).then(|| parts.join("-"))
}

/// Text with the Latin letters that Unicode does not take apart as people type them without the key
/// (`Søren`, `Łukasz`).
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
    latin(text).chars().flat_map(plain).collect()
}

/// The letters and figures of a [`folded`] text.
fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Its [`MARKS`].
fn marks(text: &str) -> String {
    text.chars().filter(|c| MARKS.contains(*c)).collect()
}

/// What tells a word with marks apart, wherever they stand in it: `7#+` and `#7+` have one spelling.
fn key(word: &str) -> String {
    letters(word) + &marks(word)
}

/// `slices` as one text, in every order.
fn orders(slices: &[String]) -> Vec<String> {
    if slices.len() < 2 {
        return slices.to_vec();
    }
    let mut all = Vec::new();
    for (at, first) in slices.iter().enumerate() {
        let rest = [&slices[..at], &slices[at + 1..]].concat();
        all.extend(orders(&rest).iter().map(|rest| merged(first, rest)));
    }
    all
}

/// Two rows of words as one, where what ends the first and starts the second, or is whole in the other,
/// stands once: a search made narrower (`Lucía Prado`, `Lucía Prado invoice`) repeats nothing.
fn merged(first: &str, second: &str) -> String {
    let a: Vec<&str> = first.split(' ').collect();
    let b: Vec<&str> = second.split(' ').collect();
    if a.windows(b.len()).any(|words| words == b) {
        return first.to_owned();
    }
    if b.windows(a.len()).any(|words| words == a) {
        return second.to_owned();
    }
    let shared = (1..a.len().min(b.len())).rfind(|shared| a.ends_with(&b[..*shared]));
    [&a[..], &b[shared.unwrap_or(0)..]].concat().join(" ")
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

/// The words one row of letters and figures counts as.
fn pieces(run: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut figures = false;
    for c in run.chars() {
        let turns = figures != c.is_numeric();
        figures = c.is_numeric();
        let most = if figures { FIGURES } else { LETTERS };
        match words.last_mut() {
            Some(word) if !turns && word.chars().count() < most => word.push(c),
            _ => words.push(c.to_string()),
        }
    }
    words
}
