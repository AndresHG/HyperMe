//! The commands the Today page calls.

use super::*;

pub(super) async fn page_now(app: &tauri::AppHandle) -> Result<TodayPage, String> {
    let (store, rules) = state(app)?;
    let now = AppClock.now();
    let view = load_today(&store, &AppClock, &rules, now).await?;
    let meetings = sync::meetings_on(&*store, view.date, &AppClock)?;
    let labels = row_labels(app, &store);
    let mut page = today_page(&view, &meetings, now, &AppClock, &labels);
    page.later = load_later(&store, &AppClock, &rules, now, &labels).await?;
    Ok(page)
}

/// The labels of Today's rows (#1029): the registry's mirroring pulls and the mail cache's
/// senders. With no registry, rows still show, as from an unknown source.
pub(crate) fn row_labels(app: &tauri::AppHandle, store: &SqliteTaskStore) -> RowLabels {
    match connector_registry(app) {
        Ok(registry) => RowLabels::new(&registry, store),
        Err(e) => {
            tracing::warn!("task rows: connector registry: {e}");
            RowLabels::default()
        }
    }
}

/// Each mail pull that mirrors Reply tasks, by server, with its link (spec 381 R-1).
fn mail_pulls(app: &tauri::AppHandle) -> Vec<(String, Option<String>, Option<String>)> {
    let Ok(registry) = connector_registry(app) else {
        return Vec::new();
    };
    registry
        .connectors()
        .iter()
        .flat_map(|c| c.pulls.iter())
        .filter(|p| p.into == "mail" && p.mirror)
        .map(|p| (p.server.clone(), p.link.clone(), p.done_label.clone()))
        .collect()
}

/// Reply on a Reply task in Today (spec 381 R-5, R-9): that thread in Gmail in the browser.
/// Nothing reaches a model and nothing is created.
#[tauri::command]
#[specta::specta]
pub async fn tasks_reply(app: tauri::AppHandle, id: TaskId) -> Result<(), String> {
    let (store, rules) = state(&app)?;
    let pulls = mail_pulls(&app);
    if pulls.is_empty() {
        return Err("Reply needs a mail account".to_owned());
    }
    let now = AppClock.now();
    let view = load_today(&store, &AppClock, &rules, now).await?;
    let link = view
        .lines
        .iter()
        .find(|l| l.id == id)
        .and_then(|l| l.mirror.as_ref())
        .and_then(|m| reply_link(m, &pulls, &*store))
        .ok_or("This task has no mail to reply to")?;
    if !link.starts_with(crate::pill::GMAIL_WEB) {
        return Err("Reply opens Gmail only".to_owned());
    }
    tasks_open_meeting(link)
}

/// Open on a task mirrored from an issue in Today (#1167, AC-2): the issue's page at its source
/// (GitHub, Linear) in the browser, read from the stored task by id, never from the page.
/// Nothing is sent and nothing is created, so there is no preview.
#[tauri::command]
#[specta::specta]
pub async fn tasks_open_issue(app: tauri::AppHandle, id: TaskId) -> Result<(), String> {
    let (store, _) = state(&app)?;
    let task = store
        .task(id)
        .await
        .map_err(|e| e.to_string())?
        .ok_or("No such task")?;
    let link = row_labels(&app, &store)
        .issue_link(&task.source)
        .ok_or("This task has no issue to open")?;
    tasks_open_meeting(link)
}

/// Draft on a Reply task in Today (spec 381 R-9, R-11): reads its thread, writes a reply and
/// shows the preview card on the pill. Nothing is created before ↵, and a saved draft leaves
/// the task open (spec 97, R-27).
#[tauri::command]
#[specta::specta]
pub async fn tasks_draft(app: tauri::AppHandle, id: TaskId) -> Result<(), String> {
    let (store, rules) = state(&app)?;
    let pulls = mail_pulls(&app);
    if pulls.is_empty() {
        return Err("Draft needs a mail account".to_owned());
    }
    let now = AppClock.now();
    let view = load_today(&store, &AppClock, &rules, now).await?;
    let mirror = view
        .lines
        .iter()
        .find(|l| l.id == id)
        .and_then(|l| l.mirror.as_ref())
        .filter(|m| pulls.iter().any(|(server, _, _)| *server == m.name))
        .ok_or("This task has no mail to reply to")?;
    let account = mirror
        .account
        .clone()
        .ok_or("This task has no mail account")?;
    crate::mail_draft::start(
        &app,
        crate::mail_draft::Target {
            account,
            thread: mirror.reference.clone(),
            chat: None,
        },
    );
    Ok(())
}

