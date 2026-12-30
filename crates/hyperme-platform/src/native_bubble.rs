//! The bubble behind one small trait (spec 391, design.md "Linux and Windows"): the native Swift
//! bubble on macOS ([`macos::NativeBubble`]), and the web bead the pill's page draws everywhere
//! else ([`WebBead`]). The Swift side decides nothing (R-47): it reports
//! [`Event`]s and takes the commands of [`Bubble`].

use hyperme_core::geometry::{PanelSide, Rect};
pub use hyperme_core::waiting_mark::WaitingKind;

/// What the native bubble reports (R-47). Coordinates are AppKit screen points, bottom-left
/// origin; the app converts them where `hyperme_core::geometry` needs top-left ones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Entered,
    Left,
    Click,
    /// A right-click or a Control-click, at this point.
    RightClick {
        x: f64,
        y: f64,
    },
    DragStarted,
    /// Let go with the bubble's panel at this frame `(x, y, width, height)`, on the screen with
    /// this display id (0 if none).
    DragEnded {
        frame: (f64, f64, f64, f64),
        screen: u32,
    },
    ScreensChanged,
    /// A press in another app while the sheet is open (spec 391, R-43).
    ClickedOutside,
    /// A click on the hands-free pill's ✕ (#167, spec 391 R-51): cancel, as the web pill's ✕.
    Cancel,
    /// A click on the hands-free pill's ✓: finish and paste, as the web pill's ✓.
    Finish,
}

impl Event {
    /// The event of the C callback's fields (`BubbleEventKind` in Bubble.swift); `None` for a kind
    /// this build does not know.
    pub fn from_raw(kind: u8, x: f64, y: f64, w: f64, h: f64, screen: u32) -> Option<Event> {
        Some(match kind {
            1 => Event::Entered,
            2 => Event::Left,
            3 => Event::Click,
            4 => Event::RightClick { x, y },
            5 => Event::DragStarted,
            6 => Event::DragEnded {
                frame: (x, y, w, h),
                screen,
            },
            7 => Event::ScreensChanged,
            8 => Event::ClickedOutside,
            9 => Event::Cancel,
            10 => Event::Finish,
            _ => return None,
        })
    }
}

/// The sheet's side as one byte across the C interface: 0 for none, then 1 to 6 in the order of
/// the bubble's `HyperPanel` (upLeft, above, upRight, downLeft, below, downRight).
pub fn panel_raw(side: Option<PanelSide>) -> u8 {
    side.map_or(0, PanelSide::byte)
}

/// Idle, listening or working (R-51); done briefly after a finished dictation, error after a
/// failed one (both then idle); hands-free while listening after a double press of Fn (the Locked
/// status), when Hyper's pill shows ✕ and ✓.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Activity {
    Idle = 0,
    Listening = 1,
    Working = 2,
    Done = 3,
    Error = 4,
    HandsFree = 5,
}

impl Activity {
    /// The activity of its byte, `None` for one this build does not know.
    pub fn from_raw(raw: u8) -> Option<Activity> {
        Some(match raw {
            0 => Activity::Idle,
            1 => Activity::Listening,
            2 => Activity::Working,
            3 => Activity::Done,
            4 => Activity::Error,
            5 => Activity::HandsFree,
            _ => return None,
        })
    }

    /// Whether a dictation records: held or hands-free. Only then does the voice level go.
    pub fn listens(self) -> bool {
        matches!(self, Activity::Listening | Activity::HandsFree)
    }
}

