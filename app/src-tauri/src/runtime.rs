//! The dictation at run time on macOS: the config, the keys from the keychain, the real
//! providers and devices, the state machine on Tauri's async runtime, and its states shown in
//! the pill and the menu.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use hyperme_core::config::{CommandsChoice, Config, ConfigError};
use hyperme_core::config_file::ConfigFile;
use hyperme_core::dictation::{
    DictionaryUpdates, Edits, Engine, Event, Parts, Providers, Settings, Status,
};
use hyperme_core::dictionary::Dictionary;
use hyperme_core::fallback::{FallbackStreak, LimitSpell};
use hyperme_core::microphones::{MuteSettings, Muting};
use hyperme_core::time_left::{Line, Next, Now, TimeLeft, UNDO_FOR};
use hyperme_core::trace::{self, TimingSink, TraceSink};
use hyperme_core::traits::{
    DictationId, Error, ErrorKind, History, Inserter, TimingLine, TimingLog,
};
use hyperme_core::warnings::{Stderr, WarningsLayer};
use hyperme_platform::card_keys::{CardKeys, CardSlot};

use crate::global_keys::{self, CardTap};
use crate::install::LogFolder;
use hyperme_platform::history::{ChatSettings, HistorySettings, SqliteHistory};
use hyperme_platform::log_file::{self, RotatingFile};
use hyperme_platform::meeting_capture::{Beside, Heard};
use hyperme_platform::microphone::CpalMicrophone;
use hyperme_platform::output_mute::SystemOutputMute;
use hyperme_platform::paste::macos::{MacFocus, inserter};
use hyperme_platform::permissions::input_monitoring;
use hyperme_platform::sounds::{START_SOUND, SystemSounds};
use hyperme_platform::timing::{FileTimingLog, Names};
use hyperme_platform::trace_store::{Labels, TraceSettings, TraceStore};
use hyperme_providers::any;
use hyperme_providers::speechmatics::SAMPLE_RATE;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Position, Size};
use tauri_nspanel::ManagerExt;
use tokio::sync::{mpsc, watch};

use crate::pill::{self, Change, View};
use crate::{PILL, TrayMenu, events, geometry};
use tauri_specta::Event as _;

/// The meter refreshes at most this often (docs/UX.md: 30 fps).
const LEVEL_EVERY: Duration = Duration::from_millis(33);

/// The `home://refresh` target that makes Settings → General read the microphones again
/// (#723 AC-5); `General.svelte` listens for it.
pub const MICROPHONE_REFRESH: &str = "microphone";

/// What the menu and the pill's click handler need while the app runs.
struct Shared {
    events: Option<mpsc::Sender<Event>>,
    /// The view on screen, and a counter so a stale hide timer does nothing.
    view: Option<View>,
    generation: u64,
    history: Arc<Mutex<HistoryInner>>,
    menu: TrayMenu,
    /// The bead at rest instead of nothing (U-13, brought forward by the owner).
    show_while_idle: bool,
    /// Hotkey listening must live as long as the app.
    _hotkey: Option<global_keys::Listener>,
    /// The optional command key's listener (spec 27, R-26).
    _command_hotkey: Option<global_keys::Listener>,
    /// The quick-sheet shortcut's listener (spec 391, R-6).
    _sheet_hotkey: Option<global_keys::Listener>,
    /// Replaces the providers the next dictation uses (specs/96-provider-settings, R-8).
    providers: Option<watch::Sender<Arc<Providers<any::Speech, any::Cleanup>>>>,
    /// The timing log, whose provider and model names follow a switch.
    timing: Arc<Mutex<FileTimingLog>>,
    /// Timing is on in the config (R-30); the trace layer's timing sink reads it.
    timing_on: Arc<AtomicBool>,
    /// Every dictation's trace, next to the history (spec 182). `None` if it could not open.
    traces: Option<Arc<TraceStore>>,
    /// A dictation or retry is in progress: from its first status until Idle.
    busy: bool,
    /// How many dictations and retries have begun, so one that is over between two looks is seen.
    dictations: u64,
    /// [`since_now`] just after the last Enter, click or key of a card that asked Hyper something, and
    /// after the last dictation (spec 922, slice 7, decision 7).
    asked: crate::agent::Asked,
    /// The dictation Home asked to retry, while that retry runs (spec 98, R-16).
    home_retry: Option<DictationId>,
    /// History is on in the config (spec 98, R-19).
    history_enabled: bool,
    /// Where Settings → Dictionary sends a saved dictionary (spec 93, R-10a).
    dictionary: Option<DictionaryUpdates>,
    /// The card on screen, while it is: the morning card or an alert (#92, R-19, R-36).
    /// With the keys it holds: clearing or replacing the card drops its tap (card keys).
    card: CardSlot<pill::Card, CardTap>,
    /// The thread of an answer card a new dictation replaced: a question in that dictation
    /// continues it (spec 271, R-5); otherwise it is closed when the dictation ends (R-20).
    follow_up: Option<i64>,
    /// The card on screen is the question in progress's own (its answer or the day card): it
    /// may show while the engine is busy, and the engine's closing pill leaves it (spec 271).
    question_card: bool,
    /// The card on screen rose on its own (spec 391, R-30): it leaves its mark if it goes
    /// without an answer (R-31). Cleared by an answer or by another card.
    own: Option<pill::OwnCard>,
    /// Cards that would have risen on their own while the sheet was open, newest last (R-53).
    held: Vec<(pill::Card, pill::OwnCard)>,
    /// The last key, click or pointer on the card, or when it was shown (spec 1291 R-6). An alert in
    /// its place leaves it be, so a card that is back after one cut short gives way again at once.
    card_touched: Instant,
    /// An edit's text whose place an alert took, back as it was once the panel is free (spec 1291
    /// R-6).
    gave_way: Option<pill::Card>,
    /// The card on screen came back after an alert: it holds no keys (spec 1291 R-6).
    came_back: bool,
    /// The notices that a recording stopped, until the user answers each (spec 1293), the one to show
    /// first, and when it last came on the panel.
    stopped: Vec<(pill::Card, Option<Instant>)>,
    /// "<provider> keeps failing", waiting for the dictation to end (specs/96, R-28).
    fallback_notice: Option<pill::Card>,
    /// How many of [`ToCome`] there are.
    to_come: usize,
    /// An edit's text that could not be pasted, shown with Copy once the edit ends (spec 151,
    /// R-18, R-19).
    edited: Option<String>,
    /// What a voice command's card on screen acts on, for that card only (spec 27, slice 6).
    command: pill::CommandSlot<crate::voice_commands::Step>,
    /// A voice command's first step, and its card when it has one, run or shown once the
    /// dictation is idle.
    command_pending: Option<(crate::voice_commands::Step, Option<pill::CommandView>)>,
    /// The voice-command models, built once per provider change on the cleanup host (spec 27),
    /// or why they could not be, as a command's card says it (issue 868).
    command_models: Result<Arc<any::CommandModels>, String>,
    /// The model that runs voice commands, worked out with `command_models` from the same
    /// config and keys and held even when they fail to build (spec 1037, R-12a). `None` until
    /// the providers are first built.
    commands_choice: Option<CommandsChoice>,
    /// The preferred microphones (#221) and the Bluetooth switch (#645), which Settings
    /// changes; a change reaches the next dictation.
    microphones: hyperme_platform::microphone::MicSettings,
    /// "Mute audio while dictating", which Settings changes for the next dictation (#221).
    mute: MuteSettings,
    /// The quick sheet's keys while it is open (spec 391, R-25): dropped when any other view
    /// takes the panel (`set_view`).
    sheet_keys: CardKeys<CardTap>,
    /// The last key or touch on the open sheet, for its two quiet minutes (R-26).
    sheet_touched: Instant,
    /// The sheet's ask box has the cursor (spec 391, R-24): the pill's panel is key. Cleared
    /// when the sheet ends (`set_view`).
    ask_cursor: bool,
    /// What the status loop changes for each status (issue 838): the dictation's target, the
    /// box's microphone, the last microphone and the card's waiting message.
    panel: crate::status_panel::StatusPanel,
    /// The draft's Edit form as typed, which the page keeps Rust told of (issue 561, Q-3).
    draft_buffer: Option<pill::DraftBuffer>,
    /// Esc in the box let go of it during a dictation, when the sheet takes no key: its keys come
    /// back held once the dictation is over (second review of PR 568).
    sheet_keys_after: bool,
    /// A draft whose Edit form was open when a command's card took its place (issue 561, Q-3):
    /// its step and card, back in its Edit form once the panel is free.
    parked_draft: Option<(crate::voice_commands::Step, pill::CommandView)>,
    /// The Draft write in flight, one at a time, and the cancel of a closed one (spec 577 R-5,
    /// R-15c).
    draft_writes: crate::mail_draft::DraftWrites,
    /// A parked Draft armed to come back, from its arm until its show takes the panel or is
    /// refused (spec 577 R-8a): a command card armed in between parks it again from here.
    restoring: Option<(u64, pill::CommandView)>,
    /// The one-shot timer that declares a draft panel state's keys again when its 60 s key window
    /// ends (spec 577 R-12a, R-21): dropped when another card or view takes the panel.
    key_window: Option<tauri::async_runtime::JoinHandle<()>>,
}

type State = Mutex<Shared>;

/// What the native bubble's hover and right-click decide from (spec 391, R-3, R-5, R-7): whether
/// a dictation records or works, and whether nothing is beside the bubble.
pub(crate) fn bubble_now(app: &AppHandle) -> crate::bubble::Now {
    let shared = lock(app);
    crate::bubble::Now {
        busy: shared.busy,
        at_rest: shared.view.is_none(),
    }
}

/// The menu-bar menu, which the bubble's right-click shows too (spec 391, R-5).
pub(crate) fn tray_menu(app: &AppHandle) -> tauri::menu::Menu<tauri::Wry> {
    lock(app).menu.menu.clone()
}

fn lock(app: &AppHandle) -> std::sync::MutexGuard<'_, Shared> {
    app.state::<State>()
        .inner()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// The developer exports of this session, flushed at exit (spec 182, R-15, R-16).
static EXPORTS: Mutex<Option<hyperme_devtrace::Exports>> = Mutex::new(None);

/// Writes out what the developer exports still hold. Called when the app exits.
pub fn flush_exports() {
    if let Some(mut exports) = EXPORTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
    {
        exports.shutdown();
    }
}

/// The warnings and errors file, `warnings.log` in the app's log folder (spec 182, R-14; a test
/// copy's own folder, #843), with information and above echoed to standard error.
fn warnings_layer(app: &AppHandle) -> WarningsLayer {
    let home = app.path().home_dir().ok();
    let file = warnings_file(&log_folder(app));
    WarningsLayer::new(
        Arc::new(file),
        home.map(|h| h.to_string_lossy().into_owned()),
    )
    .echo(Arc::new(Stderr))
}

/// The file the warnings layer writes: `warnings.log` in `logs`.
pub(crate) fn warnings_file(logs: &LogFolder) -> RotatingFile {
    RotatingFile::new(logs.warnings(), log_file::LIMIT)
}

/// The log folder `main` made at start (`install::Logs`): every log writer and reader takes it
/// from here, so none makes a log path of its own (#843).
pub fn log_folder<R: tauri::Runtime>(app: &AppHandle<R>) -> LogFolder {
    app.state::<crate::install::Logs>().0.clone()
}

/// `warnings.log` in this process's log folder (`~/Library/Logs/HyperMe`, or a test copy's
/// `~/Library/Logs/HyperMe Dev`, #843): the warnings layer writes it; Diagnostics and Report a
/// problem read it.
pub fn warnings_path<R: tauri::Runtime>(app: &AppHandle<R>) -> PathBuf {
    log_folder(app).warnings()
}

/// The trace store, when it opened (spec 182).
pub fn trace_store(app: &AppHandle) -> Option<Arc<TraceStore>> {
    lock(app).traces.clone()
}

/// HyperMe's data folder: `~/Library/Application Support/HyperMe` (design.md).
/// The shared `config.toml`, read once and again only when it changes (managed at launch).
pub fn config_file<R: tauri::Runtime>(app: &AppHandle<R>) -> tauri::State<'_, ConfigFile> {
    app.state::<ConfigFile>()
}

/// The current config.
pub fn config<R: tauri::Runtime>(app: &AppHandle<R>) -> Result<Arc<Config>, ConfigError> {
    config_file(app).load()
}

/// A test copy started from a build folder uses `HyperMe Dev` instead (`install.rs`).
pub fn data_dir<R: tauri::Runtime>(app: &AppHandle<R>) -> PathBuf {
    data_dir_in(app.path().data_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

/// This process's data folder under `support` (`~/Library/Application Support`), named by the
/// test-copy verdict; a rig build's scenario names its own (spec 671, AC-26), and so may whoever
/// starts a test copy (`install::DEV_DATA`).
pub(crate) fn data_dir_in(support: PathBuf) -> PathBuf {
    #[cfg(feature = "rig")]
    if let Some(scenario) = crate::rig::scenario() {
        return scenario.data_dir.clone();
    }
    if let Some(own) = crate::install::own_data() {
        return own.to_path_buf();
    }
    support.join(crate::install::data_folder_name(
        crate::install::running_test_copy(),
    ))
}

/// Where the pill's top-left corner goes for a given width.
pub fn pill_origin(app: &AppHandle, width: f64) -> (f64, f64) {
    card_origin(app, (width, geometry::PILL_SIZE.1))
}

/// Starts the dictation, or says in the menu why it cannot.
pub fn start(app: &AppHandle, menu: TrayMenu) {
    let history = Arc::new(Mutex::new(HistoryInner::default()));
    // Spec 182: every dictation's spans go to the trace layer; its timing sink writes the timing
    // log (R-30) while timing is on. Nothing here leaves the Mac.
    let timing = Arc::new(Mutex::new(timing_log(&log_folder(app), &Config::default())));
    let timing_on = Arc::new(AtomicBool::new(false));
    let mut sinks: Vec<Arc<dyn TraceSink>> = vec![
        Arc::new(TimingSink::new(
            timing_on.clone(),
            SharedTiming(timing.clone()),
        )),
        Arc::new(Streaks {
            app: app.clone(),
            streak: Mutex::default(),
            limit: Mutex::default(),
        }),
    ];
    // The trace store shares the history's file; one that cannot open only loses traces.
    let config = config(app).unwrap_or_default();
    let traces = TraceStore::open(
        &data_dir(app).join("history").join("history.sqlite3"),
        TraceSettings::from_config(&config.history),
    )
    .ok()
    .map(Arc::new);
    if let Some(store) = &traces {
        store.set_labels(labels(&config));
        sinks.push(store.clone());
    }
    // Developer builds only: a Perfetto file or OTLP export, from the environment (R-15, R-16).
    let mut exports = hyperme_devtrace::Exports::from_env();
    let extra = exports.take_layers();
    trace::install_with(sinks, warnings_layer(app), extra);
    *EXPORTS.lock().unwrap_or_else(PoisonError::into_inner) = Some(exports);
    app.manage::<State>(Mutex::new(Shared {
        events: None,
        view: None,
        generation: 0,
        history: history.clone(),
        menu,
        show_while_idle: self::config(app).map_or(true, |config| config.dictation.show_while_idle),
        _hotkey: None,
        _command_hotkey: None,
        _sheet_hotkey: None,
        providers: None,
        timing,
        timing_on,
        traces,
        busy: false,
        dictations: 0,
        asked: Default::default(),
        home_retry: None,
        history_enabled: self::config(app).map_or(true, |config| config.history.enabled),
        dictionary: None,
        card: CardSlot::new(global_keys::card_tap()),
        follow_up: None,
        question_card: false,
        own: None,
        held: Vec::new(),
        card_touched: Instant::now(),
        gave_way: None,
        came_back: false,
        stopped: Vec::new(),
        fallback_notice: None,
        to_come: 0,
        command: pill::CommandSlot::default(),
        command_pending: None,
        command_models: Err(crate::voice_commands::NO_PROVIDERS.to_owned()),
        commands_choice: None,
        edited: None,
        microphones: Default::default(),
        mute: MuteSettings::new(true),
        sheet_keys: CardKeys::new(global_keys::card_tap()),
        sheet_touched: Instant::now(),
        ask_cursor: false,
        panel: Default::default(),
        sheet_keys_after: false,
        draft_buffer: None,
        parked_draft: None,
        draft_writes: Default::default(),
        restoring: None,
        key_window: None,
    }));
    settle(app);
    // Home shows the history even before the keys are in, or when one cannot be read.
    let dir = data_dir(app);
    if let Ok(config) = self::config(app) {
        open_history(&history, &dir, &config);
    }
    // The spike listens to no key and records nothing (spike391.rs).
    #[cfg(debug_assertions)]
    if crate::spike391::on() {
        return;
    }
    match wire(app, history) {
        Ok(()) => set_status(app, "Ready"),
        Err(why) => set_status(app, &why),
    }
}

/// Starts the dictation if it is not running yet, as the walkthrough does once the keys are in.
pub fn ensure_running(app: &AppHandle) -> Result<(), String> {
    let history = {
        let shared = lock(app);
        if shared.events.is_some() {
            return Ok(());
        }
        shared.history.clone()
    };
    wire(app, history)?;
    set_status(app, "Ready");
    Ok(())
}

/// Opens the history store if it is not open yet. A history that cannot open leaves dictation
/// working, without history or retry.
fn open_history(history: &Mutex<HistoryInner>, dir: &std::path::Path, config: &Config) {
    let mut inner = history.lock().unwrap_or_else(PoisonError::into_inner);
    if inner.store.is_none() {
        inner.store = SqliteHistory::open(
            &dir.join("history"),
            HistorySettings::from_config(&config.history),
            // Chat's own retention (spec 271, R-19), known to the first cleanup (issue 1185).
            ChatSettings::from_config(&config.history),
        )
        .ok();
        // Insights' daily totals (spec 235, R-1, R-4, R-5): the Mac's days, Keep usage stats,
        // and the one-time count of what the history holds. A failure only leaves the page
        // emptier.
        if let Some(store) = inner.store.as_mut() {
            store.set_usage_zone(Box::new(hyperme_platform::presence::MacClock));
            store.set_keep_usage(keep_usage(config));
            let _ = store.fill_usage();
        }
        USAGE_ON.store(keep_usage(config), Ordering::Relaxed);
    }
}

/// Whether pasted dictations are counted (spec 235, R-4): read before any work, so with Keep
/// usage stats off a dictation costs nothing more than in 0.1.
static USAGE_ON: AtomicBool = AtomicBool::new(false);

/// Keep usage stats.
fn keep_usage(config: &Config) -> bool {
    config.history.keep_usage
}

/// Applies Keep usage stats now (spec 235, R-4).
pub fn refresh_usage(app: &AppHandle) {
    let config = config(app).unwrap_or_default();
    USAGE_ON.store(keep_usage(&config), Ordering::Relaxed);
    let _ = with_history_mut(app, |h| {
        h.set_keep_usage(keep_usage(&config));
        h.fill_usage().map(|_| ())
    });
}

/// The places of the queue that sound and keys share (#1485): about 21 minutes of 20 ms blocks,
/// twice the longest length a user can set, and 1,024 that `Pipeline::push` leaves to the keys. Its
/// memory is taken as it fills, 63 MB at most.
const QUEUE: usize = 65_536;

fn wire(app: &AppHandle, history: Arc<Mutex<HistoryInner>>) -> Result<(), String> {
    let dir = data_dir(app);
    let config = config(app).map_err(|e| format!("Config: {e}"))?;
    // An unreadable dictionary store leaves dictation working without it; Settings shows why.
    let dictionary = crate::dictionary::current(app);
    let providers = with_dictionary(
        any::resolve(&config, &crate::settings::provider_keychain()).map_err(|e| e.message)?,
        &dictionary,
        &config,
    );
    hold_command_models(app, &config, &providers.cleanup);
    let (switch, providers) = watch::channel(Arc::new(providers));
    let (timing, timing_on, traces) = {
        let shared = lock(app);
        (
            shared.timing.clone(),
            shared.timing_on.clone(),
            shared.traces.clone(),
        )
    };
    *timing.lock().unwrap_or_else(PoisonError::into_inner) = timing_log(&log_folder(app), &config);
    timing_on.store(config.timing.log, Ordering::Relaxed);
    if let Some(store) = traces {
        store.set_labels(labels(&config));
        store.set_settings(TraceSettings::from_config(&config.history));
    }
    open_history(&history, &dir, &config);

    let (events, events_rx) = mpsc::channel(QUEUE);
    // The gate's measuring build (spec 391, slice 1a) runs beside the owner's copy and sends the
    // presses of both keys nowhere. Since T-1 a test copy starts no key listener unless started
    // with `HYPERME_DEV_KEYS=1`, so its idle costs leave out the listeners' event taps.
    #[cfg(feature = "gate391")]
    let hotkey_events = if crate::gate391::on() {
        mpsc::channel(1).0
    } else {
        events.clone()
    };
    #[cfg(not(feature = "gate391"))]
    let hotkey_events = events.clone();
    let keys = global_keys::listeners(|permit| {
        let hotkey = global_keys::listen(permit, &config.dictation.hotkey, hotkey_events.clone())
            .map_err(|e| e.message)?;
        let command_hotkey = command_key_listener(permit, app, &config, &hotkey_events);
        let sheet_hotkey = sheet_shortcut_listener(permit, app, &config);
        Ok((hotkey, command_hotkey, sheet_hotkey))
    })?;
    let (hotkey, command_hotkey, sheet_hotkey) = match keys {
        Some((hotkey, command, sheet)) => (Some(hotkey), command, sheet),
        None => (None, None, None),
    };
    let (microphones, last_microphone, mute) = {
        let shared = lock(app);
        (
            shared.microphones.clone(),
            shared.panel.last_microphone.clone(),
            shared.mute.clone(),
        )
    };
    tell_settings_of_each_microphone(app, &last_microphone);
    microphones
        .preference
        .set(config.dictation.microphones.clone());
    microphones
        .bluetooth
        .set(config.dictation.built_in_mic_with_bluetooth);
    mute.set(config.dictation.mute_while_dictating);
    // The mute waits for the start sound, so the user still hears it (#221, AC-7).
    let mute_delay = if config.dictation.sounds {
        START_SOUND
    } else {
        Duration::ZERO
    };
    let mic =
        CpalMicrophone::with_settings(events.clone(), SAMPLE_RATE, microphones, last_microphone);
    // The first dictation would otherwise build the stream on key-down (#441); only with the
    // permission granted, so a launch never prompts.
    mic.prepare(hyperme_platform::permissions::microphone().granted());
    // Spec 1293, R-22, R-23: `None` with Meetings off, and then both layers only hand on.
    let meeting = crate::meetings::dictating();
    let output = Heard::new(SystemOutputMute::default(), meeting.clone());
    let parts = Parts {
        mic: Beside::new(
            Muting::new(mic, output, mute, mute_delay),
            meeting,
            Duration::from_secs(config.dictation.max_length_s),
            // The recorder's own: it is told when the dictation began and ended.
            crate::call_sense::now,
        ),
        providers,
        // Spec 391, R-23, issue 561: while the ask box or a draft's Edit form holds the keyboard,
        // the words go there.
        inserter: crate::ask_box::FieldInserter::new(
            inserter(),
            {
                let app = app.clone();
                Arc::new(move |text: &str, panel_key| to_field(&app, text, panel_key))
            },
            field_has_keyboard,
            Arc::new(pasting),
            {
                let app = app.clone();
                Arc::new(move || Box::pin(panel_key_now(app.clone())))
            },
        ),
        focus: MacFocus,
        history: SharedHistory(history),
        sounds: SystemSounds,
    };
    let (status_tx, status_rx) = mpsc::unbounded_channel();
    let settings = Settings {
        dictionary,
        ..Settings::from_config(&config)
    };
    let mut engine = Engine::new(parts, settings, status_tx);
    // Spec 151: voice edits.
    let selection: Arc<dyn hyperme_core::traits::Selection> =
        Arc::new(hyperme_platform::selection::MacSelection);
    // Spec 1037 AC-10: a rig scenario may name what is selected.
    #[cfg(feature = "rig")]
    let selection = crate::rig::selection().unwrap_or(selection);
    engine.edits(Some(Edits::from_config(&config, selection)));
    // Spec 27 slice 8, spec 271: questions go to Chat.
    engine.questions(Some(
        hyperme_core::commands::questions::Questions::from_config(
            &config,
            Arc::new(crate::chats::ChatQuestions(app.clone())),
        ),
    ));
    // Spec 27, slice 6: voice commands.
    engine.commands(Some(
        hyperme_core::commands::handler::Commands::from_config(
            &crate::remember_card::with_keywords(Arc::clone(&config)),
            Arc::new(crate::voice_commands::AppCommands(app.clone())),
        ),
    ));
    let dictionary_updates = engine.dictionary_updates();
    let (pasted_tx, pasted_rx) = mpsc::unbounded_channel();
    engine.tell_pasted(pasted_tx);
    let (sound_tx, sound_rx) = mpsc::channel(4);
    engine.tell_sound(sound_tx);
    tauri::async_runtime::spawn(after_paste(app.clone(), pasted_rx));
    // The first dictation would otherwise start Core Audio on key-down (#250).
    hyperme_platform::microphone::warm_up();
    tauri::async_runtime::spawn(engine.run(events_rx));
    tauri::async_runtime::spawn(show_levels(app.clone(), sound_rx));
    tauri::async_runtime::spawn(show_statuses(app.clone(), status_rx));
    if let Some(taps) = std::env::var("HYPERME_PERF_TAPS")
        .ok()
        .and_then(|n| n.parse().ok())
    {
        tauri::async_runtime::spawn(perf_taps(
            events.clone(),
            taps,
            tap_gap(std::env::var("HYPERME_PERF_TAP_GAP_MS").ok().as_deref()),
        ));
    }
    // Spec 671, R-27: a rig scenario's presses of the dictation key.
    #[cfg(feature = "rig")]
    if let Some(scenario) = crate::rig::scenario() {
        let presses = scenario
            .keys
            .iter()
            .map(|press| (press.at(), press.hold()))
            .collect();
        tauri::async_runtime::spawn(press_keys(events.clone(), presses, false));
    }
    let mut shared = lock(app);
    shared.events = Some(events);
    shared._hotkey = hotkey;
    shared._command_hotkey = command_hotkey;
    shared._sheet_hotkey = sheet_hotkey;
    shared.providers = Some(switch);
    shared.dictionary = Some(dictionary_updates);
    Ok(())
}

/// The optional command key (spec 27, R-26): only with a key set. Its key-down starts a dictation routed as a command without the name; its key-up ends it like the
/// dictation key's. A key that cannot be listened to leaves dictation working without it.
/// After its key-down is sent, a measured Commands model on a host of its own is opened ahead of
/// time (spec 1037, R-9).
fn command_key_listener(
    permit: &global_keys::Permit,
    app: &AppHandle,
    config: &Config,
    events: &mpsc::Sender<Event>,
) -> Option<global_keys::Listener> {
    let key = config.dictation.command_hotkey.as_ref()?;
    let (tx, mut rx) = mpsc::channel(64);
    let listener = match global_keys::listen(permit, key, tx) {
        Ok(listener) => listener,
        Err(error) => {
            tracing::warn!("command key not listened to: {}", error.message);
            return None;
        }
    };
    let events = events.clone();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = rx.recv().await {
            let (event, down) = command_key_event(event);
            if events.send(event).await.is_err() {
                return;
            }
            if down {
                warm_commands(&app);
            }
        }
    });
    Some(listener)
}

/// The event a press of the command key sends, and whether the Commands host is warmed after
/// it: on its key-down only (spec 1037, R-9).
fn command_key_event(event: Event) -> (Event, bool) {
    match event {
        Event::KeyDown => (Event::CommandKeyDown, true),
        other => (other, false),
    }
}

/// Opens the Commands model's host ahead of time, on the command key only (spec 1037, R-9; the
/// owner, Q-8, #1087): spawned and never awaited, so key-down to recording is unchanged. A
/// failure is logged by its kind alone and the command opens its own connection.
fn warm_commands(app: &AppHandle) {
    let Ok(models) = command_models(app) else {
        return;
    };
    if !models.warms_on_command_key() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        if let Err(error) = models.fields.warm().await {
            tracing::debug!(kind = ?error.kind, "the Commands host was not warmed");
        }
    });
}

/// The quick-sheet shortcut (spec 391, R-6, QS-4): only when not turned off, and a chord that shares no key with the dictation or command key (AC-17; the default can clash with
/// Right Option, and is then not listened to until another is chosen in Settings). Each press
/// opens the sheet with the cursor in the ask box, or closes it, and does not reach the app in
/// front (#1493).
fn sheet_shortcut_listener(
    permit: &global_keys::Permit,
    app: &AppHandle,
    config: &Config,
) -> Option<global_keys::Listener> {
    if let Some(what) = config.dictation.sheet_shortcut_clash() {
        tracing::warn!("quick-sheet shortcut not listened to: it overlaps the {what}");
        return None;
    }
    // Turned off in Settings: nothing is listened to.
    let shortcut = config.dictation.sheet_shortcut()?;
    let (tx, heard) = mpsc::channel(8);
    let listener = match global_keys::listen(permit, &shortcut, tx) {
        Ok(listener) => listener,
        Err(error) => {
            tracing::warn!("quick-sheet shortcut not listened to: {}", error.message);
            return None;
        }
    };
    // Held back from the app in front too, and acted on whichever tells of the press (#1493).
    let held = global_keys::hold_back(permit, app, &shortcut);
    let app = app.clone();
    // Opening the panel waits for the main thread, so it has a task of its own: `each_press` must
    // take each report as it comes.
    let (pressed, mut presses) = mpsc::channel(8);
    tauri::async_runtime::spawn(global_keys::each_press(heard, held, move || {
        let _ = pressed.try_send(());
    }));
    tauri::async_runtime::spawn(async move {
        while presses.recv().await.is_some() {
            sheet_shortcut(&app);
        }
    });
    Some(listener)
}

/// The quick-sheet shortcut was pressed (R-6, R-7, AC-17): decided from the view on screen now.
fn sheet_shortcut(app: &AppHandle) {
    use crate::sheet_panel::{Close, Shortcut, on_shortcut};
    let (kind, busy) = {
        let shared = lock(app);
        (shared.view.as_ref().map(|v| v.kind), shared.busy)
    };
    match on_shortcut(kind, busy) {
        Shortcut::OpenInBox => {
            let Some(generation) = open_sheet(app, true) else {
                return;
            };
            if ask_take_cursor(app).is_ok() {
                // Only now does the page put the cursor in the box (R-6): the sheet view again,
                // with the `ask` label (the page does not rebuild an open sheet).
                let view = View {
                    kind: crate::sheet_panel::KIND,
                    label: ASK.to_owned(),
                    hide_after_ms: None,
                    retry: false,
                    undo: None,
                };
                // The native panel's box already took the cursor (`ask_take_cursor`).
                if sheet_still_shown(app, generation) && !crate::quick_panel::mac::enabled() {
                    let _ = events::Pill(view).emit_to(app, PILL);
                }
            } else {
                // Refused: the sheet opened without the label, so the page never thinks the box
                // has the cursor, and the sheet takes its keys as after a click (review of PR 461).
                hold_sheet_keys(app, generation);
            }
        }
        Shortcut::CloseSheet => close_sheet(app, Close::Shortcut),
        Shortcut::Nothing => {}
    }
}

/// Spec 1049 AC-10b: the rig's press of the quick-panel shortcut (`POST /rig/shortcut`,
/// `rig.rs`), handled by the shortcut's own code, with no key event posted.
#[cfg(feature = "rig")]
pub fn rig_shortcut(app: &AppHandle) {
    sheet_shortcut(app);
}

/// For `scripts/measure-pill.sh` (`HYPERME_PERF_TAPS=n`): `n` taps of the hotkey, sent where
/// the hotkey listener sends them, each stamped `press` in the `HYPERME_PERF_LOG` file. A tap is
/// shorter than the minimum hold and no second key-down follows, so each dictation shows the
/// recording pill and is cancelled; no audio is sent. In the app, not posted as key events, so
/// the run needs no Accessibility permission; it leaves out only the event tap's delivery.
/// The first comes 10 s after launch and the rest `gap` apart.
async fn perf_taps(events: mpsc::Sender<Event>, taps: u32, gap: Duration) {
    let presses = (0..taps)
        .map(|n| {
            (
                Duration::from_secs(10) + gap * n,
                Duration::from_millis(100),
            )
        })
        .collect();
    press_keys(events, presses, true).await;
}

/// The gap between perf taps: `HYPERME_PERF_TAP_GAP_MS` when it is a whole number from 500 ms (a
/// tap's dictation must end before the next) to an hour, else 1.6 s as before. #1224: the
/// idle-gap run (`scripts/mic-first-sample.sh`) leaves 90 s between taps.
fn tap_gap(value: Option<&str>) -> Duration {
    value
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|ms| (500..=3_600_000).contains(ms))
        .map_or(Duration::from_millis(1600), Duration::from_millis)
}

/// Spec 1037 AC-10: a press of the dictation key that an end-to-end test asks for
/// (`POST /rig/press`), sent as a scenario's timed presses are. False before the app listens.
#[cfg(feature = "rig")]
pub fn rig_press(app: &AppHandle, hold: Duration) -> bool {
    let Some(events) = lock(app).events.clone() else {
        return false;
    };
    tauri::async_runtime::spawn(press_keys(events, vec![(Duration::ZERO, hold)], false));
    true
}

/// Spec 1291 AC-11: the card or the Draft on screen was last touched `by` longer ago, so no test
/// waits two real minutes for it to be left alone (`POST /rig/untouched/<s>`).
#[cfg(feature = "rig")]
pub fn rig_untouched(app: &AppHandle, by: Duration) {
    {
        let mut shared = lock(app);
        if let Some(at) = shared.card_touched.checked_sub(by) {
            shared.card_touched = at;
        }
    }
    crate::tasks::alerts_changed();
}

/// Spec 1291 AC-8: the serial that ↵ on the card on screen carries now
/// (`POST /rig/card-return/keep`); `None` with no card.
#[cfg(feature = "rig")]
pub fn rig_card_serial(app: &AppHandle) -> Option<u64> {
    let mut shared = lock(app);
    shared.card.card()?;
    Some(shared.card.keys().next_serial() - 1)
}

/// ↵ from the card with `serial`, as its key tap hands one over (`POST /rig/card-return/send`).
#[cfg(feature = "rig")]
pub fn rig_card_return(app: &AppHandle, serial: u64) {
    use hyperme_platform::card_keys::{CardEvent, CardKey};
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        card_key_event(&app, serial, CardEvent::Key(CardKey::Return));
    });
}

/// #1486: an Esc an end-to-end test asks for (`POST /rig/esc`), sent where the key listener sends
/// it. False before the app listens.
#[cfg(feature = "rig")]
pub fn rig_esc(app: &AppHandle) -> bool {
    let events = lock(app).events.clone();
    events.is_some_and(|events| events.try_send(Event::Esc).is_ok())
}

/// Presses of the dictation key, sent where the hotkey listener sends them: each `(at, hold)` is
/// a key-down `at` after the call and its key-up `hold` later, in order, dropped as the listener's
/// are when the queue is full (#1485). With `mark`, each
/// key-down is stamped `press` in the `HYPERME_PERF_LOG` file. `perf_taps` and a rig scenario's
/// keys (spec 671, R-27) both send theirs here.
async fn press_keys(events: mpsc::Sender<Event>, presses: Vec<(Duration, Duration)>, mark: bool) {
    let started = tokio::time::Instant::now();
    for (at, hold) in presses {
        tokio::time::sleep_until(started + at).await;
        let pressed = std::time::Instant::now();
        if mark {
            hyperme_platform::perf_marks::mark("press");
        }
        let _ = events.try_send(Event::KeyDown);
        let _ = events.try_send(Event::PressedAt(pressed));
        tokio::time::sleep(hold).await;
        let _ = events.try_send(Event::KeyUpAt(std::time::Instant::now()));
    }
}

