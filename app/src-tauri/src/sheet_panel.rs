//! The quick sheet on screen (spec 391, slice 3): what a click on the native bubble does, when the
//! sheet closes, which keys it holds and where its panel goes. Pure, so each rule is tested
//! without a window; `runtime.rs` applies them, deciding from the view on screen when an event
//! is handled, not when it was sent (issue 410).

use std::time::Duration;

use hyperme_core::geometry::{self, Place, Rect};
use hyperme_platform::card_keys::{CardEvent, CardKey, Sink};

/// The pill's view kind while the sheet shows.
pub const KIND: &str = "sheet";

/// R-26: with neither a key, a resize nor the pointer over it for this long, the sheet closes.
pub const IDLE: Duration = Duration::from_secs(120);

/// The quiet time before the sheet closes: [`IDLE`], or in a rig run the time
/// `HYPERME_RIG_SHEET_IDLE_MS` set at start (spec 1049 AC-10a, #1107). A build without the rig
/// never reads it.
pub fn idle_time() -> Duration {
    #[cfg(feature = "rig")]
    if let Some(idle) = crate::rig::sheet_idle() {
        return idle;
    }
    IDLE
}

/// How often the idle timer looks where the pointer is: a pointer resting over the sheet sends no
/// event while another app is in front, so it is looked at, and the two minutes count from the
/// last time it was seen there (live check of 4 December 2026: looked at only every two minutes,
/// the sheet closed 90 s after the pointer left).
pub const POINTER_POLL: Duration = Duration::from_secs(5);

/// What a click on the native bubble does (R-4, R-43, AC-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    OpenSheet,
    /// A Draft shows (spec 577 R-16): it is parked, the sheet opens, and the Draft comes back
    /// when the sheet closes.
    ParkAndOpenSheet,
    CloseSheet,
    /// A dictation records or works: hover, click and drag do nothing then (AC-11).
    Nothing,
}

/// A click on the bubble with `view` on the pill's panel: the sheet closes when it is open,
/// opens otherwise (from rest, its label or a card; over a draft panel state, `draft`, the Draft
/// is parked first), and nothing happens during a dictation.
pub fn on_click(view: Option<&str>, busy: bool, draft: bool) -> Click {
    if view == Some(KIND) {
        Click::CloseSheet
    } else if busy {
        Click::Nothing
    } else if draft {
        Click::ParkAndOpenSheet
    } else {
        Click::OpenSheet
    }
}

/// What the quick-sheet shortcut does (R-6, R-7, AC-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// Opens the sheet with the cursor in the ask box.
    OpenInBox,
    CloseSheet,
    Nothing,
}

/// The shortcut pressed with `view` on the pill's panel: it closes the sheet when it is open,
/// opens it with the cursor in the box otherwise (whether or not the bubble shows at rest), and
/// does nothing during a dictation.
pub fn on_shortcut(view: Option<&str>, busy: bool) -> Shortcut {
    if view == Some(KIND) {
        Shortcut::CloseSheet
    } else if busy {
        Shortcut::Nothing
    } else {
        Shortcut::OpenInBox
    }
}

/// R-24: only the ask box takes keyboard focus, and only on the open sheet. The pill's panel may become key only while the box has the cursor, so the pill,
/// a card or the bead never take the keyboard (AC-2).
pub fn box_may_take_cursor(view: Option<&str>) -> bool {
    view == Some(KIND)
}

/// Where a dictation's words are meant to go, fixed at its first status (R-23, issue 561): the
/// field on the pill's panel that holds the keyboard then, or else the app in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    /// The app in front, pasted as always.
    #[default]
    App,
    /// The sheet's ask box.
    AskBox,
    /// A mail draft's open Edit form (spec 381 R-18).
    EditForm,
    /// A deep task's question card (spec 507 R-27a), which takes the words into its field.
    AskCard,
}

/// The target of a dictation starting now: `held` is the field holding the keyboard (`App` for
/// none). The box counts only on the open sheet; the box's microphone (`from_mic`) makes it the
/// box's whatever happened before the first status (the cursor left, the sheet went; review of
/// the microphone), so its words are never pasted into the app in front (`words_go`).
pub fn latch(view: Option<&str>, held: Target, from_mic: bool) -> Target {
    match held {
        _ if from_mic => Target::AskBox,
        Target::AskBox if view == Some(KIND) => Target::AskBox,
        Target::EditForm => Target::EditForm,
        Target::AskCard => Target::AskCard,
        _ => Target::App,
    }
}

/// Review of PR 568, spec 1049 AC-10: the field holding the keyboard (`held`) is checked
/// ([`field_stale`]) once a dictation, at its start (`Recording`, where its target latches), and
/// only when a field holds it.
pub fn checks_field_at(status: &hyperme_core::dictation::Status, held: Target) -> bool {
    *status == hyperme_core::dictation::Status::Recording && held != Target::App
}

