//! The Knowledge page (spec 12, `learned.md`): what waits for the user and what each row asks, what was
//! learned, and what a click does. All its rules are here, so that they are tested on any system: the
//! app gives the places and the clock, and draws.
//!
//! Nothing is done to words that were not on the screen (R-111): a click brings [`Seen`], and what the
//! folder says by then is compared with it.

use std::collections::{HashMap, HashSet};

use hyperme_core::knowledge::change::{Change, Detail, From, NewPage, SourceKind};
use hyperme_core::knowledge::copies::shown;
use hyperme_core::knowledge::fact::{Fact, Page as PageOf};
use hyperme_core::knowledge::intake::{Base, Checked, Settled, Why as Waits};
use hyperme_core::knowledge::merge::new_page;
use hyperme_core::knowledge::page::{self, Kind};
use hyperme_core::knowledge::private::is_sensitive;
use hyperme_core::knowledge::telling::{Folder as Told, NotSaved, Stamp, Whose};
use time::OffsetDateTime;

use crate::history::ThreadId;
use crate::intake_store::{Folder, IntakeStore, Was};
use crate::knowledge_store::{Both, Disk, Done, KnowledgeStore, StoreError};
use crate::learned::{self, Row, State};
use crate::learning::{Outcome, Place};
use crate::questions::{App, chat_of, chats, rfc3339};
use crate::reading::{Found, Reading};
pub use crate::remembering::Why;
use crate::remembering::{Moment, commit, file, told_apart, with};

/// All there is to show, as it is now.
#[derive(Default, Clone, PartialEq, Eq)]
pub struct Page {
    /// Why the folder cannot be used: then only [`Self::kept`] is there, since the rest cannot be
    /// said without it. What waits stays (R-113).
    pub closed: Option<String>,
    /// The most important first, then the oldest.
    pub waiting: Vec<Waiting>,
    /// What has the user's yes and is not on its page yet (R-121).
    pub kept: Vec<Waiting>,
    /// Two that do not agree (R-108).
    pub disagree: Vec<[Side; 2]>,
    /// The newest first.
    pub learned: Vec<Learned>,
    /// There is more of [`Self::learned`] than was asked for.
    pub more: bool,
    /// Every page a fact can be of, for "Someone else…".
    pub pages: Vec<Named>,
    /// Pages and waiting facts that cannot be read.
    pub unread: usize,
    /// Pages that are not in the folder, by name.
    pub missing: Vec<String>,
    /// What was forgotten and can still be read somewhere (R-128).
    pub not_gone: Vec<Still>,
}

/// A forgotten fact that is still on a page.
#[derive(Clone, PartialEq, Eq)]
pub struct Still {
    pub fact: String,
    /// The name of the page. `None` when only HyperMe's own log has it.
    pub page: Option<String>,
    /// It is in Learned, so it can be forgotten again. Otherwise the line goes only by hand.
    pub again: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Named {
    pub id: String,
    pub name: String,
    pub kind: Kind,
}

/// What the user saw of a row when they clicked.
#[derive(Clone, PartialEq, Eq)]
pub struct Seen {
    /// The id of the fact.
    pub fact: String,
    pub words: String,
    /// The page it is on or goes to, by id.
    pub page: Option<String>,
    /// The words of the one that a yes ends (R-118).
    pub ends: Option<String>,
    /// The words of the one it does not agree with.
    pub against: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Waiting {
    pub seen: Seen,
    /// The name of its page.
    pub page: Option<String>,
    /// The exact words it comes from.
    pub said: String,
    pub source: From,
    pub asks: Asks,
    pub private: bool,
    /// Somebody else says it of the user.
    pub of_you: bool,
}

/// What a row asks: the first that applies (R-107).
#[derive(Clone, PartialEq, Eq)]
pub enum Asks {
    /// Nobody known has this name. What it can be: a project owes nothing.
    WhoIs {
        name: String,
        kinds: Vec<Kind>,
    },
    /// Whom it is about, when that is not sure: the pages that fit now, each with what tells it apart
    /// and its id.
    Whose {
        title: String,
        pages: Vec<(String, String)>,
    },
    Private,
    OfYou,
    /// Its page could not take it.
    NotYet,
    Shown,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Learned {
    pub row: Row,
    /// Its chat, while it is there.
    pub chat: Option<ThreadId>,
    /// Without its mark it is kept out of what is sent all the same, for its words (AC-89).
    pub stays_out: bool,
}

/// One of two that do not agree.
#[derive(Clone, PartialEq, Eq)]
pub struct Side {
    pub seen: Seen,
    /// The name of its page.
    pub page: String,
    /// Since when it is true, as its line says.
    pub dates: Option<String>,
    pub told: bool,
    /// The exact words it comes from.
    pub said: String,
    pub source: Option<From>,
}

/// The answer to a row that waits.
#[derive(Clone, PartialEq, Eq)]
pub enum Say {
    /// Keep, Keep as private, or Try again.
    Keep,
    /// "Who is Kim Sample?": a new page of this kind.
    Is(Kind),
    /// "Which Alex?": this page.
    Of(String),
    Discard,
}

/// What can be done with a learned fact.
#[derive(Clone, PartialEq, Eq)]
pub enum Do {
    Undo,
    Wrong,
    /// "Not this one", or "Say who": `was` is the page the name led to, `to` the right one.
    Link {
        said: String,
        was: Option<String>,
        to: Option<String>,
    },
    NotPrivate,
}

/// What a click did.
#[derive(Clone, PartialEq, Eq)]
pub struct Did {
    pub what: What,
    /// The number to take it back with (R-120).
    pub undo: Option<u32>,
    /// Pages where a fact may still stand as it was.
    pub left: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Done,
    /// It has the user's yes, and is not on its page yet.
    NotYet,
    /// The answer is taken, and the row asks something else now.
    AsksMore,
    /// The page says it already.
    Known,
    /// The user called these words wrong there.
    Wrong,
    /// A project cannot owe something.
    OwesNothing,
    /// Not as it was shown: nothing was done.
    Changed,
    /// Its chat was deleted, and so it is gone.
    ChatGone,
    /// Whether its chat is there cannot be known now: nothing was done.
    NoHistory,
    /// Its kind of source is not on.
    Off,
}

/// What a wrong click needs to be taken back. In memory, until the page is left or something is
/// forgotten: these are words of the user's (R-120, R-130).
#[derive(Default)]
pub struct Held {
    last: u32,
    all: HashMap<u32, Back>,
    /// The card of Forget, while it is open.
    pub(crate) card: Option<crate::forgetting::card::OnScreen>,
}

enum Back {
    /// An answer about a name: the rows it took out of the list, as they were, the answered one
    /// first; those it changed; the change that made the page; and the one that saved the fact.
    Answer {
        rows: Vec<Was>,
        others: Vec<Was>,
        made: Option<Change>,
        saved: Option<String>,
    },
    Change(String),
    Discard(Was),
}

/// No word of a fact reaches a log (R-79).
macro_rules! no_words {
    ($($name:ident),*) => {$(
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($name)).finish_non_exhaustive()
            }
        }
    )*};
}
no_words!(
    Page, Still, Named, Seen, Waiting, Asks, Learned, Side, Say, Do, Held
);