/// The preferred microphones, from Settings, for the next dictation (#221, AC-2).
pub fn set_microphones(app: &AppHandle, names: Vec<String>) {
    lock(app).microphones.preference.set(names);
}

/// "With Bluetooth headphones, listen with the Mac's microphone", from Settings, for the next
/// dictation (#645, AC-6).
pub fn set_built_in_with_bluetooth(app: &AppHandle, on: bool) {
    lock(app).microphones.bluetooth.set(on);
}

/// An open Settings page shows each change of microphone at once (#723 AC-5).
fn tell_settings_of_each_microphone<R: tauri::Runtime>(
    app: &AppHandle<R>,
    last: &hyperme_platform::microphone::LastUsed,
) {
    let settings_page = app.clone();
    last.on_change(move || {
        crate::home::refresh(&settings_page, MICROPHONE_REFRESH);
    });
}

/// A dictation's close tells its move away from a silent microphone (#723, the owner's answer on
/// #832): the move is taken by the close that tells it, so it is said once. On the pill when it
/// shows; otherwise its words are given back for the sheet's line or a card's waiting message.
fn panel_with_moved(
    status: &Status,
    change: pill::Change,
    last: &hyperme_platform::microphone::LastUsed,
) -> (pill::Change, Option<pill::View>) {
    if !pill::tells_moved(status) {
        return (change, None);
    }
    let Some(view) = last
        .take_moved()
        .and_then(|moved| pill::moved_view(status, &moved))
    else {
        return (change, None);
    };
    match change {
        pill::Change::Show(_) => (pill::Change::Show(view), None),
        other => (other, Some(view)),
    }
}

/// What a status does to the panel (#723, #832): the pill's change, with the dictation's move
/// told once; the sheet's line when the sheet stays; and the card's waiting message, set when a
/// card stays. Everything the status loop assigns from a status, without the app around it, so a
/// test runs it.
pub(crate) fn close_panel(
    status: &Status,
    kind: Option<&str>,
    boxed: bool,
    hyper_shown: bool,
    last: &hyperme_platform::microphone::LastUsed,
    card_message: &mut Option<pill::View>,
) -> (Change, Option<String>) {
    let (change, moved) = panel_with_moved(
        status,
        pill::dictation_panel(status, kind, hyper_shown),
        last,
    );
    let (line, message) = kept_words(kind, &change, moved, status, boxed, hyper_shown);
    if let Some(message) = message {
        *card_message = Some(message);
    }
    (change, line)
}

/// The status loop's app (issue 838): the panel's state under the app's lock, and the events to
/// the pill's page. Each call is what the loop did here before [`crate::status_panel::one_status`]
/// took the handling of a status; nothing is decided here.
impl crate::status_panel::StatusApp for AppHandle {
    fn locked<T>(
        &self,
        f: impl FnOnce(
            &mut crate::status_panel::StatusPanel,
            Option<&'static str>,
            &mut dyn FnMut() -> bool,
        ) -> T,
    ) -> T {
        let mut shared = lock(self);
        let kind = shared.view.as_ref().map(|v| v.kind);
        let shared = &mut *shared;
        let (card, sheet_keys) = (&mut shared.card, &mut shared.sheet_keys);
        f(&mut shared.panel, kind, &mut || {
            let card_held = card.keys().holding();
            let sheet = sheet_keys.holding();
            card.keys().let_go();
            sheet_keys.let_go();
            card_held || sheet
        })
    }
    fn held_field(&self) -> crate::sheet_panel::Target {
        held_field()
    }
    fn keys_released(&self) {
        let _ = events::CardKeys("click".to_owned()).emit_to(self, PILL);
    }
    fn touch_sheet(&self) {
        touch_sheet(self);
    }
    fn ask_status(&self, line: String, failed: bool) {
        // Spec 1049 5.5, spec 391 R-26: the native panel's box says it too.
        crate::quick_panel::mac::ask_status(self, line.clone(), failed);
        let _ = events::AskStatus(line).emit_to(self, PILL);
    }
    fn ask_phase(&self, phase: crate::sheet_panel::BoxPhase) {
        // Spec 1049 5.5: the native panel's box shows it too.
        crate::quick_panel::mac::ask_phase(self, phase);
        let _ = events::AskPhase(phase).emit_to(self, PILL);
    }
}

/// Q-1 (owner, "Keep it open"): when the sheet or a card stays on the panel (`Keep`), the message
/// of a state with words goes under the sheet's ask box, or waits for the card to close; so does
/// a move's line (#832), in place of the plain message. Returns the sheet's line and the card's
/// waiting message.
fn kept_words(
    kind: Option<&str>,
    change: &Change,
    moved: Option<pill::View>,
    status: &Status,
    boxed: bool,
    hyper_shown: bool,
) -> (Option<String>, Option<pill::View>) {
    if *change != Change::Keep {
        return (None, None);
    }
    match kind {
        Some(crate::sheet_panel::KIND) => (
            match moved {
                Some(view) => Some(view.label),
                None => crate::sheet_panel::sheet_line(status, boxed, hyper_shown),
            },
            None,
        ),
        Some("card") => (None, moved.or_else(|| pill::dictation_message(status))),
        _ => (None, None),
    }
}

/// The microphone the last dictation recorded from, for Settings (#645, AC-6).
pub fn last_microphone(app: &AppHandle) -> Option<String> {
    lock(app).panel.last_microphone.get()
}

/// "Mute audio while dictating", from Settings, for the next dictation (#221, AC-7).
pub fn set_mute(app: &AppHandle, on: bool) {
    lock(app).mute.set(on);
}

/// Builds the providers the config names now and hands them to the next dictation, without a
/// restart (R-8). A dictation in progress keeps its own (R-9). If they cannot be built, a key
/// missing for example, the providers in use stay and the reason is returned (R-12). Does
/// nothing before dictation has started; it reads the config when it does.
pub fn reload_providers(app: &AppHandle) -> Result<(), String> {
    let Some(switch) = lock(app).providers.clone() else {
        return Ok(());
    };
    let config = config(app).map_err(|e| format!("Config: {e}"))?;
    let dictionary = crate::dictionary::current(app);
    let providers = with_dictionary(
        any::resolve(&config, &crate::settings::provider_keychain()).map_err(|e| e.message)?,
        &dictionary,
        &config,
    );
    let (timing, timing_on, traces) = {
        let shared = lock(app);
        (
            shared.timing.clone(),
            shared.timing_on.clone(),
            shared.traces.clone(),
        )
    };
    *timing.lock().unwrap_or_else(PoisonError::into_inner) = timing_log(&log_folder(app), &config);
    timing_on.store(config.timing.log, Ordering::Relaxed);
    if let Some(store) = traces {
        store.set_labels(labels(&config));
        store.set_settings(TraceSettings::from_config(&config.history));
    }
    hold_command_models(app, &config, &providers.cleanup);
    switch.send_replace(Arc::new(providers));
    Ok(())
}

/// Applies the config's history settings to the trace store, and drops what they no longer
/// keep (spec 182, R-9 and R-9a).
pub fn refresh_traces(app: &AppHandle) {
    let traces = lock(app).traces.clone();
    let Some(store) = traces else { return };
    let config = config(app).unwrap_or_default();
    store.set_settings(TraceSettings::from_config(&config.history));
}

/// The providers dictation uses now, warmed on key-down; `None` before dictation has started.
pub fn live_providers(app: &AppHandle) -> Option<Arc<Providers<any::Speech, any::Cleanup>>> {
    lock(app)
        .providers
        .as_ref()
        .map(|switch| switch.borrow().clone())
}

/// Applies Keep chats and Chat's days now (spec 271, R-19, R-20).
pub fn refresh_chats(app: &AppHandle) {
    let config = config(app).unwrap_or_default();
    let _ = with_history_mut(app, |h| {
        h.set_chat_settings(ChatSettings::from_config(&config.history))
    });
}

/// The providers, models and cleanup level each trace is labelled with (spec 182, R-3).
fn labels(config: &Config) -> Labels {
    Labels {
        speech_provider: config.speech.provider.clone(),
        speech_model: config.speech.model.clone(),
        cleanup_provider: config.cleanup.provider.clone(),
        cleanup_model: config.cleanup.model.clone(),
        cleanup_level: format!("{:?}", config.cleanup.level).to_lowercase(),
    }
}

/// The timing log (R-30), `timing.tsv` in `logs` (a test copy's under `HyperMe Dev`, #843),
/// labelled with the config's providers and models. Written only while timing is on in Settings.
pub(crate) fn timing_log(logs: &LogFolder, config: &Config) -> FileTimingLog {
    FileTimingLog::new(
        logs.timing(),
        Names {
            speech_provider: config.speech.provider.clone(),
            speech_model: config.speech.model.clone(),
            cleanup_provider: config.cleanup.provider.clone(),
            cleanup_model: config.cleanup.model.clone(),
        },
    )
}

/// Counts fallbacks in a row from each finished dictation (specs/96, R-28). After three for a
/// role, one notice waits for the dictation to end; the setting never changes by itself.
struct Streaks {
    app: AppHandle,
    streak: Mutex<FallbackStreak>,
    /// Issue #1036: one notice at the start of a spell of the cleanup provider's limit.
    limit: Mutex<LimitSpell>,
}

impl TraceSink for Streaks {
    fn finished(&self, trace: &hyperme_core::trace::FinishedTrace) {
        let roles = self
            .streak
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .observe(trace);
        let limit = self
            .limit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .observe(trace);
        let card = match (limit, roles.first()) {
            (Some(notice), _) => pill::limit_notice(&config(&self.app).unwrap_or_default(), notice),
            (None, Some(role)) => {
                let commands = commands_choice(&self.app).task;
                pill::fallback_notice(&config(&self.app).unwrap_or_default(), *role, &commands)
            }
            (None, None) => return,
        };
        // A card still waiting to show is kept; the newer one is dropped (review 2 of PR 1039).
        lock(&self.app).fallback_notice.get_or_insert(card);
    }
}

/// The timing log behind a lock, so a provider switch can relabel it.
struct SharedTiming(Arc<Mutex<FileTimingLog>>);

impl TimingLog for SharedTiming {
    fn record(&mut self, line: &TimingLine) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .record(line);
    }
}

/// The providers with the user's dictionary: the cleanup prompt (spec 93, R-4) and the speech
/// provider's words to expect (#1043, AC-7).
fn with_dictionary(
    providers: Providers<any::Speech, any::Cleanup>,
    dictionary: &Dictionary,
    config: &Config,
) -> Providers<any::Speech, any::Cleanup> {
    any::with_dictionary(
        providers,
        dictionary,
        config.dictation.dictionary_prompt_cap as usize,
    )
}

/// Hands a dictionary saved in Settings to the running dictation (spec 93, R-10a). Before the
/// dictation is running there is nothing to update: it reads the file when it starts.
pub fn update_dictionary(app: &AppHandle, dictionary: Dictionary) {
    // Spec 27, R-4: the name's entry joins.
    let dictionary = hyperme_core::dictionary::live(&dictionary);
    if let Some(updates) = lock(app).dictionary.clone() {
        updates.send(dictionary);
    }
}

/// After each paste (spec 93, D6, D7): the dictionary's use counts, and, with "Learn from my
/// edits" on, the watch for the user's fixes.
async fn after_paste(
    app: AppHandle,
    mut pasted: mpsc::UnboundedReceiver<hyperme_core::dictation::Pasted>,
) {
    while let Some(dictation) = pasted.recv().await {
        count_usage(&app, &dictation);
        if !crate::dictionary::on_pasted(&app, &dictation) {
            continue;
        }
        let (app, text) = (app.clone(), dictation.text.clone());
        hyperme_core::traits::FieldWatcher::watch(
            field_watcher(),
            text,
            Box::new(move |_, edited: String| crate::dictionary::learn(&app, &dictation, &edited)),
        );
    }
}

/// Adds a pasted dictation to today's totals (spec 235, R-1, R-2): after the paste, on a
/// blocking thread, never on the after-paste task or the dictation's path; a failure is dropped
/// and never reaches the user. With counting off it returns before doing anything.
fn count_usage(app: &AppHandle, dictation: &hyperme_core::dictation::Pasted) {
    if !USAGE_ON.load(Ordering::Relaxed) {
        return;
    }
    let history = lock(app).history.clone();
    let (text, transcript, app_name) = (
        dictation.text.clone(),
        dictation.transcript.clone(),
        dictation.app.clone(),
    );
    let (samples, replacements) = (dictation.audio_samples, dictation.replacements as u64);
    tauri::async_runtime::spawn_blocking(move || {
        use hyperme_core::usage::{speaking_ms, words_changed};
        // The word diff runs before the store is locked, so only the write holds it.
        let usage = hyperme_platform::history::DictationUsage {
            words: text.split_whitespace().count() as u64,
            speaking_ms: speaking_ms(samples, SAMPLE_RATE),
            replacements,
            cleanup_words: words_changed(&transcript, &text),
            app: app_name.as_deref(),
        };
        // Not `with_history_mut`: nothing is deleted here, so the traces need no cleanup.
        let mut inner = history.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(store) = inner.store.as_mut() {
            let _ = store.record_dictation(&usage);
        }
    });
}

/// The one field watcher (spec 93, D7): it runs only during the 60 s after a paste.
fn field_watcher() -> &'static hyperme_platform::field_watcher::MacFieldWatcher {
    static WATCHER: std::sync::OnceLock<hyperme_platform::field_watcher::MacFieldWatcher> =
        std::sync::OnceLock::new();
    WATCHER.get_or_init(Default::default)
}

/// Sends the level of a dictation's sound to the pill (R-4).
async fn show_levels(app: AppHandle, mut sound: mpsc::Receiver<Vec<i16>>) {
    let mut last = Instant::now() - LEVEL_EVERY;
    let mut bubble = crate::native_bubble::LevelGate::default();
    while let Some(frame) = sound.recv().await {
        if last.elapsed() >= LEVEL_EVERY {
            last = Instant::now();
            let level = pill::level(&frame);
            // Spec 391, R-48, R-51: while Hyper draws the dictation, hands-free included, the
            // page draws no bars, so it gets no level (review of PR 506).
            if pill::page_wants_level(crate::native_bubble::mac::draws_dictation()) {
                let _ = events::Level(level).emit_to(&app, PILL);
            }
            // Spec 391: the same number to the native bubble, only once it listens (after the
            // Recording status, so never on the key-down path), at most 30 a second.
            // Read each time: Hyper may be built after launch (#602).
            if crate::native_bubble::mac::active() {
                bubble_level(&app, &mut bubble, level);
            }
        }
    }
}

/// Shows each state in the pill and the menu.
async fn show_statuses(app: AppHandle, mut statuses: mpsc::UnboundedReceiver<Status>) {
    // Key release, for the walkthrough's "Pasted in 0.43 s".
    let mut released: Option<Instant> = None;
    let mut bubble = crate::native_bubble::ActivityFollower::default();
    while let Some(status) = statuses.recv().await {
        // Spec 391, R-23: at the engine's idle the box's flags clear with `busy`, in one
        // critical section and before any other idle work, so a microphone click in between
        // never starts a dictation whose flags are then wiped (review of the microphone).
        let idle_box = (status == Status::Idle).then(|| {
            let mut shared = lock(&app);
            shared.busy = false;
            shared.panel.box_mic = false;
            let keys_back = std::mem::take(&mut shared.sheet_keys_after) && !shared.ask_cursor;
            (
                std::mem::take(&mut shared.panel.dictation_target),
                keys_back.then_some(shared.generation),
            )
        });
        if status == Status::Idle {
            crate::native_bubble::mac::dictation_ended(&app);
            crate::tasks::alerts_changed();
        }
        let idle_box = idle_box.map(|(target, keys_back)| {
            crate::quick_panel::mac::ask_phase(&app, crate::sheet_panel::BoxPhase::Idle);
            let _ = events::AskPhase(crate::sheet_panel::BoxPhase::Idle).emit_to(&app, PILL);
            // Esc in the box during its dictation: the sheet's keys come back now.
            if let Some(generation) = keys_back {
                hold_sheet_keys(&app, generation);
            }
            target
        });
        follow_for_home(&app, &status);
        // Spec 1293: "Start meeting" waits for the dictation. With Meetings off there is no item.
        crate::meetings::ask::follow_item(&app);
        // Spec 93, R-20: the next dictation ends the watch of the last paste.
        if status == Status::Recording {
            // Key-down to recording for `scripts/measure-pill.sh` and spec 391's gate: the
            // engine sends Recording once the recorder has started. Nothing without
            // HYPERME_PERF_LOG.
            hyperme_platform::perf_marks::mark("recording");
            // Spec 27 (review of PR 355): a new dictation disarms a command not yet on screen. One
            // on screen stays armed while its card stays (issue 561); a card that replaces it
            // drops its step (`show_card_as`, `show_when`, `hide_as`). An old answer card's flag
            // goes, so this dictation's own failure is never skipped as the answer's.
            let pending = {
                let mut shared = lock(&app);
                shared.question_card = false;
                shared.panel.card_message = None;
                let waited = shared.command_pending.take();
                pending_leaves(&app, &mut shared, waited)
            };
            if let Some(step) = pending {
                crate::voice_commands::dropped(&app, step);
            }
            hyperme_core::traits::FieldWatcher::stop(field_watcher());
        }
        // Spec 391, R-52: the native bubble follows the dictation, after the status (and after
        // the "recording" mark), never before; nothing below skips it.
        if let Some(send) = bubble.status(&status) {
            bubble_activity(&app, send);
        }
        match status {
            Status::Transcribing if released.is_none() => {
                released = Some(Instant::now());
                let mut shared = lock(&app);
                let now = since_now(&shared);
                shared.asked.note(true, now);
            }
            Status::Ending { left_s, .. } => bubble_countdown(&app, left_s as u8),
            Status::Done { .. } => {
                if let Some(at) = released.take() {
                    let ms = at.elapsed().as_millis() as u64;
                    let _ =
                        events::DictationPasted(ms).emit_to(&app, crate::walkthrough::WALKTHROUGH);
                }
            }
            Status::Edited { ref text } => lock(&app).edited = Some(text.clone()),
            Status::Idle => {
                released = None;
                // An answer card the dictation replaced, not continued: closed now (R-20).
                let follow_up = lock(&app).follow_up.take();
                if let Some(thread) = follow_up {
                    card_thread_gone(&app, thread);
                }
                let edited = lock(&app).edited.take();
                if let Some(text) = edited {
                    show_card(&app, pill::edited_card(&text), false);
                }
                // Spec 27, slice 6: a command's card, once the dictation has ended.
                // A sure command is written now that the dictation is over (R-19).
                let pending = lock(&app).command_pending.take();
                if let Some((step, card)) = pending {
                    begin_command(&app, step, card);
                }
                // Issue 692, AC-6: as the notice below, after the closing pill has been read,
                // and never over the sheet, a card or the next dictation (review of PR 762).
                if let Some(card) = crate::permission_notice::take_due() {
                    let app = app.clone();
                    let to_come = ToCome::new(&app);
                    tauri::async_runtime::spawn(async move {
                        let _to_come = to_come;
                        tokio::time::sleep(Duration::from_millis(1600)).await;
                        let waits = {
                            let shared = lock(&app);
                            pill::notice_waits(shared.busy, shared.view.as_ref().map(|v| v.kind))
                        };
                        if !waits {
                            crate::permission_notice::mac::rise(&app, card);
                        }
                    });
                }
                // R-28: the notice waits until the "Pasted · via" pill has been read.
                // Taken first: `ToCome` takes the same lock.
                let notice = lock(&app).fallback_notice.take();
                if let Some(card) = notice {
                    let app = app.clone();
                    let to_come = ToCome::new(&app);
                    tauri::async_runtime::spawn(async move {
                        let _to_come = to_come;
                        tokio::time::sleep(Duration::from_millis(1600)).await;
                        // Issue 561: nor does it open over the sheet or a card a dictation left
                        // on screen; it rises once the panel empties (`hide_as`).
                        let waits = {
                            let mut shared = lock(&app);
                            let kind = shared.view.as_ref().map(|v| v.kind);
                            let waits = pill::notice_waits(shared.busy, kind);
                            if waits {
                                shared.fallback_notice.get_or_insert(card.clone());
                            }
                            waits
                        };
                        if !waits {
                            show_card(&app, card, false);
                        }
                    });
                }
            }
            _ => {}
        }
        if let Status::Failed { message, .. } = &status {
            set_status(&app, message);
        }
        if matches!(status, Status::Done { .. } | Status::Copied { .. }) {
            // Issue 692, AC-6: without Accessibility macOS dropped the paste silently; the card
            // says why once the panel is free (below, at Idle).
            crate::permission_notice::dictation_ended();
            set_status(&app, "Ready");
        }
        if let Some(on) = retry_after(&status) {
            set_retry(&app, on);
        }
        // Spec 271, R-1, R-24: the answer card holds the question's end, answer or failure;
        // the engine's closing pill does not replace it.
        let question_card = {
            let shared = lock(&app);
            shared.question_card && shared.card.card().is_some()
        };
        if pill::closing_pill_skipped(question_card, &status) {
            continue;
        }
        // Spec 391, R-23, R-26, issue 561: the dictation's target is latched at Recording, so a
        // click elsewhere during the dictation never moves its words (review of PR 461). The
        // sheet or a card on the panel stays while Hyper draws the dictation, and a dictation into
        // the box keeps the sheet; the box (or the Edit form) says how it goes and its words arrive
        // through `to_field`.
        // Review of PR 568: a field counts only while the panel really is key. An Edit form whose
        // panel lost the keyboard to another app (a click there) lets go of it now, so the words
        // go to that app; the box lets go on its own blur, and this catches one it missed.
        // Spec 1049 AC-10, #1107: the native panel's box counts while the native panel is key,
        // not the pill's panel (E2E run 50668125428: the box let go at every dictation into it).
        if crate::sheet_panel::checks_field_at(&status, held_field()) {
            let keys = panels_key_now(app.clone()).await;
            if crate::sheet_panel::field_stale(
                held_field(),
                crate::quick_panel::mac::enabled(),
                keys.pill,
                keys.native,
            ) {
                release_stale_field(&app);
            }
        }
        let hyper_shown = crate::native_bubble::mac::draws_dictation();
        let change = crate::status_panel::one_status(&app, &status, idle_box, hyper_shown);
        match change {
            Change::Show(view) => show(&app, view),
            Change::Hide => settle(&app),
            // Spec 577 R-7c, A5: a Draft that finished during the dictation, parked behind its
            // own "Writing a draft…" state, takes that state's place once the dictation is over.
            // So does a card that was held when the dictation began (#1583), unless a command's own
            // card is on its way.
            Change::Keep if status == Status::Idle => {
                let rose = after_kept_panel(&app);
                if !rose && lock(&app).to_come == 0 {
                    rise_held_when_free(&app);
                }
            }
            Change::Keep => {}
            // Spec 391, R-48: Hyper draws the dictation; the panel empties as when the recording
            // pill took its place, and is left alone when it already holds nothing.
            Change::Clear => {
                hide_as(&app, true, |shared| {
                    shared.view.is_some() || shared.card.card().is_some()
                });
            }
        }
    }
    // The engine's task is gone: a bubble left listening or working goes back to idle.
    if let Some(send) = bubble.ended() {
        bubble_activity(&app, send);
    }
}

/// Counts the activities sent to the native bubble, so a held-back idle (after done or error)
/// is dropped when a newer activity came meanwhile.
static BUBBLE_SENDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// The bubble shows listening: only then does it get the voice level.
static BUBBLE_LISTENING: AtomicBool = AtomicBool::new(false);
/// The activity the bubble shows, as its byte (`u8::MAX` before any): hands-free's ✕ and ✓ act
/// only while it is hands-free (review of PR 515).
static BUBBLE_SHOWS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(u8::MAX);

/// The black pill of the recording that runs (spec 1364). Its lock is held while its command is
/// queued, so an activity and a move reach the main thread in the order they were decided.
static RECORDING_PILL: Mutex<crate::native_bubble::RecordingPill> =
    Mutex::new(crate::native_bubble::RecordingPill::new());

/// Hyper was put at `spot`: while a dictation records, its pill goes there too (spec 1364, R-8).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn pill_moved(app: &AppHandle, spot: crate::native_bubble::Spot) {
    let mut pill = RECORDING_PILL
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let Some((activity, rect)) = pill.moved(spot) else {
        return;
    };
    let _ = app.run_on_main_thread(move || {
        crate::native_bubble::mac::with_native(|b| {
            hyperme_platform::native_bubble::Bubble::set_activity(b, activity, Some(rect));
        });
    });
}

/// The activity last applied to the native bubble, `None` before any.
pub fn bubble_activity_now() -> Option<hyperme_platform::native_bubble::Activity> {
    hyperme_platform::native_bubble::Activity::from_raw(BUBBLE_SHOWS.load(Ordering::SeqCst))
}

/// Sends the dictation's activity to the native bubble, on the main thread, if it exists; after
/// its delay when it has one (idle after done or error), unless a newer one was sent meanwhile.
fn bubble_activity(app: &AppHandle, send: crate::native_bubble::Send) {
    use hyperme_platform::native_bubble::Activity;
    if !crate::native_bubble::mac::active() {
        return;
    }
    let activity = send.activity;
    let count = BUBBLE_SENDS.fetch_add(1, Ordering::SeqCst) + 1;
    // The level goes only while listening, held or hands-free; anything else stops it at once.
    if !activity.listens() {
        BUBBLE_LISTENING.store(false, Ordering::SeqCst);
    }
    // Leaving hands-free disarms its buttons at once, before the bubble is told.
    if activity != Activity::HandsFree {
        BUBBLE_SHOWS.store(u8::MAX, Ordering::SeqCst);
    }
    if activity.listens() {
        crate::native_bubble::mac::somebody_there(app);
    }
    // A dictation takes the hover label away (R-7).
    if activity != Activity::Idle {
        crate::bubble::mac::dismiss(app);
    }
    // Spec 1364 R-8: decided here, off the main thread, and sent with the activity.
    let open = activity.listens() && pill::stays(lock(app).view.as_ref().map(|v| v.kind));
    let mut recording = RECORDING_PILL
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let rect = recording.activity(activity, crate::native_bubble::mac::spot(), open);
    // Checked on the main thread, where activities reach Swift in order: a held-back idle
    // that a newer activity overtook on its way is dropped there; an immediate send always
    // applies (reviews of PR 462).
    let apply = move |app: &AppHandle| {
        let _ = app.run_on_main_thread(move || {
            let now = BUBBLE_SENDS.load(Ordering::SeqCst);
            if !crate::native_bubble::still_applies(send, count, now) {
                return;
            }
            BUBBLE_LISTENING.store(activity.listens(), Ordering::SeqCst);
            BUBBLE_SHOWS.store(activity as u8, Ordering::SeqCst);
            crate::native_bubble::mac::with_native(|b| {
                hyperme_platform::native_bubble::Bubble::set_activity(b, activity, rect);
            });
        });
    };
    if send.after.is_zero() {
        apply(app);
    } else {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(send.after).await;
            apply(&app);
        });
    }
}

/// The voice level to the native bubble while it listens, through its 30-a-second gate.
fn bubble_level(app: &AppHandle, gate: &mut crate::native_bubble::LevelGate, level: f32) {
    let listening = BUBBLE_LISTENING.load(Ordering::SeqCst);
    let Some(level) = gate.level(listening, level, Instant::now()) else {
        return;
    };
    let _ = app.run_on_main_thread(move || {
        crate::native_bubble::mac::with_native(|b| {
            hyperme_platform::native_bubble::Bubble::set_level(b, level);
        });
    });
}

/// The last seconds of a dictation, in Hyper's own pill (#1233). On the main thread in order with
/// the activities, so a dictation that has ended has already taken the countdown away.
fn bubble_countdown(app: &AppHandle, left_s: u8) {
    if !crate::native_bubble::mac::active() {
        return;
    }
    let _ = app.run_on_main_thread(move || {
        crate::native_bubble::mac::with_native(|b| {
            hyperme_platform::native_bubble::Bubble::set_countdown(b, left_s);
        });
    });
}

fn set_status(app: &AppHandle, text: &str) {
    // The menu shows one line; long provider messages are cut.
    let line: String = text.chars().take(80).collect();
    // Echoed to standard error, for running from a terminal; information, so not kept in the
    // warnings file. Statuses never hold dictated text.
    tracing::info!("{line}");
    let item = lock(app).menu.status.clone();
    set_newest(
        &MENU_LINE,
        line,
        |set| {
            let _ = app.run_on_main_thread(set);
        },
        move |line| {
            let _ = item.set_text(line);
        },
    );
}

/// What `status` makes of the menu's Retry: on after a failure that can be retried, off after
/// any other and once the words are in; `None` leaves it as it is.
fn retry_after(status: &Status) -> Option<bool> {
    match status {
        Status::Failed { retry, .. } => Some(*retry),
        Status::Done { .. } | Status::Copied { .. } => Some(false),
        _ => None,
    }
}

/// Whether the menu offers Retry. Only the status loop sets it, one at a time.
fn set_retry(app: &AppHandle, on: bool) {
    // A handle of its own: the call waits for the main thread, which may want the lock (#1250).
    let item = lock(app).menu.retry.clone();
    let _ = item.set_enabled(on);
}

/// The menu's line that pauses the alerts and resumes them (specs/1291-alerts, R-61), as it is now.
/// Read when it is drawn, so an older call never puts an older text back.
pub(crate) fn show_pause(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let menu = tray_menu(&handle);
        let Some(item) = menu.get(crate::PAUSE_ALERTS_ID) else {
            return;
        };
        if let Some(item) = item.as_menuitem() {
            let paused = crate::tasks::alerts_paused(&handle);
            let _ = item.set_text(if paused {
                crate::RESUME_ALERTS
            } else {
                crate::PAUSE_ALERTS
            });
            let _ = item.set_enabled(crate::tasks::daily_tasks_on(&handle));
        }
    });
}

/// The newest text for the menu's status line.
static MENU_LINE: Mutex<String> = Mutex::new(String::new());

/// Shows `text` through `set`, in a task `on_main` runs on the main thread, without waiting for
/// it (#1250). The task shows the newest text there is when it runs: a caller on the main
/// thread runs its own at once, ahead of tasks already posted, and none of those may put an
/// older text back.
fn set_newest(
    newest: &'static Mutex<String>,
    text: String,
    on_main: impl FnOnce(Box<dyn FnOnce() + Send>),
    set: impl FnOnce(String) + Send + 'static,
) {
    *newest.lock().unwrap_or_else(PoisonError::into_inner) = text;
    on_main(Box::new(move || {
        let now = newest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        set(now);
    }));
}

fn show(app: &AppHandle, view: View) {
    show_when(app, view, |_| true);
}

/// The card on the panel leaves because something takes its place (spec 271, R-5): an answer's
/// thread waits for the dictation, which a question continues. Returns whether an answer still
/// streaming must stop.
fn card_replaced(shared: &mut Shared) -> bool {
    match pill::answer_leaves(shared.card.clear().as_ref(), true) {
        Some(pill::AnswerLeaves::FollowUp { thread, cancel }) => {
            shared.follow_up = Some(thread);
            cancel
        }
        _ => false,
    }
}

/// Shows `view` only when `may` holds for what is on the panel, checked under the same lock that
/// changes it (issue 410: decide from the view on screen when acting). Returns the generation it
/// set when it showed, so what follows acts on this view and no later one (review of PR 446).
fn show_when(app: &AppHandle, view: View, may: impl FnOnce(&Shared) -> bool) -> Option<u64> {
    let paused = crate::tasks::alerts_paused(app);
    let (generation, was_pill, dropped, sheet_ended, keyboard_back, own) = {
        let mut shared = lock(app);
        if !may(&shared) {
            return None;
        }
        shared.generation += 1;
        let was_pill = shared.view.as_ref().is_some_and(|v| v.kind != "idle");
        let had_key = panel_may_become_key();
        let sheet_ended = set_view(&mut shared, Some(view.clone()));
        // The panel stays on screen with the new view: a keyboard the ask box or an Edit form
        // had must be handed back.
        let keyboard_back = had_key && !panel_may_become_key();
        // A pill state (or the bead) in the card's place: its tap goes with it. An answer's
        // thread waits for the dictation: a question continues it (spec 271, R-5).
        shared.question_card = false;
        // Spec 577 R-8, R-16: the sheet opening (a click on Hyper, the shortcut) parks a Draft,
        // read before its card is cleared; a pill state takes the step with the card. A Draft
        // on its way back is parked again either way (R-8a).
        let shown_parks = (view.kind == crate::sheet_panel::KIND).then_some(true);
        let dropped = take_step(app, &mut shared, shown_parks);
        let unfinished = card_replaced(&mut shared);
        // An answer still streaming stops with its card (the agent's ends in Chat), under this
        // lock, so it can never stop an answer whose card shows after it (review of PR 338; #596).
        if unfinished {
            crate::chats::replace_card_answer();
        }
        let own = shared.own.take();
        // A pill state in the sheet's place (a dictation): what was held has left its mark and
        // does not rise later (review of PR 535), but for what waits for the pause (spec 1291
        // R-61).
        if sheet_ended {
            pill::take_held(&mut shared.held, paused);
        }
        (
            shared.generation,
            was_pill,
            dropped,
            sheet_ended,
            keyboard_back,
            own,
        )
    };
    // A card that rose on its own, replaced before it was answered (spec 391, R-31).
    own_left(app, own.as_ref());
    if sheet_ended {
        // Spec 1049 R-14b: the native panel goes before what replaces it shows.
        crate::quick_panel::mac::close(app, generation, true);
        crate::native_bubble::mac::sync_sheet(app);
    } else if view.kind != crate::sheet_panel::KIND {
        crate::quick_panel::mac::make_way(app);
    }
    if keyboard_back {
        give_keyboard_back(app);
    }
    // A command card's step goes with its card: the command ended (spec 27).
    if let Some(step) = dropped {
        crate::voice_commands::dropped(app, step);
    }
    let width = pill::width_for(&view);
    shadow(app, pill::wants_shadow(view.kind));
    if view.kind == "idle" && was_pill {
        // The page shrinks the capsule into the bead (the 180 ms spring); the panel follows once
        // it is done, so the animation is not cut off.
        let _ = events::Pill(view.clone()).emit_to(app, PILL);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            if lock(&app).generation == generation {
                place(&app, width);
            }
        });
    } else if view.kind == crate::sheet_panel::KIND && crate::quick_panel::mac::enabled() {
        // Spec 1049 R-14b: the native panel is the slot's sheet. The pill's page draws nothing,
        // its panel stays at the pill's size beside Hyper as at rest, and Swift draws the panel.
        if !sheet_still_shown(app, generation) {
            return None;
        }
        paint_hidden(app, generation);
        place(app, geometry::PILL_SIZE.0);
        // Checked again once the panel is set: a card that took the slot in between wins (R-14b).
        match crate::quick_panel::mac::open(app, generation) {
            crate::quick_panel::Opened::Open(_) => {}
            crate::quick_panel::Opened::Replaced => return None,
            // Nothing to open on: the sheet ends, so no claim on the keyboard is left (review of
            // slice 2, item 5).
            crate::quick_panel::Opened::NoScreen => {
                close_sheet(app, crate::sheet_panel::Close::Page);
                return None;
            }
        }
    } else if view.kind == crate::sheet_panel::KIND {
        // Spec 391, R-15: one resize at the sheet's size beside the bubble, then the page's
        // spring; only while the sheet is still this view (review of PR 446: a dictation starting
        // at the same moment is never covered by the sheet).
        if !sheet_still_shown(app, generation) {
            return None;
        }
        place_sheet(app);
        let shared = lock(app);
        if !crate::sheet_panel::still_shown(
            shared.view.as_ref().map(|v| v.kind),
            shared.generation,
            generation,
        ) {
            drop(shared);
            // A newer view came while the panel was being sized: give it its own size back.
            place_current(app);
            return None;
        }
        let _ = events::Pill(view.clone()).emit_to(app, PILL);
        drop(shared);
    } else {
        // Growing: the panel takes the pill's size first, then the page grows the capsule.
        place(app, width);
        let _ = events::Pill(view.clone()).emit_to(app, PILL);
    }
    sync_panel(app);
    if let Some(ms) = view.hide_after_ms {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            if lock(&app).generation == generation {
                settle(&app);
            }
        });
    }
    Some(generation)
}