/// Review of PR 568, spec 1049 AC-10, #1107: at a dictation's start the field holding the
/// keyboard (`held`) still holds it only while its own window is key (`pill_key`: the pill's
/// panel, `native_key`: the native quick panel); a stale one lets go, so the words go to the app
/// in front. The native panel's box (`native_box`) is on the native panel, not the pill's; the
/// web sheet's box and a draft's Edit form are on the pill's panel.
pub fn field_stale(held: Target, native_box: bool, pill_key: bool, native_key: bool) -> bool {
    match held {
        Target::App => false,
        Target::AskBox if native_box => !native_key,
        Target::AskBox | Target::EditForm | Target::AskCard => !pill_key,
    }
}

/// What a click on the ask box's microphone does (R-16, R-23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mic {
    /// The box takes the cursor and a dictation starts into it, as the hotkey's key-down would.
    Start,
    /// The box's dictation ends, as releasing the key would (or the hands-free stop button).
    Stop,
    /// Another dictation is running or still being written: nothing starts.
    Busy,
    /// The sheet is not open.
    NoSheet,
}

/// `busy`: a dictation is running; `ours`: the one running is the box's: the microphone started
/// it (or sent its key-down, whose first status has not come yet), or it was latched to the box.
pub fn mic_click(view: Option<&str>, busy: bool, ours: bool) -> Mic {
    if view != Some(KIND) {
        Mic::NoSheet
    } else if ours {
        Mic::Stop
    } else if busy {
        Mic::Busy
    } else {
        Mic::Start
    }
}

/// Where a dictation into the ask box is (R-16, R-23), sent to the page as `ask-phase`: the
/// microphone shows the recording colour while it listens, and ↵ ends it then; while its words
/// are written ↵ waits for them (owner, 5 December 2026, "Stop, words in box").
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum BoxPhase {
    Listening,
    Writing,
    /// A "Hyper, …" question or command spoken into the box is still running (review of
    /// PR 551): ↵ waits, so the old draft is never sent beside it.
    Working,
    /// Nothing is recording, being written or running for the box.
    Idle,
}

impl BoxPhase {
    /// The box's line for the phase; idle has none of its own (a failure's message may stay).
    pub fn line(self) -> &'static str {
        match self {
            BoxPhase::Listening => "Listening…",
            BoxPhase::Writing => "Writing…",
            // The question's answer or the command's card says how it goes, not the box.
            BoxPhase::Working | BoxPhase::Idle => "",
        }
    }
}

/// The phase of the box's dictation at this status.
pub fn box_phase(status: &hyperme_core::dictation::Status) -> BoxPhase {
    use hyperme_core::dictation::Status;
    match status {
        Status::Recording | Status::Locked | Status::Ending { .. } => BoxPhase::Listening,
        Status::Transcribing
        | Status::Cleaning
        | Status::Pasting
        | Status::StillWorking
        | Status::Editing => BoxPhase::Writing,
        Status::Question | Status::Action => BoxPhase::Working,
        _ => BoxPhase::Idle,
    }
}

/// Where a dictation's words go (R-23, issue 561).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Words {
    /// Into the ask box.
    Box,
    /// Into the draft's Edit form or a question's field, at its cursor.
    Form,
    /// Kept on the clipboard only: the field they were meant for is gone, or a field of
    /// HyperMe's panel holds the keyboard now, so a paste would land there (review of PR 461,
    /// issue 561).
    Clipboard,
    /// Pasted into the app in front, as always.
    Paste,
}

/// `latched`: the dictation's target; `held_now`: the field holding the keyboard now;
/// `field_shown`: the latched field is still on screen (ignored for the app); `panel_key`: the
/// pill's panel is the key window now. The latch wins: a field that took the keyboard during the
/// dictation never gets its words, and words for the app are pasted only while nothing of
/// HyperMe's has the keyboard.
pub fn words_go(latched: Target, held_now: Target, field_shown: bool, panel_key: bool) -> Words {
    match latched {
        Target::AskBox if field_shown => Words::Box,
        Target::EditForm | Target::AskCard if field_shown => Words::Form,
        Target::App if held_now == Target::App && !panel_key => Words::Paste,
        _ => Words::Clipboard,
    }
}

/// How a dictation into the box goes, in the box's words (R-23): `None` (only for `Idle`) leaves
/// what it says, so the `Idle` after a failure never wipes the failure (review of PR 461).
pub fn ask_status(status: &hyperme_core::dictation::Status) -> Option<String> {
    use hyperme_core::dictation::Status;
    let phase = box_phase(status);
    Some(match status {
        _ if phase != BoxPhase::Idle => phase.line().to_owned(),
        Status::NothingHeard => "Nothing heard".to_owned(),
        Status::Failed { message, .. } => message.clone(),
        Status::Idle => return None,
        // Every other end (done, copied, cancelled, an edit or question that ended) clears it,
        // so the box never keeps saying "Writing…" (review of PR 461).
        _ => String::new(),
    })
}

