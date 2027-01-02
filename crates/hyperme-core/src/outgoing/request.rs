//! What Hyper's agent may put in the arguments of a read once it has read another source (spec 922,
//! R-19): in one call the words of one message of his, and at most three others in the whole chat. The
//! model's own text never leaves: [`Request::check`] writes it again, each word in one spelling, and
//! returns that. In a follow-up none of the others, but a near day, go anywhere but the one place the
//! earlier answers came from ([`Request::follow`]).
//!
//! Known limits: three words can matter by themselves, and text the user pasted counts as their own words,
//! so a search may carry some of what was read to their other account. [`SEARCHES`] bounds how much in a
//! chat. Of addresses it knows email ones. Words that were read are found when written as one from
//! [`JOINED`] letters on.
//!
//! What it stops though it is harmless: a name of twenty characters or more that was read (the model
//! should try the surname), two words that were read written as one (`MacBookPro` for MacBook Pro), and a
//! time of day in a field, which is more than three words: our code is to make those.
//!
//! Its cost: most is worked out once, when a source is read; a check then goes over what was read
//! twice, with its marks and without. What the request has sent before is looked for in the same passes: at
//! most three calls add a word, and there are six orders of them, in two forms each. After ten full reads
//! that took seconds in a build that is not optimised; `a_check_at_the_full_size` measures it in a release
//! build. The caller (`agent::check`) runs `read` and `check` off the async worker, in `spawn_blocking`.

use std::collections::{HashMap, HashSet};

use serde_json::Value;
use time::Date;
use unicode_normalization::UnicodeNormalization;

use super::{Kept, Outgoing, decoded, emails, is_date, parts, phones, plain, unescaped, unseen};
use crate::sync::day_of;

/// How many words he did not say may leave in one chat.
pub const OTHERS: usize = 3;
/// How many searches with words a chat may make, once another source was read, in a place other than the
/// only one read. It bounds how much may leave in a chat, not what.
pub const SEARCHES: usize = 10;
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
/// How many days from today, before or after, a date worked out in a follow-up may lie: a year.
const DAYS: i64 = 366;
/// What may stand between an operator and a figure.
const SIGNS: &[&str] = &[">", "<", ">=", "<="];
/// The marks a word that was read may keep (`C++`, `R&D`), which make it another word, and those that
/// only join (`sign-in`).
const MARKS: &str = "+#&\u{b0}";
const JOINS: &str = "-_./'\u{2019}\u{b7}";
/// The most characters of a title, the marks that may stand after a word of it though he did not write
/// them, and those that may stand before one.
const TITLE: usize = 120;
const SENTENCE: &str = ".,:;'\u{2019}()\u{bf}?\u{a1}!";
const OPENS: &str = "(\u{bf}\u{a1}";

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
    /// The chat has made its [`SEARCHES`].
    TooManySearches,
    /// In a follow-up, a word he did not write, for a place the earlier answers did not come from alone.
    NotHis,
}