/// The sheet shown at `generation` is still the view on the panel.
pub(crate) fn sheet_still_shown(app: &AppHandle, generation: u64) -> bool {
    let shared = lock(app);
    crate::sheet_panel::still_shown(
        shared.view.as_ref().map(|v| v.kind),
        shared.generation,
        generation,
    )
}

/// The native bubble moved (spec 391, slice 6): the pill's panel follows it, at rest too.
pub(crate) fn bubble_moved(app: &AppHandle) {
    place_current(app);
}

/// Sizes the panel again for the view on it now: a pill state at its width, a card at its size.
fn place_current(app: &AppHandle) {
    let (view, card) = {
        let shared = lock(app);
        (shared.view.clone(), shared.card.card().cloned())
    };
    match (view, card) {
        // Spec 577 R-17: a Draft follows Hyper to the sheet's frame at its new place.
        (Some(view), Some(card)) if view.kind == "card" => place_card(app, &card),
        (Some(view), _) if view.kind != crate::sheet_panel::KIND => {
            place(app, pill::width_for(&view));
        }
        (None, _) if crate::native_bubble::mac::active() => place(app, geometry::PILL_SIZE.0),
        _ => {}
    }
}

/// Shows the morning card from the dot (#92, R-15, R-19). It never takes focus: the panel cannot
/// become key, so the card is answered with a click. An `update` (a sync filled in a part,
/// R-18) replaces only a card still on screen. A dictation in progress is never interrupted;
/// the day stays in Home's Today. Unanswered, it shrinks back into the dot.
pub fn show_card(app: &AppHandle, card: pill::Card, update: bool) {
    show_card_as(app, card, update, false, None, |_| true, |_| {});
}

/// The morning card a sync filled in (R-18), if one is still on screen or held; `own` says which
/// to-dos it is still the alert of (spec 1291 R-12).
pub fn redraw_morning(app: &AppHandle, card: pill::Card, own: pill::OwnCard) {
    show_card_as(app, card, true, false, Some(own), |_| true, |_| {});
}

/// A card that rises on its own (spec 391, R-30): held while the sheet is open, ringing the
/// bubble instead (R-53); otherwise shown, and if it cannot show now (a dictation records) or
/// leaves without an answer, it stays as its mark (R-31).
pub fn rise_on_its_own(app: &AppHandle, card: pill::Card, own: pill::OwnCard) {
    let mark = own.clone();
    // Held (the sheet is open) or refused (a dictation records): it waits as its mark. The
    // decision and `Shared::own` are taken under the lock that shows the card (review of PR 535).
    match show_card_as(app, card, false, false, Some(own), |_| true, |_| {}) {
        CardFate::Shown => {}
        CardFate::Held => own_marked(app, &mark),
        CardFate::Refused => own_left(app, Some(&mark)),
    }
}

/// Says that a recording stopped, or did not start (spec 1293). It shows as soon as it may
/// ([`pill::stopped_may_show`]), leaves its mark until then, and is back after whatever takes its
/// place, until the user answers it. Looked at each moment while it waits: what it waits for ends
/// in many ways, and none may leave it unsaid.
pub fn say_stopped(app: &AppHandle, card: pill::Card) {
    let first = {
        let mut shared = lock(app);
        let first = shared.stopped.is_empty();
        if !shared.stopped.iter().any(|(waits, _)| *waits == card) {
            shared.stopped.push((card, None));
        }
        first
    };
    if !show_stopped(app) {
        own_marked(app, &pill::OwnCard::stopped());
    }
    if !first {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            // Once seen, only what emptied the panel without asking for it is left to look for.
            let wait = match lock(&app).stopped.first() {
                None => return,
                Some((_, None)) => BUSY_POLL,
                Some((_, Some(_))) => hyperme_core::alerts::LOOK_AGAIN,
            };
            tokio::time::sleep(wait).await;
            show_stopped(&app);
        }
    });
}

/// Whether the panel is free of what the user has just asked for, is reading or has in their hands:
/// that comes first, and is over soon. A card that is up is for the caller to look at.
fn nothing_goes_on(shared: &Shared) -> bool {
    let view = shared.view.as_ref();
    let soon = shared.command_pending.is_some()
        || shared.edited.is_some()
        || shared.to_come > 0
        || view.is_some_and(|v| v.kind != "card" && v.hide_after_ms.is_some());
    !shared.busy
        && !soon
        && view.map(|v| v.kind) != Some(crate::sheet_panel::KIND)
        && !crate::native_bubble::mac::dragging()
}

/// Shows the notice of [`say_stopped`] if it waits and may show now. Whether it did.
fn show_stopped(app: &AppHandle) -> bool {
    let may = |shared: &Shared| {
        let Some((_, seen)) = shared.stopped.first() else {
            return false;
        };
        // Words dictated into the field count too: the page tells of them a moment later.
        let typing = pill::writes_in_a_field(key_holder(), shared.card_touched.elapsed());
        nothing_goes_on(shared)
            && pill::stopped_may_show(
                shared.card.card(),
                shared.own.is_some(),
                seen.is_some(),
                typing,
                draft_parked(shared),
                shared.gave_way.is_some(),
            )
    };
    let card = {
        let shared = lock(app);
        shared
            .stopped
            .first()
            .map(|(card, _)| card.clone())
            .filter(|_| may(&shared))
    };
    let Some(card) = card else {
        return false;
    };
    let own = Some(pill::OwnCard::stopped());
    show_card_as(app, card, false, false, own, may, |_| {}) == CardFate::Shown
}

/// What is on the panel, for [`say_alert`] (specs/1291-alerts, R-6). `morning_due`: today's morning
/// card is about to rise (R-12); one that waits under an alert is read here. `paused`: by the user
/// (R-61). `call`: whether they are in one (R-60).
fn alert_conditions(
    shared: &Shared,
    morning_due: bool,
    paused: bool,
    call: hyperme_core::alerts::Call,
) -> hyperme_core::alerts::Conditions {
    let kind = shared.view.as_ref().map(|v| v.kind);
    let parked = draft_parked(shared);
    let own = shared.own.as_ref();
    let up = own.is_some_and(pill::OwnCard::is_alert);
    let choosing = alert_up(shared).and_then(|up| up.choosing_left(Instant::now()));
    let untouched = shared.card_touched.elapsed();
    let text_waits = shared.gave_way.is_some();
    let place = pill::alert_place(shared.card.card(), own, parked, text_waits, untouched);
    let mut held = shared.held.iter();
    // What the user asked for and has not seen yet comes before an alert that is not up: the step
    // of a command, a dictation's message or notice, a pill that says how it went. A notice that
    // waits for the panel to empty is not among them: it could wait for good.
    let on_its_way = shared.command_pending.is_some()
        || shared.edited.is_some()
        || shared.panel.card_message.is_some()
        || shared.to_come > 0
        || (shared.view.as_ref()).is_some_and(|v| v.kind != "card" && v.hide_after_ms.is_some());
    hyperme_core::alerts::Conditions {
        away: crate::native_bubble::mac::away(),
        paused,
        panel_open: kind == Some(crate::sheet_panel::KIND),
        working: on_its_way && !up,
        busy: shared.busy,
        dragging: crate::native_bubble::mac::dragging(),
        choosing: choosing.is_some(),
        morning_due: morning_due || held.any(|(card, _)| matches!(card, pill::Card::Morning(_))),
        // A deep draft that runs waits below as a parked Draft does (spec 507 R-45).
        draft_parked: parked || shared.draft_writes.run_view().is_some(),
        call,
        place,
    }
}

/// Something the user asked for shows soon, and an alert waits for it: until this is dropped,
/// however the work ends.
struct ToCome(AppHandle);

impl ToCome {
    fn new(app: &AppHandle) -> Self {
        lock(app).to_come += 1;
        ToCome(app.clone())
    }
}

impl Drop for ToCome {
    fn drop(&mut self) {
        lock(&self.0).to_come -= 1;
        crate::tasks::alerts_changed();
    }
}

/// "Transcribe?" is about to leave, maybe by the first click of a double click (spec 1293): no alert
/// that waited for its place rises under the second one, which would answer it unread.
fn wait_out_a_double_click(app: &AppHandle) {
    let to_come = ToCome::new(app);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(pill::DOUBLE_CLICK).await;
        drop(to_come);
    });
}

/// "Transcribe?" has left: what waited for the panel comes back only after the time of a double
/// click, or the second one would save a Draft or stop a deep task's run, unread. The alerts:
/// [`wait_out_a_double_click`].
fn rises_after_a_double_click(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(pill::DOUBLE_CLICK).await;
        // What came meanwhile (a dictation, its last word still being read, the sheet, a card) brings
        // them back itself when it goes.
        let (taken, empty) = {
            let shared = lock(&app);
            let view = shared.view.as_ref();
            let leaves = view.is_some_and(|view| view.hide_after_ms.is_some());
            let empty = view.is_none_or(|view| view.kind == "idle");
            (shared.busy || leaves, empty)
        };
        let command = !taken && empty && command_after_undo(&app);
        if !taken && !command && !after_kept_panel(&app) {
            rise_held_when_free(&app);
        }
    });
}

/// The pointer on the card touches it for as long as somebody is there (spec 1291 R-6). Asked only
/// when the alert is, with a card in its place.
fn pointer_on_card(app: &AppHandle) {
    let behind = {
        let shared = lock(app);
        let up = shared.own.as_ref().is_some_and(pill::OwnCard::is_alert);
        shared.card.card().is_some() && !up
    };
    if behind && pointer_on_pill(app).is_some() {
        let last = Instant::now().checked_sub(crate::tasks::input().any);
        let mut shared = lock(app);
        shared.card_touched = last.map_or(shared.card_touched, |at| at.max(shared.card_touched));
    }
}

/// The alert on screen, if one is, or the to-dos the morning card there is the alert of
/// ([`pill::OwnCard::is_alert`] tells them apart).
fn alert_up(shared: &Shared) -> Option<&pill::AlertUp> {
    shared.own.as_ref()?.alert.as_ref()
}

/// Brings the panel in line with the alert there should be now (specs/1291-alerts, section 5).
/// Only `tasks::keep_the_alert` calls it, so there is one at a time. Returns when to ask again if
/// nothing else asks before. Every path that changes the panel asks ([`sync_panel`]).
pub(crate) fn say_alert(app: &AppHandle, alerts: &crate::tasks::Alerts) -> Option<Duration> {
    use hyperme_core::alerts::{LOOK_AGAIN, State, may_say};
    crate::native_bubble::mac::check_away(app);
    pointer_on_card(app);
    let due = crate::tasks::morning_due(app);
    let paused = crate::tasks::alerts_paused(app);
    let call = alerts.call(crate::call_sense::now());
    // `on_screen`: the alert's card; with `up` and none, that is the morning card's (R-12).
    let (conditions, up, is_alert, on_screen) = {
        let shared = lock(app);
        let up = alert_up(&shared).cloned();
        let is_alert = shared.own.as_ref().is_some_and(pill::OwnCard::is_alert);
        let card = shared.card.card().filter(|_| is_alert).cloned();
        let conditions = alert_conditions(&shared, due, paused, call);
        (conditions, up, is_alert, card)
    };
    let keys = up.as_ref().map(|up| up.keys.as_slice()).unwrap_or_default();
    let rules = crate::tasks::state(app).map(|(_, rules)| rules);
    let mut said = alerts.say(
        keys,
        is_alert,
        conditions,
        crate::tasks::input(),
        &crate::tasks::AppClock,
        &rules.unwrap_or_default(),
    );
    // Open choices close by themselves (R-24): asked again then.
    let open = up.as_ref().filter(|_| conditions.choosing);
    if let Some(up) = open {
        // Zero when their time ended since the read above: nothing else would ask.
        let left = up.choosing_left(Instant::now()).unwrap_or_default();
        said.again = Some(said.again.map_or(left, |again| again.min(left)));
    }
    if !said.let_go.is_empty() {
        crate::tasks::alert_left(app, &said.let_go, State::LetGo);
    }
    for key in &said.unmark {
        crate::waiting_mark::answered(app, &pill::alert_mark(key).0);
    }
    for key in &said.mark {
        let (mark, kind) = pill::alert_mark(key);
        crate::waiting_mark::missed(app, &mark, kind);
    }
    // What was read above still holds: nothing answered, replaced or covered it meanwhile.
    let same = |shared: &Shared| {
        alert_up(shared) == up.as_ref()
            && may_say(&alert_conditions(shared, due, paused, call)) == may_say(&conditions)
    };
    let Some((card, mut want)) = said.alert else {
        if let Some(up) = &up {
            if on_screen.is_some() || said.over {
                settle_when(app, |shared| alert_up(shared) == Some(up));
            } else if up.clicks != said.clicks {
                alert_keys(app, up, said.clicks);
            }
        }
        return said.again;
    };
    want.choosing = (open.filter(|_| !card.choices().is_empty())).and_then(|up| up.choosing);
    let card = pill::Card::Alert(card);
    if let Some(up) = up.as_ref().filter(|_| on_screen.is_some()) {
        let changes = up.keys != want.keys || on_screen.as_ref() != Some(&card);
        // First, whatever else changes: a dictation refuses the rest while it runs.
        if up.clicks != want.clicks {
            alert_keys(app, up, want.clicks);
            return if changes {
                Some(Duration::ZERO)
            } else {
                said.again
            };
        }
        if !changes {
            return said.again;
        }
    }
    let holding = lock(app).card.keys().holding();
    let (mut keep_keys, mut by_click) = (false, false);
    if let (Some(pill::Card::Alert(on)), pill::Card::Alert(new)) = (&on_screen, &card) {
        // The user opened or closed the choices with a click while dictating: drawn all the same.
        by_click = conditions.busy && on.choices().is_empty() != new.choices().is_empty();
        keep_keys = by_click || pill::alert_keeps_keys(on, new, holding);
        if let Some(up) = &up {
            up.goes_on_as(&mut want, on, new);
        }
    }
    let own = pill::OwnCard::moments(want);
    match show_card_as(app, card, keep_keys, by_click, Some(own), same, |_| {}) {
        // Asked again at once: its time on screen starts there.
        CardFate::Shown => Some(Duration::ZERO),
        // Something took the panel meanwhile, and asks when it is done. Asked once more all the
        // same: a moment that waits is never left to that alone.
        CardFate::Held | CardFate::Refused => Some(LOOK_AGAIN),
    }
}

/// The alert on screen, still `up`, takes clicks only from now on, or takes its keys again (R-13).
fn alert_keys(app: &AppHandle, up: &pill::AlertUp, clicks: bool) {
    {
        let mut shared = lock(app);
        let shared = &mut *shared;
        let on = shared.own.as_mut().and_then(|own| own.alert.as_mut());
        let Some(on) = on.filter(|on| *on == up) else {
            return;
        };
        on.clicks = clicks;
        if clicks {
            shared.card.keys().let_go();
        }
    }
    hold_card_keys(app);
}

/// Issue 692: the card that rose on its own under `key` (`pill::OwnCard::alert`) leaves the
/// screen if it is still there, and is dropped if it is held behind the sheet.
pub fn withdraw_own_card(app: &AppHandle, key: &str) {
    let key = format!("card:{key}");
    lock(app).held.retain(|(_, own)| own.key != key);
    // One lock decides and empties the panel, so it can never close a card that took its place
    // (review of PR 762).
    let _ = hide_when(app, |shared| {
        shared.own.as_ref().is_some_and(|own| own.key == key)
    });
}

/// What was forgotten (spec 12 R-130) is on no card any more: neither on the one on screen nor on one
/// that waits to rise after it, which go first.
pub fn close_cards_saying(app: &AppHandle, has: &dyn Fn(&str) -> bool) {
    {
        let mut shared = lock(app);
        shared.held.retain(|(card, _)| !card.says(has));
        shared.gave_way.take_if(|card| card.says(has));
    }
    crate::chats::close_saying(app, has);
}

/// Issue 692: the card that rose on its own under `key` is replaced by `card` while it is on
/// screen or held; otherwise nothing shows.
pub fn replace_own_card(app: &AppHandle, key: &str, card: pill::Card) {
    let key = format!("card:{key}");
    {
        let mut shared = lock(app);
        if let Some(held) = shared.held.iter_mut().find(|(_, own)| own.key == key) {
            held.0 = card;
            return;
        }
    }
    show_card_as(
        app,
        card,
        true,
        false,
        None,
        |shared| shared.own.as_ref().is_some_and(|own| own.key == key),
        |_| {},
    );
}

/// "Transcribe?" (spec 1293, R-5), or an `update` of the one on the panel. Whether it shows.
pub(crate) fn show_meeting_card(app: &AppHandle, view: pill::MeetingView, update: bool) -> bool {
    let serial = view.serial;
    let may = |shared: &Shared| !update || pill::shows_meeting(shared.card.card(), serial);
    let card = pill::Card::Meeting(view);
    show_card_as(app, card, update, false, None, may, |_| {}) == CardFate::Shown
}

/// "Transcribe?" that comes by itself for a call (spec 1293 R-46, R-47): it takes the place of
/// nothing but an alert to join a meeting, which it answers. Whether it shows.
pub(crate) fn show_call_card(app: &AppHandle, view: pill::MeetingView) -> bool {
    // Spec 1291 R-61: a pause of the alerts is for all that rises on its own.
    if crate::tasks::alerts_paused(app) {
        return false;
    }
    let mut joins = Vec::new();
    let may = |shared: &Shared| {
        let join = alert_up(shared).filter(|up| pill::call_card_may_take(up));
        joins = join.and_then(|up| up.joins.clone()).unwrap_or_default();
        nothing_goes_on(shared)
            && !draft_parked(shared)
            && shared.gave_way.is_none()
            && shared.command.current().is_none()
            && (shared.card.card().is_none() || join.is_some())
    };
    let card = pill::Card::Meeting(view);
    if show_card_as(app, card, false, false, None, may, |_| {}) != CardFate::Shown {
        return false;
    }
    if !joins.is_empty() {
        crate::tasks::alert_left(app, &joins, hyperme_core::alerts::State::Answered);
    }
    true
}

/// Whether "Transcribe?" with this serial is on the panel.
pub(crate) fn meeting_card_shows(app: &AppHandle, serial: u64) -> bool {
    pill::shows_meeting(lock(app).card.card(), serial)
}

/// Takes it away, if it is still that one.
pub(crate) fn close_meeting_card(app: &AppHandle, serial: u64) {
    wait_out_a_double_click(app);
    settle_when(app, |shared| {
        pill::shows_meeting(shared.card.card(), serial)
    });
}

/// What became of a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardFate {
    Shown,
    /// It rose on its own while the sheet was open: held until the sheet closes (R-53).
    Held,
    Refused,
}

/// A card that rose on its own waits as its mark (R-31, R-53).
fn own_marked(app: &AppHandle, own: &pill::OwnCard) {
    match own.missed {
        Some(kind) => crate::waiting_mark::missed(app, &own.key, kind),
        // Its item already waits elsewhere (a connector's OK): the mark reads it.
        None => crate::waiting_mark::refresh(app),
    }
}

/// A card that rose on its own left without an answer (its time ran out, or something took its
/// place) or could not show: its mark. An alert's moments are still open, and wait (spec 1291).
fn own_left(app: &AppHandle, own: Option<&pill::OwnCard>) {
    if let Some(own) = own.filter(|own| !own.is_alert()) {
        own_marked(app, own);
    }
}

/// The owner answered the card on screen: if it rose on its own, it no longer waits.
/// `serial`: a key's card, which must still be on screen (#545); `None` for a click from the
/// page. Returns whether the answer may act.
fn own_answered(app: &AppHandle, serial: Option<u64>) -> bool {
    let own = {
        let mut shared = lock(app);
        if !shared.card.answers(serial) {
            return false;
        }
        // A click meant for what was there a moment ago does not answer it unread.
        if shared.own.as_ref().is_some_and(pill::OwnCard::is_stopped)
            && let Some((_, Some(at))) = shared.stopped.first()
            && at.elapsed() < pill::DOUBLE_CLICK
        {
            return false;
        }
        match alert_up(&shared).cloned() {
            // Written down while it is still on screen, so it cannot rise again in between.
            Some(up) => Err(up),
            None => {
                let own = shared.own.take();
                if own.as_ref().is_some_and(pill::OwnCard::is_stopped) {
                    // The next one still waits.
                    let shared = &mut *shared;
                    let on = shared.card.card();
                    shared.stopped.retain(|(card, _)| Some(card) != on);
                    shared.card_touched = Instant::now();
                }
                Ok(own)
            }
        }
    };
    let own = match own {
        Ok(own) => own,
        Err(up) => {
            crate::tasks::alert_left(app, &up.keys, hyperme_core::alerts::State::Answered);
            let mut shared = lock(app);
            // The user is there: what comes back in its place has its 2 minutes again (R-6).
            shared.card_touched = Instant::now();
            shared.own.take_if(|own| own.alert.as_ref() == Some(&up))
        }
    };
    // The alert has no mark of its own; the morning card has, beside its to-dos' (R-12).
    if let Some(own) = own.filter(|own| !own.is_alert()) {
        crate::waiting_mark::answered(app, &own.key);
    }
    true
}

/// The sheet closed with nothing in its place (R-53): the newest held card that still applies
/// rises (`pill::held_rises`); the others stay as their marks. Call it last, after the panel's
/// own work, so nothing hides the card it shows (review of PR 535).
fn rise_held(app: &AppHandle) {
    // What waits for the pause stays: its end asks again (specs/1291-alerts, R-61).
    let paused = crate::tasks::alerts_paused(app);
    let held = pill::take_held(&mut lock(app).held, paused);
    if held.is_empty() {
        return;
    }
    let rises = pill::held_rises(held, crate::waiting_mark::is_missed, |server| {
        crate::tasks::needs_ok_now(app)
            .iter()
            .any(|w| format!("{}:{}", w.account, w.server) == server)
    });
    if let Some((card, own)) = rises {
        rise_on_its_own(app, card, own);
    }
}

/// Held cards rise ([`rise_held`]) only on a free panel: empty or at rest, with no dictation, which
/// would refuse them (#1583), and no Draft parked (spec 577 R-8f), so one never covers the card
/// that parked a Draft and none is lost while it waits.
pub(crate) fn rise_held_when_free(app: &AppHandle) {
    let free = {
        let shared = lock(app);
        let kind = shared.view.as_ref().map(|v| v.kind);
        !shared.busy && pill::held_may_rise(kind, draft_parked(&shared))
    };
    if free {
        rise_held(app);
    }
}

/// A card of the question in progress (spec 271, R-1, R-6): its answer or the day card. It shows
/// during the dictation that asked, and the engine's closing pill does not replace it.
pub fn show_question_card(app: &AppHandle, card: pill::Card, update: bool) {
    show_card_as(app, card, update, true, None, |_| true, |_| {});
}

impl crate::chats::PanelNow for Shared {
    fn card(&self) -> Option<&pill::Card> {
        self.card.card()
    }
    fn generation(&self) -> u64 {
        self.generation
    }
}

/// The panel's state an answer card's stream reads: [`crate::chats::PanelNow`], and whether the
/// card on screen is the one a key's `serial` names (#545).
trait AnswerNow: crate::chats::PanelNow {
    fn answers(&self, serial: Option<u64>) -> bool;
}

impl AnswerNow for Shared {
    fn answers(&self, serial: Option<u64>) -> bool {
        self.card.answers(serial)
    }
}

/// What an answer card's stream reaches of the panel (#707): [`show_card_as`] and
/// [`settle_when`] with what they are given, and the panel's state under its lock. The app's is
/// below; the answer panel is built over any, so a test holds what it passes (#814 item 8).
trait CardPanel {
    type Now: AnswerNow;
    fn show(
        &self,
        card: pill::Card,
        update: bool,
        question: bool,
        own: Option<pill::OwnCard>,
        may: impl FnOnce(&Self::Now) -> bool,
        shown: impl FnOnce(u64),
    ) -> CardFate;
    fn settle_when(&self, may: impl FnOnce(&Self::Now) -> bool);
    fn now<T>(&self, read: impl FnOnce(&Self::Now) -> T) -> T;
}

impl CardPanel for AppHandle {
    type Now = Shared;
    fn show(
        &self,
        card: pill::Card,
        update: bool,
        question: bool,
        own: Option<pill::OwnCard>,
        may: impl FnOnce(&Shared) -> bool,
        shown: impl FnOnce(u64),
    ) -> CardFate {
        show_card_as(self, card, update, question, own, may, shown)
    }
    fn settle_when(&self, may: impl FnOnce(&Shared) -> bool) {
        settle_when(self, may);
    }
    fn now<T>(&self, read: impl FnOnce(&Shared) -> T) -> T {
        read(&lock(self))
    }
}

/// The app's panel for an answer card's stream (#707): each call is one show or close, under the
/// panel's lock, with the gate `chats` gives it. Nothing is decided here.
impl<P: CardPanel> crate::chats::AnswerPanel for P {
    fn show_new(
        &self,
        card: pill::Card,
        serial: Option<u64>,
        shown: &mut dyn FnMut(pill::CardAt),
    ) -> bool {
        self.show(
            card,
            false,
            true,
            None,
            |s| s.answers(serial),
            |generation| shown(pill::CardAt::at(generation)),
        ) == CardFate::Shown
    }

    fn show_update(
        &self,
        card: pill::Card,
        may: &mut dyn FnMut(&dyn crate::chats::PanelNow) -> bool,
        shown: &mut dyn FnMut(pill::CardAt),
    ) -> bool {
        self.show(
            card,
            true,
            true,
            None,
            |s| may(s),
            |generation| shown(pill::CardAt::at(generation)),
        ) == CardFate::Shown
    }

    fn close_when(&self, may: &mut dyn FnMut(&dyn crate::chats::PanelNow) -> bool) {
        self.settle_when(|s| may(s));
    }

    fn card_at(&self, serial: Option<u64>) -> Option<(pill::Card, pill::CardAt)> {
        use crate::chats::PanelNow as _;
        self.now(|s| {
            s.card()
                .filter(|_| s.answers(serial))
                .map(|card| (card.clone(), pill::CardAt::at(s.generation())))
        })
    }
}

/// Shows a card. `own`: it rose on its own (spec 391, R-30), so while the sheet is open it is
/// held instead (R-53), and once shown it is the card that leaves a mark if not answered.
/// `may`: shown only when it holds for what is on the panel, checked under the lock that shows
/// it, as for `show_when` (#582). `shown`: run under that lock once the card is on the panel
/// (#596), with the panel's generation the card took (#707); it must not take that lock.
fn show_card_as(
    app: &AppHandle,
    card: pill::Card,
    update: bool,
    question: bool,
    own: Option<pill::OwnCard>,
    may: impl FnOnce(&Shared) -> bool,
    shown: impl FnOnce(u64),
) -> CardFate {
    let stopped = own.as_ref().is_some_and(pill::OwnCard::is_stopped);
    // Spec 1291 R-61: what rises on its own waits for the pause of the alerts.
    let paused = crate::tasks::alerts_paused(app);
    let waits = paused && own.as_ref().is_some_and(pill::OwnCard::waits_for_the_pause);
    let generation = {
        let mut shared = lock(app);
        if !may(&shared) {
            return CardFate::Refused;
        }
        let is_alert = own.as_ref().is_some_and(pill::OwnCard::is_alert);
        // What it takes the place of comes back after it.
        let borrows = is_alert || stopped;
        // A command's step is armed a moment before its card shows: an alert would end it. The step
        // of a Draft on screen is parked with it below (spec 1291 R-6).
        let armed = shared.command.current();
        if borrows && armed.is_some_and(|s| !pill::shows_command(shared.card.card(), s)) {
            return CardFate::Refused;
        }
        // Spec 577 R-8f: held also while a Draft shows or is parked. Not an alert, which waits as
        // its open moments: what it may pass is decided before (spec 1291 R-6), in `may`.
        let holds = pill::holds_rising(
            shared.view.as_ref().map(|v| v.kind),
            shared.card.card(),
            draft_parked(&shared),
        );
        // Spec 1291 R-12: the morning card waits for an alert that names a meeting.
        let meeting = matches!(card, pill::Card::Morning(_))
            && (shared.own.as_ref()).is_some_and(pill::OwnCard::names_a_meeting);
        let holds = holds || meeting || waits;
        if let Some(own) = own.as_ref().filter(|_| holds && !borrows && !update) {
            shared.held.push((card, own.clone()));
            return CardFate::Held;
        }
        // A sync filled in a morning card that is held: the held one rises with it (R-18).
        if update
            && !is_alert
            && let Some(held) = shared
                .held
                .iter_mut()
                .find(|(c, _)| std::mem::discriminant(c) == std::mem::discriminant(&card))
        {
            held.0 = card;
            if let Some(own) = &own {
                held.1.redrawn(own);
            }
            return CardFate::Refused;
        }
        // An update replaces only a card of the same kind still on screen: a morning card a
        // sync filled in (R-18), or an answer as it streams (spec 271, R-1).
        let same_on_screen = shared
            .card
            .card()
            .is_some_and(|on| std::mem::discriminant(on) == std::mem::discriminant(&card));
        // A dictation in progress is never interrupted, except by its own question's card.
        if !pill::card_may_show(update, same_on_screen, shared.busy, question) {
            return CardFate::Refused;
        }
        // An update of a command card (the similar issues, spec 382 R-29) reaches only the card
        // that asked for it, while it still holds its step.
        #[cfg(target_os = "macos")]
        if update
            && let pill::Card::Command(view) = &card
            && !may_update(&shared, view)
        {
            return CardFate::Refused;
        }
        // A new card in the place of one that rose on its own and was not answered (R-31).
        let replaced_own = if update {
            if is_alert {
                shared.own = own;
            } else if let (Some(on), Some(own)) = (&mut shared.own, &own) {
                on.redrawn(own);
            }
            None
        } else {
            std::mem::replace(&mut shared.own, own)
        };
        if !update {
            shared.question_card = question;
            if let Some((_, seen)) = shared.stopped.first_mut().filter(|_| stopped) {
                *seen = Some(Instant::now());
            }
            let text = !is_alert && shared.gave_way.take_if(|text| *text == card).is_some();
            let draft = matches!(&card, pill::Card::Command(view)
                if shared.restoring.as_ref().is_some_and(|(serial, _)| *serial == view.serial));
            if !is_alert && !text && !draft {
                shared.card_touched = Instant::now();
            }
            // An edit's text gives its place to the alert, and is back whole after it (spec 1291
            // R-6): kept until the show that brings it back, so nothing in between loses it.
            if borrows && shared.card.card().is_some_and(pill::Card::is_text) {
                shared.gave_way = shared.card.card().cloned();
            }
            // So does the morning card, and waits as any that rises on its own (R-12).
            if borrows
                && let Some(own) = &replaced_own
                && let Some(card @ pill::Card::Morning(_)) = shared.card.card().cloned()
            {
                let own = pill::OwnCard {
                    back: true,
                    ..own.clone()
                };
                shared.held.push((card, own));
            }
            shared.came_back = text || shared.own.as_ref().is_some_and(|own| own.back);
        }
        shared.generation += 1;
        let had_key = panel_may_become_key();
        let sheet_ended = set_view(
            &mut shared,
            Some(View {
                kind: "card",
                label: String::new(),
                hide_after_ms: None,
                retry: false,
                undo: None,
            }),
        );
        // A card in the sheet's place (a command from the ask box): what was held while the
        // sheet was open has left its mark already and does not rise later (review of PR 535), but
        // for what waits for the pause (spec 1291 R-61).
        if sheet_ended {
            pill::take_held(&mut shared.held, paused);
        }
        // Issue 561: an answer card a dictation left on screen, replaced now by another card.
        let answer_gone = if update {
            None
        } else {
            pill::answer_replaced(shared.card.card(), &card)
        };
        // Another kind of card in a command card's place: the command's step goes with its card
        // (review of PR 355), so its timer can never hide the new one. A Draft is parked instead
        // (issue 561, Q-3; spec 577 R-8), read before the card is replaced.
        let dropped = if matches!(card, pill::Card::Command(_)) {
            None
        } else {
            let called = pill::parks_quietly(&card);
            take_step(app, &mut shared, Some(called))
        };
        let anew = update
            && shared.card.keys().holding()
            && pill::answer_keys_change(shared.card.card(), &card);
        shared.card.show(card.clone(), update && !anew);
        // Spec 507 R-27: its keys wait from the moment it is there, each time it comes.
        if let Some(ask) = pill::ask_on(Some(&card)) {
            let now = std::time::Instant::now();
            shared.draft_writes.ask_shows(ask.id, now);
        }
        shown(shared.generation);
        // Spec 271, R-23: an answer still streaming for the answer card this one replaced stops
        // under this lock, so it can never stop an answer whose card shows after it (#596).
        if let Some((_, true)) = answer_gone {
            crate::chats::replace_card_answer();
        }
        let keyboard_back = had_key && !panel_may_become_key();
        // Spec 1291 R-9, R-12: an alert, and a morning card with to-dos that wait, go when each
        // had its time.
        let timed = alert_up(&shared).is_some();
        (
            shared.generation,
            dropped,
            sheet_ended,
            keyboard_back,
            replaced_own,
            answer_gone,
            timed,
            anew,
        )
    };
    let (generation, dropped, sheet_ended, keyboard_back, replaced_own, answer_gone, timed, anew) =
        generation;
    // Spec 271, R-20: with Keep chats off its thread goes with the card (its stream stopped
    // above).
    if let Some((thread, _)) = answer_gone {
        card_thread_gone(app, thread);
    }
    own_left(app, replaced_own.as_ref());
    // Spec 1049 R-11: a Draft in the native panel's place opens at the panel's frame, and the
    // panel leaves once the Draft is drawn; any other card shows after the panel went (R-14b).
    let mut draft_from = None;
    if sheet_ended {
        if card.sheet_frame() {
            draft_from = crate::quick_panel::mac::close_for_draft(app, generation);
        }
        if draft_from.is_none() {
            crate::quick_panel::mac::close(app, generation, true);
        }
        crate::native_bubble::mac::sync_sheet(app);
    } else {
        crate::quick_panel::mac::make_way(app);
    }
    // A command card from the ask box (R-53) took the sheet's place, or a draft's card changed
    // under its Edit form: the keyboard goes back.
    if keyboard_back {
        give_keyboard_back(app);
    }
    if let Some(step) = dropped {
        crate::voice_commands::dropped(app, step);
    }
    // Checked again just before it is painted (review of PR 437): ↵ may have taken the step,
    // and shown "Creating…", since the check above.
    #[cfg(target_os = "macos")]
    if update
        && let pill::Card::Command(view) = &card
        && !may_update(&lock(app), view)
    {
        return CardFate::Refused;
    }
    // Painted only if no later show has painted yet, in the order the shows took the lock
    // (#707): a show that lost the race to the page paints nothing, the later one being there.
    let frame = draft_from
        .and_then(|panel| {
            let hyper = screen(app).and_then(|(place, _)| place);
            crate::quick_panel::draft_frame(&panel, hyper.map(|place| place.cell()))
        })
        .or_else(|| card_frame_for(app, &card));
    #[cfg(feature = "rig")]
    if let Some(f) = frame.filter(|_| sheet_ended && card.sheet_frame()) {
        crate::rig::note_panel(crate::rig::PanelNote::Draft {
            x: f.x,
            y: f.y,
            w: f.width,
            h: f.height,
        });
    }
    paint_in_order(generation, || {
        if let Some(frame) = frame {
            set_card_frame(app, frame);
        }
        let _ = events::Card(card.clone()).emit_to(app, PILL);
    });
    if !update || anew {
        hold_card_keys(app);
    }
    sync_panel(app);
    shadow(app, pill::wants_shadow("card"));
    // An edit's card (spec 151), a draft's Edit form (spec 381) and a Draft in the sheet's frame
    // (spec 577 R-8) stay until the user answers them.
    // So does the notice that a recording stopped (spec 1293).
    if timed || stopped || !card.lingers() {
        return CardFate::Shown;
    }
    let app = app.clone();
    let linger = card.linger_ms();
    tauri::async_runtime::spawn(async move {
        // Issue 561: a dictation leaves the card on screen, and its linger waits for it, starting
        // again once it is over, so the card never goes in the middle of it.
        let full = Duration::from_millis(linger);
        let (mut wait, mut waited) = (full, false);
        loop {
            tokio::time::sleep(wait).await;
            let (current, busy) = {
                let shared = lock(&app);
                (shared.generation == generation, shared.busy)
            };
            if !current {
                return;
            }
            match (busy, waited) {
                (true, _) => (wait, waited) = (BUSY_POLL, true),
                (false, true) => (wait, waited) = (full, false),
                (false, false) => {
                    settle(&app);
                    return;
                }
            }
        }
    });
    CardFate::Shown
}