/// The Today block for Home.
#[tauri::command]
#[specta::specta]
pub async fn home_today(app: tauri::AppHandle) -> Result<TodayPage, String> {
    page_now(&app).await
}

/// "Add a task": a title, for today.
#[tauri::command]
#[specta::specta]
pub async fn tasks_add(app: tauri::AppHandle, title: String) -> Result<(), String> {
    let (store, rules) = state(&app)?;
    let now = AppClock.now();
    let (today, _) = today_of(&AppClock, &rules, now);
    add_today(&store, &title, today, ms(now)).await?;
    plan_nudges(&app);
    // Spec 1049 (#1107): an open native panel's To do shows the new task.
    crate::quick_panel::mac::todo_changed(&app);
    Ok(())
}

/// What Today asks after a mirrored issue is ticked done (spec 92 slice 11, D-5).
#[derive(Debug, Serialize, specta::Type)]
pub struct CloseOfferView {
    pub task: TaskId,
    /// "Close AndresHG/HyperMe#350 in GitHub too?"
    pub question: String,
}

/// The close each offer would send, kept here so the page can only answer yes or no, and a
/// yes sends it at most once.
static CLOSE_OFFERS: std::sync::Mutex<Vec<(TaskId, sync::CloseOffer)>> =
    std::sync::Mutex::new(Vec::new());

/// Drops the close offer of `task`, if any: a yes can no longer close it at the source.
fn forget_close_offer(task: TaskId) {
    CLOSE_OFFERS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .retain(|(id, _)| *id != task);
}

/// How long the tick waits for the issue's state before offering the close anyway.
const CLOSED_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

/// Whether the issue of `task` is already closed at its source (issue #1138): one read with the
/// pull's own check tool, as the sync job makes it, before the offer shows. Any failure, a
/// refusal or a slow answer says "not closed", and the offer shows as it did.
async fn closed_at_source(
    store: &Arc<SqliteTaskStore>,
    registry: &hyperme_core::registry::Registry,
    task: &hyperme_core::tasks::Task,
    offer: &sync::CloseOffer,
) -> bool {
    use hyperme_providers::mcp::McpCaller;
    let connector_id = offer.account.split(':').next().unwrap_or_default();
    let Some(connector) = registry.get(connector_id) else {
        return false;
    };
    let Some(server) = connector.server(&offer.server) else {
        return false;
    };
    let Some(pull) = connector
        .pulls
        .iter()
        .find(|p| p.server == offer.server && p.into == "issues")
    else {
        return false;
    };
    let Ok(Some(remote)) = server::remote_server(connector, server, &offer.account, store) else {
        return false;
    };
    let caller = McpCaller::new(vec![remote], server::review_allowlist(connector, server));
    tokio::time::timeout(
        CLOSED_READ_TIMEOUT,
        sync::issue_is_closed(&caller, task, pull),
    )
    .await
    .unwrap_or(false)
}

/// A to-do was put off or brought back: an open native panel shows it moved, its alert goes or
/// comes, and one rolled over too often no longer waits. The page that asked reads itself again; a
/// `home://refresh` would redraw it from scratch.
pub fn put_off_changed(app: &tauri::AppHandle) {
    crate::quick_panel::mac::todo_changed(app);
    plan_nudges(app);
    crate::waiting_mark::refresh(app);
}

/// Puts the to-dos `ids` off, or brings them back, together. The caller keeps the undo, and says
/// [`put_off_changed`].
pub async fn put_off_now(
    app: &tauri::AppHandle,
    ids: &[TaskId],
    when: When,
) -> Result<PutBack, String> {
    let (store, rules) = state(app)?;
    put_off(&store, ids, when, AppClock.now(), &AppClock, &rules).await
}

/// Those of the to-dos `ids` still open, with their titles.
pub async fn still_open(app: &tauri::AppHandle, ids: &[TaskId]) -> Vec<(TaskId, String)> {
    let Ok((store, _)) = state(app) else {
        return Vec::new();
    };
    let tasks = open_tasks(&store, ids).await.unwrap_or_default();
    tasks.into_iter().map(|t| (t.id, t.title)).collect()
}

