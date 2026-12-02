//! The quick sheet's model (specs/391-dot-quick-sheet, slice 2): what each tab shows, the counts
//! on the tabs, the line an empty tab says, and which tab the sheet opens on.
//!
//! Pure: the caller reads the local stores when the sheet opens or a tab is shown (R-28) and
//! passes what they returned; nothing here reads a store, a clock or the network. Today reuses
//! [`brief::today`], the model Home's Today is built from, so both order tasks the same way.
//!
//! The model offers only actions that open a place, change a task on the Mac, or reuse a
//! dictation (R-19): nothing in it approves, sends or creates.

use std::cmp::Reverse;
use std::collections::HashMap;

use time::{Date, Time};

use crate::brief::{self, Meeting, Now, TaskLine};
use crate::tasks::{Task, TaskId};

/// How many dictations the Dictations tab lists (R-21).
pub const DICTATIONS_SHOWN: usize = 10;

/// The sheet's tabs, in the strip's order (R-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Today,
    Waiting,
    Chat,
    Dictations,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Today, Tab::Waiting, Tab::Chat, Tab::Dictations];

    /// The tab's number, for ⌘1 to ⌘4 (R-25).
    pub fn number(self) -> u8 {
        match self {
            Tab::Today => 1,
            Tab::Waiting => 2,
            Tab::Chat => 3,
            Tab::Dictations => 4,
        }
    }

    pub fn from_number(n: u8) -> Option<Tab> {
        Tab::ALL.into_iter().find(|t| t.number() == n)
    }
}

/// The tab the sheet was last closed on, and the local day it was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastClosed {
    pub tab: Tab,
    pub day: Date,
}

/// The tab the sheet opens on (R-14, QS-9): Waiting when the ring is on, otherwise the tab it
/// was last closed on today, and Today the first time each day.
pub fn opening_tab(ring_on: bool, last: Option<LastClosed>, today: Date) -> Tab {
    if ring_on {
        return Tab::Waiting;
    }
    match last {
        Some(last) if last.day == today => last.tab,
        _ => Tab::Today,
    }
}

/// A connector that needs the owner's OK (spec 166), as the app holds it while it waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorWait {
    /// The account asked for, such as `google:personal`; Review opens its Settings page.
    pub account: String,
    /// The connector server, such as `gmail`.
    pub server: String,
    /// One line: what it asks.
    pub summary: String,
    /// When it asked, Unix ms.
    pub at_ms: i64,
}

/// A dictionary suggestion waiting for a yes (spec 93, R-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestionWait {
    pub written: String,
    pub heard: String,
    /// When it was first seen, Unix ms.
    pub at_ms: i64,
}

/// One question and its answer in a chat thread, as plain text (spec 271).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTurn {
    pub question: String,
    pub answer: Option<String>,
    /// The answer failed; the question stays.
    pub failed: bool,
}

/// The newest thread from Home → Chat with its turns, oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub id: i64,
    pub turns: Vec<ChatTurn>,
}

/// One dictation from history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dictation {
    pub id: i64,
    /// Unix ms.
    pub started_ms: i64,
    pub text: Option<String>,
    pub failed: bool,
    /// Its audio is still on disk, so a failed one can be retried.
    pub has_audio: bool,
}

/// What the local stores returned when the sheet opened (R-28).
#[derive(Debug, Clone, Copy)]
pub struct Sources<'a> {
    /// The task store's snapshot for today ([`crate::tasks::TaskStore::snapshot`]).
    pub snapshot: &'a [Task],
    /// Today's meetings from the calendar mirror, in local time, as the morning card gets them;
    /// empty without a calendar.
    pub meetings: &'a [Meeting],
    pub connectors: &'a [ConnectorWait],
    pub suggestions: &'a [SuggestionWait],
    /// Proposals the morning card counts; always 0 in 0.2 (R-17).
    pub proposals: u32,
    pub thread: Option<&'a Thread>,
    /// History's newest dictations, newest first; only the first ten are shown.
    pub dictations: &'a [Dictation],
}

/// The moment the sheet is built for: today's day rules and the local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SheetNow {
    pub day: Now,
    /// The local time of day.
    pub time: Time,
}

/// A place in HyperMe that an action opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Home's Home page.
    Home,
    /// Today on Home's Home page, at a task when one is named.
    Today { task: Option<TaskId> },
    /// An account's page in Settings, where a connector's question lives.
    Account { account: String },
    /// Home's Dictionary page, where suggestions wait.
    Dictionary,
    /// Home → Chat, on a thread when one is named.
    Chat { thread: Option<i64> },
    /// Home's History page.
    History,
}

