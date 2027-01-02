//! The first-launch walkthrough window (R-27, docs/UX.md "Onboarding"). It opens at launch when
//! a permission or a key is missing; each screen runs its own test before Next lights up
//! (rules in `onboarding.rs`).

use std::sync::Mutex;

use hyperme_core::config::Role;
use hyperme_core::dictation::Event;
use hyperme_core::secrets::SecretStore;
use hyperme_core::traits::Microphone;
use hyperme_platform::microphone::CpalMicrophone;
use hyperme_platform::permissions;
use hyperme_providers::speechmatics::SAMPLE_RATE;
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::mpsc;

use crate::onboarding::{self, AtLaunch};
use hyperme_core::cost;
use tauri_specta::Event as _;

/// The walkthrough window's label.
pub const WALKTHROUGH: &str = "walkthrough";

/// The microphone test's capture, while the Microphone screen is open.
#[derive(Default)]
struct MicTest(Mutex<Option<CpalMicrophone>>);

fn at_launch(app: &AppHandle) -> AtLaunch {
    let config = crate::runtime::config(app).ok();
    let keys = crate::settings::provider_keychain();
    // A provider that shares another's key reads that one (specs/96, D-2).
    let saved = |provider: Option<&str>| {
        provider.is_some_and(|p| {
            let account = config.as_ref().map_or(p, |c| c.key_account(p));
            matches!(keys.get(account), Ok(Some(_)))
        })
    };
    AtLaunch {
        accessibility: permissions::accessibility(),
        input_monitoring: input_monitoring(),
        speech_key_saved: saved(config.as_ref().map(|c| c.speech.provider.as_str())),
        cleanup_key_saved: saved(config.as_ref().map(|c| c.cleanup.provider.as_str())),
    }
}

/// Opens the walkthrough at launch when something it sets up is missing, or on the screen it
/// was on when HyperMe quit before Done. A test copy opens it only with `HYPERME_WALKTHROUGH`.
/// Returns whether it opened.
pub fn open_if_needed(app: &AppHandle) -> bool {
    app.manage(MicTest::default());
    if switched_off() {
        return false;
    }
    let step = launch_step_at_start(
        resume_step(app),
        onboarding::should_open(&at_launch(app)),
        std::env::var_os("HYPERME_WALKTHROUGH").is_some(),
    );
    if let Some(step) = step {
        open(app, step);
    }
    step.is_some()
}

/// `HYPERME_NO_WALKTHROUGH`: no walkthrough in this process, at launch or when opened again.
/// scripts/measure-idle.sh sets it so a baseline measures the idle app, and scripts/rig-e2e.sh so
/// a Dock click on a runner without permissions reaches Home (#1028).
fn switched_off() -> bool {
    std::env::var_os("HYPERME_NO_WALKTHROUGH").is_some()
}

/// The screen the walkthrough opens on at launch, if any, for this process's test-copy verdict.
fn launch_step_at_start(
    resume: Option<onboarding::Step>,
    needed: bool,
    asked: bool,
) -> Option<onboarding::Step> {
    onboarding::launch_step(resume, needed, crate::install::running_test_copy(), asked)
}

/// The app was opened again while running: the walkthrough while setup is unfinished, on the
/// screen it was on; otherwise an open Home as the user left it (#1028), or a closed one at its
/// home page.
pub fn reopen(app: &AppHandle) {
    let step = if switched_off() {
        None
    } else {
        let needed = onboarding::should_open(&at_launch(app));
        onboarding::launch_step(resume_step(app), needed, false, true)
    };
    let home_open = app.get_webview_window(crate::home::HOME).is_some();
    match onboarding::reopen(step, home_open) {
        onboarding::Reopen::Walkthrough(step) => open(app, step),
        onboarding::Reopen::HomeAsLeft => {
            // A minimised Home comes back too: focus alone leaves it in the Dock.
            if let Some(window) = app.get_webview_window(crate::home::HOME) {
                let _ = window.unminimize();
            }
            crate::home::back_as_left(app);
        }
        onboarding::Reopen::Home => crate::home::open(app, "home"),
    }
}