/// ⌘Z on the Done card of an alert's Later (specs/1291-alerts, R-23), or why it did not work.
pub async fn put_back_now(app: &tauri::AppHandle, back: PutBack) -> Result<(), String> {
    use hyperme_core::commands::task_actions::UndoError;
    let (store, _) = state(app)?;
    put_back(&store, back).await.map_err(|why| match why {
        UndoError::EditedSince | UndoError::NothingLeft => CHANGED_SINCE.to_owned(),
        UndoError::Store(why) => why.to_string(),
    })?;
    put_off_changed(app);
    Ok(())
}

/// What a row's action of "Remind me later" asks for; `None` for any other action.
fn when_of(action: &str, value: Option<&str>) -> Result<Option<When>, String> {
    Ok(match (action, value) {
        ("remind", Some(key)) => Some(When::Choice(
            key.parse::<u8>()
                .map_err(|_| format!("{key} is not a choice"))?,
        )),
        ("remind_words", Some(words)) => Some(When::Words(words.to_owned())),
        ("remind_day", Some(day)) => Some(When::Day(
            parse_day(day).ok_or(format!("{day} is not a day"))?,
        )),
        ("bring_back", _) => Some(When::Now),
        _ => None,
    })
}

/// A row's action of "Remind me later" on the to-dos `ids`, one or several asked about together
/// (R-25), with the undo kept under the first. Whether `action` was one.
pub async fn remind(
    app: &tauri::AppHandle,
    ids: &[TaskId],
    action: &str,
    value: Option<&str>,
) -> Result<bool, String> {
    let (Some(when), Some(first)) = (when_of(action, value)?, ids.first()) else {
        return Ok(false);
    };
    keep_put_back(*first, put_off_now(app, ids, when).await?);
    put_off_changed(app);
    Ok(true)
}

/// The choices of "Remind me later" now, each with its time (specs/1291-alerts, R-20).
#[tauri::command(async)]
#[specta::specta]
pub fn tasks_remind_choices(app: tauri::AppHandle) -> Result<Vec<RemindChoice>, String> {
    let (_, rules) = state(&app)?;
    Ok(remind_choices(AppClock.now(), &AppClock, &rules))
}

/// A row action: `done`, `undone` (the quick sheet's ⌘Z, spec 391), `drop`, `keep`, `move` with
/// `value` a `YYYY-MM-DD` day, or `rename` with `value` the new title. Done on a mirrored GitHub
/// issue returns the offer to close it there too. "Remind me later" (specs/1291-alerts): `remind`
/// with the digit of a choice, `remind_words` with typed words, `remind_day` with a `YYYY-MM-DD`
/// day, `bring_back`, and `put_back`, the ⌘Z of any of these.
#[tauri::command]
#[specta::specta]
pub async fn tasks_act(
    app: tauri::AppHandle,
    id: TaskId,
    action: String,
    value: Option<String>,
) -> Result<Option<CloseOfferView>, String> {
    let (store, rules) = state(&app)?;
    let done = action == "done";
    let before = if done {
        store
            .open()
            .await
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|t| t.id == id)
    } else {
        None
    };
    let now = AppClock.now();
    let (today, _) = today_of(&AppClock, &rules, now);
    if action == "undone" {
        let clock = AppClock;
        let (today, _) = today_of(&clock, &rules, AppClock.now());
        undo_done(&store, id, today, |at_ms| {
            let at = UtcDateTime::UNIX_EPOCH + time::SignedDuration::milliseconds(at_ms);
            today_of(&clock, &rules, at).0
        })
        .await?;
        // The task is open again: its "Close … too?" offer no longer applies (review of PR 446).
        forget_close_offer(id);
        plan_nudges(&app);
        crate::waiting_mark::refresh(&app);
        return Ok(None);
    }
    let day = |day: &str| parse_day(day).ok_or(format!("{day} is not a day"));
    if action == "put_back" {
        put_back_kept(&store, id).await?;
        put_off_changed(&app);
        return Ok(None);
    }
    if remind(&app, &[id], &action, value.as_deref()).await? {
        return Ok(None);
    }
    let action = match (action.as_str(), value) {
        ("done", _) => Act::Done,
        ("drop", _) => Act::Drop,
        ("keep", _) => Act::Keep,
        ("rename", Some(title)) => Act::Rename(title),
        ("move", Some(text)) => Act::Move(day(&text)?),
        (other, _) => return Err(format!("{other} is not a task action")),
    };
    act(&store, id, action, today, ms(now)).await?;
    plan_nudges(&app);
    // A rolled-over task kept, moved or dropped no longer waits (spec 391, slice 5).
    crate::waiting_mark::refresh(&app);
    let Some(task) = before else {
        return Ok(None);
    };
    let config = config(&app)?;
    let registry = registry(&app, &config)?;
    let Some(offer) = sync::close_offer(&task, &registry, &config.connectors) else {
        return Ok(None);
    };
    // #1138: nothing to offer for an issue that is already closed at the source.
    if closed_at_source(&store, &registry, &task, &offer).await {
        forget_close_offer(id);
        return Ok(None);
    }
    // The read took time: a ⌘Z meanwhile opened the task again, so the offer no longer applies.
    let still_done = store
        .task(id)
        .await
        .map_err(|e| e.to_string())?
        .is_some_and(|t| t.status == hyperme_core::tasks::Status::Done);
    if !still_done {
        return Ok(None);
    }
    let view = CloseOfferView {
        task: id,
        question: offer.question.clone(),
    };
    let mut offers = CLOSE_OFFERS.lock().unwrap_or_else(|p| p.into_inner());
    offers.retain(|(task, _)| *task != id);
    offers.push((id, offer));
    // Offers nobody answered are dropped, oldest first.
    let extra = offers.len().saturating_sub(20);
    offers.drain(..extra);
    Ok(Some(view))
}