/// The commands of R-47 and nothing else: none of them can activate the app or make a panel key
/// (R-2). Implementations that draw natively run on the main thread only.
pub trait Bubble {
    /// The native Swift bubble, rather than the bead the pill's page draws.
    fn is_native(&self) -> bool;
    fn show(&self, on: bool);
    /// The cell's origin in AppKit screen points, at once or with a glide.
    fn place(&self, x: f64, y: f64, glide_ms: u32);
    /// The hover label's text; `None` hides it.
    fn set_label(&self, text: Option<&str>);
    fn set_ring(&self, on: bool, breathe: bool);
    /// What waits and is unseen, the single most urgent kind (spec 391 R-12, D-16): Hyper draws
    /// its amber mark with that kind's icon; none takes the mark away.
    fn set_waiting(&self, kind: WaitingKind);
    /// The sheet open or closed, and where it lies from the bubble (R-10), so Hyper can look at
    /// it; `None` when closed.
    fn set_sheet_open(&self, open: bool, side: Option<PanelSide>);
    /// The dictation's activity and, while it records, where the black pill goes (spec 1364): its
    /// rectangle from the cell's bottom-left corner, y up. `None` leaves the drawing to Hyper.
    fn set_activity(&self, activity: Activity, pill: Option<Rect>);
    /// The voice level while listening, 0 to 1 (the pill's own number, never audio), at most 30
    /// times a second.
    fn set_level(&self, level: f32);
    /// The seconds left before the dictation stops by itself (#1233), shown in place of the bars
    /// while it records; the next activity takes them away.
    fn set_countdown(&self, left_s: u8);
    /// Whether anybody can see Hyper (spec 1276, R-4): off, it rests.
    fn set_awake(&self, on: bool);
}

/// Today's bead, drawn by the pill's page: Linux, Windows and a Mac where the native bubble could
/// not be created. The page draws it from the pill's view, so every command here does nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct WebBead;

impl Bubble for WebBead {
    fn is_native(&self) -> bool {
        false
    }
    fn show(&self, _on: bool) {}
    fn place(&self, _x: f64, _y: f64, _glide_ms: u32) {}
    fn set_label(&self, _text: Option<&str>) {}
    fn set_ring(&self, _on: bool, _breathe: bool) {}
    fn set_waiting(&self, _kind: WaitingKind) {}
    fn set_sheet_open(&self, _open: bool, _side: Option<PanelSide>) {}
    fn set_activity(&self, _activity: Activity, _pill: Option<Rect>) {}
    fn set_level(&self, _level: f32) {}
    fn set_countdown(&self, _left_s: u8) {}
    fn set_awake(&self, _on: bool) {}
}

/// What a click on the web bead opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeadClick {
    /// Settings at General: the Mac without its native bubble, as in 0.1 (R-37).
    SettingsGeneral,
    /// The Home window: Linux and Windows, whatever the preview (R-49).
    Home,
}

/// R-37, R-49: the web bead's click, by platform.
pub fn web_bead_click(mac: bool) -> BeadClick {
    if mac {
        BeadClick::SettingsGeneral
    } else {
        BeadClick::Home
    }
}

/// Hands one event from the Swift callback to `sink`. Catches any panic, so none crosses into
/// Swift; the sink must only queue the event and return (AC-21: no lock, no effect).
pub fn deliver(sink: &(dyn Fn(Event) + Send + Sync), raw: (u8, f64, f64, f64, f64, u32)) {
    let (kind, x, y, w, h, screen) = raw;
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Some(event) = Event::from_raw(kind, x, y, w, h, screen) {
            sink(event);
        }
    }));
}

#[cfg(target_os = "macos")]
pub mod macos {
    //! The Swift bubble's C functions and their main-thread wrappers.
    #![allow(unsafe_code)]

    use std::sync::OnceLock;

    use objc2::MainThreadMarker;

    use super::{Activity, Bubble, Event, PanelSide, Rect, WaitingKind};

    type Callback = extern "C" fn(u8, f64, f64, f64, f64, u32);
    /// Pointer x, y, the panel's new origin x, y, the event's timestamp and when the panel moved.
    pub type DragProbe = extern "C" fn(f64, f64, f64, f64, f64, f64);

    unsafe extern "C" {
        fn hm_bubble_create(callback: Option<Callback>) -> bool;
        fn hm_bubble_show(on: bool);
        fn hm_bubble_place(x: f64, y: f64, glide_ms: u32);
        fn hm_bubble_set_label(bytes: *const u8, length: isize);
        fn hm_bubble_set_ring(on: bool, breathe: bool);
        fn hm_bubble_set_waiting(kind: u8);
        fn hm_bubble_set_sheet_open(open: bool, side: u8);
        fn hm_bubble_set_activity(activity: u8, x: f64, y: f64, width: f64, height: f64);
        fn hm_bubble_set_level(level: f32);
        fn hm_bubble_set_countdown(left_s: u8);
        fn hm_bubble_set_awake(on: bool);
        fn hm_bubble_set_drag_probe(probe: Option<DragProbe>);
        fn hm_bubble_focus() -> u8;
        fn hm_bubble_black_pill() -> bool;
    }

