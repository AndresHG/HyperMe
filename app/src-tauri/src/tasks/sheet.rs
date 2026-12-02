//! What the quick sheet reads from the task list (specs/391-dot-quick-sheet, slice 2): Home's
//! own Today block, cut to what the sheet shows, and the stale tasks that wait for the owner. The
//! same store reads as Home's Today; nothing new is asked of the store (D-7, R-28).

use std::collections::HashMap;

use hyperme_core::sheet::StaleWait;
use hyperme_core::tasks::{Task, TaskId};

use super::*;

/// The quick sheet's Today tab (R-18): Home's Today block with the next event that has not
/// ended, the first `limit` task lines, and the done count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SheetToday {
    pub page: TodayPage,
    /// Today's open, ready tasks before the limit: the number on the tab (R-16).
    pub count: usize,
}

/// Cuts Home's Today block to the sheet's: the next meeting that has not ended (Home lists
/// them by start), the first `limit` lines in Home's order, and no "Waiting on" list, which
/// stays in Home.
pub fn limit_today(mut page: TodayPage, limit: usize) -> SheetToday {
    let count = page.lines.len();
    page.meetings.retain(|m| !m.past);
    page.meetings.truncate(1);
    page.lines.truncate(limit);
    page.waiting.clear();
    SheetToday { page, count }
}

/// The sheet's Today tab, from the same read as Home's Today.
pub(crate) async fn sheet_today_now(
    app: &tauri::AppHandle,
    limit: usize,
) -> Result<SheetToday, String> {
    page_now(app).await.map(|page| limit_today(page, limit))
}

/// The tasks rolled over too often, as waiting items (spec 92, R-14), in Today's order.
pub fn stale_waits(snapshot: &[Task], at: &Now) -> Vec<StaleWait> {
    let view = brief::today(snapshot, at);
    let created: HashMap<TaskId, i64> = snapshot.iter().map(|t| (t.id, t.created_at)).collect();
    view.stale
        .into_iter()
        .map(|line| StaleWait {
            task: line.id,
            at_ms: created.get(&line.id).copied().unwrap_or_default(),
            title: line.title,
        })
        .collect()
}

/// The stale tasks now, from the store's snapshot for today.
pub(crate) async fn stale_now(app: &tauri::AppHandle) -> Result<Vec<StaleWait>, String> {
    use hyperme_platform::presence::MacClock;
    let (store, rules) = state(app)?;
    let (snapshot, at) = load_snapshot(&store, &MacClock, &rules, UtcDateTime::now()).await?;
    Ok(stale_waits(&snapshot, &at))
}

/// Today's local day, with the day start of the task rules (`01:00` is still yesterday).
pub(crate) fn today_now(app: &tauri::AppHandle) -> Result<Date, String> {
    use hyperme_platform::presence::MacClock;
    let (_, rules) = state(app)?;
    Ok(today_of(&MacClock, &rules, UtcDateTime::now()).0)
}
