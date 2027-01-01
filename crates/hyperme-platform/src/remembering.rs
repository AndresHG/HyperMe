//! "Hyper, remember …" on the disk (spec 12, R-13, R-14 and R-24 to R-26): opens the folder, saves
//! what was told or says what to ask, and takes it back. The words of its card are here too, so that
//! all but the drawing is tested on any system. Nothing is kept between two calls: each one reads the
//! folder as it is, since the user may edit it at any time.

use std::io::ErrorKind;
use std::path::Path;

use hyperme_core::knowledge::change::{Change, Detail, NewPage};
use hyperme_core::knowledge::copies::shown;
use hyperme_core::knowledge::fact::{Fact, fingerprint};
use hyperme_core::knowledge::merge::NoPage;
use hyperme_core::knowledge::page::Kind;
use hyperme_core::knowledge::remember::Told;
use hyperme_core::knowledge::telling::{Choices, Folder, NotSaved, Saved, Stamp, To, Whose};
use hyperme_core::knowledge::who::Known;
use hyperme_core::safe_write;

use crate::intake_store;
use crate::knowledge_store::{Disk, KnowledgeStore, ME, StoreError};

/// What the private mark does (R-81).
pub const PRIVATE: &str = "Private: not used in drafts or summaries";

/// The id of the one change that makes the user's own page.
const OWN_PAGE: &str = "own-page";

/// Now, from the caller.
#[derive(Debug, Clone, Copy)]
pub struct Moment<'a> {
    /// RFC 3339, with all the digits the clock has: the ids of what is saved come from it.
    pub at: &'a str,
    /// The user's day: 2026-12-24.
    pub today: &'a str,
}

impl Moment<'_> {
    /// An id for `what`, as a fact's line can hold it.
    pub(crate) fn id(&self, what: &str) -> String {
        fingerprint(&format!("{} {what}", self.at))[..10].to_owned()
    }
}

/// What a told fact comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Saved(Shown),
    /// Nothing is saved until the user chooses (R-25).
    Ask(Asked),
}

/// What the card shows of a fact that was saved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shown {
    /// The id of the fact.
    pub fact: String,
    pub words: String,
    /// The name of its page, and its id.
    pub page: (String, String),
    pub private: bool,
    /// The facts it may replace: one key ends one (R-13).
    pub may_replace: Vec<Fact>,
    /// The words of the one it replaced.
    pub replaced: Option<String>,
    /// The other pages its line could not be written to.
    pub left: Vec<String>,
    /// It is in the log, and gets to its page when the folder is opened the next time.
    pub later: bool,
    /// The changes to take back, in the order they were made.
    pub changes: Vec<String>,
}

impl Shown {
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![self.words.clone(), format!("On: {}", self.page.0)];
        lines.extend(self.private.then(|| PRIVATE.to_owned()));
        let replaced = self.replaced.as_ref();
        lines.extend(replaced.map(|words| format!("Replaced: {words}")));
        lines.extend(
            self.later
                .then(|| "Saved, but not on its page yet".to_owned()),
        );
        let left = (!self.left.is_empty()).then(|| self.left.join(", "));
        lines.extend(left.map(|left| format!("Could not be written on: {left}")));
        lines
    }

    pub fn options(&self) -> Vec<String> {
        let old = self.may_replace.iter();
        old.map(|old| format!("Replaces: {}", shown(&old.words)))
            .collect()
    }
}

/// What the card asks: whose the fact is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub title: String,
    /// What each key says and does.
    pub options: Vec<(String, Pick)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    Page(To),
    /// A new page: the card asks next what it is ([`Asked::what_is`]).
    New(String),
}

