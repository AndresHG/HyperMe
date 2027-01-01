//! [`super::look`] as it was until #1689, with the whole log and every page at once: what the tests compare
//! with. It goes when they have passed.

use hyperme_core::knowledge::forget::{Came, Mark};
use hyperme_core::knowledge::page::{self, Section};

use super::stopped::Way;
use super::*;
use crate::learned;

/// All that is known of a fact: what it said in each version, and where that came from.
#[derive(Default)]
struct Known {
    versions: Vec<Fact>,
    said: Vec<String>,
    /// Those of `said` that the user told.
    heard: Vec<String>,
    sources: Vec<From>,
}

impl Known {
    /// What the log has of the facts with these ids.
    fn read(changes: &[Change], is: impl Fn(&str) -> bool) -> Self {
        let mut known = Self::default();
        for change in changes {
            for edit in change.edits.iter().filter(|e| is(&e.edit.fact)) {
                let lines = edit.edit.from.iter().chain(&edit.edit.to);
                known
                    .versions
                    .extend(lines.filter_map(|p| Fact::read(&p.line)));
            }
            for detail in change.details.iter().filter(|d| is(&d.fact)) {
                known.said.push(detail.said.clone());
                if detail.source.is_none() && !detail.said.is_empty() && detail.said != FORGOTTEN {
                    known.heard.push(detail.said.clone());
                }
                known.sources.extend(detail.source.clone());
            }
        }
        known.said.retain(|said| said != FORGOTTEN);
        known
    }

    fn words(&self) -> Words {
        let versions: Vec<_> = self.versions.iter().map(|f| shown(&f.words)).collect();
        let versions = versions.iter().map(String::as_str);
        Words::of(versions.chain(self.said.iter().map(String::as_str)))
    }

    fn prints(&self) -> HashSet<String> {
        self.versions.iter().map(Fact::fingerprint).collect()
    }

    /// Whether these are its source's own words: the same ones of the same piece.
    fn is_passage(&self, said: &str, source: Option<&From>) -> bool {
        let piece = |one: &From| {
            source.is_some_and(|s| (s.kind, &s.id, &s.piece) == (one.kind, &one.id, &one.piece))
        };
        self.sources.iter().any(piece) && self.said.iter().any(|own| same(own, said))
    }
}