/// ↵ on "Close … in GitHub too?" (D-5): sends the one close, never retried (spec 27 R-16).
/// Not now forgets the offer. Returns what the row says after.
#[tauri::command]
#[specta::specta]
pub async fn tasks_close_at_source(
    app: tauri::AppHandle,
    task: TaskId,
    close: bool,
) -> Result<String, String> {
    let offer = {
        let mut offers = CLOSE_OFFERS.lock().unwrap_or_else(|p| p.into_inner());
        let at = offers.iter().position(|(id, _)| *id == task);
        at.map(|at| offers.remove(at).1)
    };
    let Some(offer) = offer else {
        return Err("This offer has already been answered".to_owned());
    };
    if !close {
        return Ok(String::new());
    }
    let (store, _) = state(&app)?;
    let config = config(&app)?;
    let registry = registry(&app, &config)?;
    let connector_id = offer.account.split(':').next().unwrap_or_default();
    let connector = registry
        .get(connector_id)
        .ok_or_else(|| format!("{connector_id} is not connected"))?;
    let server = connector
        .server(&offer.server)
        .ok_or_else(|| format!("{} has no server {}", connector.name, offer.server))?;
    let remote = server::remote_server(connector, server, &offer.account, &store)?
        .ok_or("the server is not remote")?;
    let serde_json::Value::Object(arguments) = offer.arguments else {
        return Err("the close has no arguments".to_owned());
    };
    let result = remote
        .call_tool(
            &offer.tool,
            Some(arguments),
            std::slice::from_ref(&offer.tool),
        )
        .await
        .map_err(|e| e.to_string())?;
    if result.is_error == Some(true) {
        return Err(format!("{} did not close it", connector.name));
    }
    Ok(format!("Closed in {}", connector.name))
}

/// Opens a meeting's link in the browser; only web links.
#[tauri::command]
#[specta::specta]
pub fn tasks_open_meeting(url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only web links open from Home".to_owned());
    }
    #[cfg(feature = "rig")]
    if crate::rig::record_opened(&url) {
        return Ok(());
    }
    hyperme_core::tools::command(hyperme_core::tools::Tool::Open)
        .arg(url)
        .status()
        .map(drop)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod offer_tests {
    use super::*;

    /// Review of PR 446: ⌘Z on a done task drops its "Close … in GitHub too?" offer, so a late
    /// yes from the sheet or Home cannot close the issue of a task that is open again; other
    /// tasks' offers stay.
    #[test]
    fn undoing_done_forgets_the_close_offer() {
        let offer = |question: &str| sync::CloseOffer {
            question: question.to_owned(),
            account: "github".to_owned(),
            server: "github".to_owned(),
            tool: "update_issue".to_owned(),
            arguments: serde_json::json!({}),
        };
        {
            let mut offers = CLOSE_OFFERS.lock().unwrap();
            offers.push((9001, offer("Close #1 in GitHub too?")));
            offers.push((9002, offer("Close #2 in GitHub too?")));
        }
        forget_close_offer(9001);
        let offers = CLOSE_OFFERS.lock().unwrap();
        assert!(!offers.iter().any(|(id, _)| *id == 9001));
        assert!(offers.iter().any(|(id, _)| *id == 9002));
    }
}
