//! Learned (spec 12, R-9, R-11, R-12, R-14, R-15 and R-21): what came into the folder, newest first,
//! with the exact words and the source of each, and what the user can do with one: take it back, say
//! that it is wrong, or say that a link is not that one. No drawing here, and nothing is kept between
//! two calls.
//!
//! The log says when and from where a fact came; its page says what is true of it now. A fact that was
//! taken back is not listed. One whose line or whole page is gone from the files is, with the words the
//! log still has (R-141, R-142).

use std::collections::{HashMap, HashSet};

use hyperme_core::knowledge::change::{Change, Detail, From, How, Open};
use hyperme_core::knowledge::copies::{Names, shown, spread};
use hyperme_core::knowledge::fact::{self, Fact};
use hyperme_core::knowledge::page::{self, Section};
use hyperme_core::knowledge::telling::{Folder as Told, Stamp};
use hyperme_core::knowledge::who::Known;

use crate::intake_store::Folder;
use crate::knowledge_store::{Disk, KnowledgeStore, StoreError, is_the_pages_own};
use crate::reading::{Reading, Which};
use crate::remembering::{Moment, Why, commit, file};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Current,
    /// Replaced, or ended by the user.
    Past,
    /// The user said that it is wrong.
    Wrong,
    /// Its line is not on its page any more (R-141).
    Deleted,
    /// Its page is not in the folder (R-142).
    NoPage,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Row {
    pub fact: String,
    /// The change that brought it.
    pub change: String,
    /// When it came, RFC 3339.
    pub at: String,
    /// As they are read, with no link and no strike.
    pub words: String,
    /// The name of its page, and its id.
    pub page: (String, String),
    pub state: State,
    pub told: bool,
    pub private: bool,
    /// The source's exact words, or the user's own.
    pub said: String,
    /// `None` when the user told it.
    pub source: Option<From>,
    pub links: Vec<Link>,
    /// Names that are nobody's yet: the user can say whose.
    pub open: Vec<Open>,
    /// A current fact that does not agree with this one or that it may replace: its id and words.
    pub against: Option<(String, String)>,
    /// The words of the one it replaced, which its undo makes current again.
    pub replaced: Option<String>,
    /// For one that is deleted: the change that saw it, and the pages that still have it.
    pub deleted: Option<(String, Vec<StillOn>)>,
}

/// A page that still shows a fact whose own line is gone.
#[derive(Clone, PartialEq, Eq)]
pub struct StillOn {
    /// Its name.
    pub page: String,
    /// In words of the user's. Otherwise its line could not be taken away.
    pub otherwise: bool,
}

impl std::fmt::Debug for StillOn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StillOn").finish_non_exhaustive()
    }
}

/// No word of a fact reaches a log (R-79).
impl std::fmt::Debug for Row {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Row")
            .field("fact", &self.fact)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

/// Where a name in the words leads, and why (R-21).
#[derive(Clone, PartialEq, Eq)]
pub struct Link {
    pub said: String,
    /// The whole name of the page, and its id.
    pub page: (String, String),
    /// The words that settled it. `None` when the user did, here or in the file.
    pub why: Option<String>,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Link").finish_non_exhaustive()
    }
}

/// What the log says of some facts.
#[derive(Default)]
pub(crate) struct Came {
    /// Each as it came, with the change and its moment.
    born: Vec<(String, String, Detail)>,
    /// What was settled of its names since, the last word last.
    later: HashMap<String, Vec<Detail>>,
    /// Which fact each one ended, when it came or when the user said so.
    ended: HashMap<String, String>,
}

impl Came {
    /// The oldest change first. `of` says which facts.
    pub(crate) fn take(&mut self, mut change: Change, of: impl Fn(&str) -> bool) {
        let details = std::mem::take(&mut change.details).into_iter();
        for detail in details.filter(|detail| of(&detail.fact)) {
            // Only a fact that comes in has the words it came with.
            if detail.said.is_empty() {
                let old = detail.against.clone();
                self.ended.extend(old.map(|old| (detail.fact.clone(), old)));
                let later = self.later.entry(detail.fact.clone()).or_default();
                later.push(detail);
            } else {
                let old = fact::ended_by(&change, &detail.fact).map(str::to_owned);
                self.ended.extend(old.map(|old| (detail.fact.clone(), old)));
                self.born
                    .push((change.id.clone(), change.at.clone(), detail));
            }
        }
    }

