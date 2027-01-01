//! Where each fact is: one look at the pages and one at the log, a text at a time, with no words kept
//! (#1689). Then only what is to be shown is read again. With every text at once, 10,000 facts took 26 MB
//! for a page of 50, and macOS counts that for HyperMe long after it is freed.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use hyperme_core::knowledge::change::Change;
use hyperme_core::knowledge::copies::shown;
use hyperme_core::knowledge::deleted::{Is, Key, Places, own_lines};
use hyperme_core::knowledge::fact::{self, Fact};
use hyperme_core::knowledge::intake::Base;
use hyperme_core::knowledge::page::{self, Section};

use crate::intake_store::Folder;
use crate::knowledge_store::{Disk, KnowledgeStore, StoreError};
use crate::learned::{Came, Gone, Here, Row, State, StillOn, bare, rows, stand};
use crate::remembering::file;

/// A fact at home on a page: 24 bytes, since there are as many as facts. What is shown of it is read
/// again by the id itself.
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

/// What is asked for, of what came in.
#[derive(Clone, Copy)]
pub(crate) enum Which<'a> {
    All,
    /// Those that are gone from their pages (R-145).
    Gone,
    One(&'a str),
}

pub(crate) struct Reading {
    /// Those that are at home on no page, and where they were.
    places: Places,
    /// The pages of these that are not in the folder.
    away: HashSet<u32>,
    /// How they came in, by key. The page says nothing.
    born: HashMap<Key, At>,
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
        let mut places = Places::default();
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
                        key: places.key(&fact),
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