impl Asked {
    fn whose(choices: Choices, folder: Folder<'_>) -> Self {
        let to = |id: String| {
            Pick::Page(if choices.owes {
                To::Another(id)
            } else {
                To::Page(id)
            })
        };
        let pages = told_apart(&choices.pages, folder).into_iter();
        let mut options: Vec<_> = pages.map(|(label, id)| (label, to(id))).collect();
        options.extend(
            choices
                .new
                .map(|name| (format!("New page: {name}"), Pick::New(name))),
        );
        let me = folder.known.iter().find(|k| k.kind == Kind::Me);
        options.extend(me.map(|me| {
            let to = Pick::Page(To::Another(me.id.clone()));
            ("Keep it on my own page".to_owned(), to)
        }));
        let title = match (choices.owes, choices.said) {
            (true, _) => "Who owes this?".to_owned(),
            (false, Some(said)) => format!("Who or what is “{said}”?"),
            (false, None) => "Whose is this?".to_owned(),
        };
        Self { title, options }
    }

    /// What the new page is for. A project owes nothing, so a commitment is not offered one.
    pub fn what_is(name: &str, told: &Told, now: Moment<'_>) -> Self {
        let kinds = [Kind::Person, Kind::Organisation, Kind::Context];
        let kinds = kinds.into_iter().filter(|kind| told.fact.may_be_of(*kind));
        let option = |kind| {
            let label = match kind {
                Kind::Person => "A person",
                Kind::Organisation => "A company",
                _ => "A project or topic",
            };
            let id = now.id(&format!("page {name}"));
            (label.to_owned(), Pick::Page(To::New { id, kind }))
        };
        Self {
            title: format!("What is “{name}”?"),
            options: kinds.map(option).collect(),
        }
    }

    pub fn labels(&self) -> Vec<String> {
        self.options
            .iter()
            .map(|(label, _)| label.clone())
            .collect()
    }
}

/// What a choice of pages says, with the id of each. Two of one name are told apart by what was last
/// known of each, never by the number of their files (R-22), and never by something private.
pub(crate) fn told_apart(pages: &[String], folder: Folder<'_>) -> Vec<(String, String)> {
    let of = |id: &String| folder.known.iter().find(|k| k.id == *id);
    let pages: Vec<_> = pages.iter().filter_map(of).collect();
    let label = |page: &Known| {
        let same = |other: &&&Known| other.name == page.name && other.kind == page.kind;
        if pages.iter().filter(same).count() < 2 {
            return format!("{} · {}", page.name, kind_name(page.kind));
        }
        let text = folder.pages.iter().find(|p| p.id == page.id);
        let facts = text.map(|p| p.current()).unwrap_or_default();
        let last = facts.iter().rev().find(|fact| !fact.private);
        let last = last.map(|fact| shown(&fact.words));
        let last = last.as_deref().unwrap_or("nothing to tell them by yet");
        format!("{} · {}", page.name, short(last))
    };
    let all = pages.iter().map(|page| (label(page), page.id.clone()));
    all.collect()
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Person => "person",
        Kind::Organisation => "company",
        Kind::Context => "project",
        Kind::Meeting => "meeting",
        Kind::Me => "you",
    }
}

/// Why nothing was done, in words for the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// The user changed that line or page since.
    Edited,
    /// What was asked is in the log and is finished when the folder is next opened.
    Unfinished,
    Other(String),
}

impl std::fmt::Display for Why {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Edited => write!(f, "Edited since: your words stay as they are"),
            Self::Unfinished => write!(f, "Not finished: press Undo again on the Commands page"),
            Self::Other(why) => write!(f, "{why}"),
        }
    }
}

impl From<StoreError> for Why {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::ChangedMeanwhile(_) => Self::Edited,
            other => Self::Other(other.to_string()),
        }
    }
}

impl From<NotSaved> for Why {
    fn from(not: NotSaved) -> Self {
        Self::Other(match not {
            NotSaved::NoPage => "That page is not there any more, or cannot be read".to_owned(),
            NotSaved::OwesNothing => "A project cannot owe something".to_owned(),
            NotSaved::New(NoPage::Name) => "No page can have that name".to_owned(),
            NotSaved::New(NoPage::Unread(path)) => {
                format!("{path} cannot be read, and may be the one of that name")
            }
        })
    }
}

