//! The bubble's hover label and right-click menu (spec 391, R-3, R-5), with the 0.2 preview only
//! (R-37). The native hooks are `hyperme_platform::bubble`; this module decides what they do, so
//! the decisions are tested without a window.

use hyperme_core::config::{Hotkey, Modifier};

/// R-3: the pointer rests this long on the bubble before the label shows.
pub const HOVER_MS: u64 = 400;

/// The pill view kind of the bubble's label (the bead grown into a capsule with the label).
pub const HINT: &str = "hint";

/// R-37: with the preview off, no hooks at all, so the bubble is exactly 0.1's.
pub fn hooks_wanted(preview: bool) -> bool {
    preview
}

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

/// R-3: the label's words.
pub fn hover_label(key: &str, waiting: usize) -> String {
    if waiting > 0 {
        format!("{waiting} waiting · Click to see")
    } else {
        format!("Hold {key} to talk · Click to open")
    }
}

/// A click on the bubble, or on its label, opens what the bead's click opens (R-4's sheet comes
/// with slice 3; until then Settings, as in 0.1).
pub fn click_is_bead(kind: Option<&str>) -> bool {
    matches!(kind, Some("idle") | Some(HINT))
}

/// A press the monitor saw on the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressKind {
    Left { control: bool },
    Right,
    Other,
}

/// The hover state: which pointer entry a timer belongs to.
#[derive(Debug, Default)]
pub struct Hover {
    serial: u64,
    inside: bool,
}

impl Hover {
    /// The pointer entered the panel: returns the serial its timer must carry.
    pub fn entered(&mut self) -> u64 {
        self.serial += 1;
        self.inside = true;
        self.serial
    }

    /// The timer of `serial` ran out: show the label if the pointer is still in since that
    /// entry and the bead is at rest (R-7: never over a dictation).
    pub fn fire(&mut self, serial: u64, kind: Option<&str>) -> bool {
        self.inside && serial == self.serial && kind == Some("idle")
    }

    /// The pointer left: whether the label goes.
    pub fn exited(&mut self, kind: Option<&str>) -> bool {
        self.serial += 1;
        self.inside = false;
        kind == Some(HINT)
    }
}

/// R-5: a right-click or a Control-click on the bead, or on its label, shows the menu-bar menu;
/// the press does not reach the page.
pub fn shows_menu(press: PressKind, kind: Option<&str>) -> bool {
    let menu_press = matches!(press, PressKind::Right | PressKind::Left { control: true });
    menu_press && click_is_bead(kind)
}

/// What the bubble asks of the panel. Nothing here can activate the app or make the panel key
/// (R-2): the real one grows the bead into the label, settles it back and pops up the menu.
pub trait Effects {
    fn show_label(&self, label: &str);
    fn hide_label(&self);
    fn show_menu(&self);
}

/// One thing the bubble decided to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    ShowLabel(String),
    HideLabel,
    ShowMenu,
}

/// Hover and presses. It only decides: every method returns what to do, and [`step`] does it
/// after the lock is released, so an effect can never run while the bubble is held (review of
/// PR 405: AppKit's menu loop runs other main-thread work, such as the hover timer, inside it).
#[derive(Debug)]
pub struct Bubble {
    hover: Hover,
    label: String,
}

impl Bubble {
    pub fn new(label: String) -> Self {
        Bubble {
            hover: Hover::default(),
            label,
        }
    }

    pub fn set_label(&mut self, label: String) {
        self.label = label;
    }

    pub fn pointer_entered(&mut self) -> u64 {
        self.hover.entered()
    }

    pub fn hover_timer(&mut self, serial: u64, kind: Option<&str>) -> Option<Act> {
        self.hover
            .fire(serial, kind)
            .then(|| Act::ShowLabel(self.label.clone()))
    }

    pub fn pointer_exited(&mut self, kind: Option<&str>) -> Option<Act> {
        self.hover.exited(kind).then_some(Act::HideLabel)
    }

    /// A press on the panel; an action means the press is taken from the page.
    pub fn press(&mut self, press: PressKind, kind: Option<&str>) -> Option<Act> {
        shows_menu(press, kind).then_some(Act::ShowMenu)
    }

    /// The menu closed: if the pointer left while it was open, the label goes too.
    pub fn menu_closed(&mut self, kind: Option<&str>) -> Option<Act> {
        (!self.hover.inside && kind == Some(HINT)).then_some(Act::HideLabel)
    }
}

