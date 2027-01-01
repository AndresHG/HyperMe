//! A fact whose line the user deleted on its own page, and one that is back (spec 12, `by-hand.md`,
//! R-141 and R-146). The log says where each fact should be and the pages where it is. Nothing here
//! writes, and nothing of it guesses who took the line away. Of the log only places are kept: the words
//! of the few that matter are read again (#1689).

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher as _, RandomState};

use super::change::{ByHand, Change, PageEdit};
use super::copies::{Names, spread};
use super::fact::{Fact, Page, says_as};
use super::page::{self, Placed, Section};

/// A fact's id as a number, another one each time: there are as many as facts, so no text is kept.
pub type Key = u64;

/// Where the log last saw a fact as its page's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Last {
    /// For [`Places::page`].
    pub page: u32,
    /// The place in the log of the change that has its line: the one that put it there, or that saw it
    /// deleted.
    pub line: u64,
    pub now: Is,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    /// It should be there.
    There,
    /// A change left the page as it was, so what it says of the fact is not known.
    Unsure,
    /// It was seen as deleted.
    Deleted,
}

/// A page that the log knows.
pub struct Logged {
    pub id: String,
    /// Where it was last seen.
    pub path: String,
    /// A merge or an undo took it away.
    pub gone: bool,
}

/// The last place of each fact that is at home on no page, and of those that were seen as deleted, from
/// the log's changes in their order. One that HyperMe took away or that was forgotten has none.
#[derive(Default)]
pub struct Places {
    hash: RandomState,
    pages: Vec<Logged>,
    numbers: HashMap<String, u32>,
    facts: HashMap<Key, Last>,
    forgotten: HashSet<Key>,
}

/// No name of a page reaches a log (R-79).
impl std::fmt::Debug for Logged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Logged").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Places {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Places").finish_non_exhaustive()
    }
}

impl Places {
    pub fn key(&self, fact: &str) -> Key {
        self.hash.hash_one(fact)
    }

    pub fn page(&self, last: &Last) -> &Logged {
        &self.pages[last.page as usize]
    }

    /// Where a fact was last, but for one that was forgotten: another rule looks after those (R-128).
    pub fn of(&self, key: Key) -> Option<&Last> {
        self.facts.get(&key)
    }

    pub fn each(&self) -> impl Iterator<Item = (Key, &Last)> {
        self.facts.iter().map(|(key, last)| (*key, last))
    }

    /// One more change, with its place in the log and the pages it left as they were. `here` says which
    /// facts are at home on a page now.
    pub fn add(&mut self, line: u64, change: &Change, left: &[String], here: impl Fn(Key) -> bool) {
        if let Some(forgot) = &change.forgot {
            for fact in forgot.before.iter().chain([&forgot.fact]) {
                let key = self.key(fact);
                self.facts.remove(&key);
                self.forgotten.insert(key);
            }
        }
        let id = |text: &str| page::header(text).ok().map(|header| header.id);
        let mut made = Vec::new();
        for new in &change.new_pages {
            if let Some(id) = id(&new.text) {
                let page = self.number(&id, &new.path);
                self.pages[page as usize].gone = false;
                made.push((page, new));
            }
        }
        for edit in &change.edits {
            self.number(&edit.page, &edit.path);
        }
        let so = !change.was_not_so(left);
        // A merge takes the whole page, and puts its facts on the other one. One that was deleted
        // before is on neither, and its words are still in the log.
        for gone in &change.gone_pages {
            if let Some(id) = id(&gone.text) {
                let page = self.number(&id, &gone.path);
                self.pages[page as usize].gone = true;
                if so && !left.contains(&gone.path) {
                    let stays = |last: &Last| last.page != page || last.now == Is::Deleted;
                    self.facts.retain(|_, last| stays(last));
                }
            }
        }
        if !so {
            return;
        }
        // Which page this change puts a fact on: taken off another one, it is on that one.
        let mut put: HashMap<Key, u32> = HashMap::new();
        for (page, new) in made {
            let unsure = left.contains(&new.path);
            let now = if unsure { Is::Unsure } else { Is::There };
            for (fact, _) in page::facts(&new.text) {
                let key = self.key(&fact);
                put.insert(key, page);
                self.set(key, Last { page, line, now }, &here);
            }
        }
        for edit in change.edits.iter().filter(|e| at_home(e)) {
            let (key, page) = (self.key(&edit.edit.fact), self.numbers[&edit.page]);
            if left.contains(&edit.path) {
                let last = self.facts.get_mut(&key);
                if let Some(last) = last.filter(|last| last.now != Is::Deleted) {
                    last.now = Is::Unsure;
                }
            } else if edit.edit.to.as_ref().is_some_and(is_own) {
                put.insert(key, page);
                let now = Is::There;
                self.set(key, Last { page, line, now }, &here);
            } else if put.get(&key).is_none_or(|on| *on == page) {
                if change.by_hand == Some(ByHand::Deleted) {
                    let now = Is::Deleted;
                    self.set(key, Last { page, line, now }, &here);
                } else {
                    self.facts.remove(&key);
                }
            }
        }
    }

