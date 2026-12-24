//! Home's Commands page (#231; docs/ux/commands-page.md): every command Hyper ran, what it
//! understood and did, with Undo until midnight for local actions. Read and written only through
//! these commands.

use hyperme_platform::history::{CommandGroup, CommandOutcome, CommandRow, UndoEnd};
use serde::Serialize;
use tauri::AppHandle;

const MAX_LIMIT: usize = 200;

/// One row of the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "CommandRow")]
pub struct RowView {
    pub id: i64,
    pub started_ms: i64,
    /// The dictation it was spoken in, for its trace's stage bars.
    pub history_id: Option<i64>,
    /// What was said (history on only).
    pub said: Option<String>,
    pub tool: String,
    /// "Task", "GitHub issue", "Edit".
    pub label: String,
    pub field: Option<String>,
    /// `local`, `outside`, `read` or `edit`.
    pub class: String,
    /// `done`, `confirmed`, `dropped`, `undone`, `failed` or `took_too_long`; `unknown` for an
    /// outcome a newer build wrote.
    pub outcome: String,
    pub link: Option<String>,
    pub can_undo: bool,
    /// The tool call's fields as JSON, for Hyper understood and Show details.
    pub fields: Option<String>,
    /// The steps in plain words.
    pub steps: Vec<String>,
    /// The row this command retried, if it is a retry.
    pub retry_of: Option<i64>,
}

impl From<CommandRow> for RowView {
    fn from(c: CommandRow) -> Self {
        RowView {
            id: c.id,
            started_ms: c.started_ms,
            history_id: c.history_id,
            said: c.said,
            tool: c.tool,
            label: c.label,
            field: c.field,
            class: c.class,
            outcome: c
                .outcome
                .map_or("unknown", CommandOutcome::as_str)
                .to_owned(),
            link: c.link,
            can_undo: c.can_undo,
            fields: c.fields,
            steps: c
                .steps
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default(),
            retry_of: c.retry_of,
        }
    }
}

/// The page's filter by name: `all`, `done` or `needs_look`.
fn group(name: &str) -> CommandGroup {
    match name {
        "done" => CommandGroup::Done,
        "needs_look" => CommandGroup::NeedsLook,
        _ => CommandGroup::All,
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// A page of commands, newest first, older than `before` (`[started_ms, id]` of the last row).
#[tauri::command(async)]
#[specta::specta]
pub fn commands_page(
    app: AppHandle,
    before: Option<(i64, i64)>,
    limit: usize,
    filter: String,
    query: String,
) -> Result<Vec<RowView>, String> {
    let now = now_ms();
    crate::runtime::with_history(&app, |h| {
        h.commands(before, limit.min(MAX_LIMIT), group(&filter), &query, now)
    })
    .map(|rows| rows.into_iter().map(RowView::from).collect())
}

/// What Undo did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum UndoOutcome {
    Undone,
    /// A task was changed since: the page asks "Edited since. Undo anyway?" (AC-5).
    EditedSince,
    /// "Undo anyway" found nothing it may change (every task gone, replaced or finished since):
    /// nothing was changed and the row offers Undo no more.
    NothingLeft,
}

/// Undo on a row (spec 27, R-15a, C-5): the command's undo record, until midnight; `anyway`
/// after "Edited since. Undo anyway?".
#[tauri::command(async)]
#[specta::specta]
pub async fn command_undo(app: AppHandle, id: i64, anyway: bool) -> Result<UndoOutcome, String> {
    use hyperme_core::commands::task_actions::{self, Undo, UndoError};
    // Mark, then apply, then end: the record stays in the history until the end, so a quit
    // between the two stores loses nothing, and the next Undo retries it.
    let take = crate::runtime::with_history_mut(&app, |h| h.begin_command_undo(id, now_ms()))?
        .ok_or("Undo is not available for this command any more")?;
    let end = |app: &AppHandle, end: UndoEnd| {
        crate::runtime::with_history_mut(app, |h| h.end_command_undo(id, end))
    };
    let Ok(undo) = serde_json::from_str::<Undo>(&take.record) else {
        end(&app, UndoEnd::Kept)?;
        return Err("The undo record is unreadable".into());
    };
    // Spec 12 R-14: a fact told to Hyper is taken back in the knowledge folder, whether daily tasks
    // are on or not.
    if let Undo::Remembered(changes) = undo {
        let undone = crate::remember_card::undo(&app, changes).await;
        end(
            &app,
            match &undone {
                Ok(()) => UndoEnd::Undone,
                Err(_) => UndoEnd::Kept,
            },
        )?;
        return undone.map(|()| UndoOutcome::Undone);
    }
    let Some(store) = crate::tasks::shared_store(&app) else {
        end(&app, UndoEnd::Kept)?;
        return Err("Daily tasks are off".into());
    };
    // A retry runs with force: the steps an earlier run already did are skipped.
    let result = if anyway || take.retry {
        task_actions::undo_anyway(undo, &*store).await
    } else {
        task_actions::undo(undo, &*store).await
    };
    let outcome = match result {
        Ok(()) => UndoOutcome::Undone,
        Err(UndoError::NothingLeft) if take.retry => UndoOutcome::Undone,
        Err(UndoError::NothingLeft) => UndoOutcome::NothingLeft,
        Err(UndoError::EditedSince) => UndoOutcome::EditedSince,
        Err(UndoError::Store(e)) => {
            end(&app, UndoEnd::Kept)?;
            return Err(e.to_string());
        }
    };
    end(
        &app,
        match outcome {
            UndoOutcome::Undone => UndoEnd::Undone,
            UndoOutcome::NothingLeft => UndoEnd::NothingLeft,
            UndoOutcome::EditedSince => UndoEnd::Kept,
        },
    )?;
    if outcome == UndoOutcome::Undone {
        // An undone add is no longer new: Home, its dot and the mark on Hyper follow.
        crate::tasks::today_changed(&app);
    }
    Ok(outcome)
}

/// Drops the commands' undo records at each local midnight (spec 27, R-15a), with history on
/// or off. A light timer rather than a scheduler job: a new job kind would be stored in the
/// task store's job table, which an older HyperMe refuses to read. It wakes at the next
/// midnight or every 10 minutes, whichever is first, so a Mac that slept past midnight catches
/// up within 10 minutes; each wake is one UPDATE that matches nothing on most days.
pub fn start_undo_expiry(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let next = crate::runtime::with_history(&app, |h| Ok(h.next_undo_expiry_ms()))
                .unwrap_or_else(|_| now_ms() + 600_000);
            let wait = (next - now_ms()).clamp(1_000, 600_000);
            tokio::time::sleep(std::time::Duration::from_millis(wait as u64)).await;
            let _ = crate::runtime::with_history_mut(&app, |h| h.expire_command_undo());
        }
    });
}