/// The line under the ask box for a dictation's status while the sheet stays (issue 561): a
/// dictation into the box keeps its own line ([`ask_status`]); any other says its message
/// (owner, Q-1: "Keep it open") and, only without Hyper on screen, how it goes ("Listening…",
/// "Writing…"; Q-2: "Sheet stays"). Every other end clears it; `None` (only for `Idle`) leaves it,
/// so the idle after a failure never wipes the failure.
pub fn sheet_line(
    status: &hyperme_core::dictation::Status,
    boxed: bool,
    hyper_shown: bool,
) -> Option<String> {
    use hyperme_core::dictation::Status;
    if boxed {
        return ask_status(status);
    }
    let phase = box_phase(status);
    Some(match status {
        Status::Idle => return None,
        _ if !hyper_shown && phase != BoxPhase::Idle => phase.line().to_owned(),
        _ => crate::pill::dictation_message(status)
            .map(|view| view.label)
            .unwrap_or_default(),
    })
}

/// Why the sheet closed (R-26). A dictation is no cause: with Hyper on screen the sheet stays
/// (issue 561); without it the recording pill takes the panel, which ends the sheet like any
/// other view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Close {
    Escape,
    /// A click on the bubble.
    Bubble,
    /// A click in another app, reported by the bubble.
    Outside,
    /// The start of a drag of the bubble.
    Drag,
    Idle,
    /// Reset position or a screen change moved the bubble away from the open sheet.
    Moved,
    /// The page asked: a pop-out, or a sheet that could not open.
    Page,
    /// The quick-sheet shortcut (R-6).
    Shortcut,
}

/// A cause closes the sheet only while it is on screen, so each closes it once (AC-11).
pub fn closes(view: Option<&str>) -> bool {
    view == Some(KIND)
}

/// The pill's panel changed from `old` to `new`: the sheet ended when it was on screen and is
/// no more, and its keys and the bubble's "sheet open" go with it.
pub fn ended(old: Option<&str>, new: Option<&str>) -> bool {
    old == Some(KIND) && new != Some(KIND)
}

/// The sheet shown at `shown` is still on the panel: the view is the sheet and no other view has
/// come since (`now` is the panel's generation). Every late step of a sheet (its size, its keys,
/// its idle close) checks this, so it never acts on a recording or a card that replaced it, nor
/// on a newer sheet (review of PR 446).
pub fn still_shown(view: Option<&str>, now: u64, shown: u64) -> bool {
    view == Some(KIND) && now == shown
}

/// A sink for the tap that hands each event to `handle` on one thread, in the order the keys
/// came, and returns at once. The thread ends when the tap (and so the sink) is dropped.
pub fn ordered(handle: impl Fn(CardEvent) + Send + 'static) -> Sink {
    let (tx, rx) = std::sync::mpsc::channel::<CardEvent>();
    let spawned = std::thread::Builder::new()
        .name("hyperme-sheet-keys".to_owned())
        .spawn(move || {
            for event in rx {
                handle(event);
            }
        });
    if let Err(error) = spawned {
        tracing::warn!("quick sheet keys: {error}");
    }
    let tx = std::sync::Mutex::new(tx);
    std::sync::Arc::new(move |event| {
        let _ = tx
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .send(event);
    })
}

/// The sheet's keys (R-25, AC-10): Space and letters are never among them.
pub const KEYS: [CardKey; 11] = [
    CardKey::Up,
    CardKey::Down,
    CardKey::Return,
    CardKey::CmdReturn,
    CardKey::CmdZ,
    CardKey::CmdUp,
    CardKey::CmdDigit(1),
    CardKey::CmdDigit(2),
    CardKey::CmdDigit(3),
    CardKey::CmdDigit(4),
    CardKey::Escape,
];

/// The native quick panel's keys (spec 1049, 5.4, 5.6): the sheet's, and ⇧↵ for a mail row's
/// ⋯ menu. ⌘4 stays held so it reaches no app, and does nothing until a fourth tab exists (5.7).
pub const PANEL_KEYS: [CardKey; 12] = [
    CardKey::Up,
    CardKey::Down,
    CardKey::Return,
    CardKey::CmdReturn,
    CardKey::ShiftReturn,
    CardKey::CmdZ,
    CardKey::CmdUp,
    CardKey::CmdDigit(1),
    CardKey::CmdDigit(2),
    CardKey::CmdDigit(3),
    CardKey::CmdDigit(4),
    CardKey::Escape,
];

/// What a key the sheet took does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyDoes {
    /// Esc: Rust closes the sheet itself.
    Close,
    /// Sent to the page as the `sheet-key` event.
    Page(&'static str),
    Nothing,
}