/// Whether an update of a command card may be drawn: its card still holds its step, or is a deep
/// draft's running card (spec 507 R-19), which holds none.
#[cfg(target_os = "macos")]
fn may_update(shared: &Shared, view: &pill::CommandView) -> bool {
    let deep = Some(pill::Working::Deep);
    shared.command.current() == Some(view.serial)
        || (view.working == deep
            && matches!(
                shared.card.card(),
                Some(pill::Card::Command(on)) if on.working == deep && on.serial == view.serial
            ))
}

/// How often a card's linger looks whether the dictation it waits for is over (issue 561).
const BUSY_POLL: Duration = Duration::from_millis(250);

/// The card holds its keys when it rises, unless the user is typing, secure input is on, or the
/// tap cannot be made; the page shows which (card keys, owner, 29 November 2026). The keys are
/// the card's on screen when the tap is made, read under that lock (#581), never a copy's.
fn hold_card_keys(app: &AppHandle) {
    hold_card_keys_if(app, |_| true);
}

/// [`hold_card_keys`] when `may` holds, checked under the lock that takes them. Whether the page
/// was told of the card's keys.
fn hold_card_keys_if(app: &AppHandle, may: impl FnOnce(&Shared) -> bool) -> bool {
    // Spec 1291: an alert that takes clicks only (R-13), a card back after an alert (R-6).
    let clicks = {
        let shared = lock(app);
        shared.came_back || alert_up(&shared).is_some_and(|up| up.clicks)
    };
    if clicks {
        let _ = events::CardKeys("click".to_owned()).emit_to(app, PILL);
        return true;
    }
    use hyperme_platform::card_keys::{
        self,
        macos::{input_is_ascii, secure_input_on},
    };
    let keys_of = |card: &pill::Card| {
        // The gate's copy holds no keys: they would be taken from the owner's own copy.
        #[cfg(feature = "gate391")]
        if crate::gate391::on() {
            return Vec::new();
        }
        // Spec 577 R-10, R-12a: a draft panel state's key window is read now.
        card.keys(unix_ms())
    };
    let handle = app.clone();
    // Each event carries its card's serial: one from a card that was replaced is ignored.
    let sink = |serial| -> card_keys::Sink {
        Arc::new(move |event| {
            // On the tap's thread: hand it over and return at once.
            let app = handle.clone();
            tauri::async_runtime::spawn(async move { card_key_event(&app, serial, event) });
        })
    };
    let state = {
        let mut shared = lock(app);
        if !may(&shared) {
            return false;
        }
        // Spec 922 AC-24: a change of the agent's, when the next Enter may be meant for another app. Read
        // under the lock that takes the keys, so they are never taken for a card that came in between.
        if typed_since(&shared) {
            shared.card.keys().let_go();
            drop(shared);
            let _ = events::CardKeys("click".to_owned()).emit_to(app, PILL);
            return true;
        }
        // Spec 577 R-10, R-12a: a draft panel state's 60 s starts when it first holds keys.
        let now = unix_ms();
        let started = match shared.card.card() {
            Some(pill::Card::Command(view))
                if view.keys_until.is_none()
                    && !keys_of(&pill::Card::Command(view.clone())).is_empty() =>
            {
                let mut view = view.clone();
                pill::start_key_window(&mut view, now);
                view.keys_until.is_some().then_some(view)
            }
            _ => None,
        };
        if let Some(view) = started {
            shared.card.show(pill::Card::Command(view), true);
        }
        let by_hand = (shared.card.card()).is_some_and(|card| card.by_hand(alert_up(&shared)));
        let state = shared.card.hold_keys(
            keys_of,
            |_| by_hand,
            // An input method composing counts as typing: click to confirm. So does not knowing
            // whether the user types.
            || card_keys::typing_now() || crate::global_keys::deaf() || !input_is_ascii(),
            secure_input_on,
            sink,
        );
        if let Some(timer) = shared.key_window.take() {
            timer.abort();
        }
        // Spec 577 R-12a, R-21: at the window's end the card's keys go, so the tap lets go then
        // and not at the next key press. Read on the wall clock, as `Card::keys` is, a second at
        // a time, since a sleeping Mac stops the timer's clock. One timer, dropped with its card,
        // and it never touches another card's keys.
        if let Some(pill::Card::Command(view)) = shared.card.card()
            && state.is_some()
            && pill::window_left(view.keys_until, now).is_some()
        {
            let (handle, serial) = (app.clone(), view.serial);
            shared.key_window = Some(tauri::async_runtime::spawn(async move {
                loop {
                    let left = match lock(&handle).card.card() {
                        Some(pill::Card::Command(view)) if view.serial == serial => {
                            pill::window_left(view.keys_until, unix_ms())
                        }
                        _ => return,
                    };
                    match left {
                        Some(ms) => tokio::time::sleep(Duration::from_millis(ms.min(1_000))).await,
                        None => break,
                    }
                }
                let released = {
                    let mut shared = lock(&handle);
                    let mine = matches!(
                        shared.card.card(),
                        Some(pill::Card::Command(view)) if view.serial == serial
                    );
                    if mine {
                        shared.card.keys().let_go();
                    }
                    mine
                };
                if released {
                    let _ = events::CardKeys("click".to_owned()).emit_to(&handle, PILL);
                }
            }));
        }
        state
    };
    if let Some(state) = state {
        let _ = events::CardKeys(keys_state_name(state).to_owned()).emit_to(app, PILL);
    }
    state.is_some()
}

/// The keys pressed and the dictations begun so far.
fn since_now(shared: &Shared) -> crate::agent::Since {
    crate::agent::Since {
        keys: hyperme_platform::card_keys::key_downs(),
        dictations: shared.dictations,
    }
}

/// `since`, its keys unknown when macOS does not let HyperMe hear them, which `allowed` asks of it. Asked
/// only for the agent, never as a dictation ends.
fn if_heard(since: crate::agent::Since, allowed: impl FnOnce() -> bool) -> crate::agent::Since {
    #[cfg(feature = "rig")]
    if crate::rig::hears_keys() {
        return since;
    }
    crate::agent::Since {
        keys: since.keys.filter(|_| allowed()),
        ..since
    }
}

/// Hyper was asked something just now, not by voice: its Enter or its button is the last one counted.
pub fn asked_now(app: &AppHandle) {
    let mut shared = lock(app);
    let now = since_now(&shared);
    shared.asked.note(false, now);
}

/// The counts of the last request, `aloud` (a dictation's) or not (see [`asked_now`]), for the agent to
/// take as it starts.
pub fn asked(app: &AppHandle, aloud: bool) -> crate::agent::Since {
    let since = lock(app).asked.of(aloud);
    if_heard(since, input_monitoring)
}

/// The step of the command card on screen, if it holds one.
fn step_on_screen(shared: &Shared) -> Option<&crate::voice_commands::Step> {
    let serial = shared.command.current()?;
    pill::shows_command(shared.card.card(), serial)
        .then(|| shared.command.step())
        .flatten()
}

/// The card on screen is a change of the agent's, and a key went down or a dictation began since it was
/// asked for, or may have, when HyperMe cannot hear the keys (spec 922, AC-24).
fn typed_since(shared: &Shared) -> bool {
    let latest = || if_heard(since_now(shared), input_monitoring);
    step_on_screen(shared)
        .and_then(crate::voice_commands::Step::prepared)
        .is_some_and(|prepared| !prepared.since.nothing_until(latest()))
}

/// The agent's chat whose change waits on the card on screen: a request to the agent goes on there, as
/// it does from its answer's card (spec 922, slice 7, decision 10).
pub fn prepared_thread(app: &AppHandle) -> Option<i64> {
    let shared = lock(app);
    step_on_screen(&shared)
        .and_then(crate::voice_commands::Step::prepared)
        .map(|prepared| prepared.thread)
}

/// Now, in Unix ms: a draft panel state's key window is read against it (spec 577 R-10, R-12a),
/// and the quick panel's ages and re-reads (spec 1049 AC-7).
pub(crate) fn unix_ms() -> u64 {
    #[cfg(feature = "rig")]
    let ahead = RIG_CLOCK_AHEAD.load(Ordering::Relaxed);
    #[cfg(not(feature = "rig"))]
    let ahead = 0;
    let now = hyperme_core::scheduler::Clock::now(&crate::tasks::AppClock);
    ((now.unix_timestamp_nanos() / 1_000_000) as u64).saturating_add(ahead)
}

/// #1142: how far a rig run's wall clock ([`unix_ms`]) is set ahead (`POST /rig/clock-ahead/<ms>`),
/// as a Mac that slept sees it on waking: the timers' own clock does not move.
#[cfg(feature = "rig")]
pub(crate) static RIG_CLOCK_AHEAD: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// A key the card took, or the keys let go or lost.
fn card_key_event(app: &AppHandle, serial: u64, event: hyperme_platform::card_keys::CardEvent) {
    use hyperme_platform::card_keys::{CardEvent, CardKey};
    // A click on the card itself is the page's to answer.
    let elsewhere = event == CardEvent::Key(CardKey::Click) && pointer_on_pill(app).is_none();
    // One read under one lock, let go before anything is called, since each call locks again (a
    // held guard froze the app, live check of PR 470): whether the key's card is still the one
    // on screen, what the key does on it, and its command's serial. A key for a card replaced
    // in between never acts on the new one.
    let (answer, command, stray) = {
        let mut shared = lock(app);
        if !shared.card.is_current(serial) {
            // From a card that is gone or was replaced; with no card at all, let go
            // (second review of PR 334).
            if shared.card.card().is_none() {
                shared.card.keys().let_go();
            }
            return;
        }
        match &event {
            // Spec 1291 R-24: a click elsewhere closes the choices of Later, and the keys go with
            // them, as after any other key.
            CardEvent::Key(CardKey::Click) => {
                let closes = elsewhere && close_choices(&mut shared);
                if closes {
                    shared.card.keys().let_go();
                }
                (None, None, closes)
            }
            CardEvent::Key(key) => {
                shared.card_touched = Instant::now();
                let now = unix_ms();
                let card = shared.card.card();
                let answer = card.and_then(|card| card.answer(*key, now));
                // Of the card the key came from, as a click carries it: a newer command may be armed
                // already, its card not drawn yet, and this key says nothing about it.
                let command = card.and_then(pill::command_serial);
                // Spec 577 R-12a: a key after the card's key window (a Mac that slept through
                // its timer) lets the tap go at once, so the next one reaches the app in front.
                let stray = answer.is_none() && card.is_some_and(|card| card.keys(now).is_empty());
                if stray {
                    shared.card.keys().let_go();
                }
                (answer, command, stray)
            }
            CardEvent::Released | CardEvent::Lost => {
                shared.card.keys().let_go();
                close_choices(&mut shared);
                (None, None, false)
            }
        }
    };
    let state = match event {
        CardEvent::Key(_) => {
            match answer {
                // Each answer checks again, under its own lock, that `serial`'s card is still the
                // one on screen: one shown since the read above is never touched (#545).
                Some(pill::CardAnswer::OpenToday) => open_today(app, Some(serial)),
                // Spec 151, R-19a: Copy puts the edited text on the clipboard, as the click does.
                Some(pill::CardAnswer::Copy | pill::CardAnswer::Action) => {
                    act_on_card(app, Some(serial))
                }
                Some(pill::CardAnswer::Dismiss) => {
                    let _ = dismiss_card(app, Some(serial));
                }
                // Spec 271, R-3: ↵ copies, ⌘↵ pastes, ⌘O opens Chat.
                Some(pill::CardAnswer::CopyAnswer) => {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::chats::copy_answer(app, Some(serial)).await;
                    });
                }
                Some(pill::CardAnswer::PasteAnswer) => {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::chats::paste_answer(app, Some(serial)).await;
                    });
                }
                Some(pill::CardAnswer::OpenChat) => crate::chats::open_answer(app, Some(serial)),
                // Spec 271, R-3 (review of PR 338): ⌘R asks again.
                Some(pill::CardAnswer::Regenerate) => {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::chats::regenerate_answer(app, Some(serial)).await;
                    });
                }
                // The key came from the card on screen (checked in the read above), so it answers
                // with that card's command serial.
                Some(pill::CardAnswer::CommandMain) => {
                    if let Some(serial) = command {
                        card_command_main(app.clone(), serial);
                    }
                }
                Some(pill::CardAnswer::CommandSecond) => {
                    if let Some(serial) = command {
                        card_command_second(app.clone(), serial);
                    }
                }
                Some(pill::CardAnswer::CommandThird) => {
                    if let Some(serial) = command {
                        card_command_third(app.clone(), serial);
                    }
                }
                Some(pill::CardAnswer::Pick(n)) => {
                    if let Some(serial) = command {
                        pick_command(app, serial, n);
                    }
                }
                Some(pill::CardAnswer::CommandMore) => {
                    if let Some(serial) = command {
                        card_command_more(app.clone(), serial);
                    }
                }
                // Spec 1293, R-3: the answer names the card it was read from.
                Some(pill::CardAnswer::Transcribe(meeting)) => {
                    let app = app.clone();
                    tauri::async_runtime::spawn(crate::meetings::ask::transcribe_by_key(
                        app, meeting,
                    ));
                }
                Some(pill::CardAnswer::MeetingLanguage(meeting)) => {
                    let app = app.clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        crate::meetings::ask::change_language(&app, meeting);
                    });
                }
                Some(pill::CardAnswer::Later) => later_choices(app, Some(serial), None, true),
                Some(pill::CardAnswer::LaterBack) => later_choices(app, Some(serial), None, false),
                Some(pill::CardAnswer::PutOff(n)) => put_off_alert(app, Some(serial), None, n),
                Some(pill::CardAnswer::AskEsc(id)) => {
                    deep_ask_press(app.clone(), id, crate::deep_draft::AskPress::Esc);
                }
                None if stray => {
                    let _ = events::CardKeys("click".to_owned()).emit_to(app, PILL);
                }
                None => {}
            }
            return;
        }
        CardEvent::Released => "click",
        CardEvent::Lost => "unavailable",
    };
    let _ = events::CardKeys(state.to_owned()).emit_to(app, PILL);
}

/// The thread of the answer card a question would continue, without taking it (spec 381 R-23):
/// the router asks whether a follow-up is in a mail thread.
pub fn shown_answer_thread(app: &AppHandle) -> Option<i64> {
    let shared = lock(app);
    match shared.card.card() {
        Some(pill::Card::Answer(view)) => Some(view.thread),
        _ => shared.follow_up,
    }
}

/// The thread a question continues (spec 271, R-5): the answer card on screen, or the one the
/// dictation that asked it replaced. Taken once.
pub fn open_answer_thread(app: &AppHandle) -> Option<i64> {
    let mut shared = lock(app);
    match shared.card.card() {
        Some(pill::Card::Answer(view)) => Some(view.thread),
        _ => shared.follow_up.take(),
    }
}

/// Where a pill state of `size` goes ([`pill::frame_beside`]).
fn card_origin(app: &AppHandle, size: (f64, f64)) -> (f64, f64) {
    screen(app).map_or((0.0, 0.0), |(place, area)| {
        let frame = pill::frame_beside(place, area, size);
        (frame.x, frame.y)
    })
}

/// The native bubble's place and its screen's area while it shows; without it, no place and the
/// main screen's area.
pub(crate) fn screen(
    app: &AppHandle,
) -> Option<(
    Option<hyperme_core::geometry::Place>,
    hyperme_core::geometry::Rect,
)> {
    if let Some(spot) = crate::native_bubble::mac::spot() {
        return Some((Some(spot.place), spot.area));
    }
    primary_work_area(app).map(|a| {
        (
            None,
            hyperme_core::geometry::Rect {
                x: a.x,
                y: a.y,
                width: a.width,
                height: a.height,
            },
        )
    })
}

/// What the pill's panel covers now, for the red sign of a meeting to stay clear of (spec 1293,
/// R-7). Main thread.
pub(crate) fn covered(app: &AppHandle) -> Option<hyperme_core::geometry::Rect> {
    let (place, area) = screen(app)?;
    let card = lock(app).card.card().cloned();
    match card {
        Some(card) => Some(pill::card_frame(&card, place, area)),
        None if sheet_showing() => Some(crate::sheet_panel::frame_for(place, area)),
        // With no Hyper on the screen the pill draws the dictation in its place.
        None if place.is_none() => Some(pill::frame_beside(None, area, geometry::PILL_SIZE)),
        None => None,
    }
}

/// Sizes and places the panel for `card` (spec 577 R-1, R-4, R-17): a draft panel state at the
/// sheet's frame, any other card at its size beside the bubble ([`pill::card_frame`]).
fn place_card(app: &AppHandle, card: &pill::Card) {
    if let Some(frame) = card_frame_for(app, card) {
        set_card_frame(app, frame);
    }
}

/// Where `card` goes on screen. It asks the main thread for the screens, so it never runs under
/// a lock the main thread may wait on.
fn card_frame_for(app: &AppHandle, card: &pill::Card) -> Option<hyperme_core::geometry::Rect> {
    let (place, area) = screen(app)?;
    Some(pill::card_frame(card, place, area))
}

/// Sizes and places the pill's window: setters only, which never wait for the main thread.
fn set_card_frame(app: &AppHandle, frame: hyperme_core::geometry::Rect) {
    if let Some(window) = app.get_webview_window(PILL) {
        let _ = window.set_size(Size::Logical(LogicalSize::new(frame.width, frame.height)));
        let _ = window.set_position(Position::Logical(LogicalPosition::new(frame.x, frame.y)));
    }
}

/// An answer card of `thread` has gone (spec 271, R-20): with Keep chats off its thread may go
/// with it, as `chats::card_thread_gone` decides (#707).
fn card_thread_gone(app: &AppHandle, thread: i64) {
    let on_screen = match lock(app).card.card() {
        Some(pill::Card::Answer(view)) => Some(view.thread),
        _ => None,
    };
    let _ = with_history_mut(app, |h| {
        crate::chats::card_thread_gone(h, thread, on_screen)
    });
    crate::mail_summary::prune(app);
}

/// The generation of the last card painted to the page (#707), for [`pill::paint_in_order`].
static PAINTED: Mutex<u64> = Mutex::new(0);

/// Paints a show or a hide of the panel taken at `generation`, under the one gate they share
/// ([`pill::paint_in_order`], #707): never after a later one has painted. Returns whether it
/// painted.
fn paint_in_order(generation: u64, paint: impl FnOnce()) -> bool {
    pill::paint_in_order(&PAINTED, generation, paint)
}

/// The hide of the panel taken at `generation`: the page stops drawing the voice, so nothing runs
/// while the pill is hidden, unless a card shown after it has painted already (#707, #814 item 7).
fn paint_hidden<R: tauri::Runtime>(app: &AppHandle<R>, generation: u64) {
    paint_in_order(generation, || {
        let _ = events::PillHidden.emit_to(app, PILL);
    });
}

/// The main screen's usable area in logical points, if it is known.
fn primary_work_area(app: &AppHandle) -> Option<geometry::Rect> {
    let monitor = app.primary_monitor().ok()??;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    Some(geometry::Rect {
        x: f64::from(area.position.x) / scale,
        y: f64::from(area.position.y) / scale,
        width: f64::from(area.size.width) / scale,
        height: f64::from(area.size.height) / scale,
    })
}

/// Screen height kept clear of a card: the dot and the gap under it, and a margin above.
const CARD_SCREEN_MARGIN: f64 = 96.0;

/// How tall a card from the dot may be, in points, so the morning card shows as many rows as
/// fit (spec 381 R-7): the room beside the bubble on its own screen, where [`card_origin`]
/// places the card (review of PR 451); without the bubble, the main screen's visible height
/// less the dot's room. `None` when no screen is known; the card then lists every row it may.
pub fn card_room(app: &AppHandle) -> Option<f64> {
    if let Some(spot) = crate::native_bubble::mac::spot() {
        return Some(crate::native_bubble::card_room(spot));
    }
    let monitor = app.primary_monitor().ok().flatten()?;
    let height = f64::from(monitor.work_area().size.height) / monitor.scale_factor();
    Some(height - CARD_SCREEN_MARGIN)
}

/// The card on screen, for the page once it has loaded (a card sent at launch can come before
/// its listeners).
#[tauri::command]
#[specta::specta]
pub fn pill_card(app: AppHandle) -> Option<pill::Card> {
    lock(&app).card.card().cloned()
}

/// "Open Today" on the card: Home at Today, and the card goes back into the dot (R-19).
#[tauri::command]
#[specta::specta]
pub fn card_open_today(app: AppHandle) {
    open_today(&app, None);
}

/// "Open Today" from the card `serial` (a key), or from the one on screen (`None`, a click).
fn open_today(app: &AppHandle, serial: Option<u64>) {
    if !own_answered(app, serial) {
        return;
    }
    settle_for(app, serial);
    crate::home::open(app, "today");
}

/// Reply on a mail of the morning card (spec 381 R-5): that thread in Gmail in the browser.
/// The card goes back into the dot; nothing reaches a model and nothing is created.
#[tauri::command]
#[specta::specta]
pub fn card_mail_reply(app: AppHandle, thread: String) -> Result<(), String> {
    let card = lock(&app).card.card().cloned();
    pill::open_mail_reply(card.as_ref(), &thread, |link| {
        crate::tasks::tasks_open_meeting(link.to_owned())
    })?;
    own_answered(&app, None);
    settle(&app);
    Ok(())
}

/// Draft on a mail of the morning card (spec 381 R-11): reads that thread, writes a reply and
/// shows its preview card in place of the morning card. The row is found by its thread id
/// among the rows on screen, never by position. Nothing is created before ↵.
#[tauri::command]
#[specta::specta]
pub fn card_mail_draft(app: AppHandle, thread: String) -> Result<(), String> {
    let card = lock(&app).card.card().cloned();
    let row = pill::mail_row(card.as_ref(), &thread).ok_or("That mail is no longer on the card")?;
    crate::mail_draft::start(
        &app,
        crate::mail_draft::Target {
            account: row.account.clone(),
            thread: row.thread.clone(),
            chat: None,
        },
    );
    Ok(())
}

/// A Draft asked for (spec 577 R-5): with none written, shown or parked, its write's id, set
/// under the lock that checked; otherwise the open Draft taken back to show again (`None`: its
/// "Writing a draft…" state, which the caller builds).
pub fn draft_asked(
    app: &AppHandle,
    account: &str,
) -> Result<u64, Option<Box<(crate::voice_commands::Step, pill::CommandView)>>> {
    let mut shared = lock(app);
    // The Draft on the panel, refilled from its Edit form as a park would (R-8a); or one of its
    // other open states: "Read this thread?", Retry, "Saving…".
    let current = shared.command.current();
    let shown = pill::parked_draft(shared.card.card(), current, shared.draft_buffer.as_ref())
        .or_else(|| match shared.card.card() {
            Some(pill::Card::Command(view))
                if view.working == Some(pill::Working::Saving)
                    || (Some(view.serial) == current
                        && shared
                            .command
                            .step()
                            .is_some_and(crate::mail_draft::is_open_state)) =>
            {
                Some(view.clone())
            }
            _ => None,
        });
    let parked = draft_parked(&shared);
    match shared
        .draft_writes
        .request(shown.is_some(), parked, account)
    {
        Ok(id) => Ok(id),
        Err(crate::mail_draft::OpenDraft::Shown) => {
            // Deliberate: the Draft on the panel is taken to be shown again, with the line.
            let step = shared
                .command
                .take()
                .unwrap_or(crate::voice_commands::Step::Notice(None));
            Err(shown.map(|view| Box::new((step, view))))
        }
        Err(crate::mail_draft::OpenDraft::Parked) => {
            // A Draft on its way back (`restoring`) is taken from its arm: its own show is then
            // refused, as the card on the panel is this one.
            let back = match shared.parked_draft.take() {
                Some(parked) => Some(parked),
                None => shared
                    .restoring
                    .take()
                    .and_then(|(serial, view)| Some((shared.command.take_for(serial)?, view))),
            }
            .map(Box::new);
            shared.draft_writes.unparked();
            parked_changed(app, &shared, false);
            Err(back)
        }
        Err(crate::mail_draft::OpenDraft::Writing) => {
            // A deep draft's run comes back as it is now (spec 507 R-45).
            let run = shared.draft_writes.run_view();
            Err(run.map(|view| Box::new((crate::voice_commands::Step::Notice(None), view))))
        }
    }
}

/// The state of the write in flight, to show again: a deep draft's run as it is now, or
/// "Writing a draft…".
pub fn writing_view(app: &AppHandle) -> pill::CommandView {
    let run = lock(app).draft_writes.run_view();
    run.unwrap_or_else(crate::mail_draft::writing)
}

/// The write `id` is a deep draft's run (spec 507): its card shows, and `say` is held until the
/// run is over or stopped. Nothing when it was stopped already: then `say` goes.
pub fn deep_run_begins(
    app: &AppHandle,
    id: u64,
    say: tokio::sync::mpsc::Sender<hyperme_platform::agent::Say>,
    view: pill::CommandView,
    quick: (crate::deep_draft::Quick, crate::voice_commands::Said),
) {
    let began = lock(app)
        .draft_writes
        .runs(id, say, view.clone(), Box::new(quick));
    match began {
        Ok(()) => {
            show_command_notice(app, view);
        }
        Err(quick) => {
            let (quick, said) = *quick;
            crate::voice_commands::dropped(app, quick.back(said).0);
        }
    }
}

/// Claude Code is looked at for a deep draft's start card (spec 507 R-4): its write's id. None
/// while another Draft is written: the quick draft then only comes back.
pub fn deep_look_begins(
    app: &AppHandle,
    quick: crate::deep_draft::Quick,
    said: crate::voice_commands::Said,
) -> Option<u64> {
    let refused = {
        let writes = &mut lock(app).draft_writes;
        let quick = Box::new((quick, said));
        match writes.begin(quick.0.account()) {
            Some(id) => match writes.looks(id, quick) {
                Ok(()) => return Some(id),
                Err(quick) => quick,
            },
            None => quick,
        }
    };
    let (quick, said) = *refused;
    let (step, view) = quick.back(said);
    parked_back(app, step, view);
    None
}

/// The write `id` was a look at Claude Code that came to no start card (spec 507 R-45): the quick
/// draft comes back, unless its account may no longer draft.
pub fn quick_draft_back(
    app: &AppHandle,
    id: u64,
    (step, view): (crate::voice_commands::Step, pill::CommandView),
) {
    let wanted = lock(app).draft_writes.delivered(id);
    if wanted {
        parked_back(app, step, view);
    } else {
        crate::voice_commands::dropped(app, step);
    }
}

/// Parks a Draft, shown when the panel is free: it takes the place of nothing.
fn parked_back(app: &AppHandle, step: crate::voice_commands::Step, view: pill::CommandView) {
    let refused = park(app, &mut lock(app), step, view, false);
    if let Some(step) = refused {
        crate::voice_commands::dropped(app, step);
    }
    after_kept_panel(app);
}

/// The run `id` has its result: the quick draft it was asked from, with its command, to go on
/// with. None when the run was stopped: whoever stopped it took them.
pub fn deep_run_ends(
    app: &AppHandle,
    id: u64,
) -> Option<(crate::deep_draft::Quick, crate::voice_commands::Said)> {
    lock(app).draft_writes.ended(id).map(|quick| *quick)
}

/// The card of the run `id` changed: drawn in its place while it is the one on the panel, and
/// only kept while something else is (spec 507 R-45).
pub fn deep_run_moved(app: &AppHandle, id: u64, view: pill::CommandView) {
    if lock(app).draft_writes.moved(id, view) {
        draw_run(app);
    }
}

/// The run's card as it is now, in the place of the one of it on the panel: how it goes, or what
/// its agent asks (spec 507 R-28). A question already there is left alone, since a new view would
/// take the keyboard from it: [`draw_ask`] draws its changes.
fn draw_run(app: &AppHandle) {
    let (view, asks) = {
        let shared = lock(app);
        // Nothing comes over a dictation, and its Esc stays its own: the run's next second draws this.
        if shared.busy {
            return;
        }
        let Some(mut view) = shared.draft_writes.run_view() else {
            return;
        };
        let on = match shared.card.card() {
            Some(pill::Card::Command(on)) if on.working == Some(pill::Working::Deep) => on,
            _ => return,
        };
        let ask = |view: &pill::CommandView| view.ask.as_ref().map(|ask| ask.id);
        view.serial = on.serial;
        view.note = on.note.clone();
        view.keys_until = match (ask(on), ask(&view)) {
            (Some(was), Some(is)) if was == is => return,
            // A question has its own time for Esc.
            (_, Some(_)) => None,
            // After one, an Esc is meant for the app he is in, and never stops the run.
            (Some(_), None) => std::num::NonZeroU64::new(1),
            (None, None) => on.keys_until,
        };
        let asks = view.ask.is_some() || on.ask.is_some();
        (view, asks)
    };
    let card = pill::Card::Command(view);
    let shown = show_card_as(app, card, true, false, None, |_| true, |_| {});
    // Refused, another card is on the panel, whose keys are not this one's to take.
    if asks && shown == CardFate::Shown {
        hold_ask_keys(app);
    }
}

/// The keys of the question card, or of the running card after it, unless the user dictates: a
/// dictation's Esc is its own (spec 507 R-31a). The page is told when it holds none, so that its
/// hint promises no Esc.
fn hold_ask_keys(app: &AppHandle) {
    if !hold_card_keys_if(app, |shared| !shared.busy) {
        let _ = events::CardKeys("click".to_owned()).emit_to(app, PILL);
    }
}

/// The agent of the run `id` asks (spec 507 R-21): on the running card's place, now or once it
/// is on the panel again. Nothing when the run is no longer wanted: its stop answers the ask.
pub fn deep_run_asks(
    app: &AppHandle,
    id: u64,
    project: &str,
    ask: hyperme_core::deep::asks::AskRequest,
) {
    if lock(app).draft_writes.asks(id, project, ask) {
        draw_run(app);
    }
}

/// HyperMe asks before the servers of the run's project start (spec 507 R-65), in the same place.
pub fn deep_run_asks_servers(
    app: &AppHandle,
    id: u64,
    card: hyperme_core::mail::deep::servers::Asked,
) {
    if lock(app).draft_writes.asks_servers(id, card) {
        draw_run(app);
    }
}

/// That ask is over: what it was, and what the user answered, if they did.
pub fn deep_run_asked(
    app: &AppHandle,
    id: u64,
) -> Option<(
    hyperme_core::deep::asks::Asked,
    Option<hyperme_core::deep::asks::Reply>,
)> {
    lock(app).draft_writes.asked(id)
}

/// The question card `id` changed under the user's own key or click: drawn in its place, with the
/// keyboard left where it is. False when it is not on the panel.
fn draw_ask(app: &AppHandle, id: u64) -> bool {
    let generation = {
        let mut shared = lock(app);
        let shared = &mut *shared;
        let on = match shared.card.card() {
            Some(pill::Card::Command(on)) if on.ask.as_ref().is_some_and(|ask| ask.id == id) => on,
            _ => return false,
        };
        let held = key_holder() == pill::KeyHolder::AskCard;
        let Some(view) = shared.draft_writes.ask_view(id, held) else {
            return false;
        };
        let view = pill::CommandView {
            serial: on.serial,
            keys_until: on.keys_until,
            note: on.note.clone(),
            ..view
        };
        shared.card.show(pill::Card::Command(view), true);
        shared.generation
    };
    paint_in_order(generation, || {
        // As it is by then, so two changes at once end with the last.
        let card = lock(app).card.card().cloned();
        if let Some(card) = card {
            let _ = events::Card(card).emit_to(app, PILL);
        }
    });
    true
}

/// The question card `id` is the one on the panel.
fn ask_shown(shared: &Shared, id: u64) -> bool {
    pill::focus_after(shared.view.as_ref(), shared.card.card())
        && pill::ask_on(shared.card.card()).is_some_and(|ask| ask.id == id)
}

/// A click on the question card `id` gives it the keyboard (spec 507 R-27a), as Edit does a form.
#[tauri::command]
#[specta::specta]
pub fn deep_ask_hold(app: AppHandle, id: u64) {
    {
        let shared = lock(&app);
        if !ask_shown(&shared, id) {
            return;
        }
        update_key_holder(|_| pill::KeyHolder::AskCard);
    }
    draw_ask(&app, id);
    // The page hears Esc from now on.
    hold_ask_keys(&app);
    take_keyboard(&app, pill::KeyHolder::AskCard);
}

/// The question card `id` lost the keyboard to another app: only Esc is its own again.
#[tauri::command]
#[specta::specta]
pub fn deep_ask_blur(app: AppHandle, id: u64) {
    {
        let shared = lock(&app);
        if !ask_shown(&shared, id) || key_holder() != pill::KeyHolder::AskCard {
            return;
        }
        update_key_holder(|holder| holder.released(pill::KeyHolder::AskCard));
    }
    settle_key_claims(&app);
    if draw_ask(&app, id) {
        hold_ask_keys(&app);
    }
}

/// A key or a click on the question card `id`: what it does is `deep_draft::Asking`'s to say. A key
/// during a dictation is the dictation's.
#[tauri::command]
#[specta::specta]
pub fn deep_ask_press(app: AppHandle, id: u64, press: crate::deep_draft::AskPress) {
    let changed = {
        let mut shared = lock(&app);
        if !ask_shown(&shared, id) || (shared.busy && press.is_key()) {
            return;
        }
        let held = key_holder() == pill::KeyHolder::AskCard;
        let now = std::time::Instant::now();
        shared.draft_writes.ask_press(id, press, held, now)
    };
    if changed {
        draw_ask(&app, id);
    }
}

/// A write of the Draft already open starts (↵ on "Read this thread?", Retry): its id, or `None`
/// while another write is in flight (spec 577 R-5, R-15c).
pub fn draft_write_begins(app: &AppHandle, account: &str) -> Option<u64> {
    lock(app).draft_writes.begin(account)
}

/// Connector settings changed (issue 639, spec 577 R-15b): every Draft whose account may no
/// longer draft (`may` answers no) ends, on the panel, parked or still being written; its card
/// settles if it is still on screen.
pub fn end_drafts_of(app: &AppHandle, may: impl Fn(&str) -> bool) {
    let (mut ending, generation, stopped) = {
        let mut shared = lock(app);
        let writing = writing_shown(&shared);
        let generation = shared.generation;
        let run = shared.draft_writes.run_view().is_some();
        let s = &mut *shared;
        let ending = crate::mail_draft::end_drafts(
            crate::mail_draft::DraftSlots {
                command: &mut s.command,
                parked: &mut s.parked_draft,
                restoring: &mut s.restoring,
                writes: &mut s.draft_writes,
                buffer: &mut s.draft_buffer,
            },
            writing,
            may,
        );
        if ending.parked_changed {
            parked_changed(app, &shared, false);
        }
        let stopped = run && shared.draft_writes.run_view().is_none() && !shared.busy;
        (ending, generation, stopped)
    };
    for step in std::mem::take(&mut ending.steps) {
        crate::voice_commands::dropped(app, step);
    }
    if ending.writing_closes && stopped {
        // Spec 507 R-46.
        show_command_notice(app, crate::deep_draft::stopped_view());
    } else if ending.writing_closes {
        // Only the writing state seen under the lock: a newer Draft's is left alone.
        settle_when(app, |shared| {
            shared.generation == generation && writing_shown(shared)
        });
    } else if ending.settle.is_some() {
        // Issue 968: by the Draft's command serial, not a key's (`settle_for`).
        settle_when(app, |shared| ending.closes(shared.card.card()));
    }
}

