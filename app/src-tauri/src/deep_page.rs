//! Settings, Deep tasks (specs/507-check-it, R-1 to R-11): what the page shows, the check it asks for,
//! the folders and the switch. Looking starts no program (R-2).

use std::path::{Path, PathBuf};

use hyperme_core::config::{
    Config, ConfigError, FolderRefused, MOST_PROJECTS, add_deep_folder, remove_deep_project,
    set_deep_runs,
};
use hyperme_core::config_file::ConfigFile;
use hyperme_deep_check::contract::Limits;
use hyperme_platform::agent::macos_will_ask;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use crate::deep_check::{self, KNOWS, Knows, NotUsed, State};
use crate::{deep_draft, events, runtime};

/// What HyperMe knows of the user's Claude Code (R-4).
#[derive(Debug, PartialEq, Serialize, specta::Type)]
#[serde(tag = "is", rename_all = "kebab-case")]
pub enum DeepClaude {
    NotInstalled,
    /// `may_ask`: the file has macOS's download mark, so macOS may ask before it opens (R-17).
    NotChecked {
        may_ask: bool,
    },
    Checking {
        may_ask: bool,
    },
    Passed {
        version: String,
        path: String,
    },
    /// `why`: the words of each group with a row that does not hold (R-5).
    DidNotPass {
        version: String,
        why: Vec<String>,
    },
    BrokeARule {
        version: String,
    },
    StartedWrong {
        version: String,
    },
    NotFinished,
    MacosKeptItShut,
    CannotStartSafely,
}

/// One project of the config: a folder added on the page, or written by hand, maybe with several.
#[derive(Debug, PartialEq, Serialize, specta::Type)]
pub struct DeepFolder {
    pub name: String,
    pub path: String,
}

#[derive(Debug, PartialEq, Serialize, specta::Type)]
pub struct DeepTasks {
    pub claude: DeepClaude,
    pub folders: Vec<DeepFolder>,
    pub most_folders: u32,
    pub on: bool,
}

fn claude(knows: &Knows, program: Option<&Path>) -> DeepClaude {
    let Some(program) = program else {
        return DeepClaude::NotInstalled;
    };
    let may_ask = || macos_will_ask(program).unwrap_or(false);
    match knows.state(program) {
        State::NotChecked => DeepClaude::NotChecked { may_ask: may_ask() },
        State::Checking => DeepClaude::Checking { may_ask: may_ask() },
        State::Passed(passed) => DeepClaude::Passed {
            version: passed.version().to_owned(),
            path: passed.program().display().to_string(),
        },
        State::Not(why) => match why {
            NotUsed::DidNotPass { version, why } => DeepClaude::DidNotPass {
                version,
                why: why.into_iter().map(str::to_owned).collect(),
            },
            NotUsed::BrokeARule(version) => DeepClaude::BrokeARule { version },
            NotUsed::StartedWrong(version) => DeepClaude::StartedWrong { version },
            NotUsed::NotFinished => DeepClaude::NotFinished,
            NotUsed::KeptShut => DeepClaude::MacosKeptItShut,
            NotUsed::NotLetGo => DeepClaude::CannotStartSafely,
        },
    }
}

fn page(knows: &Knows, program: Option<&Path>, config: &Config) -> DeepTasks {
    let folder = |project: &hyperme_core::config::DeepProject| DeepFolder {
        name: project.name.clone(),
        path: project.folders.join(", "),
    };
    DeepTasks {
        claude: claude(knows, program),
        folders: config.deep_runs.projects.iter().map(folder).collect(),
        most_folders: MOST_PROJECTS as u32,
        on: config.deep_runs.enabled,
    }
}

/// Turns deep tasks on or off. On needs a check that counts and a folder; off always works (R-10).
fn turned(
    knows: &Knows,
    program: Option<&Path>,
    file: &ConfigFile,
    on: bool,
) -> Result<(), String> {
    if on && program.and_then(|program| knows.passed(program)).is_none() {
        return Err("Check Claude Code first.".to_owned());
    }
    let written = file.rewrite_deep_runs(|text| set_deep_runs(text, on));
    written.map(drop).map_err(|e| e.to_string())
}