    /// Those that came in.
    pub(crate) fn facts(&self) -> impl Iterator<Item = &str> {
        self.born.iter().map(|(_, _, detail)| detail.fact.as_str())
    }

    /// Those, and the ones that their rows say words of.
    pub(crate) fn named(&self) -> impl Iterator<Item = &str> {
        let against = self
            .born
            .iter()
            .filter_map(|(_, _, d)| d.against.as_deref());
        let ended = self.ended.values().map(String::as_str);
        self.facts().chain(against).chain(ended)
    }
}

/// Facts on their pages: the id of the page, the part of it and what the line says.
pub(crate) type Here = HashMap<String, (String, Section, Fact)>;

/// Adds those of a page. Of a fact on two, the last page counts.
pub(crate) fn stand(here: &mut Here, page: &str, text: &str, of: impl Fn(&str) -> bool) {
    for (id, placed) in page::facts(text) {
        if of(&id)
            && let Some(fact) = Fact::read(&placed.line)
        {
            here.insert(id, (page.to_owned(), placed.section, fact));
        }
    }
}

/// Whether the user said that it is wrong.
fn is_wrong(fact: &Fact) -> bool {
    let dates = fact.dates.as_deref().unwrap_or_default();
    dates.starts_with("wrong, ")
}

/// Its words as they are shown, without the strike of a wrong one.
pub(crate) fn bare<'a>(fact: &Fact, shown: &'a str) -> &'a str {
    let bare = shown.strip_prefix("~~").and_then(|w| w.strip_suffix("~~"));
    bare.filter(|_| is_wrong(fact)).unwrap_or(shown)
}

/// A fact that came in and is on no page of its own, with what the log still has of it.
pub(crate) struct Gone {
    /// The name of its page, and its id.
    pub(crate) page: (String, String),
    /// Its last line there.
    pub(crate) line: Fact,
    /// [`State::Deleted`] or [`State::NoPage`].
    pub(crate) state: State,
    /// For a deleted one, as in [`Row::deleted`].
    pub(crate) deleted: Option<(String, Vec<StillOn>)>,
}

/// What came in, the newest first.
pub fn list<D: Disk>(store: &KnowledgeStore<D>) -> Result<Vec<Row>, Why> {
    Ok(Reading::found(store, usize::MAX, Which::All)?.rows)
}

/// One of them, with one page in memory at a time (#1689).
pub(crate) fn one<D: Disk>(store: &KnowledgeStore<D>, fact: &str) -> Result<Option<Row>, Why> {
    let mut came = Came::default();
    store.each_change(|change| came.take(change, |id| id == fact))?;
    let named: HashSet<String> = came.named().map(str::to_owned).collect();
    let mut here = Here::new();
    let folder = Folder::read_some(store, |page, _, text| {
        stand(&mut here, page, text, |id| named.contains(id));
        false
    })?;
    if here.contains_key(fact) {
        let none = HashMap::new();
        return Ok(rows(came, &here, &none, folder.known(), folder.files()).pop());
    }
    // Where it was takes the whole log to say.
    Ok(Reading::found(store, 1, Which::One(fact))?.rows.pop())
}

/// The page, by id and name, and the line a fact had there, when one of the two is not in the files any
/// more.
pub(crate) fn last_seen<D: Disk>(
    store: &KnowledgeStore<D>,
    fact: &str,
) -> Result<Option<(String, String, Fact)>, StoreError> {
    let gone = Reading::of(store, "", |_| ())?.last_seen(store, fact)?;
    Ok(gone.map(|gone| (gone.page.1, gone.page.0, gone.line)))
}

