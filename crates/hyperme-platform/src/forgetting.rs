//! Forget (spec 12, R-18 and R-19, and `forget.md`): what the card shows, and the erasing of exactly
//! that. This is the knowledge's own part: its folder, its log and what waits. The other places are in
//! [`everywhere`], which is what the app is to call.

#[cfg(test)]
mod before;
pub mod card;
pub mod everywhere;
mod stopped;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use hyperme_core::knowledge::change::{Change, From, PageEdit, Struck};
use hyperme_core::knowledge::copies::shown;
use hyperme_core::knowledge::fact::Fact;
use hyperme_core::knowledge::forget::{Came, FORGOTTEN, Forgot, Mark, Words, same};
use hyperme_core::knowledge::intake::Checked;
use hyperme_core::knowledge::page::{self, Section};

use crate::intake_store::{IntakeError, IntakeStore};
use crate::knowledge_store::{Disk, KnowledgeStore, StoreError};
use crate::learned;
use crate::remembering::{Moment, Why, file};
pub use stopped::Stop;
use stopped::Way;

/// What Forget erases and what it leaves, as the user is shown it before the yes.
#[derive(Clone, PartialEq, Eq)]
pub struct Plan {
    /// As they are read, with no link.
    pub words: String,
    /// The name of its page.
    pub page: String,
    /// Its own line is not in the files any more: only the log has it.
    pub gone: bool,
    /// Its other lines, each with what it says: the user may have written in one.
    pub also_on: Vec<Stay>,
    /// How often the same was saved before and taken back.
    pub before: usize,
    /// Facts that stay and lose their source's words or title, by their words.
    pub sources: Vec<String>,
    /// How many that say the same of the same one wait for a yes.
    pub waiting: usize,
    /// All that has the words and is not erased.
    pub stays: Vec<Stay>,
    /// Pages that had it and are not in the folder now: if one comes back, so do the words.
    pub missing: Vec<String>,
    /// Some of its words are too few to be looked for elsewhere.
    pub short: bool,
    /// What is looked for in the other places.
    seek: Words,
    /// What the user said when they told it.
    heard: Vec<String>,
    forgot: Forgot,
    struck: Vec<Struck>,
    refused: Vec<String>,
    cut: Vec<(String, Checked)>,
}

/// Words, and where they are.
#[derive(Clone, PartialEq, Eq)]
pub struct Stay {
    /// The page, or where else.
    pub place: String,
    pub words: String,
}

impl Plan {
    /// Whether a text has what is forgotten, or what the user said when they told it.
    pub(crate) fn are_in(&self, text: &str) -> bool {
        self.seek.are_in(text) || self.heard.iter().any(|heard| text.contains(heard))
    }
}

/// No word of a fact reaches a log (R-79).
impl std::fmt::Debug for Plan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut plan = f.debug_struct("Plan");
        plan.field("fact", &self.forgot.fact)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Stay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stay").finish_non_exhaustive()
    }
}

const LOG: &str = "HyperMe's own log";
const WAITING: &str = "Waiting for your yes";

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
pub fn look<D: Disk>(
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

/// The user's yes. Erases what `plan` shows, if all is still as it was shown; otherwise nothing.
/// Gives the pages that still have the fact: while it is at home on one, it is in Learned and in the
/// log too, and can be forgotten again. There is no undo.
pub fn forget<D: Disk>(
    store: &mut KnowledgeStore<D>,
    waits: &mut IntakeStore,
    plan: &Plan,
    now: Moment<'_>,
) -> Result<Vec<String>, Stop> {
    as_shown(store, waits, plan, now)?;
    erase(store, waits, plan, now)
}

/// Whether it can be done now, and all is as `plan` has it.
fn as_shown<D: Disk>(
    store: &mut KnowledgeStore<D>,
    waits: &mut IntakeStore,
    plan: &Plan,
    now: Moment<'_>,
) -> Result<(), Stop> {
    if !store.writable()? {
        return Err(StoreError::ReadOnly.into());
    }
    if look(store, waits, &plan.forgot.fact, now)? != *plan {
        return Err(Stop::Changed);
    }
    Ok(())
}

/// Erases what `plan` has, which was compared just before.
fn erase<D: Disk>(
    store: &mut KnowledgeStore<D>,
    waits: &mut IntakeStore,
    plan: &Plan,
    now: Moment<'_>,
) -> Result<Vec<String>, Stop> {
    // First: the fact itself is still there, so after a stop here the same card can be made again.
    waits.forget(&plan.refused, &plan.cut)?;
    let change = Change {
        id: now.id(&format!("forget {}", plan.forgot.fact)),
        at: now.at.to_owned(),
        struck: plan.struck.clone(),
        forgot: Some(plan.forgot.clone()),
        ..Change::default()
    };
    match store.forget(&change, &plan.forgot) {
        Ok(done) => Ok(done.left.iter().map(|path| file(path)).collect()),
        Err(StoreError::Unfinished(_)) => Err(Stop::Later),
        Err(other) => Err(other.into()),
    }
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

fn stay(stays: &mut Vec<Stay>, place: &str, lines: Vec<String>) {
    for words in lines {
        let place = place.to_owned();
        let one = Stay { place, words };
        if !stays.contains(&one) {
            stays.push(one);
        }
    }
}

/// A fact's words for the card, a struck one's too.
fn one_line(words: &str) -> String {
    shown(words).trim_matches('~').to_owned()
}

fn broken(_: serde_json::Error) -> Stop {
    StoreError::BrokenLog.into()
}

impl std::convert::From<IntakeError> for Why {
    fn from(error: IntakeError) -> Self {
        match error {
            IntakeError::Folder(error) => error.into(),
            other => Self::Other(other.to_string()),
        }
    }
}
