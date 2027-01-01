//! Where each fact is: one look at the pages and one at the log, a text at a time, with no words kept
//! (#1689). Then only what is to be shown is read again. With every text at once, 10,000 facts took 26 MB
//! for a page of 50, and macOS counts that for HyperMe long after it is freed.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};

use hyperme_core::knowledge::change::Change;
use hyperme_core::knowledge::copies::shown;
use hyperme_core::knowledge::fact::{self, Fact};
use hyperme_core::knowledge::intake::Base;
use hyperme_core::knowledge::page::{self, Section};

use crate::intake_store::Folder;
use crate::knowledge_store::{Disk, KnowledgeStore, StoreError};
use crate::learned::{Came, Here, Row, bare, rows, stand};

/// A fact's id as a number, another one each time. What is shown is read again by the id itself.
type Key = u64;

/// A fact at home on a page: 24 bytes, since there are as many as facts.
struct At {
    key: Key,
    /// Where the line of the log starts that brought it the last time. [`NEVER`] for one the user wrote.
    line: u64,
    page: u32,
    /// Which one of that line it is.
    nth: u16,
    has: u8,
}

const NEVER: u64 = u64::MAX;
/// It is current.
const NOW: u8 = 1;
/// What is searched for is in its words or its page's name, and in the words it came with. Apart, since
/// it may come in again with others.
const WORDS: u8 = 2;
const SAID: u8 = 4;

pub(crate) struct Reading {
    hash: RandomState,
    /// Every page's names, and no text but inside [`Self::with_texts`].
    pub(crate) folder: Folder,
    /// The id and the path of each page that can be read, in the order they are read in.
    pages: Vec<(String, String)>,
    /// By key. For one that is on two pages, the last counts.
    facts: Vec<At>,
    /// The other pages of those.
    twice: Vec<(Key, u32)>,
    /// The other lines of the log that say something of a fact here: a correction, or that it ended one.
    notes: Vec<(Key, u64)>,
    /// Two current facts that do not agree, by the one that came so.
    pairs: HashMap<Key, Key>,
}

/// What is listed, with the other side of each pair.
pub(crate) struct Found {
    /// The newest first.
    pub(crate) rows: Vec<Row>,
    /// Those that were asked for: the others are only the sides of a pair.
    pub(crate) listed: HashSet<String>,
    pub(crate) more: bool,
}

impl Reading {
    /// `words` is what is searched for. `each` sees every change of the log, the oldest first.
    pub(crate) fn of<D: Disk>(
        store: &KnowledgeStore<D>,
        words: &str,
        mut each: impl FnMut(&Change),
    ) -> Result<Self, StoreError> {
        let hash = RandomState::new();
        let words = words.trim().to_lowercase();
        // With nothing searched for, all have it.
        let has = |text: &str, flag| {
            let has = words.is_empty() || text.to_lowercase().contains(&words);
            if has { flag } else { 0 }
        };
        let (mut pages, mut facts, mut number) = (Vec::new(), Vec::new(), 0);
        let folder = Folder::read_some(store, |id, path, text| {
            for (fact, placed) in page::facts(text) {
                if let Some(read) = Fact::read(&placed.line) {
                    let now = if placed.section == Section::Now {
                        NOW
                    } else {
                        0
                    };
                    facts.push(At {
                        key: hash.hash_one(fact.as_str()),
                        line: NEVER,
                        page: number,
                        nth: 0,
                        has: now | has(bare(&read, &shown(&read.words)), WORDS),
                    });
                }
            }
            pages.push((id.to_owned(), path.to_owned()));
            number += 1;
            false
        })?;
        let mut names = HashMap::new();
        for known in folder.known() {
            names
                .entry(known.id.as_str())
                .or_insert_with(|| has(&known.name, WORDS));
        }
        for fact in &mut facts {
            let name = names.get(pages[fact.page as usize].0.as_str());
            fact.has |= name.copied().unwrap_or(0);
        }
        // The last of one key first, and that one stays.
        facts.reverse();
        facts.sort_by_key(|fact| fact.key);
        let mut twice = Vec::new();
        facts.dedup_by(|other, last| {
            let same = other.key == last.key;
            if same {
                twice.push((other.key, other.page));
            }
            same
        });

        facts.shrink_to_fit();

        let (mut notes, mut pairs) = (Vec::new(), HashMap::new());
        let find = |facts: &[At], key| facts.binary_search_by_key(&key, |fact| fact.key).ok();
        store.each_change_at(|line, change| {
            each(&change);
            for (nth, detail) in change.details.iter().enumerate() {
                let key = hash.hash_one(detail.fact.as_str());
                let Some(n) = find(&facts, key) else {
                    continue;
                };
                // Only a fact that comes in has the words it came with.
                let came = !detail.said.is_empty();
                if !came || fact::ended_by(&change, &detail.fact).is_some() {
                    notes.push((key, line));
                }
                if !came {
                    continue;
                }
                let fact = &mut facts[n];
                fact.line = line;
                fact.nth = u16::try_from(nth).unwrap_or(u16::MAX);
                fact.has = fact.has & !SAID | has(&detail.said, SAID);
                let now = fact.has & NOW != 0;
                let other = detail.against.as_ref().filter(|_| now);
                let other = other.map(|id| hash.hash_one(id.as_str()));
                let is_now =
                    |key: &Key| find(&facts, *key).is_some_and(|n| facts[n].has & NOW != 0);
                match other.filter(is_now) {
                    Some(other) => pairs.insert(key, other),
                    None => pairs.remove(&key),
                };
            }
        })?;
        Ok(Self {
            hash,
            folder,
            pages,
            facts,
            twice,
            notes,
            pairs,
        })
    }

