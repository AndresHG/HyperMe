//! A fact: one line of a page, and what telling, undoing, striking or editing it does to the pages
//! (spec 12, R-9 to R-16 and R-26). Each makes a plan ([`Change`]); nothing here writes.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::change::{Change, PageEdit};
use super::page::{self, LineEdit, Placed, Section};
use super::private;
use super::who::words;

/// What a fact is, written on its line as `#preference`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FactKind {
    Decision,
    Commitment,
    Date,
    Terms,
    Requirement,
    Status,
    Risk,
    Role,
    Preference,
    Event,
}

impl FactKind {
    const ALL: [(Self, &str); 10] = [
        (Self::Decision, " #decision"),
        (Self::Commitment, " #commitment"),
        (Self::Date, " #date"),
        (Self::Terms, " #terms"),
        (Self::Requirement, " #requirement"),
        (Self::Status, " #status"),
        (Self::Risk, " #risk"),
        (Self::Role, " #role"),
        (Self::Preference, " #preference"),
        (Self::Event, " #event"),
    ];

    fn tag(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(k, _)| *k == self)
            .map_or("", |(_, tag)| tag)
    }
}

const TOLD: &str = " · told";
const PRIVATE: &str = " #private";

/// A fact as its line says it: `- words #kind (dates) [[source]] · told #private ^id`. What is not
/// recognised stays in the words, so a line is never cut short.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fact {
    pub id: String,
    pub words: String,
    pub kind: Option<FactKind>,
    /// `2026-11-12`, `2024-03 →` or `2021 → 2024-02`, as the line has it.
    pub dates: Option<String>,
    /// The page of the meeting it was learned in.
    pub source: Option<String>,
    /// Said or written by the user, which outranks what was learned (R-12).
    pub told: bool,
    pub private: bool,
}

impl Fact {
    /// Reads a line of a page; one the user just typed has no id yet.
    pub fn read(line: &str) -> Option<Self> {
        let line = line.trim_end();
        let id = page::fact_id(line).unwrap_or_default();
        let rest = line.strip_prefix("- ")?;
        let mut rest = match id {
            "" => rest,
            id => rest.strip_suffix(id)?.strip_suffix(" ^")?,
        }
        .trim();
        let mut fact = Self {
            id: id.to_owned(),
            ..Self::default()
        };
        loop {
            rest = rest.trim_end();
            let kind = FactKind::ALL.iter().find(|(_, tag)| rest.ends_with(tag));
            if let Some(words) = rest.strip_suffix(TOLD).filter(|_| !fact.told) {
                (fact.told, rest) = (true, words);
            } else if let Some(words) = rest.strip_suffix(PRIVATE).filter(|_| !fact.private) {
                (fact.private, rest) = (true, words);
            } else if let (Some((kind, tag)), None) = (kind, fact.kind) {
                (fact.kind, rest) = (Some(*kind), &rest[..rest.len() - tag.len()]);
            } else if let (Some((words, dates)), None) = (dates(rest), &fact.dates) {
                (fact.dates, rest) = (Some(dates.to_owned()), words);
            } else if let (Some((words, source)), None, None) =
                (source(rest), &fact.source, &fact.dates)
            {
                (fact.source, rest) = (Some(source.to_owned()), words);
            } else {
                break;
            }
        }
        fact.words = rest.to_owned();
        // `- - -`, an empty check box and an id with its words deleted say nothing.
        let says = |w: &str| !w.starts_with('^') && w.contains(char::is_alphanumeric);
        fact.words.split_whitespace().any(says).then_some(fact)
    }

    /// The line, without the id when there is none yet.
    pub fn line(&self) -> String {
        let mut line = format!("- {}", self.words);
        line += self.kind.map_or("", FactKind::tag);
        if let Some(dates) = &self.dates {
            line += &format!(" ({dates})");
        }
        if let Some(source) = &self.source {
            line += &format!(" [[{source}]]");
        }
        line += if self.told { TOLD } else { "" };
        line += if self.private { PRIVATE } else { "" };
        if !self.id.is_empty() {
            line += &format!(" ^{}", self.id);
        }
        line
    }

    fn placed(&self, section: Section) -> Option<Placed> {
        Some(Placed {
            section,
            line: self.line(),
        })
    }

