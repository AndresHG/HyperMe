//! The quick sheet's rules (specs/391-dot-quick-sheet, slice 2): which tab it opens on, the line
//! an empty tab says, where ⌘↑ goes, and the items that wait for the owner.
//!
//! The sheet is built from Home's own pieces and reads the data Home's pages already load (D-7,
//! R-28, R-44), so it has no model of its own: only these rules, which Home's pages have no need
//! for. Pure: no store, clock or network.

use std::cmp::Reverse;

use time::Date;

use crate::config::Connectors;
use crate::connector_setup::features_on;
use crate::health::{ServerState, ServerStatusStore};
use crate::registry::Registry;
use crate::tasks::TaskId;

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

    /// The line the tab says when it has nothing to show (R-22).
    pub fn empty_line(self) -> &'static str {
        match self {
            Tab::Today => "Nothing for today yet. Ask “Hyper, add a task …”",
            Tab::Waiting => "Nothing waiting",
            Tab::Chat => "No chats yet",
            Tab::Dictations => "No dictations yet",
        }
    }

    /// Where **Open in HyperMe ⌘↑** goes: the matching Home page, Chat on the thread shown
    /// (R-27).
    pub fn pop_out(self, thread: Option<i64>) -> Place {
        match self {
            Tab::Today | Tab::Waiting => Place::Home,
            Tab::Chat => Place::Chat { thread },
            Tab::Dictations => Place::History,
        }
    }
}

/// The tab the sheet was last closed on, and the local day it was closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LastClosed {
    pub tab: Tab,
    pub day: Date,
}

/// The tab the sheet opens on (R-14, QS-9): Waiting when the ring is on and something waits,
/// otherwise the tab it was last closed on today, and Today the first time each day. Until the
/// ring tells Today's new items from new waiting items (slice 5), a new Today item alone does
/// not open Waiting: the owner's answer was "Waiting when something waits".
pub fn opening_tab(ring_on: bool, waiting: usize, last: Option<LastClosed>, today: Date) -> Tab {
    if ring_on && waiting > 0 {
        return Tab::Waiting;
    }
    match last {
        Some(last) if last.day == today => last.tab,
        _ => Tab::Today,
    }
}

/// A place in HyperMe. A waiting item's Review only opens one (R-19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// Home's Home page.
    Home,
    /// Today on Home's Home page, at a task.
    Today { task: TaskId },
    /// An account's page in Settings, where a connector's question shows.
    Account { account: String },
    /// Home's Dictionary page, where suggestions wait.
    Dictionary,
    /// Home → Chat, on a thread when one is named.
    Chat { thread: Option<i64> },
    /// Home's History page.
    History,
}

/// A connector server that needs the owner's OK (spec 166, R-8): a pull asked for an approval
/// and nobody answered, so it is saved as "Needs your OK" until the owner reviews it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorWait {
    /// The account, such as `google:personal`; Review opens its page in Settings.
    pub account: String,
    /// The server, such as `gmail`.
    pub server: String,
    /// One line, in the words of the daily alert.
    pub summary: String,
    /// The start (UTC) of the day it last alerted or was tried, Unix ms: the store keeps days.
    pub at_ms: i64,
}

/// Every enabled account's server whose saved state is "Needs your OK" (spec 166, R-8), for
/// the servers this version reads. "Not allowed" and "Blocked" are left out: they wait for
/// nothing the owner can do from Waiting. A status that cannot be read is skipped.
pub fn needs_ok_waits(
    registry: &Registry,
    connectors: &Connectors,
    servers: &dyn ServerStatusStore,
) -> Vec<ConnectorWait> {
    let mut waits = Vec::new();
    for entry in connectors.accounts.iter().filter(|a| a.enabled) {
        let Some(connector) = registry.get(&entry.connector) else {
            continue;
        };
        let on = features_on(connector, entry);
        let account = entry.id();
        for server in &connector.servers {
            let read = connector.pulls.iter().any(|p| p.server == server.id);
            if !read || !on.contains(&server.id) {
                continue;
            }
            let Ok(status) = servers.status(&account, &server.id) else {
                continue;
            };
            if status.state != Some(ServerState::NeedsOk) {
                continue;
            }
            let what = server
                .label
                .as_deref()
                .and_then(|l| l.split(':').next())
                .unwrap_or(&server.id)
                .to_lowercase();
            let day = status.last_alert.or(status.last_try);
            waits.push(ConnectorWait {
                account: account.clone(),
                server: server.id.clone(),
                summary: format!(
                    "{} {what} wants your OK before HyperMe reads it for {}",
                    connector.name, entry.label
                ),
                at_ms: day.map_or(0, |d| {
                    (d.midnight().as_utc().unix_timestamp_nanos() / 1_000_000) as i64
                }),
            });
        }
    }
    waits
}

/// A task rolled over often enough to ask keep, pick a day or drop (spec 92, R-14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleWait {
    pub task: TaskId,
    pub title: String,
    /// When the task was created, Unix ms: the store keeps no time for "became stale".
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

/// Where a waiting item comes from (R-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitingSource {
    Connector,
    StaleTask,
    Dictionary,
    Proposals,
}

/// One thing that waits for the owner's yes or answer (R-17, R-19). It carries only the place
/// its question lives: nothing here approves, sends or creates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingItem {
    pub source: WaitingSource,
    pub summary: String,
    /// Where **Review** goes.
    pub review: Place,
}

/// What waits, from every 0.2 source (R-17), newest first (R-19). Proposals carry no time and
/// come last; 0.2 makes none.
pub fn waiting_items(
    connectors: &[ConnectorWait],
    stale: &[StaleWait],
    suggestions: &[SuggestionWait],
    proposals: u32,
) -> Vec<WaitingItem> {
    let connectors = connectors.iter().map(|c| {
        let review = Place::Account {
            account: c.account.clone(),
        };
        (c.at_ms, WaitingSource::Connector, c.summary.clone(), review)
    });
    let stale = stale.iter().map(|s| {
        let review = Place::Today { task: s.task };
        (s.at_ms, WaitingSource::StaleTask, s.title.clone(), review)
    });
    let suggestions = suggestions.iter().map(|s| {
        let summary = format!("{} → {}", s.heard, s.written);
        (
            s.at_ms,
            WaitingSource::Dictionary,
            summary,
            Place::Dictionary,
        )
    });
    let mut timed: Vec<_> = connectors.chain(stale).chain(suggestions).collect();
    // Stable: items with the same time keep the order of the sources above.
    timed.sort_by_key(|(at, ..)| Reverse(*at));
    let mut items: Vec<WaitingItem> = timed
        .into_iter()
        .map(|(_, source, summary, review)| WaitingItem {
            source,
            summary,
            review,
        })
        .collect();
    if proposals > 0 {
        let plural = if proposals == 1 { "" } else { "s" };
        items.push(WaitingItem {
            source: WaitingSource::Proposals,
            summary: format!("{proposals} proposal{plural}"),
            review: Place::Home,
        });
    }
    items
}
