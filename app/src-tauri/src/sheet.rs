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
//! (R-28).

use std::sync::Mutex;

use hyperme_core::sheet::{
    self, ConnectorWait, LastClosed, Place, StaleWait, SuggestionWait, Tab, WaitingItem,
    WaitingSource,
};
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

/// What the sheet needs as it opens, from one read: the tab, Today (its `count` is the number
/// on the tab), what waits (its length is the other number) and each tab's empty line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SheetOpen {
    pub tab: SheetTab,
    /// `None` when the task store could not be read.
    pub today: Option<crate::tasks::SheetToday>,
    pub waiting: Vec<WaitingView>,
    /// The line each tab says with nothing to show, in the strip's order (R-22).
    pub empty: Vec<String>,
}

/// A place a waiting item's Review opens (R-19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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

impl From<PlaceView> for Place {
    fn from(place: PlaceView) -> Self {
        match place {
            PlaceView::Home => Place::Home,
            PlaceView::Today { task } => Place::Today { task },
            PlaceView::Account { account } => Place::Account { account },
            PlaceView::Dictionary => Place::Dictionary,
            PlaceView::Chat { thread } => Place::Chat { thread },
            PlaceView::History => Place::History,
        }
    }
}

/// Where a place opens in the Home window: a Home target, Chat at a thread, or a Settings page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    Home(&'static str),
    Thread(i64),
    Settings(String),
}

/// The Home window's target for a place (spec 98 R-6): Today is the block on Home's Home page,
/// an account is its page in Settings → Connectors.
pub fn opening(place: Place) -> Opening {
    match place {
        Place::Home => Opening::Home("home"),
        Place::Today { .. } => Opening::Home("today"),
        Place::Account { account } => Opening::Settings(format!("connectors/{account}")),
        Place::Dictionary => Opening::Home("dictionary"),
        Place::Chat {
            thread: Some(thread),
        } => Opening::Thread(thread),
        Place::Chat { thread: None } => Opening::Home("chat"),
        Place::History => Opening::Home("history"),
    }
}

