//! A fact: one line of a page, and what telling, undoing, striking or editing it does to the pages
//! (spec 12, R-9 to R-16 and R-26). Each makes a plan ([`Change`]); nothing here writes.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::change::{Change, PageEdit, PagePart, Struck};
use super::copies::shown;
use super::page::{self, Kind, LineEdit, Placed, Section};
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
const DUE: &str = " 📅 ";

/// A fact as its line says it: `- words #kind 📅 due (dates) [[source]] · told #private ^id`. What is not
/// recognised stays in the words, so a line is never cut short.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fact {
    pub id: String,
    pub words: String,
    pub kind: Option<FactKind>,
    /// The day it speaks of, a deadline or an event's: `2027-01-15`, or `2027-01` when only the
    /// month was said.
    pub due: Option<String>,
    /// Since when it is true, or when it was said: `2026-11-12`, `2024-03 →` or `2021 → 2024-02`,
    /// as the line has it.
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
            } else if let (Some((words, day)), None) = (due(rest), &fact.due) {
                (fact.due, rest) = (Some(day.to_owned()), words);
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
        if let Some(due) = &self.due {
            line += &format!("{DUE}{due}");
        }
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

    /// What two lines of it must agree on. Who said it and the private mark are put right by code.
    pub(super) fn says(&self) -> (&str, Option<FactKind>, [Option<&str>; 3]) {
        let rest = [&self.due, &self.dates, &self.source];
        (&self.words, self.kind, rest.map(Option::as_deref))
    }

    /// What it says, to know it again: its words as they are shown, wherever their links lead, and
    /// its day, so that the right one can be learned after a wrong one.
    pub fn fingerprint(&self) -> String {
        let due = self.due.as_deref().unwrap_or_default();
        fingerprint(&format!("{} {due}", shown(&self.words)))
    }

    /// A commitment is open while it is under Now and its box is not ticked.
    pub fn is_open(&self, section: Section) -> bool {
        self.kind == Some(FactKind::Commitment) && section == Section::Now && !is_done(&self.words)
    }

    /// Something somebody has to do.
    pub fn is_owed(&self) -> bool {
        self.kind == Some(FactKind::Commitment)
    }

    /// Whether a page of this kind can be its home: a commitment is at home with whoever owes it,
    /// and a project or a meeting owes nothing. When not, a card asks who does.
    pub fn may_be_of(&self, page: Kind) -> bool {
        !self.is_owed() || !matches!(page, Kind::Context | Kind::Meeting)
    }

    pub(super) fn placed(&self, section: Section) -> Option<Placed> {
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
pub(super) fn is_date(text: &str) -> bool {
    let parts: Vec<_> = text.split('-').collect();
    let digits = parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()));
    let long = [4, 2, 2];
    let form = parts.len() <= 3 && parts.iter().zip(long).all(|(p, n)| p.len() == n);
    digits && form && (text.starts_with("19") || text.starts_with("20"))
}

/// `words 📅 2027-01-15` in two. A year alone is no day to be ready for.
fn due(text: &str) -> Option<(&str, &str)> {
    let (words, day) = text.rsplit_once(DUE.trim_end())?;
    // The sign may be followed by a character that says how it looks.
    let day = day.trim_start_matches('\u{fe0f}').strip_prefix(' ')?.trim();
    (is_date(day) && day.len() > 4).then_some((words, day))
}