pub fn key_does(key: CardKey) -> KeyDoes {
    let name = match key {
        CardKey::Escape => return KeyDoes::Close,
        CardKey::Up => "up",
        CardKey::Down => "down",
        CardKey::Return => "enter",
        CardKey::CmdReturn => "cmd-enter",
        CardKey::CmdZ => "undo",
        CardKey::CmdUp => "pop-out",
        CardKey::CmdDigit(1) => "tab-1",
        CardKey::CmdDigit(2) => "tab-2",
        CardKey::CmdDigit(3) => "tab-3",
        CardKey::CmdDigit(4) => "tab-4",
        _ => return KeyDoes::Nothing,
    };
    KeyDoes::Page(name)
}

/// What the idle timer does when it wakes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idle {
    Close,
    /// The pointer is over the sheet: count it as a touch, and look again after this long.
    Touched(Duration),
    /// Look again after this long.
    Wait(Duration),
}

/// R-26: `quiet` since the last key or touch on the sheet; a pointer over the sheet counts as a
/// touch. The timer looks again at least every [`POINTER_POLL`], so the sheet closes within
/// that of two minutes after the pointer left.
pub fn idle(quiet: Duration, pointer_over: bool) -> Idle {
    if pointer_over {
        Idle::Touched(POINTER_POLL)
    } else if quiet >= idle_time() {
        Idle::Close
    } else {
        Idle::Wait((idle_time() - quiet).min(POINTER_POLL))
    }
}

/// Whether `pointer` is inside `frame`; both in the same screen coordinates.
pub fn inside(pointer: (f64, f64), frame: Rect) -> bool {
    pointer.0 >= frame.x
        && pointer.0 < frame.right()
        && pointer.1 >= frame.y
        && pointer.1 < frame.bottom()
}

/// Where `pointer` is, in points, while it is over `window`; both as Tauri gives them, in pixels.
/// It scales the pointer by the main screen's `main_scale` wherever the pointer is, and a window by
/// its own screen's `scale`, so the two only compare in points (review of slice 4, #1291).
pub fn pointer_over(
    pointer: (f64, f64),
    main_scale: f64,
    window: Rect,
    scale: f64,
) -> Option<(f64, f64)> {
    let pointer = (pointer.0 / main_scale, pointer.1 / main_scale);
    let frame = Rect {
        x: window.x / scale,
        y: window.y / scale,
        width: window.width / scale,
        height: window.height / scale,
    };
    inside(pointer, frame).then_some(pointer)
}

/// The sheet's panel for a bubble at `place` in `area`, in top-left logical points: the size
/// fitted into the room beside the bubble, 8 pt away from it (R-10, R-15, R-41). Slice 3b saves
/// the size the grip leaves; until then the sheet opens at the default 420 × 520 pt.
pub fn frame(place: Place, area: Rect) -> Rect {
    let frame = geometry::sheet(place, area, geometry::SHEET_DEFAULT).frame;
    Rect {
        x: frame.x.round(),
        y: frame.y.round(),
        width: frame.width.round(),
        height: frame.height.round(),
    }
}

/// The sheet's frame with the native bubble at `place`, or, with no bubble on screen (`None`),
/// where it would rest: the bottom centre of `area` (R-6).
pub fn frame_for(place: Option<Place>, area: Rect) -> Rect {
    frame(place.unwrap_or_else(|| Place::bottom_centre(area)), area)
}

#[cfg(test)]
mod tests {
    use hyperme_core::geometry::{Edge, Point};

    use super::*;

    /// Spec 577 AC-15 (R-16): a click on Hyper while a Draft shows parks it and opens the sheet;
    /// during a dictation it still does nothing.
    #[test]
    fn a_click_over_a_draft_parks_it_and_opens_the_sheet() {
        assert_eq!(on_click(Some("card"), false, true), Click::ParkAndOpenSheet);
        assert_eq!(on_click(Some("card"), true, true), Click::Nothing);
    }

    /// AC-11, R-4, R-43: a click on the bubble opens the sheet from rest, its hover label or a
    /// card, closes it when it is open, and does nothing while a dictation records or works.
    #[test]
    fn a_click_opens_the_sheet_closes_it_or_does_nothing_while_busy() {
        for view in [None, Some("idle"), Some("hint"), Some("card")] {
            assert_eq!(on_click(view, false, false), Click::OpenSheet, "{view:?}");
        }
        assert_eq!(on_click(Some("sheet"), false, false), Click::CloseSheet);
        // Closing stays possible whatever else happens.
        assert_eq!(on_click(Some("sheet"), true, false), Click::CloseSheet);
        for view in [Some("recording"), Some("working"), Some("locked"), None] {
            assert_eq!(on_click(view, true, false), Click::Nothing, "{view:?}");
        }
    }