/// Brings an open walkthrough to the front, activating the app (#130). Nothing when it is closed.
pub fn bring_to_front(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WALKTHROUGH) {
        let _ = window.set_focus();
    }
}

pub fn open(app: &AppHandle, step: onboarding::Step) {
    if let Some(window) = app.get_webview_window(WALKTHROUGH) {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    // A Dock icon and a place in ⌘Tab while it is open, so the user finds it again after
    // System Settings (lifecycle.rs).
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    let url = format!("onboarding.html#{}", step.name());
    let built = WebviewWindowBuilder::new(app, WALKTHROUGH, WebviewUrl::App(url.into()))
        .title(window_title())
        // Native chrome with the traffic lights over the page (docs/DESIGN.md, "Windows").
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .inner_size(640.0, 620.0)
        .resizable(false)
        .build();
    if let Ok(window) = built {
        // Its page process must end when it closes, or it stays in memory while idle.
        let handle = app.clone();
        window.on_window_event(move |event| match event {
            // The user closed it: it starts again from Welcome next time. Quitting the app sends
            // no close request, and ⌘Q closes it through `close_keeping_step`, so both keep
            // the screen to come back to.
            tauri::WindowEvent::CloseRequested { .. } => {
                if !KEEP_STEP.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    forget_step(&handle);
                }
            }
            tauri::WindowEvent::Destroyed => {
                crate::lifecycle::update_dock_icon(&handle, WALKTHROUGH);
                crate::home::free_closed_window(&handle);
            }
            _ => {}
        });
        let _ = window.set_focus();
    } else {
        crate::lifecycle::update_dock_icon(app, WALKTHROUGH);
    }
}

/// The walkthrough window's title, naming this copy as macOS does (#849 AC-3), so a person and a
/// tool tell the dev app's window from the installed app's.
fn window_title() -> String {
    format!("Welcome to {}", crate::install::running_app_name())
}

/// Set while ⌘Q closes the walkthrough, so the close keeps the screen it was on.
static KEEP_STEP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// ⌘Q on the walkthrough: closes it like a quit would, keeping its screen for next time. The
/// user pressed it by habit (often meaning System Settings), not to throw the setup away.
pub fn close_keeping_step(window: &tauri::WebviewWindow) {
    KEEP_STEP.store(true, std::sync::atomic::Ordering::Relaxed);
    if window.close().is_err() {
        KEEP_STEP.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

#[derive(Debug, Serialize, specta::Type)]
pub struct Permissions {
    accessibility: bool,
    input_monitoring: bool,
    /// The terminal macOS gives the permissions to while HyperMe runs as a bare binary; `None`
    /// for HyperMe.app.
    host_app: Option<String>,
    /// Running as HyperMe.app, so "Relaunch HyperMe" can reopen it.
    bundled: bool,
    speech_provider: String,
    cleanup_provider: String,
}

/// The permission checks, polled by the Permissions screen so it turns green by itself.
#[tauri::command]
#[specta::specta]
pub fn onboarding_checks(app: AppHandle) -> Permissions {
    log_permissions(&crate::runtime::log_folder(&app));
    let config = crate::runtime::config(&app).ok();
    Permissions {
        accessibility: permissions::accessibility(),
        input_monitoring: input_monitoring(),
        host_app: permissions::host_app(),
        bundled: onboarding::bundle_of(&std::env::current_exe().unwrap_or_default()).is_some(),
        speech_provider: config
            .as_ref()
            .map_or_else(String::new, |c| c.speech.provider.clone()),
        cleanup_provider: config
            .as_ref()
            .map_or_else(String::new, |c| c.cleanup.provider.clone()),
    }
}

/// Starts or stops the microphone test. While on, the level goes to the window as
/// `onboarding-level`, so the user sees the microphone work. Starting it is also what makes
/// macOS ask for the microphone permission.
#[tauri::command]
#[specta::specta]
pub fn onboarding_mic(app: AppHandle, on: bool) -> Result<(), String> {
    let state = app.state::<MicTest>();
    let mut slot = state
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(mut mic) = slot.take() {
        mic.stop();
    }
    if !on {
        return Ok(());
    }
    let (tx, mut rx) = mpsc::channel(256);
    let mut mic = CpalMicrophone::new(tx, SAMPLE_RATE);
    mic.start().map_err(|e| e.message)?;
    *slot = Some(mic);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Ends when the test microphone is dropped and its sender with it.
        while let Some(event) = rx.recv().await {
            if let Event::Audio(frame) = event {
                let level = crate::pill::level(&frame);
                let _ = crate::events::OnboardingLevel(level, level >= onboarding::HEARD_LEVEL)
                    .emit_to(&app, WALKTHROUGH);
            }
        }
    });
    Ok(())
}

