//! The Home window (spec 98; docs/UX.md, "Home" and "Home sections"): a normal Mac window with a
//! sidebar and a page, created when opened and destroyed when closed, so it costs no memory while
//! closed (R-2). While it is open HyperMe shows a Dock icon (R-3).
//!
//! The section list, the Home page's block list and the target resolution are pure and tested on
//! every platform; the window and its commands are macOS only, like Settings.

use serde::Serialize;

/// The Home window's label. Only the macOS window code uses it so far.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const HOME: &str = "home";

/// One section in the sidebar (R-5). Only sections whose feature exists are listed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct Section {
    pub id: &'static str,
    pub title: &'static str,
    /// The page that draws it; the Home page itself is part of `home.html` (app/web/src/home).
    pub page: &'static str,
    /// ⌘1 to ⌘9, by position (spec 271, R-7).
    pub shortcut: &'static str,
}

/// The sidebar's sections in order (R-5, AC-4). Every view is a sidebar item, never a tab: Home
/// is the day, History the dictations (V0.1 redesign, owner, 27 November 2026).
/// The Dictionary appears only while the app holds a dictionary (R-21), and Meetings only where the
/// Mac can have them ([`crate::meetings::on`]); Style comes with its own change.
pub fn sections(dictionary_present: bool, meetings: bool) -> Vec<Section> {
    const KEYS: [&str; 9] = ["⌘1", "⌘2", "⌘3", "⌘4", "⌘5", "⌘6", "⌘7", "⌘8", "⌘9"];
    // Spec 271, R-7 (CH-4): Chat second; #231: Commands after History.
    let mut list = vec![
        ("home", "Home", "home.html"),
        ("chat", "Chat", "home.html"),
        ("history", "History", "home.html"),
        ("commands", "Commands", "home.html"),
    ];
    if dictionary_present {
        list.push(("dictionary", "Dictionary", "home-dictionary.html"));
    }
    // Spec 235, R-7: Insights after the Dictionary.
    list.push(("insights", "Insights", "home.html"));
    // Spec 232, R-1: Calendar after them, then Meetings (spec 1293).
    list.push(("calendar", "Calendar", "home.html"));
    if meetings {
        list.push(("meetings", "Meetings", "home.html"));
    }
    // Spec 12, L-1: Knowledge last, so that no key changes.
    list.push(("knowledge", "Knowledge", "home.html"));
    list.into_iter()
        .zip(KEYS)
        .map(|((id, title, page), shortcut)| Section {
            id,
            title,
            page,
            shortcut,
        })
        .collect()
}

/// One block on the Home page, above Recent (R-9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct Block {
    pub id: &'static str,
    pub title: &'static str,
}

/// The Home page's blocks, in order (R-9), above the day. None ships now. A block that shows is
/// listed here; the page asks for the list on load and on `home://refresh`.
pub fn blocks() -> Vec<Block> {
    Vec::new()
}

/// Where a target opens (R-6, AC-5): a section id opens that section; a Home-page block id
/// opens the Home page at that block; anything else opens the Home page.
pub fn resolve(
    target: &str,
    sections: &[Section],
    blocks: &[Block],
) -> (&'static str, Option<&'static str>) {
    if let Some(section) = sections.iter().find(|s| s.id == target) {
        return (section.id, None);
    }
    if let Some(block) = blocks.iter().find(|b| b.id == target) {
        return ("home", Some(block.id));
    }
    ("home", None)
}

/// The URL hash for a resolved target: `history`, or `home/today` for a block.
pub fn hash(resolved: (&str, Option<&str>)) -> String {
    match resolved {
        (section, Some(block)) => format!("{section}/{block}"),
        (section, None) => section.to_owned(),
    }
}

/// The URL hash for an answer's thread (spec 391, R-29, AC-13): Chat at that thread by its id,
/// `chat/42`. A thread not known yet opens Chat as before.
pub fn thread_hash(thread: i64, sections: &[Section]) -> String {
    let chat = hash(resolve("chat", sections, &[]));
    if thread > 0 && chat == "chat" {
        format!("chat/{thread}")
    } else {
        chat
    }
}

/// The URL hash for a dictation (spec 1049 R-12): History at that dictation by its id,
/// `history/41`, selected and scrolled to.
pub fn dictation_hash(id: i64, sections: &[Section]) -> String {
    let history = hash(resolve("history", sections, &[]));
    if id > 0 && history == "history" {
        format!("history/{id}")
    } else {
        history
    }
}

/// The script that moves an open Home window to `resolved`. A thread (`chat/42`) or a
/// dictation (`history/41`) opens afresh through the page's `openAt` even when the address
/// already names it, so ⌘O on a later card of that thread shows it again after the user went to
/// another (review of PR 398), and History selects the dictation again.
pub fn move_script(resolved: &str) -> String {
    let target = serde_json::json!(resolved);
    if resolved.starts_with("chat/") || resolved.starts_with("history/") {
        format!("window.openAt ? window.openAt({target}) : (location.hash = {target})")
    } else {
        format!("location.hash = {target}")
    }
}

/// Tells an open Home that the user asked for it: on its own page already, it does not open, and says
/// that it was looked at (`homeAsked` in `Home.svelte`; spec 391, R-13).
#[cfg(target_os = "macos")]
const ASKED_SCRIPT: &str = "window.homeAsked && window.homeAsked()";

// ---- Row actions (slice 4): the decisions, pure and tested on every platform ----

use hyperme_core::dictation::Status;
use hyperme_core::traits::{Added, Correction, DictationId, Dictionary, Error, Inserter};

/// The app that was in front before Home took focus (R-15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontApp {
    pub pid: i32,
    pub name: String,
}

/// What Paste again does (R-15, AC-9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteDecision {
    /// The recorded app is in front again: paste there.
    Paste,
    /// Copy instead, and say why.
    Copy(String),
}

/// Paste again pastes only into the app recorded before Home took focus, once it is in front;
/// never while Home itself is in front. `frontmost` is the app in front after asking the
/// recorded one to come forward (R-15, AC-9).
pub fn paste_decision(
    recorded: Option<&FrontApp>,
    own_pid: i32,
    frontmost: Option<i32>,
) -> PasteDecision {
    match recorded {
        Some(app) if app.pid != own_pid && frontmost == Some(app.pid) => PasteDecision::Paste,
        Some(app) if app.pid != own_pid => {
            PasteDecision::Copy(format!("Copied: {} is no longer open", app.name))
        }
        _ => PasteDecision::Copy("Copied: there was no app to paste into".to_owned()),
    }
}

/// Brings an app to the front and says which app is in front afterwards.
pub trait Focuser {
    fn bring_to_front(&self, pid: i32) -> impl std::future::Future<Output = Option<i32>> + Send;
}

/// What Paste again did, for the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct PasteOutcome {
    pub pasted: bool,
    pub notice: Option<String>,
}

/// Paste again (R-15, AC-9): back to the recorded app and paste, or copy with a notice when it
/// is gone or does not come to the front.
pub async fn paste_again<I: Inserter>(
    inserter: &mut I,
    focus: &impl Focuser,
    recorded: Option<&FrontApp>,
    own_pid: i32,
    text: &str,
) -> Result<PasteOutcome, Error> {
    let frontmost = match recorded {
        Some(app) if app.pid != own_pid => focus.bring_to_front(app.pid).await,
        _ => None,
    };
    match paste_decision(recorded, own_pid, frontmost) {
        PasteDecision::Paste => {
            inserter.paste(text).await?;
            Ok(PasteOutcome {
                pasted: true,
                notice: None,
            })
        }
        PasteDecision::Copy(notice) => {
            inserter.copy(text).await?;
            Ok(PasteOutcome {
                pasted: false,
                notice: Some(notice),
            })
        }
    }
}

/// One action on a selected row, with its key (R-13).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct Action {
    pub id: &'static str,
    pub label: &'static str,
    pub key: &'static str,
}

/// The actions a row offers (R-13), in the order of its ⋯ menu: Details always; Copy and
/// Paste again need text; Correct needs text and audio (spec 267, R-3); Fix a word needs a
/// dictionary and text (R-17, R-21); Undo AI edit needs text that differs from what was heard;
/// Retry and Save audio need the audio (R-16, AC-10); Remove from ground truth needs a sample
/// (spec 267, R-12); Delete is always there.
pub fn actions(
    has_text: bool,
    has_audio: bool,
    dictionary: bool,
    sample: bool,
    edited: bool,
) -> Vec<Action> {
    let mut list = Vec::new();
    let mut add = |id, label, key| list.push(Action { id, label, key });
    add("details", "Details", "Space");
    if has_text {
        add("copy", "Copy", "⌘C");
        add("paste", "Paste again", "↵");
    }
    if has_text && has_audio {
        add("correct", "Correct for ground truth", "⌘E");
    }
    if has_text && dictionary {
        add("fix", "Fix a word", "⌘F");
    }
    if has_text && edited {
        add("undo-edit", "Undo AI edit", "");
    }
    if has_audio {
        add("retry", "Retry transcript", "⌘R");
        add("save-audio", "Save audio…", "⌘S");
    }
    if sample {
        add("delete-sample", "Remove from ground truth", "");
    }
    add("delete", "Delete", "⌘⌫");
    list
}

/// What a voice edit's row offers (spec 151, R-28): Copy result and Copy original, Paste
/// again, the audio, and Delete. Correct, Fix a word, Undo AI edit and Retry are for dictations:
/// an edit's text is the model's rewrite of a selection, not what was said.
pub fn edit_actions(has_text: bool, has_audio: bool) -> Vec<Action> {
    let mut list = Vec::new();
    let mut add = |id, label, key| list.push(Action { id, label, key });
    add("details", "Details", "Space");
    if has_text {
        add("copy", "Copy result", "⌘C");
        add("copy-original", "Copy original", "");
        add("paste", "Paste again", "↵");
    }
    if has_audio {
        add("save-audio", "Save audio…", "⌘S");
    }
    add("delete", "Delete", "⌘⌫");
    list
}

