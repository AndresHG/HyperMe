//! The quick sheet's data (specs/391-dot-quick-sheet, slice 2, D-7). The sheet is built from
//! Home's own pieces, so it reads what Home's pages already load:
//!
//! - **Today**: [`sheet_today`], Home's Today block cut to the next event and `limit` lines.
//! - **Chat**: Home's `chat_threads` with a limit of 1, then `chat_turns` for that thread.
//! - **Dictations**: Home's `home_page` with a limit of 10 (R-21).
//! - **Waiting**: [`home_waiting`], one small read that Home's Home page can use too.
//!
//! [`sheet_open`] says which tab to open on, with the counts and the empty lines, and
//! [`sheet_closed`] keeps the tab it closed on. Every read is local; nothing leaves the Mac
//! (R-28). Every command refuses with the 0.2 preview off.

use std::sync::Mutex;

use hyperme_core::sheet::{self, LastClosed, Place, Tab, WaitingItem, WaitingSource};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

/// Proposals the morning card counts; nothing makes one in 0.2 (R-17).
const PROPOSALS: u32 = 0;

/// A tab of the sheet (R-16).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum SheetTab {
    Today,
    Waiting,
    Chat,
    Dictations,
}

impl From<Tab> for SheetTab {
    fn from(tab: Tab) -> Self {
        match tab {
            Tab::Today => SheetTab::Today,
            Tab::Waiting => SheetTab::Waiting,
            Tab::Chat => SheetTab::Chat,
            Tab::Dictations => SheetTab::Dictations,
        }
    }
}

impl From<SheetTab> for Tab {
    fn from(tab: SheetTab) -> Self {
        match tab {
            SheetTab::Today => Tab::Today,
            SheetTab::Waiting => Tab::Waiting,
            SheetTab::Chat => Tab::Chat,
            SheetTab::Dictations => Tab::Dictations,
        }
    }
}

/// What the sheet needs as it opens: the tab, the numbers on the tabs and each tab's empty line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SheetOpen {
    pub tab: SheetTab,
    /// Today's open, ready tasks (R-16).
    pub today: usize,
    pub waiting: usize,
    /// The line each tab says with nothing to show, in the strip's order (R-22).
    pub empty: Vec<String>,
}

/// A place a waiting item's Review opens (R-19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlaceView {
    Home,
    Today { task: i64 },
    Account { account: String },
    Dictionary,
    Chat { thread: Option<i64> },
    History,
}

impl From<Place> for PlaceView {
    fn from(place: Place) -> Self {
        match place {
            Place::Home => PlaceView::Home,
            Place::Today { task } => PlaceView::Today { task },
            Place::Account { account } => PlaceView::Account { account },
            Place::Dictionary => PlaceView::Dictionary,
            Place::Chat { thread } => PlaceView::Chat { thread },
            Place::History => PlaceView::History,
        }
    }
}

/// Where a waiting item comes from (R-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum WaitingFrom {
    Connector,
    StaleTask,
    Dictionary,
    Proposals,
}

/// One waiting item as the sheet and Home's Home page draw it: its source, one line and the
/// place Review opens. Nothing else: no command on it approves, sends or creates (R-19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct WaitingView {
    pub from: WaitingFrom,
    pub summary: String,
    pub review: PlaceView,
}

impl From<WaitingItem> for WaitingView {
    fn from(item: WaitingItem) -> Self {
        WaitingView {
            from: match item.source {
                WaitingSource::Connector => WaitingFrom::Connector,
                WaitingSource::StaleTask => WaitingFrom::StaleTask,
                WaitingSource::Dictionary => WaitingFrom::Dictionary,
                WaitingSource::Proposals => WaitingFrom::Proposals,
            },
            summary: item.summary,
            review: item.review.into(),
        }
    }
}

/// The tab the sheet was last closed on; in memory, so a restart opens on Today (R-14).
static LAST: Mutex<Option<LastClosed>> = Mutex::new(None);

fn last() -> std::sync::MutexGuard<'static, Option<LastClosed>> {
    LAST.lock().unwrap_or_else(|p| p.into_inner())
}

/// Every sheet command refuses with the 0.2 preview off, or with no config.
fn gate(config: Option<&hyperme_core::config::Config>) -> Result<(), String> {
    if hyperme_core::preview::v0_2_or_off(config) {
        Ok(())
    } else {
        Err("The quick sheet is part of the 0.2 preview".to_owned())
    }
}

fn preview_on(app: &AppHandle) -> Result<(), String> {
    gate(crate::runtime::config(app).ok().as_deref())
}

