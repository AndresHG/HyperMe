//! A fact on every page it concerns (spec 12, R-10, R-16 and R-17). Its home has it under Now or
//! History; the pages its line links to have the same line, with the same id, under "From other
//! pages". Code makes those lines from the links, and a change to a fact changes them all.
//!
//! A line is written over only when it says what the fact said before the change: one that says
//! something else holds words of the user's, so it stays and Learned asks.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::change::{Change, PageEdit, Struck};
use super::fact::{self, Before, ByHand, Fact, Now, Page, cut_id, fingerprint, says_as};
use super::page::{self, Applied, Header, Kind, LineEdit, Placed, Section};
use super::who::words;

/// The id of the one change that gives a folder of slice 1 its lines from other pages (R-17).
pub const FIRST: &str = "first-copies";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The page's id.
    pub page: String,
    pub path: String,
}

/// The pages a link can lead to, by the name of their file and by their other names. Never by a
/// part of a name or one that sounds alike: a link is written, not said.
#[derive(Debug, Default)]
pub struct Names {
    /// `None` is a page no line goes to: a meeting's, or one that cannot be read now. Its name is
    /// still its own, and a link to it never falls to somebody else.
    files: HashMap<String, Vec<Option<Place>>>,
    aliases: HashMap<String, Vec<Option<Place>>>,
    /// The pages with a header that cannot be read, so their other names are not known, and their
    /// text when it is there.
    unread: Vec<(String, Option<String>)>,
}

impl Names {
    /// Every page of the folder, with no text when it cannot be read. A meeting's page is where its
    /// facts were born, and is written by the part that reads it.
    pub fn add(&mut self, path: &str, text: Option<&str>) {
        let header = text.and_then(|t| page::header(t).ok());
        if header.is_none() && text.is_none_or(page::has_header) {
            self.unread.push((path.to_owned(), text.map(str::to_owned)));
        }
        let place = header
            .as_ref()
            .filter(|h| h.kind != Kind::Meeting)
            .map(|h| Place {
                page: h.id.clone(),
                path: path.to_owned(),
            });
        let add = |all: &mut HashMap<String, Vec<Option<Place>>>, name: &str| {
            let all = all.entry(key(name)).or_default();
            if !all.contains(&place) {
                all.push(place.clone());
            }
        };
        add(&mut self.files, file(path));
        for name in header.iter().flat_map(|h: &Header| h.aliases.as_slice()) {
            add(&mut self.aliases, name);
        }
    }