/// The pages have people's names: only how many (R-79).
impl std::fmt::Debug for Did {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Did")
            .field("what", &self.what)
            .field("undo", &self.undo)
            .field("left", &self.left.len())
            .finish()
    }
}

impl Did {
    fn only(what: What) -> Self {
        Self {
            what,
            undo: None,
            left: Vec::new(),
        }
    }
}

impl Held {
    fn add(&mut self, back: Back) -> u32 {
        let number = self.number();
        self.all.insert(number, back);
        number
    }

    /// The page was left.
    pub fn clear(&mut self) {
        self.all.clear();
        self.card = None;
    }

    /// Something was forgotten: nothing may bring it back (R-130).
    pub(crate) fn drop_undos(&mut self) {
        self.all.clear();
    }

    pub(crate) fn number(&mut self) -> u32 {
        self.last += 1;
        self.last
    }
}

/// The moment and the user's day.
pub(crate) struct Now {
    at: String,
    today: String,
}

impl Now {
    pub(crate) fn of(app: &impl App) -> Self {
        let now = app.now();
        let day = OffsetDateTime::from(now).to_offset(app.offset_at(now));
        Self {
            at: rfc3339(app),
            today: day.date().to_string(),
        }
    }

    pub(crate) fn moment(&self) -> Moment<'_> {
        Moment {
            at: &self.at,
            today: &self.today,
        }
    }
}

/// One turn at the folder. `None` when it was never made.
pub(crate) fn turn<T>(
    app: &impl App,
    work: impl FnOnce(&mut IntakeStore, &mut KnowledgeStore) -> Result<T, Why>,
) -> Result<Option<T>, Why> {
    let Some(home) = app.home() else {
        return Ok(None);
    };
    home.turn(|store, folder| Ok(work(store, folder)))?
        .map(Some)
}

pub(crate) fn not_there() -> Why {
    Why::Other("The knowledge folder is not there".to_owned())
}

/// How many facts wait, for Home's line: from the app's own file, with no look at the folder (R-122).
pub fn count(app: &impl App) -> Result<usize, Why> {
    // Counting makes no file.
    if app.home().is_none_or(|home| !home.waiting.exists()) {
        return Ok(0);
    }
    let all = turn(app, |store, _| {
        Ok(store.waiting()?.len() + store.kept()?.len())
    })?;
    Ok(all.unwrap_or(0))
}

/// What learning cost this month, in dollars. It makes no file either.
pub fn spent_usd(app: &impl App) -> Result<f64, Why> {
    if app.home().is_none_or(|home| !home.waiting.exists()) {
        return Ok(0.0);
    }
    let at = rfc3339(app);
    let spent = turn(app, |store, _| Ok(store.spent(&at)?.0))?;
    #[expect(clippy::cast_precision_loss, reason = "millionths of a dollar")]
    Ok(spent.unwrap_or(0) as f64 / 1_000_000.0)
}

/// What to remember of how a read ended, for [`stopped`]: `None` leaves what is remembered, since that
/// look sent nothing that could show the reason is over.
pub fn worth_keeping(outcome: Outcome) -> Option<Option<Outcome>> {
    match outcome {
        Outcome::Month | Outcome::Day | Outcome::Refused(_) => Some(Some(outcome)),
        Outcome::Read { .. } | Outcome::CutOff => Some(None),
        _ => None,
    }
}

/// All of it, with nothing searched for.
pub fn open(app: &impl App) -> Result<Page, Why> {
    view(app, "", usize::MAX)
}

