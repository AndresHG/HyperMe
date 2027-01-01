//! [`super::look`], in passes over the folder with one page or one change of the log in memory at a time
//! (#1689). What a pass keeps for a later one is in [`Look`]. Every pass has to read the same bytes: when one
//! did not, nothing is shown, since a plan made of two folders could leave a copy.

use std::collections::{HashMap, HashSet};

use hyperme_core::knowledge::change::{Change, Detail, PageEdit, Struck};
use hyperme_core::knowledge::copies::shown;
use hyperme_core::knowledge::fact::Fact;
use hyperme_core::knowledge::forget::{Came, FORGOTTEN, Forgot, Mark, Words};
use hyperme_core::knowledge::page::{self, Section};

use super::stopped::Way;
use super::{
    Known, LOG, Moment, Plan, Stay, Stop, TEMPORARY, UNREAD, WAITING, broken, one_line, stay,
};
use crate::intake_store::IntakeStore;
use crate::knowledge_store::{Disk, Entry, KnowledgeStore, Print, StoreError, print_of};
use crate::learned;
use crate::remembering::file;

/// A page as the first pass read it. By its path, since two may have one id.
struct Seen {
    path: String,
    /// Empty when its header is broken.
    id: String,
    name: String,
    print: Print,
}

/// An edit of a fact's line: the page's id, and where it was.
type Place = (String, String);

#[derive(Default)]
struct Look {
    pages: Vec<Seen>,
    log: Print,
}

fn at_home(edit: &PageEdit) -> bool {
    let mut places = edit.edit.from.iter().chain(&edit.edit.to);
    places.any(|p| p.section != Section::Others)
}

fn place(edit: &PageEdit) -> Place {
    (edit.page.clone(), edit.path.clone())
}

impl Look {
    /// Each page again, with its text.
    fn each_page<D: Disk>(
        &self,
        store: &KnowledgeStore<D>,
        mut each: impl FnMut(&Seen, &str),
    ) -> Result<(), Stop> {
        self.same_pages(store)?;
        for seen in &self.pages {
            let text = store.read(&seen.path).map_err(|_| Stop::Changing)?;
            if print_of(text.as_bytes()) != seen.print {
                return Err(Stop::Changing);
            }
            each(seen, &text);
        }
        Ok(())
    }

    fn same_pages<D: Disk>(&self, store: &KnowledgeStore<D>) -> Result<(), Stop> {
        let now = store.pages().map_err(|_| Stop::Changing)?;
        let same = now.iter().eq(self.pages.iter().map(|seen| &seen.path));
        if same { Ok(()) } else { Err(Stop::Changing) }
    }

    /// Each change of the log again, the oldest first.
    fn each_change<D: Disk>(
        &self,
        store: &KnowledgeStore<D>,
        each: impl FnMut(Change),
    ) -> Result<(), Stop> {
        self.same_log(store.each_change_printed(each))
    }

    fn same_log(&self, print: Result<Print, StoreError>) -> Result<(), Stop> {
        let same = print.is_ok_and(|print| print == self.log);
        if same { Ok(()) } else { Err(Stop::Changing) }
    }

    /// Whether a page is not in the folder now. One that a merge took away is not missed.
    fn away(&self, page: &str, merged: &HashSet<String>) -> bool {
        !merged.contains(page) && !self.pages.iter().any(|seen| seen.id == page)
    }
}