/// The main button of an alert: Fix opens Settings where the fix is (R-36), Join a meeting's
/// web link, Open Today Home at Today (R-22). The card goes back into the dot.
#[tauri::command]
#[specta::specta]
pub fn card_action(app: AppHandle) {
    act_on_card(&app, None);
}

/// An alert's main button on the card `serial` (a key), or on the one on screen (`None`).
fn act_on_card(app: &AppHandle, serial: Option<u64>) {
    if join_meeting(app, serial) {
        return;
    }
    let (link, copy) = {
        let shared = lock(app);
        if !shared.card.answers(serial) {
            return;
        }
        match shared.card.card() {
            Some(pill::Card::Alert(alert)) => (alert.link.clone(), alert.copy.clone()),
            _ => (None, None),
        }
    };
    if !own_answered(app, serial) {
        return;
    }
    settle_for(app, serial);
    // Spec 151, R-18, R-19: the edited text the card holds goes to the clipboard.
    if let Some(text) = copy {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = inserter().copy(&text).await {
                set_status(&app, &format!("Copy: {error}"));
            }
        });
        return;
    }
    match link.as_deref() {
        Some(crate::tasks::TODAY_LINK) => crate::home::open(app, "today"),
        Some(url) if url.starts_with("https://") => {
            let _ = crate::tasks::tasks_open_meeting(url.to_owned());
        }
        // Spec 1293, 6.5: the page of a permission.
        Some(page) if page.starts_with("x-apple.systempreferences:") => {
            let _ = crate::settings::run_open(page);
        }
        Some(link) => {
            let _ = crate::connectors::open_link(app, link);
        }
        None => crate::settings::open(app, "connectors"),
    }
}

/// Join on an alert (spec 1291 R-7): it answers that meeting, and the rest stays up for what is
/// left of its time. A second press before the alert changed does nothing. `false` when the main
/// button is not a Join.
fn join_meeting(app: &AppHandle, serial: Option<u64>) -> bool {
    let (joins, link) = {
        let mut shared = lock(app);
        if !shared.card.answers(serial) {
            return false;
        }
        let link = match shared.card.card() {
            Some(pill::Card::Alert(alert)) => alert.link.clone(),
            _ => None,
        };
        let up = shared.own.as_mut().and_then(|own| own.alert.as_mut());
        let Some(joins) = up.and_then(|up| up.joins.as_mut()) else {
            return false;
        };
        let joins = std::mem::take(joins);
        shared.card_touched = Instant::now();
        (joins, link)
    };
    if !joins.is_empty() {
        crate::tasks::alert_left(app, &joins, hyperme_core::alerts::State::Answered);
        if let Some(link) = link {
            let _ = crate::tasks::tasks_open_meeting(link);
        }
    }
    true
}

/// The alert on screen, for a press of Later by a key of its card `serial` or a click (`None`).
fn later_on(shared: &mut Shared, serial: Option<u64>) -> Option<&mut pill::AlertUp> {
    if !shared.card.answers(serial) {
        return None;
    }
    let own = shared.own.as_mut().filter(|own| own.is_alert())?;
    own.alert.as_mut()
}

/// The choices of Later close, if they are open: `keep_the_alert` draws the alert as it was.
/// Returns whether they were.
fn close_choices(shared: &mut Shared) -> bool {
    let up = shared.own.as_mut().and_then(|own| own.alert.as_mut());
    let was = up.and_then(|up| up.choosing.take()).is_some();
    if was {
        crate::tasks::alerts_changed();
    }
    was
}

/// Later opens its choices in the alert, or Back closes them (spec 1291 R-24). `named`: the to-dos
/// the card that was clicked showed; with none of them in this alert it does nothing.
fn later_choices(app: &AppHandle, serial: Option<u64>, named: Option<&[i64]>, open: bool) {
    {
        let mut shared = lock(app);
        let Some(up) = later_on(&mut shared, serial) else {
            return;
        };
        if open && up.later(named).is_empty() {
            return;
        }
        up.choose(open, Instant::now());
        shared.card_touched = Instant::now();
    }
    // The key that asked was the card's: it is no reason for the new keys to start released.
    hyperme_platform::card_keys::forget_typing();
    crate::tasks::alerts_changed();
}

/// A choice of Later (spec 1291 R-20, R-23, R-25): it puts off the to-dos of the alert, as the Done
/// card then says, and no meeting. One that came just after the choices closed still counts. A
/// second one before the card changed does nothing, nor does the second of a double click on Later.
fn put_off_alert(app: &AppHandle, serial: Option<u64>, named: Option<&[i64]>, choice: u8) {
    use crate::tasks::{AT_ITS_TIME, PICK_A_TIME, When};
    let (todos, ahead) = {
        let mut shared = lock(app);
        let Some(up) = later_on(&mut shared, serial) else {
            return;
        };
        let todos = up.later(named);
        if todos.is_empty() || (choice == AT_ITS_TIME && up.ahead.is_none()) {
            return;
        }
        if named.is_some() && up.just_opened(Instant::now()) {
            return;
        }
        if choice != PICK_A_TIME {
            up.todos.clear();
        }
        let ahead = up.ahead.clone();
        shared.card_touched = Instant::now();
        (todos, ahead)
    };
    hyperme_platform::card_keys::forget_typing();
    match choice {
        // Nothing is written to the to-do: it speaks at its time, as it would have.
        AT_ITS_TIME => {
            if let Some(ahead) = ahead {
                crate::waiting_mark::answered(app, &pill::alert_mark(&ahead).0);
                crate::tasks::alert_left(app, &[ahead], hyperme_core::alerts::State::LetGo);
            }
        }
        PICK_A_TIME => pick_a_time(app, todos),
        choice => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let put = crate::tasks::put_off_now(&app, &todos, When::Choice(choice)).await;
                let (step, view) = crate::voice_commands::put_off_card(put);
                arm_command_card(&app, step, view);
                // After the card: the alert is not drawn once more without its to-dos first.
                crate::tasks::put_off_changed(&app);
                // An open Home shows them moved.
                crate::tasks::today_moved(&app);
            });
        }
    }
}

/// "Pick a day and time" on an alert (spec 1291 R-25): the quick panel on its to-dos with the field
/// ready, and the alert is back if it closes without a day; or Home's Today beside the alert where
/// there is no native panel. Nothing is answered or let go. A second press while the panel is on its
/// way does nothing: it would take the question from the first.
fn pick_a_time(app: &AppHandle, todos: Vec<i64>) {
    static ON_ITS_WAY: AtomicBool = AtomicBool::new(false);
    if !crate::quick_panel::mac::enabled() {
        later_choices(app, None, None, false);
        crate::tasks::asks_when(app);
        crate::home::open(app, "today");
        return;
    }
    if ON_ITS_WAY.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    // Its read of To do waits for the store: never on the key's or the main thread.
    tauri::async_runtime::spawn(async move {
        let about = crate::tasks::still_open(&app, &todos).await;
        if !about.is_empty() {
            crate::quick_panel::mac::asks_when(about);
            if open_sheet(&app, true).is_some() {
                let _ = ask_take_cursor(&app);
            }
            // Not opened (a dictation just began): the next opening asks nothing.
            crate::quick_panel::mac::asks_when(Vec::new());
        }
        ON_ITS_WAY.store(false, Ordering::SeqCst);
    });
}

/// "Later" on an alert (spec 1291 R-24): its choices open. `todos`: those of the card clicked.
#[tauri::command]
#[specta::specta]
pub fn card_later(app: AppHandle, todos: Vec<i64>) {
    later_choices(&app, None, Some(&todos), true);
}

/// A click on a choice of Later, by its digit.
#[tauri::command]
#[specta::specta]
pub fn card_later_pick(app: AppHandle, todos: Vec<i64>, choice: u8) {
    put_off_alert(&app, None, Some(&todos), choice);
}

/// "Back" on the choices of Later: the alert as it was.
#[tauri::command]
#[specta::specta]
pub fn card_later_back(app: AppHandle) {
    later_choices(&app, None, None, false);
}

/// "Close" on the morning card and on an alert.
#[tauri::command]
#[specta::specta]
pub fn card_dismiss(app: AppHandle) {
    let _ = dismiss_card(&app, None);
}

/// "Close" or Esc on the card `serial` (a key), or on the one on screen (`None`, a click).
/// Returns whether it acted: `false` when the key's card is no longer on screen (#545).
pub(crate) fn dismiss_card(app: &AppHandle, serial: Option<u64>) -> bool {
    dismiss_card_when(app, serial, |_| true)
}

/// [`dismiss_card`], acting only while `shown` holds for what is on the panel, checked under
/// each lock that acts.
fn dismiss_card_when(
    app: &AppHandle,
    serial: Option<u64>,
    shown: impl Fn(&Shared) -> bool,
) -> bool {
    if !shown(&lock(app)) {
        return false;
    }
    // "Close" answers a card that rose on its own: it leaves no mark (spec 391, R-31).
    if !own_answered(app, serial) {
        return false;
    }
    // Esc on a command's card drops it: nothing more is written (R-19). Never a command whose
    // card came after the key's (#545).
    let (dropped, parked, quick, busy) = {
        let mut shared = lock(app);
        let shared = &mut *shared;
        if !shown(shared) {
            return false;
        }
        // Spec 577 R-15c: closing "Writing a draft…" ends that Draft: its write's result is
        // dropped when it comes, and one already parked behind the state goes now (W3).
        let closes = shared.card.answers(serial) && writing_shown(shared);
        // Spec 507 R-45: a deep draft's run gives back the quick draft it was asked from. Its
        // result is about to show: too late to close.
        let (behind, quick) = if closes {
            match shared.draft_writes.close() {
                Some(closed) => closed,
                None => return true,
            }
        } else {
            (false, None)
        };
        let parked = if behind {
            let parked = shared.parked_draft.take().map(|(step, _)| step);
            parked_changed(app, shared, false);
            parked
        } else {
            None
        };
        (
            pill::command_dismissed(&shared.card, &mut shared.command, serial),
            parked,
            quick,
            shared.busy,
        )
    };
    // Stopped, or a deep draft's card closed: the quick draft at once in its place, or parked
    // while a dictation runs. Closed by the user, the card has said why already.
    let mut back = quick.map(|quick| {
        let (quick, said) = *quick;
        quick.stopped(said)
    });
    let dropped = dropped.and_then(|step| match crate::deep_draft::gives_back(step) {
        Ok((step, view)) => {
            back = Some((step, pill::CommandView { note: None, ..view }));
            None
        }
        Err(step) => Some(*step),
    });
    for step in [dropped, parked].into_iter().flatten() {
        crate::voice_commands::dropped(app, step);
    }
    let meeting = matches!(lock(app).card.card(), Some(pill::Card::Meeting(_)));
    if meeting {
        wait_out_a_double_click(app);
    }
    if let Some((step, view)) = back {
        arm_command_card(app, step, view);
        if busy {
            settle_when(app, |shared| shown(shared) && shared.card.answers(serial));
        }
        return true;
    }
    settle_when(app, |shared| shown(shared) && shared.card.answers(serial));
    true
}

/// Close on a Draft's state (spec 577 R-13a, R-15c): closes only the state whose command serial
/// the page sends, while it is on the panel, cancelling a running write as Esc does; once
/// another card has taken the panel it does nothing.
#[tauri::command(async)]
#[specta::specta]
pub fn card_draft_close(app: AppHandle, serial: u64) {
    let _ = dismiss_card_when(&app, None, |shared| {
        pill::shows_command(shared.card.card(), serial)
    });
}

/// Drop on a Draft (spec 577 R-15a, R-13a): only the Draft whose command serial the page sends,
/// while its card is on the panel; one that another card replaced since keeps its own step.
#[tauri::command(async)]
#[specta::specta]
pub fn card_draft_drop(app: AppHandle, serial: u64) {
    let Some(step) = lock(&app).command.take_for(serial) else {
        return;
    };
    crate::voice_commands::dropped(&app, step);
    settle_when(
        &app,
        |shared| matches!(shared.card.card(), Some(pill::Card::Command(view)) if view.serial == serial),
    );
}

/// "Open in Chat" (spec 391, R-29; review of PR 398): the answer card leaves the screen, but its
/// thread is handed to Home rather than closed. Taking the card off the slot first means the
/// settle below finds no answer: nothing is cancelled, the thread is not deleted with Keep chats
/// off, and no later dictation continues it. The answer keeps streaming into the thread, and
/// Chat applies R-20 when it lets go of it. Returns the thread: 0 with no answer on screen, or
/// while its thread is not known yet. `serial`: a key's card, which must still be on screen
/// (#545); otherwise nothing happens and `None` comes back.
pub fn answer_to_home(app: &AppHandle, serial: Option<u64>) -> Option<i64> {
    let thread = {
        let mut shared = lock(app);
        if !shared.card.answers(serial) {
            return None;
        }
        match shared.card.card() {
            Some(pill::Card::Answer(view)) => {
                let thread = view.thread;
                shared.card.clear();
                shared.question_card = false;
                thread
            }
            _ => 0,
        }
    };
    // Only while no card has risen since this one was taken off: a command card shown in
    // between keeps its command (#545).
    settle_when(app, |shared| shared.card.card().is_none());
    Some(thread)
}

/// Keeps a voice command's first step and card for when the dictation is idle (spec 27, slice
/// 6). Replaces any earlier one, which ends as let go, so it still leaves its one log row
/// (review of #539).
pub fn set_command(
    app: &AppHandle,
    step: crate::voice_commands::Step,
    card: Option<pill::CommandView>,
) {
    let earlier = {
        let mut shared = lock(app);
        let earlier = shared.command_pending.replace((step, card));
        pending_leaves(app, &mut shared, earlier)
    };
    if let Some(earlier) = earlier {
        crate::voice_commands::dropped(app, earlier);
    }
}

/// The voice-command models for the providers in use, or why they could not be built, in the
/// words a command's card shows (issue 868).
pub fn command_models(app: &AppHandle) -> Result<Arc<any::CommandModels>, String> {
    lock(app).command_models.clone()
}

/// The model that runs voice commands now (spec 1037, R-12a): held since the providers were
/// last built, or worked out from the config when they have not been.
pub fn commands_choice(app: &AppHandle) -> CommandsChoice {
    if let Some(choice) = lock(app).commands_choice.clone() {
        return choice;
    }
    choose_commands(
        &config(app).unwrap_or_default(),
        &crate::settings::provider_keychain(),
    )
}

/// Automatic or the pick (spec 1037, R-12), with a provider counted as reachable when it has a
/// key or needs none (`any::key_ready`).
pub fn choose_commands(
    config: &Config,
    keys: &dyn hyperme_core::secrets::SecretStore,
) -> CommandsChoice {
    hyperme_core::config::automatic_commands(config, &|p| any::key_ready(config, p, keys))
}

/// Works out the Commands model once and builds the voice-command models on it, holding both
/// (spec 1037, R-12a, R-15): at start-up and on every provider change.
fn hold_command_models(app: &AppHandle, config: &Config, cleanup: &any::Cleanup) {
    let keys = crate::settings::provider_keychain();
    let choice = choose_commands(config, &keys);
    let models = build_command_models(config, &choice, &keys, cleanup);
    let mut shared = lock(app);
    shared.command_models = models;
    shared.commands_choice = Some(choice);
}

/// Builds the voice-command models for `providers` (spec 27): on the cleanup host, so the
/// classifier and a Commands model on the same provider share its warm connection. Done when the
/// providers are built, never per command; when they cannot be (the Commands model's key
/// missing, with no fallback to stand in), commands then say why (issue 868).
fn build_command_models(
    config: &Config,
    choice: &CommandsChoice,
    keys: &dyn hyperme_core::secrets::SecretStore,
    cleanup: &any::Cleanup,
) -> Result<Arc<any::CommandModels>, String> {
    any::command_models(config, choice, keys, cleanup)
        .map(Arc::new)
        .map_err(|error| crate::voice_commands::no_commands_model(error.kind))
}

/// A command's card as it is armed (spec 577 W2, R-15c, issue 639): the result of a Draft write
/// no longer wanted gives its step back, to be ended with nothing shown; any other card goes on
/// with the write's id taken off its view. Over any step, so a test holds it (#836 item 3).
fn arrival<S>(
    writes: &mut crate::mail_draft::DraftWrites,
    view: &mut pill::CommandView,
    step: S,
) -> Result<(S, Option<std::num::NonZeroU64>), S> {
    let result = view.write.take();
    if writes.arrives(result) == crate::mail_draft::Arrival::Dropped {
        return Err(step);
    }
    Ok((step, result))
}

/// Where the card of a change the agent prepared goes as it comes (spec 922, slice 7, decision 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comes {
    Shows,
    /// In `command_pending`, until the dictation or its Undo is over.
    Waits,
    /// Another card is open: that one stays and this change ends.
    Ends,
}

/// Whether the change of the chat `thread` leaves `card` its place: a command's, an edit's text, which
/// would be lost, "Transcribe?", whose call would go unasked, and the answer of another chat (spec 922,
/// slice 7, decision 8).
fn stays(card: Option<&pill::Card>, thread: i64) -> bool {
    match card {
        Some(pill::Card::Command(_) | pill::Card::Meeting(_)) => true,
        Some(pill::Card::Answer(answer)) => answer.thread != thread,
        card => card.is_some_and(pill::Card::is_text),
    }
}

/// `on_screen`: a card that [`stays`] is on the panel, with the step it holds, if any. `waiting`: the step in
/// `command_pending`. `held_back`: a dictation runs, or the Undo of one is offered. A change of the same
/// chat is no other command: this one takes its place, and that of an event's done card, which has no Undo
/// to lose.
fn comes(
    step: &crate::voice_commands::Step,
    on_screen: Option<Option<&crate::voice_commands::Step>>,
    waiting: Option<&crate::voice_commands::Step>,
    held_back: bool,
) -> Comes {
    use crate::{event_card, voice_commands::Step};
    let chat = |step: &Step| step.prepared().map(|by| by.thread);
    let other = |there: Option<&Step>| match there {
        Some(Step::Event {
            step: event_card::Step::Added(_),
            ..
        }) => false,
        _ => there.and_then(chat) != chat(step),
    };
    if on_screen.is_some_and(other) || waiting.is_some_and(|step| other(Some(step))) {
        Comes::Ends
    } else if held_back {
        Comes::Waits
    } else {
        Comes::Shows
    }
}

/// Holds `step` for a new card and shows it: the card carries the serial its answers need.
fn arm_command_card(
    app: &AppHandle,
    step: crate::voice_commands::Step,
    mut view: pill::CommandView,
) {
    // Spec 382 R-27: a ticket's card looks for similar open issues beside itself.
    let ticket = crate::voice_commands::ticket_of(&step);
    // Spec 232 R-27: an event's card for a day outside the cache fills its clash line in.
    let event = crate::event_card::checking(&step);
    // Of a draft, only before it is written: a written one is parked and comes back as any draft does.
    let comes_now = step.runs_first() || !matches!(step, crate::voice_commands::Step::Mail { .. });
    let prepared = step.prepared().filter(|_| comes_now).map(|by| by.thread);
    let replaced = {
        let mut shared = lock(app);
        // Spec 577: a Draft write's result, delivered once (W2). One whose "Writing a draft…"
        // state was closed is dropped (R-15c). A Draft is parked while a dictation runs, never
        // turned into a notice (R-7c), and a finished one also while another card or the sheet
        // holds the panel (R-7d); a parked one holds no keys when it shows (R-7e).
        let (step, result) = match arrival(&mut shared.draft_writes, &mut view, step) {
            Ok(going_on) => going_on,
            Err(stale) => {
                drop(shared);
                crate::voice_commands::dropped(app, stale);
                return;
            }
        };
        let own_writing = writing_shown(&shared);
        // While Undo is offered, one shown again is parked too, not only a write's result (#1583).
        let undo = shared.view.as_ref().is_some_and(|v| v.undo.is_some());
        let kind = shared.view.as_ref().map(|v| v.kind);
        let kind = kind.filter(|_| result.is_some() || undo);
        view = match pill::on_ready(view, shared.busy, kind, own_writing) {
            pill::Ready::Show(view) => view,
            pill::Ready::Park(parked) => {
                if result.is_some() && own_writing {
                    shared.draft_writes.parked_behind();
                }
                let refused = park(app, &mut shared, step, parked, false);
                drop(shared);
                if let Some(step) = refused {
                    crate::voice_commands::dropped(app, step);
                }
                return;
            }
        };
        if let Some(thread) = prepared {
            let up = stays(shared.card.card(), thread);
            let on_screen = up.then(|| step_on_screen(&shared));
            let waiting = shared.command_pending.as_ref().map(|(step, _)| step);
            let place = comes(&step, on_screen, waiting, shared.busy || undo);
            if place != Comes::Shows {
                let ends = if place == Comes::Waits {
                    let earlier = shared.command_pending.replace((step, Some(view)));
                    earlier.map(|(step, _)| step)
                } else {
                    Some(step.behind_another())
                };
                drop(shared);
                if let Some(step) = ends {
                    crate::voice_commands::dropped(app, step);
                }
                return;
            }
            if step.runs_first() {
                // The change before it in the same chat goes as it starts. An open draft is parked, and
                // is what shows again.
                let earlier = take_step(app, &mut shared, Some(true));
                drop(shared);
                if let Some(earlier) = earlier {
                    crate::voice_commands::dropped(app, earlier);
                }
                return begin_command(app, step, None);
            }
        }
        if shared.busy {
            // A dictation got in the way (review of PR 355): the step ends now, and its card shows
            // afterwards only as information. A deep draft's gives its quick draft back, parked.
            let (left, after) = crate::deep_draft::interrupted(step, view);
            let ends = match left {
                Ok((step, quick)) => park(app, &mut shared, step, quick, false),
                Err(step) => Some(*step),
            };
            // The new dictation's own command, if it has one waiting, comes first: the parked
            // card is only information and never takes its place (review of #539).
            if shared.command_pending.is_none() {
                shared.command_pending = Some((after.0, Some(after.1)));
            }
            drop(shared);
            if let Some(step) = ends {
                crate::voice_commands::dropped(app, step);
            }
            return;
        }
        // The same card only while it is there to be drawn again: one that waits, or that takes another
        // card's place, is new when it shows.
        view.by_hand &= !undo && pill::same_choices(shared.card.card(), &view);
        if undo {
            // #1583: nor does an earlier command's card take the place of Undo; it shows once the
            // notice is over ([`command_after_undo`]). A newer one takes this one's place.
            let earlier = shared.command_pending.replace((step, Some(view)));
            let earlier = pending_leaves(app, &mut shared, earlier);
            drop(shared);
            if let Some(step) = earlier {
                crate::voice_commands::dropped(app, step);
            }
            return;
        }
        // A draft being edited is parked, not dropped (issue 561, Q-3), and so is one armed to
        // come back but not shown yet (spec 577 R-8a); read before `arm` changes the current
        // command.
        let restoring = shared.restoring.take();
        let parked = pill::replaced_draft(
            shared.card.card(),
            shared.command.current(),
            shared.draft_buffer.as_ref(),
            restoring,
        );
        let (serial, replaced) = shared.command.arm(step);
        view.serial = serial;
        if let Some(step) = shared.command.step_for_mut(serial) {
            step.shows(Instant::now());
        }
        replaced.and_then(|step| leaves(app, &mut shared, step, parked, true))
    };
    if let Some(step) = replaced {
        crate::voice_commands::dropped(app, step);
    }
    let done = view.step == pill::CommandStep::Done;
    let serial = view.serial;
    let base = (ticket.is_some() || event.is_some()).then(|| view.clone());
    show_card(app, pill::Card::Command(view), false);
    if let (Some(plan), Some(base)) = (ticket, base.clone()) {
        crate::voice_commands::spawn_similar(app, serial, base, plan);
    }
    if let (Some(plan), Some(base)) = (event, base) {
        crate::event_card::spawn_clashes(app, base, plan);
    }
    if (done || prepared.is_some()) && ended_unseen(app, serial) {
        return;
    }
    if done {
        watch_done_card(app, serial);
    }
}

/// Ends the command of the card `serial` if a dictation began before it could show. What was done stays
/// done, and what is on the panel is not this card's to close.
fn ended_unseen(app: &AppHandle, serial: u64) -> bool {
    let step = {
        let mut shared = lock(app);
        if pill::shows_command(shared.card.card(), serial) {
            return false;
        }
        shared.command.take_for(serial)
    };
    if let Some(step) = step {
        crate::voice_commands::dropped(app, step);
    }
    true
}

/// A command that waited leaves before its card showed: a Draft it holds is parked, as when its
/// card is replaced (#1583; spec 507 R-45). Returns the step to drop, with the lock let go.
fn pending_leaves(
    app: &AppHandle,
    shared: &mut Shared,
    waited: Option<(crate::voice_commands::Step, Option<pill::CommandView>)>,
) -> Option<crate::voice_commands::Step> {
    let (step, card) = waited?;
    let draft = card.filter(|view| view.draft.is_some());
    leaves(app, shared, step, draft, false)
}

/// Shows the command's card that waited for a cancelled dictation's Undo (#1583), once no
/// dictation runs; the engine's idle shows it when one does. Returns whether one waited.
fn command_after_undo(app: &AppHandle) -> bool {
    let waited = {
        let mut shared = lock(app);
        if shared.busy {
            return false;
        }
        shared.command_pending.take()
    };
    let Some((step, card)) = waited else {
        return false;
    };
    begin_command(app, step, card);
    true
}

/// The time of the done card `serial`, just shown (issue 1361): one wake a second while it is up,
/// which moves nothing but tells the page's line when it stops or goes on, lets the keys go in
/// their time, and closes the card at the end. What to do is [`TimeLeft`]'s to say.
fn watch_done_card(app: &AppHandle, serial: u64) {
    use pill::DoneCard;
    /// The panel as the card's time needs it, read under one lock.
    struct Seen {
        card: DoneCard,
        dictating: bool,
        dictations: u64,
        awaited: bool,
    }
    let app = app.clone();
    let card =
        move |shared: &Shared| DoneCard::of(shared.card.card(), shared.command.current(), serial);
    let seen = move |app: &AppHandle| {
        let shared = lock(app);
        Seen {
            card: card(&shared),
            dictating: shared.busy,
            dictations: shared.dictations,
            awaited: shared.panel.card_message.is_some() || draft_parked(&shared),
        }
    };
    let first = seen(&app);
    tauri::async_runtime::spawn(async move {
        // The pointer is read with no lock held: it waits for the main thread.
        let now = |app: &AppHandle, dictating: bool, awaited: bool| Now {
            at: Instant::now(),
            dictating,
            awaited,
            pointer: pointer_on_pill(app),
        };
        let tell = |app: &AppHandle, line: Line| {
            let ms = |time: Duration| u32::try_from(time.as_millis()).unwrap_or(u32::MAX);
            let _ = events::CardTime {
                serial,
                left_ms: ms(line.left),
                total_ms: ms(line.total),
                running: line.running,
            }
            .emit_to(app, PILL);
        };
        // Closes the card only as it was seen, under the lock that changes the panel (AC-6).
        let close = |app: &AppHandle, as_seen: DoneCard| {
            settle_when(app, |shared| !shared.busy && card(shared) == as_seen);
        };
        // Lets the keys go while this card is on the panel; whether it held them.
        let release = |app: &AppHandle| {
            let mut shared = lock(app);
            let mine = card(&shared) != DoneCard::Gone && shared.card.keys().holding();
            if mine {
                shared.card.keys().let_go();
            }
            mine
        };
        let (mut time, line) = TimeLeft::new(UNDO_FOR, now(&app, false, false));
        tell(&app, line);
        let mut dictations = first.dictations;
        let mut over_since = None;
        loop {
            let seen = seen(&app);
            match seen.card {
                DoneCard::Gone => return,
                DoneCard::Up => {}
                // Nothing left to offer: it stays only as long as an Undo may take.
                DoneCard::LeftBehind => {
                    release(&app);
                    if over_since.get_or_insert_with(Instant::now).elapsed() >= UNDO_FOR {
                        close(&app, DoneCard::LeftBehind);
                    }
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            }
            // A dictation shorter than a wait counts as one too.
            let missed = !seen.dictating && seen.dictations != dictations;
            dictations = seen.dictations;
            let before = missed.then(|| time.ask(now(&app, true, seen.awaited)));
            let answer = time.ask(now(&app, seen.dictating, seen.awaited));
            if answer.next == Next::Leave {
                release(&app);
                close(&app, DoneCard::Up);
                // Still up only when a dictation began just now: its end is waited for.
                tokio::time::sleep(BUSY_POLL).await;
                continue;
            }
            if (answer.let_keys_go || before.is_some_and(|b| b.let_keys_go)) && release(&app) {
                let _ = events::CardKeys("click".to_owned()).emit_to(&app, PILL);
            }
            if let Some(line) = answer.line {
                tell(&app, line);
            }
            if let Next::Wait(wait) = answer.next {
                tokio::time::sleep(wait).await;
            }
        }
    });
}

/// What a command card's answer leads to: the next card, or the card goes. What took its place
/// meanwhile (the sheet, a dictation, a newer card) stays (#1567, review).
fn next_command_card(
    app: &AppHandle,
    next: Option<(crate::voice_commands::Step, pill::CommandView)>,
) {
    match next {
        Some((step, view)) => arm_command_card(app, step, view),
        // A summary ends on the answer card, which lives on as any answer's (spec 381 R-22).
        None if lock(app).question_card => {}
        None => settle_when(app, |shared| {
            // "Writing a draft…" holds no step either, and always ends in a card of its own.
            pill::command_card_left(shared.card.card(), shared.command.current())
                && !writing_shown(shared)
        }),
    }
}

/// Shows a command's card now, outside a dictation: Retry on the Commands page (#231, AC-6).
pub fn show_command_card(
    app: &AppHandle,
    step: crate::voice_commands::Step,
    view: pill::CommandView,
) {
    arm_command_card(app, step, view);
}

/// The serial of the command card holding a step, if one does.
pub fn command_serial(app: &AppHandle) -> Option<u64> {
    lock(app).command.current()
}

/// Shows a card that waits on nothing, while a step runs ("Creating…").
/// Returns the view's generation, for [`card_still_shown`].
pub fn show_command_notice(app: &AppHandle, view: pill::CommandView) -> u64 {
    show_card(app, pill::Card::Command(view), false);
    let mut shared = lock(app);
    // #1567: the selected text goes with its own card. A step still held whose card is no longer on
    // screen is under this one; a dictation may have refused this one, and then its card stays.
    if let Some(serial) = shared.command.current()
        && !pill::shows_command(shared.card.card(), serial)
        && let Some(step) = shared.command.step_for_mut(serial)
    {
        crate::voice_commands::forget_text(step);
    }
    shared.generation
}

/// What is on the panel now, for [`card_still_shown`].
pub fn shown_now(app: &AppHandle) -> u64 {
    lock(app).generation
}

/// Whether the view shown at `generation` is still the one on the panel: nothing has replaced it
/// or put it away (Esc, a new dictation, another card).
pub fn card_still_shown(app: &AppHandle, generation: u64) -> bool {
    lock(app).generation == generation
}

/// A command card's main button, or its key: Save, Create, Undo (⌘Z), Paste as text (↵). Only
/// for the card on screen (`serial`), once.
#[tauri::command]
#[specta::specta]
pub fn card_command_main(app: AppHandle, serial: u64) {
    let mut shared = lock(&app);
    let answer = crate::voice_commands::answered(&mut shared.command, serial, Instant::now());
    // Too soon, the card stays (spec 922, AC-24). It takes only a click from here, since the tap still
    // counts from when the card came and would swallow an Enter that this one refuses again.
    let early = answer.is_err();
    if early {
        shared.card.keys().let_go();
    }
    drop(shared);
    if early {
        let _ = events::CardKeys("click".to_owned()).emit_to(&app, PILL);
    }
    let Ok(Some(step)) = answer else {
        return;
    };
    // Retry on a deep draft (spec 507): the card stays until the next is ready.
    let step = match step {
        crate::voice_commands::Step::Mail {
            step: crate::mail_draft::Step::Deep(crate::deep_draft::Step::Failed(quick)),
            said: Some(said),
        } => return crate::deep_draft::pressed(&app, quick.shown_as(serial), said),
        step => step,
    };
    tauri::async_runtime::spawn(async move {
        let next = crate::voice_commands::main(&app, step).await;
        next_command_card(&app, next);
    });
}

/// A command card's second button, or ⌘↵: Paste as text on a best guess (R-23).
#[tauri::command]
#[specta::specta]
pub fn card_command_second(app: AppHandle, serial: u64) {
    let (step, view) = {
        let mut shared = lock(&app);
        let s = &mut *shared;
        let buffer = s.draft_buffer.as_ref();
        match pill::second_of(s.card.card(), &mut s.command, buffer, serial) {
            Some(taken) => taken,
            None => return,
        }
    };
    // Deep task on a quick Draft's card (spec 507 R-4): the card stays until the next is ready.
    let step = match (step, view) {
        (
            crate::voice_commands::Step::Mail {
                step: crate::mail_draft::Step::Card(card),
                said: Some(said),
            },
            Some(view),
        ) => {
            let quick = crate::deep_draft::Quick::new(*card, view);
            return crate::deep_draft::pressed(&app, quick, said);
        }
        (step, _) => step,
    };
    settle(&app);
    tauri::async_runtime::spawn(async move {
        let next = crate::voice_commands::second(&app, step).await;
        next_command_card(&app, next);
    });
}

/// A command card's third button, or ⇧↵: Include the selected text (#1567).
#[tauri::command]
#[specta::specta]
pub fn card_command_third(app: AppHandle, serial: u64) {
    let Some(step) = lock(&app).command.take_for(serial) else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        let next = crate::voice_commands::third(&app, step).await;
        next_command_card(&app, next);
    });
}

/// A click on a choice of a command's card (R-24). The second of a double click may land on the
/// next question's card, where it answers nothing (specs/1291-alerts, R-41).
#[tauri::command]
#[specta::specta]
pub fn card_command_pick(app: AppHandle, serial: u64, n: u8) {
    if !lock(&app).command.just_armed(Instant::now()) {
        pick_command(&app, serial, n);
    }
}

/// A pick on a command's choice card, by its number from 1: up to 3 to-dos, or the 5 times of a
/// reminder.
fn pick_command(app: &AppHandle, serial: u64, n: u8) {
    let Some(step) = lock(app).command.take_for(serial) else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let next = crate::voice_commands::pick(&app, step, n).await;
        next_command_card(&app, next);
    });
}

/// Changes the command card on screen (`serial`) in place, keeping its step: ⌘K and Show all
/// on a draft's card (spec 381 R-18).
fn change_command_card(app: &AppHandle, serial: u64, change: impl FnOnce(&mut pill::CommandView)) {
    let view = {
        let shared = lock(app);
        if shared.command.current() != Some(serial) {
            return;
        }
        match shared.card.card() {
            Some(pill::Card::Command(view)) if view.serial == serial => view.clone(),
            _ => return,
        }
    };
    let mut view = view;
    change(&mut view);
    show_card(app, pill::Card::Command(view), true);
}