/// What there is with these words, and of what was learned the newest `limit` (R-106). Puts on its page
/// what a yes had left half done, with learning off too (R-121).
pub fn view(app: &impl App, words: &str, limit: usize) -> Result<Page, Why> {
    let now = Now::of(app);
    let page = turn(app, |store, folder| {
        let read = store
            .finish(folder, &now.at)
            .map_err(Why::from)
            .and_then(|_| {
                // Without History no fact has a link to its chat, and all the rest is as it is.
                let chats = chats(app).unwrap_or_default();
                read(&chats, store, folder, (words, limit))
            });
        // Then only what has a yes can be said: the rest needs the names of the pages.
        read.or_else(|why| {
            let kept = store.kept()?;
            let mut page = Page {
                closed: Some(why.to_string()),
                kept: kept.iter().map(|(id, fact)| bare(id, fact)).collect(),
                ..Page::default()
            };
            search(&mut page, words);
            Ok(page)
        })
    })?;
    Ok(page.unwrap_or_default())
}

fn read<D: Disk>(
    chats: &HashSet<String>,
    store: &IntakeStore,
    folder: &mut KnowledgeStore<D>,
    (words, limit): (&str, usize),
) -> Result<Page, Why> {
    // Before the rows: what it takes out of the log is in none of them.
    let not_gone = folder.not_gone()?;
    let folder = &*folder;
    let mut look = First::look(folder, words)?;
    let found = match look.reading.rows(folder, limit, &look.settled)? {
        Some(found) => found,
        // Somebody wrote in the folder just now: once more, from the start.
        None => {
            look = First::look(folder, words)?;
            let found = look.reading.rows(folder, limit, &look.settled)?;
            found.ok_or(StoreError::BrokenLog)?
        }
    };
    let First {
        mut reading,
        settled,
        missing,
    } = look;
    let Found { rows, listed, more } = found;
    let mut waiting = store.waiting()?;
    // Stable: the oldest first among those that matter as much.
    waiting.sort_by_key(|(_, fact)| std::cmp::Reverse(fact.matters));
    let kept = store.kept()?;
    let unread = store.unreadable()? + reading.folder.unread().len();
    let not_gone = not_gone.into_iter().map(|one| Still {
        again: reading.has(&one.fact),
        fact: one.fact,
        page: one.path.map(|path| file(&path)),
    });
    let not_gone = not_gone.collect();
    // One at a time: the texts of every page where something waits would be held together.
    let mut row = |(id, fact): (String, Checked)| {
        let texts = texts(&reading, &fact);
        reading.with_texts(folder, texts, |base| waits(&id, &fact, base))
    };
    let waiting = waiting.into_iter().map(&mut row).collect();
    let not_yet = |row| Waiting {
        asks: Asks::NotYet,
        ..row
    };
    let kept = kept.into_iter().map(&mut row).map(not_yet).collect();
    let disagree = disagree(folder, &mut reading, &rows, &settled);
    let known = reading.folder.known().iter();
    let known = known.filter(|k| k.kind != Kind::Meeting);
    let mut pages: Vec<_> = known
        .map(|k| Named {
            id: k.id.clone(),
            name: k.name.clone(),
            kind: k.kind,
        })
        .collect();
    pages.sort_by_key(|page| page.name.to_lowercase());
    let mut learned = Vec::with_capacity(listed.len());
    let rows = rows.into_iter().filter(|row| listed.contains(&row.fact));
    learned.extend(rows.map(|row| in_list(row, chats)));
    let mut page = Page {
        closed: None,
        waiting,
        kept,
        disagree,
        learned,
        more,
        pages,
        unread,
        missing,
        not_gone,
    };
    search(&mut page, words);
    Ok(page)
}

/// The first look at the folder, and what the log says of more than one fact.
struct First {
    reading: Reading,
    /// The pairs that the user keeps.
    settled: HashSet<[String; 2]>,
    missing: Vec<String>,
}

impl First {
    fn look<D: Disk>(folder: &KnowledgeStore<D>, words: &str) -> Result<Self, StoreError> {
        let (mut both, mut pages) = (Both::default(), Logged::default());
        let reading = Reading::of(folder, words, |change| {
            both.take(change);
            pages.take(change);
        })?;
        Ok(Self {
            settled: both.settled(),
            missing: pages.missing(&reading),
            reading,
        })
    }
}

/// The pages whose text a waiting fact needs: where it goes, and the ones it may be of.
fn texts(reading: &Reading, fact: &Checked) -> Vec<u32> {
    let home = fact.home.iter();
    let mut all: Vec<u32> = home.flat_map(|home| reading.with_id(home)).collect();
    let asks = reading
        .folder
        .with(&HashSet::new(), &[], |base| asks(fact, base));
    if let Asks::Whose { pages, .. } = asks {
        all.extend(pages.iter().flat_map(|(_, id)| reading.with_id(id)));
    }
    all
}

fn in_list(row: Row, chats: &HashSet<String>) -> Learned {
    let chat = row.source.as_ref();
    let chat = chat.filter(|s| s.kind == SourceKind::Question && chats.contains(&s.id));
    Learned {
        chat: chat.and_then(|s| chat_of(&s.id)),
        stays_out: !row.private && is_sensitive(&row.words),
        row,
    }
}

/// A row that waits, with what the folder says now.
fn waits(id: &str, fact: &Checked, base: &Base<'_>) -> Waiting {
    let (ends, against) = fact.others(base);
    let words = |fact: Option<Fact>| fact.map(|fact| shown(&fact.words));
    let known = base
        .known
        .iter()
        .find(|k| Some(&k.id) == fact.home.as_ref());
    let mut row = bare(id, fact);
    row.page = known.map(|k| k.name.clone());
    row.asks = asks(fact, base);
    row.seen.ends = words(ends);
    row.seen.against = words(against);
    row
}