    pub fn of(pages: &[Page<'_>]) -> Self {
        let mut names = Self::default();
        for page in pages {
            names.add(page.path, Some(page.text));
        }
        names
    }

    /// The page of `Acme`, `Acme|them`, `Acme#Now` or `organisations/Acme`. With two that have the
    /// name it is nobody's: a line on the wrong page is worse than none. Nor is another name sure
    /// while some page cannot be read, which may have it too; nor a path that one page had and
    /// another has.
    fn place(&self, link: &str) -> Option<&Place> {
        let whole = link.split('|').next().unwrap_or(link);
        let page = whole.split('#').next().unwrap_or(whole);
        for name in [whole, page] {
            let key = key(name);
            let all = match (self.files.get(&key), self.aliases.get(&key)) {
                (Some(files), _) => files,
                (None, Some(others)) if self.unread.is_empty() => others,
                (None, Some(_)) => return None,
                (None, None) => continue,
            };
            return match all.as_slice() {
                [Some(one)] if self.at(page).is_none_or(|p| p == one) => Some(one),
                _ => None,
            };
        }
        self.at(page)
    }

    /// The page of a link with its folder: that folder's, and no other.
    fn at(&self, page: &str) -> Option<&Place> {
        let (_, name) = page.rsplit_once('/')?;
        let all = self.files.get(&key(name))?;
        let there = |p: &&Place| {
            let path = p.path.strip_suffix(".md").unwrap_or(&p.path);
            key(path) == key(page)
        };
        let mut all = all.iter().flatten().filter(there);
        all.next().filter(|_| all.next().is_none())
    }

    /// A page that is missing or was deleted: the links to it are still in the user's pages, so no
    /// new page takes its name.
    pub fn gone(&mut self, path: &str) {
        self.files.entry(key(file(path))).or_default().push(None);
    }

    /// Whether some page has this name, by its file or as another name.
    pub(super) fn taken(&self, name: &str) -> bool {
        let key = key(name);
        self.files.contains_key(&key) || self.aliases.contains_key(&key)
    }

    /// Whether a page other than this one has the name: by its file, and by its file or as another
    /// name.
    pub(super) fn of_another(&self, name: &str, page: &str) -> (bool, bool) {
        let other = |p: &Option<Place>| p.as_ref().is_none_or(|p| p.page != page);
        let has = |all: &HashMap<String, Vec<Option<Place>>>| {
            all.get(&key(name)).is_some_and(|all| all.iter().any(other))
        };
        let file = has(&self.files);
        (file, file || has(&self.aliases))
    }

    /// A page that cannot be read and may have this name: it is in its text, or there is none.
    pub(super) fn may_have(&self, name: &str) -> Option<&str> {
        let name = words(name);
        let has = |text: &String| words(text).windows(name.len().max(1)).any(|w| w == name);
        let mut unread = self.unread.iter();
        let found = unread.find(|(_, text)| text.as_ref().is_none_or(has));
        found.map(|(path, _)| path.as_str())
    }

    /// The link that leads to this page and shows `said`: by the name of its file, or with the
    /// folder when two have it. `None` when none does.
    pub(super) fn link_to(&self, page: &str, said: &str) -> Option<String> {
        let mut all = self.files.values().flatten().flatten();
        let place = all.find(|p| p.page == page)?;
        let path = place.path.strip_suffix(".md").unwrap_or(&place.path);
        [file(path), path].into_iter().find_map(|name| {
            let link = if name == said {
                format!("[[{name}]]")
            } else {
                format!("[[{name}|{said}]]")
            };
            let leads = links(&link).next().and_then(|l| self.place(l));
            (leads == Some(place) && shown(&link) == said).then_some(link)
        })
    }

    /// The pages a fact's words link to, each once.
    fn linked(&self, fact: &Fact) -> Vec<&Place> {
        self.linked_in(&fact.words)
    }

    pub(super) fn linked_in(&self, words: &str) -> Vec<&Place> {
        let mut all: Vec<&Place> = Vec::new();
        for place in links(words).filter_map(|link| self.place(link)) {
            if !all.iter().any(|p| p.page == place.page) {
                all.push(place);
            }
        }
        all
    }

    /// Each link of the words that leads to a page: what it shows, and the page's id.
    pub fn leads(&self, words: &str) -> Vec<(String, String)> {
        let link = |link| {
            Some((
                shown(&format!("[[{link}]]")),
                self.place(link)?.page.clone(),
            ))
        };
        links(words).filter_map(link).collect()
    }

    fn links_to(&self, fact: &Fact, page: &str) -> bool {
        self.linked(fact).iter().any(|p| p.page == page)
    }

    /// Whether the words link to a name that may be of a page that cannot be read.
    fn unsure(&self, link: &str) -> bool {
        let page = link.split(['|', '#']).next().unwrap_or(link);
        let page = key(page.rsplit('/').next().unwrap_or(page));
        let unread = |all: &Vec<Option<Place>>| all.contains(&None);
        self.place(link).is_none()
            && (self.files.get(&page).is_some_and(unread)
                || !self.unread.is_empty() && self.aliases.contains_key(&page))
    }

    /// The words with the links to these pages as plain words: what the user did by deleting the
    /// line there (R-16). The page keeps no list of what it must not show; the fact's line says it.
    pub(super) fn without(&self, words: &str, pages: &[&str]) -> String {
        let theirs = |p: &Place| pages.contains(&p.page.as_str());
        without_links(words, |link| self.place(link).is_some_and(theirs))
    }
}

/// A name whatever its case and accents; one with no letter or digit as it is.
pub(super) fn key(name: &str) -> String {
    if name.contains(char::is_alphanumeric) {
        fingerprint(name)
    } else {
        name.trim().to_owned()
    }
}

/// What is between `[[` and `]]`.
fn links(words: &str) -> impl Iterator<Item = &str> {
    let after = words.split("[[").skip(1);
    after.filter_map(|w| w.split_once("]]").map(|(link, _)| link))
}

/// The words as they are read, with each link as what it shows.
pub fn shown(words: &str) -> String {
    without_links(words, |_| true)
}

fn without_links(words: &str, which: impl Fn(&str) -> bool) -> String {
    let mut left = words.to_owned();
    for link in links(words).filter(|link| which(link)) {
        let mut parts = link.rsplit('|');
        let shown = parts.find(|part| !part.trim().is_empty()).unwrap_or("");
        left = left.replace(&format!("[[{link}]]"), shown);
    }
    left
}

/// A page's name as its file has it.
pub(super) fn file(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".md").unwrap_or(file)
}