/// ⌘K on a draft's card, or its More button: Open in Gmail (spec 381 R-18).
#[tauri::command]
#[specta::specta]
pub fn card_command_more(app: AppHandle, serial: u64) {
    // The start card of a deep task: its project's tool servers (spec 507 R-67).
    let start = {
        let mut shared = lock(&app);
        let more = matches!(
            shared.card.card(),
            Some(pill::Card::Command(view)) if view.serial == serial && view.more.is_some()
        );
        more.then(|| shared.command.take_for(serial))
    };
    if let Some(step) = start {
        if let Some(step) = step {
            tauri::async_runtime::spawn(async move {
                let next = crate::voice_commands::more(&app, step).await;
                next_command_card(&app, next);
            });
        }
        return;
    }
    change_command_card(&app, serial, pill::draft_more);
}

/// Edit on a draft's card (spec 381 R-17, R-18 as amended, owner, 4 December 2026): the card
/// becomes a To, Subject and Text form, and only now may the pill take focus; the card keys let
/// go, so the form types in the page. ⌘↵ applies (`card_draft_apply`), Esc leaves
/// (`card_draft_edit_cancel`).
#[tauri::command]
#[specta::specta]
pub fn card_draft_edit(app: AppHandle, serial: u64) {
    if !matches!(
        lock(&app).command.step(),
        Some(crate::voice_commands::Step::Mail {
            step: crate::mail_draft::Step::Card(_),
            ..
        })
    ) || lock(&app).command.current() != Some(serial)
    {
        return;
    }
    change_command_card(&app, serial, pill::draft_edit);
    let form = {
        let shared = lock(&app);
        let card = shared.card.card().cloned();
        // Only with the form on screen now: the update may not have shown.
        let on = pill::focus_after(shared.view.as_ref(), card.as_ref());
        if on {
            update_key_holder(|_| pill::KeyHolder::EditForm);
        }
        on
    };
    if !form {
        return;
    }
    hold_card_keys(&app);
    take_keyboard(&app, pill::KeyHolder::EditForm);
}

/// The panel becomes key for `holder`, which has just been given leave.
fn take_keyboard(app: &AppHandle, holder: pill::KeyHolder) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if key_holder() != holder {
            return;
        }
        // Not while a paste into the app in front is on its way (issue 561): the form lets go
        // instead of holding the keyboard on paper (review of PR 568); a click asks again.
        if PASTING.load(Ordering::SeqCst) {
            update_key_holder(|now| now.released(holder));
            settle_on_main(&handle);
            // A question card says so: it was drawn with the keyboard.
            let ask = pill::ask_on(lock(&handle).card.card()).map(|ask| ask.id);
            if let Some(id) = ask {
                draw_ask(&handle, id);
            }
            return;
        }
        if let Ok(panel) = handle.get_webview_panel(PILL) {
            panel.make_key_window();
        }
        // The page as the key panel's first responder, so typing reaches the form with no click
        // (live check of PR 470): the webview's own focus, which never activates the app.
        if let Some(page) = handle.get_webview_window(PILL) {
            let _ = AsRef::<tauri::Webview>::as_ref(&page).set_focus();
        }
    });
}

/// The draft's Edit form as typed (issue 561, Q-3): kept so the draft can be parked with it when
/// a "Hyper, …" command's card takes its place. Only for the draft on screen; nothing leaves the
/// Mac.
#[tauri::command(async)]
#[specta::specta]
pub fn card_draft_typed(app: AppHandle, serial: u64, to: String, subject: String, text: String) {
    let mut shared = lock(&app);
    if shared.command.current() != Some(serial) {
        return;
    }
    shared.draft_buffer = Some(pill::DraftBuffer {
        serial,
        to,
        subject,
        text,
    });
    shared.card_touched = Instant::now();
    // Spec 577 R-12: typed in once, the Draft holds no keys for the rest of it.
    if let Some(pill::Card::Command(view)) = shared.card.card()
        && view.serial == serial
        && let Some(draft) = view.draft.as_deref()
        && !draft.typed
    {
        let mut view = view.clone();
        if let Some(draft) = view.draft.as_mut() {
            draft.typed = true;
        }
        shared.card.show(pill::Card::Command(view), true);
    }
}

/// Leaves the Edit form: the card shows again (a view change, so the pill gives focus back),
/// and holds its keys again.
fn end_edit(app: &AppHandle, view: pill::CommandView) {
    lock(app).draft_buffer = None;
    show_card(app, pill::Card::Command(view), true);
    hold_card_keys(app);
}

/// Esc on a draft's Edit form: the card as it was, nothing changed.
#[tauri::command]
#[specta::specta]
pub fn card_draft_edit_cancel(app: AppHandle, serial: u64) {
    let view = match lock(&app).card.card() {
        Some(pill::Card::Command(view)) if view.serial == serial => view.clone(),
        _ => return,
    };
    let mut view = view;
    pill::draft_edit_cancel(&mut view);
    end_edit(&app, view);
}

/// ⌘↵ on a draft's Edit form: the draft takes the user's To, subject and text, and the card is
/// built again from the arguments ↵ will send (R-18). A refused field keeps the form open and
/// says why.
#[tauri::command]
#[specta::specta]
pub fn card_draft_apply(
    app: AppHandle,
    serial: u64,
    to: String,
    subject: String,
    text: String,
) -> Result<(), String> {
    let gone = || "That draft is no longer on the card".to_owned();
    let card = match lock(&app).command.step_for_mut(serial) {
        Some(crate::voice_commands::Step::Mail {
            step: crate::mail_draft::Step::Card(card),
            ..
        }) => (**card).clone(),
        _ => return Err(gone()),
    };
    // Built first, kept only when it worked (review of PR 470).
    let (edited, view) = crate::mail_draft::apply_edit(&card, &to, &subject, &text, |c| {
        crate::mail_draft::rebuilt(&app, c)
    })?;
    let mut view = {
        let mut shared = lock(&app);
        match shared.command.step_for_mut(serial) {
            Some(crate::voice_commands::Step::Mail {
                step: crate::mail_draft::Step::Card(card),
                ..
            }) => **card = edited,
            _ => return Err(gone()),
        }
        // Spec 577 R-12: typed, restored and the key window carry over, and ⌘↵ counts as
        // typed, so the rebuilt preview never takes its keys back.
        match shared.card.card() {
            Some(pill::Card::Command(old)) if old.serial == serial => {
                pill::draft_rebuilt(old, view, true)
            }
            _ => view,
        }
    };
    view.serial = serial;
    end_edit(&app, view);
    Ok(())
}

/// Open the thread in Gmail from a draft's card (spec 381 R-18); the card stays.
#[tauri::command]
#[specta::specta]
pub fn card_draft_open_thread(app: AppHandle, serial: u64) -> Result<(), String> {
    let card = {
        let shared = lock(&app);
        if shared.command.current() != Some(serial) {
            return Err("That draft is no longer on the card".to_owned());
        }
        match shared.command.step() {
            Some(crate::voice_commands::Step::Mail {
                step: crate::mail_draft::Step::Card(card),
                ..
            }) => (**card).clone(),
            _ => return Err("That draft is no longer on the card".to_owned()),
        }
    };
    crate::mail_draft::open_thread(&app, &card)
}

/// Sizes the panel for `width` and puts it at the bottom centre.
fn place(app: &AppHandle, width: f64) {
    if let Some(window) = app.get_webview_window(PILL) {
        let (x, y) = pill_origin(app, width);
        let _ = window.set_size(Size::Logical(LogicalSize::new(
            width,
            geometry::PILL_SIZE.1,
        )));
        let _ = window.set_position(Position::Logical(LogicalPosition::new(x, y)));
    }
}

/// `HYPERME_PILL_DEMO=done|error|idle|draft`: shows that pill state at launch, for checking its
/// shape and shadow by eye or with `scripts/check-corners.swift` (CONTRIBUTING.md). `draft` shows
/// the draft panel's preview with invented words through the card path a Draft uses (its frame,
/// its place, the key window and hints), with no step armed: no model, connector or network
/// call, and Save does nothing (spec 577 AC-18's look check).
pub fn demo(app: &AppHandle, which: &str) {
    if which == "draft" {
        show_card(
            app,
            pill::Card::Command(crate::mail_draft::demo_view()),
            false,
        );
        return;
    }
    let (kind, label) = match which {
        "error" => ("error", "Speech service failed"),
        "idle" => ("idle", ""),
        _ => ("done", "Pasted · 42 words"),
    };
    show(
        app,
        View {
            kind,
            label: label.to_owned(),
            hide_after_ms: None,
            retry: false,
            undo: None,
        },
    );
}

/// Turns the panel's native shadow on or off. macOS computes it from the panel's pixels when asked,
/// so it is asked again once the page has drawn the new size (after the 180 ms spring); otherwise
/// it would keep the outline of the previous state.
fn shadow(app: &AppHandle, on: bool) {
    if !on {
        on_panel(app, |panel| panel.set_has_shadow(false));
        return;
    }
    on_panel(app, |panel| panel.set_has_shadow(true));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        for ms in [40, 220] {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            on_panel(&app, |panel| panel.as_panel().invalidateShadow());
        }
    });
}

/// The native bubble was built after launch (#602, no screen until then): a panel at rest on the
/// bead settles again, so the bead goes and Hyper is the one bubble (R-45). Anything else on the
/// panel (a dictation, a card) is left alone; it settles the same way when it ends.
pub(crate) fn bubble_built(app: &AppHandle) {
    settle_when(app, |shared| match &shared.view {
        Some(view) => view.kind == "idle",
        None => shared.card.card().is_none(),
    });
}

/// After a state: the bead when "Show while idle" is on, otherwise hidden. With the native bubble
/// (spec 391) the pill's panel is ordered out at rest: the bubble draws itself.
fn settle(app: &AppHandle) {
    settle_for(app, None);
}

/// Settles only while the card `serial` (a key's) is still on screen, checked under the lock
/// that changes the panel (#545); `None` settles whatever is on it.
fn settle_for(app: &AppHandle, serial: Option<u64>) {
    settle_when(app, |shared| shared.card.answers(serial));
}

/// Settles only when `may` holds for what is on the panel, checked under the lock that changes
/// it.
fn settle_when(app: &AppHandle, may: impl FnOnce(&Shared) -> bool) {
    let (show_while_idle, meeting) = {
        let shared = lock(app);
        let meeting = matches!(shared.card.card(), Some(pill::Card::Meeting(_)));
        (shared.show_while_idle, meeting)
    };
    match pill::rest_for(show_while_idle, crate::native_bubble::mac::active()) {
        // At rest on the bead (no native bubble), what waited rises over it (second review of
        // PR 568); emptying the panel lets it rise in `hide_as`.
        Change::Show(view) => {
            // An answer card is closed here, not replaced, so the agent's answer stops too (spec 922,
            // R-13), told before `show_when` would let it end in Chat, and under the same lock.
            let closes = |shared: &Shared| {
                let may = may(shared);
                if may && pill::answer_leaves(shared.card.card(), false).is_some() {
                    crate::chats::cancel_card_answer();
                }
                may
            };
            let shown = show_when(app, view, closes).is_some();
            if shown && meeting {
                rises_after_a_double_click(app);
            } else if shown && !command_after_undo(app) {
                after_kept_panel(app);
                rise_held_when_free(app);
            }
        }
        _ => {
            hide_when(app, may);
        }
    }
}

/// Hides the panel only when `may` holds for what is on it, checked under the lock that changes
/// it (issue 410). Returns whether it hid.
fn hide_when(app: &AppHandle, may: impl FnOnce(&Shared) -> bool) -> bool {
    hide_as(app, false, may)
}

/// Empties the panel when `may` holds. `replaced`: a dictation Hyper draws takes the place of
/// what is on it, so a card leaves as under a pill state ([`card_replaced`]); otherwise the card
/// is closed (spec 271, R-20).
fn hide_as(app: &AppHandle, replaced: bool, may: impl FnOnce(&Shared) -> bool) -> bool {
    let (closed, dropped, keyboard_back, sheet_ended, own, generation, meeting) = {
        let mut shared = lock(app);
        if !may(&shared) {
            return false;
        }
        let own = shared.own.take();
        let meeting = matches!(shared.card.card(), Some(pill::Card::Meeting(_)));
        shared.generation += 1;
        let generation = shared.generation;
        let had_key = panel_may_become_key();
        let sheet_ended = set_view(&mut shared, None);
        shared.question_card = false;
        // Spec 577 R-8a: a Draft on its way back is parked again, never dropped with the panel.
        let dropped = take_step(app, &mut shared, None);
        let (closed, unfinished) = if replaced {
            (None, card_replaced(&mut shared))
        } else {
            (shared.card.clear(), false)
        };
        // Spec 271, R-23: an answer still streaming stops with its card, closed or replaced,
        // under this lock, so it can never stop an answer whose card shows after it (#596).
        let closed = pill::answer_leaves(closed.as_ref(), false);
        if closed.is_some() {
            crate::chats::cancel_card_answer();
        } else if unfinished {
            crate::chats::replace_card_answer();
        }
        (
            closed,
            dropped,
            had_key && !panel_may_become_key(),
            sheet_ended,
            own,
            generation,
            meeting,
        )
    };
    // A card that rose on its own and left without an answer: its mark (spec 391, R-31).
    own_left(app, own.as_ref());
    if sheet_ended {
        // Spec 1049, 5.1: nothing takes the native panel's place, so it fades out; a card that
        // rises below ends the fade first (`make_way`).
        crate::quick_panel::mac::close(app, generation, false);
        crate::native_bubble::mac::sync_sheet(app);
    }
    // The sheet closed while its box had the cursor (review of PR 461), or the card under an
    // Edit form went: with the native bubble the empty panel stays ordered in, so it must give
    // up key status itself.
    if keyboard_back {
        give_keyboard_back(app);
    } else if sheet_ended && crate::quick_panel::mac::enabled() {
        // The native panel stays on screen while it fades, so a keyboard it still had, with no
        // holder left, would go to it: passed on now, as hiding it did.
        let _ = app.run_on_main_thread(native_key_back);
    }
    if let Some(step) = dropped {
        crate::voice_commands::dropped(app, step);
    }
    // Spec 271, R-20: with Keep chats off, an answer's thread goes with its card (its stream
    // stopped above).
    if let Some(pill::AnswerLeaves::Closed { thread }) = closed {
        card_thread_gone(app, thread);
    }
    // The page stops drawing the voice, so nothing runs while the pill is hidden. In the order
    // the shows and hides took the panel's lock (#707): a card shown after this hide is never
    // hidden by it, nor painted over by a card shown before it.
    paint_hidden(app, generation);
    if crate::native_bubble::mac::active() {
        // Spec 391, R-52: the empty panel stays on screen, at the pill's size beside the bubble,
        // so no invisible card-sized window is left and the next pill shows at once.
        place(app, geometry::PILL_SIZE.0);
    }
    sync_panel(app);
    if meeting && !replaced {
        rises_after_a_double_click(app);
        return true;
    }
    if command_after_undo(app) {
        return true;
    }
    // Last, so nothing above hides the card it shows (review of PR 535). Issue 561: what waited
    // for the sheet or a card a dictation left on screen (its message, a parked draft, a
    // fallback notice) rises once the panel is empty for good; a card held while the sheet was
    // open or a Draft showed or was parked rises once none is (spec 577 R-8f).
    let paused = crate::tasks::alerts_paused(app);
    let freed = {
        let shared = lock(app);
        pill::panel_freed(
            sheet_ended,
            !replaced,
            shared.busy,
            shared.panel.card_message.is_some()
                || shared.gave_way.is_some()
                || !shared.stopped.is_empty(),
            draft_parked(&shared),
            shared.draft_writes.run_view().is_some(),
            shared.fallback_notice.is_some(),
            pill::any_held(&shared.held, paused),
        )
    };
    match freed {
        // A held card may no longer apply, and then the panel is still free for what waited behind
        // it, a deep task's run or question included; with the card up this does nothing.
        Some(pill::Freed::Held) => {
            rise_held(app);
            after_kept_panel(app);
        }
        Some(pill::Freed::Kept) if !after_kept_panel(app) => rise_held_when_free(app),
        Some(pill::Freed::Kept) | None => {}
    }
    true
}

/// The panel is free again (issue 561): what waited rises, one thing at a time and only with no
/// dictation running and neither the sheet nor a card on the panel. First a dictation's message a
/// card kept (Q-1), then a draft a command's card parked (Q-3), back in its Edit form with the
/// edits but without the keyboard until it is clicked, so a timer never takes the user's typing
/// (reviews of PR 568), then an edit's text an alert took the place of (spec 1291 R-6), then a
/// waiting fallback notice. Before them all, that a recording stopped (spec 1293). Returns whether
/// something showed.
fn after_kept_panel(app: &AppHandle) -> bool {
    if show_stopped(app) {
        return true;
    }
    enum Rises {
        Message(View),
        Draft(Box<(pill::CommandView, Option<crate::voice_commands::Step>)>),
        Text(pill::Card),
        Run(Box<pill::CommandView>),
        Notice(pill::Card),
    }
    let rises = {
        let mut shared = lock(app);
        let kind = shared.view.as_ref().map(|v| v.kind);
        // Spec 577 R-7c, A5: the parked Draft's own writing state gives way to it.
        let parked = shared.parked_draft.is_some();
        let pick = pill::kept_pick(
            shared.busy,
            kind,
            parked && writing_shown(&shared),
            shared.panel.card_message.is_some(),
            parked,
            shared.gave_way.is_some(),
            shared.draft_writes.run_view().is_some(),
            shared.fallback_notice.is_some(),
        );
        let Some(pick) = pick else {
            return false;
        };
        shared.draft_buffer = None;
        match pick {
            pill::Kept::Message => match shared.panel.card_message.take() {
                Some(message) => Rises::Message(message),
                None => return false,
            },
            pill::Kept::Draft => {
                let Some((step, mut view)) = shared.parked_draft.take() else {
                    return false;
                };
                // Armed under the same lock that saw no dictation, so a key-down in between
                // cannot drop the parked step (second review of PR 568). Until its show takes
                // the panel it is `restoring`: the mark and "parked behind its writing state"
                // stay, and a command card armed in between parks it again (spec 577 R-8a).
                let (serial, replaced) = shared.command.arm(step);
                view.serial = serial;
                if let Some(step) = shared.command.step_for_mut(serial) {
                    step.shows(Instant::now());
                }
                shared.restoring = Some((serial, view.clone()));
                Rises::Draft(Box::new((view, replaced)))
            }
            // It stays kept until its show takes the panel.
            pill::Kept::Text => match shared.gave_way.clone() {
                Some(card) => Rises::Text(card),
                None => return false,
            },
            pill::Kept::Run => match shared.draft_writes.run_view() {
                Some(view) => Rises::Run(Box::new(view)),
                None => return false,
            },
            pill::Kept::Notice => match shared.fallback_notice.take() {
                Some(card) => Rises::Notice(card),
                None => return false,
            },
        }
    };
    match rises {
        Rises::Message(view) => show(app, view),
        Rises::Draft(draft) => {
            let (view, replaced) = *draft;
            if let Some(step) = replaced {
                crate::voice_commands::dropped(app, step);
            }
            let serial = view.serial;
            let card = pill::Card::Command(view.clone());
            // Only on an empty panel or over its own writing state (spec 577 R-7c, A5, W1).
            // Refused after all (a key-down or another card came in between): parked again,
            // edits kept (second review of PR 568).
            // And only while it is still this restore: one consumed in the gap (`take_step`,
            // `draft_asked`) shows nothing, so no card is left without its step.
            let free = |shared: &Shared| {
                shared
                    .restoring
                    .as_ref()
                    .is_some_and(|(restoring, _)| *restoring == serial)
                    && match shared.card.card() {
                        None => {
                            shared.view.as_ref().map(|v| v.kind) != Some(crate::sheet_panel::KIND)
                        }
                        Some(_) => writing_shown(shared),
                    }
            };
            let shown =
                show_card_as(app, card, false, false, None, free, |_| {}) == CardFate::Shown;
            let refused = {
                let mut shared = lock(app);
                let mine = shared
                    .restoring
                    .take_if(|(restoring, _)| *restoring == serial)
                    .is_some();
                if shown {
                    // It took the panel: the slot is empty for good.
                    if mine {
                        shared.draft_writes.unparked();
                        parked_changed(app, &shared, false);
                    }
                    None
                } else {
                    // Parked again as it was (its mark unchanged, still behind its writing state),
                    // unless a command card armed meanwhile already parked it.
                    match shared.command.take_for(serial) {
                        Some(step) => park(app, &mut shared, step, view, false),
                        None => None,
                    }
                }
            };
            if let Some(step) = refused {
                crate::voice_commands::dropped(app, step);
            }
        }
        Rises::Text(card) => {
            let free = |shared: &Shared| {
                shared.card.card().is_none()
                    && shared.view.as_ref().map(|v| v.kind) != Some(crate::sheet_panel::KIND)
            };
            show_card_as(app, card, false, false, None, free, |_| {});
        }
        Rises::Run(mut view) => {
            // Spec 507 R-45: it came back by itself, so it holds no keys: an Esc meant for the
            // app he is in does not stop the run. Its button does.
            view.keys_until = std::num::NonZeroU64::new(1);
            let free = |shared: &Shared| {
                shared.draft_writes.run_view().is_some()
                    && shared.card.card().is_none()
                    && shared.view.as_ref().map(|v| v.kind) != Some(crate::sheet_panel::KIND)
            };
            let card = pill::Card::Command(*view);
            show_card_as(app, card, false, false, None, free, |_| {});
        }
        Rises::Notice(card) => show_card(app, card, false),
    }
    true
}

/// Takes the command step for whatever replaces its card, under the lock (issue 561, Q-3; spec
/// 577 R-8, R-8a). Every path that replaces or empties the panel takes the step here, so none
/// drops a Draft by mistake: a Draft on its way back (`restoring`) is always parked again, and
/// the Draft on screen, in its preview or its Edit form with what was typed, is parked when
/// `shown_parks` is `Some(quietly)` (the sheet, another card; `quietly` when he called it,
/// R-8e). `restoring` is consumed either way. Returns the step to drop, if any.
fn take_step(
    app: &AppHandle,
    shared: &mut Shared,
    shown_parks: Option<bool>,
) -> Option<crate::voice_commands::Step> {
    let current = shared.command.current();
    let restoring = shared
        .restoring
        .take()
        .filter(|(serial, _)| Some(*serial) == current)
        .map(|(_, view)| view);
    let (parked, quietly) = match shown_parks {
        Some(quietly) => (
            pill::parked_draft(shared.card.card(), current, shared.draft_buffer.as_ref())
                .or(restoring),
            quietly,
        ),
        None => (restoring, false),
    };
    // The one place a step is taken to replace its card.
    let step = shared.command.take()?;
    leaves(app, shared, step, parked, quietly)
}

/// The card of `step` is replaced: parks its Draft, `on_card` or the quick draft a deep one leaves
/// (spec 507 R-45), or returns the step to drop.
fn leaves(
    app: &AppHandle,
    shared: &mut Shared,
    step: crate::voice_commands::Step,
    on_card: Option<pill::CommandView>,
    quietly: bool,
) -> Option<crate::voice_commands::Step> {
    match crate::deep_draft::parks(step, on_card) {
        Ok((step, view)) => park(app, shared, step, view, quietly),
        Err(step) => Some(*step),
    }
}

/// Parks a draft's step and card, unless a draft is parked already: that one is never dropped
/// (spec 577 R-5a), and this one's step is returned to be dropped. `quietly`: parked by the
/// user's own action, so Hyper's mark lights without the moment (R-8e); a Draft that finished
/// while he was elsewhere (R-7c, R-7d) plays it.
fn park(
    app: &AppHandle,
    shared: &mut Shared,
    step: crate::voice_commands::Step,
    view: pill::CommandView,
    quietly: bool,
) -> Option<crate::voice_commands::Step> {
    shared.draft_buffer = None;
    let refused = pill::park_into(&mut shared.parked_draft, (step, view)).map(|(step, _)| step);
    parked_changed(app, shared, quietly);
    refused
}

/// Hyper's waiting mark follows the parking slot (spec 577 R-8e, AC-9): the parked Draft's key
/// while it is parked, nothing once it comes back or ends. Under the lock that changed the slot,
/// so two changes reach the mark in their order.
fn parked_changed(app: &AppHandle, shared: &Shared, quietly: bool) {
    let parked = shared.parked_draft.as_ref().map(|(step, _)| step);
    crate::waiting_mark::parked(app, crate::mail_draft::parked_mark(parked), quietly);
}

/// Whether a Draft is parked, or on its way back from the slot (`restoring`): either way it is
/// open (spec 577 R-5) and cards that rise on their own wait (R-8f).
fn draft_parked(shared: &Shared) -> bool {
    shared.parked_draft.is_some()
        || shared
            .restoring
            .as_ref()
            .is_some_and(|(serial, _)| shared.command.current() == Some(*serial))
}

/// Whether a Draft is parked, for the rig's `/rig/marks` (spec 975 R-16): [`draft_parked`] read
/// behind the runtime's lock, never worked out a second time.
#[cfg(feature = "rig")]
pub(crate) fn draft_is_parked(app: &AppHandle) -> bool {
    draft_parked(&lock(app))
}

/// Whether the card on the panel is a Draft's "Writing a draft…" state (spec 577 R-7c, R-15c).
/// One Draft is written at a time (R-5), so it is the writing state of the write in flight.
fn writing_shown(shared: &Shared) -> bool {
    matches!(shared.card.card(), Some(pill::Card::Command(view)) if pill::is_writing(view))
}

/// Whether a pill view or a card is on the panel: changed with `Shared::view` (`set_view`) and
/// read by `sync_panel` on the main thread, without the lock (Tauri runs a main-thread task at
/// once when it is asked from the main thread, which may hold the lock).
static PANEL_SHOWING: AtomicBool = AtomicBool::new(false);

/// Whether the pill's page draws anything ([`pill::page_draws`]): changed with `Shared::view`
/// and read by `sync_panel` for the panel's mouse setting only. Unlike [`PANEL_SHOWING`] it is
/// false while the native quick panel is the slot's sheet, which the keyboard rules still count.
static PAGE_DRAWS: AtomicBool = AtomicBool::new(false);

/// Whether the quick sheet is on the panel, changed with `Shared::view` and read on the main
/// thread without the lock, so the bubble's "sheet open" follows what shows whatever order the
/// queued updates run in (as `sync_panel` does for the panel).
static SHEET_SHOWING: AtomicBool = AtomicBool::new(false);

pub(crate) fn sheet_showing() -> bool {
    SHEET_SHOWING.load(Ordering::SeqCst)
}

/// Whether a card or a pill state shows, in the native quick panel's place
/// ([`crate::quick_panel::takes_place`]): changed with `Shared::view` and read by the panel's
/// close on the main thread, without the lock.
static PLACE_TAKEN: AtomicBool = AtomicBool::new(false);

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn place_taken() -> bool {
    PLACE_TAKEN.load(Ordering::SeqCst)
}

/// Returns whether the quick sheet ended: it was on the panel and another view (or nothing)
/// takes its place. Its keys go at once; the caller tells the bubble once the lock is released.
fn set_view(shared: &mut Shared, view: Option<View>) -> bool {
    // Security review of PR 470: every view change ends a draft Edit form's leave to take the
    // keyboard; only `card_draft_edit` gives it again, once its form is on screen. The ask box
    // keeps the cursor until the sheet ends (below). The caller hands key status back.
    update_key_holder(|holder| holder.after_view_change());
    // Spec 577 R-21: the key window's timer goes with its card; a new card arms its own
    // (`hold_card_keys`).
    if view.as_ref().is_none_or(|v| v.kind != "card")
        && let Some(timer) = shared.key_window.take()
    {
        timer.abort();
    }
    PANEL_SHOWING.store(view.is_some(), Ordering::SeqCst);
    PAGE_DRAWS.store(
        pill::page_draws(
            view.as_ref().map(|v| v.kind),
            crate::quick_panel::mac::enabled(),
        ),
        Ordering::SeqCst,
    );
    // Spec 391, R-3: whatever opens beside the native bubble (a pill, a card, the sheet) takes
    // its hover label away (review of PR 456).
    if view.is_some() {
        crate::bubble::mac::dismiss_any();
    }
    SHEET_SHOWING.store(
        crate::sheet_panel::closes(view.as_ref().map(|v| v.kind)),
        Ordering::SeqCst,
    );
    PLACE_TAKEN.store(
        crate::quick_panel::takes_place(view.as_ref().map(|v| v.kind)),
        Ordering::SeqCst,
    );
    let ended = crate::sheet_panel::ended(
        shared.view.as_ref().map(|v| v.kind),
        view.as_ref().map(|v| v.kind),
    );
    if ended {
        shared.sheet_keys.card_gone();
        set_ask_cursor(shared, false);
        // The microphone's dictation has no key held to end it: the sheet going ends it, as
        // releasing the key would, and its words are only copied (R-23, `words_go`).
        if shared.panel.box_mic
            && let Some(events) = &shared.events
        {
            // Held: the key-up ends it; hands-free: the stop button's event (review of the
            // microphone). Each is ignored in the other hold.
            let _ = events.try_send(Event::KeyUp);
            let _ = events.try_send(Event::Stop);
        }
    }
    shared.view = view;
    ended
}

/// Who may make the pill's panel key (`pill::KeyHolder`): only the sheet's ask box while it has
/// the cursor (spec 391, R-24, AC-2), or a draft's Edit form while it is open (spec 381 R-18,
/// owner, 4 December 2026). Changed under the lock, read by the panel's class on the main
/// thread without it.
static KEY_HOLDER: AtomicU8 = AtomicU8::new(pill::KeyHolder::Nobody as u8);

fn key_holder() -> pill::KeyHolder {
    pill::KeyHolder::from_u8(KEY_HOLDER.load(Ordering::SeqCst))
}

/// The claims on the keyboard, for a paste that need not ask the main thread (issue 1266).
static KEY_CLAIMS: pill::KeyClaims = pill::KeyClaims::new();

/// Changes the holder; called only with the lock held, so read and store do not race. A holder is
/// a claim, counted on both sides of the store (issue 1266, [`pill::KeyClaims::claim`]).
fn update_key_holder(change: impl FnOnce(pill::KeyHolder) -> pill::KeyHolder) {
    let holder = change(key_holder());
    let claims = holder != pill::KeyHolder::Nobody;
    if claims {
        KEY_CLAIMS.claim();
    }
    KEY_HOLDER.store(holder as u8, Ordering::SeqCst);
    if claims {
        KEY_CLAIMS.claim();
    }
}

/// The pill panel's `canBecomeKeyWindow` (`main.rs`).
fn panel_may_become_key() -> bool {
    key_holder() != pill::KeyHolder::Nobody
}

/// Whether the quick panel's ask box holds the cursor (`on`) or not, now: read on the main thread
/// without the lock.
pub(crate) fn ask_box_is(on: bool) -> bool {
    key_holder().ask_box_is(on)
}

fn set_ask_cursor(shared: &mut Shared, on: bool) {
    shared.ask_cursor = on;
    update_key_holder(|holder| {
        if on {
            pill::KeyHolder::AskBox
        } else {
            holder.released(pill::KeyHolder::AskBox)
        }
    });
}

/// The ask box was clicked, or the sheet opened by the shortcut (R-6, R-24): the box takes the
/// cursor, the sheet's keys let go so none is taken while it has it (AC-10), and the pill's panel
/// becomes key without activating the app (the panel is non-activating). Refused unless the
/// sheet is open.
pub fn ask_take_cursor(app: &AppHandle) -> Result<(), String> {
    claim_ask_cursor(app)?;
    // Spec 1049 AC-2: the native panel's box takes the keyboard (`hm_panel_focus_box`); the
    // pill's panel stays as it is.
    if crate::quick_panel::mac::enabled() {
        crate::quick_panel::mac::focus_box(app, true);
        return Ok(());
    }
    on_panel(app, |panel| {
        // Checked again on the main thread: the sheet may have gone since, or a paste into the
        // app in front may be on its way (issue 561).
        if panel_may_take_key() {
            panel.make_key_window();
        }
    });
    Ok(())
}

/// The ask box's claim on the cursor, under the lock (R-24): refused unless the sheet is open;
/// otherwise the box holds the keyboard (`KeyHolder`, `field_has_keyboard`), the sheet's quiet
/// minutes restart and its keys let go. The native panel's `ask_focus` asks this before Rust
/// answers with `focus_box` (spec 1049 AC-2).
pub(crate) fn claim_ask_cursor(app: &AppHandle) -> Result<(), String> {
    let mut shared = lock(app);
    if !crate::sheet_panel::box_may_take_cursor(shared.view.as_ref().map(|v| v.kind)) {
        return Err("The ask box is on the open quick sheet".to_owned());
    }
    set_ask_cursor(&mut shared, true);
    shared.sheet_touched = Instant::now();
    shared.sheet_keys.let_go();
    Ok(())
}

/// A dictation runs (spec 1049 7.6): the native box's ↵ waits while one asked for has had no
/// phase yet, as the web box's `awaitingPhase`: the microphone's from its click, before the
/// engine's first status sets `busy` (#1329).
pub fn dictation_busy(app: &AppHandle) -> bool {
    let shared = lock(app);
    shared.busy || shared.panel.box_mic
}

/// A voice command is on screen, at work or waiting for the user.
pub fn command_on_screen(app: &AppHandle) -> bool {
    matches!(lock(app).card.card(), Some(pill::Card::Command(_)))
}

/// A click on the ask box's microphone (spec 391, R-16, R-23): on the open sheet with nothing
/// running, the box takes the cursor and a dictation starts into it, sent where the hotkey's
/// key-down goes; a second click sends the key-up, as releasing the key would. `cancel` (Esc in
/// the box) cancels a dictation into the box instead. Hands-free and the key's own rules are
/// the engine's, unchanged. Returns whether a dictation started.
pub fn ask_mic(app: &AppHandle, cancel: bool) -> Result<bool, String> {
    use crate::sheet_panel::{Mic, mic_click};
    let (mic, ours, events) = {
        let shared = lock(app);
        let ours = shared.panel.box_mic
            || shared.panel.dictation_target == crate::sheet_panel::Target::AskBox;
        (
            mic_click(shared.view.as_ref().map(|v| v.kind), shared.busy, ours),
            ours,
            shared.events.clone(),
        )
    };
    let Some(events) = events else {
        return Err("Dictation is not ready yet".to_owned());
    };
    if cancel {
        if ours {
            let _ = events.try_send(Event::Esc);
        }
        return Ok(false);
    }
    match mic {
        Mic::Start => {
            let had_cursor = lock(app).ask_cursor;
            ask_take_cursor(app)?;
            // Refused after all (a dictation or a close came since, or the engine's queue is
            // full): the cursor goes back only if this call took it (review of the microphone).
            let refuse = |message: &str| {
                if !had_cursor {
                    ask_release(app, false);
                }
                Err(message.to_owned())
            };
            {
                let mut shared = lock(app);
                if shared.busy || shared.panel.box_mic || !shared.ask_cursor {
                    drop(shared);
                    return refuse("Hyper is busy; try again");
                }
                shared.panel.box_mic = true;
            }
            if events.try_send(Event::KeyDown).is_err() {
                lock(app).panel.box_mic = false;
                return refuse("HyperMe is busy; try again");
            }
            Ok(true)
        }
        Mic::Stop => {
            // Held (the microphone's, or the key's): the key-up ends it. Hands-free: the stop
            // button's event ends it. Each is ignored in the other hold, and once it is writing.
            let _ = events.try_send(Event::KeyUp);
            let _ = events.try_send(Event::Stop);
            Ok(false)
        }
        Mic::Busy => Err("Hyper is still busy with a dictation".to_owned()),
        Mic::NoSheet => Err("The ask box is on the open quick sheet".to_owned()),
    }
}