/// The rows of those that came in and are `here` or `gone`, the newest first. `here` also has what
/// their words name.
pub(crate) fn rows(
    came: Came,
    here: &Here,
    gone: &HashMap<String, Gone>,
    known: &[Known],
    files: &Names,
) -> Vec<Row> {
    let Came { born, later, ended } = came;
    // At its size from the start: as it grows, the old one and the new one are both there.
    let mut all = Vec::with_capacity(born.len());
    let name = |id: &str| {
        let known = known.iter().find(|k| k.id == id);
        known.map_or_else(String::new, |k| k.name.clone())
    };
    let absent = |(change, at, detail): (String, String, Detail)| {
        let gone = gone.get(&detail.fact)?;
        Some(Row {
            words: shown(&gone.line.words).trim_matches('~').to_owned(),
            page: gone.page.clone(),
            state: gone.state,
            told: gone.line.told,
            private: gone.line.private,
            said: detail.said,
            source: detail.source,
            links: Vec::new(),
            open: Vec::new(),
            against: None,
            replaced: None,
            deleted: gone.deleted.clone(),
            fact: detail.fact,
            change,
            at,
        })
    };
    let row = |(change, at, detail): (String, String, Detail)| {
        let Some((page, section, fact)) = here.get(&detail.fact) else {
            return absent((change, at, detail));
        };
        let since = later.get(&detail.fact).map_or(&[][..], Vec::as_slice);
        let settled = || since.iter().rev().chain([&detail]).flat_map(|d| &d.links);
        let links = files.leads(&fact.words).into_iter();
        let links = links.map(|(said, page)| {
            let why = settled().find(|s| s.said == said && s.page == page);
            let why = why.filter(|s| s.how == How::Plain).map(|s| s.why.clone());
            Link {
                page: (name(&page), page),
                said,
                why,
            }
        });
        let links: Vec<_> = links.collect();
        let words = shown(&fact.words);
        let is_open =
            |open: &&Open| words.contains(&open.said) && !links.iter().any(|l| l.said == open.said);
        let open = detail.open.iter().filter(is_open).cloned().collect();
        let against = detail.against.as_ref().and_then(|id| {
            let (_, section, other) = here.get(id)?;
            (*section == Section::Now).then(|| (id.clone(), shown(&other.words)))
        });
        let replaced = ended.get(&detail.fact).and_then(|id| {
            let (_, section, old) = here.get(id)?;
            (*section == Section::History).then(|| shown(&old.words))
        });
        let state = match section {
            Section::Now => State::Current,
            _ if is_wrong(fact) => State::Wrong,
            _ => State::Past,
        };
        Some(Row {
            words: bare(fact, &words).to_owned(),
            page: (name(page), page.clone()),
            state,
            told: fact.told,
            private: fact.private,
            said: detail.said,
            source: detail.source,
            links,
            open,
            against: against.filter(|_| state == State::Current),
            replaced,
            deleted: None,
            fact: detail.fact,
            change,
            at,
        })
    };
    // One whose page was locked came in twice: the last time is the one on its page.
    let mut seen = HashSet::new();
    let last = born.into_iter().rev();
    let last = last.filter(|(_, _, detail)| seen.insert(detail.fact.clone()));
    all.extend(last.filter_map(row));
    all
}

/// Takes one fact back, and restores what it replaced: the others of the same read stay (R-14). Gives
/// the pages where it may still be.
pub fn undo<D: Disk>(
    store: &mut KnowledgeStore<D>,
    row: &Row,
    now: Moment<'_>,
) -> Result<Vec<String>, Why> {
    let id = now.id(&format!("undo {}", row.fact));
    match store.undo_fact(&row.change, &row.fact, &id, now.at) {
        Ok(Some(done)) => Ok(done.left.iter().map(|path| file(path)).collect()),
        Ok(None) => Err(gone()),
        Err(StoreError::Unfinished(_)) => {
            Err(Why::Other("Not finished: press Undo again".to_owned()))
        }
        Err(other) => Err(other.into()),
    }
}

