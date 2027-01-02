//! The card of Forget (spec 12, `forget.md`, section 7): what it says, in its order, and what is true
//! after the yes. The page draws it, and sends back its number and which boxes were ticked: no words and
//! no ids of its own (R-126).

use std::collections::BTreeSet;

use hyperme_core::knowledge::change::SourceKind;
use hyperme_core::schedule::Zone;
use time::{OffsetDateTime, UtcDateTime};

use super::everywhere::{self, Found, Item, Open, Shown};
use super::stopped::Stop;
use super::{LOG, Left, Plan, TEMPORARY, WAITING, left_by};
use crate::history::ThreadId;
use crate::knowledge_page::{Held, Now, not_there, turn};
use crate::knowledge_store::{Disk, KnowledgeStore};
use crate::learned::{self, Row};
use crate::questions::chat_of;
use crate::remembering::{Why, file};
use crate::sample_store::{NO_TEXT, NOT_WHOLE};

/// What the app gives.
pub trait App: crate::questions::App + Open {
    /// What may still write the words down after the yes, as what the user has to do first: a command,
    /// whose words reach the log only when its card goes, or a dictation that has not ended.
    fn in_the_way(&self) -> Option<&'static str>;
    /// The settings have a project for deep tasks, with their switch on or off (R-124).
    fn deep_projects(&self) -> bool;
    /// While it is held, no answer is being written and none begins.
    type Quiet;
    /// The user said yes: every answer that is being written is stopped, and this waits until they have
    /// ended. `None`: one did not end in time.
    fn no_answers(&self) -> Option<Self::Quiet>;
    /// These are gone: what deleting them in History or in Chat also does. Nothing on screen or in
    /// memory may keep or send again a text of which the second says that it has the words. No place
    /// is open now.
    fn erased(&self, _: &[Item], _: &dyn Fn(&str) -> bool) {}
}

/// The card, held until it is closed.
pub(crate) struct OnScreen {
    number: u32,
    shown: Shown,
    about: About,
}