    /// Of one that is at home only the deleted mark matters: it is back.
    fn set(&mut self, key: Key, last: Last, here: impl Fn(Key) -> bool) {
        if self.forgotten.contains(&key) {
            return;
        }
        if here(key) && last.now != Is::Deleted {
            self.facts.remove(&key);
        } else {
            self.facts.insert(key, last);
        }
    }

    fn number(&mut self, id: &str, path: &str) -> u32 {
        if let Some(number) = self.numbers.get(id) {
            let page = &mut self.pages[*number as usize];
            if page.path != path {
                path.clone_into(&mut page.path);
            }
            return *number;
        }
        let number = u32::try_from(self.pages.len()).unwrap_or(u32::MAX);
        self.numbers.insert(id.to_owned(), number);
        self.pages.push(Logged {
            id: id.to_owned(),
            path: path.to_owned(),
            gone: false,
        });
        number
    }

    /// The pages that are not in the folder, by number. `ids` are those of the pages that can be read
    /// and `unread` the paths of the others; `notes` the ones among these with no header at all, which
    /// are the user's own. Another one, where none was ever seen, may be any page under a new name:
    /// then none is said to be missing.
    pub fn away(&self, ids: &HashSet<&str>, unread: &[String], notes: &[String]) -> HashSet<u32> {
        let known = |path: &String| self.pages.iter().any(|page| page.path == *path);
        let may_be = |path: &String| !notes.contains(path) && !known(path);
        if unread.iter().any(may_be) {
            return HashSet::new();
        }
        let away = (0..)
            .zip(&self.pages)
            .filter(|(_, page)| !ids.contains(page.id.as_str()) && !unread.contains(&page.path));
        away.map(|(number, _)| number).collect()
    }

    /// The paths of those that are missed: no merge and no undo took them away.
    pub fn missed(&self, away: &HashSet<u32>) -> impl Iterator<Item = &str> {
        let pages = (0..).zip(&self.pages);
        let missed = pages.filter(|(number, page)| away.contains(number) && !page.gone);
        missed.map(|(_, page)| page.path.as_str())
    }
}

/// Each fact that a change puts on its own page or takes off it: the fact, the id of the page, and the
/// line it has there, or had. Of a fact that is there twice, the last one counts.
pub fn own_lines(change: &Change) -> Vec<(String, String, Placed)> {
    let mut all = Vec::new();
    for new in &change.new_pages {
        if let Ok(header) = page::header(&new.text) {
            let facts = page::facts(&new.text).into_iter();
            all.extend(facts.map(|(fact, line)| (fact, header.id.clone(), line)));
        }
    }
    for PageEdit { page, edit, .. } in &change.edits {
        let to = edit.to.as_ref().filter(|to| is_own(to));
        if let Some(line) = to.or_else(|| edit.from.as_ref().filter(|from| is_own(from))) {
            all.push((edit.fact.clone(), page.clone(), line.clone()));
        }
    }
    all
}