/// Retry on a row that failed, took too long or was dropped (#231, AC-6): what was said is
/// worked out again and shown behind the card's ↵; it never saves at once. Needs the words, so
/// not with history off.
#[tauri::command(async)]
#[specta::specta]
pub async fn command_retry(app: AppHandle, id: i64) -> Result<(), String> {
    let row = crate::runtime::with_history(&app, |h| h.command(id, now_ms()))?
        .ok_or("This command is no longer in the list")?;
    let retryable = matches!(
        row.outcome,
        Some(CommandOutcome::Failed | CommandOutcome::TookTooLong | CommandOutcome::Dropped)
    );
    if !retryable {
        return Err("Only a command that did not go through can be retried".into());
    }
    if !crate::runtime::history_enabled(&app) {
        return Err("History is off, so Retry does not send the words again".into());
    }
    let words = row
        .said
        .ok_or("History is off, so the words were not kept")?;
    // A ticket or an event may exist already: the first attempt may have made it (spec 232 R-30).
    let ticket = [
        hyperme_core::commands::ticket::CREATE_TICKET,
        hyperme_core::commands::event::CREATE_EVENT,
    ]
    .contains(&row.tool.as_str());
    crate::voice_commands::retry(&app, words, id, ticket).await
}

/// A command's own stage bars (spec 27 R-29): its trace by the key the row keeps, never the
/// trace its history id points at now (review of PR 365).
#[tauri::command(async)]
#[specta::specta]
pub fn command_trace(
    app: AppHandle,
    id: i64,
) -> Result<Option<crate::diagnostics::TraceView>, String> {
    let Some(key) = crate::runtime::with_history(&app, |h| h.command(id, now_ms()))?
        .and_then(|row| row.trace_key)
    else {
        return Ok(None);
    };
    let Some(store) = crate::runtime::trace_store(&app) else {
        return Ok(None);
    };
    let trace = store.trace_by_key(key).map_err(|e| e.to_string())?;
    Ok(trace.map(crate::diagnostics::trace_view))
}

/// Deletes a command's row.
#[tauri::command(async)]
#[specta::specta]
pub fn command_delete(app: AppHandle, id: i64) -> Result<(), String> {
    crate::runtime::with_history_mut(&app, |h| h.delete_command(id))
}

#[cfg(test)]
mod tests {
    /// The page's filter names map to the groups (docs/ux/commands-page.md, AC-2).
    #[test]
    fn filter_names() {
        use hyperme_platform::history::CommandGroup;
        assert_eq!(super::group("done"), CommandGroup::Done);
        assert_eq!(super::group("needs_look"), CommandGroup::NeedsLook);
        assert_eq!(super::group("all"), CommandGroup::All);
        assert_eq!(super::group("anything"), CommandGroup::All);
    }
}