fn is_done(words: &str) -> bool {
    words.starts_with("[x] ") || words.starts_with("[X] ")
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
    let text = if is_done(text) { &text[4..] } else { text };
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
    pub(super) fn edit(&self, fact: &str, from: Option<Placed>, to: Option<Placed>) -> PageEdit {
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

    /// The words of this fact, wrong of this page.
    pub fn struck(&self, fact: &Fact) -> Struck {
        Struck {
            page: self.id.to_owned(),
            words: fact.fingerprint(),
        }
    }

    /// The fact goes to History, true until `today` (R-11).
    pub(super) fn ends(&self, fact: &Fact, today: &str) -> PageEdit {
        let ended = fact.ended(today).placed(Section::History);
        self.edit(&fact.id, self.line_of(fact), ended)
    }

    /// A current fact says it with other words.
    pub(super) fn becomes(&self, old: &Fact, new: &Fact) -> PageEdit {
        self.edit(&old.id, self.line_of(old), new.placed(Section::Now))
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
    fact.told = true;
    put(&fact, replaces, page, today)
}

/// The same for a fact that was learned, or told already.
pub(super) fn put(
    fact: &Fact,
    replaces: Option<&Fact>,
    page: Page<'_>,
    today: &str,
) -> (Fact, Vec<PageEdit>) {
    let mut fact = fact.clone();
    fact.words = one_line(&fact.words);
    fact.private |= private::is_marked(&fact.words) || private::is_sensitive(&fact.words);
    let mut edits: Vec<_> = replaces
        .map(|old| page.ends(old, today))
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
        struck: vec![page.struck(fact)],
        ..Change::default()
    }
}

fn is_now(placed: Option<&Placed>) -> bool {
    placed.is_some_and(|p| p.section == Section::Now)
}

/// Where a change brings a fact to its own page.
fn brought(change: &Change, fact: &str) -> Option<usize> {
    let new =
        |e: &PageEdit| e.edit.fact == fact && e.edit.from.is_none() && is_now(e.edit.to.as_ref());
    change.edits.iter().position(new)
}

/// The fact that a new one of the same change ended.
pub fn ended_by<'a>(change: &'a Change, fact: &str) -> Option<&'a str> {
    let at = brought(change, fact)?;
    let before = &change.edits[at.checked_sub(1)?];
    let past = |placed: &Placed| placed.section == Section::History;
    let ended = before.page == change.edits[at].page
        && is_now(before.edit.from.as_ref())
        && before.edit.to.as_ref().is_some_and(past);
    ended.then_some(before.edit.fact.as_str())
}

/// The part of a change that is one of its facts, with the one that fact ended: a read saves many
/// at once, and one can be taken back alone (R-14). [`put`] ends a learned fact just before the one
/// that replaces it, which is how the two are known here; one the user replaced is a later change. `None` when the change did not bring it.
pub fn only(change: &Change, fact: &str) -> Option<Change> {
    brought(change, fact)?;
    let ended = ended_by(change, fact);
    let of_it = |e: &&PageEdit| e.edit.fact == fact || Some(e.edit.fact.as_str()) == ended;
    Some(Change {
        id: change.id.clone(),
        at: change.at.clone(),
        edits: change.edits.iter().filter(of_it).cloned().collect(),
        ..Change::default()
    })
}

/// The lines of a fact as HyperMe's later changes left them, on its own page and on the others: a link
/// corrected, the private mark taken off, one that was deleted and is back, or one of those taken back.
/// `later` has what was written after the change that brought it. What the user wrote is in none of
/// them, so an undo finds their words instead of these and leaves them.
pub fn follow(brought: &mut Change, fact: &str, later: &[PageEdit]) {
    let steps = || later.iter().filter(|e| e.edit.fact == fact);
    brought.edits.retain_mut(|PageEdit { page, path, edit }| {
        if edit.fact != fact || edit.to.is_none() {
            return true;
        }
        let home = is_own(edit);
        let (mut at, mut now, mut last) = ((&*page, &*path), &edit.to, &edit.to);
        for step in steps() {
            let same_line = is_own(&step.edit) == home && step.edit.from == *now;
            if !same_line || !home && step.page != *at.0 {
                continue;
            }
            // One that came back with anything else in it is the user's: its day, its box, its mark.
            let same = |to: &Placed| {
                last.as_ref()
                    .is_some_and(|l| l.line.trim() == to.line.trim())
            };
            if now.is_none() && !step.edit.to.as_ref().is_some_and(same) {
                break;
            }
            (at, now) = ((&step.page, &step.path), &step.edit.to);
            last = if now.is_some() { now } else { last };
        }
        // One that is in History by now is no longer current, and is not taken back from there.
        let stands = |p: &Placed| !home || p.section == Section::Now;
        if now.as_ref().is_some_and(stands) {
            let (at, to) = ((at.0.clone(), at.1.clone()), now.clone());
            ((*page, *path), edit.to) = (at, to);
            return true;
        }
        // On another page it is there no more: nothing is left to take from it.
        home
    });
}

fn is_own(edit: &LineEdit) -> bool {
    let mut places = edit.from.iter().chain(&edit.to);
    places.any(|p| p.section != Section::Others)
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
        had: change.had.clone(),
        ..Change::default()
    }
}