        let (mut notes, mut pairs, mut born) = (Vec::new(), HashMap::new(), HashMap::new());
        let find = |facts: &[At], key| facts.binary_search_by_key(&key, |fact| fact.key).ok();
        store.each_made(|line, change, left| {
            each(&change);
            places.add(line, &change, left, |key| find(&facts, key).is_some());
            for (nth, detail) in change.details.iter().enumerate() {
                let key = places.key(&detail.fact);
                // Only a fact that comes in has the words it came with.
                let came = !detail.said.is_empty();
                let Some(n) = find(&facts, key) else {
                    // One with no last place was not put on its page, or was taken back.
                    if came && places.of(key).is_some() {
                        let at = At {
                            key,
                            line,
                            page: 0,
                            nth: u16::try_from(nth).unwrap_or(u16::MAX),
                            has: has(&detail.said, SAID),
                        };
                        born.insert(key, at);
                    }
                    continue;
                };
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
                let other = other.map(|id| places.key(id));
                let is_now =
                    |key: &Key| find(&facts, *key).is_some_and(|n| facts[n].has & NOW != 0);
                match other.filter(is_now) {
                    Some(other) => pairs.insert(key, other),
                    None => pairs.remove(&key),
                };
            }
        })?;
        // An undo may have taken it away since.
        born.retain(|key, _| places.of(*key).is_some());
        let ids = pages.iter().map(|(id, _)| id.as_str()).collect();
        let away = places.away(&ids, folder.unread(), folder.notes());
        let mut reading = Self {
            places,
            away,
            born,
            folder,
            pages,
            facts,
            twice,
            notes,
            pairs,
        };
        if !words.is_empty() {
            reading.search_gone(store, |text| has(text, WORDS))?;
        }
        Ok(reading)
    }

    /// What is searched for in the words of those that are on no page: only the log has them.
    fn search_gone<D: Disk>(
        &mut self,
        store: &KnowledgeStore<D>,
        has: impl Fn(&str) -> u8,
    ) -> Result<(), StoreError> {
        let keys: HashSet<Key> = self.gone().map(|(at, _)| at.key).collect();
        let mut found = Vec::new();
        // Changed since, the second look sees it too.
        self.each_gone(store, &keys, |_, key, gone| {
            let words = shown(&gone.line.words);
            let words = has(words.trim_matches('~')) | has(&gone.page.0);
            found.push((key, words));
        })?;
        for (key, words) in found {
            if let Some(at) = self.born.get_mut(&key) {
                at.has = at.has & SAID | words;
            }
        }
        Ok(())
    }

    /// All of it at once, with nothing searched for.
    pub(crate) fn found<D: Disk>(
        store: &KnowledgeStore<D>,
        limit: usize,
        which: Which<'_>,
    ) -> Result<Found, StoreError> {
        // Somebody may write in the folder between the two looks: then once more.
        for _ in 0..2 {
            let reading = Self::of(store, "", |_| ())?;
            if let Some(found) = reading.rows(store, limit, &HashSet::new(), which)? {
                return Ok(found);
            }
        }
        Err(StoreError::BrokenLog)
    }

    fn key(&self, fact: &str) -> Key {
        self.places.key(fact)
    }

    /// What became of one that is at home on no page. `None` when nothing is to be said of it.
    fn state(&self, key: Key) -> Option<State> {
        let last = self.places.of(key).filter(|_| self.at(key).is_none())?;
        if self.away.contains(&last.page) {
            Some(State::NoPage)
        } else {
            (last.now == Is::Deleted).then_some(State::Deleted)
        }
    }

    /// Those that came in, were not taken back and are at home on no page.
    fn gone(&self) -> impl Iterator<Item = (&At, State)> {
        let born = self.born.values();
        born.filter_map(|at| Some((at, self.state(at.key)?)))
    }

    /// How many facts are gone from pages that are there (R-145).
    pub(crate) fn deleted(&self) -> usize {
        self.gone()
            .filter(|(_, state)| *state == State::Deleted)
            .count()
    }

    /// The pages that the log knows and the folder does not have, by name.
    pub(crate) fn missing(&self) -> Vec<String> {
        let mut names: Vec<_> = self.places.missed(&self.away).map(file).collect();
        names.sort();
        names.dedup();
        names
    }

    /// The last line of each of these that is at home on no page, read again. `false` when the log is not
    /// as it was. Of a fact that comes twice, the last one counts.
    fn each_gone<D: Disk>(
        &self,
        store: &KnowledgeStore<D>,
        keys: &HashSet<Key>,
        mut each: impl FnMut(String, Key, Gone),
    ) -> Result<bool, StoreError> {
        let gone = keys.iter().filter(|key| self.state(**key).is_some());
        let mut lines: Vec<u64> = gone
            .filter_map(|key| Some(self.places.of(*key)?.line))
            .collect();
        lines.sort_unstable();
        lines.dedup();
        let mut at = lines.iter();
        store.changes_at(&lines, |change| {
            let at = at.next();
            for (fact, page, line) in own_lines(&change) {
                let key = self.key(&fact);
                let last = self.places.of(key).filter(|last| Some(&last.line) == at);
                let last = last.map(|last| (self.places.page(last), last.with_mark(line)));
                let last = last.filter(|(own, _)| own.id == page && keys.contains(&key));
                if let Some((own, line)) = last
                    && let (Some(state), Some(line)) = (self.state(key), Fact::read(&line.line))
                {
                    let deleted = state == State::Deleted;
                    let gone = Gone {
                        page: (file(&own.path), page),
                        line,
                        state,
                        deleted: deleted.then(|| (change.id.clone(), Vec::new())),
                    };
                    each(fact, key, gone);
                }
            }
        })
    }

    /// What the log still has of these, and the pages that still show one. `None` when the log is not as
    /// it was.
    fn absent<D: Disk>(
        &self,
        store: &KnowledgeStore<D>,
        keys: &HashSet<Key>,
    ) -> Result<Option<HashMap<String, Gone>>, StoreError> {
        let mut all = HashMap::new();
        let same = self.each_gone(store, keys, |fact, _, gone| {
            all.insert(fact, gone);
        })?;
        if !same {
            return Ok(None);
        }
        if all.values().any(|gone| gone.deleted.is_some()) {
            for path in store.pages()? {
                let Ok(text) = store.read(&path) else {
                    continue;
                };
                for (fact, gone) in &mut all {
                    let Some((_, on)) = &mut gone.deleted else {
                        continue;
                    };
                    if text.contains(fact.as_str()) && page::names_fact(&text, fact) {
                        let lines = page::known(&text).into_iter();
                        let lines = lines.filter(|(id, _)| id == fact);
                        let mut says = lines.filter_map(|(_, placed)| Fact::read(&placed.line));
                        let was = gone.line.fingerprint();
                        on.push(StillOn {
                            page: file(&path),
                            otherwise: says.any(|line| line.fingerprint() != was),
                        });
                    }
                }
            }
        }
        Ok(Some(all))
    }

    /// What the log has of one that is not in the files any more.
    pub(crate) fn last_seen<D: Disk>(
        &self,
        store: &KnowledgeStore<D>,
        fact: &str,
    ) -> Result<Option<Gone>, StoreError> {
        let all = self.absent(store, &HashSet::from([self.key(fact)]))?;
        Ok(all.and_then(|mut all| all.remove(fact)))
    }

    fn at(&self, key: Key) -> Option<&At> {
        let n = self.facts.binary_search_by_key(&key, |fact| fact.key);
        n.ok().map(|n| &self.facts[n])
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

    /// The second look: of those asked for, the newest `limit` that have what was searched for, and with
    /// them every pair that is not `settled`. `None` when the folder changed since the first look.
    pub(crate) fn rows<D: Disk>(
        &self,
        store: &KnowledgeStore<D>,
        limit: usize,
        settled: &HashSet<[String; 2]>,
        which: Which<'_>,
    ) -> Result<Option<Found>, StoreError> {
        let has = |at: &&At| at.line != NEVER && at.has & (WORDS | SAID) != 0;
        let mut newest: Vec<&At> = match which {
            Which::All => {
                let gone = self.gone().map(|(at, _)| at);
                self.facts.iter().chain(gone).filter(has).collect()
            }
            Which::Gone => {
                let gone = self.gone().filter(|(_, state)| *state == State::Deleted);
                gone.map(|(at, _)| at).filter(has).collect()
            }
            Which::One(fact) => {
                let key = self.key(fact);
                let gone = self.gone().map(|(at, _)| at).find(|at| at.key == key);
                self.at(key).or(gone).filter(has).into_iter().collect()
            }
        };
        newest.sort_unstable_by_key(|at| Reverse((at.line, at.nth)));
        let more = newest.len() > limit;
        newest.truncate(limit);
        let listed: HashSet<Key> = newest.iter().map(|at| at.key).collect();
        drop(newest);

        let settled = settled.iter().map(|[a, b]| [self.key(a), self.key(b)]);
        let settled: HashSet<_> = settled.flat_map(|[a, b]| [(a, b), (b, a)]).collect();
        let pairs = self.pairs.iter().map(|(one, other)| (*one, *other));
        let pairs = pairs.filter(|pair| !settled.contains(pair) && !matches!(which, Which::One(_)));
        let mut wanted = listed.clone();
        wanted.extend(pairs.flat_map(|(one, other)| [one, other]));

        let mut came = Came::default();
        let born = |key: &Key| self.at(*key).or_else(|| self.born.get(key));
        let brought = wanted.iter().filter_map(born);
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
            .filter(|key| born(key).is_some_and(|at| at.line != NEVER));
        if !all.into_iter().all(|key| there.contains(key)) {
            return Ok(None);
        }
        let Some(absent) = self.absent(store, &wanted)? else {
            return Ok(None);
        };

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
        let rows = rows(
            came,
            &here,
            &absent,
            self.folder.known(),
            self.folder.files(),
        );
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
