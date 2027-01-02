//! Forget (spec 12, R-18 and R-19, and `forget.md`): what the card shows, and the erasing of exactly
//! that. This is the knowledge's own part: its folder, its log and what waits. The other places are in
//! [`everywhere`], which is what the app is to call.

pub mod card;
pub mod everywhere;
mod passes;
mod stopped;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use hyperme_core::knowledge::change::{Change, Detail, From, PageEdit, Struck};
use hyperme_core::knowledge::copies::shown;
use hyperme_core::knowledge::fact::Fact;
use hyperme_core::knowledge::forget::{FORGOTTEN, Forgot, Words, same};
use hyperme_core::knowledge::intake::Checked;

use crate::intake_store::{IntakeError, IntakeStore};
use crate::knowledge_store::{Disk, KnowledgeStore, StoreError};
use crate::remembering::{Moment, Why, file};
pub use stopped::Stop;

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
const TEMPORARY: &str = "A temporary file of HyperMe’s that could not be removed";
/// Said of one that waits.
const UNREAD: &str = "One that cannot be read";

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
    /// What a change did to its line.
    fn edit(&mut self, edit: &PageEdit) {
        let lines = edit.edit.from.iter().chain(&edit.edit.to);
        let lines = lines.filter_map(|p| Fact::read(&p.line));
        self.versions.extend(lines);
    }

    /// What it came with.
    fn detail(&mut self, detail: &Detail) {
        if detail.said != FORGOTTEN {
            self.said.push(detail.said.clone());
            if detail.source.is_none() && !detail.said.is_empty() {
                self.heard.push(detail.said.clone());
            }
        }
        self.sources.extend(detail.source.clone());
    }

    fn add(&mut self, other: Self) {
        self.versions.extend(other.versions);
        self.said.extend(other.said);
        self.heard.extend(other.heard);
        self.sources.extend(other.sources);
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
/// had left on its way. An error says why it cannot be done, and which page is in the way. Somebody may
/// be writing in the folder: then it is [`Stop::Changing`], and never a plan of both.
pub fn look<D: Disk>(
    store: &mut KnowledgeStore<D>,
    waits: &mut IntakeStore,
    fact: &str,
    now: Moment<'_>,
) -> Result<Plan, Stop> {
    passes::look(store, waits, fact, now, &mut |_| ())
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
    as_it_was(look(store, waits, &plan.forgot.fact, now), plan)
}

fn as_it_was(now: Result<Plan, Stop>, plan: &Plan) -> Result<(), Stop> {
    match now {
        Ok(now) if now == *plan => Ok(()),
        // The card is gone by now, and a new one says what there is.
        Ok(_) | Err(Stop::Changing) => Err(Stop::Changed),
        Err(other) => Err(other),
    }
}

/// What has the words after a yes, in the folder and in what waits. What is known and what is not are apart: the
/// sheet says neither for the other.
#[derive(Default)]
struct Left {
    has: Vec<Stay>,
    /// Places that nobody could look in.
    may: Vec<String>,
    /// Pages that had the words and have left the folder since: they may come back.
    away: Vec<String>,
}

impl Left {
    fn add(&mut self, stay: &Stay) {
        // Nobody knows what is in these two.
        if stay.place == TEMPORARY || (stay.place == WAITING && stay.words == UNREAD) {
            self.may.push(stay.place.clone());
        } else {
            self.has.push(stay.clone());
        }
    }

    /// Each place once, and what is known first.
    fn settled(mut self) -> Self {
        let mut seen: HashSet<_> = self.has.iter().map(|stay| stay.place.clone()).collect();
        self.may.retain(|place| seen.insert(place.clone()));
        self
    }

    /// As the card said it.
    fn as_said(plan: &Plan) -> Self {
        let mut left = Self::default();
        plan.stays.iter().for_each(|stay| left.add(stay));
        left.settled()
    }
}

/// What stays of what `plan` forgot, after a yes that ended: what waits as the card said it, and the folder as
/// it is now. When that cannot be read, all as the card said it, and the log may have them too.
fn left_by<D: Disk>(store: &KnowledgeStore<D>, plan: &Plan) -> Left {
    let mut left = Left::default();
    match passes::after(store, &plan.seek) {
        Ok(now) => {
            let waits = plan.stays.iter().filter(|stay| stay.place == WAITING);
            waits.chain(&now.stays).for_each(|stay| left.add(stay));
            for name in now.unread {
                // The card saw words there that no Forget takes away.
                let known = plan.stays.iter().filter(|stay| stay.place == name);
                left.has.extend(known.cloned());
                left.may.push(name);
            }
            let home = (!plan.gone).then_some(&plan.page);
            let had = plan.stays.iter().chain(&plan.also_on).map(|s| &s.place);
            let pages = had.filter(|place| ![LOG, WAITING, TEMPORARY].contains(&place.as_str()));
            let away = home.into_iter().chain(pages);
            left.away = away.filter(|p| !now.pages.contains(p)).cloned().collect();
        }
        Err(_) => {
            left = Left::as_said(plan);
            left.may.push(LOG.to_owned());
        }
    }
    left.settled()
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
