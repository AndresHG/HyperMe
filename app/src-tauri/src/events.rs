//! The events Rust sends to the pages, and the one a page sends back, typed (spec 257, R-8). Each
//! is a small wrapper around its payload, registered in `bindings.rs`, so `bindings.ts` gives the
//! pages the same names and payload types. The names are the ones the pages already listened to.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

/// A state of the pill.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "pill")]
pub struct Pill(pub crate::pill::View);

/// The pill has shrunk away.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "pill-hidden")]
pub struct PillHidden;

/// The morning card or an alert, shown in the pill's place.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "card")]
pub struct Card(pub crate::pill::Card);

/// Whether the card on screen takes its keys (card keys): `held`, `click` once the user typed or
/// when the card rose mid-typing, or `unavailable` when keys cannot be held.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "card-keys")]
pub struct CardKeys(pub String);

/// How long the card `serial` still has before it leaves by itself (issue 1361), for the line
/// along its bottom: sent when the card shows, and when the time stops, goes on or starts again.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "card-time")]
pub struct CardTime {
    pub serial: u64,
    pub left_ms: u32,
    pub total_ms: u32,
    pub running: bool,
}

/// A sheet key the card-keys tap took while the quick sheet holds its keys (spec 391, R-25):
/// `up`, `down`, `enter`, `cmd-enter`, `tab-1` to `tab-4`, `pop-out` (⌘↑), `undo` (⌘Z) or
/// `escape`. The page acts on it; Space and letters are never sent.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "sheet-key")]
pub struct SheetKey(pub String);

/// A dictation's words for the quick sheet's ask box, said while it had the cursor (spec 391,
/// R-23): the page puts them in the box.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "ask-text")]
pub struct AskText(pub String);

/// A dictation's words meant for a draft's open Edit form (issue 561, spec 381 R-18): the page
/// inserts them at the cursor of the focused field.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "edit-text")]
pub struct EditText(pub String);

/// How a dictation into the ask box goes (spec 391, R-23): its phase's line ("Listening…",
/// "Writing…", `sheet_panel::BoxPhase`), a failure's message, or empty once it is over.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "ask-status")]
pub struct AskStatus(pub String);

/// Where the ask box's dictation is (spec 391, R-16, R-23): listening (its microphone shows the
/// recording colour, ↵ ends it), writing (↵ waits for its words) or idle.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "ask-phase")]
pub struct AskPhase(pub crate::sheet_panel::BoxPhase);

/// An answer streaming into the Chat page (spec 271, R-10): the thread and the answer so far.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "chat://progress")]
pub struct ChatProgress(pub i64, pub String);

/// The microphone level while recording, 0 to 1.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "level")]
pub struct Level(pub f32);

/// The walkthrough's microphone level, and whether a voice was heard.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "onboarding-level")]
pub struct OnboardingLevel(pub f32, pub bool);

/// A dictation was pasted, in this many milliseconds from key release.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "dictation-pasted")]
pub struct DictationPasted(pub u64);

/// A key or provider changed, for the walkthrough.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "providers-changed")]
pub struct ProvidersChanged;

/// Home's attention dot, on or off (R-22).
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "home://attention")]
pub struct HomeAttention(pub bool);

/// Home reloads a block or a section (R-22).
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "home://refresh")]
pub struct HomeRefresh(pub String);

/// The history changed: a dictation was added, retried or deleted.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "home://changed")]
pub struct HomeChanged;

/// What HyperMe knows of the user's Claude Code changed: a check began or ended, or a deep task spoke
/// against it (specs/507-check-it, R-4).
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "deep-tasks-changed")]
pub struct DeepTasksChanged;

/// A retry from Home moved on (R-16).
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "home://retry")]
pub struct HomeRetry(pub crate::home::RetryEvent);

/// A Home block (or `today`, `today-redrawn` or `today-again`) was on screen, sent by the page (R-21, R-22).
#[derive(Clone, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "home://block-viewed")]
pub struct HomeBlockViewed(pub String);

/// A connector server asks something (specs/166).
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "connector-approval")]
pub struct ConnectorApproval(pub crate::approvals::CardView);

/// The question with this id is over.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "connector-approval-closed")]
pub struct ConnectorApprovalClosed(pub u64);

/// Quit or Restart was chosen while Home's ground-truth correction has changed (#375): History
/// asks to save, discard or cancel, then ends HyperMe the way that was chosen.
#[derive(Clone, Serialize, Type, Event)]
#[tauri_specta(event_name = "home://quit")]
pub struct HomeQuit(pub crate::home::End);
