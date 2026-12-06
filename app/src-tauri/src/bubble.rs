//! The native bubble's hover label and right-click menu (spec 391, R-3, R-5, slice 1b). This
//! module decides what hover, the hover timer and a right-click do, so the decisions are
//! tested without a window; the effects run after the lock is released (review of PR 405).

use hyperme_core::config::{Config, Hotkey, Modifier};

/// R-3: the pointer rests this long on the bubble before the label shows.
pub const HOVER_MS: u64 = 400;

/// The user's dictation key as the label names it.
pub fn key_name(hotkey: &Hotkey) -> String {
    match hotkey {
        Hotkey::Fn => "Fn".to_owned(),
        Hotkey::RightOption => "Right Option".to_owned(),
        Hotkey::Chord { modifiers, key } => {
            // Apple's order: Control, Option, Shift, Command (then Fn).
            let order = [
                (Modifier::Ctrl, "⌃"),
                (Modifier::Option, "⌥"),
                (Modifier::Shift, "⇧"),
                (Modifier::Cmd, "⌘"),
                (Modifier::Fn, "Fn "),
            ];
            let mut name: String = order
                .iter()
                .filter(|(m, _)| modifiers.contains(m))
                .map(|(_, s)| *s)
                .collect();
            let mut chars = key.chars();
            if let Some(first) = chars.next() {
                name.extend(first.to_uppercase());
                name.push_str(chars.as_str());
            }
            name
        }
    }
}

/// The dictation key of `config` as [`key_name`] names it; Fn, the default, when the config
/// does not load. The bubble's label and Home's hints use it (issue 516).
pub fn dictation_key(config: Option<&Config>) -> String {
    config.map_or_else(|| "Fn".to_owned(), |c| key_name(&c.dictation.hotkey))
}

/// R-3: the label's words.
pub fn hover_label(key: &str, waiting: usize) -> String {
    if waiting > 0 {
        format!("{waiting} waiting · Click to see")
    } else {
        format!("Hold {key} to talk · Click to open")
    }
}

/// With the bead the pill's page draws (no native bubble), a click on it opens Settings at
/// General.
pub fn click_is_bead(kind: Option<&str>) -> bool {
    kind == Some("idle")
}

/// What the pill's panel holds when the bubble is asked to do something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    /// A dictation records or works (R-7): hover and right-click do nothing.
    pub busy: bool,
    /// Nothing is on the pill's panel: no sheet, pill or card beside the bubble, which the
    /// label would cover.
    pub at_rest: bool,
}

/// What the bubble asks of the native side and the app. Nothing here can activate the app or
/// make a panel key (R-2): the label is drawn by the native bubble, and the menu pops up without
/// activating the app.
pub trait Effects {
    fn show_label(&self, label: &str);
    fn hide_label(&self);
    /// The menu-bar menu, at this point in AppKit screen points (R-5).
    fn show_menu(&self, at: (f64, f64));
}

/// One thing the bubble decided to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    ShowLabel(String),
    HideLabel,
    /// The menu at this point; with `true`, the label goes first (it would sit under the menu).
    ShowMenu((f64, f64), bool),
}

/// Hover and right-clicks. It only decides: every method returns what to do, and [`step`] does
/// it after the lock is released, so an effect can never run while the bubble is held (review
/// of PR 405: AppKit's menu loop runs other main-thread work inside it).
#[derive(Debug)]
pub struct Bubble {
    /// Which pointer entry a hover timer belongs to.
    serial: u64,
    inside: bool,
    /// The label is on screen.
    shown: bool,
    label: String,
}

impl Bubble {
    pub fn new(label: String) -> Self {
        Bubble {
            serial: 0,
            inside: false,
            shown: false,
            label,
        }
    }