    /// AC-11: every cause closes the sheet once: only while it is on screen, and the view that
    /// replaces it (the recording pill for the hotkey, a card, nothing) ends it.
    #[test]
    fn each_close_cause_closes_the_sheet_once() {
        assert!(closes(Some("sheet")));
        for view in [None, Some("idle"), Some("recording"), Some("card")] {
            assert!(!closes(view), "{view:?}");
        }
        assert!(ended(Some("sheet"), None));
        assert!(ended(Some("sheet"), Some("recording")));
        assert!(ended(Some("sheet"), Some("card")));
        assert!(!ended(Some("sheet"), Some("sheet")));
        assert!(!ended(None, Some("sheet")));
        assert!(!ended(Some("card"), None));
    }

    /// Review of PR 446: a late step of a sheet acts only while that sheet is the view and no
    /// other view came since: not on the recording pill that took its generation's place, nor on
    /// a sheet opened again.
    #[test]
    fn late_steps_act_only_on_the_sheet_they_belong_to() {
        assert!(still_shown(Some("sheet"), 7, 7));
        assert!(
            !still_shown(Some("locked"), 7, 7),
            "a hands-free pill is never hidden"
        );
        assert!(!still_shown(Some("recording"), 8, 7));
        assert!(
            !still_shown(Some("sheet"), 9, 7),
            "a newer sheet is not this one"
        );
        assert!(!still_shown(None, 7, 7));
    }