/// Whether cleanup or the dictionary changed what speech heard, so Undo AI edit has something
/// to undo. Case and spacing alone count as no change.
pub fn edited(text: Option<&str>, heard: Option<&str>) -> bool {
    let norm = |s: &str| {
        s.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    match (text, heard) {
        (Some(text), Some(heard)) if !heard.trim().is_empty() => norm(text) != norm(heard),
        _ => false,
    }
}

/// How long a dictation's audio plays, from its WAV size (24 kHz mono PCM16, 44-byte header).
pub fn audio_ms(audio_bytes: u64) -> u64 {
    audio_bytes.saturating_sub(44) * 1000 / (24_000 * 2)
}

/// The part of a file a `Range: bytes=a-b` header asks for, as `(start, end)` inclusive, or
/// `None` for the whole file (no header, or one this does not read). WebKit asks for ranges
/// when it plays and seeks audio.
pub fn byte_range(header: Option<&str>, len: u64) -> Option<(u64, u64)> {
    let spec = header?.trim().strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    if len == 0 {
        return None;
    }
    let (start, end) = match (a.trim(), b.trim()) {
        ("", n) => {
            let n: u64 = n.parse().ok()?;
            (len.saturating_sub(n), len - 1)
        }
        (a, "") => (a.parse().ok()?, len - 1),
        (a, b) => (a.parse().ok()?, b.parse::<u64>().ok()?.min(len - 1)),
    };
    (start <= end && start < len).then_some((start, end))
}

/// What Fix a word did (R-17, AC-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum FixOutcome {
    /// Added: the row's text with the correction, to store and show.
    Fixed { text: String },
    /// The dictionary warns that the word is common; ask, then send again confirmed.
    NeedsConfirm { heard: String },
}

/// Sends a correction to the dictionary (R-17, R-20, AC-11). The selection `heard` must be in
/// the row's text. On success the row's text has every `heard` replaced, as the dictionary will
/// do from now on; a hard refusal is the dictionary's message and changes nothing.
pub fn fix_word(
    dictionary: &mut dyn Dictionary,
    id: DictationId,
    text: &str,
    language: Option<&str>,
    heard: &str,
    wanted: &str,
    confirmed_common: bool,
) -> Result<FixOutcome, String> {
    let heard = heard.trim();
    let wanted = wanted.trim();
    if heard.is_empty() || wanted.is_empty() {
        return Err("Select a word and type what it should be".to_owned());
    }
    if !text.contains(heard) {
        return Err(format!("“{heard}” is not in this dictation"));
    }
    let correction = Correction {
        heard: heard.to_owned(),
        wanted: wanted.to_owned(),
        dictation: Some(id),
        language: language.map(str::to_owned),
        confirmed_common,
    };
    match dictionary.add_correction(correction) {
        Ok(Added::Added) => Ok(FixOutcome::Fixed {
            text: text.replace(heard, wanted),
        }),
        Ok(Added::NeedsConfirm(_)) => Ok(FixOutcome::NeedsConfirm {
            heard: heard.to_owned(),
        }),
        Err(error) => Err(error.message),
    }
}

/// How a Home retry is going, from the engine's statuses (R-16, AC-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetryUpdate {
    Working,
    /// The new text is in the store and on the clipboard.
    Done,
    /// The old text stays; the message says why.
    Failed(String),
    /// The retry ended without a result (back to idle).
    Ended,
}

pub fn retry_update(status: &Status) -> Option<RetryUpdate> {
    match status {
        Status::Transcribing | Status::Cleaning | Status::Pasting => Some(RetryUpdate::Working),
        Status::Copied { .. } | Status::Done { .. } => Some(RetryUpdate::Done),
        Status::Failed { message, .. } => Some(RetryUpdate::Failed(message.clone())),
        Status::NothingHeard => Some(RetryUpdate::Failed(
            "Nothing heard in the audio; the text is unchanged".to_owned(),
        )),
        Status::Cancelled => Some(RetryUpdate::Failed("Cancelled".to_owned())),
        Status::Idle => Some(RetryUpdate::Ended),
        _ => None,
    }
}

/// #375 (owner, 7 December 2026): Quit asks first only while Home is open with a changed
/// ground-truth correction; otherwise it ends at once, with no round trip to the page (AC-1).
#[cfg_attr(
    not(target_os = "macos"),
    expect(dead_code, reason = "used by the macOS app only")
)]
pub fn quit_asks(home_open: bool, correction_changed: bool) -> bool {
    home_open && correction_changed
}

#[cfg(target_os = "macos")]
pub use window::*;

#[cfg(target_os = "macos")]
mod window {
    use std::path::PathBuf;
    use std::sync::Mutex;

    use std::time::{Duration, Instant};

    use hyperme_core::geometry::{Display, Rect, fit_window};
    use hyperme_core::traits::{DictationId, Dictionary, Error, History, Inserter};
    use hyperme_platform::history::{Item, SqliteHistory, Stats};
    use hyperme_platform::paste::macos as mac;
    use serde::{Deserialize, Serialize};
    use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
    use tauri_specta::Event as _;

    use crate::events;

    use super::{
        ASKED_SCRIPT, Action, Block, FixOutcome, Focuser, FrontApp, HOME, PasteOutcome, Section,
        actions, audio_ms, blocks, byte_range, dictation_hash, edit_actions, edited, fix_word,
        hash, move_script, paste_again, resolve, sections, thread_hash,
    };

    const DEFAULT_SIZE: (f64, f64) = (900.0, 600.0);
    const MIN_SIZE: (f64, f64) = (720.0, 480.0);
    /// At most this many items per page or search call.
    const MAX_LIMIT: usize = 200;
    /// How long Paste again waits for the recorded app to come to the front (R-15).
    const FRONT_WAIT: Duration = Duration::from_millis(500);

    /// Home's state while the app runs.
    #[derive(Default)]
    pub struct HomeState {
        /// Today holds something the owner has not seen (spec 92, R-21): Today's part of the mark
        /// on Hyper. Home's sidebar dot shows the whole mark (spec 391, AC-12).
        today_new: bool,
        /// The app in front before Home took focus, for Paste again (R-15).
        front_app: Option<FrontApp>,
        /// The personal dictionary, when the app holds one (R-21): the dictionary file (#93,
        /// slice D5). While it is None nothing in Home mentions the dictionary.
        dictionary: Option<Box<dyn Dictionary + Send>>,
        /// The page's ground-truth correction differs from the text it opened with (#375).
        correction_changed: bool,
        /// How the quit History was last asked about ends: a quit or a restart (#375).
        ending: End,
        /// That restart is the one into an update, which waits for a meeting (spec 1293, R-17).
        updating: bool,
        /// History was asked about a quit, and the correction has not changed state since. A
        /// question that was cancelled counts too: the page does not say so.
        quit_asked: bool,
    }

    impl HomeState {
        /// History is to ask about this ending. `false` when an update would take over a quit that
        /// the user asked for: it applies on the next start anyway.
        fn asks(&mut self, how: End, updating: bool) -> bool {
            if updating && self.quit_asked {
                return false;
            }
            self.ending = how;
            self.updating = updating;
            self.quit_asked = how == End::Quit;
            true
        }
    }

    type State = Mutex<HomeState>;