    type Sink = Box<dyn Fn(Event) + Send + Sync>;
    static SINK: OnceLock<Sink> = OnceLock::new();

    extern "C" fn on_event(kind: u8, x: f64, y: f64, w: f64, h: f64, screen: u32) {
        if let Some(sink) = SINK.get() {
            super::deliver(sink.as_ref(), (kind, x, y, w, h, screen));
        }
    }

    /// The Dock's own settings (`com.apple.dock`), for keeping an auto-hidden Dock's band clear
    /// of the bubble (spec 391, slice 6). Any thread.
    #[derive(Debug, Clone, Default, PartialEq)]
    pub struct DockPrefs {
        /// "bottom", "left" or "right"; `None` when never changed (the bottom).
        pub orientation: Option<String>,
        pub auto_hide: bool,
        /// The icons' size in points; `None` when never changed.
        pub tile: Option<f64>,
        /// Icons grow under the pointer, up to `large` points.
        pub magnification: bool,
        pub large: Option<f64>,
    }

    /// Reads the Dock's settings as they are now.
    pub fn dock_prefs() -> DockPrefs {
        use objc2_core_foundation::{
            CFBoolean, CFNumber, CFPreferencesAppSynchronize, CFPreferencesCopyAppValue, CFString,
        };
        let domain = CFString::from_static_str("com.apple.dock");
        // Another app's settings are cached in this process: read them fresh.
        CFPreferencesAppSynchronize(&domain);
        let value =
            |key: &'static str| CFPreferencesCopyAppValue(&CFString::from_static_str(key), &domain);
        DockPrefs {
            orientation: value("orientation")
                .and_then(|v| v.downcast::<CFString>().ok())
                .map(|s| s.to_string()),
            auto_hide: value("autohide")
                .and_then(|v| v.downcast::<CFBoolean>().ok())
                .is_some_and(|b| b.as_bool()),
            tile: value("tilesize")
                .and_then(|v| v.downcast::<CFNumber>().ok())
                .and_then(|n| n.as_f64()),
            magnification: value("magnification")
                .and_then(|v| v.downcast::<CFBoolean>().ok())
                .is_some_and(|b| b.as_bool()),
            large: value("largesize")
                .and_then(|v| v.downcast::<CFNumber>().ok())
                .and_then(|n| n.as_f64()),
        }
    }

    /// Whether the menu bar is set to hide (`_HIHideMenuBar` in the global settings). Any thread.
    pub fn menu_bar_hides() -> bool {
        use objc2_core_foundation::{
            CFBoolean, CFPreferencesAppSynchronize, CFPreferencesCopyAppValue, CFString,
            kCFPreferencesAnyApplication,
        };
        // SAFETY: a constant CFString exported by CoreFoundation, valid for the process.
        let any = unsafe { kCFPreferencesAnyApplication };
        CFPreferencesAppSynchronize(any);
        CFPreferencesCopyAppValue(&CFString::from_static_str("_HIHideMenuBar"), any)
            .and_then(|v| v.downcast::<CFBoolean>().ok())
            .is_some_and(|b| b.as_bool())
    }

    /// Whether a modal window (an alert, a sheet) is up in HyperMe; `false` off the main thread.
    pub fn modal_window_up() -> bool {
        let Some(main) = MainThreadMarker::new() else {
            return false;
        };
        objc2_app_kit::NSApplication::sharedApplication(main)
            .modalWindow()
            .is_some()
    }

    /// Whether the black pill draws a dictation (spec 1364, R-19); `false` is the glass one.
    pub fn black_pill() -> bool {
        // SAFETY: reads a Swift constant; any thread.
        unsafe { hm_bubble_black_pill() }
    }