    #[cfg_attr(
        not(target_os = "macos"),
        expect(dead_code, reason = "used by the macOS app only")
    )]
    pub fn set_label(&mut self, label: String) {
        self.label = label;
    }

    /// The label is meant to be on screen now.
    #[cfg_attr(
        not(target_os = "macos"),
        expect(dead_code, reason = "used by the macOS app only")
    )]
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// The pointer came onto the bubble: returns the serial its timer must carry.
    pub fn pointer_entered(&mut self) -> u64 {
        self.serial += 1;
        self.inside = true;
        self.serial
    }

    /// The timer of `serial` ran out: the label shows if the pointer is still on the bubble
    /// since that entry, no dictation runs (R-7) and nothing is beside the bubble.
    pub fn hover_timer(&mut self, serial: u64, now: Now) -> Option<Act> {
        let show = self.inside && serial == self.serial && !now.busy && now.at_rest;
        (show && !self.shown).then(|| {
            self.shown = true;
            Act::ShowLabel(self.label.clone())
        })
    }

    /// The pointer left: the label goes (R-3).
    pub fn pointer_exited(&mut self) -> Option<Act> {
        self.serial += 1;
        self.inside = false;
        self.dismiss()
    }

    /// Something else takes the bubble (a click, a drag, a dictation): the label goes, and a
    /// timer still running shows nothing until the pointer comes back.
    pub fn dismiss(&mut self) -> Option<Act> {
        self.serial += 1;
        std::mem::take(&mut self.shown).then_some(Act::HideLabel)
    }

    /// R-5: a right-click or a Control-click (the native bubble reports both alike) shows the
    /// menu at its point; nothing during a dictation (R-7).
    pub fn right_click(&mut self, at: (f64, f64), now: Now) -> Option<Act> {
        if now.busy {
            return None;
        }
        // The label goes while the menu is open, and a timer still running shows nothing.
        self.serial += 1;
        let hide = std::mem::take(&mut self.shown);
        Some(Act::ShowMenu(at, hide))
    }

    /// The menu closed: if the pointer left while it was open, the label goes too.
    pub fn menu_closed(&mut self) -> Option<Act> {
        if self.inside { None } else { self.dismiss() }
    }
}

/// Runs `decide` under the lock, releases it, then does what was decided. Returns whether
/// anything was done.
pub fn step<E: Effects + ?Sized>(
    bubble: &std::sync::Mutex<Option<Bubble>>,
    effects: &E,
    decide: impl FnOnce(&mut Bubble) -> Option<Act>,
) -> bool {
    let act = {
        let mut guard = bubble
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.as_mut().and_then(decide)
    };
    match &act {
        Some(Act::ShowLabel(label)) => effects.show_label(label),
        Some(Act::HideLabel) => effects.hide_label(),
        Some(Act::ShowMenu(at, hide)) => {
            if *hide {
                effects.hide_label();
            }
            effects.show_menu(*at);
        }
        None => {}
    }
    act.is_some()
}

/// The serial of a pointer entry, under the lock.
pub fn enter(bubble: &std::sync::Mutex<Option<Bubble>>) -> u64 {
    bubble
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_mut()
        .map_or(0, Bubble::pointer_entered)
}

/// Waits the hover's 400 ms (R-3), then runs `then`: the label's decision. Under a paused clock
/// in the tests.
pub async fn after_hover(then: impl FnOnce()) {
    tokio::time::sleep(std::time::Duration::from_millis(HOVER_MS)).await;
    then();
}

/// The menu's position in the pill window's own top-left logical points, for a point in AppKit
/// screen points (bottom-left origin on the main screen of `main_height`) and the window's
/// top-left origin.
pub fn menu_position(point: (f64, f64), window: (f64, f64), main_height: f64) -> (f64, f64) {
    (point.0 - window.0, main_height - point.1 - window.1)
}

/// Whether the menu may still pop up when its turn on the main thread comes (issue 410): a
/// dictation that started since the right-click never gets a menu over its pill, and none pops
/// over a modal window (review of PR 456).
pub fn menu_still_wanted(now: Now, modal: bool) -> bool {
    !now.busy && !modal
}

/// The bubble's side in the app (macOS): the effects, and the entry points the native bubble's
/// events come in through.
#[cfg(target_os = "macos")]
pub mod mac {
    use std::sync::{Mutex, OnceLock};

    use hyperme_platform::bubble::Panel;
    use hyperme_platform::native_bubble::Bubble as _;
    use tauri::{AppHandle, LogicalPosition, Manager};
    use tauri_nspanel::ManagerExt;

    use super::{
        Bubble, Effects, after_hover, dictation_key, enter, hover_label, menu_position,
        menu_still_wanted, step,
    };
    use crate::{PILL, runtime};

    /// The native bubble's side: the label is its own command, the menu the menu-bar menu.
    pub struct AppEffects(pub AppHandle);

    impl Effects for AppEffects {
        fn show_label(&self, label: &str) {
            let label = label.to_owned();
            let _ = self.0.run_on_main_thread(move || {
                // Checked again on the main thread, where shows and hides run in order: a hide
                // decided after this show but sent before it has already run, so this one must
                // not bring the label back (review of PR 456).
                let still = BUBBLE
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .as_ref()
                    .is_some_and(Bubble::shown);
                if still {
                    crate::native_bubble::mac::with_native(|b| b.set_label(Some(&label)));
                }
            });
        }