    /// As History has it, true until `today` (R-11).
    fn ended(&self, today: &str) -> Self {
        let since = self.dates.as_deref().unwrap_or_default();
        let since = since.split('→').next().unwrap_or_default().trim();
        Self {
            dates: Some(format!("{since} → {today}").trim_start().to_owned()),
            ..self.clone()
        }
    }

    /// As History has it, struck because it was wrong (R-14).
    fn wrong(&self, today: &str) -> Self {
        Self {
            words: format!("~~{}~~", self.words),
            dates: Some(format!("wrong, {today}")),
            ..self.clone()
        }
    }
}

/// Words said by a person or a model may hold line breaks; a fact is one line.
fn one_line(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `2026`, `2026-11` or `2026-11-12`: a desk's phone number in brackets is none.
fn is_date(text: &str) -> bool {
    let parts: Vec<_> = text.split('-').collect();
    let digits = parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()));
    let long = [4, 2, 2];
    let form = parts.len() <= 3 && parts.iter().zip(long).all(|(p, n)| p.len() == n);
    digits && form && (text.starts_with("19") || text.starts_with("20"))
}

/// `words (2026-11-12)` in two.
fn dates(text: &str) -> Option<(&str, &str)> {
    let (words, dates) = text.strip_suffix(')')?.rsplit_once(" (")?;
    let mut ends = dates.split('→').map(str::trim);
    let known = ends.clone().count() <= 2 && ends.clone().any(|d| !d.is_empty());
    let ours = known && ends.all(|d| d.is_empty() || is_date(d));
    let ours = ours || dates.starts_with("wrong, ");
    ours.then_some((words, dates))
}

/// `words (2026-11-12) [[Weekly]]` in two. Without a date before it, a link is part of the words.
fn source(text: &str) -> Option<(&str, &str)> {
    let (words, source) = text.strip_suffix("]]")?.rsplit_once(" [[")?;
    dates(words.trim_end()).map(|_| (words, source))
}

/// The same words are the same fact whatever their case, accents and marks, but C is not C++. Kept
/// in place of the words, so that Forget can leave it (R-14, R-18).
pub fn fingerprint(text: &str) -> String {
    let text = text.strip_prefix("[x] ").unwrap_or(text);
    let text = text.replace('+', " plus ").replace('#', " sharp ");
    let hash = Sha256::digest(words(&text).join(" "));
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// A page as it was just read.
#[derive(Debug, Clone, Copy)]
pub struct Page<'a> {
    pub id: &'a str,
    pub path: &'a str,
    pub text: &'a str,
}

impl Page<'_> {
    fn edit(&self, fact: &str, from: Option<Placed>, to: Option<Placed>) -> PageEdit {
        PageEdit {
            page: self.id.to_owned(),
            path: self.path.to_owned(),
            edit: LineEdit {
                fact: fact.to_owned(),
                from,
                to,
            },
        }
    }

    /// The line of a fact under Now, as the user may have written it. When it says something else
    /// by now, the edit is of a line that is not there, and the store refuses it (R-4).
    fn line_of(&self, fact: &Fact) -> Option<Placed> {
        let is = |placed: &Placed| {
            placed.section == Section::Now && Fact::read(&placed.line).as_ref() == Some(fact)
        };
        let mut lines = page::facts(self.text).into_iter().map(|(_, placed)| placed);
        lines.find(is).or_else(|| fact.placed(Section::Now))
    }

    /// What this page says now, in its order.
    pub fn current(&self) -> Vec<Fact> {
        let now = page::facts(self.text).into_iter();
        now.filter(|(_, placed)| placed.section == Section::Now)
            .filter_map(|(_, placed)| Fact::read(&placed.line))
            .collect()
    }
}

/// The facts a new one may replace: the last two of its kind on its page (R-13). The user chooses;
/// no model is asked.
pub fn may_replace(new: &Fact, page: Page<'_>) -> Vec<Fact> {
    let mut same = page.current();
    same.retain(|old| new.kind.is_some() && old.kind == new.kind && old.id != new.id);
    same.into_iter().rev().take(2).collect()
}