/// Whether two lines say the same of the same fact. Who said it and the private mark are not words:
/// they are put right on every line.
fn same(a: &Fact, b: &Fact) -> bool {
    a.says() == b.says()
}

/// A fact's line on a page, as it is there now.
#[derive(Debug, Clone)]
struct Here<'a> {
    page: &'a str,
    path: &'a str,
    /// HyperMe has read the page now; otherwise it is as it was.
    read: bool,
    placed: Placed,
    /// What it says, with the fact's id also when the line lost it.
    fact: Fact,
}

impl Here<'_> {
    fn is_home(&self) -> bool {
        self.placed.section != Section::Others
    }

    fn becomes(&self, to: Option<Placed>) -> PageEdit {
        PageEdit {
            page: self.page.to_owned(),
            path: self.path.to_owned(),
            edit: LineEdit {
                fact: self.fact.id.clone(),
                from: Some(self.placed.clone()),
                to,
            },
        }
    }
}

/// Makes the lines on other pages say what the fact says now. `new` is `None` when it is current no
/// more, and `ours` what a line may say to be written over. `true` when one says something else: it
/// stays.
fn follow(
    names: &Names,
    (old, new): (Option<&Fact>, Option<&Fact>),
    ours: &[&Fact],
    homes: &[&str],
    lines: &[&Here<'_>],
    not_on: &[&str],
    edits: &mut Vec<PageEdit>,
) -> bool {
    let mut asks = false;
    for line in lines {
        let linked = |f: &Fact| names.links_to(f, line.page);
        // One put there by hand, with no link to that page, stays for as long as the fact.
        let stays = |new: &&Fact| {
            line.is_home()
                || !homes.contains(&line.page) && (linked(new) || !old.is_some_and(linked))
        };
        // A mark only this line has is theirs; one that the fact had goes when the change takes it.
        let theirs = line.fact.private && !old.is_some_and(|old| old.private);
        let to = new.filter(stays).and_then(|f| {
            let fact = Fact {
                private: f.private || theirs,
                ..f.clone()
            };
            fact.placed(line.placed.section)
        });
        // A link taken from the words that may have been to this page.
        let lost = |new: &Fact| {
            let old = old.iter().flat_map(|f| links(&f.words));
            old.filter(|l| names.unsure(l))
                .any(|l| !links(&new.words).any(|n| n == l))
        };
        let lost = new.is_some_and(|new| !line.is_home() && !linked(new) && lost(new));
        if !lost && to.as_ref() == Some(&line.placed) {
            continue;
        }
        let mut known = ours.iter().chain(old.iter()).chain(new.iter());
        if !lost && known.any(|f| same(f, &line.fact)) {
            edits.push(line.becomes(to));
            continue;
        }
        asks = true;
        // Different words of a private fact are private too (R-26).
        if [old, new].iter().flatten().any(|f| f.private) && !line.fact.private {
            let marked = Fact {
                private: true,
                ..line.fact.clone()
            };
            edits.push(line.becomes(marked.placed(line.placed.section)));
        }
    }
    for place in new.map(|new| names.linked(new)).unwrap_or_default() {
        let page = place.page.as_str();
        let there = lines.iter().any(|l| l.page == page) || homes.contains(&page);
        if let Some(new) = new.filter(|_| !there && !not_on.contains(&page)) {
            edits.push(PageEdit {
                page: place.page.clone(),
                path: place.path.clone(),
                edit: LineEdit {
                    fact: new.id.clone(),
                    from: None,
                    to: new.placed(Section::Others),
                },
            });
        }
    }
    asks
}

/// Adds to a change of facts at home (told, replaced, struck, or one of those undone) what it does to
/// their lines on other pages, so that all of it is one change with one Undo. `pages` has every other
/// page with a line of one of those facts. Gives the facts with a line that says something else, or
/// where no fact is read, for Learned to ask.
pub fn spread(change: &mut Change, pages: &[Page<'_>], names: &Names) -> Vec<String> {
    let mut facts: Vec<&str> = Vec::new();
    for edit in change.edits.iter().filter(|e| at_home(e)) {
        if !facts.contains(&edit.edit.fact.as_str()) {
            facts.push(&edit.edit.fact);
        }
    }
    let mut more = Vec::new();
    let mut differ = Vec::new();
    for id in facts {
        let own = || change.edits.iter().filter(|e| e.edit.fact == id);
        let homes: Vec<_> = own()
            .filter(|e| at_home(e))
            .map(|e| e.page.as_str())
            .collect();
        let now = |placed: &Option<Placed>| {
            let now = placed.as_ref().filter(|p| p.section == Section::Now);
            now.and_then(|p| Fact::read(&p.line))
        };
        let old = own().find_map(|e| now(&e.edit.from));
        let new = own().filter_map(|e| now(&e.edit.to)).next_back();
        // What the change does to a page already stands.
        let mut not_on: Vec<_> = own().map(|e| e.page.as_str()).collect();
        let others: Vec<_> = pages.iter().filter(|p| !not_on.contains(&p.id)).collect();
        let mut lines: Vec<_> = others.iter().flat_map(|p| on(p, id)).collect();
        let hidden =
            |p: &&&Page<'_>| page::names_fact(p.text, id) && !lines.iter().any(|l| l.page == p.id);
        let hidden: Vec<_> = others.iter().filter(hidden).map(|p| p.id).collect();
        // What is past on another page is that page's.
        lines.retain(|l| l.placed.section != Section::History);
        let lines: Vec<_> = lines.iter().collect();
        let both = (old.as_ref(), new.as_ref());
        not_on.extend(&hidden);
        if follow(names, both, &[], &homes, &lines, &not_on, &mut more) || !hidden.is_empty() {
            differ.push(id.to_owned());
        }
    }
    change.edits.extend(more);
    differ
}

/// The pages where a fact this change takes or puts at home still says something else, once it is
/// made: hidden there, edited since, or on a page that cannot be written.
pub fn behind<'a>(change: &Change, pages: &[Page<'a>]) -> Vec<&'a str> {
    let mut all = Vec::new();
    for page in pages {
        let text = after(page, &change.edits);
        let known = page::known(&text);
        for id in change
            .edits
            .iter()
            .filter(|e| at_home(e))
            .map(|e| &e.edit.fact)
        {
            let own = change
                .edits
                .iter()
                .filter(|e| e.edit.fact == *id && at_home(e));
            let now = own.filter_map(|e| e.edit.to.as_ref()).next_back();
            let now = now.filter(|p| p.section == Section::Now);
            let now = now.and_then(|p| Fact::read(&p.line));
            let mut lines = known.iter().filter(|(fact, _)| fact == id).peekable();
            let right = lines.peek().is_some()
                && lines.all(|(_, p)| {
                    let says = Fact::read(&p.line);
                    p.section == Section::History
                        || now.as_ref().zip(says).is_some_and(|(now, f)| same(now, &f))
                });
            if page::names_fact(&text, id) && !right && !all.contains(&page.path) {
                all.push(page.path);
            }
        }
    }
    all
}