/// Opens the folder, and makes it the first time only: `mac`, a file of the app's own, holds the
/// name this Mac writes under, so when it is there and the folder is not, the folder is gone (R-7).
/// The user's own page likewise: once it was made, one that is missing stays so. A change that a
/// stop cut short is finished (R-3).
pub fn open(root: &Path, mac: &Path, now: Moment<'_>) -> Result<KnowledgeStore, Why> {
    let disk = |error| Why::from(StoreError::Disk(error));
    let mut store = match std::fs::read_to_string(mac) {
        Ok(name) => KnowledgeStore::new(root, name.trim()),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let name = now.id("mac");
            let mut store = KnowledgeStore::new(root, &name);
            store.create()?;
            safe_write::replace(mac, name.as_bytes()).map_err(disk)?;
            store
        }
        Err(e) => return Err(disk(e)),
    };
    store.recover()?;
    if !store.pages()?.iter().any(|path| path == ME) && store.change(OWN_PAGE)?.is_none() {
        let made = store.commit(&Change {
            id: OWN_PAGE.to_owned(),
            at: now.at.to_owned(),
            new_pages: vec![NewPage {
                path: ME.to_owned(),
                text: "---\nid: me\ntype: me\n---\n# Me\n".to_owned(),
            }],
            ..Change::default()
        });
        // The user gave their page another name or place: then there is no choice of it, no more.
        if !matches!(made, Err(StoreError::IdTaken(_))) {
            made?;
        }
    }
    Ok(store)
}

/// Saves the fact, or says what to ask. `heard` is what the user said.
pub fn tell<D: Disk>(
    store: &mut KnowledgeStore<D>,
    told: &Told,
    heard: &str,
    now: Moment<'_>,
) -> Result<Answer, Why> {
    let whose = with(store, |folder| match folder.whose(told, heard) {
        Whose::Page(page) => Ok(To::Page(page)),
        Whose::Ask(choices) => Err(Asked::whose(choices, folder)),
    })?;
    match whose {
        Ok(to) => save(store, told, heard, &to, now).map(Answer::Saved),
        Err(asked) if asked.options.is_empty() => Err(Why::Other(
            "Your own page is not in the folder, and no other name was said".to_owned(),
        )),
        Err(asked) => Ok(Answer::Ask(asked)),
    }
}

/// Saves what the user said in their own words, with no model (R-136), or says what to ask. The fact
/// goes back with it, for the answer.
pub fn tell_own_words<D: Disk>(
    store: &mut KnowledgeStore<D>,
    mut told: Told,
    heard: &str,
    now: Moment<'_>,
) -> Result<(Told, Answer), Why> {
    let asked = with(store, |folder| match folder.named(&told, heard) {
        Ok(name) => {
            told.about = Some(name);
            None
        }
        Err(choices) => Some(Asked::whose(choices, folder)),
    })?;
    let answer = match asked {
        Some(asked) if !asked.options.is_empty() => Answer::Ask(asked),
        _ => tell(store, &told, heard, now)?,
    };
    Ok((told, answer))
}

/// Saves the fact where the user chose.
pub fn save<D: Disk>(
    store: &mut KnowledgeStore<D>,
    told: &Told,
    heard: &str,
    to: &To,
    now: Moment<'_>,
) -> Result<Shown, Why> {
    let (change, fact) = (now.id("change"), now.id("fact"));
    let stamp = Stamp {
        change: &change,
        at: now.at,
        today: now.today,
    };
    let (saved, name) = with(store, |folder| {
        let saved = folder.save(told, heard, to, &fact, stamp)?;
        let known = folder.known.iter().find(|k| k.id == saved.page);
        let made = saved.change.new_pages.first();
        let name = known.map(|k| match k.kind {
            Kind::Me => "your own page".to_owned(),
            _ => k.name.clone(),
        });
        let name = name.or_else(|| made.map(|page| file(&page.path)));
        Ok::<_, NotSaved>((saved, name.unwrap_or_default()))
    })??;
    let Saved {
        change,
        fact,
        page,
        may_replace,
    } = saved;
    let (left, later) = commit(store, &change)?;
    Ok(Shown {
        words: shown(&fact.words),
        fact: fact.id,
        page: (name, page),
        private: fact.private,
        may_replace,
        replaced: None,
        left,
        later,
        changes: vec![change.id],
    })
}