        fn hide_label(&self) {
            let _ = self.0.run_on_main_thread(|| {
                crate::native_bubble::mac::with_native(|b| b.set_label(None));
            });
        }

        fn show_menu(&self, at: (f64, f64)) {
            queue_menu(&self.0, Some(at), |app| {
                step(&BUBBLE, &AppEffects(app.clone()), Bubble::menu_closed);
            });
        }
    }

    /// Shows the menu-bar menu without activating the app; its items go to the tray's own
    /// handler, as from the menu bar. `at` is the point in AppKit screen points (the window's
    /// origin when `None`, the spike's use). `closed` runs on the main thread once the menu has
    /// closed.
    ///
    /// Popped from a block on the main dispatch queue (issue 410), never inside tao's event
    /// callback: there the menu's own loop would hold up every other main-thread task (the
    /// recording pill among them) until it closed, and with whatever that handler holds still
    /// held. The view is checked again right before the menu pops. No lock is held while it runs.
    /// While the menu is open, other blocks on the main queue wait (Hyper's timed movements);
    /// tao's own tasks still run (review of PR 456).
    pub fn queue_menu(
        app: &AppHandle,
        at: Option<(f64, f64)>,
        closed: impl FnOnce(&AppHandle) + Send + 'static,
    ) {
        let app = app.clone();
        dispatch2::DispatchQueue::main().exec_async(move || {
            let modal = hyperme_platform::native_bubble::macos::modal_window_up();
            if !menu_still_wanted(runtime::bubble_now(&app), modal) {
                closed(&app);
                return;
            }
            if let Some(window) = app.get_webview_window(PILL) {
                // The reported point, or none at all if it cannot be placed in the window (a
                // menu at the window's corner would open away from the bubble).
                let position = match at {
                    Some(point) => relative_to(&window, point),
                    None => Some(LogicalPosition::new(0.0, 0.0)),
                };
                if let Some(position) = position {
                    let menu = runtime::tray_menu(&app);
                    // Blocks until the menu closes (muda's popUpMenuPositioningItem).
                    let _ = window.popup_menu_at(&menu, position);
                }
            }
            closed(&app);
        });
    }

    /// An AppKit screen point as a position in `window`'s own top-left logical points, which is
    /// what the menu is popped at.
    fn relative_to(
        window: &tauri::WebviewWindow,
        point: (f64, f64),
    ) -> Option<LogicalPosition<f64>> {
        let scale = window.scale_factor().ok()?;
        let origin = window.outer_position().ok()?.to_logical::<f64>(scale);
        let main_height = crate::native_bubble::mac::main_height(window.app_handle())?;
        let (x, y) = menu_position(point, (origin.x, origin.y), main_height);
        Some(LogicalPosition::new(x, y))
    }

    static BUBBLE: Mutex<Option<Bubble>> = Mutex::new(None);
    /// The app, for [`dismiss_any`], which the runtime calls where it has no handle.
    static APP: OnceLock<AppHandle> = OnceLock::new();

    /// The label for the user's own key (R-3). The waiting count comes with the waiting sources
    /// (slice 5); until then nothing counts as waiting.
    fn label(app: &AppHandle) -> String {
        hover_label(&dictation_key(runtime::config(app).ok().as_deref()), 0)
    }

