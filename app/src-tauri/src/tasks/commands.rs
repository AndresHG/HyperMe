//! The commands the Today page calls.

use super::*;

pub(super) async fn page_now(app: &tauri::AppHandle) -> Result<TodayPage, String> {
    use hyperme_platform::presence::MacClock;
    let (store, rules) = state(app)?;
    let now = UtcDateTime::now();
    let view = load_today(&store, &MacClock, &rules, now).await?;
    let meetings = sync::meetings_on(&*store, view.date, &MacClock)?;
    Ok(today_page(&view, &meetings, now, &MacClock))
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
    let now = UtcDateTime::now();
    let (today, _) = today_of(&hyperme_platform::presence::MacClock, &rules, now);
    add_today(&store, &title, today, ms(now)).await?;
    plan_nudges(&app);
    Ok(())
}

/// What Today asks after a mirrored issue is ticked done (spec 92 slice 11, D-5).
#[derive(Debug, Serialize, specta::Type)]
pub struct CloseOfferView {
    task: TaskId,
    /// "Close AndresHG/HyperMe#350 in GitHub too?"
    question: String,
}

/// The close each offer would send, kept here so the page can only answer yes or no, and a
/// yes sends it at most once.
static CLOSE_OFFERS: std::sync::Mutex<Vec<(TaskId, sync::CloseOffer)>> =
    std::sync::Mutex::new(Vec::new());

/// A row action: `done`, `undone` (the quick sheet's ⌘Z, spec 391), `drop`, `tomorrow`, `keep`,
/// `move` with `value` a `YYYY-MM-DD` day, or `rename` with `value` the new title. Done on a mirrored GitHub issue returns the offer to
/// close it there too.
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
    let now = UtcDateTime::now();
    let (today, _) = today_of(&hyperme_platform::presence::MacClock, &rules, now);
    if action == "undone" {
        let clock = hyperme_platform::presence::MacClock;
        undo_done(&store, id, |at_ms| {
            let at = UtcDateTime::UNIX_EPOCH + time::SignedDuration::milliseconds(at_ms);
            today_of(&clock, &rules, at).0
        })
        .await?;
        plan_nudges(&app);
        return Ok(None);
    }
    let action = match (action.as_str(), value) {
        ("done", _) => Act::Done,
        ("drop", _) => Act::Drop,
        ("tomorrow", _) => Act::Tomorrow,
        ("keep", _) => Act::Keep,
        ("rename", Some(title)) => Act::Rename(title),
        ("move", Some(day)) => Act::Move(parse_day(&day).ok_or(format!("{day} is not a day"))?),
        (other, _) => return Err(format!("{other} is not a task action")),
    };
    act(&store, id, action, today, ms(now)).await?;
    plan_nudges(&app);
    let Some(task) = before else {
        return Ok(None);
    };
    let config = config(&app)?;
    let registry = registry(&app, &config)?;
    let Some(offer) = sync::close_offer(&task, &registry, &config.connectors) else {
        return Ok(None);
    };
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
    std::process::Command::new("open")
        .arg(url)
        .status()
        .map(drop)
        .map_err(|e| e.to_string())
}
