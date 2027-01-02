//! HyperMe: a menu-bar app with no Dock icon while no window is open (spec R-22; spec 98, R-3)
//! and no main window, and the pill, a
//! non-activating panel at the bottom centre that never takes focus and shows above full-screen
//! apps (R-23). The dictation runs in `hyperme-core`'s state machine; this file wires the real
//! providers and devices to it and shows its states in the pill and the menu.

#[cfg(target_os = "macos")]
mod agent;
#[cfg(target_os = "macos")]
mod approvals;
// Spec 391, slice 4: the quick sheet's ask box.
#[cfg(target_os = "macos")]
mod ask_box;
#[cfg(target_os = "macos")]
mod bindings;
// Spec 391: the bubble's hover label and right-click menu.
#[cfg(any(target_os = "macos", test))]
mod bubble;
// Spec 391, slice 6: the native bubble's saved place and the Dock's band; pure.
#[cfg(any(target_os = "macos", test))]
mod bubble_place;
// Spec 232: the Calendar section's commands; its range read is pure and tested everywhere.
#[cfg(any(target_os = "macos", test))]
mod calendar;
// The one sensor of who uses the microphone (specs 1291 and 1293).
#[cfg(target_os = "macos")]
mod call_sense;
#[cfg(target_os = "macos")]
mod chats;
#[cfg(target_os = "macos")]
mod command_page;
#[cfg(target_os = "macos")]
mod connectors;
#[cfg(target_os = "macos")]
mod diagnostics;
#[cfg(target_os = "macos")]
mod dictionary;
#[cfg(target_os = "macos")]
mod door;
#[cfg(target_os = "macos")]
mod events;
#[cfg(target_os = "macos")]
mod forget_card;
// Pure and tested everywhere; only the macOS app uses them until Linux and Windows follow.
#[cfg(any(target_os = "macos", test))]
mod geometry;
#[cfg(target_os = "macos")]
mod his_words;
#[cfg(any(target_os = "macos", test))]
mod home;
// The one way the app listens to keys pressed in other apps (T-1 AC-3).
#[cfg(target_os = "macos")]
mod global_keys;
mod icon;
#[cfg(target_os = "macos")]
mod insights;
#[cfg(any(target_os = "macos", test))]
mod install;
#[cfg(target_os = "macos")]
mod knowledge_page;
#[cfg(target_os = "macos")]
mod learn_questions;
#[cfg(any(target_os = "macos", test))]
mod lifecycle;
#[cfg(any(target_os = "macos", test))]
mod onboarding;
#[cfg(any(target_os = "macos", test))]
mod permission_notice;
#[cfg(any(target_os = "macos", test))]
mod pill;
#[cfg(target_os = "macos")]
mod remember_card;
#[cfg(target_os = "macos")]
mod report;
#[cfg(all(target_os = "macos", feature = "rig"))]
mod rig;
#[cfg(target_os = "macos")]
mod runtime;
// The key-down script's test-copy rule kept in step with `install::is_test_copy` (#702).
#[cfg(test)]
mod test_copy_rule_tests;
// Every script that launches a copy sets HYPERME_REQUIRE_TEST_COPY (#820).
#[cfg(test)]
mod launch_scripts_tests;
// `scripts/bundle-macos.sh --dev`: the test copy as an application of its own (#841).
#[cfg(test)]
mod dev_bundle_tests;
// Every start of a system tool goes through `hyperme_core::tools` (#1301).
#[cfg(test)]
mod tool_starts_tests;
// Its pure part uses the core and platform crates, which the app links on macOS only.
#[cfg(target_os = "macos")]
mod samples;
#[cfg(target_os = "macos")]
mod settings;
// Spec 1049: the native quick panel: its events, model and geometry are pure and tested on every
// platform (R-16); its `mac` glue is macOS.
#[cfg(any(target_os = "macos", test))]
mod panel_chat;
#[cfg(any(target_os = "macos", test))]
mod panel_dictations;
#[cfg(any(target_os = "macos", test))]
mod panel_todo;
#[cfg(any(target_os = "macos", test))]
mod quick_panel;
#[cfg(target_os = "macos")]
mod sheet;
#[cfg(target_os = "macos")]
mod status_panel;
// Spec 391, slice 3: the quick sheet on screen beside the native bubble.
#[cfg(target_os = "macos")]
mod sheet_panel;
// Developer builds only: release builds do not contain the spike harness.
#[cfg(all(target_os = "macos", debug_assertions))]
mod spike391;
// Spec 391, slice 1a: the owner's gate for the native bubble (a measuring build only).
#[cfg(all(target_os = "macos", feature = "gate391"))]
mod gate391;
// Spec 391, slices 1 and 1a: the native Swift bubble's host. Its pure part uses the platform
// crate, which the app links on macOS only.
#[cfg(target_os = "macos")]
mod deep_check;
#[cfg(target_os = "macos")]
mod deep_draft;
#[cfg(target_os = "macos")]
mod deep_page;
#[cfg(target_os = "macos")]
mod event_card;
#[cfg(target_os = "macos")]
mod mail_draft;
#[cfg(target_os = "macos")]
mod mail_summary;
// Spec 381 slice 6, AC-17: the marker-word test over every store and log.
#[cfg(all(test, target_os = "macos"))]
mod mail_privacy_tests;
// Spec 1293: the Meetings section; what a page shows is pure and tested everywhere.
#[cfg(any(target_os = "macos", test))]
mod meetings;
#[cfg(target_os = "macos")]
mod native_bubble;
#[cfg(target_os = "macos")]
mod tasks;
#[cfg(any(target_os = "macos", test))]
mod update;
#[cfg(target_os = "macos")]
mod updater;
#[cfg(target_os = "macos")]
mod voice_commands;
#[cfg(target_os = "macos")]
mod waiting_mark;
#[cfg(target_os = "macos")]
mod walkthrough;

use tauri::AppHandle;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;

/// HyperMe's crash files: `crashes` in this process's log folder (#843), so a test copy's
/// crashes never reach the installed app's Diagnostics or Report a problem. The crash hook and
/// the Report bundle both read it here.
#[cfg(target_os = "macos")]
pub(crate) fn crash_files(logs: &install::LogFolder) -> hyperme_platform::crash::LocalCrashFiles {
    hyperme_platform::crash::LocalCrashFiles::for_home(
        logs.home(),
        logs.dir(),
        env!("CARGO_PKG_VERSION"),
    )
}

/// The head of `main`, its first steps in this order (#820 AC-4, #843): the verdict, and a
/// refusal when this is the installed app started by a test script
/// ([`install::REQUIRE_TEST_COPY`] set in the environment): a line on standard error and exit
/// status [`install::REFUSED_EXIT`], before the crash hook (the first thing that touches a log
/// folder) and before anything else opens a data folder, the keychain or a log. The same for a
/// test copy given a folder of its own that it may not use ([`install::DEV_DATA`]). Otherwise this
/// process's log folder, made here once, with the crash hook installed in it; `main` hands it to
/// the app as managed state.
#[cfg(target_os = "macos")]
fn head() -> install::LogFolder {
    // Spec 671, AC-27: a rig build given a scenario off a hosted runner stops here.
    #[cfg(feature = "rig")]
    rig::begin();
    let require = std::env::var_os(install::REQUIRE_TEST_COPY);
    if install::refuses_to_start(install::running_kind(), require.as_deref()) {
        eprintln!(
            "HyperMe: {} is set, so a test script started this; the installed app does not start for one.",
            install::REQUIRE_TEST_COPY
        );
        std::process::exit(install::REFUSED_EXIT);
    }
    if let Err(why) = install::take_own_data() {
        eprintln!("HyperMe: {} {why}", install::DEV_DATA);
        std::process::exit(install::REFUSED_EXIT);
    }
    let logs = install::LogFolder::of_this_process();
    start_crash_folder(&logs).install();
    logs
}

/// `builder` with the log folder `head` made as the app's managed state, which every log writer
/// and reader takes (`runtime::log_folder`, #843).
#[cfg(target_os = "macos")]
fn with_logs<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
    logs: install::LogFolder,
) -> tauri::Builder<R> {
    builder.manage(install::Logs(logs))
}