/// Runs `decide` under the lock, releases it, then does what was decided. Returns whether
/// anything was done (for a press: whether it is taken from the page).
pub fn step<E: Effects>(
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
        Some(Act::ShowMenu) => effects.show_menu(),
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

/// The hooks on the real panel (macOS).
#[cfg(target_os = "macos")]
pub mod mac {
    use std::cell::RefCell;
    use std::sync::Mutex;
    use std::time::Duration;

    use hyperme_platform::bubble::{Hooks, Mouse, Panel, Pointer, Press, Tracking, Verdict};
    use tauri::{AppHandle, LogicalPosition, Manager};
    use tauri_nspanel::ManagerExt;

    use super::{Bubble, Effects, HOVER_MS, PressKind, enter, hover_label, key_name, step};
    use crate::{PILL, runtime};

    /// The panel's side of the bubble: the label is a pill view, the menu the menu-bar menu.
    pub struct AppEffects(AppHandle);

    impl Effects for AppEffects {
        fn show_label(&self, label: &str) {
            runtime::show_hint(&self.0, label);
        }

        fn hide_label(&self) {
            runtime::end_hint(&self.0);
        }

        fn show_menu(&self) {
            // Not inline: on the main thread `run_on_main_thread` runs its closure at once,
            // inside the event monitor. From another thread it is queued, so the menu's own
            // loop starts after the monitor has returned.
            let app = self.0.clone();
            std::thread::spawn(move || {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || popup(&handle));
            });
        }
    }

    /// Shows the menu-bar menu beside the bubble; AppKit keeps it on screen, and its items go to
    /// the tray's own handler, as from the menu bar. Blocks until the menu closes.
    fn popup(app: &AppHandle) {
        if let Some(window) = app.get_webview_window(PILL) {
            let _ = window.popup_menu_at(&runtime::tray_menu(app), LogicalPosition::new(0.0, 0.0));
        }
        let kind = runtime::view_kind(app);
        step(&BUBBLE, &AppEffects(app.clone()), |b| b.menu_closed(kind));
    }

    static BUBBLE: Mutex<Option<Bubble>> = Mutex::new(None);

    thread_local! {
        /// The native hooks live on the main thread for the app's lifetime.
        static HOOKS: RefCell<Option<Hooks>> = const { RefCell::new(None) };
    }

    /// The label for the user's own key (R-3). The waiting count comes with the waiting sources
    /// (slice 5); until then nothing counts as waiting.
    fn label(app: &AppHandle) -> String {
        let key = runtime::config(app)
            .map(|config| key_name(&config.dictation.hotkey))
            .unwrap_or_else(|_| "Fn".to_owned());
        hover_label(&key, 0)
    }

    /// Installs the hover and right-click hooks on the pill's panel, with the 0.2 preview only
    /// (R-37). Runs on the main thread during setup. Like every preview change, turning the
    /// switch off takes effect after a restart (`hyperme_core::preview`).
    pub fn install(app: &AppHandle, preview: bool) {
        if !super::hooks_wanted(preview) {
            return;
        }
        let Ok(handle) = app.get_webview_panel(PILL) else {
            return;
        };
        // macOS tiles a resizable window dragged to a screen edge; the spike saw the panel tiled
        // to two thirds of the screen (docs/results/2026-12-02-bubble-spike.md). HyperMe sets the
        // panel's size itself, so the window server never needs to resize it.
        if let Some(window) = app.get_webview_window(PILL) {
            let _ = window.set_resizable(false);
        }
        let panel = Panel::new(handle.as_panel());
        *BUBBLE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Bubble::new(label(app)));
        let on_pointer = {
            let app = app.clone();
            move |pointer: Pointer| match pointer {
                Pointer::Entered => entered(&app),
                Pointer::Exited => {
                    let kind = runtime::view_kind(&app);
                    step(&BUBBLE, &AppEffects(app.clone()), |b| {
                        b.pointer_exited(kind)
                    });
                }
                _ => {}
            }
        };
        let on_press = {
            let app = app.clone();
            move |press: &Press| {
                let kind = runtime::view_kind(&app);
                let pressed = press_kind(press);
                if step(&BUBBLE, &AppEffects(app.clone()), |b| {
                    b.press(pressed, kind)
                }) {
                    Verdict::Take
                } else {
                    Verdict::Pass
                }
            }
        };
        let hooks = Hooks::install(&panel, Tracking::default(), on_pointer, on_press);
        HOOKS.with(|h| *h.borrow_mut() = hooks);
    }

    fn entered(app: &AppHandle) {
        let serial = enter(&BUBBLE);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(HOVER_MS)).await;
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let kind = runtime::view_kind(&handle);
                let label = label(&handle);
                step(&BUBBLE, &AppEffects(handle.clone()), |b| {
                    b.set_label(label);
                    b.hover_timer(serial, kind)
                });
            });
        });
    }

    fn press_kind(press: &Press) -> PressKind {
        match press.mouse {
            Mouse::LeftDown => PressKind::Left {
                control: press.control,
            },
            Mouse::RightDown => PressKind::Right,
            _ => PressKind::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::sync::Mutex;
    use std::time::Duration;

    #[derive(Default)]
    struct FakePanel {
        calls: RefCell<Vec<String>>,
    }

    impl Effects for FakePanel {
        fn show_label(&self, label: &str) {
            self.calls.borrow_mut().push(format!("label {label}"));
        }
        fn hide_label(&self) {
            self.calls.borrow_mut().push("hide".into());
        }
        fn show_menu(&self) {
            self.calls.borrow_mut().push("menu".into());
        }
    }

    const IDLE: Option<&str> = Some("idle");

    fn bubble() -> Mutex<Option<Bubble>> {
        Mutex::new(Some(Bubble::new(hover_label("Fn", 0))))
    }

    fn timer(b: &Mutex<Option<Bubble>>, p: &FakePanel, serial: u64, kind: Option<&str>) {
        step(b, p, |b| b.hover_timer(serial, kind));
    }

    fn exit(b: &Mutex<Option<Bubble>>, p: &FakePanel, kind: Option<&str>) {
        step(b, p, |b| b.pointer_exited(kind));
    }

    fn press(
        b: &Mutex<Option<Bubble>>,
        p: &FakePanel,
        press: PressKind,
        kind: Option<&str>,
    ) -> bool {
        step(b, p, |b| b.press(press, kind))
    }

    /// AC-1 (preview off): no hooks are installed, so no hover label and no menu.
    #[test]
    fn preview_off_installs_no_hooks() {
        assert!(!hooks_wanted(false));
        assert!(hooks_wanted(true));
    }

    /// AC-1 (preview off): a click on the bead opens Settings as in 0.1; the label is the bead too.
    #[test]
    fn a_click_on_the_bead_or_its_label_is_a_bead_click() {
        assert!(click_is_bead(IDLE));
        assert!(click_is_bead(Some(HINT)));
        assert!(!click_is_bead(Some("done")));
        assert!(!click_is_bead(None));
    }

    /// AC-1: a hover of 399 ms shows no label and one of 400 ms does (R-3).
    #[tokio::test(start_paused = true)]
    async fn the_label_shows_after_400_ms_of_hover_not_before() {
        let panel = FakePanel::default();
        let b = bubble();
        let serial = enter(&b);
        let start = tokio::time::Instant::now();
        tokio::time::sleep(Duration::from_millis(399)).await;
        assert!(panel.calls.borrow().is_empty(), "nothing at 399 ms");
        tokio::time::sleep_until(start + Duration::from_millis(HOVER_MS)).await;
        timer(&b, &panel, serial, IDLE);
        assert_eq!(
            *panel.calls.borrow(),
            ["label Hold Fn to talk · Click to open"]
        );
    }

    /// AC-1: the label goes when the pointer leaves (R-3).
    #[test]
    fn the_label_goes_when_the_pointer_leaves() {
        let panel = FakePanel::default();
        let b = bubble();
        let serial = enter(&b);
        timer(&b, &panel, serial, IDLE);
        exit(&b, &panel, Some(HINT));
        assert_eq!(
            panel.calls.borrow().last().map(String::as_str),
            Some("hide")
        );
    }

    /// R-3: a pointer that left before 400 ms, or came back, starts over; a stale timer shows
    /// nothing.
    #[test]
    fn a_timer_from_an_earlier_entry_shows_nothing() {
        let panel = FakePanel::default();
        let b = bubble();
        let first = enter(&b);
        exit(&b, &panel, IDLE);
        timer(&b, &panel, first, IDLE);
        let second = enter(&b);
        timer(&b, &panel, first, IDLE);
        assert!(panel.calls.borrow().is_empty());
        timer(&b, &panel, second, IDLE);
        assert_eq!(panel.calls.borrow().len(), 1);
    }

    /// R-7: no label over a dictation; leaving a pill (not the label) changes nothing.
    #[test]
    fn no_label_while_a_dictation_shows() {
        let panel = FakePanel::default();
        let b = bubble();
        let serial = enter(&b);
        timer(&b, &panel, serial, Some("recording"));
        exit(&b, &panel, Some("recording"));
        assert!(panel.calls.borrow().is_empty());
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

    /// AC-3 (menu half), R-5: a right-click or Control-click on the bead or its label shows the
    /// menu and is taken from the page; a plain click is left to the page.
    #[test]
    fn right_and_control_clicks_show_the_menu() {
        let panel = FakePanel::default();
        let b = bubble();
        assert!(press(&b, &panel, PressKind::Right, IDLE));
        assert!(press(
            &b,
            &panel,
            PressKind::Left { control: true },
            Some(HINT)
        ));
        assert!(!press(&b, &panel, PressKind::Left { control: false }, IDLE));
        assert!(!press(&b, &panel, PressKind::Other, IDLE));
        assert_eq!(*panel.calls.borrow(), ["menu", "menu"]);
    }

    /// R-5, R-7: over a pill or a card the right-click is the page's.
    #[test]
    fn no_menu_over_a_pill_or_card() {
        for kind in [Some("recording"), Some("working"), Some("done"), None] {
            assert!(!shows_menu(PressKind::Right, kind), "{kind:?}");
        }
    }

    /// Review of PR 405 (security, 7): the pointer left while the menu was open; the label goes
    /// when the menu closes. With the pointer still on the bubble, it stays.
    #[test]
    fn the_label_goes_when_the_menu_closes_with_the_pointer_away() {
        let panel = FakePanel::default();
        let b = bubble();
        let serial = enter(&b);
        timer(&b, &panel, serial, IDLE);
        press(&b, &panel, PressKind::Right, Some(HINT));
        step(&b, &panel, |b| b.menu_closed(Some(HINT)));
        assert_eq!(
            panel.calls.borrow().last().map(String::as_str),
            Some("menu")
        );
        exit(&b, &panel, IDLE); // the exit came while the menu held the pointer: nothing to hide
        step(&b, &panel, |b| b.menu_closed(Some(HINT)));
        assert_eq!(
            panel.calls.borrow().last().map(String::as_str),
            Some("hide")
        );
    }

    /// AC-2: hover, right-click and Control-click only ever grow the label, settle it and pop up
    /// the menu: the effects have no call that activates the app or makes the panel key, and
    /// these are all that were made (the spike measured the same on the real panel:
    /// docs/results/2026-12-02-bubble-spike.md).
    #[test]
    fn the_bubble_calls_nothing_that_takes_focus() {
        let panel = FakePanel::default();
        let b = bubble();
        let serial = enter(&b);
        timer(&b, &panel, serial, IDLE);
        press(&b, &panel, PressKind::Right, Some(HINT));
        press(&b, &panel, PressKind::Left { control: true }, Some(HINT));
        press(&b, &panel, PressKind::Left { control: false }, Some(HINT));
        exit(&b, &panel, Some(HINT));
        assert_eq!(
            *panel.calls.borrow(),
            [
                "label Hold Fn to talk · Click to open",
                "menu",
                "menu",
                "hide"
            ]
        );
    }

    /// Review of PR 405 (security, 1): an effect may run anything, including code that comes
    /// back to the bubble on the same thread (AppKit's menu loop runs the hover timer inside it).
    /// No effect may run while the bubble's lock is held, or that re-entry deadlocks the app.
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
            fn show_menu(&self) {
                self.reenter("menu");
            }
        }
        let effects = Reentrant::default();
        let shared: Shared = Arc::new(bubble());
        *effects.bubble.lock().unwrap() = Some(shared.clone());
        let serial = enter(&shared);
        step(&shared, &effects, |b| b.hover_timer(serial, IDLE));
        step(&shared, &effects, |b| b.press(PressKind::Right, Some(HINT)));
        step(&shared, &effects, |b| b.pointer_exited(Some(HINT)));
        assert_eq!(*effects.blocked.lock().unwrap(), Vec::<&str>::new());
    }
}