/// The same for the lines that are still as the change left them, for one of many facts that stand
/// alone: the others stay, and are given back to be listed. `pages` has every page of the change
/// that is there now.
pub fn undo_what_stands(
    change: &Change,
    pages: &[Page<'_>],
    id: &str,
    at: &str,
) -> (Change, Vec<String>) {
    let mut undo = undo(change, id, at);
    let mut texts: HashMap<&str, String> =
        pages.iter().map(|p| (p.id, p.text.to_owned())).collect();
    let mut left = Vec::new();
    undo.edits.retain(|edit| {
        let text = texts.get_mut(edit.page.as_str());
        let done = text.map(|text| match page::apply(text, &edit.edit) {
            Ok(page::Applied::Changed(new)) => {
                *text = new;
                true
            }
            done => done == Ok(page::Applied::Already),
        });
        if done != Some(true) {
            left.push(edit.edit.fact.clone());
        }
        done == Some(true)
    });
    (undo, left)
}

/// The facts of one page as HyperMe last knew them, and what is known of the page now.
#[derive(Debug, Clone, Copy)]
pub struct Before<'a> {
    /// Its id.
    pub page: &'a str,
    pub path: &'a str,
    /// Its facts and the lines from other pages, as [`page::known`] gives them.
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
    /// Fingerprints of the facts whose line they deleted, or wrote anew without its id, which
    /// cannot be told apart: the same words are not learned again of that page. Not of words still
    /// on a line of it.
    pub struck: Vec<Struck>,
    /// Facts whose line is gone while a page is unsure, or is still in a file where no fact is
    /// read: nested, in a block of code, under a heading of the user's. They are not deleted. Until
    /// they are back or gone the caller gives the pages where they were and every other with the id
    /// as [`Now::Read`] each time, changed or not: only their text says whether the line is there.
    /// They are in no request when that is their home.
    pub held: Vec<String>,
    /// The lines of held facts that cannot be read on a page now, by page and id. What the caller
    /// knows of a page it gave as read is what [`page::known`] says after the edits, and these.
    pub keep: Vec<(String, String, Placed)>,
    /// Facts whose copies now say different things. Both stay, and Learned asks which is right.
    pub differ: Vec<String>,
}

/// A fact whose line is not where it was.
#[derive(Clone, Copy)]
struct Gone<'a> {
    page: &'a str,
    id: &'a str,
    old: &'a Placed,
}

impl Gone<'_> {
    fn says(&self) -> Option<Fact> {
        Fact::read(&self.old.line)
    }
}

/// What is left of an id at the end of a line, and the line without it.
pub(super) fn cut_id(line: &str) -> Option<(&str, &str)> {
    let (words, id) = line.rsplit_once('^')?;
    let ours = id.len() <= 10
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    (ours && words.ends_with(char::is_whitespace)).then(|| (words.trim_end(), id))
}

/// What a line says when it is the fact `id`: without what is left of that id at its end. Anything
/// else after a ^ is the user's.
pub(super) fn says_as(line: &str, id: &str) -> Option<Fact> {
    let cut = cut_id(line).filter(|(_, part)| id.starts_with(part));
    Fact::read(cut.map_or(line, |(words, _)| words))
}

/// The stretches of a part of a page with no known fact in them, each with the ones above and below
/// it. `None` in `ids` is a line that is not known.
type Between<'a> = ([Option<&'a str>; 2], Vec<usize>);
fn stretches<'a>(ids: &[(usize, Option<&'a str>)]) -> Vec<Between<'a>> {
    let mut all: Vec<Between<'_>> = vec![([None, None], Vec::new())];
    for (n, id) in ids {
        let last = all.len() - 1;
        if id.is_some() {
            all[last].0[1] = *id;
            all.push(([*id, None], Vec::new()));
        } else {
            all[last].1.push(*n);
        }
    }
    all.retain(|(_, lines)| !lines.is_empty());
    all
}

