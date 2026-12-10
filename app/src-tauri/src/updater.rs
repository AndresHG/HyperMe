//! Runs "Check for updates…" with Tauri's updater plugin (docs/RELEASING.md). The plugin checks
//! the signed `latest.json` of the newest GitHub release, verifies the download against the
//! public key in `tauri.conf.json`, replaces HyperMe.app and restarts it. `update.rs` decides
//! what the menu line says and what a click does.

use std::sync::{Mutex, PoisonError};

use tauri::menu::MenuItem;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::update::{self, Action, State};

/// The menu line, where the update stands, and the update found by the last check.
pub struct Updates {
    item: MenuItem<tauri::Wry>,
    inner: Mutex<(State, Option<Update>)>,
}

/// Whether this process may use the updater at all: never a test copy (#750). A test copy does
/// not even register the plugin, so nothing it does can replace a bundle or restart into one
/// beside the installed app.
pub fn wanted() -> bool {
    !crate::install::running_test_copy()
}

/// The updater plugin to register, or none in a test copy (#750).
pub fn plugin() -> Option<tauri::plugin::TauriPlugin<tauri::Wry, tauri_plugin_updater::Config>> {
    wanted().then(|| tauri_plugin_updater::Builder::new().build())
}

/// Where updates stand at launch: off in a test copy.
pub fn first_state() -> State {
    if wanted() {
        State::Idle
    } else {
        State::TestCopy
    }
}

/// Keeps the menu line so clicks can update it.
pub fn manage(app: &AppHandle, item: MenuItem<tauri::Wry>) {
    app.manage(Updates {
        item,
        inner: Mutex::new((first_state(), None)),
    });
}

/// The menu line's id.
pub const MENU_ID: &str = "update";

/// A click on the menu line: checks, or installs the update the last check found.
pub fn clicked(app: &AppHandle) {
    let state = current(app);
    match action_now(&state) {
        Action::Check => check(app.clone()),
        Action::Install => install(app.clone()),
        Action::Nothing => {}
    }
}

/// What a click does now: nothing in a test copy, whatever the state says.
fn action_now(state: &State) -> Action {
    if wanted() {
        update::on_click(state)
    } else {
        Action::Nothing
    }
}

fn current(app: &AppHandle) -> State {
    let updates = app.state::<Updates>();
    let inner = updates.inner.lock().unwrap_or_else(PoisonError::into_inner);
    inner.0.clone()
}

fn set(app: &AppHandle, state: State, found: Option<Option<Update>>) {
    let updates = app.state::<Updates>();
    let line = update::line(&state);
    {
        let mut inner = updates.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.0 = state;
        if let Some(found) = found {
            inner.1 = found;
        }
    }
    let _ = updates.item.set_text(line.text);
    let _ = updates.item.set_enabled(line.enabled);
}

fn check(app: AppHandle) {
    if !wanted() {
        return;
    }
    set(&app, State::Checking, Some(None));
    tauri::async_runtime::spawn(async move {
        let result = match app.updater() {
            Ok(updater) => updater.check().await,
            Err(e) => Err(e),
        };
        match result {
            Ok(Some(found)) => {
                let version = found.version.clone();
                set(&app, State::Available(version), Some(Some(found)));
            }
            Ok(None) => set(&app, State::UpToDate, Some(None)),
            Err(e) => set(
                &app,
                State::Failed(update::short_reason(&e.to_string())),
                Some(None),
            ),
        }
    });
}

fn install(app: AppHandle) {
    if !wanted() {
        return;
    }
    let found = {
        let updates = app.state::<Updates>();
        let mut inner = updates.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.1.take()
    };
    let Some(found) = found else {
        set(&app, State::Idle, None);
        return;
    };
    set(&app, State::Downloading(None), None);
    tauri::async_runtime::spawn(async move {
        let mut done: u64 = 0;
        let mut shown = None;
        let progress = app.clone();
        let finished = app.clone();
        let result = found
            .download_and_install(
                move |chunk, total| {
                    done = done.saturating_add(chunk as u64);
                    let percent = update::percent(done, total);
                    // Only when the shown number changes, so the menu is not redrawn per chunk.
                    if percent != shown {
                        shown = percent;
                        set(&progress, State::Downloading(percent), None);
                    }
                },
                move || set(&finished, State::Installing, None),
            )
            .await;
        match result {
            // #375, AC-8: a changed correction in Home asks first. Cancelled, the installed
            // update waits for the next start, and the menu says so.
            Ok(()) => {
                set(&app, State::Installed, None);
                crate::home::end(&app, crate::home::End::Restart);
            }
            Err(e) => set(
                &app,
                State::Failed(update::short_reason(&e.to_string())),
                None,
            ),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::forced;

    /// #750 AC-2: a test copy starts with updates off, and a click in any state does nothing,
    /// so it never checks, downloads or installs.
    #[test]
    fn a_test_copy_has_updates_off() {
        let _forced = forced::test_copy(true);
        assert!(!wanted());
        assert!(
            plugin().is_none(),
            "a test copy never registers the updater"
        );
        assert_eq!(first_state(), State::TestCopy);
        for state in [
            State::Idle,
            State::Available("9.9.9".into()),
            State::UpToDate,
        ] {
            assert_eq!(action_now(&state), Action::Nothing, "{state:?}");
        }
    }

    /// #750 AC-4: the installed app keeps updates as today.
    #[test]
    fn the_installed_app_keeps_updates() {
        let _forced = forced::test_copy(false);
        assert!(wanted());
        assert!(plugin().is_some());
        assert_eq!(first_state(), State::Idle);
        assert_eq!(action_now(&State::Idle), Action::Check);
        assert_eq!(
            action_now(&State::Available("9.9.9".into())),
            Action::Install
        );
    }
}