fn at_home(edit: &PageEdit) -> bool {
    let mut places = edit.edit.from.iter().chain(&edit.edit.to);
    places.any(|p| p.section != Section::Others)
}

/// The lines of a fact on a page.
fn on<'a>(page: &Page<'a>, id: &str) -> Vec<Here<'a>> {
    let all = page::known(page.text).into_iter();
    all.filter(|(fact, _)| fact == id)
        .filter_map(|(_, placed)| here(page.id, page.path, true, placed))
        .collect()
}

fn here<'a>(page: &'a str, path: &'a str, read: bool, placed: Placed) -> Option<Here<'a>> {
    let fact = Fact::read(&placed.line)?;
    Some(Here {
        page,
        path,
        read,
        placed,
        fact,
    })
}

/// The one change that gives every current fact its line on the pages it links to (R-17), for a
/// folder made before facts showed on more than one. It holds every page at once, one time only.
pub fn first(pages: &[Page<'_>], at: &str) -> Change {
    let names = Names::of(pages);
    let mut change = Change {
        id: FIRST.into(),
        at: at.into(),
        ..Change::default()
    };
    let known: Vec<_> = pages.iter().map(|p| page::known(p.text)).collect();
    let mut there: HashSet<(&str, &str)> = HashSet::new();
    for (id, placed) in known.iter().flatten() {
        let fact = Fact::read(&placed.line).filter(|_| placed.section == Section::Now);
        for place in fact.iter().flat_map(|f| names.linked(f)) {
            let page = pages.iter().find(|p| p.path == place.path);
            let page = page.filter(|p| !page::names_fact(p.text, id));
            if let Some(page) = page.filter(|p| there.insert((p.path, id))) {
                let to = fact.as_ref().and_then(|f| f.placed(Section::Others));
                change.edits.push(page.edit(id, None, to));
            }
        }
    }
    change
}

/// The lines from other pages that lost their id, with the fact each still is: by the id when
/// something was typed after it, by what is left of it, or by its words. `lost` has the ones that
/// are not on the page any more, and keeps those not found.
fn found_again<'a>(page: &Page<'a>, lost: &mut Vec<(&str, Fact)>) -> (Vec<Here<'a>>, bool) {
    let mut found = Vec::new();
    let mut unknown = false;
    for (_, placed) in page::copies(page.text)
        .into_iter()
        .filter(|(id, _)| id.is_none())
    {
        let line = placed.line.as_str();
        let after = |id: &str| {
            let (words, after) = line.split_once(&format!(" ^{id}"))?;
            Fact::read(&format!("{words}{after}"))
        };
        let part = cut_id(line).map_or("", |(_, part)| part);
        let cut = |id: &str| !part.is_empty() && id.starts_with(part);
        let only = lost.iter().filter(|(id, _)| cut(id)).count() == 1;
        let words = |(id, old): &(&str, Fact)| says_as(line, id).is_some_and(|now| same(old, &now));
        let at = lost
            .iter()
            .position(|(id, _)| after(id).is_some())
            .or_else(|| lost.iter().position(|(id, _)| only && cut(id)))
            .or_else(|| lost.iter().position(words));
        let Some(at) = at else {
            unknown |= Fact::read(line).is_some();
            continue;
        };
        let (id, _) = lost.remove(at);
        if let Some(fact) = after(id).or_else(|| says_as(line, id)) {
            found.push(Here {
                page: page.id,
                path: page.path,
                read: true,
                fact: Fact {
                    id: id.to_owned(),
                    ..fact
                },
                placed,
            });
        }
    }
    (found, unknown)
}

