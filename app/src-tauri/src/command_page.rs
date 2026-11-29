//! Home's Commands page (#231; docs/ux/commands-page.md): every command Hyper ran, what it
//! understood and did, with Undo until midnight for local actions. Read and written only through
//! these commands; behind the 0.2 preview switch.

use hyperme_platform::history::{CommandGroup, CommandOutcome, CommandRow};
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

fn preview_on(app: &AppHandle) -> Result<(), String> {
    if hyperme_core::preview::v0_2_or_off(crate::runtime::config(app).ok().as_deref()) {
        Ok(())
    } else {
        Err("Commands is part of the 0.2 preview".to_owned())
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
    preview_on(&app)?;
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
}

/// Undo on a row (spec 27, R-15a, C-5): the command's undo record, until midnight; `anyway`
/// after "Edited since. Undo anyway?".
#[tauri::command(async)]
#[specta::specta]
pub async fn command_undo(app: AppHandle, id: i64, anyway: bool) -> Result<UndoOutcome, String> {
    use hyperme_core::commands::task_actions::{self, Undo, UndoError};
    preview_on(&app)?;
    let record = crate::runtime::with_history_mut(&app, |h| h.take_command_undo(id, now_ms()))?
        .ok_or("Undo is not available for this command any more")?;
    let give_back = |app: &AppHandle| {
        crate::runtime::with_history_mut(app, |h| h.command_undo_back(id, &record))
    };
    let Ok(undo) = serde_json::from_str::<Undo>(&record) else {
        give_back(&app)?;
        return Err("The undo record is unreadable".into());
    };
    let Some(store) = crate::tasks::shared_store(&app) else {
        give_back(&app)?;
        return Err("Daily tasks are off".into());
    };
    let result = if anyway {
        task_actions::undo_anyway(undo, &*store).await
    } else {
        task_actions::undo(undo, &*store).await
    };
    match result {
        Ok(()) => {
            crate::runtime::with_history_mut(&app, |h| h.command_undone(id))?;
            crate::home::refresh(&app, "home");
            Ok(UndoOutcome::Undone)
        }
        Err(UndoError::EditedSince) => {
            give_back(&app)?;
            Ok(UndoOutcome::EditedSince)
        }
        Err(UndoError::Store(e)) => {
            give_back(&app)?;
            Err(e.to_string())
        }
    }
}

/// Deletes a command's row.
#[tauri::command(async)]
#[specta::specta]
pub fn command_delete(app: AppHandle, id: i64) -> Result<(), String> {
    preview_on(&app)?;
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