/// Puts a deleted line back on its page, and on the others, as HyperMe last wrote it (R-141). Gives the
/// pages that could not be written: with its own among them, all is as it was.
pub fn put_back<D: Disk>(
    store: &mut KnowledgeStore<D>,
    row: &Row,
    now: Moment<'_>,
) -> Result<Vec<String>, Why> {
    let (change, _) = row.deleted.as_ref().ok_or_else(gone)?;
    let id = now.id(&format!("put back {}", row.fact));
    match store.undo(change, &id, now.at) {
        Ok(Some(done)) => Ok(done.left.iter().map(|path| file(path)).collect()),
        Ok(None) => Err(gone()),
        // Locked, or no right to it.
        Err(StoreError::Disk(error)) if is_the_pages_own(&error) => Ok(vec![row.page.0.clone()]),
        Err(StoreError::Unfinished(_)) => {
            Err(Why::Other("Not finished: press Put back again".to_owned()))
        }
        Err(other) => Err(other.into()),
    }
}

/// The user says that a current fact is wrong: it is struck, and not learned again of the same one
/// (R-14, K-13). Gives the change, which [`crate::remembering::undo`] takes back, and the pages where
/// it may still stand.
pub fn wrong<D: Disk>(
    store: &mut KnowledgeStore<D>,
    row: &Row,
    now: Moment<'_>,
) -> Result<(String, Vec<String>), Why> {
    let id = now.id(&format!("wrong {}", row.fact));
    let change = with_fact(store, row, |folder| {
        let page = folder.pages.iter().find(|p| p.id == row.page.1)?;
        let fact = page.current().into_iter().find(|f| f.id == row.fact)?;
        // The user judged the words on the screen, and no others.
        if shown(&fact.words) != row.words {
            return None;
        }
        let mut change = fact::strike(&fact, *page, now.today, &id, now.at);
        spread(&mut change, folder.pages, folder.files);
        Some(change)
    })?;
    save(store, change)
}

/// "Not this one", or whose an open name is: only that link changes (R-21). `to` is the right page, by
/// id; without one the name stays as plain words.
pub fn relink<D: Disk>(
    store: &mut KnowledgeStore<D>,
    row: &Row,
    said: &str,
    was: Option<&str>,
    to: Option<&str>,
    now: Moment<'_>,
) -> Result<(String, Vec<String>), Why> {
    let id = now.id(&format!("relink {} {said}", row.fact));
    let stamp = Stamp {
        change: &id,
        at: now.at,
        today: now.today,
    };
    let change = with_fact(store, row, |folder| {
        folder.relink((&row.fact, &row.page.1), said, was, to, stamp)
    })?;
    save(store, change)
}

/// The user takes the private mark off (R-26, AC-89).
pub fn not_private<D: Disk>(
    store: &mut KnowledgeStore<D>,
    row: &Row,
    now: Moment<'_>,
) -> Result<(String, Vec<String>), Why> {
    let id = now.id(&format!("not private {}", row.fact));
    let stamp = Stamp {
        change: &id,
        at: now.at,
        today: now.today,
    };
    let change = with_fact(store, row, |folder| {
        folder.not_private((&row.fact, &row.page.1), stamp)
    })?;
    save(store, change)
}

/// The folder with the texts of those pages only where the fact is, or may be by its id: a change to it
/// touches no other (#1689).
fn with_fact<D: Disk, T>(
    store: &KnowledgeStore<D>,
    row: &Row,
    with: impl FnOnce(Told<'_>) -> T,
) -> Result<T, Why> {
    let has = |id: &str, _: &str, text: &str| id == row.page.1 || page::names_fact(text, &row.fact);
    let folder = Folder::read_some(store, has)?;
    Ok(folder.with(&HashSet::new(), &[], |base| {
        with(Told {
            pages: base.pages,
            known: base.known,
            files: base.files,
        })
    }))
}

fn save<D: Disk>(
    store: &mut KnowledgeStore<D>,
    change: Option<Change>,
) -> Result<(String, Vec<String>), Why> {
    let change = change.ok_or_else(gone)?;
    let (left, _) = commit(store, &change)?;
    Ok((change.id, left))
}

/// The page changed since the list was read.
fn gone() -> Why {
    Why::Other("This is not there any more as it was shown".to_owned())
}