/// The same without the folder.
fn bare(id: &str, fact: &Checked) -> Waiting {
    Waiting {
        seen: Seen {
            fact: id.to_owned(),
            words: shown(&fact.told.fact.words),
            page: fact.home.clone(),
            ends: None,
            against: None,
        },
        page: None,
        said: fact.quote.clone(),
        source: fact.from.clone(),
        asks: Asks::NotYet,
        private: fact.told.fact.private,
        of_you: fact.waits.contains(&Waits::OfYou),
    }
}

fn asks(fact: &Checked, base: &Base<'_>) -> Asks {
    let has = |why: &Waits| fact.waits.contains(why);
    let new = fact.waits.iter().find_map(|why| match why {
        Waits::New(name) => Some(name),
        _ => None,
    });
    if new.is_some() || has(&Waits::Whom) {
        let (title, pages) = whose(fact, base);
        // A page of that name may be there since.
        if let Some(name) = new.filter(|_| pages.is_empty()) {
            let kinds = [Kind::Person, Kind::Organisation, Kind::Context];
            let kinds = kinds
                .into_iter()
                .filter(|kind| fact.told.fact.may_be_of(*kind));
            return Asks::WhoIs {
                name: name.clone(),
                kinds: kinds.collect(),
            };
        }
        return Asks::Whose { title, pages };
    }
    if has(&Waits::Private) {
        Asks::Private
    } else if has(&Waits::OfYou) {
        Asks::OfYou
    } else if has(&Waits::NoPage) {
        Asks::NotYet
    } else {
        Asks::Shown
    }
}

fn told<'a>(base: &Base<'a>) -> Told<'a> {
    Told {
        pages: base.pages,
        known: base.known,
        files: base.files,
    }
}

/// The question about whom it is, and the pages that fit now.
fn whose(fact: &Checked, base: &Base<'_>) -> (String, Vec<(String, String)>) {
    let folder = told(base);
    let title = match &fact.told.about {
        Some(name) => format!("Which {}?", name.said),
        None => "Whose is this?".to_owned(),
    };
    match folder.whose(&fact.told, &fact.heard()) {
        Whose::Page(page) => (title, told_apart(&[page], folder)),
        Whose::Ask(choices) if choices.owes => (
            "Who owes this?".to_owned(),
            told_apart(&choices.pages, folder),
        ),
        Whose::Ask(choices) => (title, told_apart(&choices.pages, folder)),
    }
}

/// Whether the page the user chose is not whom the words are about: then the name goes in front.
fn is_other(fact: &Checked, page: &str, base: &Base<'_>) -> bool {
    let whose = told(base).whose(&fact.told, &fact.heard());
    let owes = matches!(whose, Whose::Ask(choices) if choices.owes);
    let me = base.known.iter().find(|k| k.kind == Kind::Me);
    owes || me.is_some_and(|me| me.id == page)
}

/// The pages that the log knows, from every change in its order.
#[derive(Default)]
struct Logged {
    /// Where each was last seen, by id.
    seen: HashMap<String, String>,
    /// Those that a merge or an undo took away.
    gone: HashSet<String>,
}

impl Logged {
    fn take(&mut self, change: &Change) {
        let id = |text: &str| page::header(text).ok().map(|header| header.id);
        for new in &change.new_pages {
            if let Some(id) = id(&new.text) {
                self.gone.remove(&id);
                self.seen.insert(id, new.path.clone());
            }
        }
        for edit in &change.edits {
            if self.seen.get(&edit.page) != Some(&edit.path) {
                self.seen.insert(edit.page.clone(), edit.path.clone());
            }
        }
        let gone = change.gone_pages.iter();
        self.gone.extend(gone.filter_map(|gone| id(&gone.text)));
    }

    /// Those that the folder does not have. One that was taken away is not missed, and one that cannot
    /// be read is counted as such.
    fn missing(self, reading: &Reading) -> Vec<String> {
        let (here, unread) = (reading.ids(), reading.folder.unread());
        let missing = self.seen.into_iter().filter(|(id, path)| {
            !here.contains(id.as_str()) && !self.gone.contains(id) && !unread.contains(path)
        });
        let mut names: Vec<_> = missing.map(|(_, path)| file(&path)).collect();
        names.sort();
        names.dedup();
        names
    }
}

/// Those that do not agree and are both current, unless the user keeps both.
fn disagree<D: Disk>(
    folder: &KnowledgeStore<D>,
    reading: &mut Reading,
    rows: &[Row],
    settled: &HashSet<[String; 2]>,
) -> Vec<[Side; 2]> {
    let side = |id: &str, base: &Base<'_>| {
        let row = rows.iter().find(|row| row.fact == id);
        base.pages.iter().find_map(|page| {
            let fact = page.current().into_iter().find(|f| f.id == id)?;
            let name = base.known.iter().find(|k| k.id == page.id);
            Some(Side {
                seen: Seen {
                    fact: id.to_owned(),
                    words: shown(&fact.words),
                    page: Some(page.id.to_owned()),
                    ends: None,
                    against: None,
                },
                page: name.map(|k| k.name.clone()).unwrap_or_default(),
                dates: fact.dates,
                told: fact.told,
                said: row.map(|row| row.said.clone()).unwrap_or_default(),
                source: row.and_then(|row| row.source.clone()),
            })
        })
    };
    let two = |row: &Row| {
        let (other, _) = row.against.as_ref()?;
        let two = pair(&row.fact, other);
        (!settled.contains(&two)).then_some(())?;
        let mut pages = reading.homes(&row.fact);
        pages.extend(reading.homes(other));
        reading.with_texts(folder, pages, |base| {
            Some([side(&row.fact, base)?, side(other, base)?])
        })
    };
    rows.iter().filter_map(two).collect()
}