/// What the user did in the files (R-16), on the pages where facts are at home and on the others.
/// `before` has every page that changed or is unsure, and any other with a line of one of their
/// facts; `pages` the ones that changed. A change made of these has no Undo: it follows the user's
/// hand. What is new, beside what [`fact::by_hand`] says of the facts at home:
///
/// - words edited on one page are the fact's words on all of them;
/// - deleted at home, the fact goes from all; deleted on another page, only the link to it goes;
/// - in doubt every line stays as it is, and the fact is in `differ`.
pub fn by_hand(
    before: &[Before<'_>],
    pages: &[Page<'_>],
    names: &Names,
    new_id: impl FnMut() -> String,
) -> ByHand {
    let homes: Vec<Vec<(String, Placed)>> = before
        .iter()
        .map(|b| {
            let homes = b.facts.iter().filter(|(_, p)| p.section != Section::Others);
            homes.cloned().collect()
        })
        .collect();
    let only: Vec<_> = before
        .iter()
        .zip(&homes)
        .map(|(b, facts)| Before { facts, ..*b })
        .collect();
    let mut done = fact::by_hand(&only, pages, new_id);

    // Every line that is there now, by its fact; those of the pages that changed as they are after
    // what was done at home.
    let mut now: HashMap<String, Vec<Here<'_>>> = HashMap::new();
    let mut unclear: HashSet<(&str, String)> = HashSet::new();
    for b in before.iter().filter(|b| b.now == Now::Same) {
        for (id, placed) in b.facts {
            if let Some(line) = here(b.page, b.path, false, placed.clone()) {
                now.entry(id.clone()).or_default().push(line);
            }
        }
    }
    for page in pages {
        let text = after(page, &done.edits);
        let there = page::known(&text);
        let was = before.iter().filter(|b| b.page == page.id);
        let was = was.flat_map(|b| b.facts);
        let mut lost: Vec<_> = was
            .filter(|(id, p)| p.section == Section::Others && !there.iter().any(|t| t.0 == *id))
            .filter_map(|(id, p)| Some((id.as_str(), Fact::read(&p.line)?)))
            .collect();
        let (found, unknown) = found_again(page, &mut lost);
        for line in found {
            now.entry(line.fact.id.clone()).or_default().push(line);
        }
        if unknown {
            unclear.extend(lost.into_iter().map(|(id, _)| (page.id, id.to_owned())));
        }
        for (id, placed) in there {
            if let Some(line) = here(page.id, page.path, true, placed) {
                now.entry(id).or_default().push(line);
            }
        }
    }

    let mut ids: BTreeSet<&str> = now.keys().map(String::as_str).collect();
    ids.extend(
        before
            .iter()
            .flat_map(|b| b.facts)
            .map(|(id, _)| id.as_str()),
    );
    let mut edits = Vec::new();
    for id in ids {
        let was: Vec<_> = before
            .iter()
            .flat_map(|b| b.facts.iter().map(move |(fact, placed)| (b, fact, placed)))
            .filter(|(_, fact, _)| *fact == id)
            .collect();
        let lines = now.get(id).map(Vec::as_slice).unwrap_or_default();
        let was_on = |line: &Here<'_>| {
            let mut all = was.iter().filter(|(b, _, _)| b.page == line.page);
            let same = all.clone().find(|(_, _, p)| *p == &line.placed);
            same.or_else(|| all.next()).map(|(_, _, p)| *p)
        };
        let old = was
            .iter()
            .filter(|(_, _, p)| p.section != Section::Others)
            .min_by_key(|(_, _, p)| p.section != Section::Now);
        let unsure = old.is_some_and(|(b, _, _)| b.now == Now::Unsure);
        let old = old.and_then(|(_, _, p)| Fact::read(&p.line));

        // Lines the user changed, of those that said what the fact did. Any other that says
        // something else is theirs, and tells nothing about the rest.
        let in_step = |f: &Fact| old.as_ref().is_some_and(|old| same(old, f));
        // A line under History is the past: it never takes words from another, nor gives them.
        let current = lines.iter().any(|l| l.placed.section == Section::Now);
        // Also when the one under Now is on a page that is away, or in its file where no fact is read.
        let was_now = || was.iter().filter(|(_, _, p)| p.section == Section::Now);
        let buried = !current
            && was_now().any(|(b, _, p)| {
                let page = pages.iter().find(|page| page.id == b.page);
                let there = lines.iter().filter(|l| l.page == b.page);
                let there: Vec<_> = there.map(|l| &l.placed).collect();
                page.is_some_and(|page| !unread(page.text, id, &[p], &there).is_empty())
            });
        let out_of_reach = buried || !current && was_now().any(|(b, _, _)| b.now == Now::Unsure);
        let past = |l: &Here<'_>| l.placed.section == Section::History;
        let changed: Vec<_> = lines
            .iter()
            .filter(|l| l.read && !past(l) && !in_step(&l.fact))
            .filter(|l| {
                // One more line beside the one that was there is no edit of it, also when that one
                // was marked private meanwhile.
                let still = |p: &Placed| {
                    let was = Fact::read(&p.line);
                    let there = |o: &Here<'_>| {
                        let section = o.page == l.page && o.placed.section == p.section;
                        section && was.as_ref().is_some_and(|was| same(was, &o.fact))
                    };
                    lines.iter().any(there)
                };
                let was = was_on(l).filter(|p| !still(p));
                let was = was.and_then(|p| Fact::read(&p.line));
                was.is_some_and(|was| in_step(&was))
            })
            .collect();
        let touched = lines.iter().any(|l| was_on(l) != Some(&l.placed));
        let gone: Vec<&str> = was
            .iter()
            .filter(|(b, _, _)| b.now == Now::Read && !lines.iter().any(|l| l.page == b.page))
            .map(|(b, _, _)| b.page)
            .collect();
        // Still in the file where no fact is read, under a heading they changed or in a block of
        // code: not deleted.
        let hidden: Vec<&str> = pages
            .iter()
            .filter(|p| gone.contains(&p.id) && page::names_fact(p.text, id))
            .map(|p| p.id)
            .collect();
        let held = done.held.iter().any(|held| held == id);
        if (!hidden.is_empty() || buried) && !held {
            done.held.push(id.to_owned());
        }
        // A line from another page, and its fact at home nowhere.
        let homeless = old.is_none() && !lines.iter().any(Here::is_home);
        if homeless && lines.iter().any(|l| l.read) {
            done.differ.push(id.to_owned());
            continue;
        }
        // The mark goes on every line of a private fact, also one that was away or hidden when it
        // was made, and also when the line it was made on is.
        let known = was.iter().filter_map(|(_, _, p)| Fact::read(&p.line));
        let private = known.chain(lines.iter().map(|l| l.fact.clone()));
        let private = private.into_iter().any(|f| f.private);
        let unmarked = private && lines.iter().any(|l| !l.fact.private);
        if !touched && gone.len() == hidden.len() && !unmarked {
            continue;
        }
        // The line as it is, with the mark if it lacks it.
        let marked = |line: &Here<'_>| {
            let fact = Fact {
                private,
                ..line.fact.clone()
            };
            let lacks = private && !line.fact.private;
            lacks.then(|| line.becomes(fact.placed(line.placed.section)))
        };
        let marked_now = private && old.as_ref().is_some_and(|old| !old.private);
        let old = old.clone().map(|old| Fact { private, ..old });
        let old = old.as_ref();
        let copy_gone = |page: &str| {
            let copy = |p: &Placed| p.section == Section::Others;
            !hidden.contains(&page) && was.iter().any(|(b, _, p)| b.page == page && copy(p))
        };
        let mut at_home: Vec<_> = lines.iter().filter(|l| l.is_home()).collect();
        at_home.sort_by_key(|l| l.placed.section != Section::Now);
        let others: Vec<_> = lines.iter().filter(|l| !l.is_home()).collect();
        if out_of_reach || at_home.is_empty() && (unsure || held) {
            // What they did here cannot reach the home now.
            if !changed.is_empty() || marked_now || gone.iter().any(|p| copy_gone(p)) {
                done.differ.push(id.to_owned());
            }
            edits.extend(lines.iter().filter_map(marked));
            continue;
        }
        // A page that is not there now has a line that cannot follow.
        let away = was
            .iter()
            .any(|(b, _, p)| b.now == Now::Unsure && p.section == Section::Others);
        let mut versions: Vec<&Fact> = Vec::new();
        for line in &changed {
            if !versions.iter().any(|v| same(v, &line.fact)) {
                versions.push(&line.fact);
            }
        }

        if at_home.is_empty() {
            if old.is_none() {
                continue;
            }
            // Gone from its home: it was moved if the user wrote it on another page, or changed the
            // line there; otherwise it is deleted.
            let moved = others
                .iter()
                .find(|l| changed.iter().any(|c| std::ptr::eq(*c, **l)))
                .or_else(|| others.iter().find(|l| l.read && was_on(l).is_none()));
            // Notes of theirs under it would be left under another fact.
            let noted = |l: &&&&Here<'_>| {
                let page = pages.iter().find(|p| p.id == l.page);
                page.is_some_and(|p| page::has_notes(p.text, &l.placed))
            };
            if moved.as_ref().filter(noted).is_some() {
                done.differ.push(id.to_owned());
                continue;
            }
            let new = moved.map(|line| Fact {
                private,
                told: line.fact.told || !in_step(&line.fact),
                ..line.fact.clone()
            });
            let mut home = Vec::new();
            if let (Some(line), Some(new)) = (moved, &new) {
                edits.push(line.becomes(new.placed(Section::Now)));
                home.push(line.page);
            }
            let mut rest = others.clone();
            rest.retain(|l| !moved.is_some_and(|m| std::ptr::eq(*m, *l)));
            let both = (old, new.as_ref());
            if follow(names, both, &[], &home, &rest, &gone, &mut edits) || away {
                done.differ.push(id.to_owned());
            }
            continue;
        }

        // Two lines at home that said different things before, and still do: which one is the fact is
        // not known, so an edit of one says nothing of the other.
        let was_home = was.iter().filter(|(_, _, p)| p.section != Section::Others);
        let mut was_home = was_home.filter_map(|(_, _, p)| Fact::read(&p.line));
        let disputed = was_home.any(|f| !in_step(&f));
        if disputed && at_home.iter().any(|l| !same(&l.fact, &at_home[0].fact)) {
            done.differ.push(id.to_owned());
            edits.extend(lines.iter().filter_map(marked));
            continue;
        }

        // Beside a line he copied to another page in other words, the one that was at home already.
        let own = |l: &&&Here<'_>| {
            let edited = changed.iter().any(|c| std::ptr::eq(*c, **l));
            !past(l) && (in_step(&l.fact) || edited)
        };
        let mine = at_home.iter().find(own);
        let home = mine.unwrap_or(&at_home[0]);
        let mut fact = home.fact.clone();
        fact.private = private;
        match versions.as_slice() {
            [] => {}
            [one] if mine.is_some() => {
                let told = fact.told || changed.iter().any(|l| !l.is_home());
                fact = Fact {
                    private,
                    told,
                    ..(*one).clone()
                };
            }
            _ => {
                // Every line stays as the user wrote it, but for the private mark.
                done.differ.push(id.to_owned());
                edits.extend(lines.iter().filter_map(marked));
                continue;
            }
        }
        // Deleted on another page: the link to that page goes.
        let unlink: Vec<_> = gone
            .iter()
            .copied()
            .filter(|page| copy_gone(page) && !unclear.contains(&(*page, id.to_owned())))
            .collect();
        // Which link was to that page is not known.
        let unsure = unlink.iter().any(|page| !names.links_to(&fact, page))
            && links(&fact.words).any(|l| names.unsure(l));
        fact.words = names.without(&fact.words, &unlink);
        let asks = gone
            .iter()
            .any(|page| unclear.contains(&(*page, id.to_owned())));
        for line in &at_home {
            let ours = !past(line)
                && (std::ptr::eq(*line, *home)
                    || in_step(&line.fact)
                    || versions.iter().any(|v| same(v, &line.fact)));
            let to = fact.placed(line.placed.section);
            if ours && to.as_ref() != Some(&line.placed) {
                edits.push(line.becomes(to));
            } else {
                edits.extend(marked(line));
            }
            if past(line) && !same(&line.fact, &fact) {
                done.differ.push(id.to_owned());
            }
        }
        let homes: Vec<_> = at_home.iter().map(|l| l.page).collect();
        let both = (old, current.then_some(&fact));
        let away = away && !(current && in_step(&fact) && !marked_now);
        if follow(names, both, &versions, &homes, &others, &gone, &mut edits)
            || asks
            || away
            || unsure
        {
            done.differ.push(id.to_owned());
        }
    }
    for edit in edits {
        // Taking a line away takes every one that says the same (see `page::apply`).
        let section = |p: &Option<Placed>| p.as_ref().map(|p| p.section);
        let away = section(&edit.edit.from) != section(&edit.edit.to);
        if !away || !done.edits.contains(&edit) {
            done.edits.push(edit);
        }
    }
    done.differ.sort();
    done.differ.dedup();
    for (b, page) in before.iter().filter_map(|b| {
        let page = pages.iter().find(|p| p.id == b.page);
        page.filter(|_| b.now == Now::Read).map(|page| (b, page))
    }) {
        let text = after(page, &done.edits);
        let there = page::known(&text);
        for id in &done.held {
            let of = |all: &'_ [(String, Placed)]| -> Vec<Placed> {
                let all = all.iter().filter(|(fact, _)| fact == id);
                all.map(|(_, placed)| placed.clone()).collect()
            };
            let (was, now) = (of(b.facts), of(&there));
            let (was, now): (Vec<_>, Vec<_>) = (was.iter().collect(), now.iter().collect());
            let lines = if now.is_empty() {
                was
            } else {
                unread(&text, id, &was, &now)
            };
            let keep = |placed: &Placed| (b.page.to_owned(), id.clone(), placed.clone());
            done.keep.extend(lines.into_iter().map(keep));
        }
    }

    // What is still on a line of a page was not said to be wrong of it.
    // Nor is a fact wrong that is at home on another page now, with the same words.
    let mut said = HashSet::new();
    let mut at_home = HashSet::new();
    for page in pages {
        for (id, placed) in page::known(&after(page, &done.edits)) {
            let Some(fact) = Fact::read(&placed.line) else {
                continue;
            };
            if placed.section != Section::Others {
                at_home.insert((id, fact.fingerprint()));
            }
            said.insert(page.struck(&fact));
        }
    }
    for b in before {
        for (id, placed) in b.facts {
            let words = Fact::read(&placed.line).map(|fact| fact.fingerprint());
            said.extend(
                words
                    .filter(|words| at_home.contains(&(id.clone(), words.clone())))
                    .map(|words| Struck {
                        page: b.page.to_owned(),
                        words,
                    }),
            );
        }
    }
    done.struck.retain(|struck| !said.contains(struck));
    done
}