/// As [`super::look`]. `between` is called before each pass and after the last one: a test changes the
/// folder there.
pub(super) fn look<D: Disk>(
    store: &mut KnowledgeStore<D>,
    waits: &mut IntakeStore,
    fact: &str,
    now: Moment<'_>,
    between: &mut dyn FnMut(usize),
) -> Result<Plan, Stop> {
    // It may write in the log, so it is before all the passes.
    waits.finish(store, now.at)?;

    between(1);
    let mut look = Look::default();
    let mut forgot = Forgot {
        fact: fact.to_owned(),
        ..Forgot::default()
    };
    let (mut home, mut also_on, mut lines) = (None, Vec::new(), Vec::new());
    for path in store.pages()? {
        let name = file(&path);
        let stop = |way| Stop::Page(path.clone(), way);
        let text = store.read(&path).map_err(|_| stop(Way::Unread))?;
        // Its text can be searched all the same, but no line is taken from it.
        let header = page::header(&text);
        if header.is_err() && page::names_fact(&text, fact) {
            return Err(stop(Way::Header));
        }
        let id = header.map_or_else(|_| String::new(), |header| header.id);
        for (_, placed) in page::known(&text).into_iter().filter(|(id, _)| id == fact) {
            if page::has_notes(&text, &placed) {
                return Err(stop(Way::Notes));
            }
            forgot.lines.push(Mark::of(&id, &placed));
            let read = Fact::read(&placed.line);
            if placed.section != Section::Others && home.is_none() {
                home = Some((id.clone(), name.clone(), read.clone()));
            } else {
                let words = read.as_ref().map(|f| one_line(&f.words));
                also_on.push(Stay {
                    place: name.clone(),
                    words: words.unwrap_or_else(|| placed.line.clone()),
                });
            }
            lines.extend(read);
        }
        if page::names_fact(&forgot.without(&text), fact) {
            return Err(stop(Way::Hidden));
        }
        let print = print_of(text.as_bytes());
        look.pages.push(Seen {
            path,
            id,
            name,
            print,
        });
    }

    between(2);
    let mut known = Known::default();
    let (mut whom, mut places) = (HashSet::<String>::new(), Vec::<Place>::new());
    let mut merged = HashSet::<String>::new();
    look.log = store.each_change_printed(|change| {
        for edit in change.edits.iter().filter(|e| e.edit.fact == fact) {
            known.edit(edit);
            places.push(place(edit));
            if at_home(edit) {
                whom.insert(edit.page.clone());
            }
        }
        for detail in change.details.iter().filter(|d| d.fact == fact) {
            known.detail(detail);
        }
        let gone = change.gone_pages.iter();
        merged.extend(gone.filter_map(|gone| Some(page::header(&gone.text).ok()?.id)));
    })?;
    known.versions.extend(lines);
    let prints = known.prints();
    let gone = home.is_none();

    between(3);
    let (home, page, current) = match home {
        Some((home, page, Some(current))) => (home, page, current),
        Some(_) => return Err(Stop::Gone),
        // Its line or its page is gone from the files, and the log has the words (R-141, R-142).
        None => match learned::last_seen(store, fact) {
            Ok(Some(last)) => last,
            // Only of a folder that stood still can it be said that nothing has it.
            other => {
                look.each_change(store, |_| ())?;
                look.each_page(store, |_, _| ())?;
                other?;
                return Err(Stop::Gone);
            }
        },
    };
    whom.insert(home.clone());

    // The same of the same one, on no page any more: neither here nor on one that may come back.
    between(4);
    let mut candidates = Vec::<String>::new();
    look.each_change(store, |change| {
        for edit in change.edits.iter().filter(|edit| at_home(edit)) {
            let id = &edit.edit.fact;
            let lines = edit.edit.from.iter().chain(&edit.edit.to);
            let mut said = lines.filter_map(|p| Fact::read(&p.line));
            if id != fact
                && !candidates.contains(id)
                && whom.contains(&edit.page)
                && said.any(|f| prints.contains(&f.fingerprint()))
            {
                candidates.push(id.clone());
            }
        }
    })?;

    between(5);
    if !candidates.is_empty() {
        let (mut there, mut of_them) = (HashSet::<String>::new(), Vec::<(String, Known)>::new());
        look.each_change(store, |change| {
            for edit in &change.edits {
                if candidates.contains(&edit.edit.fact) {
                    if look.away(&edit.page, &merged) {
                        there.insert(edit.edit.fact.clone());
                    }
                    let mut one = Known::default();
                    one.edit(edit);
                    of_them.push((edit.edit.fact.clone(), one));
                }
            }
            for detail in &change.details {
                if candidates.contains(&detail.fact) {
                    let mut one = Known::default();
                    one.detail(detail);
                    of_them.push((detail.fact.clone(), one));
                }
            }
        })?;
        look.each_page(store, |_, text| {
            let named = candidates.iter().filter(|id| page::names_fact(text, id));
            there.extend(named.cloned());
        })?;
        candidates.retain(|id| !there.contains(id));
        forgot.before = candidates;
        for (_, one) in of_them.into_iter().filter(|(id, _)| forgot.has(id)) {
            known.add(one);
        }
    }
    let words = known.words();

    // What other facts came with.
    between(6);
    let (mut said_by, mut titles, mut others) = (Vec::new(), Vec::new(), Vec::<String>::new());
    look.each_change(store, |change| {
        for detail in change.details.iter().filter(|d| !forgot.has(&d.fact)) {
            let came = || Came {
                change: change.id.clone(),
                fact: detail.fact.clone(),
            };
            let (said, title) = has(&words, &known, detail);
            if said {
                said_by.push(came());
            }
            if title {
                titles.push(came());
            }
            if said || title {
                others.push(detail.fact.clone());
            }
        }
    })?;

    (forgot.said, forgot.titles) = (said_by, titles);

    // What waits.
    between(7);
    let (mut refused, mut cut, mut stays) = (Vec::new(), Vec::new(), Vec::new());
    let mut waiting = Vec::new();
    waits.each_waiting(|id, mut one| {
        let print = one.told.fact.fingerprint();
        if one.home.as_ref() == Some(&home) && prints.contains(&print) {
            refused.push(id);
            return Ok::<_, Stop>(());
        }
        let said = words.are_in(&one.quote) || known.is_passage(&one.quote, Some(&one.from));
        let title = words.are_in(&one.from.title);
        if said {
            FORGOTTEN.clone_into(&mut one.quote);
        }
        if title {
            FORGOTTEN.clone_into(&mut one.from.title);
        }
        let left = serde_json::to_value(&one).map_err(broken)?;
        stay(&mut stays, WAITING, words.lines_of(&left));
        if said || title {
            waiting.push(shown(&one.told.fact.words));
            cut.push((id, one));
        }
        Ok(())
    })?;
    if waits.unreadable()? > 0 {
        let one = UNREAD.to_owned();
        stay(&mut stays, WAITING, vec![one]);
    }

    // The cut, made here and searched: whatever still has the words is said. With it, the words of those
    // other facts: as the first page has them that can be read, or the last the log knows.
    between(8);
    let asked: HashSet<&str> = others.iter().map(String::as_str).collect();
    let mut on_page = HashMap::<String, String>::new();
    look.each_page(store, |seen, text| {
        on_a_page(&mut stays, &words, &seen.name, &forgot.without(text));
        for (id, placed) in page::known(text) {
            if asked.contains(id.as_str())
                && !on_page.contains_key(&id)
                && let Some(fact) = Fact::read(&placed.line)
            {
                on_page.insert(id, shown(&fact.words));
            }
        }
    })?;

    between(9);
    let (mut in_log, mut wrong) = (HashMap::<String, String>::new(), None);
    let print = store.each_entry_printed(|entry| {
        let entry = match entry {
            Entry::Change(change) => {
                for edit in &change.edits {
                    let id = &edit.edit.fact;
                    if asked.contains(id.as_str()) && !on_page.contains_key(id) {
                        let lines = edit.edit.from.iter().chain(&edit.edit.to);
                        if let Some(last) = lines.filter_map(|p| Fact::read(&p.line)).next_back() {
                            in_log.insert(id.clone(), shown(&last.words));
                        }
                    }
                }
                Entry::Change(forgot.cut(&change).map_or(change, Box::new))
            }
            left @ Entry::Left(_) => left,
        };
        if let Err(error) = in_the_log(&mut stays, &words, &entry) {
            wrong = Some(error);
        }
    });
    look.same_log(print)?;
    if let Some(error) = wrong {
        return Err(broken(error));
    }

    between(10);
    look.same_pages(store)?;
    temporary(&mut stays, store)?;
    let of = |id: &String| on_page.get(id).or_else(|| in_log.get(id)).cloned();
    let mut sources: Vec<String> = others.iter().map(|id| of(id).unwrap_or_default()).collect();
    sources.extend(waiting);
    let mut seen = HashSet::new();
    sources.retain(|words| seen.insert(words.clone()));

    // One taken back before is on no page that is away, so these are the fact's own.
    let away = places.iter().filter(|(id, _)| look.away(id, &merged));
    let mut missing: Vec<_> = away.map(|(_, path)| file(path)).collect();
    missing.sort();
    missing.dedup();

    let struck = prints.into_iter().map(|words| Struck {
        page: home.clone(),
        words,
    });
    let mut struck: Vec<_> = struck.collect();
    struck.sort_by(|a, b| a.words.cmp(&b.words));
    Ok(Plan {
        words: one_line(&current.words),
        page,
        gone,
        also_on,
        before: forgot.before.len(),
        sources,
        waiting: refused.len(),
        stays,
        missing,
        short: words.short,
        seek: words,
        heard: known.heard,
        forgot,
        struck,
        refused,
        cut,
    })
}