/// The crash hook's steps before it installs (spec 200, R-23, R-25): the crash folder in `logs`
/// pruned and its notice taken; the folder the hook then writes to on a panic, keeping it to ten
/// files from the last 30 days. A crash since the last start puts the notice of R-25 in the menu.
#[cfg(target_os = "macos")]
fn start_crash_folder(logs: &install::LogFolder) -> hyperme_platform::crash::CrashFolder {
    let files = crash_files(logs);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    files.folder().prune(now);
    if files.folder().take_notice() {
        CRASHED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    files.folder().clone()
}

/// HyperMe crashed before this start (spec 200, R-25).
#[cfg(target_os = "macos")]
static CRASHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The menu and its crash notice, kept so a click can take the notice away (R-25).
#[cfg(target_os = "macos")]
static CRASH_NOTICE: std::sync::Mutex<Option<(Menu<tauri::Wry>, MenuItem<tauri::Wry>)>> =
    std::sync::Mutex::new(None);

/// The crash notice was clicked: open Report a problem and remove the notice, so it shows once
/// per crash.
#[cfg(target_os = "macos")]
fn crash_notice_clicked(app: &AppHandle) {
    settings::open(app, "diagnostics/report");
    let taken = CRASH_NOTICE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some((menu, item)) = taken {
        let _ = menu.remove(&item);
    }
}

/// The pill window's label.
#[cfg(target_os = "macos")]
const PILL: &str = "pill";

/// Whether HyperMe brings itself to the front when it launches: no, so a launch at login or from
/// a script never takes focus from the app the user is typing in (#130). Windows that should
/// come forward (the walkthrough, Home, Settings) activate the app themselves.
#[cfg(any(target_os = "macos", test))]
fn activate_at_launch() -> bool {
    false
}

/// The first line of `main` (#1301): keeps to the system's own tools (`hyperme_core::tools`).
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn keep_to_system_tools() {
    // SAFETY: called first in `main`, while the process has one thread, so nothing else reads or
    // changes the environment meanwhile.
    unsafe { std::env::set_var("PATH", hyperme_core::tools::SYSTEM_FOLDERS) };
}

fn main() {
    #[cfg(target_os = "macos")]
    keep_to_system_tools();
    #[cfg(target_os = "macos")]
    let logs = head();
    let builder = tauri::Builder::default();
    // The commands and events, typed for the pages (spec 257, R-8).
    #[cfg(target_os = "macos")]
    let specta = bindings::builder();
    #[cfg(target_os = "macos")]
    let builder = with_logs(builder, logs)
        .activate_ignoring_other_apps(activate_at_launch())
        // Not Tauri's default app menu: its ⌘Q quits HyperMe whenever one of its windows is in
        // front. Here ⌘Q closes that window and dictation keeps running.
        .menu(lifecycle::app_menu)
        .plugin(tauri_nspanel::init())
        // The save panel for Save audio in History.
        .plugin(tauri_plugin_dialog::init())
        // History's player reads a dictation's audio here (home::serve_audio).
        .register_asynchronous_uri_scheme_protocol(home::AUDIO_SCHEME, |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let webview = ctx.webview_label().to_owned();
            std::thread::spawn(move || {
                responder.respond(home::serve_audio(&app, &webview, &request))
            });
        })
        .invoke_handler(specta.invoke_handler());
    // Spec 671, slice 7: the end-to-end driver, in a rig build only, and only once `head` has
    // accepted a scenario (so only on a hosted runner): its WebDriver server listens on loopback
    // from setup on, and a rig build started without a scenario is a test copy like any other.
    #[cfg(all(target_os = "macos", feature = "rig"))]
    let builder = if rig::driver_on() {
        builder
            .plugin(tauri_plugin_wdio::init())
            .plugin(tauri_plugin_wdio_webdriver::init())
    } else {
        builder
    };
    let app = builder
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            specta.mount_events(app);
            // Spec 922 R-33: before any window or listener of ours.
            #[cfg(target_os = "macos")]
            hyperme_platform::hotkey::macos::follow_the_keyboard();
            // Spec 975 R-16: the rig's `/rig/marks` reads the app through its handle, kept here
            // under a scenario only (the stand-ins start before Tauri does).
            #[cfg(all(target_os = "macos", feature = "rig"))]
            rig::keep_app(app.handle());
            // One shared config.toml for every command (read once, reloaded when it changes).
            // Spec 560 (R-32, R-33): an older file's models move to [models] first, once.
            #[cfg(target_os = "macos")]
            let (migrated, limit_raised) = {
                let config = runtime::data_dir(app.handle()).join("config.toml");
                let migrated = hyperme_core::config_file::migrate_models_at(&config);
                // #1233 AC-7: the 120 s limit HyperMe wrote becomes 300 s, once.
                let limit_raised = hyperme_core::config_file::raise_max_length_at(&config);
                tauri::Manager::manage(app, hyperme_core::config_file::ConfigFile::new(config));
                (migrated, limit_raised)
            };
            // #480: Text Input Sources may only be asked on the main thread, which `setup` runs
            // on; card keys then read the remembered answer from any thread.
            #[cfg(target_os = "macos")]
            hyperme_platform::card_keys::macos::watch_input_source();
            // R-22: a menu-bar app, no Dock icon until a window such as Home opens.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            #[cfg(target_os = "macos")]
            home::init(app.handle());
            #[cfg(target_os = "macos")]
            calendar::init(app.handle());
            #[cfg(target_os = "macos")]
            samples::init(app.handle());
            // The dictionary store, with the old text file imported once (spec 93, D2).
            #[cfg(target_os = "macos")]
            dictionary::init(app.handle());
            // Fix a word in History adds to the dictionary (spec 93, D5).
            #[cfg(target_os = "macos")]
            home::set_dictionary(
                app.handle(),
                Box::new(dictionary::Fixer::new(app.handle().clone())),
            );
            #[cfg(target_os = "macos")]
            let menu = tray(app.handle())?;
            #[cfg(not(target_os = "macos"))]
            tray(app.handle())?;
            pill(app.handle())?;
            // Spec 391: the native bubble, before the runtime first settles the pill (so the page
            // never draws the bead beside it).
            // Spec 391, R-11: "Reset position" in the menu, with the native bubble only: now, or
            // once a screen appears when there is none at launch (#602).
            #[cfg(target_os = "macos")]
            {
                let reset_menu = menu.menu.clone();
                native_bubble::mac::install(app.handle(), move |app| {
                    if let Err(e) = add_reset_position(app, &reset_menu) {
                        tracing::warn!("could not add Reset position: {e}");
                    }
                });
            }
            // Spec 1293, R-5: "Start meeting", only where the Mac can have meetings.
            #[cfg(target_os = "macos")]
            if meetings::on()
                && let Err(e) = meetings::ask::add_item(app.handle(), &menu.menu)
            {
                tracing::warn!("could not add Start meeting: {e}");
            }
            #[cfg(target_os = "macos")]
            runtime::start(app.handle(), menu);
            #[cfg(target_os = "macos")]
            {
                deep_draft::launch(app.handle());
                deep_page::follow(app.handle());
            }
            // After start, which installs the log.
            #[cfg(target_os = "macos")]
            {
                migrated.log();
                if limit_raised {
                    tracing::info!("config.toml: dictation.max_length_s raised from 120 to 300");
                }
                // Spec 1364, section 8: the live checks read this line and assert that look.
                let black = hyperme_platform::native_bubble::macos::black_pill();
                tracing::info!("dictation look: {}", if black { "black" } else { "glass" });
            }
            #[cfg(target_os = "macos")]
            if native_bubble::mac::waiting() {
                tracing::info!("no screen to place Hyper on yet: waiting for one (#602)");
            }
            // Spec 391's slice 1 spike: the bead and its native hooks only, no dictation, jobs or
            // windows (`HYPERME_SPIKE_391=<log file>`, developer use).
            #[cfg(all(target_os = "macos", debug_assertions))]
            if spike391::on() {
                spike391::start(app.handle());
                return Ok(());
            }
            // Spec 391: the bubble's hover label and right-click menu.
            #[cfg(target_os = "macos")]
            bubble::mac::install(app.handle());
            // Who uses the microphone: before its readers, the alerts first.
            #[cfg(target_os = "macos")]
            tauri::Manager::manage(app, call_sense::make());
            // Daily tasks: roll-over, the morning card and the connectors' syncs (#92).
            #[cfg(target_os = "macos")]
            tasks::start(
                app.handle(),
                native_bubble::mac::watch_presence(app.handle()),
            );
            // Spec 1293: Meetings; it keeps its rows beside the to-dos.
            #[cfg(target_os = "macos")]
            {
                meetings::sign::install(app.handle(), meetings::on());
                meetings::init(app.handle(), meetings::on());
            }
            #[cfg(target_os = "macos")]
            learn_questions::start(app.handle());
            // Spec 391, slice 5: what waits at start shows on Hyper as a still mark.
            #[cfg(target_os = "macos")]
            waiting_mark::refresh(app.handle());
            // The Commands page's Undo ends at local midnight (spec 27, R-15a).
            #[cfg(target_os = "macos")]
            command_page::start_undo_expiry(app.handle());
            #[cfg(target_os = "macos")]
            {
                let opened = walkthrough::open_if_needed(app.handle());
                // Issue 692: a missing permission is named on Hyper instead of a silent key.
                permission_notice::mac::start(app.handle(), opened);
            }
            // For measuring and checking Home by eye during development (spec 98, AC-2):
            // `HYPERME_OPEN_HOME=history` opens Home at that target on launch.
            #[cfg(target_os = "macos")]
            if let Some(target) = std::env::var_os("HYPERME_OPEN_HOME") {
                home::open(app.handle(), &target.to_string_lossy());
            }
            // `HYPERME_OPEN_SETTINGS=general` opens Home with the Settings sheet at that section.
            #[cfg(target_os = "macos")]
            if let Some(section) = std::env::var_os("HYPERME_OPEN_SETTINGS") {
                settings::open(app.handle(), &section.to_string_lossy());
            }
            // `HYPERME_PILL_DEMO=done|error|idle|draft` shows that pill state (or the draft panel's
            // preview, invented words, nothing saved) once the page has loaded.
            #[cfg(target_os = "macos")]
            if let Ok(which) = std::env::var("HYPERME_PILL_DEMO") {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    runtime::demo(&handle, &which);
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("HyperMe could not start");
    // `hyperme://` links from outside the app that come before setup has run (#140).
    #[cfg(target_os = "macos")]
    let mut links = connectors::PendingLinks::default();
    #[cfg(target_os = "macos")]
    let open_links = |app: &AppHandle, urls: Vec<String>| {
        for url in urls {
            if let Err(e) = connectors::open_link(app, &url) {
                tracing::warn!("{e}");
            }
        }
    };
    app.run(move |_app, _event| {
        // Opening HyperMe while it runs (`open`, a double-click in Finder) brings up the
        // walkthrough until it is done, then Home (spec 98, R-1), so a menu-bar app with no
        // window is never invisible.
        #[cfg(target_os = "macos")]
        match _event {
            tauri::RunEvent::Reopen { .. } => walkthrough::reopen(_app),
            // The walkthrough opens during setup, before launch has finished; once it has,
            // bring it to the front explicitly, as the app no longer activates itself (#130).
            tauri::RunEvent::Ready => {
                walkthrough::bring_to_front(_app);
                open_links(_app, links.ready());
            }
            tauri::RunEvent::Exit => {
                deep_draft::quit(&runtime::data_dir(_app));
                // After the agent has ended: this waits for the clipboard, which another app can hold.
                hyperme_platform::paste::macos::put_back_now();
                updater::quits(_app);
                meetings::quit(_app);
                #[cfg(feature = "rig")]
                rig::hold_exit();
                runtime::flush_exports();
                // #1465: last, so its line says that all of the above ran.
                #[cfg(feature = "rig")]
                rig::note_exit();
            }
            // `hyperme://` links from outside the app: a notification, a browser, `open`
            // (#140). The bundle's Info.plist registers the scheme (scripts/bundle-macos.sh);
            // macOS hands the links over at launch, maybe before setup, and while running.
            tauri::RunEvent::Opened { urls } => {
                let urls = urls.into_iter().map(String::from).collect();
                open_links(_app, links.opened(urls));
            }
            _ => {}
        }
    });
}

/// The menu's line that pauses the alerts (specs/1291-alerts, R-61).
#[cfg(target_os = "macos")]
pub(crate) const PAUSE_ALERTS_ID: &str = "pause-alerts";
#[cfg(target_os = "macos")]
pub(crate) const PAUSE_ALERTS: &str = "Pause alerts for 1 hour";
/// The same line while a pause runs.
#[cfg(target_os = "macos")]
pub(crate) const RESUME_ALERTS: &str = "Resume alerts";

/// The menu items whose text or state changes while the app runs, and the whole menu, which the
/// bubble's right-click shows too (spec 391, R-5).
#[cfg(target_os = "macos")]
pub(crate) struct TrayMenu {
    pub(crate) menu: Menu<tauri::Wry>,
    pub(crate) status: MenuItem<tauri::Wry>,
    pub(crate) retry: MenuItem<tauri::Wry>,
}

/// The menu-bar icon and its menu (docs/UX.md, "Menu-bar icon"): status, Paste last and Copy
/// last dictation (R-18), Open HyperMe (spec 98, R-1), Retry (R-31), Pause alerts, Dictionary,
/// Settings, Check for updates, Quit.
fn tray(app: &AppHandle) -> tauri::Result<Tray> {
    let status = MenuItem::with_id(app, "status", "Starting…", false, None::<&str>)?;
    let paste_last = MenuItem::with_id(
        app,
        "paste-last",
        "Paste last dictation",
        true,
        None::<&str>,
    )?;
    let open_home = MenuItem::with_id(app, "open-home", "Open HyperMe", true, None::<&str>)?;
    let copy_last = MenuItem::with_id(app, "copy-last", "Copy last dictation", true, None::<&str>)?;
    let retry = MenuItem::with_id(app, "retry", "Retry last dictation", false, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, Some("CmdOrCtrl+,"))?;
    // Spec 93, R-10: the dictionary one click from the menu.
    let dictionary = MenuItem::with_id(app, "dictionary", "Dictionary…", true, None::<&str>)?;
    #[cfg(target_os = "macos")]
    // Checks and installs signed updates when the user asks (docs/RELEASING.md); in a test copy
    // the line says updates are off and the updater is never registered (#750).
    let update = updater::menu_item(app)?;
    // No ⌘Q: in a HyperMe window it closes the window. The app menu's Quit shares the id
    // "quit" (lifecycle::QUIT), so this handler serves both.
    let quit = MenuItem::with_id(app, "quit", "Quit HyperMe", true, None::<&str>)?;
    // Specs/1291-alerts, R-61; on once daily tasks run (`runtime::show_pause`).
    #[cfg(target_os = "macos")]
    let pause = MenuItem::with_id(app, PAUSE_ALERTS_ID, PAUSE_ALERTS, false, None::<&str>)?;
    let separator = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &separator()?,
            &paste_last,
            &open_home,
            &copy_last,
            &retry,
            &separator()?,
            #[cfg(target_os = "macos")]
            &pause,
            &dictionary,
            &settings,
            #[cfg(target_os = "macos")]
            &update,
            &quit,
        ],
    )?;
    #[cfg(target_os = "macos")]
    if CRASHED.load(std::sync::atomic::Ordering::Relaxed) {
        let notice = MenuItem::with_id(
            app,
            "crash-notice",
            "HyperMe quit unexpectedly · Report a problem…",
            true,
            None::<&str>,
        )?;
        menu.insert(&notice, 1)?;
        *CRASH_NOTICE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((menu.clone(), notice));
    }
    TrayIconBuilder::with_id("hyperme")
        .icon(Image::new_owned(icon::speed_pill(), icon::SIZE, icon::SIZE))
        .icon_as_template(true)
        .tooltip("HyperMe")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            // #375: a changed correction in Home asks first.
            #[cfg(target_os = "macos")]
            "quit" => home::end(app, home::End::Quit),
            #[cfg(not(target_os = "macos"))]
            "quit" => app.exit(0),
            #[cfg(target_os = "macos")]
            lifecycle::CLOSE_WINDOW => lifecycle::close_front_window(app),
            #[cfg(target_os = "macos")]
            updater::MENU_ID => updater::clicked(app),
            #[cfg(target_os = "macos")]
            "crash-notice" => crash_notice_clicked(app),
            #[cfg(target_os = "macos")]
            id => runtime::menu_action(app, id),
            #[cfg(not(target_os = "macos"))]
            _ => {}
        })
        .build(app)?;
    Ok(tray_menu(menu, status, retry))
}