/// What the user did to the facts at home on the pages that changed; [`super::copies::by_hand`] does
/// the rest, and is the one to call. New lines under Now and edited ones
/// count as told; a line moved to another page is at home there, with nothing to write; one that
/// lost its id, whole or in part, is known by its words or its place and has it again, and in doubt
/// is a new one. A line typed
/// by hand is private only when they say so, and an edit never takes the mark off (R-26). `before`
/// has every page that changed or is unsure, and any other that holds one of their facts; `pages`
/// the ones that changed. A change made of these has no Undo: it follows the user's hand.
pub(super) fn by_hand(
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
    }
    let mut lines = Vec::new();
    for (page, all) in pages.iter().zip(&read) {
        for (id, placed) in all {
            let (id, line) = match (id, typed_after(&placed.line)) {
                (Some(id), _) => (Some(id.clone()), placed.line.clone()),
                (None, Some((id, line))) => (Some(id), line),
                (None, None) => (None, placed.line.clone()),
            };
            if let Some(fact) = Fact::read(&line) {
                lines.push(Line {
                    page,
                    placed,
                    id,
                    fact,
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
    let mut done = ByHand::default();
    let mut gone: Vec<Gone<'_>> = Vec::new();
    for b in before.iter().filter(|b| b.now == Now::Read) {
        for (id, old) in b.facts {
            if there.contains(id.as_str()) || gone.iter().any(|g| g.id == id) {
                continue;
            }
            // Its line is still in a file, so no other line is that fact.
            if pages.iter().any(|p| page::still_has(p.text, id)) {
                if !done.held.contains(id) {
                    done.held.push(id.clone());
                }
            } else {
                gone.push(Gone {
                    page: b.page,
                    id,
                    old,
                });
            }
        }
    }
    let unsure = before.iter().any(|b| b.now == Now::Unsure);

    let mut said: HashSet<Struck> = HashSet::new();
    let mut copies: HashMap<String, Vec<Fact>> = HashMap::new();
    // The lines that lost their id: by what is left of it when that is of one fact only, by their
    // words, and only then by their place.
    let mut again: HashMap<usize, Gone<'_>> = HashMap::new();
    let lost: Vec<usize> = (0..lines.len())
        .filter(|n| lines[*n].id.is_none())
        .collect();
    for n in &lost {
        let part = cut_id(&lines[*n].placed.line).map_or("", |(_, part)| part);
        let fits = |g: &&Gone<'_>| !part.is_empty() && g.id.starts_with(part);
        // Of all that are known: it may be a copy of one still there.
        if known.keys().filter(|id| id.starts_with(part)).count() == 1 {
            gone.retain(|g| {
                let it = fits(&g);
                if it {
                    again.insert(*n, *g);
                }
                !it
            });
        }
    }
    for n in &lost {
        let same = |g: &Gone<'_>| {
            let now = says_as(&lines[*n].placed.line, g.id);
            let words = |f: Fact| f.fingerprint();
            now.is_some() && now.map(words) == g.says().map(words)
        };
        if !again.contains_key(n)
            && let Some(at) = gone
                .iter()
                .position(|g| g.page == lines[*n].page.id && same(g))
                .or_else(|| gone.iter().position(same))
        {
            again.insert(*n, gone.remove(at));
        }
    }
    // By their place under Now, when that leaves no line and no fact of the page over: as many lines as facts
    // between the same two neighbours, in their order. With one over, a line may have been moved as
    // well; with a page that cannot be read, a fact may be there. Lines may have changed places too,
    // so with a private one among them all are. Under History a line without an id may have been the
    // user's own for long.
    let mut kept: HashSet<usize> = HashSet::new();
    let mut replaced: Vec<Gone<'_>> = Vec::new();
    // What private facts say, wherever they are: a line without its id may be any of them.
    let secret: HashSet<String> = known
        .values()
        .flatten()
        .filter_map(|old| Fact::read(&old.line).filter(|f| f.private))
        .map(|f| f.fingerprint())
        .collect();
    for b in before.iter().filter(|b| b.now == Now::Read && !unsure) {
        let mut found = Vec::new();
        let here: Vec<_> = (0..lines.len())
            .filter(|n| lines[*n].page.id == b.page && lines[*n].placed.section == Section::Now)
            .map(|n| {
                let id = again.get(&n).map(|g| g.id);
                (n, id.or(lines[n].id.as_deref()))
            })
            .collect();
        let was: Vec<_> = b
            .facts
            .iter()
            .filter(|(_, old)| old.section == Section::Now)
            .filter_map(|(id, _)| {
                let at = gone.iter().position(|g| g.page == b.page && g.id == id);
                let still = here.iter().any(|(_, h)| *h == Some(id));
                match at {
                    Some(at) => Some((at, None)),
                    None => still.then_some((0, Some(id.as_str()))),
                }
            })
            .collect();
        let was = stretches(&was);
        for (between, new) in stretches(&here) {
            let mut same = was
                .iter()
                .filter(|(b, old)| *b == between && old.len() == new.len());
            if let (Some((_, old)), None) = (same.next(), same.next()) {
                found.extend(new.into_iter().zip(old.iter().copied()));
            }
        }
        let new = |n: &&usize| {
            let line = &lines[**n];
            line.page.id == b.page && line.placed.section == Section::Now && !again.contains_key(n)
        };
        let over = lost
            .iter()
            .filter(new)
            .any(|n| !found.iter().any(|(f, _)| f == n))
            || (0..gone.len())
                .any(|at| gone[at].page == b.page && !found.iter().any(|f| f.1 == at));
        if over {
            continue;
        }
        let private = |at: usize| gone[at].says().is_some_and(|f| f.private);
        if found.iter().any(|(_, at)| private(*at)) {
            kept.extend(found.iter().map(|(n, _)| n));
        }
        for (n, at) in &found {
            again.insert(*n, gone[*at]);
            replaced.push(gone[*at]);
        }
        gone.retain(|g| !found.iter().any(|(n, _)| again[n].id == g.id));
    }
    for (n, line) in lines.iter().enumerate() {
        let (placed, mut fact) = (line.placed, line.fact.clone());
        let old = match (&line.id, again.get(&n)) {
            (Some(id), _) => {
                fact.id.clone_from(id);
                known.get(id.as_str())
            }
            (None, Some(gone)) => {
                fact = says_as(&placed.line, gone.id).unwrap_or(fact);
                gone.id.clone_into(&mut fact.id);
                known.get(gone.id)
            }
            // Only what is typed under Now is a new fact. What is under History is still said.
            (None, None) if placed.section != Section::Now => {
                said.insert(line.page.struck(&fact));
                continue;
            }
            (None, None) => {
                // It may be one of those gone, written anew. Which cannot be told: what is left of
                // an id is none, and with a private one among them it is private.
                let of = |id: &&&str| cut_id(&placed.line).is_some_and(|c| id.starts_with(c.1));
                if let Some(whole) = known
                    .keys()
                    .find(of)
                    .and_then(|id| says_as(&placed.line, id))
                {
                    fact = whole;
                }
                fact.id = new_id();
                let mut here = gone.iter().filter(|g| g.page == line.page.id);
                fact.private |= here.any(|g| g.says().is_some_and(|f| f.private));
                None
            }
        };
        let words = fact.fingerprint();
        fact.private |= line.id.is_none() && secret.contains(&words);
        said.insert(line.page.struck(&fact));
        let is_old = |line: &str| old.is_some_and(|old| old.iter().any(|old| old.line == line));
        // An id nobody knows is a line HyperMe wrote and has not read back yet.
        if !is_old(&placed.line) && (line.id.is_none() || old.is_some()) {
            // With only its id given back, nobody said anything new.
            if !is_old(&fact.line()) {
                let marked = |old: &&Placed| Fact::read(&old.line).is_some_and(|old| old.private);
                fact.told = true;
                fact.private |= private::is_marked(&fact.words);
                fact.private |= old.is_some_and(|old| old.iter().any(marked)) || kept.contains(&n);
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
        if let Some(fact) = Fact::read(&placed.line)
            && let Some(all) = copies.get_mut(id)
        {
            all.push(fact);
        }
    }
    let differ = copies.iter().filter(|(_, all)| {
        all.iter()
            .any(|f| (f.says(), f.private) != (all[0].says(), all[0].private))
    });
    done.differ = differ.map(|(id, _)| id.clone()).collect();
    done.differ.sort();
    if unsure {
        done.held.extend(gone.iter().map(|g| g.id.to_owned()));
        gone.clear();
    }
    for gone in gone.iter().chain(&replaced) {
        if let Some(fact) = gone.says() {
            // Of two lines that said the same, the user kept one: those words are not wrong.
            let struck = Struck {
                page: gone.page.to_owned(),
                words: fact.fingerprint(),
            };
            if !said.contains(&struck) {
                done.struck.push(struck);
            }
        }
    }
    done
}
