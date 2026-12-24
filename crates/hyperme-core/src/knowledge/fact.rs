//! A fact: one line of a page, and what telling, undoing, striking or editing it does to the pages
//! (spec 12, R-9 to R-16 and R-26). Each makes a plan ([`Change`]); nothing here writes.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::change::{Change, PageEdit, PagePart};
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

    /// As a model is offered them.
    pub(super) fn names() -> [&'static str; 10] {
        Self::ALL.map(|(_, tag)| tag.trim_start_matches(" #"))
    }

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
        let dates = self.dates.as_deref().unwrap_or_default();
        let (since, end) = dates.split_once('→').unwrap_or((dates, ""));
        let since = since.trim();
        // An end the user wrote stays, and what had not begun by today did not end today.
        if !end.trim().is_empty() || since > today {
            return self.clone();
        }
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
pub(super) fn one_line(words: &str) -> String {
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
/// list on the Mac, or the user's own `#private`, adds the private mark (R-26).
pub fn tell(
    fact: &Fact,
    replaces: Option<&Fact>,
    page: Page<'_>,
    today: &str,
) -> (Fact, Vec<PageEdit>) {
    let mut fact = fact.clone();
    fact.words = one_line(&fact.words);
    fact.told = true;
    fact.private |= private::is_marked(&fact.words) || private::is_sensitive(&fact.words);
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
/// made stay, since the user said yes to them by themselves (R-22), but for those an undo had made
/// again. Pages it took away come back.
pub fn undo(change: &Change, id: &str, at: &str) -> Change {
    let line = |edit: &PageEdit| {
        let mut edit = edit.clone();
        std::mem::swap(&mut edit.edit.from, &mut edit.edit.to);
        edit
    };
    let part = |part: &PagePart| {
        let mut part = part.clone();
        std::mem::swap(&mut part.edit.from, &mut part.edit.to);
        part
    };
    let again = change.undoes.is_some();
    Change {
        id: id.into(),
        at: at.into(),
        new_pages: change.gone_pages.clone(),
        edits: change.edits.iter().rev().map(line).collect(),
        parts: change.parts.iter().rev().map(part).collect(),
        gone_pages: change.new_pages.iter().filter(|_| again).cloned().collect(),
        undoes: Some(change.id.clone()),
        ..Change::default()
    }
}

/// The facts of one page as HyperMe last knew them, and what is known of the page now.
#[derive(Debug, Clone, Copy)]
pub struct Before<'a> {
    /// Its id.
    pub page: &'a str,
    pub facts: &'a [(String, Placed)],
    pub now: Now,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Now {
    /// It changed, and its text is given.
    Read,
    /// It did not change.
    Same,
    /// It is missing or cannot be read. A line that is gone elsewhere may be on it, so nothing
    /// counts as deleted (R-7).
    Unsure,
}

/// What the user did in the files (R-16).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ByHand {
    pub edits: Vec<PageEdit>,
    /// Fingerprints of the facts whose line they deleted: the same words are not learned again.
    pub struck: Vec<String>,
    /// Facts whose line is gone while a page is unsure, or is still in a file where no fact is
    /// read: nested, in a block of code, under a heading of the user's. They are not deleted: the
    /// caller keeps them known, and in no request, until they are back or gone.
    pub held: Vec<String>,
    /// Facts whose copies now say different things. Both stay, and Learned asks which is right.
    pub differ: Vec<String>,
}

/// A fact whose line is not where it was.
struct Gone<'a> {
    page: &'a str,
    id: &'a str,
    old: &'a Placed,
    /// The facts above and below it.
    between: [Option<&'a str>; 2],
}

impl Gone<'_> {
    fn says(&self) -> Option<Fact> {
        Fact::read(&self.old.line)
    }
}

/// What is left of an id at the end of a line, and the line without it.
fn cut_id(line: &str) -> Option<(&str, &str)> {
    let (words, id) = line.rsplit_once('^')?;
    let ours = id.len() <= 10
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    (ours && words.ends_with(char::is_whitespace)).then(|| (words.trim_end(), id))
}