/// Esc in the box, or the box let go (R-24): the keyboard goes back to the app that had it, and
/// the sheet still open takes its keys again (R-25).
pub fn ask_release(app: &AppHandle, escape: bool) {
    let generation = {
        let mut shared = lock(app);
        if !shared.ask_cursor {
            return;
        }
        set_ask_cursor(&mut shared, false);
        shared.generation
    };
    // Esc went into HyperMe's own box, not the app in front: the sheet's keys come back held,
    // not released (review of PR 461, AC-10). Any other release (a click elsewhere, ⌘Tab away)
    // keeps the typing guard, so the sheet never takes a key meant for another app.
    if escape {
        hyperme_platform::card_keys::forget_typing();
        let mut shared = lock(app);
        // The microphone's dictation may not have said anything yet (#1329).
        shared.sheet_keys_after = shared.busy || shared.panel.box_mic;
    }
    give_keyboard_back(app);
    hold_sheet_keys(app, generation);
}

/// Spec 1049 5.4, 5.6, R-14a: whether the ⋯ menu's opening and closing move the sheet's keys
/// ([`panel_menu_keys`]): only while the sheet (`view`) shows and the ask box does not have the
/// cursor (`ask_cursor`), whose keys stay the box's.
fn menu_moves_keys(view: Option<&str>, ask_cursor: bool) -> bool {
    crate::sheet_panel::closes(view) && !ask_cursor
}

/// Spec 1049 5.4, 5.6: the native panel's ⋯ menu shows (`shown`): the sheet's keys let go, so the
/// menu gets ↑ ↓ ↵ and Esc (Esc closes the menu, not the panel), as they do for the ask box; it
/// closed: they are held again, the keys pressed in HyperMe's own menu not counting as typing.
/// Nothing once the sheet has gone, or while the ask box has the cursor.
pub fn panel_menu_keys(app: &AppHandle, shown: bool) {
    let generation = {
        let mut shared = lock(app);
        if !menu_moves_keys(shared.view.as_ref().map(|v| v.kind), shared.ask_cursor) {
            return;
        }
        if shown {
            shared.sheet_keys.let_go();
            return;
        }
        shared.generation
    };
    hyperme_platform::card_keys::forget_typing();
    hold_sheet_keys(app, generation);
}

/// Gives the keyboard back to the app in front: the key window, now unable to become key again,
/// is ordered out. The app was never activated, so the window server hands key status back to its
/// window, with its selection and cursor as they were. While something shows, that window is an
/// unseen one that took key status from the panel, so the sheet never flashes (issue 606).
fn give_keyboard_back(app: &AppHandle) {
    // Spec 1049: the native panel's box lets go and the panel may no longer become key (nothing
    // while it is closed); then, queued after it on the main thread, the native panel still key
    // passes the keyboard on by the same catcher as the pill's panel (review of slice 2, item 3).
    crate::quick_panel::mac::focus_box(app, false);
    if crate::quick_panel::mac::enabled() {
        let _ = app.run_on_main_thread(native_key_back);
    }
    on_panel(app, |panel| {
        let window: &tauri_nspanel::NSWindow = panel.as_panel();
        let showing = PANEL_SHOWING.load(Ordering::SeqCst);
        match pill::key_back(panel_may_become_key(), window.isKeyWindow(), showing) {
            pill::KeyBack::Nothing => {}
            pill::KeyBack::PassOn => pass_key_on(),
            pill::KeyBack::Reorder => {
                panel.hide();
                // Back in as `sync_panel` would leave it (the empty panel stays beside the
                // native bubble, R-52), so the outcome does not depend on a sync queued after
                // this one.
                let native = crate::native_bubble::mac::active();
                let draws = PAGE_DRAWS.load(Ordering::SeqCst);
                pill::apply_sync(&PillPanel(panel), pill::panel_sync(draws, native));
            }
        }
    });
    // Queued last: the panels have let go by then.
    settle_key_claims(app);
}

/// Main thread only (AppKit). The native quick panel ("Quick panel", spec 1049) still key after
/// its box let go: the keyboard goes back to the app in front (`pass_key_on`). Nothing when
/// another of HyperMe's windows, or none, is key, or the box took the cursor again meanwhile.
fn native_key_back() {
    use tauri_nspanel::objc2::MainThreadMarker;
    use tauri_nspanel::objc2_app_kit::NSApplication;
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let key = NSApplication::sharedApplication(mtm).keyWindow();
    let native = key.is_some_and(|w| w.title().to_string() == crate::quick_panel::TITLE);
    if pill::native_key_back(key_holder(), native) == pill::KeyBack::PassOn {
        pass_key_on();
    }
}

thread_local! {
    /// The unseen window `pass_key_on` uses, made once on the main thread.
    static KEY_CATCHER: std::cell::OnceCell<
        tauri_nspanel::objc2::rc::Retained<tauri_nspanel::NSPanel>,
    > = const { std::cell::OnceCell::new() };
}

/// Main thread only (AppKit). An invisible non-activating panel takes key status from the pill's
/// panel and is ordered out at once, so the window server hands it on to the app in front, as it
/// does when the pill's own panel is ordered out, without the pill's panel leaving the screen.
fn pass_key_on() {
    use tauri_nspanel::objc2::{MainThreadMarker, MainThreadOnly};
    use tauri_nspanel::objc2_app_kit::{
        NSBackingStoreType, NSWindowCollectionBehavior, NSWindowStyleMask,
    };
    use tauri_nspanel::{NSPanel, NSPoint, NSRect, NSSize};
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    KEY_CATCHER.with(|cell| {
        let catcher = cell.get_or_init(|| {
            let catcher = NSPanel::initWithContentRect_styleMask_backing_defer(
                NSPanel::alloc(mtm),
                NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1.0, 1.0)),
                // Titled, so it may become key; non-activating, so HyperMe stays inactive; a
                // utility panel, so Stage Manager does not count it as one of HyperMe's windows.
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::NonactivatingPanel
                    | NSWindowStyleMask::UtilityWindow,
                NSBackingStoreType::Buffered,
                false,
            );
            catcher.setAlphaValue(0.0);
            catcher.setIgnoresMouseEvents(true);
            catcher.setHasShadow(false);
            catcher.setHidesOnDeactivate(false);
            catcher.setExcludedFromWindowsMenu(true);
            // As the pill's panel: on the current Space and over full-screen apps, so ordering
            // it in never switches Spaces.
            catcher.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );
            catcher
        });
        catcher.orderFrontRegardless();
        catcher.makeKeyWindow();
        catcher.orderOut(None);
    });
}

/// Whether a field of the pill's panel (the ask box, a draft's Edit form) holds the keyboard
/// now: the panel is key, so a copy of the selection would read HyperMe's own page.
pub fn field_has_keyboard() -> bool {
    key_holder() != pill::KeyHolder::Nobody
}

/// A field that holds the keyboard on paper while the panel is not key (the user clicked into
/// another app): it lets go, as its blur would have (review of PR 568).
fn release_stale_field(app: &AppHandle) {
    match key_holder() {
        pill::KeyHolder::AskBox => ask_release(app, false),
        pill::KeyHolder::EditForm => {
            let shared = lock(app);
            update_key_holder(|holder| holder.released(pill::KeyHolder::EditForm));
            drop(shared);
            settle_key_claims(app);
        }
        pill::KeyHolder::AskCard => {
            let id = pill::ask_on(lock(app).card.card()).map(|ask| ask.id);
            if let Some(id) = id {
                deep_ask_blur(app.clone(), id);
            }
        }
        pill::KeyHolder::Nobody => {}
    }
}

/// The draft's Edit form lost the keyboard to another app (the page's window blur; review of
/// PR 568): it lets go, so a dictation goes to that app. A click back into the form asks for
/// it again (`card_draft_edit`).
#[tauri::command(async)]
#[specta::specta]
pub fn card_draft_blur(app: AppHandle, serial: u64) {
    let shared = lock(&app);
    if shared.command.current() == Some(serial) {
        update_key_holder(|holder| holder.released(pill::KeyHolder::EditForm));
    }
    drop(shared);
    settle_key_claims(&app);
}

/// The field on the pill's panel that holds the keyboard now, as a dictation's target (`App` for
/// none).
fn held_field() -> crate::sheet_panel::Target {
    use crate::sheet_panel::Target;
    match key_holder() {
        pill::KeyHolder::AskBox => Target::AskBox,
        pill::KeyHolder::EditForm => Target::EditForm,
        pill::KeyHolder::AskCard => Target::AskCard,
        pill::KeyHolder::Nobody => Target::App,
    }
}

/// Set while a dictation's words are being pasted into the app in front: the pill's panel may not
/// become key then, so a click on the ask box or Edit in that moment never catches the ⌘V
/// (issue 561). Read by the panel's class on the main thread.
static PASTING: AtomicBool = AtomicBool::new(false);

/// The pill panel's `canBecomeKeyWindow` (`main.rs`) and the guard before making it key: a field
/// holds the keyboard and no paste is on its way to the app in front.
pub(crate) fn panel_may_take_key() -> bool {
    panel_may_become_key() && !PASTING.load(Ordering::SeqCst)
}

/// Whether the native panel's ask box may take the keyboard now (issue 1266 AC-4), checked on the
/// main thread as it is about to: the native panel does not ask [`panel_may_take_key`].
/// `key_already`: that panel is the key window.
pub(crate) fn box_may_take_key(key_already: bool) -> bool {
    pill::box_may_take_key(key_holder(), PASTING.load(Ordering::SeqCst), key_already)
}

/// The native box was refused the keyboard ([`box_may_take_key`]): it takes it once the paste is
/// over, if it still holds it, so ⌥Space right after a dictation still puts the cursor in it. A
/// claim let go meanwhile gets nothing.
pub(crate) fn box_takes_key_later(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        if box_waits_out_the_paste(|| PASTING.load(Ordering::SeqCst), key_holder).await {
            crate::quick_panel::mac::focus_box(&app, true);
        }
    });
}

/// Waits until nothing is `pasting`; whether the box still holds the keyboard then.
async fn box_waits_out_the_paste(
    pasting: impl Fn() -> bool,
    holder: impl Fn() -> pill::KeyHolder,
) -> bool {
    while pasting() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    holder() == pill::KeyHolder::AskBox
}

/// Counts the pastes, so the guard of an older one never ends a newer one's.
static PASTES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How long the guard outlasts the paste: the ⌘V is posted, not yet delivered, when the paste
/// returns.
const PASTE_SETTLE: Duration = Duration::from_millis(150);

/// Marks a paste into the app in front as running or over (`FieldInserter`). The end takes
/// effect after [`PASTE_SETTLE`], unless another paste began meanwhile.
pub fn pasting(on: bool) {
    let count = PASTES.fetch_add(1, Ordering::SeqCst) + 1;
    if on {
        PASTING.store(true, Ordering::SeqCst);
        #[cfg(feature = "rig")]
        crate::rig::hold_main_now();
        return;
    }
    let settle = PASTE_SETTLE;
    #[cfg(feature = "rig")]
    let settle = settle + crate::rig::keep_pasting();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(settle).await;
        if PASTES.load(Ordering::SeqCst) == count {
            PASTING.store(false, Ordering::SeqCst);
        }
    });
}

/// Which of HyperMe's panels is the key window now: the pill's, and the native quick panel
/// (spec 1049), whose ask box is on its own window.
#[derive(Debug, Clone, Copy)]
struct PanelsKey {
    pill: bool,
    native: bool,
}

impl PanelsKey {
    /// Whether either panel is key, so a paste would land in HyperMe (issue 561).
    fn any(self) -> bool {
        self.pill || self.native
    }
}

/// Whether one of HyperMe's panels (the pill's, or the native quick panel) is the key window now
/// (issue 561), so a paste would land in it: `false` at once while no field of HyperMe's can have
/// made one key ([`KEY_CLAIMS`], issue 1266), so a dictation at rest never waits on the main
/// thread; otherwise asked there. Not knowing (no answer in time) counts as key, so the words are
/// only copied.
async fn panel_key_now(app: AppHandle) -> bool {
    panels_key_now(app).await.any()
}

/// Each panel's key state, as [`panel_key_now`] asks it; not knowing counts as key for both. While
/// a field holds the keyboard the claims are never settled, so the main thread is always asked,
/// behind the call that makes its panel key.
async fn panels_key_now(app: AppHandle) -> PanelsKey {
    // Issue 561: a rig build may say which panel is key (`POST /rig/panels-key`), so a test
    // reaches a key panel while no field of HyperMe's holds the keyboard.
    #[cfg(feature = "rig")]
    if let Some((pill, native)) = crate::rig::panels_key() {
        return PanelsKey { pill, native };
    }
    panels_key_when(KEY_CLAIMS.settled(), async move {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let handle = app.clone();
        app.run_on_main_thread(move || {
            let _ = tx.send(settle_on_main(&handle));
        })
        .ok()?;
        rx.await.ok()
    })
    .await
}

/// Main thread only (AppKit): which panels are key; the native one also while it waits for the drop
/// of a drag to become key.
fn panels_key_on_main(app: &AppHandle) -> PanelsKey {
    use tauri_nspanel::NSWindow;
    let pill = app
        .get_webview_panel(PILL)
        .map(|panel| {
            let window: &NSWindow = panel.as_panel();
            window.isKeyWindow()
        })
        .unwrap_or(false);
    let native = crate::quick_panel::mac::key_on_main();
    PanelsKey { pill, native }
}

/// Main thread only: which panels are key, and the claims so far settled when neither is and no
/// field holds the keyboard (issue 1266). The count is read first, then the panels and the holder,
/// so a claim made meanwhile stays open.
fn settle_on_main(app: &AppHandle) -> PanelsKey {
    let count = KEY_CLAIMS.count();
    let keys = panels_key_on_main(app);
    KEY_CLAIMS.settle(count, key_holder(), keys.any());
    keys
}

/// Queues [`settle_on_main`], after a field let go of the keyboard. One that never runs costs the
/// next paste a question to the main thread, no more.
fn settle_key_claims(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        settle_on_main(&handle);
    });
}

/// The rig's `GET /rig/key-state` (#1266 AC-3, AC-4): whether the claims are settled, what
/// [`panels_key_on_main`] says of the pill's panel and the native one, and whether a paste is on
/// its way, all read in one turn of the main thread and settling nothing; `None` when it does not
/// answer in 2 s.
#[cfg(feature = "rig")]
pub fn rig_key_state(app: &AppHandle) -> Option<(bool, bool, bool, bool)> {
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let keys = panels_key_on_main(&handle);
        let pasting = PASTING.load(Ordering::SeqCst);
        let _ = tx.send((KEY_CLAIMS.settled(), keys.pill, keys.native, pasting));
    })
    .ok()?;
    rx.recv_timeout(Duration::from_secs(2)).ok()
}

/// The rig's `GET /rig/paste-key` (#1266 AC-2): what a paste asks before its ⌘V
/// ([`panel_key_now`]), true for copy only. As in a paste, asking may settle the claims. `None`
/// with no answer in 2 s.
#[cfg(feature = "rig")]
pub fn rig_paste_key(app: &AppHandle) -> Option<bool> {
    rig_answer(panel_key_now(app.clone()))
}

/// What `ask` says, waited for up to 2 s from the rig's server, which runs on a worker of the
/// runtime.
#[cfg(feature = "rig")]
fn rig_answer<T: Send + 'static>(ask: impl Future<Output = T> + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    // On a thread of its own: spawned from here it would wait for this very worker.
    std::thread::spawn(move || tx.send(tauri::async_runtime::block_on(ask)));
    rx.recv_timeout(Duration::from_secs(2)).ok()
}

/// Each panel's key state for a paste: neither at once while the claims are `settled` (issue 1266),
/// so it never waits for a busy main thread; otherwise what `ask` says. No answer within
/// [`PANEL_KEY_WAIT`] counts as key.
async fn panels_key_when(settled: bool, ask: impl Future<Output = Option<PanelsKey>>) -> PanelsKey {
    if settled {
        return PanelsKey {
            pill: false,
            native: false,
        };
    }
    match tokio::time::timeout(PANEL_KEY_WAIT, ask).await {
        Ok(Some(keys)) => keys,
        _ => PanelsKey {
            pill: true,
            native: true,
        },
    }
}

/// How long a paste waits for the main thread to say whether the panel is key.
const PANEL_KEY_WAIT: Duration = Duration::from_millis(250);

/// Where a dictation's words go (R-23, issue 561): into the ask box or the draft's Edit form
/// (sent to the page) when the dictation was latched to it and it still shows, to the clipboard
/// when it went meanwhile or when a field of the panel holds the keyboard now, else pasted as
/// usual. Called with [`PASTING`] set, so the panel cannot become key between this check and the
/// paste; `panel_key` is [`panel_key_now`], asked just before.
pub fn to_field(app: &AppHandle, text: &str, panel_key: bool) -> crate::sheet_panel::Words {
    use crate::sheet_panel::{Target, Words, words_go};
    let (latched, field_shown) = {
        let shared = lock(app);
        let latched = shared.panel.dictation_target;
        let shown = match latched {
            Target::AskBox => crate::sheet_panel::closes(shared.view.as_ref().map(|v| v.kind)),
            Target::EditForm => {
                key_holder() == pill::KeyHolder::EditForm
                    && pill::focus_after(shared.view.as_ref(), shared.card.card())
            }
            // Only a question that still waits has a field: a tool's card, or one that was answered or
            // taken back meanwhile and only stays on screen, leaves the words on the clipboard.
            Target::AskCard => {
                key_holder() == pill::KeyHolder::AskCard
                    && pill::ask_on(shared.card.card())
                        .is_some_and(|ask| shared.draft_writes.ask_takes_words(ask.id))
            }
            Target::App => false,
        };
        (latched, shown)
    };
    let words = words_go(latched, held_field(), field_shown, panel_key);
    match words {
        Words::Box => {
            // Spec 1049 5.5: into the native panel's box at its caret.
            crate::quick_panel::mac::ask_text(app, text);
            let _ = events::AskText(text.to_owned()).emit_to(app, PILL);
        }
        Words::Form => {
            lock(app).card_touched = Instant::now();
            let _ = events::EditText(text.to_owned()).emit_to(app, PILL);
        }
        Words::Clipboard | Words::Paste => {}
    }
    words
}

/// A command typed in the ask box (R-23, R-53): its card takes the sheet's place, which gives
/// the keyboard back, and a sure command is written at once, as after a dictation.
pub fn command_from_box(
    app: &AppHandle,
    step: crate::voice_commands::Step,
    card: Option<pill::CommandView>,
) {
    // Its ↵ was typed into the box, not the app in front: the card's keys start held, as for
    // a spoken command (review of PR 461).
    hyperme_platform::card_keys::forget_typing();
    begin_command(app, step, card);
}

/// A command's first step once nothing records (spec 27): a sure one is written now, then its
/// done card; otherwise its card waits for an answer.
fn begin_command(
    app: &AppHandle,
    step: crate::voice_commands::Step,
    card: Option<pill::CommandView>,
) {
    match (step, card) {
        (step, _) if step.runs_first() => {
            let app = app.clone();
            let to_come = ToCome::new(&app);
            tauri::async_runtime::spawn(async move {
                let _to_come = to_come;
                let next = crate::voice_commands::start(&app, step).await;
                next_command_card(&app, next);
            });
        }
        (step, Some(view)) => arm_command_card(app, step, view),
        _ => {}
    }
}

struct PillPanel<'a>(&'a dyn tauri_nspanel::Panel);

impl pill::PanelOps for PillPanel<'_> {
    fn order(&self, ordered_in: bool) {
        if ordered_in {
            self.0.show();
        } else {
            self.0.hide();
        }
    }
    fn ignore_mouse(&self, on: bool) {
        self.0.set_ignores_mouse_events(on);
    }
    fn shadow_off(&self) {
        self.0.set_has_shadow(false);
    }
}

/// Brings the panel in line with what shows when the main thread runs it (review of PR 413):
/// every show and hide path calls this instead of queueing its own decision, so queued work
/// running in either order ends the same way.
fn sync_panel(app: &AppHandle) {
    // Whether an alert may show depends on what is on the panel (spec 1291).
    crate::tasks::alerts_changed();
    on_panel(app, |panel| {
        let draws = PAGE_DRAWS.load(Ordering::SeqCst);
        let native = crate::native_bubble::mac::active();
        pill::apply_sync(&PillPanel(panel), pill::panel_sync(draws, native));
    });
}

/// Runs `action` on the pill panel on the main thread. AppKit windows may only be ordered in or
/// out there: showing the pill from the status task, a tokio worker, crashed the app on the first
/// dictation (EXC_BREAKPOINT, "Must only be used from the main thread", 26 November 2026).
fn on_panel(app: &AppHandle, action: fn(&dyn tauri_nspanel::Panel)) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Ok(panel) = handle.get_webview_panel(PILL) {
            action(panel.as_ref());
        }
    });
}

/// The pill's current view, for the page once it has loaded: an event sent before its listeners
/// exist is lost, and the bead is sent at launch (26 November 2026, the bead showed the hidden
/// recording bars instead).
#[tauri::command]
#[specta::specta]
pub fn pill_view(app: AppHandle) -> Option<View> {
    // Spec 1049 R-14b: the native panel's sheet is not the page's to draw.
    let native = crate::quick_panel::mac::enabled();
    lock(&app)
        .view
        .clone()
        .filter(|v| !(native && v.kind == crate::sheet_panel::KIND))
}

/// The page drew a state's first frame (`scripts/measure-pill.sh`): a mark in the
/// `HYPERME_PERF_LOG` file, and nothing when that is not set.
#[tauri::command(async)]
#[specta::specta]
pub fn pill_drawn(app: AppHandle, kind: String) {
    hyperme_platform::perf_marks::mark(&format!("drawn {kind}"));
    // Spec 1049 R-11: the native panel a Draft took the place of leaves once the Draft shows.
    crate::quick_panel::mac::drawn(&app, &kind);
}

/// The hands-free pill's buttons (#167 AC-4): `stop` stops and pastes, otherwise ✕ cancels.
/// The panel never takes focus, so the app being dictated into keeps it (AC-6).
#[tauri::command]
#[specta::specta]
pub fn pill_hands_free(app: AppHandle, stop: bool) {
    if let Some(events) = lock(&app).events.clone() {
        let _ = events.try_send(if stop { Event::Stop } else { Event::Esc });
    }
}

/// A click on the pill: Retry when it offers Retry (R-31), or Undo (#1486); on the bead, Settings for now;
/// nothing while hands-free, whose buttons have their own command; otherwise the state goes
/// away.
#[tauri::command]
#[specta::specta]
pub fn pill_clicked(app: AppHandle) {
    let (retry, undo, idle, locked, events) = {
        let shared = lock(&app);
        let kind = shared.view.as_ref().map(|v| v.kind);
        (
            shared.view.as_ref().is_some_and(|v| v.retry),
            shared.view.as_ref().and_then(|v| v.undo),
            // The bead, or its hover label (spec 391, R-3).
            crate::bubble::click_is_bead(kind),
            kind == Some("locked"),
            shared.events.clone(),
        )
    };
    if locked {
        return;
    }
    if idle {
        crate::settings::open(&app, "general");
        return;
    }
    if let Some(id) = undo {
        // #1583: the dictation given back runs from here, so what waited for the notice does not
        // rise before it. The engine always ends an Undo with Idle, which clears `busy`.
        {
            let mut shared = lock(&app);
            if events.is_some_and(|events| events.try_send(Event::Undo(id)).is_ok()) {
                shared.dictations += u64::from(!shared.busy);
                shared.busy = true;
            }
        }
        settle_when(&app, |shared| {
            shared.view.as_ref().is_some_and(|v| v.undo == Some(id))
        });
        return;
    }
    settle(&app);
    if let Some(events) = events.filter(|_| retry) {
        let _ = events.try_send(Event::Retry(None));
    }
}

/// A click on the native bubble (spec 391, R-4, R-43): opens the quick sheet beside it, closes
/// it when open, and does nothing during a dictation (AC-11). Its events are handled after the
/// Swift callback returned, with no lock held; what to do is decided from the view on screen now,
/// and checked again under the lock that changes it (issue 410).
pub fn bubble_clicked(app: &AppHandle) {
    use crate::sheet_panel::{Click, Close, on_click};
    let (kind, busy, draft) = {
        let shared = lock(app);
        (
            shared.view.as_ref().map(|v| v.kind),
            shared.busy,
            shared.card.card().is_some_and(pill::Card::sheet_frame),
        )
    };
    match on_click(kind, busy, draft) {
        // Spec 577 R-16: the sheet's show parks the Draft first (`show_when`), as the shortcut's
        // does; closing the sheet brings it back (`hide_as`).
        Click::OpenSheet | Click::ParkAndOpenSheet => {
            open_sheet(app, false);
        }
        Click::CloseSheet => close_sheet(app, Close::Bubble),
        Click::Nothing => {}
    }
}

/// Opens the quick sheet (R-14 to R-16): the panel takes the sheet's size beside the bubble
/// once, the page draws it and reads its data, the sheet holds its keys and the bubble knows it
/// is open. Not over a dictation, and never twice: a sheet already open is left as it is.
fn open_sheet(app: &AppHandle, in_box: bool) -> Option<u64> {
    let view = View {
        kind: crate::sheet_panel::KIND,
        label: String::new(),
        hide_after_ms: None,
        retry: false,
        undo: None,
    };
    let generation = show_when(app, view, |shared| {
        !shared.busy && shared.view.as_ref().map(|v| v.kind) != Some(crate::sheet_panel::KIND)
    })?;
    crate::native_bubble::mac::sync_sheet(app);
    if !in_box {
        hold_sheet_keys(app, generation);
    }
    watch_sheet_idle(app, generation);
    Some(generation)
}

/// The sheet view's label, sent again once the ask box has the cursor (R-6): the page puts the
/// cursor in the box.
pub const ASK: &str = "ask";

/// Closes the sheet for `cause` if it is still open (R-26, AC-11): it closes once, and the
/// bubble settles (`set_view` ends the sheet's keys, `hide_when` tells the bubble).
pub fn close_sheet(app: &AppHandle, cause: crate::sheet_panel::Close) {
    let closed = hide_when(app, |shared| {
        crate::sheet_panel::closes(shared.view.as_ref().map(|v| v.kind))
    });
    if closed {
        tracing::debug!("quick sheet closed: {cause:?}");
        hyperme_platform::perf_marks::mark(&format!("closed {cause:?}"));
    }
}

/// A key or a touch on the open sheet: its two quiet minutes start again (R-26). On a card, those
/// before it gives way to an alert (spec 1291 R-6).
pub fn touch_sheet(app: &AppHandle) {
    let mut shared = lock(app);
    if crate::sheet_panel::closes(shared.view.as_ref().map(|v| v.kind)) {
        shared.sheet_touched = Instant::now();
    } else if !shared.own.as_ref().is_some_and(pill::OwnCard::is_alert) {
        shared.card_touched = Instant::now();
    }
}

/// Sizes the pill's panel for the sheet beside the bubble (R-10, R-15). Never under the lock.
fn place_sheet(app: &AppHandle) {
    // With "Show while idle" off the bubble is hidden and the shortcut opens the sheet where the
    // bubble would rest, at the bottom centre of the main screen (R-6).
    let Some((place, area)) = screen(app) else {
        return;
    };
    let frame = crate::sheet_panel::frame_for(place, area);
    if let Some(window) = app.get_webview_window(PILL) {
        let _ = window.set_size(Size::Logical(LogicalSize::new(frame.width, frame.height)));
        let _ = window.set_position(Position::Logical(LogicalPosition::new(frame.x, frame.y)));
    }
}

/// The sheet holds its keys as a card does (R-25): not while the user is typing, never with
/// secure input on, click-only without the tap; the page shows which.
fn hold_sheet_keys(app: &AppHandle, generation: u64) {
    use hyperme_platform::card_keys::CardKey;
    use hyperme_platform::card_keys::{macos::input_is_ascii, macos::secure_input_on};
    // Spec 1049 5.6: the native panel adds ⇧↵ for a mail row's ⋯, taken only while a mail row
    // is selected (`quick_panel::SHIFT_RETURN`, read at each key); otherwise it reaches the app.
    let (keys, only_while): (&[CardKey], _) = if crate::quick_panel::mac::enabled() {
        (
            &crate::sheet_panel::PANEL_KEYS,
            Some((CardKey::ShiftReturn, &crate::quick_panel::SHIFT_RETURN)),
        )
    } else {
        (&crate::sheet_panel::KEYS, None)
    };
    // Asked of the system before the lock is taken (review of PR 446).
    let typing = hyperme_platform::card_keys::typing_now() || !input_is_ascii();
    let secure = secure_input_on();
    let mut shared = lock(app);
    // While a dictation runs the sheet takes no key, so Esc reaches only the dictation (issue
    // 561, second review of PR 568: the box let go mid-dictation).
    if shared.busy
        || !crate::sheet_panel::still_shown(
            shared.view.as_ref().map(|v| v.kind),
            shared.generation,
            generation,
        )
    {
        return;
    }
    shared.sheet_touched = Instant::now();
    let serial = shared.sheet_keys.next_serial();
    let handle = app.clone();
    // One consumer in the order the keys came: ↓ then ↵ is never ↵ then ↓ (review of PR 446).
    let sink = crate::sheet_panel::ordered(move |event| sheet_key_event(&handle, serial, event));
    let state = shared
        .sheet_keys
        .card_shown_when(keys, only_while, None, typing, secure, sink);
    drop(shared);
    // Spec 1049 5.4: the native panel's model says whether its keys are held.
    crate::quick_panel::mac::keys_held(app, state == hyperme_platform::card_keys::KeysState::Held);
    let _ = events::CardKeys(keys_state_name(state).to_owned()).emit_to(app, PILL);
}

fn keys_state_name(state: hyperme_platform::card_keys::KeysState) -> &'static str {
    use hyperme_platform::card_keys::KeysState;
    match state {
        KeysState::Held => "held",
        KeysState::Click => "click",
        KeysState::Unavailable => "unavailable",
    }
}

/// A key the sheet took, or its keys let go or lost. Acted on only while that sheet is still on
/// screen (issue 410).
fn sheet_key_event(app: &AppHandle, serial: u64, event: hyperme_platform::card_keys::CardEvent) {
    use crate::sheet_panel::{Close, KeyDoes, key_does};
    use hyperme_platform::card_keys::CardEvent;
    {
        let mut shared = lock(app);
        let open = crate::sheet_panel::closes(shared.view.as_ref().map(|v| v.kind));
        if !open || !shared.sheet_keys.is_current(serial) {
            if !open {
                shared.sheet_keys.let_go();
            }
            return;
        }
        shared.sheet_touched = Instant::now();
    }
    let state = match event {
        // Spec 1049 5.4: the native panel's keys act in Rust, on its state; Esc still closes.
        CardEvent::Key(key)
            if key_does(key) != KeyDoes::Close && crate::quick_panel::mac::key(app, key) =>
        {
            return;
        }
        CardEvent::Key(key) => {
            match key_does(key) {
                KeyDoes::Close => close_sheet(app, Close::Escape),
                KeyDoes::Page(name) => {
                    let _ = events::SheetKey(name.to_owned()).emit_to(app, PILL);
                }
                KeyDoes::Nothing => {}
            }
            return;
        }
        CardEvent::Released => "click",
        CardEvent::Lost => "unavailable",
    };
    {
        // Checked again under the lock: the sheet may have been replaced since (review of PR
        // 446), and a newer sheet's keys are not this one's to let go.
        let mut shared = lock(app);
        if !shared.sheet_keys.is_current(serial) {
            return;
        }
        shared.sheet_keys.let_go();
    }
    crate::quick_panel::mac::keys_held(app, false);
    let _ = events::CardKeys(state.to_owned()).emit_to(app, PILL);
}

/// Closes the sheet after two quiet minutes (R-26): no key, no touch, and the pointer not over
/// it when the time is up. Ends when anything replaces the sheet.
fn watch_sheet_idle(app: &AppHandle, generation: u64) {
    use crate::sheet_panel::{Close, Idle, idle, still_shown};
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut wait = crate::sheet_panel::POINTER_POLL;
        loop {
            tokio::time::sleep(wait).await;
            let quiet = {
                let shared = lock(&app);
                if !still_shown(
                    shared.view.as_ref().map(|v| v.kind),
                    shared.generation,
                    generation,
                ) {
                    return;
                }
                shared.sheet_touched.elapsed()
            };
            // Keys typed in the box and a dictation into it count as touches (review of PR 461);
            // a box left idle still closes after two quiet minutes (R-26).
            // A dictation keeps it open, however long it runs, into the box (review of PR 461)
            // or not (issue 561); the two minutes count from its end.
            let dictating = lock(&app).busy;
            // Spec 1049 R-8: the native panel's idle clock waits during a drag of Hyper and while
            // the pointer is over it.
            let held = pointer_on_pill(&app).is_some() || crate::quick_panel::mac::holds_idle(&app);
            match idle(quiet, dictating || held) {
                Idle::Wait(next) => wait = next,
                Idle::Touched(next) => {
                    touch_sheet(&app);
                    wait = next;
                }
                Idle::Close => {
                    let closed = hide_when(&app, |shared| {
                        still_shown(
                            shared.view.as_ref().map(|v| v.kind),
                            shared.generation,
                            generation,
                        )
                    });
                    if closed {
                        tracing::debug!("quick sheet closed: {:?}", Close::Idle);
                        hyperme_platform::perf_marks::mark(&format!("closed {:?}", Close::Idle));
                    }
                    return;
                }
            }
        }
    });
}

/// Where the pointer is, in points, while it is over the pill's panel.
fn pointer_on_pill(app: &AppHandle) -> Option<(f64, f64)> {
    let pointer = app.cursor_position().ok()?;
    let main_scale = app.primary_monitor().ok()??.scale_factor();
    let window = app.get_webview_window(PILL)?;
    let (at, size) = (window.outer_position().ok()?, window.outer_size().ok()?);
    crate::sheet_panel::pointer_over(
        (pointer.x, pointer.y),
        main_scale,
        hyperme_core::geometry::Rect {
            x: f64::from(at.x),
            y: f64::from(at.y),
            width: f64::from(size.width),
            height: f64::from(size.height),
        },
        window.scale_factor().ok()?,
    )
}

/// Tells Home how a retry it asked for is going, and that the history changed after any other
/// dictation (spec 98, R-16, AC-15).
fn follow_for_home(app: &AppHandle, status: &Status) {
    use crate::home::{RetryEvent, RetryUpdate, retry_update};
    let retrying = {
        let mut shared = lock(app);
        let busy = *status != Status::Idle;
        shared.dictations += u64::from(busy && !shared.busy);
        if std::mem::replace(&mut shared.busy, busy) != busy {
            // Spec 1291 R-6: an alert that is up stops its time, and takes clicks only.
            crate::tasks::alerts_changed();
        }
        shared.home_retry
    };
    let Some(id) = retrying else {
        if matches!(
            status,
            Status::Done { .. }
                | Status::Copied { .. }
                | Status::Failed { retry: true, .. }
                // #1486: kept as cancelled.
                | Status::CancelledKept { .. }
                // Spec 151, R-28: an edit kept in the history.
                | Status::Replaced { .. }
                | Status::Edited { .. }
        ) {
            crate::home::emit_changed(app);
        }
        return;
    };
    let event = |state, text, message| RetryEvent {
        id,
        state,
        text,
        message,
    };
    let (event, ended) = match retry_update(status) {
        Some(RetryUpdate::Working) => (event("working", None, None), false),
        Some(RetryUpdate::Done) => {
            let text = with_history(app, |h| h.item(id))
                .ok()
                .flatten()
                .and_then(|i| i.text);
            (event("done", text, None), true)
        }
        Some(RetryUpdate::Failed(message)) => (event("failed", None, Some(message)), true),
        Some(RetryUpdate::Ended) => (event("ended", None, None), true),
        None => return,
    };
    if ended {
        lock(app).home_retry = None;
    }
    crate::home::emit_retry(app, event);
}

/// Home's Retry (spec 98, R-16): refused while a dictation runs, as Phase 1 refuses a second
/// one, so the row says so instead of waiting on nothing.
pub fn retry_from_home(app: &AppHandle, id: DictationId) -> Result<(), String> {
    let mut shared = lock(app);
    if shared.busy || shared.home_retry.is_some() {
        return Err("A dictation is in progress; retry when it is done".to_owned());
    }
    let events = shared.events.clone().ok_or_else(|| {
        "Retry needs the speech and cleanup keys; add them in Settings".to_owned()
    })?;
    events
        .try_send(Event::Retry(Some(id)))
        .map_err(|_| "HyperMe is busy; try again".to_owned())?;
    shared.home_retry = Some(id);
    Ok(())
}

