//! Settings (docs/UX.md, "Settings window"; spec R-24, R-25): a sheet inside the Home window's
//! page, created when opened and dropped when closed, so it costs no memory while closed. Every change saves at once to `config.toml`; keys go straight to the keychain and are
//! never sent back to the page.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use hyperme_core::config::{
    self, Config, ConfigError, Hotkey, Protocol, ResolvedTask, Retention, Role,
};
use hyperme_core::secrets::SecretStore;
use hyperme_core::traits::SpeechProvider;
use hyperme_platform::keychain::KeychainStore;
use hyperme_platform::permissions;
use hyperme_providers::any;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tauri_specta::Event as _;

fn config_path(app: &AppHandle) -> PathBuf {
    crate::runtime::config_file(app).path().to_owned()
}

/// Whether the Settings sheet is showing in Home, so an approval card has somewhere to appear
/// (specs/166, R-9).
static SHEET_OPEN: AtomicBool = AtomicBool::new(false);
/// The section to open once a Home page that is still loading asks for it.
static PENDING: Mutex<Option<String>> = Mutex::new(None);

/// Whether the Settings sheet is open in Home.
pub fn is_open() -> bool {
    SHEET_OPEN.load(Ordering::SeqCst)
}

/// Opens Settings at `section` (`providers`, for example) as a sheet inside the Home window, as in
/// Wispr Flow (V0.1 redesign, owner, 27 November 2026). The sheet is part of Home's page, so its
/// rounded corners sit inside Home's native frame and no transparent window is faked
/// (docs/DESIGN.md, "Windows"); it also costs no web view of its own. Home opens first if it is
/// closed. The menu, the walkthrough, Gmail approvals and Home itself all come here.
pub fn open(app: &AppHandle, section: &str) {
    *PENDING.lock().unwrap_or_else(PoisonError::into_inner) = Some(section.to_owned());
    if app.get_webview_window(crate::home::HOME).is_none() {
        // The page takes the pending section once it has loaded (`settings_pending`).
        crate::home::open(app, "home");
        return;
    }
    crate::home::bring_to_front(app);
    if let Some(home) = app.get_webview_window(crate::home::HOME) {
        let section = serde_json::json!(section);
        let _ = home.eval(format!("window.openSettings && openSettings({section})"));
    }
}