fn open_place(app: &AppHandle, place: Place) {
    match opening(place) {
        Opening::Home(target) => crate::home::open(app, target),
        Opening::Thread(thread) => crate::home::open_thread(app, thread),
        Opening::Settings(section) => crate::settings::open(app, &section),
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

/// The waiting items, newest first (R-17, R-19), as the page draws them.
fn waiting_views(
    connectors: &[ConnectorWait],
    stale: &[StaleWait],
    suggestions: &[SuggestionWait],
) -> Vec<WaitingView> {
    sheet::waiting_items(connectors, stale, suggestions, PROPOSALS)
        .into_iter()
        .map(WaitingView::from)
        .collect()
}

/// The sheet as it opens, from what one read returned: Today and the stale tasks from one
/// snapshot (`None` when the store could not be read), the connector states and the dictionary's
/// suggestions. Each source that could not be read is simply empty. `day` is today's local day,
/// `None` when the task rules are not known (the sheet then opens on Today).
pub fn open_view(
    tasks: Option<crate::tasks::SheetTasks>,
    connectors: &[ConnectorWait],
    suggestions: &[SuggestionWait],
    ring_on: bool,
    last: Option<LastClosed>,
    day: Option<time::Date>,
) -> SheetOpen {
    let (today, stale) = match tasks {
        Some(t) => (Some(t.today), t.stale),
        None => (None, Vec::new()),
    };
    let waiting = waiting_views(connectors, &stale, suggestions);
    let tab = day.map_or(Tab::Today, |day| {
        sheet::opening_tab(ring_on, waiting.len(), last, day)
    });
    SheetOpen {
        tab: tab.into(),
        today,
        waiting,
        empty: Tab::ALL.iter().map(|t| t.empty_line().to_owned()).collect(),
    }
}

/// One snapshot of the task store for an open or a tab: Today and the stale tasks, or nothing
/// when the store cannot be read (the tab then says its empty line).
async fn tasks(app: &AppHandle, limit: usize) -> Option<crate::tasks::SheetTasks> {
    crate::tasks::sheet_tasks_now(app, limit)
        .await
        .inspect_err(|e| tracing::warn!("quick sheet: tasks: {e}"))
        .ok()
}

/// The sheet as it opens, from one snapshot of the task store: the tab (R-14), Today with
/// its count, what waits, and the empty lines (R-16, R-22).
#[tauri::command]
#[specta::specta]
pub async fn sheet_open(app: AppHandle, limit: usize) -> Result<SheetOpen, String> {
    let tasks = tasks(&app, limit).await;
    let view = open_view(
        tasks,
        &crate::tasks::needs_ok_now(&app),
        &crate::dictionary::suggestion_waits(&app),
        crate::home::today_new(&app),
        *last(),
        crate::tasks::today_now(&app).ok(),
    );
    shown(&app, view.tab);
    Ok(view)
}

/// A tab the sheet shows: Today and Waiting clear their part of the mark on Hyper (R-13). The
/// native panel's To do shows both (spec 1049, 5.7).
pub(crate) fn shown(app: &AppHandle, tab: SheetTab) {
    match tab {
        SheetTab::Today => {
            // Asked for and on screen at once: an earlier press that Home, already on Today, did not
            // report as a look does not count for this one.
            crate::tasks::today_opens(app);
            crate::tasks::today_seen(app);
        }
        SheetTab::Waiting => {
            crate::waiting_mark::look(app, hyperme_core::waiting_mark::Group::Waiting)
        }
        SheetTab::Chat | SheetTab::Dictations => {}
    }
}

/// The sheet closed on `tab`: it opens there again today (R-14).
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_closed(app: AppHandle, tab: SheetTab) -> Result<(), String> {
    closed_on(&app, tab)
}

/// The sheet or the native panel closed on `tab`: it opens there again today (R-14).
pub(crate) fn closed_on(app: &AppHandle, tab: SheetTab) -> Result<(), String> {
    let day = crate::tasks::today_now(app)?;
    *last() = Some(LastClosed {
        tab: tab.into(),
        day,
    });
    Ok(())
}

/// The tab the sheet or the native panel was last closed on, with its day (R-14).
pub(crate) fn last_closed() -> Option<LastClosed> {
    *last()
}

/// The Today tab when it is shown again: Home's Today block with the next event and the
/// first `limit` lines (R-18, R-28).
#[tauri::command]
#[specta::specta]
pub async fn sheet_today(app: AppHandle, limit: usize) -> Result<crate::tasks::SheetToday, String> {
    shown(&app, SheetTab::Today);
    crate::tasks::sheet_tasks_now(&app, limit)
        .await
        .map(|t| t.today)
}

/// What waits for the owner, newest first: the sheet's Waiting tab when shown again, and Home's
/// Home page (R-17, R-19).
#[tauri::command]
#[specta::specta]
pub async fn home_waiting(app: AppHandle) -> Result<Vec<WaitingView>, String> {
    shown(&app, SheetTab::Waiting);
    let stale = tasks(&app, 0).await.map(|t| t.stale).unwrap_or_default();
    Ok(waiting_now(&app, &stale))
}

/// What waits now, newest first, with the `stale` tasks of a read of the task store: the
/// sheet's Waiting, Home's Home page and the native panel's To do (R-17, R-19; spec 1049 R-9).
pub(crate) fn waiting_now(app: &AppHandle, stale: &[StaleWait]) -> Vec<WaitingView> {
    waiting_views(
        &crate::tasks::needs_ok_now(app),
        stale,
        &crate::dictionary::suggestion_waits(app),
    )
}

/// **Open in HyperMe ⌘↑** (R-27): the Home window at the tab's place, Chat on the thread shown.
/// The page closes the sheet.
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_pop_out(app: AppHandle, tab: SheetTab, thread: Option<i64>) -> Result<(), String> {
    open_place(&app, Tab::from(tab).pop_out(thread));
    Ok(())
}

/// **Review** on a waiting item (R-19): opens the place where its question or preview lives; it
/// never approves, sends or creates anything. (The sheet closes a GitHub issue only on the
/// owner's explicit yes to "Close … in GitHub too?", R-18.)
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_review(app: AppHandle, place: PlaceView) -> Result<(), String> {
    open_place(&app, place.into());
    Ok(())
}

/// The page closes the sheet (Esc it heard, a pop-out, a sheet that could not open): Rust hides
/// the panel, the bubble settles, and it closes once (R-26, AC-11). Never refused, so a page whose
/// sheet could not open still goes away.
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_close(app: AppHandle) {
    crate::runtime::close_sheet(&app, crate::sheet_panel::Close::Page);
}

/// The pointer moved or pressed on the sheet: its two quiet minutes start again (R-26). The same
/// for a card, a key in it too, which gives way to an alert after them (spec 1291 R-6).
#[tauri::command(async)]
#[specta::specta]
pub fn sheet_touched(app: AppHandle) {
    crate::runtime::touch_sheet(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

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
                server: "gmail".to_owned(),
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

    /// R-27 and AC-19's targets: Open in HyperMe ⌘↑ goes to the matching Home page (Chat on the
    /// thread shown), and each waiting item's Review to where its question lives (R-19).
    #[test]
    fn pop_out_and_review_open_the_matching_place() {
        let pop = |tab: SheetTab, thread| opening(Tab::from(tab).pop_out(thread));
        assert_eq!(pop(SheetTab::Today, None), Opening::Home("home"));
        assert_eq!(pop(SheetTab::Waiting, None), Opening::Home("home"));
        assert_eq!(pop(SheetTab::Chat, Some(7)), Opening::Thread(7));
        assert_eq!(pop(SheetTab::Chat, None), Opening::Home("chat"));
        assert_eq!(pop(SheetTab::Dictations, None), Opening::Home("history"));

        let review = |place: serde_json::Value| {
            opening(serde_json::from_value::<PlaceView>(place).unwrap().into())
        };
        assert_eq!(
            review(serde_json::json!({"kind": "today", "task": 9})),
            Opening::Home("today")
        );
        assert_eq!(
            review(serde_json::json!({"kind": "dictionary"})),
            Opening::Home("dictionary")
        );
        assert_eq!(
            review(serde_json::json!({"kind": "home"})),
            Opening::Home("home")
        );
        assert_eq!(
            review(serde_json::json!({"kind": "account", "account": "google:personal"})),
            Opening::Settings("connectors/google:personal".to_owned())
        );
    }

    fn suggestion() -> SuggestionWait {
        SuggestionWait {
            written: "Kubernetes".to_owned(),
            heard: "cooper netties".to_owned(),
            at_ms: 1,
        }
    }

    /// Review item 5, AC-6: a task store that cannot be read leaves Today empty and adds no
    /// stale tasks, but the other sources still wait; the sheet opens on Today.
    #[test]
    fn each_source_degrades_on_its_own() {
        let day = time::Date::from_calendar_date(2026, time::Month::December, 2).unwrap();
        let open = open_view(None, &[], &[suggestion()], false, None, Some(day));
        assert_eq!(open.tab, SheetTab::Today);
        assert_eq!(open.today, None);
        assert_eq!(open.waiting.len(), 1);
        assert_eq!(open.waiting[0].from, WaitingFrom::Dictionary);
        assert_eq!(open.empty.len(), 4);
        assert_eq!(
            open_view(None, &[], &[], true, None, None).tab,
            SheetTab::Today
        );
    }

    /// AC-5, R-14 (QS-9): with the ring on, the sheet opens on Waiting only when something waits;
    /// a ring from a new Today item alone opens where it was left.
    #[test]
    fn the_ring_opens_waiting_only_when_something_waits() {
        let day = time::Date::from_calendar_date(2026, time::Month::December, 2).unwrap();
        let chat = Some(LastClosed {
            tab: Tab::Chat,
            day,
        });
        let waits = open_view(None, &[], &[suggestion()], true, chat, Some(day));
        assert_eq!(waits.tab, SheetTab::Waiting);
        let nothing = open_view(None, &[], &[], true, chat, Some(day));
        assert_eq!(nothing.tab, SheetTab::Chat);
    }
}