    /// Review of PR 446, AC-10: the sheet's keys reach the page in the order they were pressed,
    /// ↓ then ↵, however fast; the thread ends with the sink.
    #[test]
    fn sheet_keys_are_handled_in_the_order_pressed() {
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let record = seen.clone();
        let sink = ordered(move |event| {
            if event == CardEvent::Key(CardKey::Down) {
                // A slow first key must still come first.
                std::thread::sleep(Duration::from_millis(30));
            }
            record.lock().unwrap().push(event.clone());
            if event == CardEvent::Released {
                done_tx.send(()).unwrap();
            }
        });
        sink(CardEvent::Key(CardKey::Down));
        sink(CardEvent::Key(CardKey::Return));
        sink(CardEvent::Released);
        done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                CardEvent::Key(CardKey::Down),
                CardEvent::Key(CardKey::Return),
                CardEvent::Released
            ]
        );
    }

    /// AC-10, R-25: the sheet holds ↑, ↓, ↵, ⌘↵, ⌘Z, ⌘↑, ⌘1 to ⌘4 and Esc; Esc closes in Rust,
    /// the others reach the page by name.
    #[test]
    fn sheet_keys_map_to_the_page_or_close() {
        assert!(!KEYS.iter().any(|k| matches!(k, CardKey::Digit(_))));
        assert_eq!(key_does(CardKey::Escape), KeyDoes::Close);
        let names: Vec<_> = KEYS
            .iter()
            .filter_map(|&k| match key_does(k) {
                KeyDoes::Page(name) => Some(name),
                _ => None,
            })
            .collect();
        assert_eq!(
            names,
            [
                "up",
                "down",
                "enter",
                "cmd-enter",
                "undo",
                "pop-out",
                "tab-1",
                "tab-2",
                "tab-3",
                "tab-4"
            ]
        );
        assert_eq!(key_does(CardKey::CmdK), KeyDoes::Nothing);
    }

    /// AC-11, R-26: two quiet minutes close the sheet; a pointer over it counts as a touch, and
    /// the timer looks at least every 5 s, so the two minutes count from when the pointer left
    /// (live check of 4 December 2026: it closed 90 s after).
    #[test]
    fn two_quiet_minutes_close_the_sheet_unless_the_pointer_is_over_it() {
        // Spec 1049 AC-10a: without a rig run's own time, the quiet time is still two minutes.
        assert_eq!(idle_time(), Duration::from_secs(120));
        assert_eq!(idle(Duration::from_secs(120), false), Idle::Close);
        assert_eq!(idle(Duration::from_secs(600), false), Idle::Close);
        assert_eq!(
            idle(Duration::from_secs(30), false),
            Idle::Wait(POINTER_POLL)
        );
        assert_eq!(
            idle(Duration::from_secs(118), false),
            Idle::Wait(Duration::from_secs(2))
        );
        assert_eq!(
            idle(Duration::from_secs(120), true),
            Idle::Touched(POINTER_POLL)
        );
        // The owner's run, replayed: the pointer rests 150 s, then leaves. Each look while it
        // rests is a touch; after it leaves the sheet stays open until 120 s have passed.
        let mut touched = 0u64;
        let mut t = 0u64;
        let closed_at = loop {
            let over = t < 150;
            match idle(Duration::from_secs(t - touched), over) {
                Idle::Touched(next) => {
                    touched = t;
                    t += next.as_secs();
                }
                Idle::Wait(next) => t += next.as_secs(),
                Idle::Close => break t,
            }
        };
        assert!((265..=275).contains(&closed_at), "closed at {closed_at} s");
        let sheet = Rect {
            x: 100.0,
            y: 100.0,
            width: 420.0,
            height: 520.0,
        };
        assert!(inside((100.0, 100.0), sheet));
        assert!(inside((519.0, 619.0), sheet));
        assert!(!inside((520.0, 300.0), sheet));
        assert!(!inside((300.0, 99.0), sheet));
    }

    /// Spec 1291 R-24 (review of slice 4): with the main screen at 2x and the window on another at
    /// 1x, a click on the window is on it, and one on the main screen is not.
    #[test]
    fn the_pointer_and_the_window_compare_in_points() {
        let window = Rect {
            x: 1700.0,
            y: 100.0,
            width: 400.0,
            height: 200.0,
        };
        // At (1800, 150) in points, over the window.
        assert_eq!(
            pointer_over((3600.0, 300.0), 2.0, window, 1.0),
            Some((1800.0, 150.0))
        );
        // At (875, 75), on the main screen: its pixels are numbers inside the window.
        assert_eq!(pointer_over((1750.0, 150.0), 2.0, window, 1.0), None);
        // The window on the main screen too: both at 2x.
        let window = Rect {
            x: 200.0,
            y: 100.0,
            ..window
        };
        assert_eq!(
            pointer_over((300.0, 200.0), 2.0, window, 2.0),
            Some((150.0, 100.0))
        );
    }

    /// R-10, R-15, R-43: the sheet opens at 420 × 520 pt, 8 pt above a bottom-edge bubble and
    /// never over it, and shrinks to the room on a small screen (R-41).
    #[test]
    fn the_sheet_opens_beside_the_bubble_at_its_size() {
        let area = Rect {
            x: 0.0,
            y: 25.0,
            width: 1512.0,
            height: 913.0,
        };
        let place = Place::bottom_centre(area);
        let sheet = frame(place, area);
        assert_eq!((sheet.width, sheet.height), (420.0, 520.0));
        assert_eq!(sheet.bottom(), place.cell().y - geometry::GAP);
        assert!(!sheet.overlaps(&place.cell()));
        assert!(area.holds(&sheet, 0.0));
        // A short screen: the height gives way to the room, the bubble and the edge stay clear.
        let short = Rect {
            height: 400.0,
            ..area
        };
        let low = Place::bottom_centre(short);
        let fitted = frame(low, short);
        assert!(fitted.height < 520.0);
        assert!(!fitted.overlaps(&low.cell()));
        assert!(fitted.y >= short.y + geometry::MARGIN);
        // On the left edge it opens to the right of the bubble.
        let left = Place {
            edge: Edge::Left,
            origin: Point { x: 12.0, y: 400.0 },
        };
        assert_eq!(frame(left, area).x, 12.0 + geometry::CELL + geometry::GAP);
    }

    /// AC-17, R-6, R-7: the shortcut opens the sheet with the cursor in the ask box from rest,
    /// its label or a card (with "Show while idle" off too: the view is then `None`), closes it
    /// when open, and does nothing during a dictation.
    #[test]
    fn the_shortcut_opens_the_sheet_in_the_box_or_closes_it() {
        for view in [None, Some("idle"), Some("hint"), Some("card")] {
            assert_eq!(on_shortcut(view, false), Shortcut::OpenInBox, "{view:?}");
        }
        assert_eq!(on_shortcut(Some("sheet"), false), Shortcut::CloseSheet);
        assert_eq!(on_shortcut(Some("sheet"), true), Shortcut::CloseSheet);
        for view in [Some("recording"), Some("working"), Some("locked"), None] {
            assert_eq!(on_shortcut(view, true), Shortcut::Nothing, "{view:?}");
        }
    }

    /// AC-2, R-24: the ask box takes the cursor only on the open sheet; the
    /// pill's panel may become key only while the box has it, so a card, the pill or the bead
    /// never take the keyboard.
    #[test]
    fn only_the_box_on_the_open_sheet_takes_the_cursor() {
        assert!(box_may_take_cursor(Some("sheet")));
        for view in [
            None,
            Some("idle"),
            Some("card"),
            Some("recording"),
            Some("hint"),
        ] {
            assert!(!box_may_take_cursor(view), "{view:?}");
        }
    }

    /// Issue 561, AC-3: the target is fixed at the first status: the box when it has the cursor
    /// on the open sheet or its microphone started the dictation, the draft's Edit form when it
    /// holds the keyboard, else the app in front.
    #[test]
    fn the_target_is_the_field_holding_the_keyboard_at_the_first_status() {
        assert_eq!(latch(Some(KIND), Target::AskBox, false), Target::AskBox);
        assert_eq!(latch(Some(KIND), Target::App, true), Target::AskBox);
        assert_eq!(
            latch(Some("card"), Target::EditForm, false),
            Target::EditForm
        );
        assert_eq!(latch(Some(KIND), Target::App, false), Target::App);
        assert_eq!(latch(Some("card"), Target::App, false), Target::App);
        // A box cursor without the sheet on screen is stale: the app in front.
        assert_eq!(latch(None, Target::AskBox, false), Target::App);
    }

    /// Spec 1049 AC-10, #1107 (E2E run 50668125428: a dictation into the native box went to the
    /// app in front and closed the panel): the native panel's box holds the keyboard while the
    /// native panel is key, whatever the pill's panel is; the web sheet's box and the Edit form
    /// hold it while the pill's panel is key; nothing is stale when no field holds it.
    #[test]
    fn a_field_holds_the_keyboard_while_its_own_window_is_key() {
        use Target::*;
        assert!(!field_stale(AskBox, true, false, true));
        assert!(field_stale(AskBox, true, true, false));
        assert!(field_stale(AskBox, true, false, false));
        assert!(!field_stale(AskBox, false, true, false));
        assert!(field_stale(AskBox, false, false, true));
        assert!(!field_stale(EditForm, true, true, false));
        assert!(field_stale(EditForm, true, false, true));
        assert!(!field_stale(AskCard, true, true, false));
        assert!(field_stale(AskCard, true, false, true));
        assert!(!field_stale(App, true, false, false));
        assert!(!field_stale(App, false, false, false));
    }

    /// Review of PR 568, spec 1049 AC-10: a held field is checked at a dictation's start only,
    /// never at its later statuses, and not at all when no field holds the keyboard.
    #[test]
    fn a_held_field_is_checked_at_the_dictation_s_start() {
        use Target::*;
        use hyperme_core::dictation::Status;
        assert!(checks_field_at(&Status::Recording, AskBox));
        assert!(checks_field_at(&Status::Recording, EditForm));
        assert!(!checks_field_at(&Status::Recording, App));
        for later in [
            Status::Locked,
            Status::Transcribing,
            Status::Cleaning,
            Status::Idle,
        ] {
            assert!(!checks_field_at(&later, AskBox), "{later:?}");
        }
    }

    /// Issue 561, AC-2, AC-3, AC-12 (R-23): words go to the latched field while it shows, are
    /// only copied once it is gone, and words for the app in front are pasted only when no field
    /// holds the keyboard and the panel is not key, so a ⌘V never lands in HyperMe's own page;
    /// a field that took the keyboard during the dictation never gets them.
    #[test]
    fn words_go_to_the_latched_target_and_never_into_the_panel() {
        use Target::*;
        assert_eq!(words_go(AskBox, App, true, false), Words::Box);
        assert_eq!(words_go(AskBox, App, false, false), Words::Clipboard);
        assert_eq!(words_go(EditForm, EditForm, true, true), Words::Form);
        assert_eq!(words_go(EditForm, App, false, false), Words::Clipboard);
        // Spec 507 R-27a: an answer spoken into a question's field, and never into the app in front.
        assert_eq!(latch(Some("card"), AskCard, false), AskCard);
        assert_eq!(words_go(AskCard, AskCard, true, true), Words::Form);
        assert_eq!(words_go(AskCard, App, false, false), Words::Clipboard);
        // The question was answered or taken back while they were spoken; its card still shows.
        assert_eq!(words_go(AskCard, AskCard, false, true), Words::Clipboard);
        assert_eq!(words_go(App, App, false, false), Words::Paste);
        assert_eq!(words_go(App, AskBox, true, true), Words::Clipboard);
        assert_eq!(words_go(App, EditForm, true, true), Words::Clipboard);
        assert_eq!(words_go(App, App, false, true), Words::Clipboard);
    }

    /// Issue 561, AC-16: the sheet's line for a dictation not meant for the box says its
    /// message, and how it goes only when Hyper is not on screen to show it; a box dictation keeps
    /// the box's own line; the idle leaves the line as it is.
    #[test]
    fn the_sheet_line_says_what_hyper_cannot() {
        use hyperme_core::dictation::Status;
        let failed = Status::Failed {
            message: "No network".into(),
            retry: false,
        };
        assert_eq!(
            sheet_line(&Status::Recording, false, true).as_deref(),
            Some("")
        );
        assert_eq!(
            sheet_line(&Status::Recording, false, false).as_deref(),
            Some("Listening…")
        );
        assert_eq!(
            sheet_line(&Status::Transcribing, false, false).as_deref(),
            Some("Writing…")
        );
        assert_eq!(
            sheet_line(&Status::Copied { raw: false }, false, true).as_deref(),
            Some("Copied")
        );
        assert_eq!(
            sheet_line(&failed, false, true).as_deref(),
            Some("No network")
        );
        let pasted = Status::Done {
            raw: false,
            via: None,
        };
        assert_eq!(sheet_line(&pasted, false, false).as_deref(), Some(""));
        assert_eq!(sheet_line(&Status::Idle, false, true), None);
        for status in [Status::Recording, Status::Copied { raw: false }, failed] {
            assert_eq!(
                sheet_line(&status, true, true),
                ask_status(&status),
                "{status:?}"
            );
        }
    }

    /// R-16, R-23: a click on the box's microphone starts a dictation into the box on the open
    /// sheet, a second click ends any dictation into the box (the microphone's, or one held or
    /// made hands-free with the key while the box had the cursor; review of the microphone), and nothing
    /// starts over another dictation or without the sheet.
    #[test]
    fn the_microphone_starts_and_ends_a_dictation_into_the_box() {
        assert_eq!(mic_click(Some(KIND), false, false), Mic::Start);
        assert_eq!(mic_click(Some(KIND), true, true), Mic::Stop);
        // Its key-down sent, its first status not here yet: the second click still ends it.
        assert_eq!(mic_click(Some(KIND), false, true), Mic::Stop);
        // `ours` covers a dictation into the box started with the key, so the microphone that
        // shows it listening can stop it.
        // A dictation into the app in front, or still being written: the microphone waits.
        assert_eq!(mic_click(Some(KIND), true, false), Mic::Busy);
        for view in [None, Some("card"), Some("recording"), Some("idle")] {
            assert_eq!(mic_click(view, false, false), Mic::NoSheet, "{view:?}");
        }
    }

    /// R-23: a dictation the microphone started is the box's, even when the cursor left the
    /// box before its first status; its words then land in the box, or are only copied once
    /// the sheet is gone, and are never pasted into the app in front.
    #[test]
    fn a_dictation_from_the_microphone_is_never_pasted_elsewhere() {
        let latched = latch(Some(KIND), Target::App, true);
        assert_eq!(words_go(latched, Target::App, true, false), Words::Box);
        // The sheet went before the first status (review of the microphone): only copied.
        let gone = latch(None, Target::App, true);
        assert_eq!(gone, Target::AskBox);
        assert_eq!(words_go(gone, Target::App, false, false), Words::Clipboard);
    }

    /// The microphone takes the recording colour only while the box's dictation listens, and
    /// ↵ waits only while its words are written (owner, 5 December 2026, "Stop, words in box").
    #[test]
    fn the_box_phase_follows_the_dictation() {
        use hyperme_core::dictation::Status;
        let ending = Status::Ending {
            left_s: 9,
            hands_free: false,
        };
        for status in [Status::Recording, Status::Locked, ending] {
            assert_eq!(box_phase(&status), BoxPhase::Listening, "{status:?}");
        }
        for status in [
            Status::Transcribing,
            Status::Cleaning,
            Status::Pasting,
            Status::StillWorking,
            Status::Editing,
        ] {
            assert_eq!(box_phase(&status), BoxPhase::Writing, "{status:?}");
        }
        // A "Hyper, …" question or command spoken into the box is still running (review of
        // PR 551): ↵ must not send the old draft meanwhile.
        for status in [Status::Question, Status::Action] {
            assert_eq!(box_phase(&status), BoxPhase::Working, "{status:?}");
        }
        assert_eq!(ask_status(&Status::Question).as_deref(), Some(""));
        for status in [
            Status::Idle,
            Status::Cancelled,
            Status::NothingHeard,
            Status::Answered,
            Status::Acted,
            Status::Failed {
                message: "offline".to_owned(),
                retry: false,
            },
            Status::Done {
                raw: false,
                via: None,
            },
        ] {
            assert_eq!(box_phase(&status), BoxPhase::Idle, "{status:?}");
        }
        // The page reads the phase by these names (`ask-phase`).
        assert_eq!(
            serde_json::to_string(&BoxPhase::Writing).unwrap(),
            "\"writing\""
        );
        // The box's line comes from the phase.
        assert_eq!(
            ask_status(&Status::Recording).as_deref(),
            Some(BoxPhase::Listening.line())
        );
    }

    /// Review of PR 461, R-23: the box says listening through a hands-free hold and writing
    /// through cleanup; a failure stays (the `Idle` after it says nothing); a done dictation
    /// clears the line.
    #[test]
    fn the_box_keeps_a_failure_until_the_next_dictation() {
        use hyperme_core::dictation::Status;
        assert_eq!(ask_status(&Status::Locked).as_deref(), Some("Listening…"));
        assert_eq!(ask_status(&Status::Cleaning).as_deref(), Some("Writing…"));
        assert_eq!(
            ask_status(&Status::NothingHeard).as_deref(),
            Some("Nothing heard")
        );
        let failed = Status::Failed {
            message: "Speechmatics: offline".to_owned(),
            retry: true,
        };
        assert_eq!(
            ask_status(&failed).as_deref(),
            Some("Speechmatics: offline")
        );
        assert_eq!(ask_status(&Status::Idle), None);
        assert_eq!(ask_status(&Status::Cancelled).as_deref(), Some(""));
    }
}
