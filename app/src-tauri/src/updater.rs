//! Runs "Check for updates…" with Tauri's updater plugin (docs/RELEASING.md). The plugin checks
//! the signed `latest.json` of the newest GitHub release, verifies the download against the
//! public key in `tauri.conf.json`, replaces HyperMe.app and restarts it. `update.rs` decides
//! what the menu line says and what a click does.
//!
//! The download is held in memory until no meeting is open, then installed, and HyperMe restarts
//! once none is (spec 1293, R-17). [`meeting_changed`] goes on with it: nothing is polled.
//!
//! A test copy never updates (#750): `menu_item` does not register the plugin there, the line
//! says updates are off, and a click does nothing. Generic over the runtime only so tests drive
//! the real menu item and plugin choice through Tauri's mock runtime.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use tauri::menu::MenuItem;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::update::{self, Action, Next, State};

/// The menu line, where the update stands, and the update found by the last check.
pub struct Updates<R: Runtime> {
    item: MenuItem<R>,
    inner: Mutex<(State, Option<Update>)>,
    /// HyperMe quits, and that is final: no step is taken any more. Set and read under `inner`.
    quits: AtomicBool,
    /// What [`Next::Install`] installs.
    downloaded: Mutex<Option<(Update, Vec<u8>)>>,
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
        quits: AtomicBool::new(false),
        downloaded: Mutex::default(),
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
        let result = found
            .download(
                move |chunk, total| {
                    done = done.saturating_add(chunk as u64);
                    let percent = update::percent(done, total);
                    // Only when the shown number changes, so the menu is not redrawn per chunk.
                    if percent != shown {
                        shown = percent;
                        set(&progress, State::Downloading(percent), None);
                    }
                },
                || {},
            )
            .await;
        match result {
            Ok(bytes) => {
                let updates = app.state::<Updates<tauri::Wry>>();
                *updates
                    .downloaded
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = Some((found, bytes));
                wait(&app, Next::Install);
                spawn_go_on(&app);
            }
            Err(e) => failed(&app, &e),
        }
    });
}

fn failed(app: &AppHandle, error: &tauri_plugin_updater::Error) {
    let why = update::short_reason(&error.to_string());
    set(app, State::Failed(why), None);
}

/// This step is next. The line stays as it is until [`next_step`] says whether it waits.
fn wait<R: Runtime>(app: &AppHandle<R>, next: Next) {
    let updates = app.state::<Updates<R>>();
    let mut inner = updates.inner.lock().unwrap_or_else(PoisonError::into_inner);
    inner.0 = State::Waiting(next);
}

/// Takes the step that waits, unless a meeting is open; the line then says that it waits. The
/// meeting is looked at after the state says so: one that closes later finds it waiting, and
/// [`meeting_changed`] goes on.
fn next_step<R: Runtime>(app: &AppHandle<R>, meeting_open: impl FnOnce() -> bool) -> Option<Next> {
    let updates = app.state::<Updates<R>>();
    let (next, line) = {
        let mut inner = updates.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if updates.quits.load(Ordering::Relaxed) || !matches!(inner.0, State::Waiting(_)) {
            return None;
        }
        let next = update::goes_on(&inner.0, meeting_open());
        if let Some(next) = next {
            inner.0 = update::doing(next);
        }
        (next, update::line(&inner.0))
    };
    let _ = updates.item.set_text(line.text);
    let _ = updates.item.set_enabled(line.enabled);
    next
}

fn spawn_go_on(app: &AppHandle) {
    let app = app.clone();
    // The install blocks, and so does a restart until HyperMe has ended.
    tauri::async_runtime::spawn_blocking(move || go_on(&app));
}

/// Does what is left of the install that was pressed, up to a step that has to wait.
fn go_on(app: &AppHandle) {
    while let Some(next) = next_step(app, || crate::meetings::holds_update(app)) {
        match next {
            Next::Install => {
                let updates = app.state::<Updates<tauri::Wry>>();
                let downloaded = updates
                    .downloaded
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take();
                let Some((found, bytes)) = downloaded else {
                    return;
                };
                if let Err(e) = found.install(bytes) {
                    failed(app, &e);
                    return;
                }
                wait(app, Next::Restart);
            }
            // #375, AC-8: a changed correction in Home asks first. Cancelled, the installed
            // update waits for the next start, and the menu says so.
            Next::Restart => {
                crate::home::restart_into_update(app);
                return;
            }
        }
    }
}

/// Something changed in the meetings: an update that waited for one goes on if none is open. From
/// any thread, the recorder's too; it waits for nothing.
pub fn meeting_changed(app: &AppHandle) {
    let waits = app.try_state::<Updates<tauri::Wry>>().is_some()
        && matches!(current(app), State::Waiting(_));
    if waits && !crate::meetings::holds_update(app) {
        spawn_go_on(app);
    }
}

/// Home's question before the restart into an update was answered. Whether that restart waits: a
/// meeting may have begun while it was asked.
pub fn restart_waits(app: &AppHandle) -> bool {
    wait(app, Next::Restart);
    next_step(app, || crate::meetings::holds_update(app)).is_none()
}

/// HyperMe quits: an update that waits, or whose download or install ends meanwhile, goes no
/// further, so the quit does not become a restart. To be called before the meetings close, which
/// can take seconds and would go on with the update.
pub fn quits<R: Runtime>(app: &AppHandle<R>) {
    let Some(updates) = app.try_state::<Updates<R>>() else {
        return;
    };
    let _inner = updates.inner.lock().unwrap_or_else(PoisonError::into_inner);
    updates.quits.store(true, Ordering::Relaxed);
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

    /// Spec 1293 AC-8 (R-17): while a meeting is open the menu's line says that the update waits;
    /// when it closes the step is taken once, whoever asks.
    #[test]
    fn a_step_waits_for_the_meeting_and_is_taken_once() {
        let _forced = forced::test_copy(false);
        let app = app();
        let item = menu_item(app.handle()).unwrap();
        assert_eq!(next_step(app.handle(), || false), None, "nothing pressed");
        wait(app.handle(), Next::Install);
        assert_eq!(next_step(app.handle(), || true), None);
        assert_eq!(
            item.text().unwrap(),
            "The update waits until the meeting ends"
        );
        assert!(!item.is_enabled().unwrap());
        assert_eq!(next_step(app.handle(), || false), Some(Next::Install));
        assert_eq!(item.text().unwrap(), "Installing update…");
        assert_eq!(next_step(app.handle(), || false), None, "taken");
    }

    /// Spec 1293 AC-8 (R-17): a quit is final. Nothing that waits for the meeting goes on as the
    /// quit closes it, and a download or an install that ends during the quit neither replaces the
    /// app nor restarts it.
    #[test]
    fn a_quit_never_becomes_a_restart() {
        let _forced = forced::test_copy(false);
        for (at_quit, next) in [
            (State::Waiting(Next::Install), Next::Install),
            (State::Waiting(Next::Restart), Next::Restart),
            (State::Downloading(Some(90)), Next::Install),
            (State::Installing, Next::Restart),
        ] {
            let app = app();
            menu_item(app.handle()).unwrap();
            set(app.handle(), at_quit.clone(), None);
            quits(app.handle());
            wait(app.handle(), next);
            assert_eq!(next_step(app.handle(), || false), None, "{at_quit:?}");
        }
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