/// Spec 391, R-11: "Reset position" after "Settings…", in the menu-bar menu and so in the
/// bubble's right-click menu too. Only with the native bubble.
#[cfg(target_os = "macos")]
fn add_reset_position(app: &AppHandle, menu: &Menu<tauri::Wry>) -> tauri::Result<()> {
    let item = MenuItem::with_id(app, "reset-position", "Reset position", true, None::<&str>)?;
    let after = menu
        .items()?
        .iter()
        .position(|i| i.id() == "settings")
        .map_or(0, |i| i + 1);
    menu.insert(&item, after)
}

#[cfg(target_os = "macos")]
type Tray = TrayMenu;
#[cfg(target_os = "macos")]
fn tray_menu(
    menu: Menu<tauri::Wry>,
    status: MenuItem<tauri::Wry>,
    retry: MenuItem<tauri::Wry>,
) -> Tray {
    TrayMenu {
        menu,
        status,
        retry,
    }
}

// Elsewhere nothing updates the menu yet.
#[cfg(not(target_os = "macos"))]
struct Tray;
#[cfg(not(target_os = "macos"))]
fn tray_menu(
    _menu: Menu<tauri::Wry>,
    _status: MenuItem<tauri::Wry>,
    _retry: MenuItem<tauri::Wry>,
) -> Tray {
    Tray
}