    /// Who has the focus (the gate's checks, AC-23).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Focus {
        pub bubble_key: bool,
        pub app_active: bool,
        pub any_key: bool,
    }

    /// The native bubble. It holds a [`MainThreadMarker`], so it is made on the main thread and
    /// can never leave it: every command below runs there, as the Swift side requires.
    #[derive(Debug, Clone, Copy)]
    pub struct NativeBubble {
        _main: MainThreadMarker,
    }

    impl NativeBubble {
        /// Creates the hidden panel and sends its events to `sink`, which must only queue them.
        /// Only once per process, and only on the main thread: `None` otherwise.
        pub fn create(sink: Sink) -> Option<NativeBubble> {
            let main = MainThreadMarker::new()?;
            SINK.set(sink).ok()?;
            // SAFETY: on the main thread (the marker); `on_event` is a plain C function that lives
            // as long as the process.
            unsafe { hm_bubble_create(Some(on_event)) }.then_some(NativeBubble { _main: main })
        }

        /// The gate's drag probe (AC-23); `None` turns it off.
        pub fn set_drag_probe(&self, probe: Option<DragProbe>) {
            // SAFETY: main thread; `probe` is a plain C function.
            unsafe { hm_bubble_set_drag_probe(probe) }
        }

        /// AC-23's checks: the bubble's panel is key, HyperMe is active, any HyperMe window is
        /// key.
        pub fn focus(&self) -> Focus {
            // SAFETY: main thread.
            let bits = unsafe { hm_bubble_focus() };
            Focus {
                bubble_key: bits & 1 != 0,
                app_active: bits & 2 != 0,
                any_key: bits & 4 != 0,
            }
        }
    }

    impl Bubble for NativeBubble {
        fn is_native(&self) -> bool {
            true
        }
        fn show(&self, on: bool) {
            // SAFETY: main thread (see `create`).
            unsafe { hm_bubble_show(on) }
        }
        fn place(&self, x: f64, y: f64, glide_ms: u32) {
            // SAFETY: main thread.
            unsafe { hm_bubble_place(x, y, glide_ms) }
        }
        fn set_label(&self, text: Option<&str>) {
            // SAFETY: main thread; Swift copies the bytes before it returns.
            match text {
                Some(text) => unsafe { hm_bubble_set_label(text.as_ptr(), text.len() as isize) },
                None => unsafe { hm_bubble_set_label(std::ptr::null(), 0) },
            }
        }
        fn set_ring(&self, on: bool, breathe: bool) {
            // SAFETY: main thread.
            unsafe { hm_bubble_set_ring(on, breathe) }
        }
        fn set_waiting(&self, kind: WaitingKind) {
            // SAFETY: main thread.
            unsafe { hm_bubble_set_waiting(kind.raw()) }
        }
        fn set_sheet_open(&self, open: bool, side: Option<PanelSide>) {
            // SAFETY: main thread.
            unsafe { hm_bubble_set_sheet_open(open, super::panel_raw(side)) }
        }
        fn set_activity(&self, activity: Activity, pill: Option<Rect>) {
            // No pill is no width.
            let (x, y, w, h) = pill.map_or((0.0, 0.0, 0.0, 0.0), |p| (p.x, p.y, p.width, p.height));
            // SAFETY: main thread.
            unsafe { hm_bubble_set_activity(activity as u8, x, y, w, h) }
        }
        fn set_level(&self, level: f32) {
            // SAFETY: main thread.
            unsafe { hm_bubble_set_level(level) }
        }
        fn set_countdown(&self, left_s: u8) {
            // SAFETY: main thread.
            unsafe { hm_bubble_set_countdown(left_s) }
        }
        fn set_awake(&self, on: bool) {
            // SAFETY: main thread.
            unsafe { hm_bubble_set_awake(on) }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// AC-20, AC-21: each kind the Swift callback sends becomes its event, with its fields.
    #[test]
    fn raw_events_become_events_with_their_fields() {
        assert_eq!(
            Event::from_raw(1, 0.0, 0.0, 0.0, 0.0, 0),
            Some(Event::Entered)
        );
        assert_eq!(Event::from_raw(2, 0.0, 0.0, 0.0, 0.0, 0), Some(Event::Left));
        assert_eq!(
            Event::from_raw(3, 0.0, 0.0, 0.0, 0.0, 0),
            Some(Event::Click)
        );
        assert_eq!(
            Event::from_raw(4, 7.0, 9.0, 0.0, 0.0, 0),
            Some(Event::RightClick { x: 7.0, y: 9.0 })
        );
        assert_eq!(
            Event::from_raw(5, 0.0, 0.0, 0.0, 0.0, 0),
            Some(Event::DragStarted)
        );
        assert_eq!(
            Event::from_raw(6, 600.0, 80.0, 22.0, 22.0, 3),
            Some(Event::DragEnded {
                frame: (600.0, 80.0, 22.0, 22.0),
                screen: 3
            })
        );
        assert_eq!(
            Event::from_raw(7, 0.0, 0.0, 0.0, 0.0, 0),
            Some(Event::ScreensChanged)
        );
        // Spec 391, R-43: a click outside HyperMe while the sheet is open.
        assert_eq!(
            Event::from_raw(8, 0.0, 0.0, 0.0, 0.0, 0),
            Some(Event::ClickedOutside)
        );
        // #167, spec 391 R-51 (owner, 5 December 2026): the hands-free pill's ✕ and ✓.
        assert_eq!(
            Event::from_raw(9, 0.0, 0.0, 0.0, 0.0, 0),
            Some(Event::Cancel)
        );
        assert_eq!(
            Event::from_raw(10, 0.0, 0.0, 0.0, 0.0, 0),
            Some(Event::Finish)
        );
        assert_eq!(Event::from_raw(0, 0.0, 0.0, 0.0, 0.0, 0), None);
        assert_eq!(Event::from_raw(99, 0.0, 0.0, 0.0, 0.0, 0), None);
    }

    /// Spec 391, R-51: the activity bytes Swift reads (`BubbleActivity`), hands-free as 5; held
    /// and hands-free both listen.
    #[test]
    fn activities_cross_as_their_bytes() {
        let all = [
            Activity::Idle,
            Activity::Listening,
            Activity::Working,
            Activity::Done,
            Activity::Error,
            Activity::HandsFree,
        ];
        let bytes: Vec<u8> = all.iter().map(|a| *a as u8).collect();
        assert_eq!(bytes, [0, 1, 2, 3, 4, 5]);
        for (activity, byte) in all.iter().zip(bytes) {
            assert_eq!(Activity::from_raw(byte), Some(*activity));
        }
        assert_eq!(Activity::from_raw(6), None);
        let listening: Vec<Activity> = all.into_iter().filter(|a| a.listens()).collect();
        assert_eq!(listening, [Activity::Listening, Activity::HandsFree]);
    }

    /// Owner's rule of 4 December 2026: each side the sheet can lie on crosses the C interface as
    /// the byte Swift reads as the same `HyperPanel`; closed is 0.
    #[test]
    fn panel_sides_cross_as_their_bytes() {
        assert_eq!(panel_raw(None), 0);
        let sides = [
            PanelSide::UpLeft,
            PanelSide::Above,
            PanelSide::UpRight,
            PanelSide::DownLeft,
            PanelSide::Below,
            PanelSide::DownRight,
        ];
        let bytes: Vec<u8> = sides.iter().map(|s| panel_raw(Some(*s))).collect();
        assert_eq!(bytes, [1, 2, 3, 4, 5, 6]);
        // Spec 1049, interface.md: the quick panel reads the same byte back.
        for (side, byte) in sides.iter().zip(bytes) {
            assert_eq!(PanelSide::from_byte(byte), Some(*side));
        }
        assert_eq!(PanelSide::from_byte(0), None);
        assert_eq!(PanelSide::from_byte(7), None);
    }

    /// AC-21: a sink that panics never unwinds into Swift; an unknown kind reaches no sink.
    #[test]
    fn delivery_catches_a_panicking_sink() {
        let seen = Mutex::new(Vec::new());
        let sink = |event: Event| seen.lock().unwrap().push(event);
        deliver(&sink, (3, 0.0, 0.0, 0.0, 0.0, 0));
        deliver(&sink, (42, 0.0, 0.0, 0.0, 0.0, 0));
        assert_eq!(*seen.lock().unwrap(), vec![Event::Click]);
        let panics = |_: Event| panic!("a bug in the sink");
        deliver(&panics, (3, 0.0, 0.0, 0.0, 0.0, 0));
    }

    /// AC-22, R-37, R-49: the web bead is not native, and its click opens Settings at General on
    /// the Mac (no native bubble) and Home on Linux and Windows.
    #[test]
    fn the_web_bead_opens_settings_on_the_mac_and_home_elsewhere() {
        assert!(!WebBead.is_native());
        assert_eq!(web_bead_click(true), BeadClick::SettingsGeneral);
        assert_eq!(web_bead_click(false), BeadClick::Home);
        assert_eq!(
            web_bead_click(cfg!(target_os = "macos")),
            if cfg!(target_os = "macos") {
                BeadClick::SettingsGeneral
            } else {
                BeadClick::Home
            }
        );
    }
}