/// Adds the folder to the config, or says why not in the page's words (R-8).
fn added(file: &ConfigFile, folder: &Path, home: &Path, ours: &[&Path]) -> Result<(), String> {
    let mut refused = None;
    let written = file.rewrite_deep_runs(|text| {
        add_deep_folder(text, folder, home, ours).map_err(|why| match why {
            FolderRefused::Config(error) => error,
            why => ConfigError::Parse {
                path: folder.to_owned(),
                message: refused.insert(why.to_string()).clone(),
            },
        })
    });
    written
        .map(drop)
        .map_err(|e| refused.unwrap_or_else(|| e.to_string()))
}

/// At launch: an open page hears of each change of what is known. The check's own thread says it, also
/// while quitting waits for that thread, so it must never wait for the main one. `emit_to` does not,
/// unless Tauri's `tracing` feature is on.
pub fn follow(app: &AppHandle) {
    let app = app.clone();
    KNOWS.on_change(move || {
        let _ = events::DeepTasksChanged.emit_to(&app, crate::home::HOME);
    });
}

/// What the page shows. It only looks for the file (R-2).
#[tauri::command(async)]
#[specta::specta]
pub fn deep_tasks_view(app: AppHandle) -> Result<DeepTasks, String> {
    let config = runtime::config(&app).map_err(|e| e.to_string())?;
    let program = deep_draft::installed(&app, &config);
    Ok(page(&KNOWS, program.as_deref(), &config))
}

/// Check it: begins the check. How it goes comes with the event (R-4).
#[tauri::command(async)]
#[specta::specta]
pub fn deep_tasks_check(app: AppHandle) -> Result<(), String> {
    let Some(alone) = KNOWS.alone_now() else {
        // One that Deep task began is the same check.
        return match KNOWS.checking() {
            true => Ok(()),
            false => Err("A deep task is running. Check it when it ends.".to_owned()),
        };
    };
    let config = runtime::config(&app).map_err(|e| e.to_string())?;
    // Gone since the page looked, which then looks again.
    if let Some(program) = deep_draft::installed(&app, &config) {
        let place = deep_check::place(&runtime::data_dir(&app));
        KNOWS.check(alone, &program, place, Limits::default());
    }
    Ok(())
}

/// Cancel. The state is a "not checked" afterwards (R-7).
#[tauri::command(async)]
#[specta::specta]
pub fn deep_tasks_cancel() {
    KNOWS.cancel();
}

/// macOS's own folder panel: the folder chosen there, if one was.
#[tauri::command]
#[specta::specta]
pub async fn deep_tasks_pick_folder(app: AppHandle) -> Result<Option<PathBuf>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |folder| {
        let _ = tx.send(folder);
    });
    let folder = rx.await.ok().flatten();
    let folder = folder.map(|folder| folder.into_path().map_err(|e| e.to_string()));
    folder.transpose()
}

/// Adds the folder chosen in the panel, judged by its real path (R-8).
#[tauri::command(async)]
#[specta::specta]
pub fn deep_tasks_add_folder(app: AppHandle, folder: PathBuf) -> Result<(), String> {
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let file = runtime::config_file(&app);
    let (knowledge, _) = crate::remember_card::places(&app)?;
    added(
        &file,
        &folder,
        &home,
        &[&runtime::data_dir(&app), &knowledge],
    )
}

/// Takes the project out. Without one left the switch goes off (R-10).
#[tauri::command(async)]
#[specta::specta]
pub fn deep_tasks_remove_folder(app: AppHandle, name: String) -> Result<(), String> {
    let file = runtime::config_file(&app);
    let written = file.rewrite_deep_runs(|text| remove_deep_project(text, &name));
    written.map(drop).map_err(|e| e.to_string())
}

/// The switch: on needs a check that counts and a folder (R-10).
#[tauri::command(async)]
#[specta::specta]
pub fn deep_tasks_turn(app: AppHandle, on: bool) -> Result<(), String> {
    let config = runtime::config(&app).map_err(|e| e.to_string())?;
    let program = deep_draft::installed(&app, &config);
    turned(&KNOWS, program.as_deref(), &runtime::config_file(&app), on)
}

#[cfg(test)]
mod tests;