fn pair(one: &str, other: &str) -> [String; 2] {
    let mut both = [one.to_owned(), other.to_owned()];
    both.sort();
    both
}

/// Whether the source of a fact lets it be kept.
fn may_keep(app: &impl App, from: &From) -> Result<(), What> {
    // By a yes nothing leaves the Mac, so the switch does not matter (R-112). No other kind has an
    // adapter that could be asked yet.
    if from.kind != SourceKind::Question {
        return Err(What::Off);
    }
    match chats(app) {
        Ok(there) if there.contains(&from.id) => Ok(()),
        Ok(_) => Err(What::ChatGone),
        Err(_) => Err(What::NoHistory),
    }
}

/// The answer to one row that waits.
pub fn answer(app: &impl App, held: &mut Held, seen: &Seen, say: &Say) -> Result<Did, Why> {
    let now = Now::of(app);
    let did = turn(app, |store, folder| {
        if *say == Say::Discard {
            return discard(held, store, folder, seen, &now);
        }
        store.finish(folder, &now.at)?;
        let Some(was) = as_seen(store, folder, seen)? else {
            return Ok(Did::only(What::Changed));
        };
        if let Err(what) = may_keep(app, &was.fact.from) {
            if what == What::ChatGone {
                store.refuse(std::slice::from_ref(&was.id))?;
            }
            return Ok(Did::only(what));
        }
        match say {
            Say::Is(kind) => is_new(held, store, folder, was, *kind, &now),
            Say::Of(page) => is_of(held, store, folder, was, page, &now),
            Say::Keep | Say::Discard => {
                // While it is not known whose it is, there is no Keep.
                let asks_whom = |why: &Waits| matches!(why, Waits::New(_) | Waits::Whom);
                let home = was.fact.home.clone();
                let Some(home) = home.filter(|_| !was.fact.waits.iter().any(asks_whom)) else {
                    return Ok(Did::only(What::Changed));
                };
                let mut fact = was.fact;
                fact.accept(&home, false);
                let (what, _) = keep(store, folder, &[(was.id, fact)], &now)?;
                Ok(Did::only(what))
            }
        }
    })?;
    did.ok_or_else(not_there)
}

/// A waiting fact, if it still says what the user saw, and so do the pages.
fn as_seen<D: Disk>(
    store: &IntakeStore,
    folder: &KnowledgeStore<D>,
    seen: &Seen,
) -> Result<Option<Was>, Why> {
    let Some(was) = store.was(&seen.fact)? else {
        return Ok(None);
    };
    let there = Folder::read(folder)?;
    let row = there.with(&HashSet::new(), &[], |base| waits(&was.id, &was.fact, base));
    Ok((row.seen == *seen).then_some(was))
}

/// Saves what waits for nothing, all of it with one yes. What it came to, and the change that saved
/// the first.
fn keep<D: Disk>(
    store: &mut IntakeStore,
    folder: &mut KnowledgeStore<D>,
    facts: &[(String, Checked)],
    now: &Now,
) -> Result<(What, String), Why> {
    let Some((id, first)) = facts.first() else {
        return Ok((What::Done, String::new()));
    };
    let change = format!("keep-{}", now.moment().id(id));
    let saved = format!("{change}-{}", first.from.read);
    store.accept(facts, &change)?;
    // The yes stands whatever becomes of this: it goes on when the page is opened again.
    let done = store.finish(folder, &now.at);
    let mine = |all: &[(String, Checked)]| {
        let is = |id: &String| facts.iter().any(|(fact, _)| fact == id);
        all.iter().any(|(id, _)| is(id))
    };
    let not_yet = done.is_err() || mine(&store.waiting()?) || mine(&store.kept()?);
    let what = if not_yet { What::NotYet } else { What::Done };
    Ok((what, saved))
}

/// Keep all: of what was on the screen, the rows that only wait to be shown and do nothing else
/// (R-118). How many got the yes.
pub fn keep_all(app: &impl App, all: &[Seen]) -> Result<usize, Why> {
    let now = Now::of(app);
    let kept = turn(app, |store, folder| {
        store.finish(folder, &now.at)?;
        let there = Folder::read(folder)?;
        let mut yes = Vec::new();
        for seen in all {
            let Some(was) = store.was(&seen.fact)? else {
                continue;
            };
            let row = there.with(&HashSet::new(), &[], |base| waits(&was.id, &was.fact, base));
            let alone = seen.ends.is_none() && seen.against.is_none();
            let plain = row.asks == Asks::Shown && !row.private && alone;
            if row.seen != *seen || !plain || may_keep(app, &was.fact.from).is_err() {
                continue;
            }
            if let Some(home) = was.fact.home.clone() {
                let mut fact = was.fact;
                fact.accept(&home, false);
                yes.push((was.id, fact));
            }
        }
        keep(store, folder, &yes, &now)?;
        Ok(yes.len())
    })?;
    kept.ok_or_else(not_there)
}