/// Appends the raw permission facts to `permissions.log` in the app's log folder whenever they
/// change, so a grant that does not show up can be diagnosed. Facts only, no user data.
fn log_permissions(logs: &crate::install::LogFolder) {
    static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    let line = permissions::diagnostics();
    let mut last = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *last == line {
        return;
    }
    last.clone_from(&line);
    append_permissions(logs, &line);
}

/// Appends `line`, stamped, to `permissions.log` in `logs`: a test copy's, the dev app included,
/// under `~/Library/Logs/HyperMe Dev` (#843).
pub(crate) fn append_permissions(logs: &crate::install::LogFolder, line: &str) {
    use std::io::Write;
    let path = logs.permissions();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let _ = writeln!(file, "{now} {line}");
    }
}

/// Input Monitoring as the walkthrough, the check at launch and Setup check see it: the
/// preflight check, or a tap that can be created, since the preflight can lag behind a fresh
/// grant.
pub fn input_monitoring() -> bool {
    let (preflight, tap) = macos_readings();
    input_monitoring_with(preflight, tap)
}

/// The preflight check and the tap check, in that order.
type Readings = (fn() -> bool, fn() -> bool);

/// macOS's two readings of Input Monitoring: the preflight check and a tap that can be created.
/// Tests give their own through [`forced_readings`], so the path the launch check, the
/// walkthrough and Setup check take is held with a false preflight and no real tap (#849 AC-4).
fn macos_readings() -> Readings {
    #[cfg(test)]
    if let Some(readings) = forced_readings::get() {
        return readings;
    }
    (
        permissions::input_monitoring,
        hyperme_platform::hotkey::macos::can_listen,
    )
}

/// Tests force this thread's readings of Input Monitoring (#849 AC-4).
#[cfg(test)]
mod forced_readings {
    use super::Readings;
    use std::cell::Cell;

    thread_local! {
        static FORCED: Cell<Option<Readings>> = const { Cell::new(None) };
    }

    pub(super) fn get() -> Option<Readings> {
        FORCED.with(Cell::get)
    }

    /// Until the guard drops, [`super::input_monitoring`] on this thread reads `preflight` and
    /// `tap` in place of macOS.
    #[must_use]
    pub(super) fn readings(preflight: fn() -> bool, tap: fn() -> bool) -> Guard {
        FORCED.with(|f| f.set(Some((preflight, tap))));
        Guard
    }

    pub(super) struct Guard;

    impl Drop for Guard {
        fn drop(&mut self) {
            FORCED.with(|f| f.set(None));
        }
    }
}

/// [`input_monitoring`] with its two readings given. The dev app reads macOS's own answer only
/// and makes no tap (#849 AC-4): a tap can be created with Accessibility alone and while no key
/// ever arrives (#692), so it showed "Allowed" on an identifier that had no Input Monitoring row,
/// and its Allow button, the one that asks macOS, never showed. The installed app and a test copy
/// by its place keep both readings.
fn input_monitoring_with(preflight: impl FnOnce() -> bool, tap: impl FnOnce() -> bool) -> bool {
    preflight() || (crate::install::running_kind() != crate::install::Kind::DevApp && tap())
}

/// What the pages need to know about this copy: its name as macOS shows it, for every text that
/// tells the person which app to pick (#849 AC-3), and whether it listens to the dictation key,
/// for the Try it step (#849 AC-1). Asked by the walkthrough and by Settings → Setup check.
#[derive(Debug, Serialize, specta::Type)]
pub struct ThisCopy {
    name: String,
    listens_to_keys: bool,
    /// What this macOS calls the permission to paste (#1550).
    writing: WritingPermission,
}