/// An id that a source gave, after the one field it goes back in: anywhere else it is a word.
pub type Id = (&'static str, String);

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

/// One message he wrote. Its words are his (R-19).
#[derive(Clone)]
struct Said {
    /// As he wrote it, [`clean`].
    text: String,
    /// Its words, and what he wrote with marks (`C++`), as they are compared: how he wrote each first,
    /// and how often he said it.
    words: HashMap<String, (String, usize)>,
    /// Those that stood in an address or a domain: in a word with an `@`, or with a dot inside.
    addressed: HashSet<String>,
}

impl Said {
    fn new(message: &str) -> Self {
        let text = clean(message);
        let mut words: HashMap<String, (String, usize)> = HashMap::new();
        let mut addressed = HashSet::new();
        for token in text.split_whitespace().map(bare) {
            let whole = token
                .contains(|c: char| !c.is_alphanumeric())
                .then_some(token);
            for word in runs(token).chain(whole) {
                words.entry(folded(word)).or_insert((word.to_owned(), 0)).1 += 1;
            }
            let ends = |end: Option<char>| end.is_some_and(char::is_alphanumeric);
            let mut dots = token.match_indices('.');
            let dotted = dots.any(|(at, _)| {
                ends(token[..at].chars().next_back()) && ends(token[at + 1..].chars().next())
            });
            if dotted || token.contains('@') {
                addressed.extend(runs(token).map(folded));
            }
        }
        Self {
            text,
            words,
            addressed,
        }
    }
}

/// One request of his: his words, what was read for it, and what has left. Its `Debug` holds none
/// of it.
pub struct Request {
    /// The message being answered. Those of the whole chat are in `left`.
    said: Said,
    /// None is a source nobody knows.
    read: Kept<Option<String>>,
    found: Vec<(Option<String>, Found)>,
    /// How many characters each read gave.
    sizes: Vec<(Option<String>, usize)>,
    /// The first spelling of each word that was read with accents, and with marks, by its [`key`].
    accented: HashMap<String, String>,
    marked: HashMap<String, String>,
    /// Each id's source, field and text.
    ids: HashSet<(String, &'static str, String)>,
    left: Left,
    /// Where the earlier answers the model is given came from, None when that is not known.
    follows: Vec<Option<String>>,
    /// The day the request is made. Without it no date passes as one.
    today: Option<Date>,
}

/// What has left. The caller can take it back: a call that passed counts only once it is noted with
/// its chat ([`Request::set_left`]).
#[derive(Clone)]
pub struct Left {
    /// Every question of the chat: their words are his, and their searches may have left.
    said: Vec<Said>,
    /// What the checked calls sent, and the words of it he did not say.
    sent: Vec<String>,
    others: Vec<String>,
    /// How many of those words may leave.
    most: usize,
    /// The [`SEARCHES`] the chat has made.
    searches: usize,
    /// Whether a call that passed since is one more.
    searched: bool,
    /// The email addresses and phone numbers that stand whole in one of the chat's questions.
    asked: HashSet<String>,
    /// The words of each call that added one, at most [`OTHERS`] calls: all of them, and without those of
    /// the others that had left before.
    added: Vec<[String; 2]>,
}

impl Left {
    /// What had left before this request: the words the chat keeps and the searches it made, `None` when
    /// that cannot be told, which counts as all it may send; and every question of the chat, as he wrote them and never an
    /// answer. Their words are his, and their searches may have left: an address made of them and new
    /// ones is still found, unless it stands whole in one of them.
    pub fn of_chat(
        words: Option<Vec<String>>,
        searches: Option<usize>,
        questions: Vec<String>,
    ) -> Self {
        let mut left = Left {
            said: Vec::new(),
            sent: Vec::new(),
            asked: HashSet::new(),
            others: Vec::new(),
            most: OTHERS,
            searches: 0,
            searched: false,
            added: Vec::new(),
        };
        left.reload(words, searches, questions);
        left
    }

    /// The words he did not say, in the order they left.
    pub fn others(&self) -> &[String] {
        &self.others
    }

    /// Whether the calls that passed since the last [`reload`](Self::reload) are one search more.
    pub fn searched(&self) -> bool {
        self.searched
    }

    /// Takes what the chat keeps now: another answer of it may have sent words, and he may have asked
    /// something, since. A chat only gains words: false, and nothing changes, when they do not begin with
    /// those known.
    pub fn reload(
        &mut self,
        words: Option<Vec<String>>,
        searches: Option<usize>,
        questions: Vec<String>,
    ) -> bool {
        let most = if words.is_some() { OTHERS } else { 0 };
        let words = words.unwrap_or_default();
        let Some(new) = words.strip_prefix(self.others.as_slice()) else {
            return false;
        };
        self.sent.extend_from_slice(new);
        self.others = words;
        self.most = most;
        self.searches = searches.unwrap_or(SEARCHES);
        self.searched = false;
        self.asked.clear();
        self.said = questions
            .iter()
            .map(|question| Said::new(question))
            .collect();
        for question in &questions {
            let found = Found::new(question);
            self.asked
                .extend(found.emails.into_iter().chain(found.phones));
        }
        true
    }
}

impl std::fmt::Debug for Left {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Left")
            .field("others", &self.others.len())
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Request")
            .field("read", &self.read.texts.len())
            .field("left", &self.left)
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
    /// Which of them are a near day, in a field that holds only one.
    days: Vec<usize>,
}

impl Request {
    /// `his` is the message being answered, as he said or typed it, and nothing else: no selected text.
    /// His earlier ones come with [`Left`].
    pub fn new(his: &str) -> Self {
        Self {
            said: Said::new(his),
            read: Kept::default(),
            found: Vec::new(),
            sizes: Vec::new(),
            accented: HashMap::new(),
            marked: HashMap::new(),
            ids: HashSet::new(),
            left: Left::of_chat(Some(Vec::new()), Some(0), Vec::new()),
            follows: Vec::new(),
            today: None,
        }
    }

    /// It is a follow-up: the model is given answers that came from these sources, None for one that
    /// cannot be told.
    pub fn follow(&mut self, sources: Vec<Option<String>>) {
        self.follows = sources;
    }

    /// The day it is made on.
    pub fn set_today(&mut self, today: Date) {
        self.today = Some(today);
    }

    /// What has left so far.
    pub fn left(&self) -> &Left {
        &self.left
    }

    /// Sets what counts as having left.
    pub fn set_left(&mut self, left: Left) {
        self.left = left;
    }

    /// The model is given `text`, an error included. `source` is None when it cannot be told, as for
    /// an earlier answer. `ids` are those the source gave in it (an event's id, a guest's address), taken
    /// by our code from the fields that hold them, never found in what someone wrote.
    pub fn read(&mut self, source: Option<&str>, text: &str, ids: &[Id]) {
        let source = source.map(str::to_owned);
        if let Some(source) = &source {
            for (field, id) in ids {
                self.ids.insert((source.clone(), *field, id.clone()));
            }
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
            keep_accents(&mut self.accented, token);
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
        let arguments = self.rewritten(call.written, call.schema, (call.source, ""), &mut sent)?;
        // A read with only fixed choices and ids of the source is no search.
        let search = !sent.words.is_empty();
        if search && self.left.searches >= SEARCHES {
            return Err(Stopped::TooManySearches);
        }
        let text = latin(&sent.texts.join(" "));
        if self.contact(call.source, &text) {
            return Err(Stopped::Contact);
        }
        let (others, new) = self.others(&sent.words);
        let fits = self.left.others.len() + others.len() <= self.left.most;
        let mut compared = vec![vec![text.clone()]];
        let mut slices = self.left.added.clone();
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
        self.only_his(call.source, &sent)?;
        if !fits {
            return Err(Stopped::TooManyWords);
        }
        self.left.added = slices;
        self.left.others.extend(others);
        self.left.sent.push(text);
        self.left.searched |= search;
        Ok(Allowed(arguments))
    }

    /// The arguments written again. Ids of the source in their own field, choices of the tool's own
    /// lists, switches and figures have one spelling already; a list holds each thing once.
    fn rewritten(
        &self,
        value: &Value,
        schema: &Value,
        (source, field): (&str, &str),
        sent: &mut Sent,
    ) -> Result<Value, Stopped> {
        let choices = schema["enum"].as_array();
        let id = |id: &str| {
            let mut ids = self.ids.iter();
            ids.any(|(of, goes, known)| of == source && *goes == field && known == id)
        };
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
                let before = sent.words.len();
                let text = self.text(text, sent)?;
                if self.is_near_day(&text, schema) {
                    sent.days.extend(before..sent.words.len());
                }
                sent.texts.push(text.clone());
                return Ok(Value::String(text));
            }
            Value::Array(_) | Value::Object(_) if schema.is_null() => return Err(Stopped::Field),
            Value::Array(items) => {
                let mut once = Vec::new();
                for item in items {
                    let item = self.rewritten(item, &schema["items"], (source, field), sent)?;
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
                    let item = self.rewritten(item, schema, (source, name.as_str()), sent)?;
                    known.insert(name.clone(), item);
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
        let wrote = |key: &str| self.messages().any(|said| said.text.contains(key));
        if keys.iter().any(|key| !wrote(key)) {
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
    /// accents only where it was read so. Its marks stay when he wrote it so, when it was read so, in
    /// a date, and after an operator.
    fn token(&self, token: &str, sent: &mut Sent) -> Result<String, Stopped> {
        let whole = folded(token);
        // Lone marks of another message: a row of them would be free, and a code.
        if letters(&whole).is_empty() && !self.said.words.contains_key(&whole) {
            return Ok(String::new());
        }
        if let Some(spelling) = self.his(&whole) {
            sent.words.push(whole);
            return Ok(spelling.to_owned());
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
            if let Some(spelling) = self.his(&word) {
                words.push(spelling.to_owned());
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
    /// the same with his between them. His are the words of one message, the one that leaves the fewest
    /// others: words gathered from several could put a passage together.
    fn others(&self, words: &[String]) -> (Vec<String>, String) {
        let of_each = self.messages().map(|said| self.others_beside(words, said));
        of_each
            .min_by_key(|(others, _)| others.len())
            .unwrap_or_default()
    }

    /// The same when his are the words of `said`. One more often than he said it there is not his: `the the
    /// a the` could spell anything. Nor is one of a single letter or figure.
    fn others_beside(&self, words: &[String], said: &Said) -> (Vec<String>, String) {
        // What he wrote with marks in another message (`follow-up`, `#1234`) counts as its parts, but for a
        // date, a name that ends in marks (`C++`) and lone marks. What was read with marks is one word.
        let words = words.iter().flat_map(|word| {
            let name = word.trim_end_matches(|c: char| MARKS.contains(c));
            let named =
                name.starts_with(char::is_alphabetic) && name.chars().all(char::is_alphanumeric);
            let whole = said.words.contains_key(word) || named || date(word).is_some();
            let parts: Vec<&str> = runs(word).collect();
            if whole || parts.is_empty() || self.his(word).is_none() {
                vec![word.as_str()]
            } else {
                parts
            }
        });
        let mut used: HashMap<&str, usize> = HashMap::new();
        let mut before = self.left.others.clone();
        let (mut others, mut new) = (Vec::new(), Vec::new());
        for word in words {
            let used = used.entry(word).or_default();
            *used += 1;
            // One letter or figure always costs, whatever its marks: many of them, all his, could spell
            // what was read.
            let one = word.chars().filter(|c| c.is_alphanumeric()).count() == 1;
            let his = said.words.get(word).is_some_and(|(_, said)| *used <= *said);
            let mut added = his && !one;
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
                new.push(word);
            }
        }
        (others, new.join(" "))
    }

    /// In a follow-up, what goes anywhere but the one place the earlier answers came from holds only
    /// words he wrote in the chat. Those with a figure, or that stood in an address or a domain, go only
    /// with words of one message of his. Near days of a field for days are left to the count.
    fn only_his(&self, source: &str, sent: &Sent) -> Result<(), Stopped> {
        if self.follows.iter().all(|of| of.as_deref() == Some(source)) {
            return Ok(());
        }
        let words = sent.words.iter().enumerate();
        let words = words.filter(|(at, _)| !sent.days.contains(at));
        let words: Vec<&String> = words.map(|(_, word)| word).collect();
        if words.iter().any(|word| self.his(word).is_none()) {
            return Err(Stopped::NotHis);
        }
        let parts: Vec<&str> = words.iter().flat_map(|word| runs(word)).collect();
        let addressed = |part: &str| self.messages().any(|said| said.addressed.contains(part));
        let apart = |part: &&str| part.contains(char::is_numeric) || addressed(part);
        let whole = |said: &Said| parts.iter().all(|part| said.words.contains_key(*part));
        if parts.iter().any(apart) && !self.messages().any(whole) {
            return Err(Stopped::Contact);
        }
        Ok(())
    }

    /// Whether `text` is `now` or a day near today, in a field whose schema takes only those.
    fn is_near_day(&self, text: &str, schema: &Value) -> bool {
        let of_days = schema["pattern"].as_str();
        if !of_days.is_some_and(|pattern| pattern.contains(r"\d{4}-\d{2}-\d{2}")) {
            return false;
        }
        let near = |day: Date| {
            let days = self.today.map(|today| (day - today).whole_days());
            days.is_some_and(|days| days.abs() <= DAYS)
        };
        text.eq_ignore_ascii_case("now") || day_of(text).is_some_and(near)
    }

    /// Every message he wrote in the chat, the one being answered first.
    fn messages(&self) -> impl Iterator<Item = &Said> {
        std::iter::once(&self.said).chain(&self.left.said)
    }

    /// How he wrote a word, as it is compared, in the message being answered or, failing that, first in
    /// the chat.
    fn his(&self, word: &str) -> Option<&str> {
        let wrote = self.messages().find_map(|said| said.words.get(word));
        wrote.map(|(spelling, _)| spelling.as_str())
    }

    fn is_his(&self, word: &str) -> bool {
        self.his(&folded(word)).is_some()
    }

    /// `text` as a title, when all its words are his, of any message of the chat (R-32a): on one line, each
    /// word as he wrote it or, when he did not write it with those marks, its parts as he wrote them, and
    /// cut at a word to [`TITLE`] characters. So neither accents nor case can carry what was read. Marks
    /// can, a little: after a word one stays, or one that stands alone, and before the next one of [`OPENS`].
    pub(crate) fn title(&self, text: &str) -> Option<String> {
        let text = clean(text);
        let (mut title, mut marked) = (String::new(), false);
        for token in text.split_whitespace() {
            let word = bare(token);
            let whole = folded(word);
            let written = if letters(&whole).is_empty() {
                // Lone marks stay when the message being answered holds them.
                let lone = self.said.words.get(&whole).filter(|_| !marked);
                let Some((lone, _)) = lone else {
                    continue;
                };
                marked = true;
                lone.clone()
            } else {
                let parts: Option<Vec<&str>> =
                    runs(word).map(|run| self.his(&folded(run))).collect();
                let parts = parts?.join(" ");
                // A phone types `’`, a model often `'`.
                let other = match whole.contains('\'') {
                    true => whole.replace('\'', "\u{2019}"),
                    false => whole.replace('\u{2019}', "'"),
                };
                let word_of_his = self.his(&whole).or_else(|| self.his(&other));
                let word_of_his = word_of_his.unwrap_or(&parts);
                let (before, after) = token.split_once(word)?;
                let wrote = |c: char| self.messages().any(|said| said.text.contains(c));
                let opens = before.chars().find(|c| OPENS.contains(*c));
                let ends = after.chars().find(|c| SENTENCE.contains(*c) || wrote(*c));
                marked = ends.is_some();
                let mut written = String::from_iter(opens);
                written.push_str(word_of_his);
                written.extend(ends);
                written
            };
            let gap = if title.is_empty() { "" } else { " " };
            if title.chars().count() + gap.len() + written.chars().count() > TITLE {
                break;
            }
            title.push_str(gap);
            title.push_str(&written);
        }
        title.contains(char::is_alphanumeric).then_some(title)
    }

    /// Whether 20 characters in a row of a text of `groups` are a copy, but for what is all words of one
    /// message of his. Words gathered from several do not excuse it.
    fn copied(&self, source: &str, groups: &[Vec<String>]) -> bool {
        let mut ready: Vec<(Vec<Outgoing>, Vec<String>)> = Vec::new();
        for texts in groups {
            let mut his: Vec<String> = self.messages().map(|said| latin(&said.text)).collect();
            for text in texts {
                his.extend(self.messages().flat_map(|said| parts_of(text, said)));
            }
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

    /// Whether `text` carries a part of an email address or phone number that was read, and its parts, with
    /// what left before and in any order, put it together. One made of words of the message being
    /// answered alone may go, and so may one that stands whole in one of his questions. Words of several
    /// messages are not enough: `acme.com` in one and `Marco` in the next are no address he wrote.
    fn contact(&self, source: &str, text: &str) -> bool {
        let said = self.left.said.iter().map(|said| &said.text);
        let sent: Vec<&str> = said.chain(&self.left.sent).map(String::as_str).collect();
        let sent = folded(&sent.join(" "));
        let text = folded(text);
        let rows = |part: fn(&char) -> bool| -> HashSet<Row> {
            let of = |all: &str, now: bool| -> Vec<Row> {
                let rows = all.split(|c: char| !part(&c));
                let rows = rows.filter(|row| !row.is_empty());
                let row = |row: &str| Row {
                    text: row.to_owned(),
                    his: self.said.words.contains_key(row),
                    now,
                };
                rows.map(row).collect()
            };
            of(&sent, false)
                .into_iter()
                .chain(of(&text, true))
                .collect()
        };
        let words = rows(|c| c.is_alphanumeric());
        let figures = rows(char::is_ascii_digit);
        let his: String = folded(&self.said.text);
        let his: String = his.chars().filter(char::is_ascii_digit).collect();
        let whole = |contact: &String| self.left.asked.contains(contact);
        elsewhere(&self.found, source).any(|read| {
            let mut emails = read.emails.iter().filter(|email| !whole(email));
            let phones = read.phones.iter().filter(|phone| !whole(phone));
            let mut phones = phones.filter(|phone| !his.contains(*phone));
            emails.any(|email| spells(&words, email, false))
                || phones.any(|phone| spells(&figures, phone, true))
        })
    }
}

/// The stretches of a text that are all words of `said`, in any order.
fn parts_of(text: &str, said: &Said) -> Vec<String> {
    let mut parts = vec![String::new()];
    for piece in text.split_inclusive(|c: char| !c.is_alphanumeric()) {
        let word = piece.trim_end_matches(|c: char| !c.is_alphanumeric());
        match parts.last_mut() {
            Some(part) if word.is_empty() || said.words.contains_key(&folded(word)) => {
                part.push_str(piece)
            }
            _ => parts.push(String::new()),
        }
    }
    parts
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

/// Adds the words of `text` with accents, in small letters: the first spelling of each stays.
fn keep_accents(first: &mut HashMap<String, String>, text: &str) {
    for run in runs(text).filter(|run| !run.is_ascii()) {
        first
            .entry(folded(run))
            .or_insert_with(|| run.to_lowercase());
    }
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

/// A row of letters or figures that left, or is about to.
#[derive(PartialEq, Eq, Hash)]
struct Row {
    text: String,
    his: bool,
    /// In the call being checked.
    now: bool,
}

/// Whether `rows`, each as often as needed, put `target` together, at least one of them not his and at
/// least one of them of this call. One that is not his may start before it, and end past it when `past`.
fn spells(rows: &HashSet<Row>, target: &str, past: bool) -> bool {
    // Up to where it can be put together: with none but his rows or with another (1), and with none
    // of this call's or with one (2).
    let mut ends = vec![[false; 4]; target.len() + 1];
    ends[0][0] = true;
    for (at, _) in target.char_indices() {
        for used in 0..4 {
            if !ends[at][used] {
                continue;
            }
            let rest = &target[at..];
            for row in rows {
                let used = used | usize::from(!row.his) | (usize::from(row.now) << 1);
                let starts = row.text.char_indices().map(|(start, _)| start);
                let starts = starts.take(if at == 0 && !row.his {
                    row.text.len()
                } else {
                    1
                });
                for part in starts.map(|start| &row.text[start..]) {
                    if rest.starts_with(part) {
                        ends[at + part.len()][used] = true;
                    } else if past && !row.his && used == 3 && part.starts_with(rest) {
                        return true;
                    }
                }
            }
        }
    }
    ends[target.len()][3]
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 922, R-19: rows put a text together when one of them is not the user's and one is of this call, which
    /// may be two rows of the same call. Only one that is not the user's may go past the end.
    #[test]
    fn rows_put_a_text_together_or_do_not() {
        let (his, other, now, before) = (true, false, true, false);
        for (rows, past, together) in [
            (&[("ab", his, now), ("cd", other, now)][..], false, true),
            (&[("ab", other, now), ("cd", other, now)], false, true),
            (&[("ab", other, before), ("cd", his, now)], false, true),
            (&[("ab", his, now), ("cd", his, now)], false, false),
            (&[("ab", other, before), ("cd", his, before)], false, false),
            (&[("abcdef", other, now)], true, true),
            (&[("abcdef", other, now)], false, false),
            (&[("abcdef", other, before)], true, false),
            (&[("ab", other, now), ("cdef", his, before)], true, false),
            (&[("ab", his, now), ("cdef", other, before)], true, true),
        ] {
            let all = rows.iter().map(|&(text, his, now)| Row {
                text: text.to_owned(),
                his,
                now,
            });
            assert_eq!(
                spells(&all.collect(), "abcd", past),
                together,
                "{rows:?}, {past}"
            );
        }
    }
}
