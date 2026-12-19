//! What the quick sheet reads from the task list (specs/391-dot-quick-sheet, slice 2): Home's
//! own Today block, cut to what the sheet shows, the stale tasks that wait for the owner, and the
//! connector servers saved as "Needs your OK". One snapshot of the task store per read, the same
//! query as Home's Today; nothing new is asked of the store (D-7, R-28).

use std::collections::HashMap;

use hyperme_core::sheet::{ConnectorWait, StaleWait};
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

/// What one snapshot of the task store gives the sheet: the Today tab, the stale tasks, and the
/// mail thread each Reply task mirrors (account, thread id), for the native panel's Not now
/// (spec 1049, 5.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetTasks {
    pub today: SheetToday,
    pub stale: Vec<StaleWait>,
    pub threads: Vec<(TaskId, String, String)>,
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

/// The tasks rolled over too often, as waiting items (spec 92, R-14), in Today's order, with
/// their creation time: the store keeps no time for "became stale".
pub fn stale_waits(view: &TodayView, snapshot: &[Task]) -> Vec<StaleWait> {
    let created: HashMap<TaskId, i64> = snapshot.iter().map(|t| (t.id, t.created_at)).collect();
    view.stale
        .iter()
        .map(|line| StaleWait {
            task: line.id,
            title: line.title.clone(),
            at_ms: created.get(&line.id).copied().unwrap_or_default(),
        })
        .collect()
}

/// The mail thread of each Reply task in `replies`, from the lines that mirror it with their
/// account: (task, account, thread id).
pub fn mail_threads(view: &TodayView, replies: &[TaskId]) -> Vec<(TaskId, String, String)> {
    view.lines
        .iter()
        .filter(|l| replies.contains(&l.id))
        .filter_map(|l| {
            let m = l.mirror.as_ref()?;
            Some((l.id, m.account.clone()?, m.reference.clone()))
        })
        .collect()
}

/// The sheet's Today tab and the stale tasks from one snapshot and today's meetings: Today is
/// built once, the way Home builds it ([`today_page`]).
pub fn sheet_tasks(
    snapshot: &[Task],
    at: &Now,
    meetings: &[sync::Meeting],
    now: UtcDateTime,
    zone: &dyn Zone,
    limit: usize,
    labels: &RowLabels,
) -> SheetTasks {
    let view = brief::today(snapshot, at);
    let page = today_page(&view, meetings, now, zone, labels);
    let replies: Vec<TaskId> = page
        .lines
        .iter()
        .filter(|l| l.reply)
        .map(|l| l.id)
        .collect();
    SheetTasks {
        stale: stale_waits(&view, snapshot),
        threads: mail_threads(&view, &replies),
        today: limit_today(page, limit),
    }
}

/// [`sheet_tasks`] from the store now: one snapshot, and today's meetings from the calendar
/// cache.
pub(crate) async fn sheet_tasks_now(
    app: &tauri::AppHandle,
    limit: usize,
) -> Result<SheetTasks, String> {
    use hyperme_platform::presence::MacClock;
    let (store, rules) = state(app)?;
    let now = UtcDateTime::now();
    let (snapshot, at) = load_snapshot(&store, &MacClock, &rules, now).await?;
    let meetings = sync::meetings_on(&*store, at.today, &MacClock)?;
    // A read for the stale count alone (limit 0, the waiting mark) shows no rows: no labels.
    let labels = if limit > 0 {
        row_labels(app, &store)
    } else {
        RowLabels::default()
    };
    Ok(sheet_tasks(
        &snapshot, &at, &meetings, now, &MacClock, limit, &labels,
    ))
}

/// The servers saved as "Needs your OK" (spec 166, R-8), for the servers this version reads;
/// none when the config or the registry cannot be read.
pub(crate) fn needs_ok_now(app: &tauri::AppHandle) -> Vec<ConnectorWait> {
    let read = || -> Result<Vec<ConnectorWait>, String> {
        let (store, _) = state(app)?;
        let config = config(app)?;
        let registry = registry(app, &config)?;
        Ok(hyperme_core::sheet::needs_ok_waits(
            &registry,
            &config.connectors,
            &*store,
        ))
    };
    read().unwrap_or_else(|e| {
        tracing::warn!("quick sheet: connector states: {e}");
        Vec::new()
    })
}

/// When today ends as [`today_now`] counts it: the next day's start (local midnight with the
/// default day start), as Unix milliseconds. The quick panel's header reads again then.
pub(crate) fn next_day_starts_ms(app: &tauri::AppHandle) -> Result<i64, String> {
    use hyperme_platform::presence::MacClock;
    let (_, rules) = state(app)?;
    let now = UtcDateTime::now();
    let (today, _) = today_of(&MacClock, &rules, now);
    let next = today.next_day().ok_or("today is the last day")?;
    let offset = MacClock.offset_at(now + time::Duration::DAY);
    Ok(ms(rules.starts_at(next).assume_offset(offset).to_utc()))
}

/// When today began as [`today_now`] counts it, as Unix milliseconds, and the local offset now:
/// the quick panel's mail rows write their age against it ([`crate::panel_todo::mail_age`]).
pub(crate) fn today_starts_ms(app: &tauri::AppHandle) -> Result<(i64, time::UtcOffset), String> {
    use hyperme_platform::presence::MacClock;
    let (_, rules) = state(app)?;
    let now = UtcDateTime::now();
    let (_, began) = today_of(&MacClock, &rules, now);
    Ok((began, MacClock.offset_at(now)))
}

/// Today's local day, with the day start of the task rules (`01:00` is still yesterday).
pub(crate) fn today_now(app: &tauri::AppHandle) -> Result<Date, String> {
    use hyperme_platform::presence::MacClock;
    let (_, rules) = state(app)?;
    Ok(today_of(&MacClock, &rules, UtcDateTime::now()).0)
}