#[derive(Debug, Serialize, specta::Type)]
pub struct WritingPermission {
    name: &'static str,
    /// What to do in System Settings, when switching this copy on in the list is not all.
    steps: Option<&'static str>,
}

#[tauri::command(async)]
#[specta::specta]
pub fn this_copy() -> ThisCopy {
    ThisCopy {
        name: crate::install::running_app_name().to_owned(),
        listens_to_keys: crate::global_keys::listens_now(),
        writing: {
            let writing = hyperme_platform::permission_names::writing();
            WritingPermission {
                name: writing.name,
                steps: writing.steps,
            }
        },
    }
}

/// Asks macOS for a permission. The first click (`prompt`) shows macOS's own dialog, which adds
/// the app's row to System Settings and has its own "Open System Settings" button, so the page
/// is not opened as well. Later clicks open the System Settings page directly. The page polls
/// only the checks that never prompt, so the dialog never comes back by itself.
#[tauri::command]
#[specta::specta]
pub fn onboarding_request(app: AppHandle, what: String, prompt: bool) -> Result<(), String> {
    // Granting Input Monitoring makes macOS offer "Quit & Reopen": come back on this screen.
    remember_step(&app, onboarding::Step::Permissions);
    if prompt {
        let allowed = match what.as_str() {
            "accessibility" => permissions::request_accessibility(),
            "input-monitoring" => permissions::request_input_monitoring(),
            _ => false,
        };
        if allowed || what == "accessibility" || what == "input-monitoring" {
            return Ok(());
        }
    }
    crate::settings::settings_open(app, what)
}

/// The file that tells a relaunched HyperMe which walkthrough screen to come back to. It stays
/// until Done or until the user closes the walkthrough, so any quit on the way comes back there.
fn resume_file(app: &AppHandle) -> std::path::PathBuf {
    crate::runtime::data_dir(app).join("walkthrough-resume")
}

fn resume_step(app: &AppHandle) -> Option<onboarding::Step> {
    std::fs::read_to_string(resume_file(app))
        .ok()
        .and_then(|name| onboarding::Step::from_name(&name))
}

fn remember_step(app: &AppHandle, step: onboarding::Step) {
    let path = resume_file(app);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(&path, step.name());
}

fn forget_step(app: &AppHandle) {
    let _ = std::fs::remove_file(resume_file(app));
}

/// "Relaunch HyperMe": some grants (Input Monitoring above all) only reach the app after a
/// restart. Notes the screen, starts a fresh copy of HyperMe.app a moment after this one quits,
/// and quits.
#[tauri::command]
#[specta::specta]
pub fn onboarding_relaunch(app: AppHandle, step: String) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bundle = onboarding::bundle_of(&exe).ok_or_else(|| {
        "HyperMe is running from a terminal: quit that terminal app (⌘Q), open it again and start HyperMe again".to_owned()
    })?;
    if let Some(step) = onboarding::Step::from_name(&step) {
        remember_step(&app, step);
    }
    relaunch_or_quit(&Relauncher { app: &app, bundle })
}

/// How "Relaunch HyperMe" ends this copy; a fake records it in the tests (#750).
trait Relaunch {
    fn quit(&self);
    fn relaunch(&self) -> Result<(), String>;
}

/// Waits until this process has gone, then opens the bundle it is given again.
pub(crate) const REOPEN: &str = "/bin/sleep 1; /usr/bin/open -n \"$0\"";

struct Relauncher<'a> {
    app: &'a AppHandle,
    bundle: std::path::PathBuf,
}

impl Relaunch for Relauncher<'_> {
    fn quit(&self) {
        self.app.exit(0);
    }

    fn relaunch(&self) -> Result<(), String> {
        // A detached shell waits until this process has gone, then reopens the bundle.
        hyperme_core::tools::command(hyperme_core::tools::Tool::Sh)
            .arg("-c")
            .arg(REOPEN)
            .arg(&self.bundle)
            .spawn()
            .map_err(|e| e.to_string())?;
        self.app.exit(0);
        Ok(())
    }
}