    fn key(&self, fact: &str) -> Key {
        self.hash.hash_one(fact)
    }

    fn at(&self, key: Key) -> Option<&At> {
        let n = self.facts.binary_search_by_key(&key, |fact| fact.key);
        n.ok().map(|n| &self.facts[n])
    }

    /// The ids of the pages that can be read.
    pub(crate) fn ids(&self) -> HashSet<&str> {
        self.pages.iter().map(|(id, _)| id.as_str()).collect()
    }

    /// Whether this fact came in and is at home on a page.
    pub(crate) fn has(&self, fact: &str) -> bool {
        self.at(self.key(fact)).is_some_and(|at| at.line != NEVER)
    }

    /// The pages where this fact is at home.
    pub(crate) fn homes(&self, fact: &str) -> Vec<u32> {
        let key = self.key(fact);
        let twice = self.twice.iter().filter(|(of, _)| *of == key);
        let last = self.at(key).map(|at| at.page);
        twice.map(|(_, page)| *page).chain(last).collect()
    }

    /// The pages with this id.
    pub(crate) fn with_id<'a>(&'a self, id: &'a str) -> impl Iterator<Item = u32> + 'a {
        let is = move |(_, (of, _)): &(u32, &(String, String))| of == id;
        (0..).zip(&self.pages).filter(is).map(|(n, _)| n)
    }

    /// The second look: the newest `limit` of those that have what was searched for, and every pair that
    /// is not `settled`. `None` when the folder changed since the first look.
    pub(crate) fn rows<D: Disk>(
        &self,
        store: &KnowledgeStore<D>,
        limit: usize,
        settled: &HashSet<[String; 2]>,
    ) -> Result<Option<Found>, StoreError> {
        let has = |at: &&At| at.line != NEVER && at.has & (WORDS | SAID) != 0;
        let mut newest: Vec<&At> = self.facts.iter().filter(has).collect();
        newest.sort_unstable_by_key(|at| Reverse((at.line, at.nth)));
        let more = newest.len() > limit;
        newest.truncate(limit);
        let listed: HashSet<Key> = newest.iter().map(|at| at.key).collect();
        drop(newest);

        let settled = settled.iter().map(|[a, b]| [self.key(a), self.key(b)]);
        let settled: HashSet<_> = settled.flat_map(|[a, b]| [(a, b), (b, a)]).collect();
        let pairs = self.pairs.iter().map(|(one, other)| (*one, *other));
        let pairs = pairs.filter(|pair| !settled.contains(pair));
        let mut wanted = listed.clone();
        wanted.extend(pairs.flat_map(|(one, other)| [one, other]));

        let mut came = Came::default();
        let brought = wanted.iter().filter_map(|key| self.at(*key));
        let brought = brought.map(|at| at.line).filter(|line| *line != NEVER);
        let noted = self.notes.iter().filter(|(key, _)| wanted.contains(key));
        let mut lines: Vec<u64> = brought.chain(noted.map(|(_, line)| *line)).collect();
        lines.sort_unstable();
        lines.dedup();
        let is = |fact: &str| wanted.contains(&self.key(fact));
        if !store.changes_at(&lines, |change| came.take(change, is))? {
            return Ok(None);
        }
        let there: HashSet<Key> = came.facts().map(|fact| self.key(fact)).collect();
        let all = wanted
            .iter()
            .filter(|key| self.at(**key).is_some_and(|at| at.line != NEVER));
        if !all.into_iter().all(|key| there.contains(key)) {
            return Ok(None);
        }

        // A row also says words of the one it does not agree with and of the one it replaced.
        let facts: HashSet<String> = came.named().map(str::to_owned).collect();
        let pages = facts.iter().filter_map(|fact| self.at(self.key(fact)));
        let mut pages: Vec<u32> = pages.map(|at| at.page).collect();
        pages.sort_unstable();
        pages.dedup();
        let mut here = Here::new();
        for page in pages {
            let (id, path) = &self.pages[page as usize];
            if let Some(text) = same(store, id, path) {
                stand(&mut here, id, &text, |fact| facts.contains(fact));
            }
        }
        let rows = rows(came, &here, self.folder.known(), self.folder.files());
        let listed = |row: &&Row| listed.contains(&self.key(&row.fact));
        Ok(Some(Found {
            listed: rows
                .iter()
                .filter(listed)
                .map(|row| row.fact.clone())
                .collect(),
            rows,
            more,
        }))
    }

    /// What `make` makes of the folder with the texts of these pages, which go again after it.
    pub(crate) fn with_texts<D: Disk, T>(
        &mut self,
        store: &KnowledgeStore<D>,
        mut pages: Vec<u32>,
        make: impl FnOnce(&Base<'_>) -> T,
    ) -> T {
        pages.sort_unstable();
        pages.dedup();
        for page in pages {
            let (id, path) = &self.pages[page as usize];
            if let Some(text) = same(store, id, path) {
                self.folder.put(id, path, text);
            }
        }
        let made = self.folder.with(&HashSet::new(), &[], make);
        self.folder.drop_texts();
        made
    }
}

/// The text of a page, if it is still that one.
fn same<D: Disk>(store: &KnowledgeStore<D>, id: &str, path: &str) -> Option<String> {
    let text = store.read(path).ok()?;
    page::header(&text)
        .is_ok_and(|header| header.id == id)
        .then_some(text)
}