/// Whether another fact came with these words, and whether its source's title has them.
fn has(words: &Words, known: &Known, detail: &Detail) -> (bool, bool) {
    let source = detail.source.as_ref();
    (
        words.are_in(&detail.said) || known.is_passage(&detail.said, source),
        source.is_some_and(|s| words.are_in(&s.title)),
    )
}

/// What of a page has the words, its name too.
fn on_a_page(stays: &mut Vec<Stay>, words: &Words, name: &str, text: &str) {
    stay(stays, name, words.lines(name));
    stay(stays, name, words.lines(text));
}

fn in_the_log(stays: &mut Vec<Stay>, words: &Words, entry: &Entry) -> serde_json::Result<()> {
    let lines = match entry {
        Entry::Change(change) => words.lines_of(&serde_json::to_value(change)?),
        Entry::Left(pages) => pages.iter().flat_map(|p| words.lines(&file(p))).collect(),
    };
    stay(stays, LOG, lines);
    Ok(())
}

/// Nobody can say what is in a temporary file that could not be removed.
fn temporary<D: Disk>(stays: &mut Vec<Stay>, store: &KnowledgeStore<D>) -> Result<(), StoreError> {
    if !store.leftovers()?.is_empty() {
        stay(
            stays,
            TEMPORARY,
            vec!["It may have these words.".to_owned()],
        );
    }
    Ok(())
}

/// The folder after the erasing.
#[derive(Default)]
pub(super) struct After {
    /// What of it has the words.
    pub stays: Vec<Stay>,
    /// The names of the pages that cannot be read.
    pub unread: Vec<String>,
    /// The names of all its pages.
    pub pages: Vec<String>,
}

/// Somebody may have written there since it was last compared: the answer is of the folder as it is now. An
/// error when its log or its list of pages cannot be read.
pub(super) fn after<D: Disk>(
    store: &KnowledgeStore<D>,
    words: &Words,
) -> Result<After, StoreError> {
    let mut after = After::default();
    let stays = &mut after.stays;
    for path in store.pages()? {
        let name = file(&path);
        match store.read(&path) {
            Ok(text) => on_a_page(stays, words, &name, &text),
            Err(_) => {
                // Its name can be read.
                stay(stays, &name, words.lines(&name));
                after.unread.push(name.clone());
            }
        }
        after.pages.push(name);
    }
    let mut wrong = false;
    store.each_entry_printed(|entry| wrong |= in_the_log(stays, words, &entry).is_err())?;
    temporary(stays, store)?;
    if wrong {
        Err(StoreError::BrokenLog)
    } else {
        Ok(after)
    }
}