/// A test copy only quits: it never hands its bundle to LaunchServices, which shares the bundle
/// id with the installed app (#750). Whoever started it starts it again.
fn relaunch_or_quit(r: &impl Relaunch) -> Result<(), String> {
    if crate::install::running_test_copy() {
        r.quit();
        Ok(())
    } else {
        r.relaunch()
    }
}

/// The Try it screen: starts the dictation with the keys just tested.
#[tauri::command]
#[specta::specta]
pub fn onboarding_try(app: AppHandle) -> Result<(), String> {
    crate::runtime::ensure_running(&app)
}

/// One choice of the cost block (U-11).
#[derive(Debug, Serialize, specta::Type)]
pub struct CostChoice {
    label: &'static str,
    /// Saved as `dictation.talking_minutes_per_day` when picked, for Settings' hints.
    minutes_per_day: u32,
    detail: &'static str,
    shown_as: String,
    speech_usd: f64,
    cleanup_usd: f64,
}

/// What the keys screen shows about the recommended setup: the provider names, the cost for
/// each choice and the free-credit line, all worked out from the config (docs/UX.md, "Models
/// and keys in onboarding").
#[derive(Debug, Serialize, specta::Type)]
pub struct KeysScreen {
    speech: String,
    cleanup: String,
    choices: Vec<CostChoice>,
    free_credit: Option<String>,
    /// Other cleanup providers whose plan may already pay for a key (Anthropic's credits).
    other_keys: Vec<String>,
}

#[tauri::command]
#[specta::specta]
pub fn onboarding_keys_screen(app: AppHandle) -> Result<KeysScreen, String> {
    let config = crate::runtime::config(&app).map_err(|e| e.to_string())?;
    let choices = cost::CHOICES
        .iter()
        .map(|choice| {
            let c = cost::monthly_cost(&config, choice.minutes_per_day);
            CostChoice {
                label: choice.label,
                minutes_per_day: choice.minutes_per_day,
                detail: choice.detail,
                shown_as: cost::shown_as(c.total_usd()),
                speech_usd: c.speech_usd,
                cleanup_usd: c.cleanup_usd,
            }
        })
        .collect();
    Ok(KeysScreen {
        speech: cost::display_name(&config.speech.provider),
        cleanup: cost::display_name(&config.cleanup.provider),
        choices,
        free_credit: cost::free_credit_line(&config),
        other_keys: cost::other_key_notes(&config, Role::Cleanup),
    })
}