/// History is on in the config (spec 98, R-19).
pub fn history_enabled(app: &AppHandle) -> bool {
    lock(app).history_enabled
}

/// Runs `work` on the history store and on the last dictation as it is kept to paste it again, for
/// Forget (spec 12, `forget.md`, R-130).
pub fn with_history_and_last<T>(
    app: &AppHandle,
    work: impl FnOnce(&mut SqliteHistory, &mut Option<String>) -> T,
) -> Result<T, String> {
    let history = lock(app).history.clone();
    let mut inner = history.lock().unwrap_or_else(PoisonError::into_inner);
    let HistoryInner { store, last_text } = &mut *inner;
    let store = store
        .as_mut()
        .ok_or_else(|| "History is not available yet".to_owned())?;
    Ok(work(store, last_text))
}

/// Runs `change` on the history store, for Home's actions.
pub fn with_history_mut<T>(
    app: &AppHandle,
    change: impl FnOnce(&mut SqliteHistory) -> Result<T, Error>,
) -> Result<T, String> {
    let (history, traces) = {
        let shared = lock(app);
        (shared.history.clone(), shared.traces.clone())
    };
    let mut inner = history.lock().unwrap_or_else(PoisonError::into_inner);
    let store = inner
        .store
        .as_mut()
        .ok_or_else(|| "History is not available yet".to_owned())?;
    let result = change(store).map_err(|e| e.message);
    // A deleted item takes its trace with it (spec 182, R-9).
    if let Some(traces) = traces {
        traces.cleanup();
    }
    result
}

/// Writes to the history store holding its lock only for `write`: no trace cleanup, for writes
/// that delete nothing (the command log, as the usage totals do since PR 343).
pub fn with_history_store<T>(
    app: &AppHandle,
    write: impl FnOnce(&mut SqliteHistory) -> Result<T, Error>,
) -> Result<T, String> {
    let history = lock(app).history.clone();
    let mut inner = history.lock().unwrap_or_else(PoisonError::into_inner);
    let store = inner
        .store
        .as_mut()
        .ok_or_else(|| "History is not available yet".to_owned())?;
    write(store).map_err(|e| e.message)
}

/// Runs `read` on the history store, for Home's commands. An error when the history is not
/// open (no keys yet, or it could not open).
pub fn with_history<T>(
    app: &AppHandle,
    read: impl FnOnce(&SqliteHistory) -> Result<T, Error>,
) -> Result<T, String> {
    let history = lock(app).history.clone();
    let inner = history.lock().unwrap_or_else(PoisonError::into_inner);
    let store = inner
        .store
        .as_ref()
        .ok_or_else(|| "History is not available yet".to_owned())?;
    read(store).map_err(|e| e.message)
}

/// The menu's actions.
pub fn menu_action(app: &AppHandle, id: &str) {
    match id {
        "paste-last" | "copy-last" => {
            // The app's lock is let go of first: Forget may be holding History's (spec 12, R-131).
            let history = lock(app).history.clone();
            let text = history
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .last_text();
            let Some(text) = text else {
                set_status(app, "No dictation yet");
                return;
            };
            let paste = id == "paste-last";
            tauri::async_runtime::spawn(async move {
                // Let the menu close and focus return to the app the user was in.
                tokio::time::sleep(Duration::from_millis(150)).await;
                let mut inserter = inserter();
                let _ = if paste {
                    inserter.paste(&text).await
                } else {
                    inserter.copy(&text).await
                };
            });
        }
        "settings" => crate::settings::open(app, "setup"),
        // By what the line says: the pause may have ended while the menu was open.
        crate::PAUSE_ALERTS_ID => {
            let menu = tray_menu(app);
            let item = menu.get(id);
            let line = (item.as_ref().and_then(|item| item.as_menuitem()))
                .and_then(|item| item.text().ok());
            let resume = line.as_deref() == Some(crate::RESUME_ALERTS);
            crate::tasks::pause_or_resume(app, resume);
        }
        "reset-position" => crate::native_bubble::mac::reset_position(app),
        "open-home" => crate::home::open(app, "home"),
        "start-meeting" => crate::meetings::ask::start(app),
        "dictionary" => crate::home::open(app, "dictionary"),
        "retry" => {
            if let Some(events) = lock(app).events.clone() {
                let _ = events.try_send(Event::Retry(None));
            }
        }
        _ => {}
    }
}

/// The history store, and the last dictation's text in memory, so "Paste last dictation"
/// works with history off too (R-18: then it is never written to disk).
#[derive(Default)]
struct HistoryInner {
    store: Option<SqliteHistory>,
    last_text: Option<String>,
}

impl HistoryInner {
    fn last_text(&self) -> Option<String> {
        self.last_text
            .clone()
            .or_else(|| self.store.as_ref()?.last_text().ok().flatten())
    }

    fn store(&mut self) -> Result<&mut SqliteHistory, Error> {
        self.store.as_mut().ok_or_else(|| Error {
            kind: ErrorKind::Device,
            message: "history is not available".to_owned(),
        })
    }
}

/// The history as the state machine sees it, shared with the menu.
struct SharedHistory(Arc<Mutex<HistoryInner>>);

impl SharedHistory {
    fn inner(&self) -> std::sync::MutexGuard<'_, HistoryInner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl History for SharedHistory {
    fn begin(&mut self, app: Option<&str>) -> Result<DictationId, Error> {
        self.inner().store()?.begin(app)
    }

    fn append(&mut self, id: DictationId, pcm: &[i16]) -> Result<(), Error> {
        #[cfg(feature = "rig")]
        crate::rig::hold_loop_now();
        self.inner().store()?.append(id, pcm)
    }

    fn done(
        &mut self,
        id: DictationId,
        text: &str,
        transcript: &str,
        language: Option<&str>,
    ) -> Result<(), Error> {
        let mut inner = self.inner();
        inner.last_text = Some(text.to_owned());
        inner.store()?.done(id, text, transcript, language)
    }

    fn failed(&mut self, id: DictationId, message: &str) -> Result<(), Error> {
        self.inner().store()?.failed(id, message)
    }

    fn cancelled(&mut self, id: DictationId) -> Result<(), Error> {
        self.inner().store()?.cancelled(id)
    }

    fn undo_over(&mut self, id: DictationId) -> Result<(), Error> {
        self.inner().store()?.undo_over(id)
    }

    fn discard(&mut self, id: DictationId) -> Result<(), Error> {
        self.inner().store()?.discard(id)
    }

    fn audio(&self, id: DictationId) -> Result<Vec<i16>, Error> {
        let inner = self.inner();
        let store = inner.store.as_ref().ok_or_else(|| Error {
            kind: ErrorKind::Device,
            message: "history is not available".to_owned(),
        })?;
        store.audio(id)
    }

    fn app(&self, id: DictationId) -> Result<Option<String>, Error> {
        let inner = self.inner();
        let store = inner.store.as_ref().ok_or_else(|| Error {
            kind: ErrorKind::Device,
            message: "history is not available".to_owned(),
        })?;
        store.app(id)
    }

    fn replace_text(
        &mut self,
        id: DictationId,
        text: &str,
        language: Option<&str>,
    ) -> Result<(), Error> {
        self.inner().store()?.replace_text(id, text, language)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #1224 AC-6: the idle-gap run sets the perf taps' gap; without it, or with a gap too short
    /// for one tap's dictation to end, the taps keep their 1.6 s.
    #[test]
    fn the_perf_taps_gap_comes_from_the_environment() {
        assert_eq!(tap_gap(Some("90000")), Duration::from_secs(90));
        assert_eq!(tap_gap(None), Duration::from_millis(1600));
        assert_eq!(tap_gap(Some("100")), Duration::from_millis(1600));
        assert_eq!(tap_gap(Some("99999999999")), Duration::from_millis(1600));
        assert_eq!(tap_gap(Some("soon")), Duration::from_millis(1600));
    }

    /// Spec 922 AC-24 (R-33): the count of keys is kept only where macOS lets HyperMe hear them.
    #[test]
    fn the_count_of_keys_is_known_only_where_they_are_heard() {
        let since = crate::agent::Since {
            keys: Some(4),
            dictations: 1,
        };
        assert_eq!(if_heard(since, || true), since);
        let unknown = crate::agent::Since {
            keys: None,
            ..since
        };
        assert_eq!(if_heard(since, || false), unknown);
        assert_eq!(if_heard(unknown, || true), unknown);
    }

    /// Spec 1049 AC-8, R-14a (5.4, 5.6): the ⋯ menu lets go of the panel keys and holds them
    /// again only while the sheet shows and the ask box does not have the cursor; with the box
    /// focused its keys stay the box's, through the menu's open and close.
    #[test]
    fn the_menu_moves_the_keys_only_without_the_box() {
        assert!(menu_moves_keys(Some(crate::sheet_panel::KIND), false));
        assert!(!menu_moves_keys(Some(crate::sheet_panel::KIND), true));
        assert!(!menu_moves_keys(None, false));
        assert!(!menu_moves_keys(Some("card"), false));
    }

    /// #1565: the app's code never writes the clipboard past `inserter()`, whose copy first drops
    /// what HyperMe still has to put back; written past it, the text of an edited-text card can
    /// be taken for a voice edit's late copy, and the clipboard put back over it.
    #[test]
    fn every_copy_goes_through_the_inserter() {
        // Built here, so this test's own text never matches.
        let write = [".write_", "text("].concat();
        let mut folders = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        let mut read = 0;
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    assert!(
                        !text.contains(&write),
                        "{} writes the clipboard itself",
                        path.display()
                    );
                    read += 1;
                }
            }
        }
        assert!(read > 20, "only {read} files read");
    }

    /// Issue 561 (spec 1049 AC-10): words for the app are only copied while either of HyperMe's
    /// panels is key, the pill's or the native quick panel, and pasted only when neither is.
    #[test]
    fn either_panel_key_holds_the_paste() {
        let key = |pill, native| PanelsKey { pill, native }.any();
        assert!(!key(false, false));
        assert!(key(true, false));
        assert!(key(false, true));
        assert!(key(true, true));
    }

    /// #1266 AC-2: the rig's server asks from a worker of the runtime and blocks it; the answer comes
    /// all the same.
    #[cfg(feature = "rig")]
    #[test]
    fn the_rig_gets_an_answer_while_it_blocks_its_worker() {
        let asked = tauri::async_runtime::spawn(async { rig_answer(async { 7 }) });
        assert_eq!(tauri::async_runtime::block_on(asked).unwrap(), Some(7));
    }

    /// Issue 1266 AC-1, AC-2: with the claims settled a paste waits for nobody, even when the main
    /// thread never answers; otherwise its answer counts, and none within 250 ms means key.
    #[tokio::test(start_paused = true)]
    async fn a_settled_paste_never_waits_for_the_main_thread() {
        let start = tokio::time::Instant::now();
        let never = std::future::pending::<Option<PanelsKey>>;
        assert!(!panels_key_when(true, never()).await.any());
        assert_eq!(start.elapsed(), Duration::ZERO);
        assert!(panels_key_when(false, never()).await.any());
        assert_eq!(start.elapsed(), PANEL_KEY_WAIT);
        let says = |pill, native| async move { Some(PanelsKey { pill, native }) };
        assert!(
            panels_key_when(false, async { None }).await.any(),
            "not asked"
        );
        assert!(!panels_key_when(false, says(false, false)).await.any());
        assert!(panels_key_when(false, says(false, true)).await.any());
    }

    /// Issue 1266 AC-4: the native box refused during a paste takes the keyboard once the paste is
    /// over, not before, and not at all when it let go meanwhile.
    #[tokio::test(start_paused = true)]
    async fn a_refused_box_waits_out_the_paste() {
        let start = tokio::time::Instant::now();
        let pasting = || start.elapsed() < Duration::from_millis(500);
        assert!(box_waits_out_the_paste(pasting, || pill::KeyHolder::AskBox).await);
        assert_eq!(start.elapsed(), Duration::from_millis(500));
        let let_go = || match start.elapsed() < Duration::from_millis(600) {
            true => pill::KeyHolder::AskBox,
            false => pill::KeyHolder::Nobody,
        };
        let pasting = || start.elapsed() < Duration::from_millis(700);
        assert!(!box_waits_out_the_paste(pasting, let_go).await);
    }

    /// Spec 1037, R-9 (the owner's Q-8): the command key's key-down is sent as a command and then
    /// warms the Commands host; its key-up warms nothing (the mutants run of PR 1097).
    #[test]
    fn only_the_command_keys_key_down_warms_the_commands_host() {
        assert_eq!(
            command_key_event(Event::KeyDown),
            (Event::CommandKeyDown, true)
        );
        let up = Event::KeyUpAt(std::time::Instant::now());
        assert_eq!(command_key_event(up.clone()), (up, false));
        // #1224 AC-10: the command key's press time reaches the engine as the dictation key's.
        let pressed = Event::PressedAt(std::time::Instant::now());
        assert_eq!(command_key_event(pressed.clone()), (pressed, false));
    }

    /// T-11 AC-3 (#836 item 3, spec 577 R-15c, W2): as a command's card is armed, the result of
    /// the Draft write in flight goes on once with its write's id; the same result again, or the
    /// result of a write whose "Writing a draft…" state was closed, gives its step back to be
    /// ended and shows nothing; a card that is no write's result goes on.
    #[test]
    fn t11_ac3_a_stale_draft_result_is_dropped_as_it_is_armed() {
        let mut writes = crate::mail_draft::DraftWrites::default();
        let result_of = |id: u64| pill::CommandView {
            write: std::num::NonZeroU64::new(id),
            ..crate::mail_draft::writing()
        };
        let first = writes.begin("google:personal").unwrap();
        let mut view = result_of(first);
        assert_eq!(
            arrival(&mut writes, &mut view, "step"),
            Ok(("step", std::num::NonZeroU64::new(first)))
        );
        assert_eq!(view.write, None, "taken off the view");
        let mut again = result_of(first);
        assert_eq!(arrival(&mut writes, &mut again, "step"), Err("step"));
        let closed = writes.begin("google:personal").unwrap();
        writes.cancel();
        let mut late = result_of(closed);
        assert_eq!(arrival(&mut writes, &mut late, "step"), Err("step"));
        let mut plain = crate::mail_draft::writing();
        assert_eq!(arrival(&mut writes, &mut plain, "step"), Ok(("step", None)));
    }

    /// The change the agent prepared in the chat `thread`, as its card comes.
    fn change_in(thread: i64) -> crate::voice_commands::Step {
        use hyperme_core::commands::task_actions;
        let todo = hyperme_core::agent::change::Todo {
            plan: task_actions::Plan {
                worked_out: false,
                change: task_actions::Change::Add(Vec::new()),
                questions: Vec::new(),
            },
            lines: Vec::new(),
            start: None,
        };
        let by = crate::agent::Prepared {
            thread,
            turn: 1,
            hold: 0,
            since: Default::default(),
            spanish: false,
            shown: None,
            ended: None,
        };
        crate::voice_commands::prepared_card(
            hyperme_core::agent::change::Made::Todo(Box::new(todo)),
            by,
        )
        .0
    }

    /// Spec 922 R-22 (slice 7, decision 8): a change that comes while another card is open, a command's
    /// done one or one with no step ("Creating…") too, or while a command waits for the dictation to
    /// end, ends there. With nothing open it waits for a dictation or its Undo; a new command then takes
    /// its place, by `set_command`, which asks nothing of it.
    #[test]
    fn a_waiting_command_stays_and_a_new_one_wins() {
        let ready = crate::voice_commands::Step::Notice(None);
        let change = change_in(3);
        for held_back in [false, true] {
            assert_eq!(comes(&change, None, Some(&ready), held_back), Comes::Ends);
            for on_screen in [Some(&ready), None] {
                let there = comes(&change, Some(on_screen), None, held_back);
                assert_eq!(there, Comes::Ends);
            }
        }
        assert_eq!(comes(&change, None, None, true), Comes::Waits);
        assert_eq!(comes(&change, None, None, false), Comes::Shows);
        assert!(ready.prepared().is_none(), "a ready command is never asked");

        // An event's done card has no Undo to lose, so it gives its place.
        let added = crate::voice_commands::Step::Event {
            step: crate::event_card::Step::Added(None),
            said: None,
        };
        let there = |held_back| comes(&change, Some(Some(&added)), None, held_back);
        assert_eq!((there(false), there(true)), (Comes::Shows, Comes::Waits));

        // An edit's text, "Transcribe?" and another chat's answer stay too. The agent's own answer
        // gives its place.
        let answer = |thread| pill::answer_card(thread, "Remind me", pill::AnswerState::Thinking);
        let transcribe = pill::Card::Meeting(pill::MeetingView {
            serial: 3,
            title: "Transcribe?".into(),
            language: "Language: Spanish".into(),
            other_language: "Change to English".into(),
            who_reads: String::new(),
            never: None,
            keys: true,
        });
        for (card, there) in [
            (Some(transcribe), true),
            (Some(pill::edited_card("The text he edited")), true),
            (Some(answer(4)), true),
            (Some(answer(3)), false),
            (None, false),
        ] {
            assert_eq!(stays(card.as_ref(), 3), there, "{card:?}");
            let place = comes(&change, there.then_some(None), None, false);
            assert_eq!(place == Comes::Ends, there, "{card:?}");
        }
    }

    /// Spec 922 R-22 (slice 7, decision 8): "make it at six" takes the place of the change before it in
    /// the same chat, on screen or waiting; one of another chat stays.
    #[test]
    fn a_card_of_the_same_chat_is_replaced() {
        let (change, before, other) = (change_in(3), change_in(3), change_in(4));
        let on_screen = |there, held_back| comes(&change, Some(Some(there)), None, held_back);
        assert_eq!(on_screen(&before, false), Comes::Shows);
        assert_eq!(on_screen(&before, true), Comes::Waits);
        assert_eq!(on_screen(&other, false), Comes::Ends);
        assert_eq!(comes(&change, None, Some(&before), true), Comes::Waits);
        assert_eq!(comes(&change, None, Some(&other), true), Comes::Ends);
    }

    /// T-11 AC-4 (#814 item 7, #707): the hide's paint goes through the gate the shows paint
    /// under: a hide taken before a show that has painted already paints nothing, so it never
    /// hides that card; a later hide paints. A gate of its own for the hide fails it.
    #[test]
    fn t11_ac4_a_hide_never_paints_after_a_later_show() {
        use std::sync::{Arc, Mutex};
        use tauri::Listener;

        let app = tauri::test::mock_app();
        crate::bindings::events().mount_events(app.handle());
        let hidden = Arc::new(Mutex::new(0));
        let heard = hidden.clone();
        app.listen_any("pill-hidden", move |_| *heard.lock().unwrap() += 1);
        // Above any generation the panel reaches in a test: no other test paints.
        let show = 1 << 40;
        assert!(paint_in_order(show, || {}));
        paint_hidden(app.handle(), show - 1);
        assert_eq!(*hidden.lock().unwrap(), 0, "an older hide painted");
        paint_hidden(app.handle(), show + 1);
        assert_eq!(*hidden.lock().unwrap(), 1);
        assert!(!paint_in_order(show, || {}), "nor a show after that hide");
    }

    /// R-31, #1250: the menu offers Retry after a failure that can be retried, and not after one
    /// that cannot or once the words were pasted or copied; other statuses leave it as it is.
    #[test]
    fn the_menu_offers_retry_only_after_a_failure_that_can_be_retried() {
        let failed = |retry| Status::Failed {
            message: "No connection".to_owned(),
            retry,
        };
        let done = Status::Done {
            raw: false,
            via: None,
        };
        assert_eq!(retry_after(&failed(true)), Some(true));
        assert_eq!(retry_after(&failed(false)), Some(false));
        assert_eq!(retry_after(&done), Some(false));
        assert_eq!(retry_after(&Status::Copied { raw: false }), Some(false));
        assert_eq!(retry_after(&Status::Recording), None);
        assert_eq!(retry_after(&Status::Idle), None);
    }

    /// #1250: two statuses close together leave the newer text on the menu, also when the newer
    /// comes from the main thread, whose task runs at once, ahead of the older one still posted.
    #[test]
    fn an_older_status_never_replaces_a_newer_one_on_the_menu() {
        type Task = Box<dyn FnOnce() + Send>;
        static NEWEST: Mutex<String> = Mutex::new(String::new());
        static MENU: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let set = |text: &str, on_main: &mut dyn FnMut(Task)| {
            set_newest(&NEWEST, text.to_owned(), on_main, |text| {
                MENU.lock().unwrap().push(text);
            });
        };
        let mut posted: Vec<Task> = Vec::new();
        set("Failed", &mut |task| posted.push(task));
        assert!(
            MENU.lock().unwrap().is_empty(),
            "nobody waited for the main thread"
        );
        set("No dictation yet", &mut |task| task());
        assert_eq!(MENU.lock().unwrap().last().unwrap(), "No dictation yet");
        posted.drain(..).for_each(|task| task());
        assert_eq!(MENU.lock().unwrap().last().unwrap(), "No dictation yet");
        // Two from other threads: both posted, shown in their order.
        set("Failed", &mut |task| posted.push(task));
        set("Ready", &mut |task| posted.push(task));
        posted.drain(..).for_each(|task| task());
        assert_eq!(MENU.lock().unwrap().last().unwrap(), "Ready");
    }

    /// The panel's state as a test sets it: the card on screen, the generation, and the serial
    /// of the key's card on screen.
    struct FakeNow {
        card: Option<pill::Card>,
        generation: u64,
        key: u64,
    }

    impl crate::chats::PanelNow for FakeNow {
        fn card(&self) -> Option<&pill::Card> {
            self.card.as_ref()
        }
        fn generation(&self) -> u64 {
            self.generation
        }
    }

    impl AnswerNow for FakeNow {
        fn answers(&self, serial: Option<u64>) -> bool {
            serial.is_none_or(|serial| serial == self.key)
        }
    }

    /// The panel beneath an answer card's stream: it shows a card only while `may` holds, at
    /// the next generation, and records what each call passed.
    struct FakeCardPanel {
        now: Mutex<FakeNow>,
        calls: Mutex<Vec<String>>,
    }

    impl CardPanel for FakeCardPanel {
        type Now = FakeNow;
        fn show(
            &self,
            card: pill::Card,
            update: bool,
            question: bool,
            own: Option<pill::OwnCard>,
            may: impl FnOnce(&FakeNow) -> bool,
            shown: impl FnOnce(u64),
        ) -> CardFate {
            let mut now = self.now.lock().unwrap();
            let fate = if may(&now) {
                now.generation += 1;
                now.card = Some(card);
                shown(now.generation);
                CardFate::Shown
            } else {
                CardFate::Refused
            };
            self.calls.lock().unwrap().push(format!(
                "show update={update} question={question} own={} {fate:?}",
                own.is_some()
            ));
            fate
        }
        fn settle_when(&self, may: impl FnOnce(&FakeNow) -> bool) {
            let mut now = self.now.lock().unwrap();
            if may(&now) {
                now.generation += 1;
                now.card = None;
            }
            self.calls.lock().unwrap().push("settle".to_owned());
        }
        fn now<T>(&self, read: impl FnOnce(&FakeNow) -> T) -> T {
            read(&self.now.lock().unwrap())
        }
    }

    /// T-11 AC-4 (#814 item 8): the answer card's panel passes each call through as the app's
    /// panel takes it: a question's card is a new show (not an update) of a question, never one
    /// that rose on its own, only in place of the key's card `serial`; an update is a show that
    /// updates, under the stream's own check; a close settles under it; and the card on screen
    /// is read with its generation, only while it is the key's.
    #[test]
    fn t11_ac4_the_answer_panel_passes_each_call_through() {
        use crate::chats::{AnswerPanel, PanelNow};
        let panel = FakeCardPanel {
            now: Mutex::new(FakeNow {
                card: None,
                generation: 4,
                key: 7,
            }),
            calls: Mutex::default(),
        };
        let card = || pill::edited_card("words");
        let mut at = Vec::new();
        assert!(!panel.show_new(card(), Some(6), &mut |c| at.push(c)));
        assert!(panel.show_new(card(), Some(7), &mut |c| at.push(c)));
        assert!(panel.show_new(card(), None, &mut |c| at.push(c)));
        assert_eq!(at, [pill::CardAt::at(5), pill::CardAt::at(6)]);
        assert_eq!(panel.card_at(Some(7)), Some((card(), pill::CardAt::at(6))));
        assert_eq!(panel.card_at(Some(6)), None);
        assert_eq!(panel.card_at(None), Some((card(), pill::CardAt::at(6))));
        let mut seen = Vec::new();
        assert!(!panel.show_update(
            card(),
            &mut |s: &dyn PanelNow| {
                seen.push(s.generation());
                false
            },
            &mut |c| at.push(c)
        ));
        assert!(panel.show_update(card(), &mut |_| true, &mut |c| at.push(c)));
        assert_eq!(at.last(), Some(&pill::CardAt::at(7)));
        panel.close_when(&mut |s| {
            seen.push(s.generation());
            false
        });
        assert_eq!(
            panel.card_at(None).map(|(_, at)| at),
            Some(pill::CardAt::at(7))
        );
        panel.close_when(&mut |s| s.card().is_some());
        assert_eq!(panel.card_at(None), None);
        assert_eq!(seen, [6, 7]);
        assert_eq!(
            *panel.calls.lock().unwrap(),
            [
                "show update=false question=true own=false Refused",
                "show update=false question=true own=false Shown",
                "show update=false question=true own=false Shown",
                "show update=true question=true own=false Refused",
                "show update=true question=true own=false Shown",
                "settle",
                "settle",
            ]
        );
    }

    /// Issue 868, AC-2: a Commands model with no key, and no fallback to stand in, leaves
    /// commands saying so ("Commands have no key", where to add one), the reason the card
    /// shows; with the fallback set, the models are built and it stands in.
    #[test]
    fn issue868_commands_with_no_key_say_why() {
        use hyperme_core::secrets::{MemorySecretStore, SecretStore};
        let mut config = Config::default();
        config.models.insert(
            "commands".to_owned(),
            hyperme_core::config::TaskModel {
                provider: Some("anthropic".to_owned()),
                model: Some("claude-haiku-5-5".to_owned()),
                endpoint: None,
                reasoning: None,
            },
        );
        let keys = MemorySecretStore::default();
        keys.set(config.key_account("groq"), "test-key").unwrap();
        let cleanup = any::cleanup_with_fallback(&config, &keys).unwrap();
        let Err(why) =
            build_command_models(&config, &choose_commands(&config, &keys), &keys, &cleanup)
        else {
            panic!("no key and no fallback: nothing to run commands on");
        };
        assert_eq!(
            why,
            crate::voice_commands::no_commands_model(hyperme_core::traits::ErrorKind::Auth)
        );

        config.cleanup.fallback = Some(hyperme_core::config::FallbackChoice {
            provider: "groq".to_owned(),
            model: "openai/gpt-oss-120b".to_owned(),
        });
        let cleanup = any::cleanup_with_fallback(&config, &keys).unwrap();
        let models =
            build_command_models(&config, &choose_commands(&config, &keys), &keys, &cleanup)
                .expect("the fallback stands in");
        assert!(models.fields_by_fallback);
    }

    /// #788 AC-6: the data folder follows the process's test-copy verdict, so a test copy never
    /// opens the owner's `HyperMe` folder and the installed app always does.
    #[test]
    fn the_data_folder_follows_the_test_copy_verdict() {
        let support = PathBuf::from("/Users/me/Library/Application Support");
        {
            let _forced = crate::install::forced::test_copy(true);
            assert_eq!(data_dir_in(support.clone()), support.join("HyperMe Dev"));
        }
        {
            // #841 AC-5: the dev app too.
            let _forced = crate::install::forced::kind(crate::install::Kind::DevApp);
            assert_eq!(data_dir_in(support.clone()), support.join("HyperMe Dev"));
        }
        let _forced = crate::install::forced::test_copy(false);
        assert_eq!(data_dir_in(support.clone()), support.join("HyperMe"));
    }

    /// #843 AC-1, the readers: Diagnostics and Report a problem read the warnings log in the
    /// log folder `main` made and the app manages.
    #[test]
    fn the_log_readers_take_the_one_log_folder() {
        use crate::install::{Kind, Logs, forced};
        let home = std::path::Path::new("/Users/someone");
        let _home = forced::home(home);
        for (kind, folder) in [
            (Kind::DevApp, "HyperMe Dev"),
            (Kind::TestCopy, "HyperMe Dev"),
            (Kind::Installed, "HyperMe"),
        ] {
            let _forced = forced::kind(kind);
            let logs = LogFolder::of_this_process();
            let app = tauri::test::mock_builder()
                .manage(Logs(logs.clone()))
                .build(tauri::test::mock_context(tauri::test::noop_assets()))
                .unwrap();
            assert_eq!(log_folder(app.handle()), logs, "{kind:?}");
            assert_eq!(
                warnings_path(app.handle()),
                home.join("Library/Logs").join(folder).join("warnings.log"),
                "{kind:?}"
            );
        }
    }

    /// #843 AC-1, AC-6: from a home with no folders, the warnings file and the timing log, given
    /// the log folder, create only their file in it.
    #[test]
    fn the_warnings_and_timing_logs_create_nothing_else() {
        use crate::install::scratch_home::{Home, one_log};
        use crate::install::{Kind, forced};
        use hyperme_core::traits::TimingLog as _;
        use hyperme_core::warnings::LineSink as _;
        for (kind, folder) in [
            (Kind::DevApp, "HyperMe Dev"),
            (Kind::TestCopy, "HyperMe Dev"),
            (Kind::Installed, "HyperMe"),
        ] {
            let _forced = forced::kind(kind);
            let home = Home::new("warnings");
            let _home = forced::home(home.path());
            warnings_file(&LogFolder::of_this_process()).write_line("a warning");
            assert_eq!(home.created(), one_log(folder, "warnings.log"), "{kind:?}");

            let home = Home::new("timing");
            let _home = forced::home(home.path());
            timing_log(&LogFolder::of_this_process(), &Config::default())
                .record(&crate::install::scratch_home::timing_line());
            assert_eq!(home.created(), one_log(folder, "timing.tsv"), "{kind:?}");
        }
    }

    /// #723, #832: a dictation that moved closes with the sheet or a card on the panel: the
    /// move's line reaches the sheet's line, or the card's waiting message, through everything
    /// the status loop assigns (the coordinator's verification, round 7).
    #[test]
    fn a_move_closing_under_a_kept_sheet_or_card_is_told_there() {
        use hyperme_core::microphones::{Moved, Silent};
        use hyperme_platform::microphone::LastUsed;
        let done = Status::Done {
            raw: false,
            via: None,
        };
        let moved = || {
            let last = LastUsed::default();
            last.tell_moved(Moved {
                from: Silent::Mac,
                to: "headset".into(),
                skipped: false,
            });
            last
        };
        let words = "Mac mic silent · used headset";
        let last = moved();
        let mut card_message = None;
        let (change, line) = close_panel(
            &done,
            Some(crate::sheet_panel::KIND),
            false,
            true,
            &last,
            &mut card_message,
        );
        assert_eq!((change, line.as_deref()), (Change::Keep, Some(words)));
        assert_eq!(card_message, None);
        let last = moved();
        let (change, line) =
            close_panel(&done, Some("card"), false, true, &last, &mut card_message);
        assert_eq!((change, line), (Change::Keep, None));
        assert_eq!(card_message.map(|view| view.label).as_deref(), Some(words));
    }

    /// #723, #832: with the sheet or a card kept on the panel, a move's line takes the place of
    /// the plain message: on the sheet's line, or as the card's waiting message; nothing for a
    /// view that is shown or another panel (the coordinator's verification, round 6).
    #[test]
    fn a_kept_sheet_or_card_carries_the_move() {
        let done = Status::Done {
            raw: false,
            via: None,
        };
        let line = || pill::View {
            kind: "raw",
            label: "Mac mic silent · used headset".into(),
            hide_after_ms: Some(4000),
            retry: false,
            undo: None,
        };
        let sheet = Some(crate::sheet_panel::KIND);
        let (on_sheet, _) = kept_words(sheet, &Change::Keep, Some(line()), &done, false, true);
        assert_eq!(on_sheet.as_deref(), Some("Mac mic silent · used headset"));
        let (plain, _) = kept_words(sheet, &Change::Keep, None, &done, false, true);
        assert_eq!(plain, crate::sheet_panel::sheet_line(&done, false, true));
        let (_, card) = kept_words(
            Some("card"),
            &Change::Keep,
            Some(line()),
            &done,
            false,
            true,
        );
        assert_eq!(card, Some(line()));
        let (_, card) = kept_words(Some("card"), &Change::Keep, None, &done, false, true);
        assert_eq!(card, pill::dictation_message(&done));
        let shown = pill::change_for(&done);
        assert_eq!(
            kept_words(sheet, &shown, Some(line()), &done, false, true),
            (None, None)
        );
        assert_eq!(
            kept_words(
                Some("pill"),
                &Change::Keep,
                Some(line()),
                &done,
                false,
                true
            ),
            (None, None)
        );
    }

    /// #723, #832: the close of a dictation that moved tells it, once: on the pill, or, when the
    /// sheet or a card stays on the panel, in its words (review 1 of round 5); a status that is
    /// not its close leaves the move for the close.
    #[test]
    fn the_closing_pill_tells_a_move_once() {
        use hyperme_core::microphones::{Moved, Silent};
        let last = hyperme_platform::microphone::LastUsed::default();
        let done = Status::Done {
            raw: false,
            via: None,
        };
        let label = |change: pill::Change| match change {
            pill::Change::Show(view) => view.label,
            other => panic!("{other:?}"),
        };
        last.tell_moved(Moved {
            from: Silent::Mac,
            to: "headset".into(),
            skipped: false,
        });
        let recording = pill::change_for(&Status::Recording);
        assert_eq!(
            panel_with_moved(&Status::Recording, recording.clone(), &last),
            (recording, None)
        );
        let (change, aside) = panel_with_moved(&done, pill::change_for(&done), &last);
        assert_eq!(
            (label(change), aside),
            ("Mac mic silent · used headset".to_owned(), None)
        );
        let (change, _) = panel_with_moved(&done, pill::change_for(&done), &last);
        assert_eq!(label(change), "Pasted", "told once");
        // The sheet or a card stays on the panel (Keep): the words come back for its line.
        last.tell_moved(Moved {
            from: Silent::Mac,
            to: "headset".into(),
            skipped: true,
        });
        let (change, aside) = panel_with_moved(&done, pill::Change::Keep, &last);
        assert_eq!(change, pill::Change::Keep);
        assert_eq!(
            aside.map(|view| view.label).as_deref(),
            Some("Mac mic silent · used headset"),
            "told on the sheet or card"
        );
        assert_eq!(last.take_moved(), None, "taken once");
    }

    /// #723 AC-5: each change of the microphone in use tells an open Settings page, through
    /// Home's refresh event with the microphone's target; the same microphone again tells
    /// nothing.
    #[test]
    fn a_change_of_microphone_tells_the_settings_page() {
        use std::sync::{Arc, Mutex};
        use tauri::Listener;

        let app = tauri::test::mock_app();
        crate::bindings::events().mount_events(app.handle());
        let heard = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = heard.clone();
        app.listen_any("home://refresh", move |event| {
            sink.lock().unwrap().push(event.payload().to_owned());
        });
        let last = hyperme_platform::microphone::LastUsed::default();
        super::tell_settings_of_each_microphone(app.handle(), &last);
        last.set("built-in".into());
        last.set("built-in".into());
        last.set("headset".into());
        assert_eq!(
            *heard.lock().unwrap(),
            vec!["\"microphone\"", "\"microphone\""]
        );
    }
}