/// "Who is Kim Sample?": makes the page, saves the row that was answered, and gives the page to the
/// others that waited for that new name. Those go on waiting (R-119).
fn is_new<D: Disk>(
    held: &mut Held,
    store: &mut IntakeStore,
    folder: &mut KnowledgeStore<D>,
    was: Was,
    kind: Kind,
    now: &Now,
) -> Result<Did, Why> {
    let asked = Folder::read(folder)?.with(&HashSet::new(), &[], |base| {
        let Asks::WhoIs { name, kinds } = asks(&was.fact, base) else {
            return None;
        };
        let id = now.moment().id(&format!("page {name}"));
        let page = new_page(&id, kind, &name, None, base.files);
        Some((name, id, kinds.contains(&kind), page))
    });
    let Some((name, id, may, page)) = asked else {
        return Ok(Did::only(What::Changed));
    };
    if !may {
        return Ok(Did::only(What::OwesNothing));
    }
    let made = Change {
        id: now.moment().id(&format!("new page {id}")),
        at: now.at.clone(),
        new_pages: vec![page.map_err(NotSaved::New)?],
        ..Change::default()
    };
    // First: after a stop here the page is there, and the row asks again.
    folder.commit(&made)?;

    let there = Folder::read(folder)?;
    let struck = folder.struck()?;
    let (mut rows, mut others) = (vec![was.clone()], Vec::new());
    for (other, mut fact) in store.waiting()? {
        if other == was.id || !fact.waits_for(&name) {
            continue;
        }
        let before = store.was(&other)?;
        match there.with(&struck, &[], |base| fact.is_of(&id, false, base)) {
            Settled::Known | Settled::Wrong => {
                rows.extend(before);
                store.refuse(&[other])?;
            }
            Settled::Good | Settled::OwesNothing => {
                others.extend(before);
                // The yes was to the other row.
                if fact.waits.is_empty() {
                    fact.waits.push(Waits::ShowFirst);
                }
                store.accept(&[(other, fact)], "")?;
            }
        }
    }
    let (did, saved) = settle(store, folder, &was, (&id, false), now)?;
    let undo = held.add(Back::Answer {
        rows,
        others,
        made: Some(made),
        saved,
    });
    Ok(Did {
        undo: Some(undo),
        ..did
    })
}

/// "Which Alex?" and "Whose is this?": this row alone.
fn is_of<D: Disk>(
    held: &mut Held,
    store: &mut IntakeStore,
    folder: &mut KnowledgeStore<D>,
    was: Was,
    page: &str,
    now: &Now,
) -> Result<Did, Why> {
    let other = Folder::read(folder)?.with(&HashSet::new(), &[], |base| {
        let there = base.known.iter().any(|k| k.id == page);
        let asked = matches!(
            asks(&was.fact, base),
            Asks::Whose { .. } | Asks::WhoIs { .. }
        );
        (there && asked).then(|| is_other(&was.fact, page, base))
    });
    let Some(other) = other else {
        return Ok(Did::only(What::Changed));
    };
    let (did, saved) = settle(store, folder, &was, (page, other), now)?;
    if did.what == What::OwesNothing {
        return Ok(did);
    }
    let undo = held.add(Back::Answer {
        rows: vec![was],
        others: Vec::new(),
        made: None,
        saved,
    });
    Ok(Did {
        undo: Some(undo),
        ..did
    })
}

/// Checks the answered row on its page and saves it, unless it may be private: then it asks that.
/// Gives the change that saved it too.
fn settle<D: Disk>(
    store: &mut IntakeStore,
    folder: &mut KnowledgeStore<D>,
    was: &Was,
    (page, other): (&str, bool),
    now: &Now,
) -> Result<(Did, Option<String>), Why> {
    let struck = folder.struck()?;
    let mut fact = was.fact.clone();
    let settled = Folder::read(folder)?.with(&struck, &[], |base| fact.is_of(page, other, base));
    let what = match settled {
        Settled::OwesNothing => What::OwesNothing,
        Settled::Known => What::Known,
        Settled::Wrong => What::Wrong,
        Settled::Good if fact.waits.contains(&Waits::Private) => What::AsksMore,
        Settled::Good => {
            // They chose the page with the words before them: that is the yes.
            fact.accept(page, false);
            let (what, saved) = keep(store, folder, &[(was.id.clone(), fact)], now)?;
            return Ok((Did::only(what), Some(saved)));
        }
    };
    match what {
        What::Known | What::Wrong => store.refuse(std::slice::from_ref(&was.id))?,
        What::AsksMore => store.accept(&[(was.id.clone(), fact)], "")?,
        _ => {}
    }
    Ok((Did::only(what), None))
}

fn discard<D: Disk>(
    held: &mut Held,
    store: &mut IntakeStore,
    folder: &mut KnowledgeStore<D>,
    seen: &Seen,
    now: &Now,
) -> Result<Did, Why> {
    // What a stop left on its way is on its page after this, and is not discarded any more. With no
    // folder that cannot be known, and the user's no is taken all the same (R-121).
    let was = match store.finish(folder, &now.at) {
        Ok(_) => as_seen(store, folder, seen)?,
        Err(why) => {
            let was = store.was(&seen.fact)?;
            let was = was.filter(|was| bare(&was.id, &was.fact).seen.words == seen.words);
            // In the folder's log it is on its way to a page already, and goes on whatever is said here.
            let change = was.as_ref().and_then(|was| was.change.as_ref());
            if change.is_some_and(|change| matches!(folder.change(change), Ok(Some(_)))) {
                return Err(why.into());
            }
            was
        }
    };
    let Some(was) = was else {
        return Ok(Did::only(What::Changed));
    };
    store.discard(&was)?;
    Ok(Did {
        undo: Some(held.add(Back::Discard(was))),
        ..Did::only(What::Done)
    })
}