/// Reads everything and says what forgetting this fact would erase. Writes nothing but what a stop
/// had left on its way. An error says why it cannot be done, and which page is in the way.
pub(super) fn look<D: Disk>(
    store: &mut KnowledgeStore<D>,
    waits: &mut IntakeStore,
    fact: &str,
    now: Moment<'_>,
) -> Result<Plan, Stop> {
    waits.finish(store, now.at)?;
    let mut changes = Vec::new();
    store.each_change(|change| changes.push(change))?;

    let mut forgot = Forgot {
        fact: fact.to_owned(),
        ..Forgot::default()
    };
    let (mut pages, mut home, mut also_on, mut lines) = (Vec::new(), None, Vec::new(), Vec::new());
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
        pages.push((id, name, text));
    }
    let gone = home.is_none();
    let (home, page, current) = match home {
        Some((home, page, Some(current))) => (home, page, current),
        Some(_) => return Err(Stop::Gone),
        // Its line or its page is gone from the files, and the log has the words (R-141, R-142).
        None => learned::last_seen(store, fact)?.ok_or(Stop::Gone)?,
    };

    let mut known = Known::read(&changes, |id| id == fact);
    known.versions.extend(lines);
    let prints = known.prints();
    let here: HashSet<&str> = pages.iter().map(|(id, _, _)| id.as_str()).collect();
    let edits = || changes.iter().flat_map(|change| &change.edits);
    let at_home = |e: &&PageEdit| {
        let mut places = e.edit.from.iter().chain(&e.edit.to);
        places.any(|p| p.section != Section::Others)
    };
    let own = || edits().filter(|e| e.edit.fact == fact).filter(at_home);
    let whom: HashSet<&str> = own().map(|e| e.page.as_str()).chain([&*home]).collect();
    // Pages that are not in the folder now. One that a merge took away is not missed.
    let merged = changes.iter().flat_map(|change| &change.gone_pages);
    let merged: HashSet<_> = merged
        .filter_map(|gone| Some(page::header(&gone.text).ok()?.id))
        .collect();
    let away = |e: &&PageEdit| !here.contains(e.page.as_str()) && !merged.contains(&e.page);

    // The same of the same one, on no page any more: neither here nor on one that may come back.
    let says_it = |e: &&PageEdit| {
        let lines = e.edit.from.iter().chain(&e.edit.to);
        let mut said = lines.filter_map(|p| Fact::read(&p.line));
        whom.contains(e.page.as_str()) && said.any(|f| prints.contains(&f.fingerprint()))
    };
    for edit in edits().filter(at_home).filter(says_it) {
        let id = &edit.edit.fact;
        if edits().filter(|e| e.edit.fact == *id).any(|e| away(&e)) {
            continue;
        }
        let there = |(_, _, text): &(String, String, String)| page::names_fact(text, id);
        if !forgot.has(id) && !pages.iter().any(there) {
            forgot.before.push(id.clone());
        }
    }
    let before = Known::read(&changes, |id| forgot.before.iter().any(|b| b == id));
    known.versions.extend(before.versions);
    known.said.extend(before.said);
    known.heard.extend(before.heard);
    known.sources.extend(before.sources);
    let words = known.words();

    // What other facts came with.
    let (mut said_by, mut titles, mut sources) = (Vec::new(), Vec::new(), Vec::new());
    for change in &changes {
        for detail in change.details.iter().filter(|d| !forgot.has(&d.fact)) {
            let came = || Came {
                change: change.id.clone(),
                fact: detail.fact.clone(),
            };
            let source = detail.source.as_ref();
            let said = words.are_in(&detail.said) || known.is_passage(&detail.said, source);
            let title = source.is_some_and(|s| words.are_in(&s.title));
            if said {
                said_by.push(came());
            }
            if title {
                titles.push(came());
            }
            if said || title {
                sources.push(as_it_is(&detail.fact, &pages, &changes));
            }
        }
    }

    (forgot.said, forgot.titles) = (said_by, titles);

    // What waits.
    let (mut refused, mut cut, mut stays) = (Vec::new(), Vec::new(), Vec::new());
    for (id, mut one) in waits.waiting()? {
        let print = one.told.fact.fingerprint();
        if one.home.as_ref() == Some(&home) && prints.contains(&print) {
            refused.push(id);
            continue;
        }
        let said = words.are_in(&one.quote) || known.is_passage(&one.quote, Some(&one.from));
        let title = words.are_in(&one.from.title);
        if said {
            FORGOTTEN.clone_into(&mut one.quote);
        }
        if title {
            FORGOTTEN.clone_into(&mut one.from.title);
        }
        stay(
            &mut stays,
            WAITING,
            words.lines_of(&serde_json::to_value(&one).map_err(broken)?),
        );
        if said || title {
            sources.push(shown(&one.told.fact.words));
            cut.push((id, one));
        }
    }
    if waits.unreadable()? > 0 {
        let one = "One that cannot be read".to_owned();
        stay(&mut stays, WAITING, vec![one]);
    }

    // The cut, made here and searched: whatever still has the words is said.
    for (_, name, text) in &pages {
        stay(&mut stays, name, words.lines(&forgot.without(text)));
    }
    for change in &changes {
        let left = forgot.cut(change);
        let left = serde_json::to_value(left.as_ref().unwrap_or(change));
        stay(&mut stays, LOG, words.lines_of(&left.map_err(broken)?));
    }

    let mut missing: Vec<_> = edits()
        .filter(|e| forgot.has(&e.edit.fact))
        .filter(away)
        .map(|e| file(&e.path))
        .collect();
    missing.sort();
    missing.dedup();
    let mut seen = HashSet::new();
    sources.retain(|words: &String| seen.insert(words.clone()));

    let mut struck: Vec<_> = prints
        .into_iter()
        .map(|words| Struck {
            page: home.clone(),
            words,
        })
        .collect();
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

/// The words of another fact: as its page has them, or the last the log knows.
fn as_it_is(fact: &str, pages: &[(String, String, String)], changes: &[Change]) -> String {
    let known = pages.iter().flat_map(|(_, _, text)| page::known(text));
    let line = known
        .filter(|(id, _)| id == fact)
        .find_map(|(_, placed)| Fact::read(&placed.line));
    let line = line.or_else(|| Known::read(changes, |id| id == fact).versions.pop());
    line.map_or_else(String::new, |fact| shown(&fact.words))
}