/// Of the lines a fact had on a page (`was`), those still in its text where no fact is read, when
/// `now` are the ones that are read. A line quoted in a note is not one of them.
fn unread<'a>(text: &str, id: &str, was: &[&'a Placed], now: &[&Placed]) -> Vec<&'a Placed> {
    let all = text.lines().filter(|l| !l.trim_start().starts_with('>'));
    let all = all.filter(|l| page::names_fact(l, id)).count();
    let read = now.iter().filter(|p| page::names_fact(&p.line, id)).count();
    let says = |p: &Placed| Fact::read(&p.line);
    let there = |p: &Placed| {
        let mut now = now.iter().filter(|n| n.section == p.section);
        now.any(|n| says(n).zip(says(p)).is_some_and(|(n, p)| same(&n, &p)))
    };
    let mut gone: Vec<_> = was.iter().copied().filter(|p| !there(p)).collect();
    // Which of them it is cannot be told: the one that says what is so now matters most.
    gone.sort_by_key(|p| p.section != Section::Now);
    gone.truncate(all.saturating_sub(read));
    gone
}

/// A page after the edits that are of it.
fn after(page: &Page<'_>, edits: &[PageEdit]) -> String {
    let mut text = page.text.to_owned();
    for edit in edits.iter().filter(|e| e.page == page.id) {
        if let Ok(Applied::Changed(new)) = page::apply(&text, &edit.edit) {
            text = new;
        }
    }
    text
}