/// The waiting items from every 0.2 source, newest first (R-17, R-19).
async fn waiting_now(app: &AppHandle) -> Result<Vec<WaitingItem>, String> {
    let stale = crate::tasks::stale_now(app).await?;
    let suggestions = crate::dictionary::suggestion_waits(app);
    let connectors = crate::approvals::open_asks();
    Ok(sheet::waiting_items(
        &connectors,
        &stale,
        &suggestions,
        PROPOSALS,
    ))
}

/// The sheet as it opens: the tab (R-14), the counts (R-16) and the empty lines (R-22).
#[tauri::command]
#[specta::specta]
pub async fn sheet_open(app: AppHandle) -> Result<SheetOpen, String> {
    preview_on(&app)?;
    let today = crate::tasks::today_now(&app)?;
    let count = crate::tasks::sheet_today_now(&app, 0).await?.count;
    let waiting = waiting_now(&app).await?.len();
    let tab = sheet::opening_tab(crate::home::attention(&app), *last(), today);
    Ok(SheetOpen {
        tab: tab.into(),
        today: count,
        waiting,
        empty: Tab::ALL.iter().map(|t| t.empty_line().to_owned()).collect(),
    })
}

/// The sheet closed on `tab`: it opens there again today (R-14).
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_closed(app: AppHandle, tab: SheetTab) -> Result<(), String> {
    preview_on(&app)?;
    let day = crate::tasks::today_now(&app)?;
    *last() = Some(LastClosed {
        tab: tab.into(),
        day,
    });
    Ok(())
}

/// The Today tab: Home's Today block with the next event and the first `limit` lines (R-18).
#[tauri::command]
#[specta::specta]
pub async fn sheet_today(app: AppHandle, limit: usize) -> Result<crate::tasks::SheetToday, String> {
    preview_on(&app)?;
    crate::tasks::sheet_today_now(&app, limit).await
}

/// What waits for the owner, newest first: the sheet's Waiting tab, and Home's Home page
/// (R-17, R-19).
#[tauri::command]
#[specta::specta]
pub async fn home_waiting(app: AppHandle) -> Result<Vec<WaitingView>, String> {
    preview_on(&app)?;
    Ok(waiting_now(&app)
        .await?
        .into_iter()
        .map(WaitingView::from)
        .collect())
}

#[cfg(test)]
mod tests {
    use hyperme_core::sheet::{ConnectorWait, StaleWait, SuggestionWait};

    use super::*;

    /// AC-5 and the 0.2 rule: every sheet command refuses with the preview off or no config,
    /// and goes on with it on.
    #[test]
    fn the_sheet_is_behind_the_preview_switch() {
        let mut config = hyperme_core::config::Config::default();
        assert!(gate(Some(&config)).is_err());
        assert!(gate(None).is_err());
        config.preview.v0_2 = true;
        assert!(gate(Some(&config)).is_ok());
    }

    /// R-16: the page's tab names round-trip to the core's tabs, in the strip's order.
    #[test]
    fn tabs_round_trip() {
        for tab in Tab::ALL {
            assert_eq!(Tab::from(SheetTab::from(tab)), tab);
        }
        assert_eq!(
            serde_json::to_string(&SheetTab::Dictations).unwrap(),
            "\"dictations\""
        );
    }

    /// AC-6, R-19: a waiting item reaches the page as its source, one line and a place; the
    /// view has no field for anything else.
    #[test]
    fn a_waiting_item_reaches_the_page_as_a_place() {
        let items = sheet::waiting_items(
            &[ConnectorWait {
                account: "google:personal".to_owned(),
                summary: "Allow HyperMe to create a draft?".to_owned(),
                at_ms: 3,
            }],
            &[StaleWait {
                task: 9,
                title: "Renew the passport".to_owned(),
                at_ms: 2,
            }],
            &[SuggestionWait {
                written: "Kubernetes".to_owned(),
                heard: "cooper netties".to_owned(),
                at_ms: 1,
            }],
            1,
        );
        let json: Vec<_> = items
            .into_iter()
            .map(|i| serde_json::to_value(WaitingView::from(i)).unwrap())
            .collect();
        assert_eq!(
            json,
            [
                serde_json::json!({"from": "connector", "summary": "Allow HyperMe to create a draft?",
                    "review": {"kind": "account", "account": "google:personal"}}),
                serde_json::json!({"from": "stale_task", "summary": "Renew the passport",
                    "review": {"kind": "today", "task": 9}}),
                serde_json::json!({"from": "dictionary", "summary": "cooper netties → Kubernetes",
                    "review": {"kind": "dictionary"}}),
                serde_json::json!({"from": "proposals", "summary": "1 proposal",
                    "review": {"kind": "home"}}),
            ]
        );
    }
}