/// What the user did to the lines of the pages that changed. New lines under Now and edited ones
/// count as told; a line moved to another page is at home there, with nothing to write; one that
/// lost its id, whole or in part, is known by its words or its place and has it again. A line typed
/// by hand is private only when they say so, and an edit never takes the mark off (R-26). `before`
/// has every page that changed or is unsure, and any other that holds one of their facts; `pages`
/// the ones that changed. A change made of these has no Undo: it follows the user's hand.
pub fn by_hand(
    before: &[Before<'_>],
    pages: &[Page<'_>],
    mut new_id: impl FnMut() -> String,
) -> ByHand {
    let mut known: HashMap<&str, Vec<&Placed>> = HashMap::new();
    for (id, placed) in before.iter().flat_map(|b| b.facts) {
        known.entry(id).or_default().push(placed);
    }
    let read: Vec<_> = pages.iter().map(|p| page::lines_of_facts(p.text)).collect();
    let at_end: HashSet<&str> = read
        .iter()
        .flatten()
        .filter_map(|l| l.0.as_deref())
        .collect();
    // The end of a line is where people type: what follows the id is still that fact.
    let typed_after = |line: &str| {
        let mut ids = line.split_whitespace().filter_map(|w| w.strip_prefix('^'));
        let id = ids.find(|id| known.contains_key(id) && !at_end.contains(id))?;
        let (words, after) = line.split_once(&format!("^{id}"))?;
        Some((id.to_owned(), format!("{}{after}", words.trim_end())))
    };
    struct Line<'a> {
        page: &'a Page<'a>,
        placed: &'a Placed,
        id: Option<String>,
        fact: Fact,
        /// The ids above and below it.
        between: [Option<&'a str>; 2],
    }
    let mut lines = Vec::new();
    for (page, all) in pages.iter().zip(&read) {
        for (n, (id, placed)) in all.iter().enumerate() {
            let (id, line) = match (id, typed_after(&placed.line)) {
                (Some(id), _) => (Some(id.clone()), placed.line.clone()),
                (None, Some((id, line))) => (Some(id), line),
                (None, None) => (None, placed.line.clone()),
            };
            let id_at = |n: Option<usize>| all.get(n?)?.0.as_deref();
            let between = [id_at(n.checked_sub(1)), id_at(Some(n + 1))];
            if let Some(fact) = Fact::read(&line) {
                lines.push(Line {
                    page,
                    placed,
                    id,
                    fact,
                    between,
                });
            }
        }
    }
    let same = || {
        let same = before.iter().filter(|b| b.now == Now::Same);
        same.flat_map(|b| b.facts)
    };
    let mut there: HashSet<&str> = lines.iter().filter_map(|l| l.id.as_deref()).collect();
    there.extend(same().map(|(id, _)| id.as_str()));
    let mut gone: Vec<Gone<'_>> = Vec::new();
    for b in before.iter().filter(|b| b.now == Now::Read) {
        for (n, (id, old)) in b.facts.iter().enumerate() {
            if !there.contains(id.as_str()) && !gone.iter().any(|g| g.id == id) {
                let id_at = |n: Option<usize>| Some(b.facts.get(n?)?.0.as_str());
                gone.push(Gone {
                    page: b.page,
                    id,
                    old,
                    between: [id_at(n.checked_sub(1)), id_at(Some(n + 1))],
                });
            }
        }
    }

    let mut done = ByHand::default();
    let mut said: HashSet<String> = HashSet::new();
    let mut copies: HashMap<String, Vec<Fact>> = HashMap::new();
    // First the lines that lost their id and still say which fact they are, so that none of them is
    // taken for another's by its place.
    let mut again: HashMap<usize, Gone<'_>> = HashMap::new();
    let lost = |n: &usize| lines[*n].id.is_none();
    type Way<'a> = &'a dyn Fn(&Line<'_>, &Gone<'_>) -> bool;
    let ways: [Way<'_>; 3] = [
        &|line, gone| {
            let part = cut_id(&line.placed.line);
            part.is_some_and(|(_, part)| !part.is_empty() && gone.id.starts_with(part))
        },
        &|line, gone| {
            let words = cut_id(&line.placed.line)
                .and_then(|(words, _)| Fact::read(words))
                .map_or_else(|| fingerprint(&line.fact.words), |f| fingerprint(&f.words));
            gone.says().is_some_and(|f| fingerprint(&f.words) == words)
        },
        &|line, gone| {
            let place = line.placed.section == gone.old.section && line.between == gone.between;
            place && line.page.id == gone.page
        },
    ];
    for way in ways {
        for n in (0..lines.len()).filter(lost) {
            if !again.contains_key(&n)
                && let Some(at) = gone.iter().position(|gone| way(&lines[n], gone))
            {
                again.insert(n, gone.remove(at));
            }
        }
    }
    for (n, line) in lines.iter().enumerate() {
        let (placed, mut fact) = (line.placed, line.fact.clone());
        let old = match (&line.id, again.get(&n)) {
            (Some(id), _) => {
                fact.id.clone_from(id);
                known.get(id.as_str())
            }
            (None, Some(gone)) => {
                if let Some(whole) = cut_id(&placed.line).and_then(|(words, _)| Fact::read(words)) {
                    fact = whole;
                }
                gone.id.clone_into(&mut fact.id);
                known.get(gone.id)
            }
            // Only what is typed under Now is a new fact.
            (None, None) if placed.section != Section::Now => {
                said.insert(fingerprint(&fact.words));
                continue;
            }
            (None, None) => {
                fact.id = new_id();
                // It may be a private one written anew: which cannot be told, so it is kept.
                let private = |g: &&Gone<'_>| g.says().is_some_and(|f| f.private);
                let mut here = gone.iter().filter(|g| g.page == line.page.id);
                fact.private |= here.any(|g| private(&g));
                None
            }
        };
        said.insert(fingerprint(&fact.words));
        let is_old = |line: &str| old.is_some_and(|old| old.iter().any(|old| old.line == line));
        // An id nobody knows is a line HyperMe wrote and has not read back yet.
        if !is_old(&placed.line) && (line.id.is_none() || old.is_some()) {
            // With only its id given back, nobody said anything new.
            if !is_old(&fact.line()) {
                let marked = |old: &&Placed| Fact::read(&old.line).is_some_and(|old| old.private);
                fact.told = true;
                fact.private |= private::is_marked(&fact.words);
                fact.private |= old.is_some_and(|old| old.iter().any(marked));
            }
            let to = fact.placed(placed.section);
            if to.as_ref() != Some(placed) {
                let edit = line.page.edit(&fact.id, Some(placed.clone()), to);
                done.edits.push(edit);
            }
        }
        copies.entry(fact.id.clone()).or_default().push(fact);
    }
    for (id, placed) in same() {
        if let Some(fact) = Fact::read(&placed.line) {
            said.insert(fingerprint(&fact.words));
            if let Some(all) = copies.get_mut(id) {
                all.push(fact);
            }
        }
    }
    let says = |f: &Fact| (f.words.clone(), f.kind, f.dates.clone(), f.private);
    let differ = copies
        .iter()
        .filter(|(_, all)| all.iter().any(|f| says(f) != says(&all[0])));
    done.differ = differ.map(|(id, _)| id.clone()).collect();
    done.differ.sort();
    let unsure = before.iter().any(|b| b.now == Now::Unsure);
    for gone in gone {
        if unsure || pages.iter().any(|p| page::still_has(p.text, gone.id)) {
            done.held.push(gone.id.to_owned());
        } else if let Some(fact) = gone.says() {
            // Of two lines that said the same, the user kept one: those words are not wrong.
            let words = fingerprint(&fact.words);
            if !said.contains(&words) {
                done.struck.push(words);
            }
        }
    }
    done
}