/// What the card says besides [`Shown`].
struct About {
    replaced: Option<String>,
    /// Where it came from, when that is not among what can be chosen.
    source: Option<Part>,
    /// Files that are no pages.
    others: Vec<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Card {
    /// What a yes is for.
    pub number: u32,
    /// Something changed, and this is not the card the user said yes to.
    pub again: bool,
    pub words: String,
    /// The name of its page.
    pub page: String,
    pub goes: Vec<Part>,
    /// In the order of the numbers that the yes brings.
    pub choices: Vec<Choice>,
    pub stays: Vec<Part>,
    /// What was not looked for.
    pub notes: Vec<String>,
    pub out_of_reach: Vec<String>,
}

/// Something, and what it says.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Part {
    pub what: String,
    /// 2026-12-18.
    pub day: Option<String>,
    pub words: Vec<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Choice {
    /// All that goes with the tick, and in `words` an extract of it with the fact's.
    pub part: Part,
    /// Where it is, when `part` does not say it.
    pub place: Option<&'static str>,
    /// All it says, when that is more than the extract.
    pub all: Option<String>,
}

/// Why there is no card, or nothing was done.
#[derive(Clone, PartialEq, Eq)]
pub struct No {
    pub why: String,
    /// The user has to mend a page by hand.
    pub by_hand: bool,
}

/// What is true after a yes (R-127).
#[derive(Clone, PartialEq, Eq)]
pub enum End {
    /// Nothing was done, since something had changed: this is the card now.
    Again(Card),
    /// Nothing that the card named has the words.
    Forgotten,
    /// It is in the knowledge no more, and the words are still in these.
    Still {
        parts: Vec<Part>,
        /// Nobody knows whether these have them: they cannot be read, or HyperMe does not look in them.
        may: Vec<Part>,
        /// Some of its words were not looked for elsewhere.
        short: bool,
    },
    /// These pages still have the fact.
    NotAll {
        pages: Vec<Part>,
        /// It is in Learned, so it can be forgotten again.
        again: bool,
        still: Vec<Part>,
        /// As in [`End::Still`], with the pages that may have the fact.
        may: Vec<Part>,
    },
    /// Stopped in the middle.
    Halfway {
        why: String,
        gone: Vec<Part>,
        left: Vec<Part>,
        /// Whether the fact is still in Learned. `None` when that cannot be read now.
        learned: Option<bool>,
    },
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
no_words!(OnScreen, Card, Part, Choice, No, End);

impl No {
    fn because(why: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            by_hand: false,
        }
    }
}

impl From<Stop> for No {
    fn from(stop: Stop) -> Self {
        Self {
            why: stop.to_string(),
            by_hand: matches!(stop, Stop::Page(..)),
        }
    }
}

/// Makes the card. Nothing is erased. Any other card is closed.
pub fn open(app: &impl App, held: &mut Held, fact: &str) -> Result<Card, No> {
    held.card = None;
    make(app, held, fact, false)
}

pub fn close(held: &mut Held) {
    held.card = None;
}

fn make(app: &impl App, held: &mut Held, fact: &str, again: bool) -> Result<Card, No> {
    let now = Now::of(app);
    let seen = turn(app, |store, folder| {
        let shown = match everywhere::look(folder, store, app, fact, now.moment()) {
            Ok(shown) => shown,
            Err(stop) => return Ok(Err(stop)),
        };
        let row = learned::one(folder, fact)?;
        Ok(Ok((shown, row, folder.others()?)))
    });
    let seen = seen.and_then(|seen| seen.ok_or_else(not_there));
    let (shown, row, others) = seen.map_err(|why| No::because(why.to_string()))??;
    let about = About {
        source: row.as_ref().and_then(|row| came_from(app, row, &shown)),
        replaced: row.and_then(|row| row.replaced),
        others,
    };
    let number = held.number();
    let card = Card {
        number,
        again,
        words: shown.plan.words.clone(),
        page: shown.plan.page.clone(),
        goes: goes(app, &shown),
        choices: shown
            .may_go
            .iter()
            .map(|found| choice(app, &shown.plan, found))
            .collect(),
        stays: stays(&shown, &about),
        notes: notes(&shown.plan),
        out_of_reach: out_of_reach(app.deep_projects()),
    };
    held.card = Some(OnScreen {
        number,
        shown,
        about,
    });
    Ok(card)
}

/// The user's yes to card `number`, with the choices they ticked.
pub fn yes(app: &impl App, held: &mut Held, number: u32, ticked: &[usize]) -> Result<End, No> {
    // Read before any place is open: it is the app's own state (R-131).
    if let Some(why) = app.in_the_way() {
        return Err(No::because(why));
    }
    let Some(card) = held.card.take_if(|card| card.number == number) else {
        return Err(No::because("This card is not open any more"));
    };
    let OnScreen { shown, about, .. } = &card;
    let ticked: BTreeSet<_> = ticked.iter().collect();
    let chosen: Option<Vec<_>> = ticked.iter().map(|n| shown.may_go.get(**n)).collect();
    let Some(chosen) = chosen else {
        return Err(No::because("This card is not open any more"));
    };
    let items: Vec<Item> = chosen.iter().map(|found| found.item.clone()).collect();
    let fact = &shown.plan.forgot.fact;
    let now = Now::of(app);
    let mut quiet = None;
    let done = turn(app, |store, folder| {
        // Again: the turn may have been long in coming.
        if let Some(why) = app.in_the_way() {
            return Ok(Err(No::because(why)));
        }
        // Of any chat: it may be about to say the words.
        quiet = app.no_answers();
        if quiet.is_none() {
            return Ok(Err(Stop::Changing.into()));
        }
        // And again: one that ended meanwhile may have shown the card of a change.
        if let Some(why) = app.in_the_way() {
            return Ok(Err(No::because(why)));
        }
        let done = everywhere::forget(folder, store, app, shown, &items, now.moment());
        // Read again and not supposed.
        let learned = learned::one(folder, fact).ok().map(|row| row.is_some());
        let pages = still_on(folder, &shown.plan);
        // Last, since that may cut the log itself.
        let whole = matches!((&done, &pages), (Ok(left), Ok((on, may))) if left.is_empty() && on.is_empty() && may.is_empty());
        let left = if whole {
            left_by(folder, &shown.plan)
        } else {
            // A page still has the fact, and is said as that: the card's answer stays.
            Left::as_said(&shown.plan)
        };
        Ok(Ok((done, learned, pages, whole, left)))
    });
    let done = done.and_then(|done| done.ok_or_else(not_there));
    let done = done.map_err(|why| No::because(why.to_string()))?;
    let (done, learned, pages, whole, stayed) = match done {
        Ok(done) => done,
        Err(no) => {
            held.card = Some(card);
            return Err(no);
        }
    };
    let part = |found: &Found| one(app, found);
    let gone = match &done {
        Err(Stop::Changed) => return make(app, held, fact, true).map(End::Again),
        Err(Stop::Halfway { gone, .. }) => gone.clone(),
        Err(Stop::Later) | Ok(_) => chosen.into_iter().chain(&shown.told).cloned().collect(),
        Err(stop) => return Err(stop.clone().into()),
    };
    held.drop_undos();
    let items: Vec<Item> = gone.iter().map(|found| found.item.clone()).collect();
    app.erased(&items, &|text| shown.plan.are_in(text));
    // Only now: what was on screen could be asked again.
    drop(quiet);
    let emptied = !matches!(&done, Err(Stop::Halfway { emptied: false, .. }));
    let halfway = |why: String, left: &[Found]| End::Halfway {
        why,
        // "Gone for good" is only for what no file has any more.
        gone: gone.iter().filter(|_| emptied).map(part).collect(),
        left: left.iter().map(part).collect(),
        learned,
    };
    let (left, (pages, mut may)) = match (done, pages) {
        (Ok(left), Ok(pages)) => (left, pages),
        (Ok(_), Err(why)) => return Ok(halfway(why.to_string(), &[])),
        (Err(stop), _) => {
            let left = match &stop {
                Stop::Halfway { left, .. } => left.as_slice(),
                _ => &[],
            };
            return Ok(halfway(stop.to_string(), left));
        }
    };
    // With a page that cannot be read, the log is not cut (R-128).
    let log_stays = pages.is_empty() && !may.is_empty();
    let kept = shown
        .may_go
        .iter()
        .filter(|found| !items.contains(&found.item));
    // Nobody can read what a recording without its text says.
    let (unheard, kept): (Vec<_>, Vec<_>) = kept.partition(|found| found.words == [NO_TEXT]);
    let mut still: Vec<Part> = kept.into_iter().map(part).collect();
    for stay in &stayed.has {
        add(&mut still, place(&stay.place, "The"), None);
    }
    for stay in &shown.stays {
        let all = if stay.words == NOT_WHOLE {
            &mut may
        } else {
            &mut still
        };
        add(all, stay.place.clone(), None);
    }
    for page in shown.plan.missing.iter().chain(&stayed.away) {
        let what = format!("The page of {page}, if it comes back");
        add(&mut still, what, None);
    }
    if log_stays {
        add(&mut still, place(LOG, "The"), None);
    }
    // With those that the erasing left, and that do not have the fact now.
    for name in stayed.may.iter().chain(&left) {
        add(&mut may, place(name, "The"), None);
    }
    // Said whether or not its words were found.
    if let Some(source) = &about.source {
        add(&mut may, source.what.clone(), source.day.clone());
    }
    let not_all = !whole;
    may.retain(|one| {
        !pages
            .iter()
            .chain(&still)
            .any(|known| (&known.what, &known.day) == (&one.what, &one.day))
    });
    // Not among those, since two recordings may be said in the same words.
    may.extend(unheard.into_iter().map(part));
    Ok(if not_all {
        End::NotAll {
            pages,
            again: learned.unwrap_or_default(),
            still,
            may,
        }
    } else if still.is_empty() && may.is_empty() && !shown.plan.short {
        End::Forgotten
    } else {
        End::Still {
            parts: still,
            may,
            short: shown.plan.short,
        }
    })
}

/// Each once.
fn add(all: &mut Vec<Part>, what: String, day: Option<String>) {
    let part = Part {
        what,
        day,
        words: Vec::new(),
    };
    if !all.contains(&part) {
        all.push(part);
    }
}

/// Where the folder still has the fact, with what is there, and the pages that may have it: those that cannot
/// be read, unless the card said that they had it.
fn still_on<D: Disk>(
    folder: &mut KnowledgeStore<D>,
    plan: &Plan,
) -> Result<(Vec<Part>, Vec<Part>), Why> {
    let had = |name: &str| {
        !plan.gone && plan.page == name || plan.also_on.iter().any(|stay| stay.place == name)
    };
    let (mut has, mut may) = (Vec::new(), Vec::new());
    for one in folder.not_gone()? {
        if one.fact != plan.forgot.fact {
            continue;
        }
        let (what, known) = match &one.path {
            None => (place(LOG, "The"), true),
            Some(path) => {
                let name = file(path);
                let known = !one.unread || had(&name);
                (place(&name, "The"), known)
            }
        };
        let part = Part {
            what,
            day: None,
            words: one.words,
        };
        let all = if known { &mut has } else { &mut may };
        all.push(part);
    }
    Ok((has, may))
}

/// A place in the folder: a page by its name, or one of ours.
fn place(place: &str, begins: &str) -> String {
    match place {
        LOG => "HyperMe’s own log".to_owned(),
        WAITING | TEMPORARY => place.to_owned(),
        page => format!("{begins} page of {page}"),
    }
}

fn goes(app: &impl App, shown: &Shown) -> Vec<Part> {
    let plan = &shown.plan;
    let on = |page: &str, words: &str| Part {
        what: place(page, "On the"),
        day: None,
        words: vec![words.to_owned()],
    };
    let mut all = vec![on(&plan.page, &plan.words)];
    if plan.gone {
        "In HyperMe’s own log".clone_into(&mut all[0].what);
    }
    all.extend(plan.also_on.iter().map(|stay| on(&stay.place, &stay.words)));
    all.extend(shown.told.iter().map(|found| Part {
        what: "How you told it".to_owned(),
        day: found.at_ms.and_then(|ms| day(app, ms)),
        words: found.words.clone(),
    }));
    if !plan.sources.is_empty() {
        all.push(Part {
            what: "The source’s words, also kept with what stays here".to_owned(),
            day: None,
            words: plan.sources.clone(),
        });
    }
    let counted = |n: usize, one: &str, more: &str| Part {
        what: if n == 1 {
            one.to_owned()
        } else {
            format!("{n} {more}")
        },
        ..Part::default()
    };
    if plan.waiting > 0 {
        let one = "One that waits for your yes and says the same";
        let more = "that wait for your yes and say the same";
        all.push(counted(plan.waiting, one, more));
    }
    if plan.before > 0 {
        let one = "The same, saved once before and taken back";
        let more = "times the same, saved before and taken back";
        all.push(counted(plan.before, one, more));
    }
    all
}

fn stays(shown: &Shown, about: &About) -> Vec<Part> {
    let mut all: Vec<Part> = Vec::new();
    let mut add = |what: String, words: &str| match all.iter_mut().find(|part| part.what == what) {
        Some(part) => part.words.push(words.to_owned()),
        None => all.push(Part {
            what,
            day: None,
            words: vec![words.to_owned()],
        }),
    };
    for stay in &shown.plan.stays {
        add(place(&stay.place, "On the"), &stay.words);
    }
    for stay in &shown.stays {
        add(stay.place.clone(), &stay.words);
    }
    if let Some(words) = &about.replaced {
        add("What it replaced, in History".to_owned(), words);
    }
    for page in &shown.plan.missing {
        let back = "If this page comes back, so do the words";
        add(format!("The page of {page}, not in the folder now"), back);
    }
    for name in &about.others {
        add("Files HyperMe did not look in".to_owned(), name);
    }
    all.extend(about.source.clone());
    all
}

fn notes(plan: &Plan) -> Vec<String> {
    let mut all = vec!["Not looked for: the same thing said in other words.".to_owned()];
    if plan.short {
        all.push("Some of its words are too short to look for elsewhere.".to_owned());
    }
    all.push("Nothing is deleted from your meetings.".to_owned());
    all
}

/// What is beyond HyperMe. It says so of Claude Code's threads whatever the settings are now, and does
/// not claim that one holds the words (R-124).
fn out_of_reach(deep: bool) -> Vec<String> {
    let all =
        "What was already sent, mails you wrote, what you copied or pasted elsewhere, backups";
    if deep {
        let threads = "Threads of your deep tasks that Claude Code kept. HyperMe does not read or \
                       delete them: open Claude Code in the project’s folder to find them.";
        return vec![
            format!("{all}, and old copies of a sync service."),
            threads.to_owned(),
        ];
    }
    let before = "what a deep task of before may have left in Claude Code";
    vec![format!(
        "{all}, old copies of a sync service, and {before}."
    )]
}

/// The source of a fact that is learned, unless the card already offers it.
fn came_from(app: &impl App, row: &Row, shown: &Shown) -> Option<Part> {
    let source = row.source.as_ref()?;
    let what = match source.kind {
        SourceKind::Question => {
            let chat = chat_of(&source.id)?;
            if !is_there(app, chat) || offers(app, chat, shown) {
                return None;
            }
            "The chat it came from"
        }
        SourceKind::Mail => "The mail it came from",
        SourceKind::Meeting => "The meeting it came from",
        SourceKind::Task => "The deep task it came from",
    };
    Some(Part {
        what: what.to_owned(),
        day: Some(source.day.clone()),
        words: Vec::new(),
    })
}

/// Said to be there when History cannot be read.
fn is_there(app: &impl App, chat: ThreadId) -> bool {
    let there = app.history(|history| history.thread(chat));
    there.map_or(true, |chat| chat.is_some())
}

fn offers(app: &impl App, chat: ThreadId, shown: &Shown) -> bool {
    let turns = app.history(|history| history.turns(chat));
    turns.unwrap_or_default().iter().any(|turn| {
        let is = |found: &Found| found.item == Item::Question(turn.id);
        shown.may_go.iter().any(is)
    })
}

fn choice(app: &impl App, plan: &Plan, found: &Found) -> Choice {
    let what = match &found.item {
        Item::Command(_) => "What you said to a command, and what it did",
        Item::Dictation(_) => "The whole dictation",
        Item::Question(_) => "The whole question and its answer",
        Item::Sample(_) => "The whole sample of ground truth",
        Item::Todo(_) if found.all.contains("\n\n") => "To-do, with its notes",
        Item::Todo(_) => "To-do",
    };
    let what = match (found.sound, found.sound.and_then(long)) {
        (None, _) => what.to_owned(),
        (Some(_), None) => format!("{what}, with its sound"),
        (Some(_), Some(long)) => format!("{what}, {long}, with its sound"),
    };
    let words: Vec<_> = found.words.iter().map(|line| extract(plan, line)).collect();
    let lines = || found.all.lines().filter(|line| !line.trim().is_empty());
    let more = lines().any(|line| !words.iter().any(|shown| shown == line.trim()));
    Choice {
        part: Part {
            what,
            day: found.at_ms.and_then(|ms| day(app, ms)),
            words,
        },
        place: matches!(found.item, Item::Question(_)).then_some("Chat"),
        all: more.then(|| found.all.clone()),
    }
}

/// One thing, by its kind and day: after the yes no more is said of it.
fn one(app: &impl App, found: &Found) -> Part {
    let what = match &found.item {
        Item::Command(_) => "1 command",
        Item::Dictation(_) => "1 dictation",
        Item::Question(_) => "1 chat",
        Item::Sample(_) => "1 sample of ground truth",
        Item::Todo(_) => "1 to-do",
    };
    let sound = if found.sound.is_some() {
        " with its sound"
    } else {
        ""
    };
    Part {
        what: format!("{what}{sound}"),
        day: found.at_ms.and_then(|ms| day(app, ms)),
        words: Vec::new(),
    }
}

fn long(ms: u64) -> Option<String> {
    match ms / 1000 {
        0 => None,
        s @ 1..60 => Some(format!("{s} s")),
        s => Some(format!("{} min", (s + 30) / 60)),
    }
}

/// The user's day of a moment.
fn day(zone: &impl Zone, ms: i64) -> Option<String> {
    let at = UtcDateTime::from_unix_timestamp(ms.div_euclid(1000)).ok()?;
    let at = OffsetDateTime::from(at).to_offset(zone.offset_at(at));
    Some(at.date().to_string())
}

/// A line longer than this is cut to the words around the fact's.
const LONG: usize = 160;
/// How many words are left on each side.
const AROUND: usize = 8;

fn extract(plan: &Plan, line: &str) -> String {
    if line.chars().count() <= LONG {
        return line.trim().to_owned();
    }
    let all: Vec<&str> = line.split_whitespace().collect();
    // The last place that has them: the shortest run of words that still does, from each side.
    let (mut from, mut to) = (0, all.len());
    if plan.seek.are_in(line) {
        let starts: Vec<usize> = (0..all.len()).collect();
        from = starts.partition_point(|n| plan.seek.are_in(&all[*n..].join(" ")));
        from = from.saturating_sub(1);
        let ends: Vec<usize> = (from..=all.len()).collect();
        to = from + ends.partition_point(|n| !plan.seek.are_in(&all[from..*n].join(" ")));
    } else {
        to = to.min(2 * AROUND);
    }
    let (from, to) = (from.saturating_sub(AROUND), (to + AROUND).min(all.len()));
    let before = if from > 0 { "… " } else { "" };
    let after = if to < all.len() { " …" } else { "" };
    format!("{before}{}{after}", all[from..to].join(" "))
}