/// What the user does with a learned fact.
pub fn act(app: &impl App, held: &mut Held, seen: &Seen, act: &Do) -> Result<Did, Why> {
    let now = Now::of(app);
    let did = turn(app, |store, folder| {
        store.finish(folder, &now.at)?;
        let same = |row: &Row| {
            row.fact == seen.fact
                && row.state == State::Current
                && row.words == seen.words
                && seen.page.as_ref() == Some(&row.page.1)
        };
        let row = learned::one(folder, &seen.fact)?.filter(same);
        let Some(row) = &row else {
            return Ok(Did::only(What::Changed));
        };
        let moment = now.moment();
        let (change, left) = match act {
            Do::Undo => {
                let left = learned::undo(folder, row, moment)?;
                return Ok(Did {
                    left,
                    ..Did::only(What::Done)
                });
            }
            Do::Wrong => learned::wrong(folder, row, moment)?,
            Do::Link { said, was, to } => {
                learned::relink(folder, row, said, was.as_deref(), to.as_deref(), moment)?
            }
            Do::NotPrivate => learned::not_private(folder, row, moment)?,
        };
        Ok(Did {
            what: What::Done,
            undo: Some(held.add(Back::Change(change))),
            left,
        })
    })?;
    did.ok_or_else(not_there)
}

/// Two that do not agree: this one is right, and the other goes to History as replaced (R-108).
pub fn is_right(app: &impl App, held: &mut Held, right: &Seen, other: &Seen) -> Result<Did, Why> {
    choose(app, held, right, other, |folder, now, (page, old)| {
        let id = now.id(&format!("right {}", right.fact));
        let stamp = Stamp {
            change: &id,
            at: now.at,
            today: now.today,
        };
        let mut change = folder.ends(old, page, stamp)?;
        // Which fact ended it: the two are taken back together (R-14).
        change.details.push(Detail {
            fact: right.fact.clone(),
            against: Some(other.fact.clone()),
            ..Detail::default()
        });
        Some(change)
    })
}

/// Keep both: the two are not asked about again.
pub fn both(app: &impl App, held: &mut Held, one: &Seen, other: &Seen) -> Result<Did, Why> {
    choose(app, held, one, other, |_, now, _| {
        Some(Change {
            id: now.id(&format!("both {} {}", one.fact, other.fact)),
            at: now.at.to_owned(),
            both: Some(pair(&one.fact, &other.fact)),
            ..Change::default()
        })
    })
}

fn choose(
    app: &impl App,
    held: &mut Held,
    one: &Seen,
    other: &Seen,
    make: impl FnOnce(Told<'_>, Moment<'_>, (&str, &Fact)) -> Option<Change>,
) -> Result<Did, Why> {
    let now = Now::of(app);
    let did = turn(app, |store, folder| {
        store.finish(folder, &now.at)?;
        let change = with(folder, |there| {
            let find = |seen: &Seen| {
                let is = |page: &&PageOf<'_>| seen.page.as_deref() == Some(page.id);
                let page = there.pages.iter().find(is)?;
                let fact = page.current().into_iter().find(|f| f.id == seen.fact)?;
                (shown(&fact.words) == seen.words).then_some((page.id, fact))
            };
            find(one)?;
            let (page, old) = find(other)?;
            make(there, now.moment(), (page, &old))
        })?;
        let Some(change) = change else {
            return Ok(Did::only(What::Changed));
        };
        let (left, _) = commit(folder, &change)?;
        Ok(Did {
            what: What::Done,
            undo: Some(held.add(Back::Change(change.id))),
            left,
        })
    })?;
    did.ok_or_else(not_there)
}

/// Takes a click back (R-120).
pub fn take_back(app: &impl App, held: &mut Held, undo: u32) -> Result<Did, Why> {
    let now = Now::of(app);
    let Some(back) = held.all.remove(&undo) else {
        return Ok(Did::only(What::Changed));
    };
    let done = turn(app, |store, folder| match &back {
        Back::Change(change) => {
            store.finish(folder, &now.at)?;
            let id = now.moment().id(&format!("undo {change}"));
            let left = undone(folder.undo(change, &id, &now.at))?;
            Ok(Did {
                left,
                ..Did::only(What::Done)
            })
        }
        Back::Discard(was) => match may_keep(app, &was.fact.from) {
            Ok(()) => {
                store.not_discarded(was)?;
                Ok(Did::only(What::Done))
            }
            // Nothing that came from a deleted chat comes back (R-90).
            Err(what) => Ok(Did::only(what)),
        },
        Back::Answer {
            rows,
            others,
            made,
            saved,
        } => {
            let answer = (made.as_ref(), saved.as_deref());
            unanswer(app, store, folder, (rows, others), answer, &now)
        }
    });
    let did = done.and_then(|did| did.ok_or_else(not_there));
    // Not done, or not on every page: it can be pressed again.
    let again = match &did {
        Ok(did) => did.what == What::NoHistory || !did.left.is_empty(),
        Err(_) => true,
    };
    if again {
        held.all.insert(undo, back);
    }
    did
}