/// The section a freshly loaded Home page should open the sheet at, if any.
#[tauri::command]
#[specta::specta]
pub fn settings_pending() -> Option<String> {
    PENDING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

/// The page tells Rust the sheet is showing.
#[tauri::command]
#[specta::specta]
pub fn settings_opened() {
    PENDING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    SHEET_OPEN.store(true, Ordering::SeqCst);
}

/// The page tells Rust the sheet closed: its × button, Esc, or a click on Home's dimmed page.
#[tauri::command]
#[specta::specta]
pub fn settings_closed() {
    sheet_gone();
}

/// The sheet is gone, by its own close or with Home: an approval card left open answers nothing
/// (specs/166, R-9).
pub fn sheet_gone() {
    if SHEET_OPEN.swap(false, Ordering::SeqCst) {
        crate::approvals::window_closed();
    }
}

/// What the page shows. Never holds a key: only whether one is set.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename = "SettingsView")]
pub struct View {
    config: Option<ConfigView>,
    /// Why the config could not be read, if it could not.
    config_error: Option<String>,
    /// Keys in the file this version does not know, kept and ignored (#327): for the Setup
    /// check, one line each with its line number.
    config_warnings: Vec<String>,
    config_path: String,
    keys: KeysView,
    /// Settings → Providers' table of roles (specs/96-provider-settings, R-6).
    roles: Vec<RoleView>,
    /// Every provider dictation may send to, fallbacks included, for Privacy (R-29).
    destinations: Vec<config::Destination>,
    /// Advanced's "Voice commands model" row (spec 1037, R-10, R-14), when the config was read.
    commands: Option<CommandsView>,
    setup: SetupView,
    version: &'static str,
    /// The native bubble is on screen (macOS): General shows "Reset position" (spec 391, R-11).
    bubble: bool,
}

/// Advanced's "Voice commands model" row (spec 1037, R-10, R-10a, R-14): the model that runs
/// commands, whether Automatic chose it and why, and the models the person may pick instead.
#[derive(Debug, Serialize, specta::Type)]
struct CommandsView {
    /// No `[models.commands]`: Automatic chose (R-11).
    automatic: bool,
    /// Under Automatic, which model it chose and why, in one line (R-14); empty for a pick.
    line: String,
    provider: String,
    provider_name: String,
    model: String,
    /// The level it runs at; none for the provider's default.
    reasoning: Option<String>,
    /// The levels the model takes, for the level control shown for a pick (R-10a).
    levels: Vec<String>,
    /// Every model that calls tools, of each provider with a key (R-10).
    options: Vec<CommandsOption>,
    /// "Let Hyper work things out": who gets what Hyper reads, or why it does nothing (spec 922).
    agent: config::AgentView,
}

/// One model the "Voice commands model" menu offers (R-10, R-10a).
#[derive(Debug, Serialize, specta::Type)]
struct CommandsOption {
    provider: String,
    provider_name: String,
    model: String,
    /// The level it is picked at: a scored model's measured level, so the pick is scored (R-1);
    /// none, the provider's default, for any other.
    level: Option<String>,
}

/// The "Voice commands model" row from the held choice (spec 1037, R-10, R-10a, R-14).
fn commands_view(
    config: &Config,
    choice: &config::CommandsChoice,
    keys: &dyn SecretStore,
) -> CommandsView {
    let task = &choice.task;
    let name = |id: &str| {
        config
            .provider(id)
            .map_or(id, |p| p.name.as_str())
            .to_owned()
    };
    let line = match choice.how {
        config::How::Picked => String::new(),
        config::How::Automatic => format!(
            "Automatic: {} {}, the most accurate of your providers on HyperMe's command test{}",
            name(&task.provider),
            task.model,
            choice
                .score
                .as_ref()
                .and_then(|s| month_year(&s.measured))
                .map(|when| format!(" ({when})"))
                .unwrap_or_default()
        ),
        config::How::Unmeasured => format!(
            "Automatic: {} {}, not yet measured for commands",
            name(&task.provider),
            task.model
        ),
    };
    let options = config
        .providers_for(Role::Commands)
        .filter(|(id, _)| any::key_ready(config, id, keys))
        .flat_map(|(id, entry)| {
            entry
                .models
                .iter()
                .filter(|m| m.tools)
                .map(move |m| CommandsOption {
                    provider: id.to_owned(),
                    provider_name: entry.name.clone(),
                    model: m.id.clone(),
                    level: m
                        .commands
                        .iter()
                        .filter(|s| s.split == config::JOINED && s.answers > 0)
                        // Of several joined scores, the most accurate, then the cheapest, as
                        // Automatic weighs them (review of PR 1105).
                        .max_by(|a, b| {
                            let share = |s: &config::CommandScore| {
                                f64::from(s.right) / f64::from(s.answers)
                            };
                            share(a)
                                .total_cmp(&share(b))
                                .then(b.usd_per_command.total_cmp(&a.usd_per_command))
                        })
                        .map(|s| s.reasoning.clone()),
                })
        })
        .collect();
    CommandsView {
        automatic: choice.how != config::How::Picked,
        line,
        provider: task.provider.clone(),
        provider_name: name(&task.provider),
        model: task.model.clone(),
        reasoning: task.reasoning.clone(),
        levels: config
            .provider(&task.provider)
            .and_then(|p| p.models.iter().find(|m| m.id == task.model))
            .map(|m| m.reasoning.clone())
            .unwrap_or_default(),
        options,
        agent: config.agent_view(choice.score.is_some(), |id| {
            any::key_ready(config, id, keys)
        }),
    }
}

/// "December 2026" from a measurement's date, `2026-12-18`.
fn month_year(date: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let (year, rest) = date.split_once('-')?;
    let month: usize = rest.get(..2)?.parse().ok()?;
    Some(format!("{} {year}", MONTHS.get(month.checked_sub(1)?)?))
}

/// One row of the providers table: a role, what it uses, and what it could use.
#[derive(Debug, Serialize, specta::Type)]
struct RoleView {
    role: &'static str,
    label: &'static str,
    provider: String,
    model: String,
    /// Cleanup only.
    reasoning_effort: Option<String>,
    /// The providers that can fill the role, recommended first (R-7).
    providers: Vec<ProviderView>,
    /// The role's fallback, when one is set (R-24). `ready` is false when its key is missing,
    /// which turns its row red in the Setup check (R-24a).
    fallback: Option<FallbackView>,
    /// Issue 1025, AC-3: speech whose main or fallback provider takes Speechmatics'
    /// `language_hints`, so the page shows "I dictate in English and Spanish".
    language_hints: bool,
}

#[derive(Debug, Serialize, specta::Type)]
struct FallbackView {
    provider: String,
    name: String,
    model: String,
    ready: bool,
}

/// A provider in a role's menu. Never holds a key: only whether one is set.
#[derive(Debug, Serialize, specta::Type)]
struct ProviderView {
    id: String,
    name: String,
    recommended: bool,
    key_required: bool,
    has_key: bool,
    has_key_page: bool,
    /// One line beside the key field while there is no key, from the catalogue.
    key_note: Option<String>,
    /// One line on what the provider may do with what it is sent, always shown (#1043, AC-5).
    data_note: Option<String>,
    /// Whether the catalogue names the provider's data settings page, for the note's link.
    has_data_page: bool,
    models: Vec<ModelView>,
}

#[derive(Debug, Serialize, specta::Type)]
struct ModelView {
    id: String,
    reasoning_effort: Vec<String>,
}

#[derive(Debug, Serialize, specta::Type)]
struct ConfigView {
    hotkey: String,
    /// The optional command key, as the config writes it; `None` when unset (spec 27, R-26).
    command_hotkey: Option<String>,
    /// The quick-sheet shortcut the user set, `"off"` for none; `None` for the default ⌥Space
    /// (spec 391, R-6).
    sheet_hotkey: Option<String>,
    /// What the shortcut in use shares a key with ("dictation key", "command key"), so it is
    /// not listened to (AC-17); `None` when it is free.
    sheet_hotkey_clash: Option<String>,
    min_hold_ms: u64,
    max_length_s: u64,
    short_dictation_words: u32,
    sounds: bool,
    show_while_idle: bool,
    mute_while_dictating: bool,
    /// #645, AC-6: "With Bluetooth headphones, listen with the Mac's microphone".
    built_in_mic_with_bluetooth: bool,
    speech_provider: String,
    /// Issue 1025, AC-3: "I dictate in English and Spanish".
    english_and_spanish_only: bool,
    /// "Let Hyper work things out" (spec 922, R-48).
    work_it_out: bool,
    speech_model: String,
    speech_endpoint: String,
    cleanup_provider: String,
    cleanup_model: String,
    cleanup_endpoint: String,
    reasoning_effort: String,
    deadline_ms: u64,
    history: bool,
    retention_days: Option<u32>,
    size_limit_mb: u64,
    keep_traces: bool,
    keep_chats: bool,
    chats_retention_days: Option<u32>,
    keep_usage: bool,
    timing_log: bool,
    /// The rows of the Alerts group (specs/1291-alerts, R-62), as in use: "10", "0" or "off".
    alert_todos: String,
    /// "calendar", "join" or "off".
    alert_meetings: String,
    /// "09:00".
    alert_no_hour: String,
}

#[derive(Debug, Serialize, specta::Type)]
struct KeysView {
    speech: bool,
    cleanup: bool,
}

#[derive(Debug, Serialize, specta::Type)]
struct SetupView {
    accessibility: bool,
    input_monitoring: bool,
    /// macOS said denied or restricted (issue 692); never asked is not blocked.
    microphone_blocked: bool,
    /// The terminal that holds the permissions while HyperMe runs as a bare binary.
    host_app: Option<String>,
}

fn hotkey_text(hotkey: &Hotkey) -> String {
    match hotkey {
        Hotkey::Fn => "fn".to_owned(),
        Hotkey::RightOption => "right_option".to_owned(),
        Hotkey::Chord { modifiers, key } => {
            let mut parts: Vec<String> = modifiers
                .iter()
                .map(|m| format!("{m:?}").to_lowercase())
                .collect();
            parts.push(key.clone());
            parts.join("+")
        }
    }
}

fn config_view(config: &Config) -> ConfigView {
    ConfigView {
        hotkey: hotkey_text(&config.dictation.hotkey),
        command_hotkey: config.dictation.command_hotkey.as_ref().map(hotkey_text),
        sheet_hotkey: config.dictation.sheet_hotkey.as_ref().map(|set| match set {
            hyperme_core::config::SheetHotkey::Off => {
                hyperme_core::config::SHEET_HOTKEY_OFF.to_owned()
            }
            hyperme_core::config::SheetHotkey::Key(key) => hotkey_text(key),
        }),
        sheet_hotkey_clash: config.dictation.sheet_shortcut_clash().map(str::to_owned),
        min_hold_ms: config.dictation.min_hold_ms,
        max_length_s: config.dictation.max_length_s,
        short_dictation_words: config.dictation.short_dictation_words,
        sounds: config.dictation.sounds,
        show_while_idle: config.dictation.show_while_idle,
        mute_while_dictating: config.dictation.mute_while_dictating,
        built_in_mic_with_bluetooth: config.dictation.built_in_mic_with_bluetooth,
        speech_provider: config.speech.provider.clone(),
        english_and_spanish_only: config.speech.english_and_spanish_only,
        work_it_out: config.commands.work_it_out,
        speech_model: config.speech.model.clone(),
        speech_endpoint: config.speech.endpoint.clone(),
        cleanup_provider: config.cleanup.provider.clone(),
        cleanup_model: config.cleanup.model.clone(),
        cleanup_endpoint: config.cleanup.endpoint.clone(),
        reasoning_effort: config.cleanup.reasoning_effort.clone(),
        deadline_ms: config.cleanup.deadline_ms,
        history: config.history.enabled,
        retention_days: match config.history.retention_days {
            Retention::Days(days) => Some(days),
            Retention::Unlimited => None,
        },
        size_limit_mb: config.history.size_limit_mb,
        keep_traces: config.history.keep_traces,
        keep_chats: config.history.keep_chats,
        chats_retention_days: match config.history.chats_retention_days {
            Retention::Days(days) => Some(days),
            Retention::Unlimited => None,
        },
        keep_usage: config.history.keep_usage,
        timing_log: config.timing.log,
        alert_todos: config.alerts.todos_text(),
        alert_meetings: config.alerts.meetings_text().to_owned(),
        alert_no_hour: config.alerts.no_hour_text(),
    }
}

/// `commands` is the model that runs voice commands, the held choice (spec 1037, R-12a).
fn roles_view(config: &Config, keys: &dyn SecretStore, commands: &ResolvedTask) -> Vec<RoleView> {
    // Spec 27, R-25: the Commands row.
    [
        (Role::Speech, "Dictation speech"),
        (Role::Cleanup, "Dictation cleanup"),
        (Role::Commands, "Voice commands"),
    ]
    .into_iter()
    .map(|(role, label)| {
        let (provider, model, reasoning_effort) = match role {
            Role::Speech => (&config.speech.provider, &config.speech.model, None),
            Role::Cleanup => (
                &config.cleanup.provider,
                &config.cleanup.model,
                Some(config.cleanup.reasoning_effort.clone()),
            ),
            // Spec 560, R-51: the commands task's model and level.
            Role::Commands => (
                &commands.provider,
                &commands.model,
                commands.reasoning.clone(),
            ),
        };
        let recommended = Config::recommended(role).0;
        let fallback = match role {
            Role::Cleanup => config.cleanup.fallback.as_ref(),
            Role::Speech => config.speech.fallback.as_ref(),
            // Commands use the cleanup fallback (R-21): no row of their own.
            Role::Commands => None,
        }
        .map(|f| FallbackView {
            provider: f.provider.clone(),
            name: config
                .provider(&f.provider)
                .map_or_else(|| f.provider.clone(), |p| p.name.clone()),
            model: f.model.clone(),
            ready: any::fallback_ready(config, role, keys).unwrap_or(false),
        });
        let hints = |id: &str| {
            config
                .provider(id)
                .is_some_and(|p| p.protocol == Protocol::SpeechmaticsRt)
        };
        let language_hints = role == Role::Speech
            && (hints(provider)
                || config
                    .speech
                    .fallback
                    .as_ref()
                    .is_some_and(|f| hints(&f.provider)));
        RoleView {
            fallback,
            language_hints,
            role: role.section(),
            label,
            provider: provider.clone(),
            model: model.clone(),
            reasoning_effort,
            providers: config
                .providers_for(role)
                .map(|(id, entry)| ProviderView {
                    id: id.to_owned(),
                    name: entry.name.clone(),
                    recommended: id == recommended,
                    key_required: entry.key_required,
                    has_key: matches!(keys.get(config.key_account(id)), Ok(Some(_))),
                    has_key_page: entry.key_url.is_some(),
                    key_note: entry.key_note.clone(),
                    data_note: entry.data_note.clone(),
                    has_data_page: entry.data_url.is_some(),
                    // The Commands row offers only the models that call tools (R-25, AC-12).
                    models: entry
                        .models
                        .iter()
                        .filter(|m| role != Role::Commands || m.tools)
                        .map(|m| ModelView {
                            id: m.id.clone(),
                            // The whole menu: cleanup's efforts over chat completions, or the
                            // levels a task may ask of the model (spec 560, R-10, D-9).
                            reasoning_effort: match role {
                                Role::Commands => m.reasoning.clone(),
                                _ => m.cleanup_efforts(),
                            },
                        })
                        .collect(),
                })
                .collect(),
        }
    })
    .collect()
}

fn load(app: &AppHandle) -> Result<Arc<Config>, String> {
    crate::runtime::config(app).map_err(|e| e.to_string())
}

#[tauri::command(async)]
#[specta::specta]
pub fn settings_view(app: AppHandle) -> View {
    let path = config_path(&app);
    let loaded = load(&app);
    let keys = provider_keychain();
    let choice = crate::runtime::commands_choice(&app);
    let commands = choice.task.clone();
    let config = loaded.as_deref().ok();
    // A provider that shares another's key (D-2) reads that one.
    let has_key = |provider: Option<&str>| {
        provider.is_some_and(|p| {
            let account = config.map_or(p, |c| c.key_account(p));
            matches!(keys.get(account), Ok(Some(_)))
        })
    };
    View {
        keys: KeysView {
            speech: has_key(config.map(|c| c.speech.provider.as_str())),
            cleanup: has_key(config.map(|c| c.cleanup.provider.as_str())),
        },
        roles: config.map_or_else(Vec::new, |c| roles_view(c, &keys, &commands)),
        destinations: config.map_or_else(Vec::new, |c| c.destinations(&commands)),
        commands: config.map(|c| commands_view(c, &choice, &keys)),
        config: config.map(config_view),
        config_warnings: config.map_or_else(Vec::new, |c| {
            c.unknown_keys().iter().map(ToString::to_string).collect()
        }),
        config_error: loaded.err(),
        config_path: path.display().to_string(),
        setup: SetupView {
            accessibility: permissions::accessibility(),
            // Issue 692: no "Allowed" while the launch check found the key cannot reach HyperMe.
            input_monitoring: crate::walkthrough::input_monitoring()
                && !crate::permission_notice::missing_now()
                    .has(crate::permission_notice::Permission::InputMonitoring),
            microphone_blocked: matches!(
                permissions::microphone(),
                permissions::MicrophoneAccess::Denied | permissions::MicrophoneAccess::Restricted
            ),
            host_app: permissions::host_app(),
        },
        version: env!("CARGO_PKG_VERSION"),
        bubble: bubble_shown(),
    }
}

/// Spec 391, R-11: the native bubble exists, as for the menu's "Reset position".
fn bubble_shown() -> bool {
    #[cfg(target_os = "macos")]
    return crate::native_bubble::mac::active();
    #[cfg(not(target_os = "macos"))]
    false
}

/// Spec 391, R-11 (#454): General's "Reset position", the same reset as the menu item's.
#[tauri::command(async)]
#[specta::specta]
pub fn bubble_reset_position(app: AppHandle) {
    #[cfg(target_os = "macos")]
    crate::native_bubble::mac::reset_position(&app);
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// A JSON value from the page as a TOML value: `true`, `2000` or a quoted string.
fn toml_value(value: &Value) -> Result<String, String> {
    match value {
        Value::Bool(b) => Ok(b.to_string()),
        Value::Number(n) if n.is_u64() => Ok(n.to_string()),
        Value::String(s) => Ok(toml_string(s)),
        other => Err(format!("{other} is not a setting value")),
    }
}

/// A TOML basic string, escaped.
fn toml_string(s: &str) -> String {
    let mut out = String::from('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The config text a Test builds its candidate from: moved to `[models]` first when the start-up
/// move could not be written, as a saved edit is (spec 560, R-33c), so Test and the saved
/// choice agree.
fn moved_text(text: &str) -> String {
    match config::migrate_models(text) {
        Ok(Some(migration)) => migration.text,
        _ => text.to_owned(),
    }
}

/// The Commands row's level (spec 560, R-51): a shared word, or empty for "Provider default",
/// which writes no `reasoning` in `[models.commands]` (R-11c), on the model the row shows, the
/// held choice (spec 1037, R-11).
fn commands_level(
    text: &str,
    shown: &config::CommandsChoice,
    level: &str,
) -> Result<String, ConfigError> {
    config::set_commands_level(text, shown, Some(level).filter(|l| !l.is_empty()))
}

/// Saves one setting. A provider or model change reaches the next dictation at once (specs/96-
/// provider-settings, R-8); other changes take effect after a restart, which the page offers.
#[tauri::command(async)]
#[specta::specta]
pub fn settings_set(
    app: AppHandle,
    section: String,
    key: String,
    value: Value,
) -> Result<(), String> {
    // The command key is optional: an empty value turns it off (spec 27, R-26). An empty
    // quick-sheet shortcut goes back to ⌥Space (spec 391, R-6).
    if section == "dictation"
        && (key == "command_hotkey" || key == "sheet_hotkey")
        && value.as_str() == Some("")
    {
        return rewrite_config(&app, |text| config::clear_value(text, &section, &key));
    }
    // Spec 560, R-51: the Commands row's level is the commands task's, in `[models.commands]`.
    if section == "commands" && key == "reasoning_effort" {
        let level = value.as_str().ok_or("the level must be a word")?.to_owned();
        let shown = crate::runtime::commands_choice(&app);
        rewrite_config(&app, |text| commands_level(text, &shown, &level))?;
        use_new_providers(&app);
        return Ok(());
    }
    // Spec 12, R-116: with chats not kept, learning from them is off, and does not come back by itself.
    let chats = (section == "history" && key == "keep_chats")
        .then(|| value.as_bool())
        .flatten();
    let value = toml_value(&value)?;
    rewrite_config(&app, |text| match chats {
        Some(keep) => config::set_learning(text, config::SetLearning::KeepChats(keep)),
        None => config::set_value(text, &section, &key, &value),
    })?;
    // A change to a model row reaches the next dictation or command (AC-12).
    if section == "speech" || section == "cleanup" || section == "commands" {
        use_new_providers(&app);
    }
    if section == "dictation" && key == "mute_while_dictating" {
        // Reaches the next dictation without a restart (#221).
        crate::runtime::set_mute(&app, value == "true");
    }
    if section == "dictation" && key == "built_in_mic_with_bluetooth" {
        // Reaches the next dictation without a restart (#645, AC-6).
        crate::runtime::set_built_in_with_bluetooth(&app, value == "true");
    }
    if section == "history" {
        // Turning traces off, or a new retention, applies now (spec 182, R-9a).
        crate::runtime::refresh_traces(&app);
        crate::runtime::refresh_chats(&app);
        crate::runtime::refresh_usage(&app);
    }
    if section == "alerts" {
        crate::tasks::follow_alert_settings(&app);
    }
    Ok(())
}

/// One microphone in Settings: connected now or only remembered from the user's order.
#[derive(Debug, Serialize, PartialEq, specta::Type)]
pub struct MicrophoneView {
    name: String,
    connected: bool,
    /// The system's default input now.
    default: bool,
}

/// The user's order first, then the other connected microphones (#221, AC-2, AC-3). `ordered`
/// says whether the user has set an order; without one the system default is used.
#[derive(Debug, Serialize, specta::Type)]
pub struct MicrophonesView {
    ordered: bool,
    microphones: Vec<MicrophoneView>,
    /// The microphone the last dictation recorded from since launch; empty before one (#645,
    /// AC-6).
    last_used: String,
}

fn microphones_view(
    preferred: &[String],
    connected: &[String],
    default: Option<&str>,
) -> MicrophonesView {
    let mut names: Vec<&String> = preferred.iter().collect();
    names.extend(connected.iter().filter(|c| !preferred.contains(c)));
    names.dedup();
    if preferred.is_empty() {
        // With no order the system default is the one in use: it leads.
        names.sort_by_key(|n| Some(n.as_str()) != default);
    }
    MicrophonesView {
        last_used: String::new(),
        ordered: !preferred.is_empty(),
        microphones: names
            .into_iter()
            .map(|name| MicrophoneView {
                name: name.clone(),
                connected: connected.contains(name),
                default: Some(name.as_str()) == default,
            })
            .collect(),
    }
}

/// The microphones for Settings, read when the page asks: nothing watches devices meanwhile.
#[tauri::command(async)]
#[specta::specta]
pub fn microphones_list(app: AppHandle) -> MicrophonesView {
    let preferred = crate::runtime::config(&app)
        .map(|c| c.dictation.microphones.clone())
        .unwrap_or_default();
    let (connected, default) = hyperme_platform::microphone::microphones();
    MicrophonesView {
        last_used: crate::runtime::last_microphone(&app).unwrap_or_default(),
        ..microphones_view(&preferred, &connected, default.as_deref())
    }
}

/// Saves the user's order of microphones; an empty list is the system default (#221, AC-2).
/// The next dictation uses it, without a restart.
#[tauri::command(async)]
#[specta::specta]
pub fn microphones_set(app: AppHandle, names: Vec<String>) -> Result<(), String> {
    let list = names
        .iter()
        .map(|n| toml_string(n))
        .collect::<Vec<_>>()
        .join(", ");
    rewrite_config(&app, |text| {
        config::set_value(text, "dictation", "microphones", &format!("[{list}]"))
    })?;
    crate::runtime::set_microphones(&app, names);
    Ok(())
}

/// Rewrites `config.toml` with `change`, which validates the result. Writes beside the file,
/// then renames, so a crash never leaves half a config.
fn rewrite_config(
    app: &AppHandle,
    change: impl FnOnce(&str) -> Result<String, ConfigError>,
) -> Result<(), String> {
    let file = crate::runtime::config_file(app);
    let before = file.load().ok().map(|config| config.meetings.keep_sound);
    let config = file.rewrite(change).map_err(|e| e.to_string())?;
    // Spec 1293 (R-40): a shorter time for the sound of meetings counts from now.
    if before != Some(config.meetings.keep_sound) {
        crate::meetings::tidy(app);
    }
    Ok(())
}

/// Hands the providers now in the config to the next dictation (R-8), and tells a waiting
/// walkthrough. A provider that cannot be built yet (no key) leaves the one in use (R-12).
fn use_new_providers(app: &AppHandle) {
    providers_changed(app);
    if let Err(why) = crate::runtime::reload_providers(app) {
        tracing::warn!("providers unchanged: {why}");
    }
}

fn role_named(role: &str) -> Result<Role, String> {
    match role {
        "speech" => Ok(Role::Speech),
        "cleanup" => Ok(Role::Cleanup),
        "commands" => Ok(Role::Commands),
        other => Err(format!("{other} is not a provider role")),
    }
}

/// Picks a role's provider and model from the providers table (R-8). A provider with no key yet
/// is not saved: the page shows the key field, and the role keeps the provider it has until the
/// new one's key passes Test (R-12). Returns `saved` or `needs_key`.
#[tauri::command(async)]
#[specta::specta]
pub fn provider_choose(
    app: AppHandle,
    role: String,
    provider: String,
    model: String,
) -> Result<&'static str, String> {
    let role = role_named(&role)?;
    let config = load(&app)?;
    if !any::key_ready(&config, &provider, &provider_keychain()) {
        return Ok("needs_key");
    }
    rewrite_config(&app, |text| {
        config::choose_provider(text, role, &provider, &model)
    })?;
    use_new_providers(&app);
    Ok("saved")
}

/// Advanced's "Voice commands model" (spec 1037, R-10, R-11): a model of a provider with a key,
/// at `level` (its measured level, or none for the provider's default), writes
/// `[models.commands]`, even when it is the default model; no `provider` is Automatic, which
/// removes it. The command models are built again on it (R-15).
#[tauri::command(async)]
#[specta::specta]
pub fn commands_model_set(
    app: AppHandle,
    provider: Option<String>,
    model: String,
    level: Option<String>,
) -> Result<(), String> {
    match provider {
        None => rewrite_config(&app, config::set_commands_automatic)?,
        Some(provider) => {
            let config = load(&app)?;
            if !any::key_ready(&config, &provider, &provider_keychain()) {
                return Err(format!("{provider} has no key"));
            }
            // Only a level the model takes (the menu sends its measured one).
            if let Some(level) = &level {
                let takes = config
                    .provider(&provider)
                    .and_then(|p| p.models.iter().find(|m| m.id == model))
                    .is_some_and(|m| m.reasoning.contains(level));
                if !takes {
                    return Err(format!("{model} does not take the level {level}"));
                }
            }
            rewrite_config(&app, |text| {
                config::choose_task_model(
                    text,
                    config::Task::Commands,
                    &provider,
                    &model,
                    level.as_deref(),
                )
            })?;
        }
    }
    use_new_providers(&app);
    Ok(())
}

/// Sets a role's fallback (R-24a): tests the provider and model first, with the key it has,
/// and saves only when Test passes. Returns the time Test took in ms.
#[tauri::command]
#[specta::specta]
pub async fn fallback_set(
    app: AppHandle,
    role: String,
    provider: String,
    model: String,
) -> Result<u64, String> {
    let role = role_named(&role)?;
    if role == Role::Commands {
        return Err("Commands use the language model's fallback".to_owned());
    }
    let path = config_path(&app);
    let (text, _) = crate::runtime::config_file(&app)
        .load_with_text()
        .map_err(|e| e.to_string())?;
    let candidate = config::set_fallback(&moved_text(&text), role, Some((&provider, &model)))
        .map_err(|e| e.to_string())?;
    let config = Config::parse(&candidate, &path).map_err(|e| e.to_string())?;
    let keys = provider_keychain();
    let start = Instant::now();
    match role {
        Role::Cleanup => any::cleanup_fallback(&config, &keys)
            .map_err(|e| e.message)?
            .check()
            .await
            .map_err(|e| e.message)?,
        Role::Commands => return Err("Commands use the language model's fallback".to_owned()),
        Role::Speech => {
            // As Test does for speech: a session with the model opens, and no audio is sent.
            let session = any::speech_fallback(&config, &keys)
                .map_err(|e| e.message)?
                .open()
                .await
                .map_err(|e| e.message)?;
            drop(session);
        }
    }
    let ms = start.elapsed().as_millis() as u64;
    rewrite_config(&app, |text| {
        config::set_fallback(text, role, Some((&provider, &model)))
    })?;
    use_new_providers(&app);
    Ok(ms)
}

/// Removes a role's fallback.
#[tauri::command(async)]
#[specta::specta]
pub fn fallback_clear(app: AppHandle, role: String) -> Result<(), String> {
    let role = role_named(&role)?;
    rewrite_config(&app, |text| config::set_fallback(text, role, None))?;
    use_new_providers(&app);
    Ok(())
}

/// "Reset to recommended": every role back to the recommended pair; keys stay (R-10).
#[tauri::command(async)]
#[specta::specta]
pub fn providers_reset(app: AppHandle) -> Result<(), String> {
    rewrite_config(&app, config::reset_to_recommended)?;
    use_new_providers(&app);
    Ok(())
}

/// "Add a custom endpoint…": a new OpenAI-compatible cleanup provider in `config.toml`.
/// Returns its name in the catalogue. Nothing is sent to it until Test or a dictation (R-30).
#[tauri::command(async)]
#[specta::specta]
pub fn provider_add(app: AppHandle, name: String, endpoint: String) -> Result<String, String> {
    let mut id = String::new();
    rewrite_config(&app, |text| {
        let (updated, added) = config::add_provider(text, &name, &endpoint)?;
        id = added;
        Ok(updated)
    })?;
    Ok(id)
}

/// A server found on this Mac, for the page (R-22).
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct LocalServerView {
    port: u16,
    endpoint: String,
    models: Vec<String>,
}

/// When the user picks Local server: looks on the usual ports on this Mac, all at once, and
/// returns the servers that answer with their models (R-22). Nothing leaves the Mac.
#[tauri::command]
#[specta::specta]
pub async fn local_discover(app: AppHandle) -> Result<Vec<LocalServerView>, String> {
    let config = load(&app)?;
    let ports = config
        .provider("local")
        .map(|p| p.ports.clone())
        .unwrap_or_default();
    Ok(hyperme_providers::local::discover(&ports)
        .await
        .into_iter()
        .map(|found| LocalServerView {
            port: found.port,
            endpoint: found.endpoint,
            models: found.models,
        })
        .collect())
}

/// Uses the local server at `endpoint`, found or typed, with `model` for cleanup (R-21, R-22).
/// It needs no key, so the switch takes effect at once.
#[tauri::command(async)]
#[specta::specta]
pub fn local_use(app: AppHandle, endpoint: String, model: String) -> Result<(), String> {
    let endpoint = endpoint.trim().trim_end_matches('/').to_owned();
    rewrite_config(&app, |text| {
        let chosen = config::choose_provider(text, Role::Cleanup, "local", &model)?;
        config::set_value(&chosen, "cleanup", "endpoint", &toml_string(&endpoint))
    })?;
    model_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove("local");
    use_new_providers(&app);
    Ok(())
}

/// A model menu for the page: the models, and one line when the listing failed.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct ModelMenuView {
    models: Vec<String>,
    notice: Option<String>,
}

/// Model menus fetched this session, by provider (R-15). Only full lists are kept; a new key
/// clears them.
fn model_cache() -> &'static std::sync::Mutex<std::collections::HashMap<String, ModelMenuView>> {
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, ModelMenuView>>,
    > = std::sync::OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// The model menu of `provider`, fetched when the page opens the menu, never on the dictation
/// path (R-15 to R-17).
#[tauri::command]
#[specta::specta]
pub async fn models_list(app: AppHandle, provider: String) -> Result<ModelMenuView, String> {
    let cached = model_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&provider)
        .cloned();
    if let Some(menu) = cached {
        return Ok(menu);
    }
    let config = load(&app)?;
    let menu =
        hyperme_providers::models::model_menu(&config, &provider, &provider_keychain()).await;
    let view = ModelMenuView {
        models: menu.models,
        notice: menu.notice,
    };
    if view.notice.is_none() {
        model_cache()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(provider, view.clone());
    }
    Ok(view)
}

/// The hint line under a role (R-18 to R-20).
#[derive(Debug, Serialize, specta::Type)]
pub struct HintView {
    cost: String,
    speed: String,
    /// Under `docs/results/`, opened with `result_open`.
    source: Option<String>,
    mine: Option<String>,
}

/// The hint for `provider` and `model` in `role`: cost for the user's talking time, measured
/// speed with its source, and, with the timing log on, the user's own median on that provider.
#[tauri::command(async)]
#[specta::specta]
pub fn provider_hint(
    app: AppHandle,
    role: String,
    provider: String,
    model: String,
) -> Result<HintView, String> {
    let role = role_named(&role)?;
    let config = load(&app)?;
    let own = if config.timing.log {
        let column = match role {
            Role::Speech => Some("speech_provider"),
            Role::Cleanup => Some("cleanup_provider"),
            // The timing log has no commands column yet.
            Role::Commands => None,
        };
        let logs = crate::runtime::log_folder(&app);
        column.and_then(|column| {
            std::fs::read_to_string(logs.timing())
                .ok()
                .and_then(|text| hyperme_platform::timing::own_median(&text, column, &provider, 50))
        })
    } else {
        None
    };
    let hint = hyperme_core::hints::hint(
        &config,
        role,
        &provider,
        &model,
        config.dictation.talking_minutes_per_day,
        own,
    );
    Ok(HintView {
        cost: hint.cost,
        speed: hint.speed,
        source: hint.source,
        mine: hint.mine,
    })
}

/// Opens a measurement the hint line cites, from the project's published results.
#[tauri::command]
#[specta::specta]
pub fn result_open(source: String) -> Result<(), String> {
    let name = source
        .strip_prefix("docs/results/")
        .filter(|n| {
            !n.is_empty()
                && n.ends_with(".md")
                && n.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
        .ok_or_else(|| format!("{source} is not a result file"))?;
    hyperme_core::tools::command(hyperme_core::tools::Tool::Open)
        .arg(format!(
            "https://github.com/AndresHG/hyperme/blob/master/docs/results/{name}"
        ))
        .status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// "Get a key" for any provider in the catalogue: opens its key page in the browser.
#[tauri::command]
#[specta::specta]
pub fn provider_key_page(app: AppHandle, provider: String) -> Result<(), String> {
    let config = load(&app)?;
    let url = config
        .provider(&provider)
        .and_then(|p| p.key_url.clone())
        .ok_or_else(|| format!("{provider} has no key page"))?;
    open_catalogue_page(&url, "key page")
}

/// The data note's link (#1043, AC-5): opens the provider's own data settings in the browser.
#[tauri::command]
#[specta::specta]
pub fn provider_data_page(app: AppHandle, provider: String) -> Result<(), String> {
    let config = load(&app)?;
    let url = config
        .provider(&provider)
        .and_then(|p| p.data_url.clone())
        .ok_or_else(|| format!("{provider} has no data settings page"))?;
    open_catalogue_page(&url, "data settings page")
}

/// Opens a page the catalogue names, only at an https address.
fn open_catalogue_page(url: &str, what: &str) -> Result<(), String> {
    if !url.starts_with("https") {
        return Err(format!(
            "the {what} in the catalogue is not an https address"
        ));
    }
    hyperme_core::tools::command(hyperme_core::tools::Tool::Open)
        .arg(url)
        .status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Tells a waiting walkthrough to test the providers again (U-12).
fn providers_changed<R: tauri::Runtime>(app: &AppHandle<R>) {
    let _ = crate::events::ProvidersChanged.emit_to(app, crate::walkthrough::WALKTHROUGH);
}

fn provider_for(app: &AppHandle, role: &str) -> Result<(Config, String), String> {
    let config = (*load(app)?).clone();
    let provider = match role {
        "speech" => config.speech.provider.clone(),
        "cleanup" => config.cleanup.provider.clone(),
        "commands" => crate::runtime::commands_choice(app).task.provider,
        other => return Err(format!("{other} is not a provider role")),
    };
    Ok((config, provider))
}

/// R-25: the key goes straight to the keychain; it is never returned, logged or stored
/// elsewhere. `provider` is the one being picked in the providers table, when it is not yet
/// the role's (R-12); otherwise the role's own provider gets the key.
#[tauri::command(async)]
#[specta::specta]
pub fn key_set(
    app: AppHandle,
    role: String,
    key: String,
    provider: Option<String>,
) -> Result<(), String> {
    let (config, current) = provider_for(&app, &role)?;
    let provider = provider.unwrap_or(current);
    if config.provider(&provider).is_none() {
        return Err(format!("{provider} is not in the provider catalogue"));
    }
    // One key per provider (D-2): OpenAI speech saves the OpenAI key.
    save_key(
        &app,
        &provider_keychain(),
        config.key_account(&provider),
        &key,
    )?;
    // Another key may offer other models.
    model_cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&provider);
    // A new key reaches the next dictation without a restart.
    if let Err(why) = crate::runtime::reload_providers(&app) {
        tracing::warn!("providers unchanged: {why}");
    }
    Ok(())
}

/// The provider keychain service of the dev app, `HyperMe Dev.app` (#841).
const DEV_APP_PROVIDER_SERVICE: &str = "HyperMe Dev";

/// The provider keychain for a kind of copy. The installed app's is service "HyperMe". A test
/// copy by its place shares the installed app's keys so it can dictate, but only reads them: the
/// Keychain keeps every key in one item, rewritten whole on each change, so a test copy that
/// saved or moved a key could replace the owner's (issue 522). The dev app has keys of its own,
/// under [`DEV_APP_PROVIDER_SERVICE`], that it saves: it never names the installed app's item,
/// so it can never read, move or rewrite the owner's keys (#841).
pub fn provider_keychain_for(kind: crate::install::Kind) -> KeychainStore {
    use crate::install::Kind;
    // Spec 671, AC-26: a rig scenario's keys are in memory, empty at start, whatever the copy.
    #[cfg(feature = "rig")]
    if crate::rig::scenario().is_some() {
        return KeychainStore::in_memory("HyperMe");
    }
    if kind == Kind::DevApp {
        return KeychainStore::with_service(DEV_APP_PROVIDER_SERVICE);
    }
    let store = KeychainStore::default();
    if kind.is_test_copy() {
        store.read_only()
    } else {
        store
    }
}

/// This process's provider keychain: read-only in a test copy, its own in the dev app.
pub fn provider_keychain() -> KeychainStore {
    provider_keychain_for(crate::install::running_kind())
}

/// Stores the key, then tells a waiting walkthrough to test it (U-12).
fn save_key<R: tauri::Runtime>(
    app: &AppHandle<R>,
    store: &dyn SecretStore,
    provider: &str,
    key: &str,
) -> Result<(), String> {
    store.set(provider, key).map_err(|e| e.to_string())?;
    providers_changed(app);
    Ok(())
}

/// Whether Test runs on a candidate config for `provider` and `model` rather than the saved
/// one: another provider, or for commands another model than `shown`, the one the row shows
/// (spec 1037, R-16), even on the same provider.
fn tests_a_candidate(
    provider: &str,
    current: &str,
    model: Option<&str>,
    shown: Option<&str>,
) -> bool {
    provider != current || shown.is_some_and(|shown| model.is_some_and(|m| m != shown))
}

/// Tests a key and model against their provider (R-13): opens a speech session with the model
/// (no audio is sent), or has the cleanup model clean one word. Returns the time it took in ms. With `provider` and `model`, tests the
/// pair being picked in the providers table without saving it (R-12).
#[tauri::command]
#[specta::specta]
pub async fn key_test(
    app: AppHandle,
    role: String,
    provider: Option<String>,
    model: Option<String>,
) -> Result<u64, String> {
    // The same path the runtime builds its providers with, so Test and dictation agree.
    let (mut config, current) = provider_for(&app, &role)?;
    let shown = (role == "commands").then(|| crate::runtime::commands_choice(&app).task.model);
    if let Some(provider) =
        provider.filter(|p| tests_a_candidate(p, &current, model.as_deref(), shown.as_deref()))
    {
        let (text, _) = crate::runtime::config_file(&app)
            .load_with_text()
            .map_err(|e| e.to_string())?;
        let model = model.unwrap_or_default();
        let candidate =
            config::choose_provider(&moved_text(&text), role_named(&role)?, &provider, &model)
                .map_err(|e| e.to_string())?;
        config = Config::parse(&candidate, &config_path(&app)).map_err(|e| e.to_string())?;
    }
    let keys = provider_keychain();
    let start = Instant::now();
    if role == "speech" {
        let session = any::speech(&config, &keys)
            .map_err(|e| e.message)?
            .open()
            .await
            .map_err(|e| e.message)?;
        drop(session);
    } else if role == "commands" {
        // Spec 27, R-25: the model must call a tool, not only answer.
        // Spec 1037, R-16: the model Automatic chose or the one picked, from this config.
        let task = crate::runtime::choose_commands(&config, &keys).task;
        let check = any::check_commands(&config, &task, &keys).map_err(|e| e.message)?;
        check.await.map_err(|e| e.message)?;
    } else {
        // R-13: a completion from the chosen model, so a wrong model fails here.
        any::cleanup(&config, &keys)
            .map_err(|e| e.message)?
            .check()
            .await
            .map_err(|e| e.message)?;
    }
    Ok(start.elapsed().as_millis() as u64)
}

/// One tool voice commands can use, for Settings (spec 27, R-27).
#[derive(Debug, Serialize, PartialEq, specta::Type)]
pub struct CommandToolView {
    name: String,
    /// One line on what it does.
    description: String,
    /// `local` (runs at once, ⌘Z), `outside` (a preview first) or `read`.
    class: &'static str,
    /// The connector a tool works through, such as "GitHub" for the ticket tool.
    connector: Option<String>,
    on: bool,
}

/// The tools voice commands can use, with each one's class and switch (R-27): the built-in ones,
/// and a ticket tool while a tracker is connected. `just_dictation` is always on and not listed.
#[tauri::command(async)]
#[specta::specta]
pub fn commands_tools(app: AppHandle) -> Result<Vec<CommandToolView>, String> {
    use hyperme_core::commands::tools::{SWITCHABLE, ToolClass, ToolRegistry};
    let config = load(&app)?;
    let connectors = crate::tasks::connector_registry(&app)?;
    let registry = ToolRegistry::built_in().with_tickets(&connectors, &config.connectors);
    // The ticket tool works through the tracker connected: its name (review of PR 361).
    let tracker = config
        .connectors
        .accounts
        .iter()
        .filter(|account| account.enabled)
        .filter_map(|account| connectors.get(&account.connector))
        .find(|connector| hyperme_core::commands::ticket::tracker_action(connector).is_some())
        .map(|connector| connector.name.clone());
    Ok(registry
        .tools()
        .iter()
        .filter(|tool| SWITCHABLE.contains(&tool.name.as_str()))
        .map(|tool| CommandToolView {
            name: tool.name.clone(),
            description: tool.description.clone(),
            class: match tool.class {
                ToolClass::Local => "local",
                ToolClass::Outside => "outside",
                ToolClass::Read => "read",
            },
            connector: (tool.name == hyperme_core::commands::ticket::CREATE_TICKET)
                .then(|| tracker.clone())
                .flatten(),
            on: !config.commands.off.contains(&tool.name),
        })
        .collect())
}

/// Turns a tool voice commands can use on or off (R-27), in `commands.off`.
#[tauri::command(async)]
#[specta::specta]
pub fn commands_tool_set(app: AppHandle, name: String, on: bool) -> Result<(), String> {
    let config = load(&app)?;
    let mut off: Vec<String> = config
        .commands
        .off
        .iter()
        .filter(|n| **n != name)
        .cloned()
        .collect();
    if !on {
        off.push(name);
    }
    let list = format!(
        "[{}]",
        off.iter()
            .map(|n| format!("{n:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    rewrite_config(&app, |text| {
        config::set_value(text, "commands", "off", &list)
    })
}

/// One of macOS's asking calls; it answers whether the permission is already granted.
type AskingCall = fn() -> bool;

/// macOS's asking call for each permission, the one that adds this app's own row to the list in
/// System Settings, kept as data so a test holds which call goes with which page (#849 AC-5).
const ASKING_CALLS: [(&str, AskingCall); 2] = [
    ("accessibility", permissions::request_accessibility),
    ("input-monitoring", permissions::request_input_monitoring),
];

fn asking_call(page: &str) -> Option<AskingCall> {
    ASKING_CALLS
        .iter()
        .find(|(name, _)| *name == page)
        .map(|(_, call)| *call)
}

/// The System Settings page `page` opens. Before the Accessibility or Input Monitoring page, the
/// dev app makes macOS's asking call (`ask` runs it), the one that adds this app's own row to the
/// list, on every click, not only the first (#849 AC-5): on its first run the owner opened the
/// page and found no "HyperMe Dev" row. The call is about the calling process only, so the
/// installed app's row is never touched. The installed app and a test copy by its place open the
/// page only, as before.
fn permission_page(page: &str, ask: impl FnOnce(AskingCall)) -> Result<&'static str, String> {
    let url = permissions::settings_url(page)
        .ok_or_else(|| format!("{page} is not something Settings opens"))?;
    if crate::install::running_kind() == crate::install::Kind::DevApp
        && let Some(call) = asking_call(page)
    {
        ask(call);
    }
    Ok(url)
}

/// What [`settings_open`] opens for `what`, or nothing when it only asks macOS: the config file,
/// macOS's own dialog for `request-<permission>` (which adds the row and has its own "Open System
/// Settings" button, so the page is not opened as well), or a System Settings page. `ask` runs an
/// asking call, so a test holds which one is made without a real prompt (#849 AC-5).
fn open_target(
    what: &str,
    config: impl FnOnce() -> PathBuf,
    ask: impl FnOnce(AskingCall),
) -> Result<Option<String>, String> {
    if what == "config" {
        return Ok(Some(config().display().to_string()));
    }
    if let Some(call) = what.strip_prefix("request-").and_then(asking_call) {
        ask(call);
        return Ok(None);
    }
    permission_page(what, ask).map(|url| Some(url.to_owned()))
}

/// Runs one of macOS's asking calls. Its answer is not needed: the pages poll the checks.
fn run_asking_call(call: AskingCall) {
    let _ = call();
}

/// Opens a System Settings page or the config file.
#[tauri::command]
#[specta::specta]
pub fn settings_open(app: AppHandle, what: String) -> Result<(), String> {
    let Some(target) = open_target(&what, || config_path(&app), run_asking_call)? else {
        return Ok(());
    };
    run_open(&target)
}

/// Opens a file or a page of System Settings with macOS's `open`.
pub(crate) fn run_open(target: &str) -> Result<(), String> {
    hyperme_core::tools::command(hyperme_core::tools::Tool::Open)
        .arg(target)
        .status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Restarts HyperMe so saved settings take effect; a changed correction in Home asks first
/// (#375, AC-7).
#[tauri::command]
#[specta::specta]
pub fn app_restart(app: AppHandle) {
    crate::home::end(&app, crate::home::End::Restart);
}

/// The file in the app's data folder that holds the quick panel's remembered size (spec 1049,
/// 5.3; spec 391 R-41): `{"quick_panel_size":{"w":W,"h":H}}`. Window state, like Hyper's places
/// (`bubble-place.json`), so it is not in `config.toml`.
pub const QUICK_PANEL_FILE: &str = "quick-panel.json";

#[derive(serde::Deserialize, Serialize)]
struct QuickPanelFile {
    quick_panel_size: QuickPanelSize,
}

#[derive(serde::Deserialize, Serialize)]
struct QuickPanelSize {
    w: f64,
    h: f64,
}

/// The quick panel's remembered size in the data folder `dir`: 420 by 520 when there is none, or
/// when it does not read as two finite numbers.
pub fn quick_panel_size_in(dir: &std::path::Path) -> hyperme_core::geometry::Size {
    std::fs::read_to_string(dir.join(QUICK_PANEL_FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<QuickPanelFile>(&text).ok())
        .map(|f| f.quick_panel_size)
        .filter(|s| s.w.is_finite() && s.h.is_finite())
        .map_or(hyperme_core::geometry::SHEET_DEFAULT, |s| {
            hyperme_core::geometry::Size {
                width: s.w,
                height: s.h,
            }
        })
}

/// Remembers `size` as the quick panel's size in the data folder `dir`, written atomically (a
/// temporary file renamed over it, as Hyper's places are).
pub fn save_quick_panel_size_in(
    dir: &std::path::Path,
    size: hyperme_core::geometry::Size,
) -> std::io::Result<()> {
    let file = QuickPanelFile {
        quick_panel_size: QuickPanelSize {
            w: size.width,
            h: size.height,
        },
    };
    let text = serde_json::to_string(&file).map_err(std::io::Error::other)?;
    hyperme_platform::whole_file::write_atomically(&dir.join(QUICK_PANEL_FILE), &text)
}

/// The quick panel's remembered size, read when it opens (spec 1049, 5.3).
pub fn quick_panel_size(app: &AppHandle) -> hyperme_core::geometry::Size {
    quick_panel_size_in(&crate::runtime::data_dir(app))
}

/// Remembers the quick panel's size when the grip is let go or reset (spec 1049, 5.3). The
/// panel keeps it for this opening whether or not the write works.
pub fn save_quick_panel_size(app: &AppHandle, size: hyperme_core::geometry::Size) {
    if let Err(error) = save_quick_panel_size_in(&crate::runtime::data_dir(app), size) {
        tracing::warn!("could not save the quick panel's size: {error}");
    }
}

#[cfg(test)]
mod tests {
    /// Spec 1049 5.3 (spec 391 R-41): the quick panel's size, once remembered, is read back as a
    /// restart reads it; none saved, or one that is not two finite numbers, is 420 by 520.
    #[test]
    fn remembered_size_survives_a_restart() {
        use hyperme_core::geometry::{SHEET_DEFAULT, Size};
        let dir = std::env::temp_dir().join(format!("hyperme-1049-size-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(
            super::quick_panel_size_in(&dir),
            SHEET_DEFAULT,
            "none saved"
        );
        let size = Size {
            width: 512.5,
            height: 444.0,
        };
        super::save_quick_panel_size_in(&dir, size).unwrap();
        assert_eq!(super::quick_panel_size_in(&dir), size);
        for bad in [
            r#"{"quick_panel_size":{"w":null,"h":520}}"#,
            r#"{"quick_panel_size":{"w":1e999,"h":520}}"#,
            "not json",
        ] {
            std::fs::write(dir.join(super::QUICK_PANEL_FILE), bad).unwrap();
            assert_eq!(super::quick_panel_size_in(&dir), SHEET_DEFAULT, "{bad}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Issue 1025, AC-3: the speech row offers "I dictate in English and Spanish" when its main
    /// or its fallback provider speaks Speechmatics' protocol, and no other row does.
    #[test]
    fn issue1025_the_languages_switch_follows_the_speechmatics_protocol() {
        use hyperme_core::config::{Config, DEFAULT_CONFIG, Role, set_fallback};
        use hyperme_core::secrets::MemorySecretStore;
        let path = std::path::Path::new("config.toml");
        let keys = MemorySecretStore::default();
        // The roles whose row offers the switch.
        let hints_on = |text: &str| -> Vec<&'static str> {
            let config = Config::parse(text, path).unwrap();
            super::roles_view(
                &config,
                &keys,
                &hyperme_core::config::automatic_commands(&config, &|_| false).task,
            )
            .into_iter()
            .filter(|r| r.language_hints)
            .map(|r| r.role)
            .collect()
        };
        assert_eq!(hints_on(DEFAULT_CONFIG), ["speech"]);
        let openai = DEFAULT_CONFIG.replacen(
            "provider = \"speechmatics\"\nmodel = \"melia-1\"",
            "provider = \"openai-speech\"\nmodel = \"gpt-live-transcribe\"",
            1,
        );
        assert_ne!(openai, DEFAULT_CONFIG);
        assert!(hints_on(&openai).is_empty());
        let fallback =
            set_fallback(&openai, Role::Speech, Some(("speechmatics", "melia-1"))).unwrap();
        assert_eq!(hints_on(&fallback), ["speech"]);
    }

    /// #788 AC-6: this process's provider keychain follows its test-copy verdict: read-only in a
    /// test copy, writable in the installed app, on the app's own service either way.
    #[test]
    fn the_provider_keychain_follows_the_test_copy_verdict() {
        {
            let _forced = crate::install::forced::test_copy(true);
            assert!(super::provider_keychain().is_read_only());
        }
        let _forced = crate::install::forced::test_copy(false);
        let store = super::provider_keychain();
        assert!(!store.is_read_only());
        assert_eq!(store.service(), "HyperMe");
    }

    /// Spec 560 (R-51, R-11c): the Commands row sets a level in `[models.commands]`, and
    /// "Provider default" (empty) leaves no level there, so none is sent.
    #[test]
    fn a_test_candidate_comes_from_the_moved_text() {
        use hyperme_core::config::{Config, Role, Task, choose_provider};
        // Spec 560, AC-2 (R-33c): an older file whose move was not written, with its own
        // answers model; Test of a new Commands model keeps that model for Chat.
        let old =
            include_str!("../../../crates/hyperme-core/tests/fixtures/config-before-560.toml")
                .replacen(
                    "[answers]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"",
                    "[answers]\nprovider = \"openai\"\nmodel = \"gpt-6-luna\"",
                    1,
                );
        assert!(old.contains("gpt-6-luna"));
        let candidate = choose_provider(
            &super::moved_text(&old),
            Role::Commands,
            "anthropic",
            "claude-haiku-5-5",
        )
        .unwrap();
        let config = Config::parse(&candidate, std::path::Path::new("config.toml")).unwrap();
        assert_eq!(config.task(Task::Chat).model, "gpt-6-luna");
        assert_eq!(config.task(Task::Commands).provider, "anthropic");
    }

    /// Spec 1037, R-16 (review of slice 2, S2): with Automatic on Anthropic Haiku, testing
    /// another Anthropic model tests that model, on a candidate config; testing the shown model,
    /// or a role that shows no model, keeps the saved config.
    #[test]
    fn the_commands_test_checks_the_model_being_tested() {
        let haiku = Some("claude-haiku-5-5");
        assert!(super::tests_a_candidate(
            "anthropic",
            "anthropic",
            Some("claude-sonnet-5-5"),
            haiku
        ));
        assert!(!super::tests_a_candidate(
            "anthropic",
            "anthropic",
            haiku,
            haiku
        ));
        assert!(!super::tests_a_candidate(
            "anthropic",
            "anthropic",
            None,
            haiku
        ));
        assert!(!super::tests_a_candidate(
            "groq",
            "groq",
            Some("other"),
            None
        ));
        assert!(super::tests_a_candidate("openai", "groq", None, None));
    }

    /// AC-6c (spec 1037, R-12a): with the default Groq setup and an Anthropic key, the Commands
    /// row names Automatic's provider and model, worked out as the runtime does from the keys.
    #[test]
    fn the_commands_row_names_automatics_provider() {
        use hyperme_core::config::{Config, DEFAULT_CONFIG};
        use hyperme_core::secrets::{MemorySecretStore, SecretStore};
        let config = Config::parse(DEFAULT_CONFIG, std::path::Path::new("c.toml")).unwrap();
        let keys = MemorySecretStore::default();
        for provider in ["groq", "anthropic"] {
            keys.set(config.key_account(provider), "test-key").unwrap();
        }
        let commands = crate::runtime::choose_commands(&config, &keys).task;
        let rows = super::roles_view(&config, &keys, &commands);
        let row = rows
            .iter()
            .find(|r| r.role == "commands")
            .expect("a Commands row");
        assert_eq!(
            (row.provider.as_str(), row.model.as_str()),
            ("anthropic", "claude-haiku-5-5")
        );
    }

    /// Spec 1037 AC-13 (R-14): the Advanced row says which model Automatic chose and why, in one
    /// line; with no scored model reachable, the default model, not yet measured; and nothing
    /// for a pick.
    #[test]
    fn the_advanced_row_says_what_automatic_chose() {
        use hyperme_core::config::{Config, DEFAULT_CONFIG};
        use hyperme_core::secrets::{MemorySecretStore, SecretStore};
        let config = Config::parse(DEFAULT_CONFIG, std::path::Path::new("c.toml")).unwrap();
        let keys = MemorySecretStore::default();
        keys.set(config.key_account("groq"), "test-key").unwrap();
        let view = |config: &Config| {
            super::commands_view(
                config,
                &crate::runtime::choose_commands(config, &keys),
                &keys,
            )
        };
        let groq = view(&config);
        assert!(groq.automatic);
        assert_eq!(
            groq.line,
            "Automatic: Groq openai/gpt-oss-20b, not yet measured for commands"
        );
        keys.set(config.key_account("anthropic"), "test-key")
            .unwrap();
        let haiku = view(&config);
        assert_eq!(
            haiku.line,
            "Automatic: Anthropic claude-haiku-5-5, the most accurate of your providers on \
             HyperMe's command test (December 2026)"
        );
        assert_eq!(
            (haiku.provider.as_str(), haiku.model.as_str()),
            ("anthropic", "claude-haiku-5-5")
        );
        let picked = Config::parse(
            &format!(
                "{DEFAULT_CONFIG}\n[models.commands]\nprovider = \"groq\"\nmodel = \"openai/gpt-oss-20b\"\n"
            ),
            std::path::Path::new("c.toml"),
        )
        .unwrap();
        let picked = view(&picked);
        assert!(!picked.automatic);
        assert_eq!(picked.line, "");
    }

    /// Spec 1037 R-10, R-10a: the Advanced menu offers every model that calls tools, of each
    /// provider with a key, with the level beside it: a scored model at the level it was measured
    /// at, any other at its provider's default.
    #[test]
    fn the_advanced_menu_offers_tool_models_of_providers_with_a_key() {
        use hyperme_core::config::{Config, DEFAULT_CONFIG};
        use hyperme_core::secrets::{MemorySecretStore, SecretStore};
        let config = Config::parse(DEFAULT_CONFIG, std::path::Path::new("c.toml")).unwrap();
        let keys = MemorySecretStore::default();
        keys.set(config.key_account("anthropic"), "test-key")
            .unwrap();
        let choice = crate::runtime::choose_commands(&config, &keys);
        let menu = super::commands_view(&config, &choice, &keys).options;
        assert!(!menu.is_empty());
        assert!(menu.iter().all(|o| o.provider == "anthropic"), "{menu:?}");
        let haiku = menu
            .iter()
            .find(|o| o.model == "claude-haiku-5-5")
            .expect("Haiku offered");
        assert_eq!(haiku.level.as_deref(), Some("low"));
        assert_eq!(haiku.provider_name, "Anthropic");
        let sonnet = menu
            .iter()
            .find(|o| o.model == "claude-sonnet-5-5")
            .expect("Sonnet offered");
        assert_eq!(sonnet.level, None);
        // A model scored at two levels is offered at its most accurate one (review of PR 1105).
        // A split other than the joined call's is not read, however well it scored.
        let score = |level: &str, right: u32, split: &str| {
            format!(
                "[[providers.two.models.commands]]\nsplit = \"{split}\"\nreasoning = \"{level}\"\n\
                 answers = 100\nright = {right}\np50_ms = 300\np90_ms = 500\n\
                 usd_per_command = 0.0\nmeasured = \"2026-12-18\"\nsource = \"x\"\n"
            )
        };
        let text = format!(
            "{DEFAULT_CONFIG}\n[providers.two]\nname = \"Two\"\nprotocol = \"openai-chat\"\n\
             endpoint = \"http://127.0.0.1:1/v1\"\nroles = [\"tasks\"]\n\n\
             [[providers.two.models]]\nid = \"twice\"\ntools = true\n\
             reasoning = [\"medium\", \"high\"]\n\n{}\n{}",
            score("high", 50, "joined"),
            score("medium", 99, "joined")
        ) + &score("low", 100, "split");
        let two = Config::parse(&text, std::path::Path::new("c.toml")).unwrap();
        keys.set(two.key_account("two"), "test-key").unwrap();
        let choice = crate::runtime::choose_commands(&two, &keys);
        let menu_two = super::commands_view(&two, &choice, &keys).options;
        let twice = menu_two
            .iter()
            .find(|o| o.model == "twice")
            .expect("offered");
        assert_eq!(twice.level.as_deref(), Some("medium"));
        let anthropic = config.provider("anthropic").unwrap();
        assert!(
            menu.iter()
                .all(|o| anthropic.models.iter().any(|m| m.id == o.model && m.tools))
        );
    }

    #[test]
    fn the_commands_level_is_set_and_cleared() {
        use hyperme_core::config::{Config, DEFAULT_CONFIG, Task};
        let parse = |t: &str| Config::parse(t, std::path::Path::new("config.toml")).unwrap();
        let on_haiku = format!(
            "{DEFAULT_CONFIG}\n[models.commands]\nprovider = \"anthropic\"\nmodel = \"claude-haiku-5-5\"\n"
        );
        let shown = hyperme_core::config::automatic_commands(&parse(&on_haiku), &|_| false);
        let high = super::commands_level(&on_haiku, &shown, "high").unwrap();
        assert_eq!(
            parse(&high).task(Task::Commands).reasoning.as_deref(),
            Some("high")
        );
        let cleared = super::commands_level(&high, &shown, "").unwrap();
        let task = parse(&cleared).task(Task::Commands);
        assert_eq!(
            (task.model.as_str(), task.reasoning),
            ("claude-haiku-5-5", None)
        );
    }

    /// #221, AC-2, AC-3: the user's order comes first, a remembered microphone that is not
    /// connected stays in it, and the other connected ones follow; no order is the default.
    #[test]
    fn settings_lists_the_order_then_the_other_microphones() {
        let names = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let view = super::microphones_view(
            &names(&["Shure MV7", "MacBook Pro Microphone"]),
            &names(&["MacBook Pro Microphone", "AirPods Pro"]),
            Some("AirPods Pro"),
        );
        assert!(view.ordered);
        let shown: Vec<(&str, bool, bool)> = view
            .microphones
            .iter()
            .map(|m| (m.name.as_str(), m.connected, m.default))
            .collect();
        assert_eq!(
            shown,
            [
                ("Shure MV7", false, false),
                ("MacBook Pro Microphone", true, false),
                ("AirPods Pro", true, true),
            ]
        );
        let unordered = super::microphones_view(
            &[],
            &names(&["MacBook Pro Microphone", "AirPods Pro"]),
            Some("AirPods Pro"),
        );
        assert!(!unordered.ordered);
        assert_eq!(unordered.microphones[0].name, "AirPods Pro");
    }

    /// #216 regression, V0.1 redesign: the account label is a choice (Personal, Work, Other), so
    /// no greyed placeholder can look like a value already filled in; and the Dictionary is not
    /// in Settings any more (it lives in Home's sidebar).
    #[test]
    fn the_connect_dialog_label_is_a_choice_and_no_dictionary_in_settings() {
        let dialog = include_str!("../../web/src/settings/connectors/ConnectDialog.svelte");
        assert!(
            dialog.contains("type=\"radio\"") && dialog.contains("name=\"oauth-label-choice\"")
        );
        for value in ["personal", "work", "other"] {
            assert!(
                dialog.contains(&format!("['{value}', ")),
                "missing the {value} choice"
            );
        }
        assert!(!dialog.contains("placeholder=\"personal\""));
        let settings = include_str!("../../web/src/settings/Settings.svelte");
        assert!(!settings.contains("id: 'dictionary'"));
        assert!(!settings.contains("Dictionary"));
    }
    /// Bug, 26 November 2026: the walkthrough's Test button saves a typed key, clears the field
    /// and waits for `providers-changed` to test it, but saving a key never sent that event, so
    /// the key seemed to vanish untested. Saving a key must tell the walkthrough (U-12, AC-21).
    #[test]
    fn saving_a_key_tells_the_walkthrough() {
        use hyperme_core::secrets::{MemorySecretStore, SecretStore};
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tauri::Listener;

        let app = tauri::test::mock_app();
        crate::bindings::events().mount_events(app.handle());
        let heard = Arc::new(AtomicUsize::new(0));
        let counter = heard.clone();
        app.listen_any("providers-changed", move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        let store = MemorySecretStore::default();
        super::save_key(app.handle(), &store, "groq", "test-key").unwrap();
        assert_eq!(store.get("groq").unwrap().as_deref(), Some("test-key"));
        assert_eq!(heard.load(Ordering::SeqCst), 1);
    }

    /// Issue 522 (a): a test copy reads the installed app's provider keys but its Settings
    /// refuse to save one, in plain words, and nothing tells the walkthrough a key changed.
    /// Checked on a read-only store, which refuses before it touches the Keychain.
    #[test]
    fn a_test_copy_refuses_to_save_a_provider_key() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tauri::Listener;

        let store = super::provider_keychain_for(crate::install::Kind::TestCopy);
        assert!(store.is_read_only());
        let app = tauri::test::mock_app();
        crate::bindings::events().mount_events(app.handle());
        let heard = Arc::new(AtomicUsize::new(0));
        let counter = heard.clone();
        app.listen_any("providers-changed", move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        let error = super::save_key(app.handle(), &store, "groq", "fake-key-test").unwrap_err();
        assert!(error.contains("test copy"), "{error}");
        assert!(error.contains("installed HyperMe"), "{error}");
        assert!(!error.contains("fake-key"), "{error}");
        assert_eq!(heard.load(Ordering::SeqCst), 0);
    }

    /// #841 AC-6: the dev app's provider keys are its own item, which it saves; it never names
    /// the installed app's service. The installed app and a test copy by its place keep
    /// "HyperMe", writable and read-only.
    #[test]
    fn the_dev_app_keeps_provider_keys_of_its_own() {
        use crate::install::{Kind, forced};
        let dev = super::provider_keychain_for(Kind::DevApp);
        assert_eq!(dev.service(), "HyperMe Dev");
        assert!(!dev.is_read_only());
        let installed = super::provider_keychain_for(Kind::Installed);
        assert_eq!(installed.service(), "HyperMe");
        assert!(!installed.is_read_only());
        let copy = super::provider_keychain_for(Kind::TestCopy);
        assert_eq!(copy.service(), "HyperMe");
        assert!(copy.is_read_only());
        assert_ne!(dev.service(), installed.service());

        // This process's store follows its kind.
        for (kind, service, read_only) in [
            (Kind::DevApp, "HyperMe Dev", false),
            (Kind::TestCopy, "HyperMe", true),
            (Kind::Installed, "HyperMe", false),
        ] {
            let _forced = forced::kind(kind);
            let store = super::provider_keychain();
            assert_eq!(store.service(), service, "{kind:?}");
            assert_eq!(store.is_read_only(), read_only, "{kind:?}");
        }
    }

    /// Issue 522 (a), the other direction: the installed app's provider keychain saves keys.
    /// Every provider keychain in the app goes through `provider_keychain`, so no reader or
    /// writer can skip the test-copy rule.
    #[test]
    fn only_the_installed_app_writes_provider_keys() {
        assert!(!super::provider_keychain_for(crate::install::Kind::Installed).is_read_only());
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![src];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                // Built here, so this test's own text never matches.
                let call = ["KeychainStore::", "new()"].concat();
                let named = ["with_service(\"", "HyperMe\")"].concat();
                let default = ["KeychainStore::", "default()"].concat();
                // The one writable provider store, inside `provider_keychain_for`.
                let allowed = usize::from(path.ends_with("settings.rs"));
                assert_eq!(
                    text.matches(&call).count()
                        + text.matches(&named).count()
                        + text.matches(&default).count(),
                    allowed,
                    "{} opens the provider keychain without provider_keychain",
                    path.display()
                );
            }
        }
    }

    use super::*;

    use hyperme_core::config::Modifier;
    use serde_json::json;

    /// The asking call `ask` was given, by name, or `None`.
    fn asked(call: Option<AskingCall>) -> Option<&'static str> {
        call.map(|call| {
            ASKING_CALLS
                .iter()
                .find(|(_, real)| std::ptr::fn_addr_eq(*real, call))
                .map_or("another function", |(name, _)| *name)
        })
    }

    /// #849 AC-5: each permission is asked with its own macOS call.
    #[test]
    fn each_permission_is_asked_with_its_own_call() {
        assert!(std::ptr::fn_addr_eq(
            asking_call("accessibility").unwrap(),
            permissions::request_accessibility as fn() -> bool
        ));
        assert!(std::ptr::fn_addr_eq(
            asking_call("input-monitoring").unwrap(),
            permissions::request_input_monitoring as fn() -> bool
        ));
        assert!(asking_call("microphone").is_none());
    }

    /// #849 AC-5: in the dev app, Settings asks macOS with the page's own call before it opens
    /// the Accessibility or Input Monitoring page, on every click; any other page, and every
    /// other copy, only opens; a page Settings does not know asks nothing. `request-<permission>`
    /// asks in every copy, as before, and opens nothing.
    #[test]
    fn only_the_dev_app_asks_before_opening_a_permission_page() {
        use crate::install::{Kind, forced};
        let opened = |what: &str| {
            let mut call = None;
            let target = open_target(
                what,
                || PathBuf::from("/config.toml"),
                |asking| call = Some(asking),
            );
            (target, asked(call))
        };
        let page = |name: &str| Ok(Some(permissions::settings_url(name).unwrap().to_owned()));
        {
            let _forced = forced::kind(Kind::DevApp);
            for name in ["accessibility", "input-monitoring"] {
                assert_eq!(opened(name), (page(name), Some(name)));
            }
            assert_eq!(opened("microphone"), (page("microphone"), None));
            let (target, call) = opened("camera");
            assert!(target.is_err());
            assert_eq!(call, None);
        }
        for kind in [Kind::Installed, Kind::TestCopy] {
            let _forced = forced::kind(kind);
            for name in ["accessibility", "input-monitoring", "microphone"] {
                assert_eq!(opened(name), (page(name), None), "{kind:?}");
            }
        }
        for kind in [Kind::DevApp, Kind::Installed, Kind::TestCopy] {
            let _forced = forced::kind(kind);
            assert_eq!(
                opened("request-accessibility"),
                (Ok(None), Some("accessibility")),
                "{kind:?}"
            );
            assert_eq!(
                opened("request-input-monitoring"),
                (Ok(None), Some("input-monitoring")),
                "{kind:?}"
            );
            assert_eq!(
                opened("config"),
                (Ok(Some("/config.toml".to_owned())), None),
                "{kind:?}"
            );
        }
    }

    /// R-24: values from the page become TOML the config accepts.
    #[test]
    fn page_values_become_toml() {
        assert_eq!(toml_value(&json!(true)).unwrap(), "true");
        assert_eq!(toml_value(&json!(2000)).unwrap(), "2000");
        assert_eq!(
            toml_value(&json!("right_option")).unwrap(),
            "\"right_option\""
        );
        assert_eq!(toml_value(&json!("a\"b\\c")).unwrap(), r#""a\"b\\c""#);
        assert!(toml_value(&json!(-1)).is_err());
        assert!(toml_value(&json!(null)).is_err());
        // A changed value round-trips through the real config.
        let text = config::set_value(
            config::DEFAULT_CONFIG,
            "cleanup",
            "model",
            &toml_value(&json!("x\"y")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            Config::parse(&text, std::path::Path::new("c.toml"))
                .unwrap()
                .cleanup
                .model,
            "x\"y"
        );
    }

    #[test]
    fn hotkeys_show_as_the_config_writes_them() {
        assert_eq!(hotkey_text(&Hotkey::Fn), "fn");
        assert_eq!(hotkey_text(&Hotkey::RightOption), "right_option");
        let chord = Hotkey::Chord {
            modifiers: vec![Modifier::Ctrl, Modifier::Option],
            key: "space".into(),
        };
        assert_eq!(hotkey_text(&chord), "ctrl+option+space");
    }

    /// R-25: the view sent to the page says whether a key is set, never what it is.
    #[test]
    fn the_view_has_no_field_for_a_key() {
        let view = serde_json::to_value(KeysView {
            speech: true,
            cleanup: false,
        })
        .unwrap();
        assert_eq!(view, json!({"speech": true, "cleanup": false}));
    }

    /// #1043, AC-5: the Speech row carries each provider's data note and whether the catalogue
    /// names its data settings page, as the catalogue gives them.
    #[test]
    fn the_speech_row_carries_the_data_note() {
        use hyperme_core::config::{Config, DEFAULT_CONFIG, Role};
        use hyperme_core::secrets::MemorySecretStore;
        let config = Config::parse(DEFAULT_CONFIG, std::path::Path::new("c.toml")).unwrap();
        let commands = hyperme_core::config::automatic_commands(&config, &|_| false).task;
        let rows = super::roles_view(&config, &MemorySecretStore::default(), &commands);
        let speech = rows
            .iter()
            .find(|r| r.role == Role::Speech.section())
            .expect("a Speech row");
        let assemblyai = speech
            .providers
            .iter()
            .find(|p| p.id == "assemblyai")
            .expect("AssemblyAI in the Speech menu");
        let entry = config.provider("assemblyai").unwrap();
        assert!(entry.data_note.is_some());
        assert_eq!(assemblyai.data_note, entry.data_note);
        assert!(assemblyai.has_data_page);
    }

    /// #1043, AC-5: a page the catalogue names opens only at an https address.
    #[test]
    fn a_catalogue_page_opens_only_over_https() {
        let error = super::open_catalogue_page("http://example.com", "data settings page");
        assert!(
            error.unwrap_err().contains("not an https address"),
            "refused before anything opens"
        );
    }
}
