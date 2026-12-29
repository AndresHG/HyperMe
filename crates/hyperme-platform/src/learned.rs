//! Learned (spec 12, R-9, R-11, R-12, R-14, R-15 and R-21): what came into the folder, newest first,
//! with the exact words and the source of each, and what the user can do with one: take it back, say
//! that it is wrong, or say that a link is not that one. No drawing here, and nothing is kept between
//! two calls.
//!
//! The log says when and from where a fact came; its page says what is true of it now. A fact that is
//! on no page any more, taken back or deleted by the user, is not listed.

use std::collections::{HashMap, HashSet};

use hyperme_core::knowledge::change::{Change, Detail, From, How, Open};
use hyperme_core::knowledge::copies::{shown, spread};
use hyperme_core::knowledge::fact::{self, Fact};
use hyperme_core::knowledge::page::{self, Section};
use hyperme_core::knowledge::telling::Stamp;

use crate::knowledge_store::{Disk, KnowledgeStore, StoreError};
use crate::remembering::{Moment, Why, commit, file, with};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Current,
    /// Replaced, or ended by the user.
    Past,
    /// The user said that it is wrong.
    Wrong,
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

/// What came in, the newest first.
pub fn list<D: Disk>(store: &KnowledgeStore<D>) -> Result<Vec<Row>, Why> {
    // Each fact as it came, and what was settled of its names since, the last word last.
    let mut born: Vec<(String, String, Detail)> = Vec::new();
    let mut later: HashMap<String, Vec<Detail>> = HashMap::new();
    // Which fact each one ended, when it came or when the user said so.
    let mut ended: HashMap<String, String> = HashMap::new();
    store.each_change(|change| {
        for detail in &change.details {
            let old = if detail.said.is_empty() {
                detail.against.clone()
            } else {
                fact::ended_by(&change, &detail.fact).map(str::to_owned)
            };
            ended.extend(old.map(|old| (detail.fact.clone(), old)));
        }
        for detail in change.details {
            // Only a fact that comes in has the words it came with.
            if detail.said.is_empty() {
                later.entry(detail.fact.clone()).or_default().push(detail);
            } else {
                born.push((change.id.clone(), change.at.clone(), detail));
            }
        }
    })?;
    with(store, |folder| {
        let name = |id: &str| {
            let known = folder.known.iter().find(|k| k.id == id);
            known.map_or_else(String::new, |k| k.name.clone())
        };
        let mut here: HashMap<String, (&str, Section, Fact)> = HashMap::new();
        for page in folder.pages {
            for (id, placed) in page::facts(page.text) {
                if let Some(fact) = Fact::read(&placed.line) {
                    here.insert(id, (page.id, placed.section, fact));
                }
            }
        }
        let row = |(change, at, detail): (String, String, Detail)| {
            let (page, section, fact) = here.get(&detail.fact)?;
            let since = later.get(&detail.fact).map_or(&[][..], Vec::as_slice);
            let settled = || since.iter().rev().chain([&detail]).flat_map(|d| &d.links);
            let links = folder.files.leads(&fact.words).into_iter();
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
            let is_open = |open: &&Open| {
                words.contains(&open.said) && !links.iter().any(|l| l.said == open.said)
            };
            let open = detail.open.iter().filter(is_open).cloned().collect();
            let against = detail.against.as_ref().and_then(|id| {
                let (_, section, other) = here.get(id)?;
                (*section == Section::Now).then(|| (id.clone(), shown(&other.words)))
            });
            let replaced = ended.get(&detail.fact).and_then(|id| {
                let (_, section, old) = here.get(id)?;
                (*section == Section::History).then(|| shown(&old.words))
            });
            let wrong = fact
                .dates
                .as_deref()
                .unwrap_or_default()
                .starts_with("wrong, ");
            let state = match section {
                Section::Now => State::Current,
                _ if wrong => State::Wrong,
                _ => State::Past,
            };
            let bare = words.strip_prefix("~~").and_then(|w| w.strip_suffix("~~"));
            Some(Row {
                words: bare.filter(|_| wrong).unwrap_or(&words).to_owned(),
                page: (name(page), (*page).to_owned()),
                state,
                told: fact.told,
                private: fact.private,
                said: detail.said.clone(),
                source: detail.source.clone(),
                links,
                open,
                against: against.filter(|_| state == State::Current),
                replaced,
                fact: detail.fact.clone(),
                change,
                at,
            })
        };
        // One whose page was locked came in twice: the last time is the one on its page.
        let mut seen = HashSet::new();
        let last = born.into_iter().rev();
        let last = last.filter(|(_, _, detail)| seen.insert(detail.fact.clone()));
        last.filter_map(row).collect()
    })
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

/// The user says that a current fact is wrong: it is struck, and not learned again of the same one
/// (R-14, K-13). Gives the change, which [`crate::remembering::undo`] takes back, and the pages where
/// it may still stand.
pub fn wrong<D: Disk>(
    store: &mut KnowledgeStore<D>,
    row: &Row,
    now: Moment<'_>,
) -> Result<(String, Vec<String>), Why> {
    let id = now.id(&format!("wrong {}", row.fact));
    let change = with(store, |folder| {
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
    let change = with(store, |folder| {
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
    let change = with(store, |folder| {
        folder.not_private((&row.fact, &row.page.1), stamp)
    })?;
    save(store, change)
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