    /// The pill's panel made non-resizable and the bubble's decisions ready for the native
    /// bubble's events. Runs on the main thread during setup.
    pub fn install(app: &AppHandle) {
        // macOS tiles a resizable window dragged to a screen edge; the spike saw the panel tiled
        // to two thirds of the screen (docs/results/2026-12-02-bubble-spike.md). HyperMe sets the
        // panel's size itself, so the window server never needs to resize it.
        if let Ok(handle) = app.get_webview_panel(PILL) {
            Panel::new(handle.as_panel()).make_non_resizable();
        }
        *BUBBLE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Bubble::new(label(app)));
        let _ = APP.set(app.clone());
    }

    /// The pointer came onto the bubble: the label shows after [`HOVER_MS`] if it stays (R-3).
    pub fn pointer_entered(app: &AppHandle) {
        let serial = enter(&BUBBLE);
        let app = app.clone();
        tauri::async_runtime::spawn(after_hover(move || {
            let now = runtime::bubble_now(&app);
            let label = label(&app);
            step(&BUBBLE, &AppEffects(app.clone()), |b| {
                b.set_label(label);
                b.hover_timer(serial, now)
            });
        }));
    }

    /// The pointer left the bubble: the label goes.
    pub fn pointer_exited(app: &AppHandle) {
        step(&BUBBLE, &AppEffects(app.clone()), Bubble::pointer_exited);
    }

    /// A click, a drag or a dictation took the bubble: the label goes.
    pub fn dismiss(app: &AppHandle) {
        step(&BUBBLE, &AppEffects(app.clone()), Bubble::dismiss);
    }

    /// A view opened on the pill's panel (a pill, a card, the sheet): the label goes. Nothing
    /// before [`install`]. The runtime calls this under its own lock, so the
    /// dismiss runs later on a task, never under that lock (issue 410; review of PR 456).
    pub fn dismiss_any() {
        if let Some(app) = APP.get() {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { dismiss(&app) });
        }
    }

    /// A right-click or Control-click at `at` (AppKit screen points): the menu (R-5).
    pub fn right_clicked(app: &AppHandle, at: (f64, f64)) {
        let now = runtime::bubble_now(app);
        step(&BUBBLE, &AppEffects(app.clone()), |b| {
            b.right_click(at, now)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::Mutex;
    use std::time::Duration;

    #[derive(Default)]
    struct FakeBubble {
        calls: RefCell<Vec<String>>,
    }

    impl Effects for FakeBubble {
        fn show_label(&self, label: &str) {
            self.calls.borrow_mut().push(format!("label {label}"));
        }
        fn hide_label(&self) {
            self.calls.borrow_mut().push("hide".into());
        }
        fn show_menu(&self, at: (f64, f64)) {
            self.calls
                .borrow_mut()
                .push(format!("menu {} {}", at.0, at.1));
        }
    }

    const REST: Now = Now {
        busy: false,
        at_rest: true,
    };
    const BUSY: Now = Now {
        busy: true,
        at_rest: false,
    };
    const SHEET: Now = Now {
        busy: false,
        at_rest: false,
    };

    fn bubble() -> Mutex<Option<Bubble>> {
        Mutex::new(Some(Bubble::new(hover_label("Fn", 0))))
    }

    fn timer(b: &Mutex<Option<Bubble>>, f: &FakeBubble, serial: u64, now: Now) {
        step(b, f, |b| b.hover_timer(serial, now));
    }

    fn exit(b: &Mutex<Option<Bubble>>, f: &FakeBubble) {
        step(b, f, Bubble::pointer_exited);
    }

    fn calls(f: &FakeBubble) -> Vec<String> {
        f.calls.borrow().clone()
    }

    /// AC-1 (no native bubble): a click on the bead opens Settings; nothing else is the bead.
    #[test]
    fn a_click_on_the_bead_is_a_bead_click() {
        assert!(click_is_bead(Some("idle")));
        assert!(!click_is_bead(Some("done")));
        assert!(!click_is_bead(Some("hint")));
        assert!(!click_is_bead(None));
    }

    /// AC-1: a hover of 399 ms shows no label and one of 400 ms does (R-3): the wait the app
    /// runs (`after_hover`), under a paused clock, then the decision.
    #[tokio::test(start_paused = true)]
    async fn the_label_shows_after_400_ms_of_hover_not_before() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        let b = Arc::new(bubble());
        let serial = enter(&b);
        let shown = Arc::new(AtomicBool::new(false));
        let task = {
            let (b, shown) = (b.clone(), shown.clone());
            tokio::spawn(after_hover(move || {
                let fake = FakeBubble::default();
                timer(&b, &fake, serial, REST);
                let want = ["label Hold Fn to talk · Click to open"];
                shown.store(calls(&fake) == want, Ordering::SeqCst);
            }))
        };
        tokio::time::sleep(Duration::from_millis(399)).await;
        tokio::task::yield_now().await;
        assert!(!shown.load(Ordering::SeqCst), "nothing at 399 ms");
        tokio::time::sleep(Duration::from_millis(1)).await;
        task.await.unwrap();
        assert!(shown.load(Ordering::SeqCst), "the label at 400 ms");
    }

    /// The menu opens at the reported point: an AppKit point (bottom-left on a 982 pt main
    /// screen) in the pill window's own top-left points.
    #[test]
    fn the_menu_point_is_converted_into_the_window() {
        assert_eq!(
            menu_position((756.0, 80.0), (696.0, 826.0), 982.0),
            (60.0, 76.0)
        );
        // A window on a screen to the right, above the main screen's top.
        assert_eq!(
            menu_position((2000.0, 1100.0), (1900.0, -200.0), 982.0),
            (100.0, 82.0)
        );
    }

    /// AC-1: the label goes when the pointer leaves (R-3), once.
    #[test]
    fn the_label_goes_when_the_pointer_leaves() {
        let fake = FakeBubble::default();
        let b = bubble();
        let serial = enter(&b);
        timer(&b, &fake, serial, REST);
        exit(&b, &fake);
        exit(&b, &fake);
        assert_eq!(
            calls(&fake),
            ["label Hold Fn to talk · Click to open", "hide"]
        );
    }

    /// R-3: a pointer that left before 400 ms, or came back, starts over; a stale timer shows
    /// nothing, and a leave with no label sends nothing.
    #[test]
    fn a_timer_from_an_earlier_entry_shows_nothing() {
        let fake = FakeBubble::default();
        let b = bubble();
        let first = enter(&b);
        exit(&b, &fake);
        timer(&b, &fake, first, REST);
        let second = enter(&b);
        timer(&b, &fake, first, REST);
        assert!(calls(&fake).is_empty());
        timer(&b, &fake, second, REST);
        assert_eq!(calls(&fake).len(), 1);
    }

    /// R-7: no label during a dictation; nor over the sheet, a pill or a card beside the bubble.
    #[test]
    fn no_label_while_a_dictation_or_the_sheet_shows() {
        let fake = FakeBubble::default();
        let b = bubble();
        let serial = enter(&b);
        timer(&b, &fake, serial, BUSY);
        timer(&b, &fake, serial, SHEET);
        exit(&b, &fake);
        assert!(calls(&fake).is_empty());
    }

    /// A click, a drag or a dictation takes the label away, and the timer of the same hover
    /// shows nothing after it.
    #[test]
    fn a_click_drag_or_dictation_dismisses_the_label() {
        let fake = FakeBubble::default();
        let b = bubble();
        let serial = enter(&b);
        timer(&b, &fake, serial, REST);
        step(&b, &fake, Bubble::dismiss);
        timer(&b, &fake, serial, REST);
        step(&b, &fake, Bubble::dismiss);
        assert_eq!(
            calls(&fake),
            ["label Hold Fn to talk · Click to open", "hide"]
        );
    }

    /// AC-1, R-3: the label names the user's own key, and the waiting count when something waits.
    #[test]
    fn the_label_names_the_key_and_what_waits() {
        assert_eq!(hover_label("Fn", 0), "Hold Fn to talk · Click to open");
        assert_eq!(
            hover_label("Right Option", 0),
            "Hold Right Option to talk · Click to open"
        );
        assert_eq!(hover_label("Fn", 2), "2 waiting · Click to see");
        assert_eq!(hover_label("Fn", 1), "1 waiting · Click to see");
    }

    #[test]
    fn keys_are_named_as_on_the_keyboard() {
        assert_eq!(key_name(&Hotkey::Fn), "Fn");
        assert_eq!(key_name(&Hotkey::RightOption), "Right Option");
        let chord = Hotkey::Chord {
            modifiers: vec![Modifier::Ctrl, Modifier::Option],
            key: "space".into(),
        };
        assert_eq!(key_name(&chord), "⌃⌥Space");
        let letter = Hotkey::Chord {
            modifiers: vec![Modifier::Cmd, Modifier::Shift],
            key: "d".into(),
        };
        assert_eq!(key_name(&letter), "⇧⌘D");
    }

    /// Issue 516, AC-1: Home's hints name the config's dictation key as the label does, and Fn
    /// when the config does not load.
    #[test]
    fn the_dictation_key_comes_from_the_config() {
        let text = hyperme_core::config::DEFAULT_CONFIG
            .replace("hotkey = \"fn\"", "hotkey = \"right_option\"");
        let config = Config::parse(&text, std::path::Path::new("config.toml")).unwrap();
        assert_eq!(dictation_key(Some(&config)), "Right Option");
        assert_eq!(dictation_key(None), "Fn");
    }

    /// AC-21, AC-3 (menu half), R-5: a right-click (or Control-click, which the native bubble
    /// reports as one) shows the menu at the point it reports, at rest and with the sheet open.
    #[test]
    fn a_right_click_shows_the_menu_at_its_point() {
        let fake = FakeBubble::default();
        let b = bubble();
        assert!(step(&b, &fake, |b| b.right_click((700.0, 80.0), REST)));
        assert!(step(&b, &fake, |b| b.right_click((10.5, 20.0), SHEET)));
        assert_eq!(calls(&fake), ["menu 700 80", "menu 10.5 20"]);
        // With the label showing, it goes first (review of PR 456).
        let serial = enter(&b);
        timer(&b, &fake, serial, REST);
        step(&b, &fake, |b| b.right_click((5.0, 6.0), REST));
        assert_eq!(
            calls(&fake)[2..],
            ["label Hold Fn to talk · Click to open", "hide", "menu 5 6"]
        );
    }

    /// R-7, issue 410: no menu during a dictation, neither on the right-click nor when its turn
    /// on the main thread comes after a dictation started.
    #[test]
    fn no_menu_during_a_dictation() {
        let fake = FakeBubble::default();
        let b = bubble();
        assert!(!step(&b, &fake, |b| b.right_click((1.0, 2.0), BUSY)));
        assert!(calls(&fake).is_empty());
        assert!(menu_still_wanted(REST, false));
        assert!(menu_still_wanted(SHEET, false));
        assert!(!menu_still_wanted(BUSY, false));
        // Review of PR 456: never over a modal window.
        assert!(!menu_still_wanted(REST, true));
    }

    /// Review of PR 456: the label goes when the menu opens, and does not come back when it
    /// closes, whether the pointer stayed or left; a timer from before the menu shows nothing.
    #[test]
    fn the_label_goes_when_the_menu_opens() {
        let fake = FakeBubble::default();
        let b = bubble();
        let serial = enter(&b);
        timer(&b, &fake, serial, REST);
        step(&b, &fake, |b| b.right_click((1.0, 1.0), REST));
        step(&b, &fake, Bubble::menu_closed);
        timer(&b, &fake, serial, REST);
        exit(&b, &fake);
        step(&b, &fake, Bubble::menu_closed);
        assert_eq!(
            calls(&fake),
            ["label Hold Fn to talk · Click to open", "hide", "menu 1 1"]
        );
    }

    /// AC-2: hover and right-click only ever show the label, hide it and pop up the menu: the
    /// effects have no call that activates the app or makes a panel key, and these are all that
    /// were made.
    #[test]
    fn the_bubble_calls_nothing_that_takes_focus() {
        let fake = FakeBubble::default();
        let b = bubble();
        let serial = enter(&b);
        timer(&b, &fake, serial, REST);
        step(&b, &fake, |b| b.right_click((3.0, 4.0), REST));
        exit(&b, &fake);
        assert_eq!(
            calls(&fake),
            ["label Hold Fn to talk · Click to open", "hide", "menu 3 4"]
        );
    }

    /// Review of PR 405 (security, 1), issue 410: an effect may run anything, including code that
    /// comes back to the bubble on the same thread (AppKit's menu loop runs other main-thread
    /// work inside it). No effect may run while the bubble's lock is held, or that re-entry
    /// deadlocks the app.
    #[test]
    fn effects_run_after_the_lock_is_released() {
        use std::sync::Arc;
        type Shared = Arc<Mutex<Option<Bubble>>>;
        #[derive(Default)]
        struct Reentrant {
            bubble: Mutex<Option<Shared>>,
            blocked: Mutex<Vec<&'static str>>,
        }
        impl Reentrant {
            fn reenter(&self, what: &'static str) {
                let shared = self.bubble.lock().unwrap().clone().unwrap();
                if shared.try_lock().is_err() {
                    self.blocked.lock().unwrap().push(what);
                }
            }
        }
        impl Effects for Reentrant {
            fn show_label(&self, _: &str) {
                self.reenter("label");
            }
            fn hide_label(&self) {
                self.reenter("hide");
            }
            fn show_menu(&self, _: (f64, f64)) {
                self.reenter("menu");
            }
        }
        let effects = Reentrant::default();
        let shared: Shared = Arc::new(bubble());
        *effects.bubble.lock().unwrap() = Some(shared.clone());
        let serial = enter(&shared);
        assert!(step(&shared, &effects, |b| b.hover_timer(serial, REST)));
        assert!(step(&shared, &effects, Bubble::pointer_exited));
        let serial = enter(&shared);
        assert!(step(&shared, &effects, |b| b.hover_timer(serial, REST)));
        // The menu with the label up: both the hide and the menu run after the lock is released.
        assert!(step(&shared, &effects, |b| b.right_click((0.0, 0.0), REST)));
        assert_eq!(*effects.blocked.lock().unwrap(), Vec::<&str>::new());
    }
}