/// What a row does. Nothing here approves, sends or creates (R-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Opens a place in HyperMe.
    Open(Place),
    /// Opens the meeting's link.
    Join(String),
    /// Marks a task done, through the command Home uses; ⌘Z undoes it (R-18).
    MarkDone(TaskId),
    /// Copies a dictation's text.
    Copy(i64),
    /// Pastes a dictation's text again into the app in front.
    PasteAgain(i64),
    /// Runs a failed dictation again from its audio.
    Retry(i64),
}

/// A row the user can pick with ↑ and ↓: ↵ does `main`, ⌘↵ does `second` (R-25).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub main: Action,
    pub second: Option<Action>,
}

/// The next calendar event today that has not ended (R-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextEvent {
    pub title: String,
    pub start: Time,
    pub end: Time,
    /// Minutes until it starts, when that is under an hour ("in 12 min").
    pub starts_in_minutes: Option<u32>,
    /// It has started and not ended.
    pub started: bool,
    pub join: Option<String>,
}

/// The Today tab (R-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodayTab {
    pub next: Option<NextEvent>,
    /// Today's open, ready tasks in Home's order: due and overdue first, by time.
    pub tasks: Vec<TaskLine>,
    /// Tasks done since day start, folded into one line ("3 done").
    pub done: usize,
}

/// Where a waiting item comes from (R-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitingSource {
    Connector,
    /// A task rolled over often enough to ask keep, pick a day or drop (spec 92, R-14).
    StaleTask,
    Dictionary,
    Proposals,
}

/// One item on the Waiting tab (R-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingRow {
    pub source: WaitingSource,
    pub summary: String,
    /// Where Review goes: the place its preview or question lives.
    pub review: Place,
}

/// The Chat tab (R-20).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTab {
    pub thread: i64,
    pub turns: Vec<ChatTurn>,
    /// "Older chats in HyperMe".
    pub older: Action,
}

/// One line on the Dictations tab (R-21).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DictationRow {
    pub id: i64,
    /// The text's first line; empty when it has none.
    pub line: String,
    pub failed: bool,
    /// Retry is offered: failed, with its audio kept.
    pub retry: bool,
}

/// A tab's content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Today(TodayTab),
    Waiting(Vec<WaitingRow>),
    Chat(Option<ChatTab>),
    Dictations(Vec<DictationRow>),
}

/// The numbers on the tabs (R-16). Chat and Dictations have none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    /// Today's open, ready tasks.
    pub today: usize,
    pub waiting: usize,
}

/// One tab of the sheet, ready to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetView {
    pub tab: Tab,
    /// The header's date.
    pub date: Date,
    pub counts: Counts,
    pub content: Content,
    /// The one line a tab with nothing to show says instead (R-22).
    pub empty: Option<&'static str>,
}

impl SheetView {
    /// The rows ↑ and ↓ move between, top to bottom, with what ↵ and ⌘↵ do.
    pub fn rows(&self) -> Vec<Row> {
        let one = |main| Row { main, second: None };
        match &self.content {
            Content::Today(today) => today
                .next
                .iter()
                .filter_map(|e| e.join.clone().map(Action::Join))
                .chain(today.tasks.iter().map(|t| Action::MarkDone(t.id)))
                .map(one)
                .collect(),
            Content::Waiting(items) => items
                .iter()
                .map(|w| one(Action::Open(w.review.clone())))
                .collect(),
            Content::Chat(chat) => chat.iter().map(|c| one(c.older.clone())).collect(),
            Content::Dictations(rows) => rows
                .iter()
                .map(|d| {
                    if d.retry {
                        one(Action::Retry(d.id))
                    } else if d.failed {
                        one(Action::Copy(d.id))
                    } else {
                        Row {
                            main: Action::Copy(d.id),
                            second: Some(Action::PasteAgain(d.id)),
                        }
                    }
                })
                .collect(),
        }
    }

    /// Where "Open in HyperMe ⌘↑" goes (R-27).
    pub fn pop_out(&self) -> Place {
        match &self.content {
            Content::Today(_) | Content::Waiting(_) => Place::Home,
            Content::Chat(chat) => Place::Chat {
                thread: chat.as_ref().map(|c| c.thread),
            },
            Content::Dictations(_) => Place::History,
        }
    }
}

const EMPTY_TODAY: &str = "Nothing for today yet. Ask “Hyper, add a task …”";
const EMPTY_WAITING: &str = "Nothing waiting";
const EMPTY_CHAT: &str = "No chats yet";
const EMPTY_DICTATIONS: &str = "No dictations yet";