/// The pill: hidden while idle in Phase 1 (docs/UX.md, U-1).
#[cfg(target_os = "macos")]
fn pill(app: &AppHandle) -> tauri::Result<()> {
    use tauri::{LogicalPosition, LogicalSize, Manager, Position, Size, WebviewUrl};
    use tauri_nspanel::{CollectionBehavior, PanelBuilder, PanelLevel, StyleMask, tauri_panel};

    tauri_panel! {
        panel!(PillPanel {
            config: {
                // R-23: never main, and key only while the quick sheet's ask box has the cursor
                // (spec 391, R-24) or a draft's Edit form is open (spec 381 R-18, owner,
                // 4 December 2026), so typing otherwise stays in the app in front; never while a
                // dictation's words are pasted into that app (issue 561).
                can_become_key_window: crate::runtime::panel_may_take_key(),
                can_become_main_window: false,
                is_floating_panel: true
            }
        })
    }

    let (width, height) = geometry::PILL_SIZE;
    let (x, y) = runtime::pill_origin(app, width);
    let panel = PanelBuilder::<_, PillPanel>::new(app, PILL)
        .url(WebviewUrl::App("pill.html".into()))
        .size(Size::Logical(LogicalSize::new(width, height)))
        .position(Position::Logical(LogicalPosition::new(x, y)))
        // Above full-screen apps (R-23).
        .level(PanelLevel::Status)
        // No title bar from Tauri; then the panel flag that keeps it from activating the app.
        .with_window(|window| {
            // The web view draws no background, so only the capsule shows (owner: no white
            // rectangle around the pill).
            window
                .decorations(false)
                .skip_taskbar(true)
                .transparent(true)
        })
        .add_style_mask(StyleMask::empty().nonactivating_panel())
        .collection_behavior(
            CollectionBehavior::new()
                .can_join_all_spaces()
                .full_screen_auxiliary()
                .stationary()
                .ignores_cycle(),
        )
        .no_activate(true)
        .becomes_key_only_if_needed(true)
        .hides_on_deactivate(false)
        .transparent(true)
        .opaque(false)
        .has_shadow(false)
        .build()?;
    // Nothing closes the pill (review of PR 461): ⌘W or any other close while the ask box has
    // the cursor lets go of the box, as Esc does.
    if let Some(window) = app.get_webview_window(PILL) {
        let handle = app.clone();
        window.on_window_event(move |event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                runtime::ask_release(&handle, true);
            }
        });
    }
    panel.hide();
    if std::env::var_os("HYPERME_SHOW_PILL").is_some() {
        // For checking the shape by eye during development.
        panel.show();
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn pill(_app: &AppHandle) -> tauri::Result<()> {
    // Linux and Windows follow macOS (CLAUDE.md); their pill is not built yet.
    Ok(())
}

#[cfg(test)]
mod tests {
    /// Set in a child of this test binary that runs one of `main`'s head tests ([`in_child`]).
    #[cfg(target_os = "macos")]
    const CHILD: &str = "HYPERME_HEAD_CHILD";

    /// The empty home the child's test runs over, made by the parent so it can list it after.
    #[cfg(target_os = "macos")]
    const CHILD_HOME: &str = "HYPERME_HEAD_HOME";

    /// Runs the test `name` of this binary again, alone, in a child process over `home`, with
    /// [`crate::install::REQUIRE_TEST_COPY`] set to `require`: `main`'s head reads the real
    /// environment there, and may exit or install the crash hook without touching this process.
    #[cfg(target_os = "macos")]
    fn in_child(name: &str, home: &std::path::Path, require: Option<&str>) -> std::process::Output {
        in_child_with(name, home, require, None)
    }

    /// [`in_child`] with `HYPERME_DEV_DATA` set to `data` (#1575).
    #[cfg(target_os = "macos")]
    fn in_child_with(
        name: &str,
        home: &std::path::Path,
        require: Option<&str>,
        data: Option<&std::path::Path>,
    ) -> std::process::Output {
        use crate::install::REQUIRE_TEST_COPY;
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .env(CHILD_HOME, home)
            // Should the forced home fail, the real home is the scratch one too.
            .env("HOME", home)
            .env_remove(REQUIRE_TEST_COPY)
            .env_remove("HYPERME_DEV_DATA");
        if let Some(value) = require {
            command.env(REQUIRE_TEST_COPY, value);
        }
        if let Some(value) = data {
            command.env("HYPERME_DEV_DATA", value);
        }
        let output = command.output().unwrap();
        let out = String::from_utf8_lossy(&output.stdout);
        assert!(
            out.contains("1 passed") || output.status.code() == Some(3),
            "{out}"
        );
        output
    }

    /// In the child: forces its home and `kind` on this thread, then runs `main`'s head.
    #[cfg(target_os = "macos")]
    fn head_in_child(kind: crate::install::Kind) -> crate::install::LogFolder {
        use crate::install::forced;
        let home = std::path::PathBuf::from(std::env::var_os(CHILD_HOME).unwrap());
        // The guards stay on this thread for the rest of the child's one test.
        std::mem::forget(forced::home(&home));
        std::mem::forget(forced::kind(kind));
        super::head()
    }

    /// In the child: the log folder the app manages once `main` hands `head`'s over
    /// ([`super::with_logs`]), as every log writer and reader takes it.
    #[cfg(target_os = "macos")]
    fn managed_in_child(logs: crate::install::LogFolder) -> crate::install::LogFolder {
        let app = super::with_logs(tauri::test::mock_builder(), logs)
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        crate::runtime::log_folder(app.handle())
    }

    /// A panic inside the child, caught, so the crash hook writes its file.
    #[cfg(target_os = "macos")]
    fn crash_in_child() {
        assert!(std::panic::catch_unwind(|| panic!("a test crash")).is_err());
    }

    /// #1301 AC-1, AC-2: once `main` has begun, a tool is the system's.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_tool_is_the_systems_once_main_has_begun() {
        use std::os::unix::fs::PermissionsExt as _;
        if std::env::var_os(CHILD).is_some() {
            super::keep_to_system_tools();
            let out = std::process::Command::new("sw_vers")
                .arg("-productName")
                .output()
                .unwrap();
            assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "macOS");
            return;
        }
        let home = crate::install::scratch_home::Home::new("system-tools");
        let other = home.path().join("sw_vers");
        std::fs::write(&other, "#!/bin/sh\necho another\n").unwrap();
        std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o755)).unwrap();
        let name = "tests::a_tool_is_the_systems_once_main_has_begun";
        let path = format!("{}:/usr/bin:/bin", home.path().display());
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([name, "--exact", "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .env("PATH", path)
            .output()
            .unwrap();
        let out = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && out.contains("1 passed"),
            "{output:?}"
        );
    }

    /// #820 AC-4, the costly case: the installed app started with the app's own variable set in
    /// its environment (as a test script sets it) exits with status 3 in `main`'s head, and
    /// never reaches the crash hook: its crash notice is left as it was, and nothing is created.
    #[cfg(target_os = "macos")]
    #[test]
    fn mains_head_refuses_a_test_scripts_start_of_the_installed_app() {
        use crate::install::Kind;
        use crate::install::scratch_home::Home;
        if std::env::var_os(CHILD).is_some() {
            head_in_child(Kind::Installed);
            panic!("the installed app went past the refusal");
        }
        let home = Home::new("head-refused");
        let crashes = home.path().join("Library/Logs/HyperMe/crashes");
        std::fs::create_dir_all(&crashes).unwrap();
        std::fs::write(crashes.join("crashed"), "1").unwrap();
        let before = home.created();
        let name = "tests::mains_head_refuses_a_test_scripts_start_of_the_installed_app";
        let output = in_child(name, home.path(), Some("1"));
        let err = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{err}");
        assert!(err.contains(crate::install::REQUIRE_TEST_COPY), "{err}");
        assert_eq!(home.created(), before);
    }

    /// #820 AC-4, #843, the other way: a normal start of the installed app (no variable) goes
    /// past `main`'s head, with its log folder `~/Library/Logs/HyperMe` and the crash hook
    /// writing there, as before.
    #[cfg(target_os = "macos")]
    #[test]
    fn mains_head_starts_the_installed_app_with_its_crash_hook() {
        use crate::install::Kind;
        use crate::install::scratch_home::Home;
        if std::env::var_os(CHILD).is_some() {
            let logs = managed_in_child(head_in_child(Kind::Installed));
            assert!(logs.dir().ends_with("Library/Logs/HyperMe"), "{logs:?}");
            crash_in_child();
            return;
        }
        let home = Home::new("head-installed");
        let name = "tests::mains_head_starts_the_installed_app_with_its_crash_hook";
        let output = in_child(name, home.path(), None);
        assert!(output.status.success(), "{output:?}");
        let created = home.created();
        assert!(
            created
                .iter()
                .any(|f| f.starts_with("Library/Logs/HyperMe/crashes/crash-")),
            "{created:?}"
        );
    }

    /// #843 AC-1, AC-6, the costly case (the verifier of PR 895, D to H): a test copy started by
    /// a test script, from a home with no folders, goes past `main`'s head, and its crash hook,
    /// warnings file, timing log and permissions log, each given the log folder the head made,
    /// write under `~/Library/Logs/HyperMe Dev` and create nothing under
    /// `~/Library/Logs/HyperMe`.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_test_copys_start_writes_nothing_under_the_installed_apps_logs() {
        use crate::install::Kind;
        use crate::install::scratch_home::Home;
        use hyperme_core::traits::TimingLog as _;
        use hyperme_core::warnings::LineSink as _;
        if std::env::var_os(CHILD).is_some() {
            let logs = managed_in_child(head_in_child(Kind::TestCopy));
            assert!(logs.dir().ends_with("Library/Logs/HyperMe Dev"), "{logs:?}");
            crate::runtime::warnings_file(&logs).write_line("a warning");
            crate::runtime::timing_log(&logs, &Default::default())
                .record(&crate::install::scratch_home::timing_line());
            crate::walkthrough::append_permissions(&logs, "accessibility=1");
            crash_in_child();
            return;
        }
        let home = Home::new("head-test-copy");
        let name = "tests::a_test_copys_start_writes_nothing_under_the_installed_apps_logs";
        let output = in_child(name, home.path(), Some("1"));
        assert!(output.status.success(), "{output:?}");
        let created = home.created();
        let dev = "Library/Logs/HyperMe Dev";
        for file in ["warnings.log", "timing.tsv", "permissions.log", "crashes"] {
            assert!(created.contains(&format!("{dev}/{file}")), "{created:?}");
        }
        for path in &created {
            assert!(
                matches!(path.as_str(), "Library" | "Library/Logs") || path.starts_with(dev),
                "{path} in {created:?}"
            );
        }
    }

    /// The data folder of this process, as the app asks for it.
    #[cfg(target_os = "macos")]
    fn data_dir_in_child() -> std::path::PathBuf {
        let home = std::path::PathBuf::from(std::env::var_os(CHILD_HOME).unwrap());
        crate::runtime::data_dir_in(home.join("Library").join("Application Support"))
    }

    /// #1575 AC-1: a test copy given a folder keeps its data there, and its logs and crash files
    /// in its `logs`; nothing is made under `~/Library`.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_test_copy_keeps_everything_in_the_folder_it_is_given() {
        use crate::install::Kind;
        use crate::install::scratch_home::Home;
        use hyperme_core::traits::TimingLog as _;
        use hyperme_core::warnings::LineSink as _;
        if std::env::var_os(CHILD).is_some() {
            let logs = managed_in_child(head_in_child(Kind::DevApp));
            crate::runtime::warnings_file(&logs).write_line("a warning");
            crate::runtime::timing_log(&logs, &Default::default())
                .record(&crate::install::scratch_home::timing_line());
            crate::walkthrough::append_permissions(&logs, "accessibility=1");
            crash_in_child();
            std::fs::write(data_dir_in_child().join("config.toml"), "").unwrap();
            return;
        }
        let home = Home::new("own-data");
        let name = "tests::a_test_copy_keeps_everything_in_the_folder_it_is_given";
        let own = home.path().join("mine").join("copy 1");
        let output = in_child_with(name, home.path(), Some("1"), Some(&own));
        assert!(output.status.success(), "{output:?}");
        let created = home.created();
        for file in [
            "config.toml",
            "logs/warnings.log",
            "logs/timing.tsv",
            "logs/permissions.log",
            "logs/crashes",
        ] {
            let file = format!("mine/copy 1/{file}");
            assert!(created.contains(&file), "{file} not in {created:?}");
        }
        assert!(
            created.iter().all(|path| path.starts_with("mine")),
            "{created:?}"
        );
    }

    /// #1575 AC-2, the costly case: the installed app keeps its own folders with the variable
    /// set, to a good folder or a bad one, and makes nothing there.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_installed_app_ignores_a_test_copys_folder() {
        use crate::install::Kind;
        use crate::install::scratch_home::Home;
        if std::env::var_os(CHILD).is_some() {
            let logs = head_in_child(Kind::Installed);
            assert!(logs.dir().ends_with("Library/Logs/HyperMe"), "{logs:?}");
            let data = data_dir_in_child();
            assert!(
                data.ends_with("Library/Application Support/HyperMe"),
                "{data:?}"
            );
            return;
        }
        let home = Home::new("own-data-installed");
        let name = "tests::the_installed_app_ignores_a_test_copys_folder";
        for data in [home.path().join("mine"), "not/absolute".into()] {
            let output = in_child_with(name, home.path(), None, Some(&data));
            assert!(output.status.success(), "{output:?}");
            assert_eq!(home.created(), Vec::<String>::new(), "{data:?}");
        }
    }

    /// #1575 AC-3, the costly case: a test copy whose folder is, holds or is inside a folder of
    /// either HyperMe, however it is written, or is not a plain absolute path, stops with status
    /// 3 before it writes anything. It never goes on with another folder.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_test_copy_given_a_real_folder_does_not_start() {
        use crate::install::Kind;
        use crate::install::scratch_home::Home;
        if std::env::var_os(CHILD).is_some() {
            head_in_child(Kind::DevApp);
            panic!("the test copy went past the refusal");
        }
        let home = Home::new("own-data-refused");
        let library = home.path().join("Library");
        let support = library.join("Application Support");
        for folder in [
            support.join("HyperMe"),
            support.join("HyperMe Dev"),
            library.join("Logs/HyperMe"),
        ] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let link = home.path().join("link");
        std::os::unix::fs::symlink(support.join("HyperMe"), &link).unwrap();
        let nowhere = home.path().join("nowhere");
        std::os::unix::fs::symlink(support.join("HyperMe/none yet"), &nowhere).unwrap();
        // A folder of its own, but for one thing in it.
        for (own, thing, real) in [
            ("a", "logs", library.join("Logs/HyperMe")),
            ("b", "config.toml", support.join("HyperMe/config.toml")),
        ] {
            let own = home.path().join(own);
            std::fs::create_dir(&own).unwrap();
            std::os::unix::fs::symlink(real, own.join(thing)).unwrap();
        }
        let before = home.created();
        let name = "tests::a_test_copy_given_a_real_folder_does_not_start";
        for data in [
            support.join("HyperMe"),
            support.join("HyperMe Dev"),
            support.join("HyperMe/history"),
            support.join("hyperme dev/x"),
            library.join("Logs/HyperMe"),
            library.join("Logs/HyperMe Dev"),
            support.clone(),
            home.path().to_path_buf(),
            link.join("mine"),
            nowhere,
            home.path().join("a"),
            home.path().join("b"),
            home.path().join("mine/../mine"),
            "mine".into(),
            "".into(),
        ] {
            let output = in_child_with(name, home.path(), Some("1"), Some(&data));
            let err = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(3), "{data:?}: {err}");
            assert!(err.contains("HYPERME_DEV_DATA"), "{data:?}: {err}");
            assert_eq!(home.created(), before, "{data:?}");
        }
    }

    /// #843 AC-1: crash files go to the log folder: a test copy's, the dev app included, under
    /// `HyperMe Dev`; the installed app's under `HyperMe`, as before.
    #[cfg(target_os = "macos")]
    #[test]
    fn crash_files_follow_the_log_folder() {
        use crate::install::{Kind, LogFolder, forced};
        let home = std::path::Path::new("/Users/me");
        let _home = forced::home(home);
        for (kind, folder) in [
            (Kind::DevApp, "HyperMe Dev"),
            (Kind::TestCopy, "HyperMe Dev"),
            (Kind::Installed, "HyperMe"),
        ] {
            let _forced = forced::kind(kind);
            let logs = LogFolder::of_this_process();
            assert_eq!(
                super::crash_files(&logs).folder().dir(),
                home.join("Library/Logs").join(folder).join("crashes"),
                "{kind:?}"
            );
        }
    }

    /// #843 AC-1, AC-6: the crash hook's start steps, run over an empty home, leave it empty and
    /// name the log folder's `crashes` as the folder it writes to.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_crash_hooks_start_creates_nothing() {
        use crate::install::scratch_home::Home;
        use crate::install::{Kind, LogFolder, forced};
        for (kind, folder) in [
            (Kind::DevApp, "HyperMe Dev"),
            (Kind::TestCopy, "HyperMe Dev"),
            (Kind::Installed, "HyperMe"),
        ] {
            let home = Home::new("crash-hook");
            let _home = forced::home(home.path());
            let _forced = forced::kind(kind);
            let logs = LogFolder::of_this_process();
            let started = super::start_crash_folder(&logs);
            assert_eq!(
                started.dir(),
                home.path()
                    .join("Library/Logs")
                    .join(folder)
                    .join("crashes"),
                "{kind:?}"
            );
            assert_eq!(home.created(), Vec::<String>::new(), "{kind:?}");
        }
    }

    /// #835 AC-5 (the verifier of PR 895, B): `main` hands a `hyperme://` link from outside to
    /// the app only through `PendingLinks::opened`, which drops it in a test copy (tested in
    /// `connectors`), and the links that waited only through `PendingLinks::ready`.
    #[test]
    fn outside_links_reach_the_app_only_through_pending_links() {
        let main = include_str!("main.rs");
        let main = &main[..main.find("#[cfg(test)]\nmod tests").unwrap()];
        let opened = &main[main.find("tauri::RunEvent::Opened { urls } => {").unwrap()..];
        let opened = &opened[..opened.find("\n            }").unwrap()];
        assert!(
            opened.contains("open_links(_app, links.opened(urls));"),
            "{opened}"
        );
        let calls: Vec<&str> = main
            .match_indices("open_links(_app, ")
            .map(|(at, _)| &main[at..at + main[at..].find(';').unwrap()])
            .collect();
        assert_eq!(
            calls,
            [
                "open_links(_app, links.ready())",
                "open_links(_app, links.opened(urls))"
            ]
        );
    }

    /// #130: launching HyperMe must not take focus from the app in front. Tauri activates the
    /// app at launch unless told not to; windows that should come forward (the walkthrough,
    /// Home, Settings) activate it themselves.
    #[test]
    fn launch_does_not_take_focus() {
        assert!(!super::activate_at_launch());
    }

    /// A card key froze the app (live check of PR 470): a lock taken in an `if let`, `while let`
    /// or `match` condition is held through its block, so ↵, ⌘↵ or a digit on a command card
    /// locked the shared state twice. A card key reads what it needs under one lock, in one
    /// block that ends before any call, and checks there that its card is still on screen.
    #[test]
    fn card_keys_never_call_on_while_holding_the_lock() {
        let runtime = include_str!("runtime.rs");
        let keys = &runtime[runtime.find("fn card_key_event(").expect("card_key_event")..];
        let keys = &keys[..keys.find("\n}\n").expect("end of fn")];
        assert_eq!(keys.matches("lock(").count(), 1, "one read under one lock");
        let read = &keys[keys.find("lock(").unwrap()..];
        let read = &read[..read.find("\n    };\n").expect("the read's block")];
        assert!(read.contains("is_current(serial)"));
        assert!(read.contains("card.answer("));
        // Its command is the shown card's, never the last one armed, whose card may not be up yet.
        assert!(read.contains("card.and_then(pill::command_serial)"));
        assert!(!read.contains("command.current()"));
        for head in ["if let ", "while let ", "match "] {
            for (at, _) in keys.match_indices(head) {
                let condition = &keys[at..];
                let condition = &condition[..condition.find('{').unwrap_or(condition.len())];
                assert!(!condition.contains("lock("), "a lock in `{condition}`");
            }
        }
    }

    /// Whether `code` calls `name` (a function of the same file, or a method written `.name`), not
    /// a longer name or another module's.
    fn calls(code: &str, name: &str) -> bool {
        code.match_indices(&format!("{name}(")).any(|(at, _)| {
            let before = &code[..at];
            name.starts_with('.')
                || !(before.ends_with("fn ")
                    || before.ends_with(|c: char| ".:_".contains(c) || c.is_alphanumeric()))
        })
    }

    /// `code` without what it only hands over to run later: a spawned task, one posted to the
    /// main thread, the sheet keys' sink.
    fn runs_now(code: &str) -> String {
        let mut left = code.to_owned();
        for later in ["spawn(", "run_on_main_thread(", "ordered("] {
            while let Some(at) = left.find(later) {
                let mut depth = 0;
                let end = left[at..].char_indices().find_map(|(i, c)| {
                    depth += i32::from(c == '(') - i32::from(c == ')');
                    (c == ')' && depth == 0).then_some(at + i + 1)
                });
                left.replace_range(at..end.unwrap_or(left.len()), "later");
            }
        }
        left
    }

    /// `source` without its comment lines.
    fn without_comments(source: &str) -> String {
        let lines = source.lines().filter(|l| !l.trim_start().starts_with("//"));
        lines.map(|l| format!("{l}\n")).collect()
    }

    /// The code that runs while a guard from `lock(` is held: to the end of the guard's block, or
    /// its `drop` there, when a `let` keeps it; otherwise to the end of the statement, a `match`
    /// or `if let` with its block, a plain `if` without (its condition's guard goes first). What
    /// follows a `drop` in an inner block, to that block's end, is left out. Not seen: a closure
    /// another function runs under its own guard (`show_when`'s `may`).
    fn under_the_lock(code: &str) -> Vec<String> {
        let mut spans = Vec::new();
        for (at, _) in code.match_indices("lock(") {
            let line = &code[code[..at].rfind('\n').map_or(0, |n| n + 1)..at];
            if line.ends_with("fn ")
                || line.ends_with(|c: char| c == '.' || c == '_' || c.is_alphanumeric())
            {
                continue;
            }
            let call = &code[at..at + code[at..].find(')').unwrap() + 1];
            let rest = &code[at + call.len()..];
            let start = line.trim();
            // `let shared = lock(app);`, or a reference into it, which keeps it as long.
            let kept = start.starts_with("let ")
                && (rest.starts_with(';')
                    || ["= &", "= &mut", "= &mut *"]
                        .iter()
                        .any(|r| start.ends_with(r)));
            let name = start.trim_start_matches("let ").trim_start_matches("mut ");
            let dropped = format!("drop({})", name.split(' ').next().unwrap());
            let plain_if =
                start.trim_start_matches("} else ").starts_with("if") && !start.contains("let ");
            let arm = start.ends_with("=>");
            let (mut blocks, mut parens) = (0, 0);
            let mut gone_in = None;
            let mut held = String::new();
            for (i, c) in rest.char_indices() {
                let top = blocks == 0 && parens == 0;
                match c {
                    '{' if top && plain_if => {}
                    '{' => blocks += 1,
                    '}' => blocks -= 1,
                    '(' | '[' => parens += 1,
                    // A `)` that closes a call around the lock does not end the statement.
                    ')' | ']' => parens = (parens - 1).max(0),
                    _ => {}
                }
                let drops = kept && gone_in.is_none() && rest[i..].starts_with(&dropped);
                let over = if kept {
                    drops && blocks == 0
                } else {
                    (top && plain_if && c == '{')
                        || (blocks == 0 && parens == 0 && (";}".contains(c) || (arm && c == ',')))
                };
                if over || blocks < 0 {
                    break;
                }
                if drops {
                    gone_in = Some(blocks);
                }
                gone_in = gone_in.filter(|inner| blocks >= *inner);
                if gone_in.is_none() {
                    held.push(c);
                }
            }
            // What stands before the lock on its line runs under it too: `f(lock(app).on)`.
            spans.push(format!("{line}{call}{}", runs_now(&held)));
        }
        spans
    }

    /// Tauri's calls that wait for the main thread: menu setters, window and screen getters. Each
    /// posts to it and waits for the answer, with no timeout. Not `emit_to`, `set_size` or
    /// `set_position`, which only post.
    const WAITS_FOR_MAIN: [&str; 15] = [
        ".set_text",
        ".set_enabled",
        ".set_checked",
        ".is_visible",
        ".is_focused",
        ".scale_factor",
        ".outer_position",
        ".outer_size",
        ".inner_position",
        ".inner_size",
        ".current_monitor",
        ".primary_monitor",
        ".available_monitors",
        ".monitor_from_point",
        ".cursor_position",
    ];

    /// The spans of `source` under the lock that make one of those calls, or call one of its own
    /// functions that does, at any depth.
    fn waits_under_the_lock(source: &str) -> Vec<String> {
        let code = without_comments(source);
        let functions: Vec<(&str, String)> = code
            .match_indices("fn ")
            .filter_map(|(at, _)| {
                let from = &code[at + 3..];
                let name = &from[..from.find(['(', '<'])?];
                let line = &code[code[..at].rfind('\n').map_or(0, |n| n + 1)..at];
                let indent = &line[..line.len() - line.trim_start().len()];
                let body = &from[..from.find(&format!("\n{indent}}}\n"))?];
                Some((name, runs_now(body)))
            })
            .collect();
        let mut waits: Vec<&str> = WAITS_FOR_MAIN.to_vec();
        loop {
            let found: Vec<&str> = functions
                .iter()
                .filter(|(name, body)| {
                    !waits.contains(name) && waits.iter().any(|w| calls(body, w))
                })
                .map(|(name, _)| *name)
                .collect();
            if found.is_empty() {
                break;
            }
            waits.extend(found);
        }
        under_the_lock(&code)
            .into_iter()
            .filter(|held| waits.iter().any(|w| calls(held, w)))
            .collect()
    }

    /// #1250: no code waits for the main thread while it holds the runtime's lock. The main
    /// thread takes that lock too (`pill_view`, `pill_clicked`), so each would wait for the
    /// other until the app is force-quit.
    #[test]
    fn nothing_waits_for_the_main_thread_under_the_runtimes_lock() {
        let runtime = include_str!("runtime.rs");
        let runtime = &runtime[..runtime.find("#[cfg(test)]\nmod tests").expect("the tests")];
        assert!(under_the_lock(runtime).len() > 100, "the locks are found");
        let waits = waits_under_the_lock(runtime);
        assert!(waits.is_empty(), "{waits:#?}");
    }

    /// The check above sees each shape a guard is held in, and not a call made after it is gone.
    #[test]
    fn the_lock_check_sees_every_shape_of_a_held_guard() {
        let place = "fn place(app: &A) {\n    area(app);\n}\n\
                     fn area(app: &A) {\n    app.primary_monitor();\n}\n";
        for held in [
            "let _ = lock(app).status.set_text(line);",
            "let _ = lock(app).status.clone().set_text(line);",
            "let shared = lock(&app);\nif on { shared.retry.set_enabled(on); }",
            "let shared = lock(&app);\nif on { drop(shared); return; }\nitem.set_text(line);",
            "let menu = &lock(app).menu;\nmenu.status.set_text(line);",
            "let shared = &mut *lock(app);\nshared.status.set_text(line);",
            "if let Some(item) = lock(app).item.as_ref() { item.set_text(line); }",
            "match kind(&lock(app)) { Some(_) => item.set_text(line), None => {} }",
            "let shared = lock(app);\nplace(app);",
            "let retry = &mut lock(app).retry;\nretry.set_enabled(on);",
            "spawn(async move { lock(app).retry.set_enabled(on); });",
            "let _ = item.set_enabled(lock(app).on);",
            "place(&lock(app));",
        ] {
            let code = format!("{place}fn f() {{\n{held}\n}}\n");
            assert_eq!(waits_under_the_lock(&code).len(), 1, "{held}");
        }
        for free in [
            "let item = lock(app).status.clone();\nitem.set_text(line);",
            "let item = {\nlet shared = lock(app);\nshared.item.clone()\n};\nitem.set_text(line);",
            "let shared = lock(app);\nlet item = shared.item.clone();\ndrop(shared);\nitem.set_text(line);",
            "if lock(app).busy { place(app); }",
            "let held = std::mem::take(&mut lock(app).held);\nplace(app);",
            "let shared = lock(app);\nreplace(app);\nwindow.set_size(size);",
            "let shared = lock(app);\nif gone {\ndrop(shared);\nplace(app);\nreturn;\n}\nshared.view = view;",
            "if let Some(card) = lock(app).notice.take() { spawn(async move { place(app); }); }",
        ] {
            let code = format!("{place}fn f() {{\n{free}\n}}\n");
            assert_eq!(waits_under_the_lock(&code), Vec::<String>::new(), "{free}");
        }
    }

    /// #545: a key's answer carries its card's serial, so it acts only on that card; the
    /// serial-less commands (clicks from the page) act on whatever card is on screen when they
    /// run, which may be one shown after the key was read.
    #[test]
    fn card_keys_answer_with_their_cards_serial() {
        let runtime = include_str!("runtime.rs");
        let keys = &runtime[runtime.find("fn card_key_event(").expect("card_key_event")..];
        let keys = &keys[..keys.find("\n}\n").expect("end of fn")];
        for click in [
            "card_open_today(",
            "card_action(",
            "card_dismiss(",
            "card_later(",
            "card_later_back(",
            "card_later_pick(",
            "answer_copy(",
            "answer_paste(",
            "answer_paste_words(",
            "answer_open(",
            "answer_regenerate(",
        ] {
            assert!(
                !keys.contains(click),
                "a key calls `{click}` without its serial"
            );
        }
    }

    /// #1213, #1256: one global mouse monitor in the whole app, Hyper's (`Bubble.swift`). Two go
    /// deaf once both were removed and added again after a click on a window of ours (macOS 26);
    /// `testOnlyOneGlobalMonitor` counts them in Swift, this in Rust, where there is none.
    #[test]
    fn rust_adds_no_global_mouse_monitor() {
        fn rust_files(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if !path.ends_with("target") {
                        rust_files(&path, found);
                    }
                } else if path.extension().is_some_and(|e| e == "rs") {
                    found.push(path);
                }
            }
        }
        let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        rust_files(&here.join("src"), &mut files);
        rust_files(&here.join("../../crates"), &mut files);
        assert!(files.iter().any(|f| f.ends_with("bubble.rs")));
        let call = concat!("addGlobalMonitor", "ForEvents");
        let adds: Vec<_> = files
            .iter()
            .filter(|f| std::fs::read_to_string(f).unwrap().contains(call))
            .collect();
        assert!(adds.is_empty(), "{adds:?}");
    }

    /// Spec 1293 (review of its join with the alerts): "Transcribe?" leaves by a click that may be the
    /// first of two, so the alert that waited for its place waits a little more, from before the
    /// panel is empty. Otherwise the second click answers an alert that nobody read.
    #[test]
    fn no_alert_rises_under_the_click_that_answers_a_meeting() {
        let runtime = include_str!("runtime.rs");
        for path in ["fn close_meeting_card(", "fn dismiss_card_when("] {
            let body = &runtime[runtime.find(path).expect(path)..];
            let body = &body[..body.find("\n}\n").expect("end of fn")];
            let waits = body.find("wait_out_a_double_click(app)").expect(path);
            assert!(waits < body.find("settle_when(app").expect(path), "{path}");
        }
        // Nor does what a card kept: a Draft, a deep task's run, a message.
        let later = "rises_after_a_double_click(app);";
        for (path, at_once) in [
            ("\nfn hide_as(", "match freed {"),
            ("\nfn settle_when(", "after_kept_panel(app)"),
        ] {
            let body = &runtime[runtime.find(path).expect(path)..];
            let waits = body.find(later).expect(path);
            assert!(waits < body.find(at_once).expect(path), "{path}");
        }
        let rises = &runtime[runtime.find("fn rises_after_a_double_click(").unwrap()..];
        let sleep = rises.find("sleep(pill::DOUBLE_CLICK)").expect("how long");
        assert!(sleep < rises.find("after_kept_panel(&app)").expect("then it rises"));
    }

    /// R-2, R-23 (review of PR 405, code 2): the pill's panel can never become key and never
    /// activates the app, and the bubble only clears its Resizable bit
    /// (`hyperme_platform::bubble::Panel::make_non_resizable`, tested there). The panel is an
    /// AppKit window made on the main thread, so its flags are checked where they are set.
    #[test]
    fn the_pill_panel_is_never_key_and_never_activates() {
        let main = include_str!("main.rs");
        let pill = &main[main.find("panel!(PillPanel").expect("the pill's panel")..];
        let pill = &pill[..pill.find("fn pill(").unwrap_or(pill.len())];
        // Key only while the ask box has the cursor (spec 391, R-24) or a draft's Edit form is
        // open (spec 381, owner, 4 December 2026): one holder, read when AppKit asks, and nobody
        // until the box is clicked or Edit opens.
        assert!(pill.contains("can_become_key_window: crate::runtime::panel_may_take_key()"));
        #[cfg(target_os = "macos")]
        assert!(!crate::runtime::panel_may_take_key());
        // Review of PR 461 and PR 470: every path that changes the view hands the keyboard back
        // when the ask box or an Edit form had it: a pill or card in its place, and a close (the
        // panel stays ordered in beside the native bubble, so hiding the view is not enough).
        let runtime = include_str!("runtime.rs");
        // `hide_when` and a dictation Hyper draws both empty the panel through `hide_as`.
        for path in ["fn show_when(", "fn show_card_as(", "fn hide_as("] {
            let body = &runtime[runtime.find(path).expect(path)..];
            let body = &body[..body.find("\n}\n").expect("end of fn")];
            assert!(body.contains("had_key"), "{path} reads the key holder");
            assert!(
                body.contains("give_keyboard_back(app)"),
                "{path} gives the keyboard back"
            );
        }
        // #1243, spec 1049 R-14b: what takes the native panel's place ends it at once, a panel
        // still fading out too; an emptied slot lets it fade.
        for (path, calls) in [
            (
                "fn show_when(",
                ["close(app, generation, true)", "make_way(app)"].as_slice(),
            ),
            (
                "fn show_card_as(",
                &["close(app, generation, true)", "make_way(app)"],
            ),
            ("fn hide_as(", &["close(app, generation, false)"]),
        ] {
            let body = &runtime[runtime.find(path).expect(path)..];
            let body = &body[..body.find("\n}\n").expect("end of fn")];
            for call in calls {
                let call = format!("quick_panel::mac::{call}");
                assert!(body.contains(&call), "{path} calls {call}");
            }
        }
        // The sheet shown again is not what takes its place: it takes over from its own fade (5.1).
        let show = &runtime[runtime.find("fn show_when(").expect("show_when")..];
        let way = show.find("make_way(app)").expect("make_way");
        assert!(show[..way].trim_end().ends_with(
            "} else if view.kind != crate::sheet_panel::KIND {\n        crate::quick_panel::mac::"
        ));
        // #1271: an opening ends the panel before it, and the runtime's word on the ask box counts
        // only while it is still true on the main thread.
        let native = include_str!("quick_panel.rs");
        let native = &native[native.find("pub mod mac {").expect("the panel's Mac side")..];
        let body = |head: &str| {
            let from = &native[native.find(head).expect(head)..];
            &from[..from.find("\n    }\n").expect("end of fn")]
        };
        assert!(body("pub fn open(app").contains("|| close(app, opening, false)"));
        assert!(body("pub fn focus_box(app").contains("runtime::ask_box_is(on)"));
        // A held-up opening draws and sets nothing: both places ask whether it is still open.
        assert!(body("pub fn open(app").contains("still_open(guard.as_ref(), opening)"));
        assert!(body("fn open(&self, opening").contains("still_open(panel().as_ref(), opening)"));
        // #1176: a model is queued with the panel's state it was made from still held, so an older
        // one never reaches Swift after a newer one.
        for (head, queued) in [
            ("fn draw(app", ".update(&bytes)"),
            ("pub fn open(app", "main.open("),
        ] {
            let body = body(head);
            let held = body.find("guard = panel();").expect("the panel held");
            let sent = body.find(queued).expect("the model queued");
            let let_go = body.find("drop(guard)").expect("let go");
            assert!(held < sent && sent < let_go, "{head}");
        }
        // Spec 1364 AC-7, AC-13: Hyper's place reaches Swift before the pill's, and an activity or
        // a move is queued with the recording's pill still held, so neither overtakes the other.
        let bubble = include_str!("native_bubble.rs");
        let place = &bubble[bubble.find("fn place(app: &AppHandle").expect("place")..];
        let place = &place[..place.find("\n    }\n").expect("end of fn")];
        assert!(
            place.find("super::command(").unwrap() < place.find("runtime::pill_moved(").unwrap()
        );
        for (head, held, queued) in [
            ("fn pill_moved(", "pill", "run_on_main_thread("),
            ("fn bubble_activity(", "recording", "apply(app);"),
        ] {
            let body = &runtime[runtime.find(head).expect(head)..];
            let body = &body[..body.find("\n}\n").expect("end of fn")];
            let taken = body
                .find(&format!("let mut {held} = RECORDING_PILL"))
                .expect("the pill held by a name");
            assert!(taken < body.rfind(queued).expect("queued"), "{head}");
            assert!(!body.contains(&format!("drop({held})")), "{head}");
        }
        let back = &runtime[runtime
            .find("fn native_key_back()")
            .expect("native_key_back")..];
        assert!(
            back[..back.find("\n}\n").unwrap()].contains("pill::native_key_back(key_holder(),")
        );
        // #1243: the close asks on the main thread whether something shows in the panel's place,
        // without the runtime's lock, which the main thread must not wait for (#1250).
        let close = &native[native
            .find("fn close(&self, cause: u8)")
            .expect("the close")..];
        let close = &close[..close.find("\n        }\n").expect("end of fn")];
        assert_eq!(close.matches("crate::runtime::").count(), 1);
        assert!(close.contains("crate::runtime::place_taken()"));
        // A close that fades says so for the card that may come next, in close_in's one step.
        assert!(native.contains("FADING.store(hides == Some(CLOSE_FADES)"));
        // Only those three change the view, through `set_view`, which ends an Edit form's leave
        // at every change (security review of PR 470).
        assert_eq!(runtime.matches(" = set_view(").count(), 3);
        let set_view = &runtime[runtime.find("fn set_view(").expect("set_view")..];
        assert!(set_view[..set_view.find("\n}\n").unwrap()].contains("PLACE_TAKEN.store("));
        assert!(
            set_view[..set_view.find("\n}\n").unwrap()]
                .contains("update_key_holder(|holder| holder.after_view_change())")
        );
        // The Edit form's leave is given in one place, and only with its form on screen; it may
        // be released elsewhere (its blur, a paste, a stale holder; issue 561).
        assert_eq!(runtime.matches("|_| pill::KeyHolder::EditForm)").count(), 1);
        assert_eq!(
            runtime.matches("KeyHolder::EditForm)").count(),
            runtime
                .matches("holder.released(pill::KeyHolder::EditForm)")
                .count()
                + runtime
                    .matches("take_keyboard(&app, pill::KeyHolder::EditForm)")
                    .count()
                + 1
        );
        let edit = &runtime[runtime
            .find("pub fn card_draft_edit(")
            .expect("the Edit command")..];
        let edit = &edit[..edit.find("\n}\n").unwrap()];
        assert!(edit.contains("update_key_holder(|_| pill::KeyHolder::EditForm)"));
        assert!(edit.contains("pill::focus_after(shared.view.as_ref(), card.as_ref())"));
        // Live check of PR 470: typing reached the form only after a click. The key panel makes
        // the page its first responder, through the webview's focus (never the window's, which
        // activates the app), and only while the Edit form holds the keys.
        assert!(edit.contains("take_keyboard(&app, pill::KeyHolder::EditForm)"));
        let take = &runtime[runtime.find("fn take_keyboard(").expect("one place")..];
        let take = &take[..take.find("\n}\n").unwrap()];
        let main_thread = &take[take.find("run_on_main_thread").expect("main thread")..];
        let guard = main_thread.find("key_holder() != holder").expect("guard");
        let key = main_thread.find("make_key_window()").expect("key");
        let responder = main_thread
            .find("AsRef::<tauri::Webview>::as_ref(&page).set_focus()")
            .expect("first responder");
        assert!(guard < key && key < responder);
        assert!(!take.contains("page.set_focus()"));
        // Spec 507 AC-34, AC-75 (R-27a): a question card gets the keyboard in one place too, by a
        // click on it while it is the one on screen.
        assert_eq!(runtime.matches("|_| pill::KeyHolder::AskCard)").count(), 1);
        let hold = &runtime[runtime.find("pub fn deep_ask_hold(").expect("the click")..];
        let hold = &hold[..hold.find("\n}\n").unwrap()];
        assert!(hold.contains("if !ask_shown(&shared, id)"));
        assert!(hold.contains("update_key_holder(|_| pill::KeyHolder::AskCard)"));
        assert_eq!(runtime.matches("deep_ask_hold(").count(), 1);
        // R-31a: during a dictation the card takes no key, so an ask that comes or goes then never
        // gets the Esc that cancels it. Behaviour: deep_ask_during_a_dictation_leaves_its_esc.
        let draw = &runtime[runtime.find("fn draw_run(").expect("draw_run")..];
        let draw = &draw[..draw.find("\n}\n").unwrap()];
        let busy = draw.find("if shared.busy {").expect("not over a dictation");
        assert!(busy < draw.find("show_card_as(").expect("the card"));
        assert!(draw.contains("if asks && shown == CardFate::Shown {"));
        for path in ["fn draw_run(", "fn deep_ask_hold(", "fn deep_ask_blur("] {
            let body = &runtime[runtime.find(path).expect(path)..];
            let body = &body[..body.find("\n}\n").unwrap()];
            assert!(body.contains("hold_ask_keys(") && !body.contains("hold_card_keys("));
        }
        assert!(runtime.contains("hold_card_keys_if(app, |shared| !shared.busy)"));
        // Every card takes its keys in the one place that asks whether typing can be heard at all.
        assert_eq!(runtime.matches(".hold_keys(").count(), 1);
        // Spec 922 R-33: the agent's card has the keys of its answer once it is there, and each way of
        // asking has its own count.
        assert!(runtime.contains("shared.card.show(card.clone(), update && !anew);"));
        assert!(runtime.contains("if !update || anew {"));
        assert_eq!(runtime.matches("shared.asked.note(true, now)").count(), 1);
        assert_eq!(runtime.matches("shared.asked.note(false, now)").count(), 1);
        // A card that the user's own key drew again takes its keys at once.
        assert!(runtime.contains("is_some_and(|card| card.by_hand(alert_up(&shared)))"));
        assert!(runtime.contains("keys_of,\n            |_| by_hand,\n"));
        assert!(runtime.contains("view.by_hand &= !undo && pill::same_choices("));
        assert!(runtime.contains("up.goes_on_as(&mut want, on, new);"));
        assert!(runtime.contains("card_keys::typing_now() || crate::global_keys::deaf()"));
        // The agent's card asks for a key heard in another app, so the app says from its start
        // when it has the keyboard itself.
        let hotkey = include_str!("../../../crates/hyperme-platform/src/hotkey/macos.rs");
        assert_eq!(hotkey.matches("note_key_down(user_data)").count(), 2);
        assert_eq!(runtime.matches("card_keys::key_downs()").count(), 1);
        assert_eq!(runtime.matches(", input_monitoring)").count(), 2);
        for news in [
            "(NSWindowDidBecomeKeyNotification, Ours::Window, true)",
            "(NSWindowDidResignKeyNotification, Ours::Window, false)",
            "(NSApplicationDidBecomeActiveNotification, Ours::App, true)",
            "(NSApplicationDidResignActiveNotification, Ours::App, false)",
            "(NSMenuDidBeginTrackingNotification, Ours::Menu, true)",
            "(NSMenuDidEndTrackingNotification, Ours::Menu, false)",
        ] {
            assert!(hotkey.contains(news), "{news}");
        }
        let main = include_str!("main.rs");
        let setup = &main[main.find(".setup(move |app| {").expect("the setup")..];
        let setup = &setup[..setup.find("home::init(").expect("Home's")];
        assert!(
            setup.contains("            hyperme_platform::hotkey::macos::follow_the_keyboard();\n")
        );
        assert!(!runtime.contains("resign_key_window"));
        // Issue 1266: every holder is counted as a claim before and after it is stored, in the one
        // place that stores one, and the native box asks before it takes the keyboard.
        assert_eq!(runtime.matches("KEY_HOLDER.store(").count(), 1);
        let update = &runtime[runtime.find("fn update_key_holder(").expect("holder")..];
        let update = &update[..update.find("\n}\n").unwrap()];
        let store = update.find("KEY_HOLDER.store(").expect("stored");
        assert!(update[..store].contains("KEY_CLAIMS.claim()"));
        assert!(update[store..].contains("KEY_CLAIMS.claim()"));
        // And a paste goes by those claims.
        assert!(runtime.contains("    panels_key_when(KEY_CLAIMS.settled(), async move {"));
        let panel = include_str!("quick_panel.rs");
        assert_eq!(panel.matches("p.focus_box(on)").count(), 1);
        assert!(panel.contains("if on && !crate::runtime::box_may_take_key(p.is_key())"));
        assert!(panel.contains("crate::runtime::box_takes_key_later(app);"));
        // Spec 391, R-53 (review of PR 535): a held card rises only as the last thing `hide_as`
        // does, so nothing after it hides the card or leaves its keys held; every other path
        // that ends the sheet drops what was held.
        let hide = &runtime[runtime.find("fn hide_as(").expect("hide_as")..];
        let hide = &hide[..hide.find("\n}\n").expect("end of fn")];
        let rise = hide
            .find("rise_held(app)")
            .expect("hide_as rises held cards");
        assert!(
            !hide[rise..].contains("emit"),
            "nothing is emitted after the card rises"
        );
        assert!(
            !hide[rise..].contains("place("),
            "nothing moves the panel after it"
        );
        // Spec 507: none of the held cards may apply any more; a waiting run then comes back.
        assert!(hide[rise..].starts_with("rise_held(app);\n            after_kept_panel(app);"));
        for path in ["fn show_when(", "fn show_card_as("] {
            let body = &runtime[runtime.find(path).expect(path)..];
            let body = &body[..body.find("\n}\n").expect("end of fn")];
            // But for what waits for the pause of the alerts (spec 1291 R-61).
            assert!(
                body.contains("pill::take_held(&mut shared.held, paused);"),
                "{path} drops held cards"
            );
            assert!(!body.contains("rise_held("), "{path} does not rise them");
        }
        assert!(pill.contains("can_become_main_window: false"));
        assert!(pill.contains(".add_style_mask(StyleMask::empty().nonactivating_panel())"));
        assert!(pill.contains(".no_activate(true)"));
        // Review of PR 461: no close request ever closes the pill.
        assert!(pill.contains("api.prevent_close()"));
        let bubble = include_str!("bubble.rs");
        let install = &bubble[bubble.find("pub fn install(").expect("install")..];
        let install = &install[..install.find("\n    }\n").expect("end of install")];
        assert!(install.contains(".make_non_resizable()"));
        for call in [
            "set_resizable",
            "setStyleMask",
            "style_mask",
            "make_key",
            "activate",
        ] {
            assert!(!install.contains(call), "install calls {call}");
        }
    }

    /// R-2, issue 410 (item 5): the code behind the native bubble's hover, menu and moves never
    /// makes a window key, orders one to the front or activates the app. Comments are left out,
    /// since they say what is never done.
    #[test]
    fn the_bubbles_code_never_takes_focus() {
        for (name, source) in [
            ("bubble.rs", include_str!("bubble.rs")),
            ("native_bubble.rs", include_str!("native_bubble.rs")),
            ("bubble_place.rs", include_str!("bubble_place.rs")),
        ] {
            let code: String = source
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            for call in [
                "makeKey",
                "make_key",
                "orderFront",
                "order_front",
                "activate",
                "set_focus",
                "makeMain",
            ] {
                assert!(!code.contains(call), "{name} calls {call}");
            }
        }
    }

    /// The body of `head`'s function in `source`, for the spec 577 wiring checks below.
    fn body<'a>(source: &'a str, head: &str) -> &'a str {
        let body = &source[source.find(head).expect(head)..];
        &body[..body.find("\n}\n").expect("end of fn")]
    }

    /// Spec 577 AC-7 (R-8, R-16): every path that replaces a Draft's card (another card, the
    /// sheet opening by click or shortcut, a command card) reads the Draft to park before its
    /// step is taken or replaced, and before the card is cleared.
    #[test]
    fn ac7_577_every_replacement_path_parks_the_draft_first() {
        let runtime = include_str!("runtime.rs");
        let park = body(runtime, "fn take_step(");
        // A Draft on its way back counts too, and the panel's close parks it (R-8a).
        assert!(park.contains(".restoring\n        .take()"));
        assert!(body(runtime, "fn hide_as(").contains("take_step(app, &mut shared, None)"));
        let parked = body(runtime, "fn draft_parked(");
        assert!(parked.contains(".restoring"));
        for path in [
            "pub fn draft_asked(",
            "fn rise_held_when_free(",
            "fn show_card_as(",
        ] {
            assert!(
                body(runtime, path).contains("draft_parked(&shared)"),
                "{path}"
            );
        }
        let read = park.find("pill::parked_draft(").expect("the park is read");
        assert!(read < park.find("command.take()").expect("the step is taken"));
        let card = body(runtime, "fn show_card_as(");
        assert!(card.contains("take_step(app, &mut shared, Some(called))"));
        let sheet = body(runtime, "fn show_when(");
        let parks = sheet
            .find("take_step(app, &mut shared, shown_parks)")
            .expect("the sheet parks");
        assert!(parks < sheet.find("card_replaced(&mut shared)").unwrap());
        let command = body(runtime, "fn arm_command_card(");
        let read = command
            .find("pill::replaced_draft(")
            .expect("the park is read");
        assert!(
            read < command
                .find("command.arm(step)")
                .expect("the step is armed")
        );
        // The page's Edit form typing marks the Draft typed (R-12).
        assert!(body(runtime, "pub fn card_draft_typed(").contains("draft.typed = true"));
    }

    /// Spec 507 AC-62, AC-63 (R-45), its wiring: every path that takes a deep draft's card away
    /// goes through what gives the quick draft back.
    #[test]
    fn ac62_507_every_path_gives_the_quick_draft_back() {
        let runtime = include_str!("runtime.rs");
        let arm = body(runtime, "fn arm_command_card(");
        let busy = arm.find("deep_draft::interrupted(step, view)").unwrap();
        assert!(arm[busy..].contains("Ok((step, quick)) => park(app, &mut shared, step, quick"));
        assert!(arm.contains("replaced.and_then(|step| leaves(app, &mut shared, step, parked"));
        assert!(
            body(runtime, "fn take_step(").ends_with("leaves(app, shared, step, parked, quietly)")
        );
        let closed = body(runtime, "fn dismiss_card_when(");
        assert!(closed.contains("None => return true"));
        assert!(closed.contains("deep_draft::gives_back(step)"));
        assert!(closed.contains("quick.stopped(said)"));
        let run = body(runtime, "pub fn quick_draft_back(");
        assert!(run.contains("if wanted {\n        parked_back("));
        // The mail is read only while drafts are on (AC-64), and the user's own words reach what
        // decides whether "no reply" is an answer (R-44).
        let deep = include_str!("deep_draft/app.rs");
        let read = body(deep, "async fn prepare(");
        assert!(read.contains("go_on = || mail_draft::may_draft_now(app, &target.account)"));
        assert!(read.contains("WhileAllowed::new(&caller, &go_on)"));
        let words = deep.find("let words = target.chat.as_ref().map(");
        assert!(words.is_some() && deep.contains("drive(start, words, &project"));
    }

    /// Spec 577 AC-7 (R-8, R-8a): the command step is taken to replace its card only through
    /// `take_step`, which parks a Draft on its way back or on screen. Any other raw take is a
    /// named site: a second Draft asked for (the open one shown again). A new raw take elsewhere fails here.
    #[test]
    fn ac7_577_the_command_step_is_taken_only_where_it_cannot_drop_a_draft() {
        let squash = |text: &str| text.split_whitespace().collect::<String>();
        let runtime = include_str!("runtime.rs");
        let allowed = [("fn take_step(", 1), ("pub fn draft_asked(", 1)];
        let total = squash(runtime).matches("command.take()").count();
        let mut named = 0;
        for (head, count) in allowed {
            let found = squash(body(runtime, head))
                .matches("command.take()")
                .count();
            assert_eq!(found, count, "{head}");
            named += found;
        }
        assert_eq!(
            total, named,
            "a raw `command.take()` outside the named sites"
        );
    }

    /// Spec 577 AC-6a (R-7c, R-7d, R-7e), its wiring: a Draft's write result is checked once
    /// and goes through `on_ready` (parked during a dictation or over another card) before the
    /// dictation's own check, and a dictation that ends with the parked Draft's writing state
    /// on the panel runs the restore.
    #[test]
    fn ac6a_577_a_finished_draft_parks_and_comes_back_after_the_dictation() {
        let runtime = include_str!("runtime.rs");
        let arm = body(runtime, "fn arm_command_card(");
        let delivered = arm
            .find("arrival(&mut shared.draft_writes")
            .expect("delivered once");
        let ready = arm.find("pill::on_ready(").expect("on_ready");
        assert!(delivered < ready && ready < arm.find("if shared.busy").unwrap());
        assert!(arm.contains("park(app, &mut shared, step, parked, false)"));
        let keep = &runtime[runtime
            .find("Change::Keep if status == Status::Idle =>")
            .expect("the Keep branch at Idle")..];
        assert!(keep[..keep.find('}').unwrap()].contains("after_kept_panel(&app)"));
        let restore = body(runtime, "fn after_kept_panel(");
        assert!(restore.contains("pill::kept_pick("));
        // Spec 577 R-8a: the Draft armed to come back is `restoring` from its arm, under the lock
        // that took it, until its show; nothing between them drops it.
        let armed = restore.find("shared.command.arm(step)").expect("armed");
        let kept = restore
            .find("shared.restoring = Some(")
            .expect("kept as restoring");
        assert!(armed < kept && !restore[armed..kept].contains("lock("));
        // Its show needs the restore still to be this one, so a consumed one shows nothing.
        let squash = |text: &str| text.split_whitespace().collect::<String>();
        assert!(squash(restore).contains(".is_some_and(|(restoring,_)|*restoring==serial)"));
    }

    /// #1583 AC-1, its wiring: a click on Undo asks for the words and holds what waits under one lock,
    /// then closes that notice and no other view; no held card tries to rise while a dictation runs,
    /// and one that waited rises when it ends.
    #[test]
    fn ac1_1583_undo_is_asked_for_before_anything_rises() {
        let runtime = include_str!("runtime.rs");
        let clicked = body(runtime, "pub fn pill_clicked(");
        let undo = &clicked[clicked.find("if let Some(id) = undo {").expect("Undo")..];
        let sent = undo.find("try_send(Event::Undo(id))").expect("asked for");
        let busy = undo.find("shared.busy = true").expect("held");
        let closed = undo.find("settle_when(&app, ").expect("closed");
        assert!(sent < busy && busy < closed);
        assert_eq!(undo[..closed].matches("lock(&app)").count(), 1);
        assert!(undo[closed..].contains("v.undo == Some(id)"));
        assert!(body(runtime, "fn rise_held_when_free(").contains("!shared.busy &&"));
        let idle = &runtime[runtime
            .find("Change::Keep if status == Status::Idle =>")
            .expect("the Keep branch at Idle")..];
        let idle = &idle[..idle.find("Change::Keep => {}").unwrap()];
        assert!(idle.contains("rise_held_when_free(&app)"));
    }

    /// #1583, its wiring: a command's card that comes while Undo is offered, one that waited for
    /// the cancelled dictation included, waits too, and shows before what else the notice held.
    #[test]
    fn a_commands_card_waits_until_undo_is_over() {
        let runtime = include_str!("runtime.rs");
        let arm = body(runtime, "fn arm_command_card(");
        // A Draft is parked, whether a write's result or shown again; any other card waits.
        assert!(arm.contains("filter(|_| result.is_some() || undo)"));
        let waits = arm.find("if undo {").expect("Undo is asked");
        assert!(arm.find("if shared.busy").unwrap() < waits);
        assert!(waits < arm.find("command.arm(step)").unwrap());
        assert!(arm[waits..].contains("command_pending.replace((step, Some(view)))"));
        // Dropped by a new dictation or a newer command, it leaves its Draft parked.
        assert!(arm[waits..].contains("pending_leaves(app, &mut shared, earlier)"));
        assert!(body(runtime, "pub fn set_command(").contains("pending_leaves("));
        let recording = &runtime[runtime
            .find("if status == Status::Recording {")
            .expect("a new dictation")..];
        let recording = &recording[..recording.find("FieldWatcher::stop").unwrap()];
        assert!(recording.contains("pending_leaves(&app, &mut shared, waited)"));
        assert!(body(runtime, "fn pending_leaves(").contains("leaves(app, shared, step, "));
        let after = body(runtime, "fn command_after_undo(");
        let dictating = after.find("if shared.busy").expect("a dictation");
        assert!(dictating < after.find("command_pending.take()").unwrap());
        for (closes, then) in [
            ("fn hide_as(", "pill::panel_freed("),
            ("fn settle_when(app: &AppHandle", "rise_held_when_free(app)"),
        ] {
            let closes = body(runtime, closes);
            let first = closes.find("command_after_undo(app)").expect("it shows");
            assert!(first < closes.find(then).unwrap());
        }
        // After a meeting's card too, and never over what was opened since.
        let rises = body(runtime, "fn rises_after_a_double_click(");
        let first = rises
            .find("empty && command_after_undo(&app)")
            .expect("it shows");
        assert!(first < rises.find("after_kept_panel(&app)").unwrap());
    }

    /// Spec 577 AC-14 (R-15c): closing "Writing a draft…" cancels its write and drops a result
    /// already parked behind it.
    #[test]
    fn ac14_577_closing_a_writing_state_ends_the_draft() {
        let runtime = include_str!("runtime.rs");
        let dismiss = body(runtime, "fn dismiss_card_when(");
        assert!(dismiss.contains("writing_shown(shared)"));
        assert!(dismiss.contains("draft_writes.close()"));
        assert!(dismiss.contains("parked_draft.take()"));
    }

    /// Spec 577 AC-13 (R-13a, R-15a): the draft panel's Drop and Close act only on the Draft
    /// whose command serial the page sends, and settle only while that card is on the panel.
    #[test]
    fn ac13_577_drop_acts_only_on_its_own_draft() {
        let runtime = include_str!("runtime.rs");
        let drop = body(runtime, "pub fn card_draft_drop(");
        assert!(drop.contains("command.take_for(serial)"));
        assert!(drop.contains("view.serial == serial"));
        assert!(!drop.contains("settle(&app)"));
        // Close on a state goes the same way Esc does (R-15c), only while its card shows.
        let close = body(runtime, "pub fn card_draft_close(");
        assert!(close.contains("dismiss_card_when("));
        assert!(close.contains("pill::shows_command(shared.card.card(), serial)"));
    }

    /// Spec 1291 R-23 (review of slice 4): once a put-off or its undo is written, nothing that fails
    /// after it says it was not.
    #[test]
    fn a_written_put_off_is_never_called_not_put_off() {
        let source = include_str!("tasks/put_off.rs");
        for (head, write) in [
            (
                "pub async fn put_off(",
                "store.revert(steps, false).await.map_err(e)?;",
            ),
            (
                "pub async fn put_back(",
                "undo_all(back.undo, store).await?;",
            ),
        ] {
            let (_, after) = body(source, head).split_once(write).expect(write);
            for leaves in [".await?", "map_err(", "n)?;", "return Err"] {
                assert!(!after.contains(leaves), "{head} {leaves}");
            }
        }
    }

    /// #1361 AC-6: the done card's clock closes only the card it saw, under the lock that changes
    /// the panel, so never an alert or another command's card.
    #[test]
    fn ac6_1361_the_clock_closes_only_what_it_saw() {
        let watch = body(include_str!("runtime.rs"), "fn watch_done_card(");
        assert!(watch.contains("settle_when(app, |shared| !shared.busy && card(shared) =="));
        assert!(!watch.contains("settle(&app)") && !watch.contains("settle(app)"));
    }
}