/// Puts a told fact on its page, and moves the one the user said it replaces to History. The word
/// list on the Mac adds the private mark and never takes it off (R-26).
pub fn tell(
    fact: &Fact,
    replaces: Option<&Fact>,
    page: Page<'_>,
    today: &str,
) -> (Fact, Vec<PageEdit>) {
    let mut fact = fact.clone();
    fact.words = one_line(&fact.words);
    fact.told = true;
    fact.private |= private::is_private(&fact.words);
    let mut edits: Vec<_> = replaces
        .map(|old| {
            let ended = old.ended(today).placed(Section::History);
            page.edit(&old.id, page.line_of(old), ended)
        })
        .into_iter()
        .collect();
    edits.push(page.edit(&fact.id, None, fact.placed(Section::Now)));
    (fact, edits)
}

/// Strikes a fact, and keeps its fingerprint so that it is not learned again (R-14). A told one is
/// saved all the same if the user says it again: only learning looks at the fingerprints.
pub fn strike(fact: &Fact, page: Page<'_>, today: &str, id: &str, at: &str) -> Change {
    let struck = fact.wrong(today).placed(Section::History);
    Change {
        id: id.into(),
        at: at.into(),
        edits: vec![page.edit(&fact.id, page.line_of(fact), struck)],
        struck: vec![fingerprint(&fact.words)],
        ..Change::default()
    }
}

/// The change that takes another back: every line as it was, last first (R-14). Undoing twice does
/// nothing the second time, and a line edited since is refused by the store. Pages that the change
/// made stay: the user said yes to them by themselves (R-22).
pub fn undo(change: &Change, id: &str, at: &str) -> Change {
    let back = |edit: &PageEdit| {
        let mut edit = edit.clone();
        std::mem::swap(&mut edit.edit.from, &mut edit.edit.to);
        edit
    };
    Change {
        id: id.into(),
        at: at.into(),
        new_pages: Vec::new(),
        edits: change.edits.iter().rev().map(back).collect(),
        struck: Vec::new(),
        undoes: Some(change.id.clone()),
    }
}

/// What the user did to a page's lines by hand since `before`, its facts as HyperMe last knew them
/// (R-16): new lines and edited ones count as told, with the private mark the word list gives or
/// the line had. `new_id` makes the ids. Lines that are gone are for the caller, which knows
/// whether another page has them now. A change made of these has no Undo: it follows the user's hand.
pub fn by_hand(
    before: &[(String, Placed)],
    page: Page<'_>,
    mut new_id: impl FnMut() -> String,
) -> Vec<PageEdit> {
    let lines = page::lines_of_facts(page.text);
    let mut edits = Vec::new();
    for (id, placed) in &lines {
        let known = |id: &str| before.iter().find(|(b, _)| b == id).map(|(_, old)| old);
        // The end of a line is where people type: what follows the id is still that fact.
        let inside = || {
            let (id, _) = before
                .iter()
                .find(|(id, _)| placed.line.contains(&format!(" ^{id} ")))?;
            let elsewhere = lines.iter().any(|(other, _)| other.as_ref() == Some(id));
            (!elsewhere).then(|| (id.clone(), placed.line.replacen(&format!(" ^{id}"), "", 1)))
        };
        let (id, line) = match id {
            Some(id) => (Some(id.clone()), placed.line.clone()),
            None => inside().map_or((None, placed.line.clone()), |(id, line)| (Some(id), line)),
        };
        let Some(mut fact) = Fact::read(&line) else {
            continue;
        };
        match (id.as_deref(), id.as_deref().and_then(known)) {
            // Only what is typed under Now is a new fact.
            (None, _) if placed.section == Section::Now => fact.id = new_id(),
            (Some(id), Some(old)) => {
                if placed.line == old.line {
                    continue;
                }
                fact.id = id.to_owned();
                // Taken off by hand, the mark comes back: only Learned takes it off.
                fact.private |= Fact::read(&old.line).is_some_and(|old| old.private);
            }
            _ => continue,
        }
        fact.told = true;
        fact.private |= private::is_private(&fact.words);
        let to = fact.placed(placed.section);
        if to.as_ref() != Some(placed) {
            edits.push(page.edit(&fact.id, Some(placed.clone()), to));
        }
    }
    edits
}