/// The sheet on `tab`, with the counts of every tab (R-16, R-18 to R-22).
pub fn model(tab: Tab, sources: &Sources<'_>, now: &SheetNow) -> SheetView {
    let today = brief::today(sources.snapshot, &now.day);
    let waiting = waiting(sources, &today.stale);
    let counts = Counts {
        today: today.lines.len(),
        waiting: waiting.len(),
    };
    let (content, empty) = match tab {
        Tab::Today => {
            let next = next_event(sources.meetings, now.time);
            let nothing = next.is_none() && today.lines.is_empty() && today.done_today == 0;
            let content = Content::Today(TodayTab {
                next,
                tasks: today.lines,
                done: today.done_today,
            });
            (content, nothing.then_some(EMPTY_TODAY))
        }
        Tab::Waiting => {
            let nothing = waiting.is_empty();
            (Content::Waiting(waiting), nothing.then_some(EMPTY_WAITING))
        }
        Tab::Chat => {
            let chat = sources.thread.map(|t| ChatTab {
                thread: t.id,
                turns: t.turns.clone(),
                older: Action::Open(Place::Chat { thread: None }),
            });
            let nothing = chat.is_none();
            (Content::Chat(chat), nothing.then_some(EMPTY_CHAT))
        }
        Tab::Dictations => {
            let rows = dictations(sources.dictations);
            let nothing = rows.is_empty();
            (
                Content::Dictations(rows),
                nothing.then_some(EMPTY_DICTATIONS),
            )
        }
    };
    SheetView {
        tab,
        date: now.day.today,
        counts,
        content,
        empty,
    }
}

/// The first event that has not ended at `now`, by start (R-18).
fn next_event(meetings: &[Meeting], now: Time) -> Option<NextEvent> {
    let next = meetings
        .iter()
        .filter(|m| m.end > now)
        .min_by_key(|m| m.start)?;
    let started = next.start <= now;
    let minutes = (next.start - now).whole_minutes();
    Some(NextEvent {
        title: next.title.clone(),
        start: next.start,
        end: next.end,
        starts_in_minutes: (!started && minutes < 60).then_some(minutes as u32),
        started,
        join: next.link.clone(),
    })
}

/// Every waiting item, newest first; proposals carry no time and come last (R-17, R-19).
fn waiting(sources: &Sources<'_>, stale: &[TaskLine]) -> Vec<WaitingRow> {
    let created: HashMap<TaskId, i64> = if stale.is_empty() {
        HashMap::new()
    } else {
        sources
            .snapshot
            .iter()
            .map(|t| (t.id, t.created_at))
            .collect()
    };
    let mut timed: Vec<(i64, WaitingRow)> = Vec::new();
    timed.extend(sources.connectors.iter().map(|c| {
        (
            c.at_ms,
            WaitingRow {
                source: WaitingSource::Connector,
                summary: c.summary.clone(),
                review: Place::Account {
                    account: c.account.clone(),
                },
            },
        )
    }));
    timed.extend(stale.iter().map(|t| {
        (
            created.get(&t.id).copied().unwrap_or_default(),
            WaitingRow {
                source: WaitingSource::StaleTask,
                summary: t.title.clone(),
                review: Place::Today { task: Some(t.id) },
            },
        )
    }));
    timed.extend(sources.suggestions.iter().map(|s| {
        (
            s.at_ms,
            WaitingRow {
                source: WaitingSource::Dictionary,
                summary: format!("{} → {}", s.heard, s.written),
                review: Place::Dictionary,
            },
        )
    }));
    // Stable: items with the same time keep the sources' order above.
    timed.sort_by_key(|(at, _)| Reverse(*at));
    let mut rows: Vec<WaitingRow> = timed.into_iter().map(|(_, row)| row).collect();
    if sources.proposals > 0 {
        let n = sources.proposals;
        rows.push(WaitingRow {
            source: WaitingSource::Proposals,
            summary: format!("{n} proposal{}", if n == 1 { "" } else { "s" }),
            review: Place::Home,
        });
    }
    rows
}

/// The newest ten dictations, one line each (R-21).
fn dictations(all: &[Dictation]) -> Vec<DictationRow> {
    all.iter()
        .take(DICTATIONS_SHOWN)
        .map(|d| DictationRow {
            id: d.id,
            line: d
                .text
                .as_deref()
                .and_then(|t| t.lines().map(str::trim).find(|l| !l.is_empty()))
                .unwrap_or_default()
                .to_owned(),
            failed: d.failed,
            retry: d.failed && d.has_audio,
        })
        .collect()
}