impl Change {
    /// Whether it says what the user did in the files, and the page said something else by the time it
    /// was made: then it was not so, and it counts for nothing.
    pub fn was_not_so(&self, left: &[String]) -> bool {
        let mut home = self.edits.iter().filter(|edit| at_home(edit));
        self.by_hand.is_some() && home.any(|edit| left.contains(&edit.path))
    }
}

fn is_own(placed: &Placed) -> bool {
    placed.section != Section::Others
}

/// Whether an edit is of a fact on its own page.
pub fn at_home(edit: &PageEdit) -> bool {
    let mut places = edit.edit.from.iter().chain(&edit.edit.to);
    places.any(is_own)
}

/// What the user did by deleting a fact's line, as one change with no id and no time yet: it goes from
/// the other pages too. `was` is its line, `own` its page, and `pages` has every page with a line of it;
/// it is on none of them as their own. `None` when its words are on its page without the id, as an
/// editor leaves them: elsewhere the same words may be somebody else's.
pub fn deleted(
    fact: &str,
    was: &Placed,
    own: &Page<'_>,
    pages: &[Page<'_>],
    names: &Names,
) -> Option<Change> {
    let said = Fact::read(&was.line)?;
    let words = said.fingerprint();
    let mut typed = page::lines_of_facts(own.text).into_iter();
    if typed.any(|(id, line)| {
        id.is_none() && says_as(&line.line, fact).is_some_and(|f| f.fingerprint() == words)
    }) {
        return None;
    }
    // One that was over may come true again.
    let was_current = was.section == Section::Now;
    let mut change = Change {
        edits: vec![own.edit(fact, Some(was.clone()), None)],
        struck: was_current.then(|| own.struck(&said)).into_iter().collect(),
        by_hand: Some(ByHand::Deleted),
        ..Change::default()
    };
    spread(&mut change, pages, names);
    Some(change)
}

/// The pages that a change took a fact's line from, where it was another page's, and whether the
/// line there was private: only the user takes that mark off, in Learned (R-26).
pub fn showed(change: &Change, fact: &str) -> Vec<(String, bool)> {
    let of_it = |e: &&PageEdit| e.edit.fact == fact && e.edit.to.is_none() && !at_home(e);
    let private = |e: &PageEdit| {
        let was = e.edit.from.as_ref().and_then(|was| Fact::read(&was.line));
        was.is_some_and(|was| was.private)
    };
    let edits = change.edits.iter().filter(of_it);
    edits.map(|e| (e.page.clone(), private(e))).collect()
}

/// The same for a line that is there again. `seen` is the change that saw it deleted, with the pages
/// that showed it then: a line that the user had taken off one of the others stays off. `pages` has
/// every page with a line of it. `None` when none is its own.
pub fn back(
    fact: &str,
    (seen, showed): (&str, &[(String, bool)]),
    pages: &[Page<'_>],
    names: &Names,
) -> Option<Change> {
    let own = |page: &Page<'_>| page::facts(page.text).into_iter();
    let lines = pages
        .iter()
        .flat_map(|page| own(page).map(move |one| (*page, one)));
    let mut lines = lines.filter(|(_, (id, _))| id == fact);
    let (page, (_, line)) = lines.next()?;
    let mut change = Change {
        edits: vec![page.edit(fact, None, Some(line))],
        undoes: Some(seen.to_owned()),
        by_hand: Some(ByHand::Back),
        ..Change::default()
    };
    // With two lines of it at home, one of them would be taken for another page's.
    if lines.next().is_none() {
        spread(&mut change, pages, names);
        change.edits.retain_mut(|e| {
            if at_home(e) || e.edit.from.is_some() {
                return true;
            }
            let Some((_, private)) = showed.iter().find(|(page, _)| *page == e.page) else {
                return false;
            };
            if *private && let Some(to) = &mut e.edit.to {
                let marked = Fact::read(&to.line).and_then(|fact| {
                    let private = true;
                    Fact { private, ..fact }.placed(to.section)
                });
                *to = marked.unwrap_or_else(|| to.clone());
            }
            true
        });
    }
    Some(change)
}