/// The user's key on "Replaces: …": the old fact goes to History (R-13).
pub fn replace<D: Disk>(
    store: &mut KnowledgeStore<D>,
    mut shown: Shown,
    old: usize,
    now: Moment<'_>,
) -> Result<Shown, Why> {
    let old = shown.may_replace.get(old).cloned().ok_or(Why::Edited)?;
    let id = now.id("replaced");
    let stamp = Stamp {
        change: &id,
        at: now.at,
        today: now.today,
    };
    let change = with(store, |folder| folder.ends(&old, &shown.page.1, stamp))?;
    let mut change = change.ok_or(Why::Edited)?;
    // Which fact ended it: Learned takes the two back together (R-14).
    change.details.push(Detail {
        fact: shown.fact.clone(),
        against: Some(old.id.clone()),
        ..Detail::default()
    });
    let (left, later) = commit(store, &change)?;
    shown.may_replace.clear();
    shown.replaced = Some(hyperme_core::knowledge::copies::shown(&old.words));
    shown.left.extend(left);
    shown.left.dedup();
    shown.later |= later;
    shown.changes.push(id);
    Ok(shown)
}

/// Takes the changes back, the last one first (R-14), and gives the pages where the fact may still
/// be. What was taken back already stays so: a call that a stop cut short can be made again.
pub fn undo<D: Disk>(
    store: &mut KnowledgeStore<D>,
    changes: &[String],
    now: Moment<'_>,
) -> Result<Vec<String>, Why> {
    let mut left = Vec::new();
    for change in changes.iter().rev() {
        let gone = || Why::Other("The knowledge log does not have this change".to_owned());
        let id = now.id(&format!("undo {change}"));
        let done = match store.undo(change, &id, now.at) {
            Err(StoreError::Unfinished(_)) => return Err(Why::Unfinished),
            done => done?.ok_or_else(gone)?,
        };
        left.extend(done.left.iter().map(|path| file(path)));
    }
    left.sort();
    left.dedup();
    Ok(left)
}

/// [`undo`] of a fact that becomes a to-do (R-136). An error means that it is still there. One taken
/// back, or that will be, is not: then what may be left of it is said, or `None`.
pub fn give_up<D: Disk>(
    store: &mut KnowledgeStore<D>,
    changes: &[String],
    now: Moment<'_>,
) -> Result<Option<String>, Why> {
    match undo(store, changes, now) {
        Ok(left) if left.is_empty() => Ok(None),
        Ok(left) => Ok(Some(may_still_be_on(&left))),
        Err(Why::Unfinished) => Ok(Some("The fact may still be in Knowledge".to_owned())),
        Err(why) => Err(why),
    }
}

/// What is said of the pages [`undo`] gives.
pub fn may_still_be_on(left: &[String]) -> String {
    format!("The fact may still be on: {}", left.join(", "))
}

/// Makes the change, and says which pages it could not be written to and whether it waits in the log.
pub(crate) fn commit<D: Disk>(
    store: &mut KnowledgeStore<D>,
    change: &Change,
) -> Result<(Vec<String>, bool), Why> {
    match store.commit(change) {
        Ok(done) => Ok((done.left.iter().map(|path| file(path)).collect(), false)),
        Err(StoreError::Unfinished(_)) => Ok((Vec::new(), true)),
        Err(other) => Err(other.into()),
    }
}

pub(crate) fn with<D: Disk, T>(
    store: &KnowledgeStore<D>,
    with: impl FnOnce(Folder<'_>) -> T,
) -> Result<T, Why> {
    let read = intake_store::Folder::read(store)?;
    Ok(read.with(&std::collections::HashSet::new(), &[], |base| {
        with(Folder {
            pages: base.pages,
            known: base.known,
            files: base.files,
        })
    }))
}

/// As much of a fact as an option of a card has room for.
fn short(words: &str) -> String {
    const ROOM: usize = 48;
    if words.chars().count() <= ROOM {
        return words.to_owned();
    }
    let cut: String = words.chars().take(ROOM).collect();
    format!("{}…", cut.trim_end())
}

/// A page's name as its file has it.
pub(crate) fn file(path: &str) -> String {
    let file = Path::new(path).file_stem().unwrap_or_default();
    file.to_string_lossy().into_owned()
}