/// "Get a key": opens the provider's key page from the config in the browser.
#[tauri::command]
#[specta::specta]
pub fn onboarding_get_key(app: AppHandle, role: String) -> Result<(), String> {
    let config = crate::runtime::config(&app).map_err(|e| e.to_string())?;
    let url = match role.as_str() {
        "speech" => config.speech.key_url(),
        "cleanup" => config.cleanup.key_url(),
        other => return Err(format!("{other} is not a provider role")),
    };
    if !url.starts_with("https") {
        return Err("the key page in the config is not an https address".to_owned());
    }
    hyperme_core::tools::command(hyperme_core::tools::Tool::Open)
        .arg(url)
        .status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// U-12: "Use other providers" opens Settings → Providers with Advanced showing; the wizard
/// waits and tests again whenever Settings saves a provider or a key.
#[tauri::command]
#[specta::specta]
pub fn onboarding_other_providers(app: AppHandle) {
    crate::settings::open(&app, "providers-advanced");
}

/// Whether Next may light up on `step`, given what the page's tests found (rules in
/// `onboarding.rs`, so the page cannot skip a test).
#[tauri::command]
#[specta::specta]
pub fn onboarding_can_continue(step: onboarding::Step, checks: onboarding::Checks) -> bool {
    onboarding::can_continue_for(step, &checks, crate::global_keys::listens_now())
}

#[tauri::command]
#[specta::specta]
pub fn onboarding_done(app: AppHandle) {
    let _ = onboarding_mic(app.clone(), false);
    forget_step(&app);
    if let Some(window) = app.get_webview_window(WALKTHROUGH) {
        let _ = window.close();
    }
}

#[cfg(test)]
mod tests {
    /// #843 AC-1, AC-6: from a home with no folders, the permissions logger, given the log folder
    /// of a test copy, the dev app included, creates only
    /// `~/Library/Logs/HyperMe Dev/permissions.log`; the installed app's, only
    /// `~/Library/Logs/HyperMe/permissions.log`, as before.
    #[test]
    fn the_permissions_log_goes_to_the_log_folder_and_nowhere_else() {
        use crate::install::scratch_home::{Home, one_log};
        use crate::install::{Kind, LogFolder, forced};
        for (kind, folder) in [
            (Kind::DevApp, "HyperMe Dev"),
            (Kind::TestCopy, "HyperMe Dev"),
            (Kind::Installed, "HyperMe"),
        ] {
            let _forced = forced::kind(kind);
            let home = Home::new("permissions");
            let _home = forced::home(home.path());
            let logs = LogFolder::of_this_process();
            append_permissions(&logs, "accessibility=1");
            assert_eq!(
                home.created(),
                one_log(folder, "permissions.log"),
                "{kind:?}"
            );
            let text = std::fs::read_to_string(logs.permissions()).unwrap();
            assert!(text.ends_with(" accessibility=1\n"), "{text:?}");
        }
    }

    use super::*;

    /// #750 AC-3, AC-4: "Relaunch HyperMe" in a test copy only quits it; the installed app
    /// starts again as before.
    #[test]
    fn a_test_copy_never_relaunches_itself() {
        #[derive(Default)]
        struct Ends(std::cell::RefCell<Vec<&'static str>>);
        impl Relaunch for Ends {
            fn quit(&self) {
                self.0.borrow_mut().push("quit");
            }
            fn relaunch(&self) -> Result<(), String> {
                self.0.borrow_mut().push("relaunch");
                Ok(())
            }
        }
        let ended = || {
            let ends = Ends::default();
            relaunch_or_quit(&ends).unwrap();
            ends.0.into_inner()
        };
        {
            let _forced = crate::install::forced::test_copy(true);
            assert_eq!(ended(), ["quit"]);
        }
        // #849 AC-6: the dev app's Relaunch only quits it too.
        {
            let _forced = crate::install::forced::kind(crate::install::Kind::DevApp);
            assert_eq!(ended(), ["quit"]);
        }
        let _forced = crate::install::forced::test_copy(false);
        assert_eq!(ended(), ["relaunch"]);
    }

    /// #788 AC-6: at launch the walkthrough follows the process's test-copy verdict: a test copy
    /// opens it only when asked, the installed app opens it when setup is unfinished.
    #[test]
    fn the_walkthrough_at_launch_follows_the_test_copy_verdict() {
        {
            let _forced = crate::install::forced::test_copy(true);
            assert_eq!(launch_step_at_start(None, true, false), None);
            assert_eq!(
                launch_step_at_start(None, true, true),
                Some(onboarding::Step::Welcome)
            );
        }
        let _forced = crate::install::forced::test_copy(false);
        assert_eq!(
            launch_step_at_start(None, true, false),
            Some(onboarding::Step::Welcome)
        );
    }

    /// #849 AC-1: Done on Try it follows whether this copy listens to the dictation key: a test
    /// copy, the dev app or a build, without `HYPERME_DEV_KEYS=1` (the test's environment has
    /// none) finishes without a dictation (T-1); the installed app waits for one, as before.
    #[test]
    fn try_it_waits_for_a_dictation_only_where_the_key_is_heard() {
        use crate::install::{Kind, forced};
        assert!(std::env::var_os("HYPERME_DEV_KEYS").is_none());
        let none = onboarding::Checks::default();
        for kind in [Kind::DevApp, Kind::TestCopy] {
            let _forced = forced::kind(kind);
            assert!(
                onboarding_can_continue(onboarding::Step::Try, none),
                "{kind:?}"
            );
            assert!(
                !onboarding_can_continue(onboarding::Step::Keys, none),
                "{kind:?}"
            );
            assert!(!this_copy().listens_to_keys, "{kind:?}");
        }
        let _forced = forced::kind(Kind::Installed);
        assert!(!onboarding_can_continue(onboarding::Step::Try, none));
        assert!(this_copy().listens_to_keys);
    }

    /// #849 AC-3: the pages and the window title name the dev app "HyperMe Dev" and every other
    /// copy "HyperMe", the installed app's title exactly as before.
    #[test]
    fn the_pages_and_the_title_name_this_copy() {
        use crate::install::{Kind, forced};
        {
            let _forced = forced::kind(Kind::DevApp);
            assert_eq!(this_copy().name, "HyperMe Dev");
            assert_eq!(window_title(), "Welcome to HyperMe Dev");
        }
        for kind in [Kind::Installed, Kind::TestCopy] {
            let _forced = forced::kind(kind);
            assert_eq!(this_copy().name, "HyperMe", "{kind:?}");
            assert_eq!(window_title(), "Welcome to HyperMe", "{kind:?}");
        }
    }

    /// #849 AC-4: the dev app reads Input Monitoring from macOS's answer only and makes no tap;
    /// the installed app and a test copy by its place still count a tap that can be created.
    #[test]
    fn the_dev_app_counts_no_tap_as_input_monitoring() {
        use crate::install::{Kind, forced};
        {
            let _forced = forced::kind(Kind::DevApp);
            assert!(!input_monitoring_with(
                || false,
                || panic!("the dev app made a tap")
            ));
            assert!(input_monitoring_with(
                || true,
                || panic!("the dev app made a tap")
            ));
        }
        for kind in [Kind::Installed, Kind::TestCopy] {
            let _forced = forced::kind(kind);
            assert!(input_monitoring_with(|| false, || true), "{kind:?}");
            assert!(!input_monitoring_with(|| false, || false), "{kind:?}");
            assert!(input_monitoring_with(|| true, || false), "{kind:?}");
        }
    }

    /// #849 AC-4: the reading the launch check, the walkthrough and Setup check take follows
    /// macOS's preflight: never "Allowed" in the dev app while the preflight says no, and no tap
    /// made; the installed app still counts a tap that can be created.
    #[test]
    fn input_monitoring_follows_the_preflight_it_is_given() {
        use crate::install::{Kind, forced};
        {
            let _forced = forced::kind(Kind::DevApp);
            let _no = forced_readings::readings(|| false, || panic!("the dev app made a tap"));
            assert!(!input_monitoring());
        }
        {
            let _forced = forced::kind(Kind::DevApp);
            let _yes = forced_readings::readings(|| true, || panic!("the dev app made a tap"));
            assert!(input_monitoring());
        }
        {
            let _forced = forced::kind(Kind::Installed);
            let _tap = forced_readings::readings(|| false, || true);
            assert!(input_monitoring());
        }
        {
            let _forced = forced::kind(Kind::Installed);
            let _none = forced_readings::readings(|| false, || false);
            assert!(!input_monitoring());
        }
    }

    /// #849 AC-4: outside the tests, the readings are macOS's own preflight and the tap check.
    #[test]
    fn input_monitoring_reads_macos_outside_the_tests() {
        let (preflight, tap) = macos_readings();
        assert!(std::ptr::fn_addr_eq(
            preflight,
            permissions::input_monitoring as fn() -> bool
        ));
        assert!(std::ptr::fn_addr_eq(
            tap,
            hyperme_platform::hotkey::macos::can_listen as fn() -> bool
        ));
    }

    /// #849 AC-2: the dev app, like a test copy by its place, opens no walkthrough at launch
    /// unless asked with `HYPERME_WALKTHROUGH`, even with setup unfinished or a screen to resume.
    #[test]
    fn the_dev_app_opens_no_walkthrough_at_launch_unless_asked() {
        let _forced = crate::install::forced::kind(crate::install::Kind::DevApp);
        assert_eq!(launch_step_at_start(None, true, false), None);
        assert_eq!(
            launch_step_at_start(Some(onboarding::Step::Try), true, false),
            None
        );
        assert_eq!(
            launch_step_at_start(None, true, true),
            Some(onboarding::Step::Welcome)
        );
    }
}