fn unanswer<D: Disk>(
    app: &impl App,
    store: &mut IntakeStore,
    folder: &mut KnowledgeStore<D>,
    (rows, others): (&[Was], &[Was]),
    (made, saved): (Option<&Change>, Option<&str>),
    now: &Now,
) -> Result<Did, Why> {
    let Some(first) = rows.first() else {
        return Ok(Did::only(What::Changed));
    };
    // Asked before anything is taken back. What came from a deleted chat does not wait again (R-90).
    let there = match may_keep(app, &first.fact.from) {
        Ok(()) => true,
        Err(What::ChatGone) => false,
        Err(what) => return Ok(Did::only(what)),
    };
    store.finish(folder, &now.at)?;
    // This answer did not save it and a later yes did: that one is taken back on the learned fact.
    if saved.is_none() && Folder::read(folder)?.has(&first.id) {
        return Ok(Did::only(What::Changed));
    }
    // Back in the list first, so that a stop in between leaves it twice and not nowhere.
    if there {
        store.put_back(std::slice::from_ref(first), true)?;
    }
    if let Some(change) = saved
        && Folder::read(folder)?.has(&first.id)
    {
        let id = now.moment().id(&format!("undo {}", first.id));
        let left = undone(folder.undo_fact(change, &first.id, &id, &now.at));
        // Still on its page: then it does not wait.
        if !matches!(&left, Ok(left) if left.is_empty()) {
            store.refuse(std::slice::from_ref(&first.id))?;
            return Ok(Did {
                left: left?,
                ..Did::only(What::Done)
            });
        }
    }
    let chat = |was: &&Was| may_keep(app, &was.fact.from) != Err(What::ChatGone);
    let gone: Vec<_> = rows[1..].iter().filter(chat).cloned().collect();
    store.put_back(&gone, true)?;
    // One of these that is gone meanwhile got a yes or a no of its own, or its chat was deleted.
    store.put_back(others, false)?;
    if let Some(made) = made {
        remove_page(store, folder, made, now)?;
    }
    Ok(Did::only(if there { What::Done } else { What::ChatGone }))
}

/// Takes away a page that an answer made, if nothing but its name is on it, nothing leads there and
/// nothing is to go there.
fn remove_page<D: Disk>(
    store: &IntakeStore,
    folder: &mut KnowledgeStore<D>,
    made: &Change,
    now: &Now,
) -> Result<(), Why> {
    let Some(new) = made.new_pages.first() else {
        return Ok(());
    };
    let Ok(header) = page::header(&new.text) else {
        return Ok(());
    };
    let id = header.id;
    let there = Folder::read(folder)?;
    let gone = there.with(&HashSet::new(), &[], |base| {
        let page = base.pages.iter().find(|p| p.id == id)?;
        let leads = |p: &PageOf<'_>| {
            let all = page::facts(p.text).into_iter();
            let mut facts = all.filter_map(|(_, placed)| Fact::read(&placed.line));
            facts.any(|f| base.files.leads(&f.words).iter().any(|(_, to)| *to == id))
        };
        let goes = page::same_but_headings(page.text, &new.text) && !base.pages.iter().any(leads);
        goes.then(|| NewPage {
            path: page.path.to_owned(),
            text: page.text.to_owned(),
        })
    });
    let goes_there = |(_, fact): &(String, Checked)| fact.home.as_ref() == Some(&id);
    let used = store.waiting()?.iter().any(goes_there) || store.kept()?.iter().any(goes_there);
    let Some(gone) = gone.filter(|_| !used) else {
        return Ok(());
    };
    let change = Change {
        id: now.moment().id(&format!("no page {id}")),
        at: now.at.clone(),
        gone_pages: vec![gone],
        ..Change::default()
    };
    commit(folder, &change).map(|_| ())
}

/// The pages an undo could not be written to.
fn undone(done: Result<Option<Done>, StoreError>) -> Result<Vec<String>, Why> {
    match done {
        Ok(Some(done)) => Ok(done.left.iter().map(|path| file(path)).collect()),
        Ok(None) => Err(Why::Other(
            "This is not there any more as it was shown".to_owned(),
        )),
        Err(StoreError::Unfinished(_)) => {
            Err(Why::Other("Not finished: press Undo again".to_owned()))
        }
        Err(other) => Err(other.into()),
    }
}

/// Why learning stopped by itself, for the settings (R-117).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// This month's limit is reached: it goes on with the next month.
    Month,
    /// Today's reads are used up: it goes on tomorrow.
    Day,
    /// The provider refused the key, or its own limit is reached.
    Refused,
}

/// From how the last read ended, and when. Both moments in RFC 3339 and UTC, as what was spent is.
pub fn stopped(last: Outcome, at: &str, now: &str) -> Option<Stopped> {
    let same = |form: &str| at.get(..form.len()) == now.get(..form.len());
    match last {
        Outcome::Month => same("2026-12").then_some(Stopped::Month),
        Outcome::Day => same("2026-12-28").then_some(Stopped::Day),
        Outcome::Refused(_) => Some(Stopped::Refused),
        _ => None,
    }
}

/// Leaves the rows that have these words, in the fact, its page's name or the words it comes from
/// (R-106).
fn search(page: &mut Page, words: &str) {
    let words = words.trim().to_lowercase();
    let has = |all: &[&str]| all.iter().any(|text| text.to_lowercase().contains(&words));
    let waits = |row: &Waiting| {
        let page = row.page.as_deref().unwrap_or_default();
        let name: &str = match &row.asks {
            Asks::WhoIs { name, .. } => name,
            _ => "",
        };
        has(&[&row.seen.words, page, name, &row.said])
    };
    page.waiting.retain(waits);
    page.kept.retain(waits);
    let side = |side: &Side| has(&[&side.seen.words, &side.page]);
    page.disagree.retain(|two| two.iter().any(side));
    page.learned
        .retain(|l| has(&[&l.row.words, &l.row.page.0, &l.row.said]));
}

#[cfg(test)]
mod before;
#[cfg(test)]
mod tests;