    fn state<R: tauri::Runtime>(app: &AppHandle<R>) -> std::sync::MutexGuard<'_, HomeState> {
        // Fix a word keeps it while it waits for the dictionary's store.
        hyperme_platform::store_lock::lock(app.state::<State>().inner())
    }

    /// Registers Home's state. Called once at setup.
    pub fn init(app: &AppHandle) {
        app.manage::<State>(Mutex::new(HomeState::default()));
    }

    /// Hands Home the personal dictionary (#93), which turns on Fix a word (R-17, R-21).
    pub fn set_dictionary(app: &AppHandle, dictionary: Box<dyn Dictionary + Send>) {
        state(app).dictionary = Some(dictionary);
    }

    fn has_dictionary(app: &AppHandle) -> bool {
        state(app).dictionary.is_some()
    }

    fn sections_now(app: &AppHandle) -> Vec<Section> {
        sections(has_dictionary(app), crate::meetings::on())
    }

    /// The window's size and position, kept between openings (R-4).
    #[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, specta::Type)]
    pub struct Geometry {
        pub x: f64,
        pub y: f64,
        pub width: f64,
        pub height: f64,
    }

    impl Geometry {
        /// A saved geometry, if the file holds a sane one.
        pub fn parse(text: &str) -> Option<Geometry> {
            let g: Geometry = serde_json::from_str(text).ok()?;
            let finite = [g.x, g.y, g.width, g.height].iter().all(|v| v.is_finite());
            (finite && g.width >= MIN_SIZE.0 && g.height >= MIN_SIZE.1).then_some(g)
        }
    }

    /// Every display in logical points, for [`fit_window`] (#1061): the whole display below
    /// the menu bar (macOS keeps windows below it anyway) and its usable area, clear of the Dock;
    /// and the main display's index. `None` when no display is known.
    fn displays(app: &AppHandle) -> Option<(Vec<Display>, usize)> {
        let monitors = app.available_monitors().ok()?;
        let main = app.primary_monitor().ok().flatten();
        let index = main
            .and_then(|m| {
                monitors
                    .iter()
                    .position(|o| o.position() == m.position() && o.size() == m.size())
            })
            .unwrap_or(0);
        let displays = monitors
            .iter()
            .map(|m| {
                let scale = m.scale_factor();
                let (p, s, area) = (m.position(), m.size(), m.work_area());
                let usable = Rect {
                    x: f64::from(area.position.x) / scale,
                    y: f64::from(area.position.y) / scale,
                    width: f64::from(area.size.width) / scale,
                    height: f64::from(area.size.height) / scale,
                };
                let bottom = (f64::from(p.y) + f64::from(s.height)) / scale;
                let whole = Rect {
                    x: f64::from(p.x) / scale,
                    y: usable.y,
                    width: f64::from(s.width) / scale,
                    height: bottom - usable.y,
                };
                Display { whole, usable }
            })
            .collect();
        Some((displays, index))
    }

    fn geometry_path(app: &AppHandle) -> PathBuf {
        crate::runtime::data_dir(app).join("home-window.json")
    }

    /// The outer position with the inner size: the same frame while Home's title bar is
    /// `Overlay` (the page fills the window), which `open_at` and [`fit_window`] rely on.
    fn save_geometry(app: &AppHandle, window: &tauri::WebviewWindow) {
        let (Ok(position), Ok(size), Ok(scale)) = (
            window.outer_position(),
            window.inner_size(),
            window.scale_factor(),
        ) else {
            return;
        };
        let position = position.to_logical::<f64>(scale);
        let size = size.to_logical::<f64>(scale);
        let geometry = Geometry {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        };
        if let Ok(text) = serde_json::to_string(&geometry) {
            let _ = std::fs::write(geometry_path(app), text);
        }
    }

    /// Opens Home at `target` (R-1, R-6), or brings it to the front there.
    pub fn open(app: &AppHandle, target: &str) {
        let resolved = hash(resolve(target, &sections_now(app), &blocks()));
        open_at(app, resolved);
    }

    /// Opens Home at Chat on `thread`, by its id (spec 391, R-29, AC-13).
    pub fn open_thread(app: &AppHandle, thread: i64) {
        let resolved = thread_hash(thread, &sections_now(app));
        open_at(app, resolved);
    }

    /// Opens Home at History on dictation `id`, selected and scrolled to (spec 1049 R-12: a
    /// double-click on the quick panel's dictation).
    pub fn open_dictation(app: &AppHandle, id: DictationId) {
        let resolved = dictation_hash(id, &sections_now(app));
        open_at(app, resolved);
    }

    /// Opens Home at the page of a meeting (spec 1293, R-8).
    pub fn open_meeting(app: &AppHandle, id: &str) {
        let list = hash(resolve("meetings", &sections_now(app), &[]));
        open_at(app, format!("{list}/{id}"));
    }

    /// Home's window title: this copy's name as macOS shows it, so a person and a tool tell the
    /// dev app's Home ("HyperMe Dev") from the installed app's ("HyperMe", as before) (#849 AC-3).
    fn window_title() -> &'static str {
        crate::install::running_app_name()
    }

    /// Opens Home at a resolved hash, or brings it to the front there.
    fn open_at(app: &AppHandle, resolved: String) {
        // Home's own page holds Today: an alert that rises before it shows is not let go
        // (specs/1291-alerts, R-9).
        if resolved.split('/').next() == Some("home") {
            crate::tasks::today_opens(app);
        }
        if let Some(window) = app.get_webview_window(HOME) {
            // Already in front: the app in front is Home itself, so keep the one recorded.
            if !window.is_focused().unwrap_or(false) {
                record_front_app(app);
            }
            if resolved.split('/').next() == Some("home") {
                let _ = window.eval(ASKED_SCRIPT);
            }
            let _ = window.eval(move_script(&resolved));
            let _ = window.show();
            let _ = window.set_focus();
            return;
        }
        record_front_app(app);
        // R-3: a Dock icon and an app menu while Home is open.
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        let saved = std::fs::read_to_string(geometry_path(app))
            .ok()
            .and_then(|text| Geometry::parse(&text));
        let url = format!("home.html#{resolved}");
        let mut builder = WebviewWindowBuilder::new(app, HOME, WebviewUrl::App(url.into()))
            .title(window_title())
            // Native chrome with the traffic lights over the page (docs/DESIGN.md, "Windows").
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .min_inner_size(MIN_SIZE.0, MIN_SIZE.1);
        builder = match saved {
            Some(g) => {
                // #1061: wholly on a display, even when the one it was left on is gone.
                let saved = Rect {
                    x: g.x,
                    y: g.y,
                    width: g.width,
                    height: g.height,
                };
                // A display smaller than MIN_SIZE still leaves Home past its edge: the window
                // never shrinks below its minimum.
                let f = displays(app)
                    .and_then(|(displays, main)| fit_window(saved, &displays, main))
                    .unwrap_or(saved);
                builder.inner_size(f.width, f.height).position(f.x, f.y)
            }
            None => builder.inner_size(DEFAULT_SIZE.0, DEFAULT_SIZE.1).center(),
        };
        match builder.build() {
            Ok(window) => {
                // The handler looks the window up by label: holding a clone of the window in its
                // own handler is a cycle that keeps the native window alive after it closes.
                let handle = app.clone();
                window.on_window_event(move |event| match event {
                    WindowEvent::CloseRequested { .. } => {
                        if let Some(win) = handle.get_webview_window(HOME) {
                            save_geometry(&handle, &win);
                        }
                    }
                    // The user went to another app: that is where Paste again goes back to.
                    WindowEvent::Focused(false) => record_front_app(&handle),
                    WindowEvent::Destroyed => {
                        closed(&handle);
                        crate::knowledge_page::closed(&handle);
                    }
                    _ => {}
                });
                let _ = window.set_focus();
            }
            Err(_) => closed(app),
        }
    }

    /// The app was opened again with Home open (a Dock click): it comes back as it was left (#1028),
    /// and the user looks at the page it is on.
    pub fn back_as_left(app: &AppHandle) {
        if let Some(window) = app.get_webview_window(HOME) {
            let _ = window.eval(ASKED_SCRIPT);
        }
        bring_to_front(app);
    }

    /// Brings an open Home to the front without changing its section.
    pub fn bring_to_front(app: &AppHandle) {
        if let Some(window) = app.get_webview_window(HOME) {
            if !window.is_focused().unwrap_or(false) {
                record_front_app(app);
            }
            let _ = window.show();
            let _ = window.set_focus();
        }
    }

    /// How HyperMe ends once History's question is answered (#375): a quit (the menus' Quit), or
    /// a restart (Settings' Restart, and the restart into an installed update, AC-7, AC-8).
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, specta::Type)]
    #[serde(rename_all = "lowercase")]
    pub enum End {
        #[default]
        Quit,
        Restart,
    }

    /// Quits or restarts HyperMe (#375): at once, or, while Home's correction has changed, after
    /// History asks to save, discard or cancel (AC-1, AC-2, AC-7). Home comes forward to ask, even
    /// hidden or minimised. Only the app's own Quit and Restart come here: the system's quit at
    /// shutdown or logout never asks (AC-9).
    pub fn end(app: &AppHandle, how: End) {
        end_as(app, how, false);
    }

    /// [`end`], for the restart into an installed update: when History asks first, a meeting may
    /// begin before the answer, and the restart then waits for it (spec 1293, R-17).
    pub fn restart_into_update(app: &AppHandle) {
        end_as(app, End::Restart, true);
    }

    fn end_as(app: &AppHandle, how: End, updating: bool) {
        let (true, Some(window)) = (must_ask(app), app.get_webview_window(HOME)) else {
            finish(app, how);
            return;
        };
        if !state(app).asks(how, updating) {
            return;
        }
        let _ = app.show();
        let _ = window.unminimize();
        bring_to_front(app);
        let _ = events::HomeQuit(how).emit_to(app, HOME);
    }

    /// #375, #634 AC-3: whether Quit or Restart asks History first: only while Home is open
    /// and its page last reported a changed correction.
    fn must_ask<R: tauri::Runtime>(app: &AppHandle<R>) -> bool {
        let open = app.get_webview_window(HOME).is_some();
        super::quit_asks(open, state(app).correction_changed)
    }

    /// The correction went with the page: Quit no longer asks for it.
    fn draft_gone<R: tauri::Runtime>(app: &AppHandle<R>) {
        state(app).correction_changed = false;
    }

    /// How this process really ends: a test copy never restarts, only quits (#750). A restart
    /// goes through LaunchServices (`open -n` on the bundle), which shares the bundle id with the
    /// installed app; a test copy hands nothing to it.
    fn ending_now(how: End) -> End {
        if crate::install::running_test_copy() {
            End::Quit
        } else {
            how
        }
    }

    /// The two ways HyperMe ends; a fake records them in the tests (#750).
    trait Ender {
        fn quit(&self);
        fn restart(&self);
    }

    impl Ender for AppHandle {
        fn quit(&self) {
            self.exit(0);
        }

        /// Not `AppHandle::restart`: on the main thread, where Settings' Restart runs, Tauri then
        /// starts the new copy without raising `RunEvent::Exit`, so what `main` does there never
        /// ran (#1465). This ends as Quit does; Tauri opens the new copy after Exit has run, which also
        /// puts the user's clipboard back (#1390 AC-6).
        fn restart(&self) {
            self.request_restart();
        }
    }

    fn finish(app: &AppHandle, how: End) {
        finish_with(app, how);
    }

    fn finish_with(ender: &impl Ender, how: End) {
        match ending_now(how) {
            End::Quit => ender.quit(),
            End::Restart => ender.restart(),
        }
    }

    /// #375, AC-1: the page says whenever its correction becomes changed or unchanged, so Quit
    /// decides without asking it. Synchronous, so the reports land in the order sent (#634):
    /// an async command could set "unchanged" after a later "changed", and Quit would not ask.
    // Generic over the runtime only so a test drives it through Tauri's IPC.
    #[tauri::command]
    #[specta::specta]
    pub fn home_draft_changed<R: tauri::Runtime>(app: AppHandle<R>, changed: bool) {
        let mut state = state(&app);
        state.correction_changed = changed;
        state.quit_asked = false;
    }

    /// #375, AC-3, AC-4, AC-7: History's Save (once saved) or Discard ends HyperMe as asked, by a
    /// quit or a restart.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_quit(app: AppHandle) {
        let (how, updating) = {
            let state = state(&app);
            (state.ending, state.updating)
        };
        if updating && crate::updater::restart_waits(&app) {
            return;
        }
        finish(&app, how);
    }

    /// R-2, R-3: the window and its web view are gone; the Dock icon goes too unless another
    /// window of the app is still open.
    fn closed(app: &AppHandle) {
        draft_gone(app);
        // The Settings sheet is part of Home's page and goes with it (V0.1 redesign).
        crate::settings::sheet_gone();
        // Spec 232, R-14: the Calendar's fetched range goes with the window.
        crate::calendar::home_closed(app);
        // Spec 1293, R-21: a meeting whose "Delete it?" was left without an answer is kept.
        crate::meetings::home_closed(app);
        crate::lifecycle::update_dock_icon(app, HOME);
        free_closed_window(app);
    }

    /// AppKit frees a closed window, and WebKit ends its page process, on the next main-loop
    /// turn. An idle menu-bar app may not get one until the user next does something, so the
    /// page's 25 MB or more stays (spec 98 AC-2; the same leak in Settings, 27 November 2026).
    /// Posts an event so that turn comes now. Twice, a moment apart: the first turn runs the
    /// close, the second the release. Every window calls this once it is destroyed.
    pub fn free_closed_window(app: &AppHandle) {
        let app = app.clone();
        std::thread::spawn(move || {
            for _ in 0..2 {
                std::thread::sleep(Duration::from_millis(300));
                let _ = app.run_on_main_thread(mac::wake_main_loop);
            }
        });
    }

    fn own_pid() -> i32 {
        std::process::id() as i32
    }

    /// Records the app in front, unless it is HyperMe itself (R-15).
    fn record_front_app(app: &AppHandle) {
        if let Some((pid, name)) = mac::frontmost()
            && pid != own_pid()
        {
            state(app).front_app = Some(FrontApp { pid, name });
        }
    }

    /// Records whether Today holds something new (spec 92, R-21). It is Today's part of the mark
    /// on Hyper (spec 391, R-12), which then decides Home's dot. For other modules.
    pub fn set_today_new(app: &AppHandle, on: bool) {
        state(app).today_new = on;
        crate::waiting_mark::refresh(app);
    }

    /// Whether Today holds something the owner has not seen: the mark reads it as Today's part,
    /// and the quick sheet opens on it (spec 391, R-12, R-14). For other modules.
    pub fn today_new(app: &AppHandle) -> bool {
        state(app).today_new
    }

    /// Shows or hides the violet dot on Home in the sidebar (R-22). Only the mark on Hyper calls
    /// this, so the dot follows the whole mark: Today's new items and unseen waiting items (spec
    /// 391, R-13, AC-12).
    pub fn show_dot(app: &AppHandle, on: bool) {
        let _ = events::HomeAttention(on).emit_to(app, HOME);
    }

    /// Makes the open page reload a block or a section (R-22). For other modules.
    pub fn refresh<R: tauri::Runtime>(app: &AppHandle<R>, target: &str) {
        let _ = events::HomeRefresh(target.to_string()).emit_to(app, HOME);
    }

    /// The sidebar's sections (R-5).
    #[tauri::command]
    #[specta::specta]
    pub fn home_sections(app: AppHandle) -> Vec<Section> {
        sections_now(&app)
    }

    /// The Home page's blocks (R-9).
    #[tauri::command]
    #[specta::specta]
    pub fn home_blocks() -> Vec<Block> {
        blocks()
    }

    /// The sidebar dot (the whole mark, spec 391 AC-12), so the page can ask on load.
    #[tauri::command]
    #[specta::specta]
    pub fn home_attention() -> bool {
        crate::waiting_mark::on()
    }

    #[tauri::command]
    #[specta::specta]
    pub fn home_refresh(app: AppHandle, target: String) {
        refresh(&app, &target);
    }

    /// One dictation as the page sees it (R-24, AC-14): its text and facts, never a path to its
    /// audio or anything about keys.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
    pub struct ItemView {
        pub id: i64,
        pub started_ms: i64,
        pub app: Option<String>,
        pub language: Option<String>,
        pub text: Option<String>,
        pub state: String,
        pub message: Option<String>,
        /// Whether Retry can be offered (R-16).
        pub has_audio: bool,
        /// A sample keeps this dictation's correction (spec 267, R-5).
        pub sample: bool,
        /// What the row offers when selected, with keys (R-13).
        pub actions: Vec<Action>,
        /// What speech heard before the dictionary and cleanup, for the details sheet.
        pub heard: Option<String>,
        /// How long the audio plays, in milliseconds; 0 without audio.
        pub audio_ms: u64,
        /// A voice edit's instruction, shown on its row (spec 151, R-28); `None` for a
        /// dictation. The selection before the edit stays in the history; Copy original asks
        /// for it.
        pub instruction: Option<String>,
    }

    fn view(item: Item, dictionary: bool, sample: bool) -> ItemView {
        let has_text = item.state == "done" && item.text.as_deref().is_some_and(|t| !t.is_empty());
        let edited = edited(item.text.as_deref(), item.heard.as_deref());
        ItemView {
            actions: if item.edit.is_some() {
                edit_actions(has_text, item.has_audio)
            } else {
                actions(has_text, item.has_audio, dictionary, sample, edited)
            },
            instruction: item.edit.map(|e| e.instruction),
            audio_ms: if item.has_audio {
                audio_ms(item.audio_bytes)
            } else {
                0
            },
            heard: item.heard,
            sample,
            id: item.id,
            started_ms: item.started_ms,
            app: item.app,
            language: item.language,
            text: item.text,
            state: item.state,
            message: item.message,
            has_audio: item.has_audio,
        }
    }

    /// The Home page's numbers (R-7).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
    pub struct StatsView {
        pub words_this_week: u64,
        pub seconds_saved: i64,
    }

    impl From<Stats> for StatsView {
        fn from(stats: Stats) -> Self {
            StatsView {
                words_this_week: stats.words_this_week,
                seconds_saved: stats.seconds_saved,
            }
        }
    }

    fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64)
    }

    fn views(app: &AppHandle, items: Vec<Item>) -> Vec<ItemView> {
        let dictionary = has_dictionary(app);
        let ids: Vec<DictationId> = items.iter().map(|i| i.id).collect();
        let samples = crate::samples::sampled(app, &ids);
        items
            .into_iter()
            .map(|i| {
                let sample = samples.contains(&i.id);
                view(i, dictionary, sample)
            })
            .collect()
    }

    /// The page's local time zone comes from the page, which knows it (R-7).
    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_stats(app: AppHandle, utc_offset_minutes: i32) -> Result<StatsView, String> {
        crate::runtime::with_history(&app, |h| h.stats(now_ms(), utc_offset_minutes))
            .map(StatsView::from)
    }

    /// One page of History's list, as the page draws it.
    fn page_of(
        app: &AppHandle,
        read: impl FnOnce(&SqliteHistory) -> Result<Vec<Item>, Error>,
    ) -> Result<Vec<ItemView>, String> {
        let items = crate::runtime::with_history(app, read);
        // #1455: a rig build may keep this answer back, with the store free again.
        #[cfg(feature = "rig")]
        crate::rig::hold_history_page();
        items.map(|items| views(app, items))
    }

    /// A page of History or Recent (R-8, R-10): items older than `before`, `[started_ms, id]`
    /// of the last item shown.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_page(
        app: AppHandle,
        before: Option<(i64, i64)>,
        limit: usize,
    ) -> Result<Vec<ItemView>, String> {
        page_of(&app, |h| h.page(before, limit.min(MAX_LIMIT)))
    }

    /// History's search (R-12).
    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_search(
        app: AppHandle,
        query: String,
        before: Option<(i64, i64)>,
        limit: usize,
    ) -> Result<Vec<ItemView>, String> {
        page_of(&app, |h| h.search(&query, before, limit.min(MAX_LIMIT)))
    }

    /// What the page needs to know once (R-19, R-21).
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
    #[serde(rename = "HomeInfo")]
    pub struct Info {
        /// History is on; while it is off, History lists only failed items with audio.
        pub history: bool,
        pub dictionary: bool,
        /// How many settings in config.toml this version does not know and ignores (#327),
        /// for the note at the top of Home; the Setup check lists them.
        pub unknown_settings: u32,
        /// The user's dictation key as the bubble's label names it ("Fn", "Right Option",
        /// "⌃⌥Space"), for the sidebar's and Chat's hints (issue 516).
        pub dictation_key: String,
    }

    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_info(app: AppHandle) -> Info {
        let config = crate::runtime::config(&app).ok();
        Info {
            history: crate::runtime::history_enabled(&app),
            dictionary: has_dictionary(&app),
            unknown_settings: config.as_ref().map_or(0, |c| {
                c.unknown_keys().iter().filter(|k| !k.bad_value).count() as u32
            }),
            dictation_key: crate::bubble::dictation_key(config.as_deref()),
        }
    }

    /// History while history is off (R-19): a page of the failed dictations still waiting for a
    /// retry, older than `before` as in `home_page` (#1333).
    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_failed(
        app: AppHandle,
        before: Option<(i64, i64)>,
        limit: usize,
    ) -> Result<Vec<ItemView>, String> {
        page_of(&app, |h| h.failed_with_audio(before, limit.min(MAX_LIMIT)))
    }

    /// One item again, after an action changed it.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_item(app: AppHandle, id: DictationId) -> Result<Option<ItemView>, String> {
        let item = crate::runtime::with_history(&app, |h| h.item(id))?;
        Ok(item.map(|i| views(&app, vec![i]).remove(0)))
    }

    /// The text of a finished dictation, from the store, not from the page.
    fn text_of(app: &AppHandle, id: DictationId) -> Result<(String, Option<String>), String> {
        let item = crate::runtime::with_history(app, |h| h.item(id))?
            .ok_or_else(|| "This dictation is gone".to_owned())?;
        match item.text {
            Some(text) if item.state == "done" && !text.is_empty() => Ok((text, item.language)),
            _ => Err("This dictation has no text".to_owned()),
        }
    }

    /// Puts `text` on the clipboard as Copy does (`home_copy`'s path): the quick panel's Chat
    /// copies a finished answer with it (spec 1049 5.7).
    pub async fn copy_text(text: &str) -> Result<(), String> {
        mac::inserter().copy(text).await.map_err(|e| e.message)
    }

    /// Copy (R-14).
    #[tauri::command]
    #[specta::specta]
    pub async fn home_copy(app: AppHandle, id: DictationId) -> Result<(), String> {
        let (text, _) = text_of(&app, id)?;
        mac::inserter().copy(&text).await.map_err(|e| e.message)
    }

    /// Copy original: the selection a voice edit replaced (spec 151, R-28).
    #[tauri::command]
    #[specta::specta]
    pub async fn home_copy_original(app: AppHandle, id: DictationId) -> Result<(), String> {
        let item = crate::runtime::with_history(&app, |h| h.item(id))?
            .ok_or_else(|| "This dictation is gone".to_owned())?;
        let original = item
            .edit
            .map(|e| e.original)
            .filter(|o| !o.is_empty())
            .ok_or_else(|| "This is not an edit".to_owned())?;
        mac::inserter().copy(&original).await.map_err(|e| e.message)
    }

    /// Brings an app forward and waits, at most [`FRONT_WAIT`], until it is in front.
    struct MacFocuser;

    impl Focuser for MacFocuser {
        async fn bring_to_front(&self, pid: i32) -> Option<i32> {
            let waited = tauri::async_runtime::spawn_blocking(move || {
                if !mac::activate(pid) {
                    return mac::frontmost().map(|(p, _)| p);
                }
                let start = Instant::now();
                loop {
                    let front = mac::frontmost().map(|(p, _)| p);
                    if front == Some(pid) || start.elapsed() >= FRONT_WAIT {
                        return front;
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
            });
            waited.await.ok().flatten()
        }
    }

    /// Paste again (R-15, AC-9): back to the app in front before Home, paste there; Home stays
    /// open behind it. Copies with a notice when that app is gone.
    #[tauri::command]
    #[specta::specta]
    pub async fn home_paste(app: AppHandle, id: DictationId) -> Result<PasteOutcome, String> {
        let recorded = state(&app).front_app.clone();
        paste_into(&app, id, recorded).await
    }

    /// The quick panel's ⌘↵ (spec 1049 5.7, R-13): Paste again into the app in front now, which
    /// the panel never takes focus from; Home's own path, with that app as the target.
    pub async fn paste_front(app: &AppHandle, id: DictationId) -> Result<PasteOutcome, String> {
        let front = other_app(mac::frontmost(), own_pid());
        paste_into(app, id, front).await
    }

    /// The app in front, unless it is HyperMe itself.
    pub(super) fn other_app(front: Option<(i32, String)>, own: i32) -> Option<FrontApp> {
        front
            .filter(|(pid, _)| *pid != own)
            .map(|(pid, name)| FrontApp { pid, name })
    }

    /// Paste again of dictation `id` into `target` ([`paste_again`]).
    async fn paste_into(
        app: &AppHandle,
        id: DictationId,
        target: Option<FrontApp>,
    ) -> Result<PasteOutcome, String> {
        let (text, _) = text_of(app, id)?;
        paste_again(
            &mut mac::inserter(),
            &MacFocuser,
            target.as_ref(),
            own_pid(),
            &text,
        )
        .await
        .map_err(|e| e.message)
    }

    /// Retry (R-16): the engine sends the saved audio again; the row follows `home://retry`.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_retry(app: AppHandle, id: DictationId) -> Result<(), String> {
        crate::runtime::retry_from_home(&app, id)
    }

    /// Delete (R-18, AC-12): the item's text and audio.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_delete(app: AppHandle, id: DictationId) -> Result<(), String> {
        crate::runtime::with_history_mut(&app, |h| h.delete_item(id))
    }

    /// Undo AI edit: the row's text becomes what speech heard, before the dictionary and
    /// cleanup; Paste again then pastes that. The first text stays for benchmarks (spec 267).
    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_undo_edit(app: AppHandle, id: DictationId) -> Result<(), String> {
        let item = crate::runtime::with_history(&app, |h| h.item(id))?
            .ok_or_else(|| "This dictation is gone".to_owned())?;
        let heard = item
            .heard
            .filter(|h| !h.trim().is_empty())
            .ok_or_else(|| "What was heard was not kept for this dictation".to_owned())?;
        crate::runtime::with_history_mut(&app, |h| {
            h.replace_text(id, &heard, item.language.as_deref())
        })
    }

    /// Save audio: the dictation's WAV, copied where the user picks in the macOS save panel.
    /// Returns false when the panel is cancelled.
    #[tauri::command]
    #[specta::specta]
    pub async fn home_save_audio(app: AppHandle, id: DictationId) -> Result<bool, String> {
        use tauri_plugin_dialog::DialogExt;
        let source = crate::runtime::with_history(&app, |h| Ok(h.audio_file(id)))?
            .ok_or_else(|| "The audio of this dictation is gone".to_owned())?;
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.dialog()
            .file()
            .set_file_name(format!("HyperMe dictation {id}.wav"))
            .add_filter("WAV audio", &["wav"])
            .save_file(move |path| {
                let _ = tx.send(path);
            });
        let Some(target) = rx.await.ok().flatten() else {
            return Ok(false);
        };
        let target = target.into_path().map_err(|e| e.to_string())?;
        std::fs::copy(&source, &target).map_err(|e| format!("Could not save the audio: {e}"))?;
        Ok(true)
    }

    /// The `hyperme-audio://localhost/<id>` scheme that History's player reads a dictation's
    /// audio from, in ranges, so a long dictation is never loaded whole into the page and
    /// nothing stays in memory once it stops. Only the Home window may read it (R-24).
    pub const AUDIO_SCHEME: &str = "hyperme-audio";

    pub fn serve_audio(
        app: &AppHandle,
        webview: &str,
        request: &tauri::http::Request<Vec<u8>>,
    ) -> tauri::http::Response<Vec<u8>> {
        use std::io::{Read, Seek, SeekFrom};
        use tauri::http::{Response, StatusCode, header};
        let fail = |status: StatusCode| Response::builder().status(status).body(Vec::new());
        let id: Option<DictationId> = request.uri().path().trim_matches('/').parse().ok();
        let path = match id {
            Some(id) if webview == HOME => {
                crate::runtime::with_history(app, |h| Ok(h.audio_file(id)))
                    .ok()
                    .flatten()
            }
            _ => return fail(StatusCode::FORBIDDEN).expect("a plain response"),
        };
        let read = || -> std::io::Result<Response<Vec<u8>>> {
            let Some(path) = path else {
                return Ok(fail(StatusCode::NOT_FOUND).expect("a plain response"));
            };
            let mut file = std::fs::File::open(path)?;
            let len = file.metadata()?.len();
            let range = request
                .headers()
                .get(header::RANGE)
                .and_then(|v| v.to_str().ok());
            let (start, end) = byte_range(range, len).unwrap_or((0, len.saturating_sub(1)));
            let mut body = vec![0; (end + 1 - start) as usize];
            file.seek(SeekFrom::Start(start))?;
            file.read_exact(&mut body)?;
            let builder = Response::builder()
                .header(header::CONTENT_TYPE, "audio/wav")
                .header(header::ACCEPT_RANGES, "bytes")
                .header(header::CONTENT_LENGTH, body.len());
            let builder = if range.is_some() {
                builder
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"))
            } else {
                builder.status(StatusCode::OK)
            };
            Ok(builder.body(body).expect("a plain response"))
        };
        read().unwrap_or_else(|_| fail(StatusCode::NOT_FOUND).expect("a plain response"))
    }

    /// Fix a word (R-17, AC-11): the selection and what it should be go to the dictionary; on
    /// success the row's text in the store has the correction.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn home_fix_word(
        app: AppHandle,
        id: DictationId,
        heard: String,
        wanted: String,
        confirmed_common: bool,
    ) -> Result<FixOutcome, String> {
        let (text, language) = text_of(&app, id)?;
        let outcome = {
            let mut home = state(&app);
            let dictionary = home
                .dictionary
                .as_deref_mut()
                .ok_or_else(|| "There is no dictionary yet".to_owned())?;
            fix_word(
                dictionary,
                id,
                &text,
                language.as_deref(),
                &heard,
                &wanted,
                confirmed_common,
            )?
        };
        if let FixOutcome::Fixed { text } = &outcome {
            crate::runtime::with_history_mut(&app, |h| {
                h.replace_text(id, text, language.as_deref())
            })?;
        }
        Ok(outcome)
    }

    /// A retry from Home moved on (R-16): the page updates that row.
    #[derive(Debug, Clone, Serialize, specta::Type)]
    pub struct RetryEvent {
        pub id: DictationId,
        /// `working`, `done`, `failed` or `ended`.
        pub state: &'static str,
        pub text: Option<String>,
        pub message: Option<String>,
    }

    pub fn emit_retry(app: &AppHandle, event: RetryEvent) {
        // Spec 1049 5.7: the quick panel's row says "Retrying…", and reads again once it ended.
        crate::quick_panel::mac::dictation_retry(app, event.id, event.state == "working");
        let _ = events::HomeRetry(event).emit_to(app, HOME);
    }

    /// Tells an open Home, and the quick panel's Dictations, that the history changed outside
    /// them (AC-15; spec 1049 5.7).
    pub fn emit_changed(app: &AppHandle) {
        crate::quick_panel::mac::dictations_changed(app);
        let _ = events::HomeChanged.emit_to(app, HOME);
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Spec 1049 AC-7 (5.7, R-13): ⌘↵ pastes into the app in front, never into HyperMe itself.
        #[test]
        fn paste_front_targets_another_app() {
            assert_eq!(other_app(Some((7, "HyperMe".into())), 7), None);
            assert_eq!(
                other_app(Some((42, "TextEdit".into())), 7),
                Some(FrontApp {
                    pid: 42,
                    name: "TextEdit".into()
                })
            );
        }

        /// Records how HyperMe was ended.
        #[derive(Default)]
        struct Ends(std::cell::RefCell<Vec<&'static str>>);

        impl Ender for Ends {
            fn quit(&self) {
                self.0.borrow_mut().push("quit");
            }

            fn restart(&self) {
                self.0.borrow_mut().push("restart");
            }
        }

        fn ended(how: End) -> Vec<&'static str> {
            let ends = Ends::default();
            finish_with(&ends, how);
            ends.0.into_inner()
        }

        /// #750 AC-3, AC-4: a test copy's Restart (Settings, after an update, History's Save
        /// or Discard) only quits it; the installed app restarts as before.
        #[test]
        fn a_test_copy_never_restarts_only_quits() {
            {
                let _forced = crate::install::forced::test_copy(true);
                assert_eq!(ended(End::Restart), ["quit"]);
            }
            // #849 AC-6: the dev app's Reopen only quits it too.
            {
                let _forced = crate::install::forced::kind(crate::install::Kind::DevApp);
                assert_eq!(ended(End::Restart), ["quit"]);
                assert_eq!(ended(End::Quit), ["quit"]);
            }
            let _forced = crate::install::forced::test_copy(false);
            assert_eq!(ended(End::Restart), ["restart"]);
            assert_eq!(ended(End::Quit), ["quit"]);
        }

        /// #1465 AC-1: the app's own restart goes through Exit. Read from the source, since
        /// Tauri's mock runtime has no exit request and a real restart would end this test;
        /// `e2e::a_settings_restart_opens_hyperme_again` runs it.
        #[test]
        fn a_restart_goes_through_exit() {
            let home = include_str!("home.rs");
            let real = &home[home.find("impl Ender for AppHandle {").unwrap()..];
            let real = &real[..real.find("\n    }\n").unwrap()];
            assert!(real.contains("self.request_restart();"), "{real}");
        }

        /// #849 AC-3: Home's title names the dev app "HyperMe Dev"; the installed app and a test
        /// copy by its place keep "HyperMe".
        #[test]
        fn homes_title_names_this_copy() {
            use crate::install::{Kind, forced};
            {
                let _forced = forced::kind(Kind::DevApp);
                assert_eq!(window_title(), "HyperMe Dev");
            }
            for kind in [Kind::Installed, Kind::TestCopy] {
                let _forced = forced::kind(kind);
                assert_eq!(window_title(), "HyperMe", "{kind:?}");
            }
        }

        /// AC-14 (R-24): an item sent to the page holds no audio path, size or key.
        #[test]
        fn item_view_has_no_audio_path_or_key() {
            let view = view(
                Item {
                    id: 3,
                    started_ms: 1000,
                    app: Some("Mail".into()),
                    language: Some("es".into()),
                    text: Some("Hola.".into()),
                    state: "done".into(),
                    audio_bytes: 4800,
                    has_audio: true,
                    message: None,
                    heard: Some("hola".into()),
                    edit: None,
                },
                false,
                false,
            );
            let json = serde_json::to_value(&view).unwrap();
            let mut keys: Vec<&str> = json
                .as_object()
                .unwrap()
                .keys()
                .map(|k| k.as_str())
                .collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                [
                    "actions",
                    "app",
                    "audio_ms",
                    "has_audio",
                    "heard",
                    "id",
                    "instruction",
                    "language",
                    "message",
                    "sample",
                    "started_ms",
                    "state",
                    "text"
                ]
            );
            // No value carries a path; the actions' `key` is a keyboard shortcut, not a secret.
            let text = json.to_string();
            assert!(!text.contains(".wav") && !text.contains("audio/") && !text.contains("/Users"));
            let action_keys: Vec<&str> = json["actions"][0]
                .as_object()
                .unwrap()
                .keys()
                .map(|k| k.as_str())
                .collect();
            assert_eq!(action_keys, ["id", "key", "label"]);
        }

        /// R-4: a saved size and position comes back; a broken or too small one is ignored.
        #[test]
        fn geometry_round_trips_and_rejects_nonsense() {
            let g = Geometry {
                x: 120.0,
                y: 80.0,
                width: 1000.0,
                height: 700.0,
            };
            assert_eq!(
                Geometry::parse(&serde_json::to_string(&g).unwrap()),
                Some(g)
            );
            assert_eq!(Geometry::parse("not json"), None);
            assert_eq!(
                Geometry::parse(r#"{"x":0,"y":0,"width":100,"height":100}"#),
                None
            );
        }

        /// #634, AC-1 (review of PR 632): the page's changed and unchanged reports reach Rust in
        /// the order it sent them, through Tauri's own IPC, so menu Quit never holds a stale
        /// "unchanged" while the page holds a changed correction. Each report is sent without
        /// waiting for its answer, as the page does, and has landed before the next is sent.
        #[test]
        fn draft_reports_land_in_the_order_sent() {
            use tauri::ipc::{CallbackFn, InvokeBody};
            use tauri::webview::InvokeRequest;

            let app = tauri::test::mock_builder()
                .invoke_handler(tauri::generate_handler![home_draft_changed])
                .build(tauri::test::mock_context(tauri::test::noop_assets()))
                .unwrap();
            app.manage(State::default());
            // With the chrome every window keeps (tests/window_rules.rs reads every builder).
            let page = WebviewWindowBuilder::new(&app, HOME, WebviewUrl::default())
                .title_bar_style(tauri::TitleBarStyle::Overlay)
                .hidden_title(true)
                .build()
                .unwrap();
            for (n, changed) in [true, false, true, false, true]
                .into_iter()
                .cycle()
                .take(40)
                .enumerate()
            {
                page.clone().on_message(
                    InvokeRequest {
                        cmd: "home_draft_changed".into(),
                        callback: CallbackFn(0),
                        error: CallbackFn(1),
                        url: "tauri://localhost".parse().unwrap(),
                        body: InvokeBody::Json(serde_json::json!({ "changed": changed })),
                        headers: Default::default(),
                        invoke_key: tauri::test::INVOKE_KEY.to_owned(),
                    },
                    Box::new(|_, _, _, _, _| {}),
                );
                let held = state(app.handle()).correction_changed;
                assert_eq!(held, changed, "report {n}");
            }
        }

        /// Spec 1293 AC-8 (R-17), #375 AC-8: an update that is ready while History asks about a
        /// quit leaves it a quit. The user's own later choice still replaces it, and once the
        /// correction was saved or dropped the update may ask about the next one.
        #[test]
        fn an_update_never_takes_over_a_quit() {
            let app = tauri::test::mock_app();
            app.manage(State::default());
            let app = app.handle();
            assert!(state(app).asks(End::Quit, false));
            assert!(!state(app).asks(End::Restart, true));
            assert_eq!(state(app).ending, End::Quit);
            assert!(!state(app).updating);

            home_draft_changed(app.clone(), false);
            home_draft_changed(app.clone(), true);
            assert!(state(app).asks(End::Restart, true));
            assert_eq!(state(app).ending, End::Restart);

            assert!(state(app).asks(End::Quit, false));
            assert!(state(app).asks(End::Restart, false), "Settings' Restart");
            assert_eq!(state(app).ending, End::Restart);
        }

        /// #1429: Fix a word keeps Home's state while it waits for the dictionary's store. Today's
        /// part of the mark, set meanwhile from a task, waits for it and holds nothing else up.
        #[test]
        fn who_waits_for_fix_a_word_holds_nothing_up() {
            use std::sync::mpsc;

            use hyperme_core::traits::{Added, Correction};

            /// A dictionary whose store is held until the test lets it go.
            struct Held(mpsc::Sender<()>, mpsc::Receiver<()>);
            impl Dictionary for Held {
                fn add_correction(&mut self, _: Correction) -> Result<Added, Error> {
                    self.0.send(()).unwrap();
                    let _ = self.1.recv();
                    Ok(Added::Added)
                }
            }
            let app = tauri::test::mock_app();
            app.manage(State::default());
            let (holds, held) = mpsc::channel();
            let (keep, let_go) = mpsc::channel::<()>();
            state(app.handle()).dictionary = Some(Box::new(Held(holds, let_go)));
            let handle = app.handle().clone();
            let fixes = std::thread::spawn(move || {
                let mut home = state(&handle);
                let dictionary = home.dictionary.as_deref_mut().unwrap();
                fix_word(
                    dictionary,
                    1,
                    "a hyperme b",
                    None,
                    "hyperme",
                    "HyperMe",
                    true,
                )
            });
            held.recv().unwrap();
            let handle = app.handle().clone();
            let in_time = crate::tasks::store_wait_tests::a_timer_ends_while(keep, move || {
                state(&handle).today_new = true;
            });
            assert!(fixes.join().unwrap().is_ok());
            assert!(in_time, "the timer ended while the word was being fixed");
        }

        /// #634, AC-3: Quit asks only while Home is open with a correction the page reported
        /// changed; Home closed, a clean report, or the page going away lets it end at once.
        /// Reports go through Tauri's IPC as the page sends them, and the decision is the one
        /// `end` takes.
        #[test]
        fn quit_asks_for_a_reported_changed_correction_only() {
            use tauri::ipc::{CallbackFn, InvokeBody};
            use tauri::webview::InvokeRequest;

            let app = tauri::test::mock_builder()
                .invoke_handler(tauri::generate_handler![home_draft_changed])
                .build(tauri::test::mock_context(tauri::test::noop_assets()))
                .unwrap();
            app.manage(State::default());
            // Home closed: a correction held as changed does not make Quit ask.
            state(app.handle()).correction_changed = true;
            assert!(!must_ask(app.handle()), "Home closed: Quit ends at once");
            draft_gone(app.handle());
            let page = WebviewWindowBuilder::new(&app, HOME, WebviewUrl::default())
                .title_bar_style(tauri::TitleBarStyle::Overlay)
                .hidden_title(true)
                .build()
                .unwrap();
            let report = |changed: bool| {
                page.clone().on_message(
                    InvokeRequest {
                        cmd: "home_draft_changed".into(),
                        callback: CallbackFn(0),
                        error: CallbackFn(1),
                        url: "tauri://localhost".parse().unwrap(),
                        body: InvokeBody::Json(serde_json::json!({ "changed": changed })),
                        headers: Default::default(),
                        invoke_key: tauri::test::INVOKE_KEY.to_owned(),
                    },
                    Box::new(|_, _, _, _, _| {}),
                );
            };
            let app = app.handle();

            assert!(!must_ask(app), "nothing reported yet");
            report(true);
            assert!(must_ask(app), "changed: Quit asks");
            report(false);
            assert!(!must_ask(app), "unchanged again: Quit ends at once");
            report(true);
            draft_gone(app);
            assert!(!must_ask(app), "the page went with Home: clean again");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AC-4 (R-5, R-21): Home, Chat, History, Commands, Dictionary once a dictionary exists,
    /// Insights, Calendar and Knowledge, in order, with their keys; every view is a sidebar item (spec 271,
    /// R-7, CH-4; spec 235, R-7; spec 232, AC-1). The keys follow the order of the sections
    /// shown.
    #[test]
    fn sections_list_only_what_exists() {
        let ids = |list: Vec<Section>| -> Vec<(&str, &str)> {
            list.iter().map(|s| (s.id, s.shortcut)).collect()
        };
        assert_eq!(ids(sections(false, false))[4], ("insights", "⌘5"));
        assert_eq!(
            ids(sections(true, false)),
            [
                ("home", "⌘1"),
                ("chat", "⌘2"),
                ("history", "⌘3"),
                ("commands", "⌘4"),
                ("dictionary", "⌘5"),
                ("insights", "⌘6"),
                ("calendar", "⌘7"),
                // Spec 12, AC-73 (L-1): the last, so no key that was known changed.
                ("knowledge", "⌘8")
            ]
        );
        // Spec 1293: Meetings is there only where the Mac can have them.
        assert_eq!(ids(sections(true, true))[7], ("meetings", "⌘8"));
        // R-9: no Home block ships; the day is the Home page itself.
        assert!(blocks().is_empty());
    }

    /// AC-5 (R-6): a section id opens that section, a block id the Home page at that block, and
    /// anything else the Home page.
    #[test]
    fn targets_resolve() {
        let s = sections(false, false);
        let brief = [Block {
            id: "brief",
            title: "Brief",
        }];
        assert_eq!(resolve("history", &s, &blocks()), ("history", None));
        assert_eq!(resolve("home", &s, &blocks()), ("home", None));
        // The morning card's "Open Today": the day is the Home page.
        assert_eq!(resolve("today", &s, &blocks()), ("home", None));
        assert_eq!(resolve("brief", &s, &brief), ("home", Some("brief")));
        assert_eq!(resolve("dictionary", &s, &brief), ("home", None));
        assert_eq!(resolve("", &s, &brief), ("home", None));
        assert_eq!(hash(("home", Some("brief"))), "home/brief");
        assert_eq!(hash(("history", None)), "history");
        assert_eq!(resolve("calendar", &s, &blocks()), ("calendar", None));
    }

    /// Spec 391, AC-13 (R-29): ⌘O on an answer card opens Chat at that answer's thread, by its
    /// id, not the newest thread; a thread not known yet opens Chat as before.
    #[test]
    fn an_answer_opens_chat_at_its_own_thread() {
        let on = sections(false, false);
        assert_eq!(thread_hash(42, &on), "chat/42");
        assert_eq!(thread_hash(0, &on), "chat");
        assert_eq!(thread_hash(-3, &on), "chat");
    }

    /// Spec 1049 R-12, AC-7: a double-click on the quick panel's dictation opens History at
    /// that dictation by its id; no id opens History as before.
    #[test]
    fn a_dictation_opens_history_at_it() {
        let on = sections(false, false);
        assert_eq!(dictation_hash(41, &on), "history/41");
        assert_eq!(dictation_hash(0, &on), "history");
    }

    /// Spec 391, AC-13 (R-29), review of PR 398: an open Home moves to an answer's thread
    /// afresh, even when its address already names it; other targets move as before. The
    /// page's half (`openAt`, the thread shown) is in app/ui-tests, `home-chat-thread`.
    #[test]
    fn an_open_home_reopens_a_thread() {
        assert_eq!(
            move_script("chat/42"),
            r#"window.openAt ? window.openAt("chat/42") : (location.hash = "chat/42")"#
        );
        assert_eq!(move_script("chat"), r#"location.hash = "chat""#);
        assert_eq!(
            move_script("history/41"),
            r#"window.openAt ? window.openAt("history/41") : (location.hash = "history/41")"#
        );
        assert_eq!(move_script("home/brief"), r#"location.hash = "home/brief""#);
    }

    /// The Home page's sources (app/web/src/home, spec 257), by name.
    fn page_sources() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/src/home");
        let mut files: Vec<(String, String)> = std::fs::read_dir(&dir)
            .expect("app/web/src/home")
            .map(|e| e.expect("entry").path())
            .map(|p| {
                let name = p.file_name().unwrap().to_string_lossy().into_owned();
                (name, std::fs::read_to_string(&p).expect("readable"))
            })
            .collect();
        files.sort();
        files
    }

    /// AC-14 (R-24): the page keeps no dictation text in the web view's storage.
    #[test]
    fn the_page_uses_no_web_storage() {
        for (name, text) in page_sources() {
            for banned in ["localStorage", "sessionStorage", "indexedDB"] {
                assert!(!text.contains(banned), "{name} mentions {banned}");
            }
        }
        // The page emits the event other modules listen for (R-22).
        let ipc = include_str!("../../web/src/lib/ipc.ts");
        assert!(ipc.contains("events.homeBlockViewed.emit("));
        let page = include_str!("../../web/src/home/TodayPage.svelte");
        assert!(page.contains("tell.blockViewed("));
    }

    /// AC-2: rows are made only by the list that keeps the rows near the viewport, never for a
    /// whole page of items at once.
    #[test]
    fn rows_are_made_only_by_the_list() {
        for (name, text) in page_sources() {
            if name != "HistoryList.svelte" {
                assert!(!text.contains("<HistoryRow"), "{name} draws rows itself");
            }
        }
        let list = include_str!("../../web/src/home/HistoryList.svelte");
        assert_eq!(list.matches("<HistoryRow").count(), 1);
        let each = list
            .find("{#each visible")
            .expect("rows drawn from the visible ones");
        assert!(each < list.find("<HistoryRow").unwrap());
        assert!(list.contains("const OVERSCAN"));
    }

    // ---- Slice 4 ----

    use hyperme_core::traits::{ErrorKind, Refusal};
    use std::sync::{Arc, Mutex};

    fn safari() -> FrontApp {
        FrontApp {
            pid: 42,
            name: "Safari".to_owned(),
        }
    }

    /// AC-9 (R-15): paste only into the recorded app once it is in front; copy with a notice
    /// when it is gone or stays behind; never paste while Home itself is in front.
    #[test]
    fn paste_goes_only_to_the_recorded_app() {
        let own = 7;
        assert_eq!(
            paste_decision(Some(&safari()), own, Some(42)),
            PasteDecision::Paste
        );
        let gone = PasteDecision::Copy("Copied: Safari is no longer open".to_owned());
        assert_eq!(paste_decision(Some(&safari()), own, None), gone);
        assert_eq!(paste_decision(Some(&safari()), own, Some(own)), gone);
        assert_eq!(paste_decision(Some(&safari()), own, Some(99)), gone);
        let home = FrontApp {
            pid: own,
            name: "HyperMe".to_owned(),
        };
        assert!(matches!(
            paste_decision(Some(&home), own, Some(own)),
            PasteDecision::Copy(_)
        ));
        assert!(matches!(
            paste_decision(None, own, Some(42)),
            PasteDecision::Copy(_)
        ));
    }

    #[derive(Clone, Default)]
    struct FakeInserter(Arc<Mutex<Vec<String>>>);

    impl Inserter for FakeInserter {
        async fn paste(&mut self, text: &str) -> Result<(), Error> {
            self.0.lock().unwrap().push(format!("paste: {text}"));
            Ok(())
        }
        async fn copy(&mut self, text: &str) -> Result<(), Error> {
            self.0.lock().unwrap().push(format!("copy: {text}"));
            Ok(())
        }
    }

    /// A focuser that records who it was asked to bring forward, and which app ends in front.
    struct FakeFocus {
        asked: Arc<Mutex<Vec<i32>>>,
        ends_in_front: Option<i32>,
    }

    impl Focuser for FakeFocus {
        async fn bring_to_front(&self, pid: i32) -> Option<i32> {
            self.asked.lock().unwrap().push(pid);
            self.ends_in_front
        }
    }

    /// AC-9: Paste again sends the text to the inserter after focus goes back to the recorded
    /// app, and copies with a notice when that app is gone.
    #[test]
    fn paste_again_returns_to_the_app_then_pastes() {
        let block = tauri::async_runtime::block_on;
        let log = FakeInserter::default();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let back = FakeFocus {
            asked: asked.clone(),
            ends_in_front: Some(42),
        };
        let app = safari();
        let mut inserter = log.clone();
        let outcome = block(paste_again(&mut inserter, &back, Some(&app), 7, "Hola.")).unwrap();
        assert!(outcome.pasted);
        assert_eq!(*asked.lock().unwrap(), [42]);
        assert_eq!(*log.0.lock().unwrap(), ["paste: Hola."]);

        let log = FakeInserter::default();
        let gone = FakeFocus {
            asked: Arc::default(),
            ends_in_front: None,
        };
        let mut inserter = log.clone();
        let outcome = block(paste_again(&mut inserter, &gone, Some(&app), 7, "Hola.")).unwrap();
        assert_eq!(
            outcome,
            PasteOutcome {
                pasted: false,
                notice: Some("Copied: Safari is no longer open".to_owned())
            }
        );
        assert_eq!(*log.0.lock().unwrap(), ["copy: Hola."]);
    }

    /// AC-10, AC-11 (R-13, R-16, R-21): Retry only with audio; Fix a word only with a
    /// dictionary; a failed row offers Retry and Delete.
    #[test]
    fn rows_offer_only_what_they_can_do() {
        let ids = |list: Vec<Action>| -> Vec<&str> { list.iter().map(|a| a.id).collect() };
        assert_eq!(
            ids(actions(true, true, false, false, false)),
            [
                "details",
                "copy",
                "paste",
                "correct",
                "retry",
                "save-audio",
                "delete"
            ]
        );
        assert_eq!(
            ids(actions(true, false, false, false, false)),
            ["details", "copy", "paste", "delete"]
        );
        assert_eq!(
            ids(actions(true, true, true, false, true)),
            [
                "details",
                "copy",
                "paste",
                "correct",
                "fix",
                "undo-edit",
                "retry",
                "save-audio",
                "delete"
            ]
        );
        assert_eq!(
            ids(actions(false, true, true, false, true)),
            ["details", "retry", "save-audio", "delete"]
        );
        // Spec 267, AC-2 (R-3, R-12): Correct needs text and audio; a sample can be deleted.
        assert_eq!(
            ids(actions(true, false, false, true, false)),
            ["details", "copy", "paste", "delete-sample", "delete"]
        );
        let keys: Vec<&str> = actions(true, true, true, false, false)
            .iter()
            .map(|a| a.key)
            .collect();
        assert_eq!(keys, ["Space", "⌘C", "↵", "⌘E", "⌘F", "⌘R", "⌘S", "⌘⌫"]);
    }

    /// Spec 151, AC-15 (R-28): an edit's row offers Copy result and Copy original, not the
    /// dictation steps (Correct, Fix a word, Undo AI edit, Retry).
    #[test]
    fn an_edit_row_offers_copy_result_and_copy_original() {
        let list = edit_actions(true, true);
        let ids: Vec<&str> = list.iter().map(|a| a.id).collect();
        assert_eq!(
            ids,
            [
                "details",
                "copy",
                "copy-original",
                "paste",
                "save-audio",
                "delete"
            ]
        );
        let labels: Vec<&str> = list.iter().map(|a| a.label).collect();
        assert!(labels.contains(&"Copy result") && labels.contains(&"Copy original"));
        let ids: Vec<&str> = edit_actions(false, false).iter().map(|a| a.id).collect();
        assert_eq!(ids, ["details", "delete"]);
    }

    /// Undo AI edit is offered only when cleanup or the dictionary changed the words.
    #[test]
    fn undo_ai_edit_needs_a_real_change() {
        assert!(edited(Some("Send it, please."), Some("send it please um")));
        assert!(!edited(Some("send  it"), Some("Send it")));
        assert!(!edited(Some("Hi."), None));
        assert!(!edited(Some("Hi."), Some("  ")));
    }

    /// The player reads audio in the ranges WebKit asks for; a range past the end is clamped.
    #[test]
    fn audio_is_served_in_ranges() {
        assert_eq!(byte_range(None, 100), None);
        assert_eq!(byte_range(Some("bytes=0-1"), 100), Some((0, 1)));
        assert_eq!(byte_range(Some("bytes=10-"), 100), Some((10, 99)));
        assert_eq!(byte_range(Some("bytes=-20"), 100), Some((80, 99)));
        assert_eq!(byte_range(Some("bytes=90-500"), 100), Some((90, 99)));
        assert_eq!(byte_range(Some("bytes=200-300"), 100), None);
        assert_eq!(byte_range(Some("items=0-1"), 100), None);
        assert_eq!(byte_range(Some("bytes=0-1"), 0), None);
        // One second of 24 kHz mono PCM16 after the 44-byte header.
        assert_eq!(audio_ms(44 + 48_000), 1000);
        assert_eq!(audio_ms(10), 0);
    }

    /// A dictionary that records corrections and answers from a queue (`Added` when empty).
    #[derive(Default)]
    struct FakeDictionary {
        corrections: Vec<Correction>,
        answers: Vec<Result<Added, Error>>,
    }

    impl Dictionary for FakeDictionary {
        fn add_correction(&mut self, c: Correction) -> Result<Added, Error> {
            self.corrections.push(c);
            if self.answers.is_empty() {
                Ok(Added::Added)
            } else {
                self.answers.remove(0)
            }
        }
    }

    /// AC-11 (R-17, R-20): the exact selection and typed word go to the dictionary;
    /// NeedsConfirm asks, and a confirm sends again with `confirmed_common`; success replaces the
    /// word in the row's text.
    #[test]
    fn fix_a_word_confirms_common_words() {
        let mut dict = FakeDictionary {
            answers: vec![Ok(Added::NeedsConfirm(Refusal::CommonWord))],
            ..Default::default()
        };
        let text = "Ask cloud about the cloud deploy.";
        let first = fix_word(&mut dict, 5, text, Some("en"), "cloud", "Claude", false);
        assert_eq!(
            first,
            Ok(FixOutcome::NeedsConfirm {
                heard: "cloud".to_owned()
            })
        );
        let second = fix_word(&mut dict, 5, text, Some("en"), "cloud", "Claude", true);
        assert_eq!(
            second,
            Ok(FixOutcome::Fixed {
                text: "Ask Claude about the Claude deploy.".to_owned()
            })
        );
        assert_eq!(dict.corrections.len(), 2);
        assert_eq!(dict.corrections[0].heard, "cloud");
        assert_eq!(dict.corrections[0].wanted, "Claude");
        assert_eq!(dict.corrections[0].dictation, Some(5));
        assert_eq!(dict.corrections[0].language.as_deref(), Some("en"));
        assert!(!dict.corrections[0].confirmed_common);
        assert!(dict.corrections[1].confirmed_common);
    }

    /// AC-11: a hard refusal shows its message and changes nothing; a selection that is not in
    /// the text never reaches the dictionary.
    #[test]
    fn fix_a_word_shows_refusals() {
        let mut dict = FakeDictionary {
            answers: vec![Err(Error {
                kind: ErrorKind::Other,
                message: "The dictionary is full.".to_owned(),
            })],
            ..Default::default()
        };
        assert_eq!(
            fix_word(&mut dict, 1, "Hola mundo.", None, "mundo", "Mundo", false),
            Err("The dictionary is full.".to_owned())
        );
        assert!(fix_word(&mut dict, 1, "Hola mundo.", None, "adiós", "Adiós", false).is_err());
        assert!(fix_word(&mut dict, 1, "Hola mundo.", None, "mundo", "  ", false).is_err());
        assert_eq!(dict.corrections.len(), 1);
    }

    /// AC-10 (R-16): the row shows working, then the new text or the error.
    #[test]
    fn retry_statuses_become_row_updates() {
        assert_eq!(
            retry_update(&Status::Transcribing),
            Some(RetryUpdate::Working)
        );
        assert_eq!(
            retry_update(&Status::Copied { raw: false }),
            Some(RetryUpdate::Done)
        );
        assert_eq!(
            retry_update(&Status::Failed {
                message: "Speech: connection reset".into(),
                retry: false
            }),
            Some(RetryUpdate::Failed("Speech: connection reset".into()))
        );
        assert!(matches!(
            retry_update(&Status::NothingHeard),
            Some(RetryUpdate::Failed(_))
        ));
        assert_eq!(retry_update(&Status::Idle), Some(RetryUpdate::Ended));
        assert_eq!(retry_update(&Status::Recording), None);
    }
}
