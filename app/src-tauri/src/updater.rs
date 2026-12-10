//! Runs "Check for updates…" with Tauri's updater plugin (docs/RELEASING.md). The plugin checks
//! the signed `latest.json` of the newest GitHub release, verifies the download against the
//! public key in `tauri.conf.json`, replaces HyperMe.app and restarts it. `update.rs` decides
//! what the menu line says and what a click does.
//!
//! A test copy never updates (#750): `menu_item` does not register the plugin there, the line
//! says updates are off, and a click does nothing. Generic over the runtime only so tests drive
//! the real menu item and plugin choice through Tauri's mock runtime.

use std::sync::{Mutex, PoisonError};

use tauri::menu::MenuItem;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::update::{self, Action, State};

/// The menu line, where the update stands, and the update found by the last check.
pub struct Updates<R: Runtime> {
    item: MenuItem<R>,
    inner: Mutex<(State, Option<Update>)>,
}

/// Whether this process may use the updater at all: never a test copy (#750).
fn wanted() -> bool {
    !crate::install::running_test_copy()
}

/// Where updates stand at launch: off in a test copy.
fn first_state() -> State {
    if wanted() {
        State::Idle
    } else {
        State::TestCopy
    }
}

/// The menu line's id.
pub const MENU_ID: &str = "update";

/// The menu's update line, kept so clicks can change it. In the installed app this also
/// registers the updater plugin; a test copy never registers it, so nothing it does can replace a
/// bundle or restart into one beside the installed app (#750).
pub fn menu_item<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<MenuItem<R>> {
    let state = first_state();
    if state != State::TestCopy {
        app.plugin(tauri_plugin_updater::Builder::new().build())?;
    }
    let line = update::line(&state);
    let item = MenuItem::with_id(app, MENU_ID, line.text, line.enabled, None::<&str>)?;
    app.manage(Updates {
        item: item.clone(),
        inner: Mutex::new((state, None)),
    });
    Ok(item)
}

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

fn current<R: Runtime>(app: &AppHandle<R>) -> State {
    let updates = app.state::<Updates<R>>();
    let inner = updates.inner.lock().unwrap_or_else(PoisonError::into_inner);
    inner.0.clone()
}

fn set<R: Runtime>(app: &AppHandle<R>, state: State, found: Option<Option<Update>>) {
    let updates = app.state::<Updates<R>>();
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

fn check<R: Runtime>(app: AppHandle<R>) {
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

/// The update the last check found, taken for installing; none in a test copy, which leaves the
/// line as it is (#750).
fn take_found<R: Runtime>(app: &AppHandle<R>) -> Option<Update> {
    if !wanted() {
        return None;
    }
    let found = {
        let updates = app.state::<Updates<R>>();
        let mut inner = updates.inner.lock().unwrap_or_else(PoisonError::into_inner);
        inner.1.take()
    };
    if found.is_none() {
        set(app, State::Idle, None);
    }
    found
}

fn install(app: AppHandle) {
    let Some(found) = take_found(&app) else {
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

    /// A mock app whose config carries the real updater settings, so the plugin can start.
    fn app() -> tauri::App<tauri::test::MockRuntime> {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
        let mut context = tauri::test::mock_context(tauri::test::noop_assets());
        context
            .config_mut()
            .plugins
            .0
            .insert("updater".into(), conf["plugins"]["updater"].clone());
        tauri::test::mock_builder()
            .build(context)
            .expect("mock app")
    }

    /// Whether the updater plugin was registered (it manages its state when it starts).
    fn updater_registered<R: Runtime>(app: &AppHandle<R>) -> bool {
        let app = app.clone();
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _ = app.updater_builder();
        }))
        .is_ok()
    }

    /// #750 AC-2: in a test copy the real menu item says updates are off, is disabled, and the
    /// updater plugin is not registered. #841 AC-5: the dev app likewise.
    #[test]
    fn a_test_copys_menu_has_updates_off_and_no_updater() {
        use crate::install::Kind;
        for kind in [Kind::TestCopy, Kind::DevApp] {
            let _forced = forced::kind(kind);
            let app = app();
            let item = menu_item(app.handle()).unwrap();
            assert_eq!(item.text().unwrap(), "Updates are off in a test copy");
            assert!(!item.is_enabled().unwrap());
            assert!(
                !updater_registered(app.handle()),
                "a test copy never registers it: {kind:?}"
            );
            assert_eq!(current(app.handle()), State::TestCopy);
        }
    }

    /// #750 AC-4: the installed app's menu item offers a check and the updater is registered.
    #[test]
    fn the_installed_apps_menu_offers_updates_with_the_updater() {
        let _forced = forced::test_copy(false);
        let app = app();
        let item = menu_item(app.handle()).unwrap();
        assert_eq!(item.text().unwrap(), "Check for updates…");
        assert!(item.is_enabled().unwrap());
        assert!(
            updater_registered(app.handle()),
            "the installed app keeps its updater"
        );
    }

    /// #750 AC-2: a click in any state does nothing in a test copy; the installed app checks and
    /// installs as today (AC-4).
    #[test]
    fn a_click_does_nothing_in_a_test_copy_only() {
        {
            let _forced = forced::test_copy(true);
            for state in [
                State::Idle,
                State::Available("9.9.9".into()),
                State::UpToDate,
            ] {
                assert_eq!(action_now(&state), Action::Nothing, "{state:?}");
            }
        }
        let _forced = forced::test_copy(false);
        assert_eq!(action_now(&State::Idle), Action::Check);
        assert_eq!(
            action_now(&State::Available("9.9.9".into())),
            Action::Install
        );
    }

    /// #750 AC-2, the second line: asked directly, a test copy's check and install change
    /// nothing (no "Checking…", no update taken), and never reach the updater.
    #[test]
    fn a_test_copys_check_and_install_change_nothing() {
        let _forced = forced::test_copy(true);
        let app = app();
        menu_item(app.handle()).unwrap();
        check(app.handle().clone());
        assert_eq!(current(app.handle()), State::TestCopy, "check");
        assert!(take_found(app.handle()).is_none());
        assert_eq!(current(app.handle()), State::TestCopy, "install");
    }
}
