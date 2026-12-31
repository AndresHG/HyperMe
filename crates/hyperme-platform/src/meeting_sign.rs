//! The red sign's C functions (`MeetingSign.swift`) and how the main thread is reached for it
//! (specs/1293-meetings, R-7). What it says and where it goes are plain (`hyperme_core`).
#![allow(unsafe_code)]

use std::cell::Cell;
use std::sync::OnceLock;

use core_graphics::display::CGDisplay;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSStatusItem, NSWindowOcclusionState};
use objc2_core_foundation::{CFRunLoop, kCFRunLoopCommonModes};

/// The button's place, or [`LINE`], and the serial of the model it was drawn from.
type Callback = extern "C" fn(u8, u32);

/// The button of a click on the sign itself.
pub const LINE: u8 = 255;

unsafe extern "C" {
    fn hm_sign_create(callback: Option<Callback>) -> bool;
    fn hm_sign_draw(json: *const u8, length: isize, width: *mut f64, height: *mut f64) -> bool;
    fn hm_sign_place(x: f64, y: f64, width: f64, height: f64);
    fn hm_sign_words(text: *const u8, length: isize);
    fn hm_sign_hide();
    fn hm_sign_shows() -> bool;
}

type Sink = Box<dyn Fn(u8, u32) + Send + Sync>;
static SINK: OnceLock<Sink> = OnceLock::new();

extern "C" fn on_click(button: u8, serial: u32) {
    if let Some(sink) = SINK.get() {
        // No panic crosses into Swift.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sink(button, serial)));
    }
}

/// Runs `f` on the main thread soon, also while a menu, a save panel or a drag is open.
///
/// The three run a loop of their own inside the main one. The app's own way there
/// (`run_on_main_thread`) is an event of tao's, which may wait for them to end; and so does the main
/// dispatch queue when the menu was opened from one of its blocks, as Hyper's is. What is given to
/// the run loop in its common modes, which AppKit makes those of menus, of modal panels and of
/// drags, runs inside all three.
pub fn on_main(f: impl FnOnce() + Send + 'static) {
    let Some(main) = CFRunLoop::main() else {
        return;
    };
    let once = Cell::new(Some(f));
    let block = block2::RcBlock::new(move || {
        if let Some(f) = once.take() {
            f();
        }
    });
    // SAFETY: Core Foundation's own constant. The block is copied by the call, holds only what is
    // `Send`, and is run once, on the main thread; both functions may be called from any thread.
    unsafe { main.perform_block(kCFRunLoopCommonModes.map(|mode| &**mode), Some(&block)) };
    main.wake_up();
}

/// Whether the menu bar's icon can be seen now, by macOS's own answer: no when the user took it out
/// of the menu bar, when it has no room there, and when an app in full screen hides the bar.
pub fn icon_shows(icon: &NSStatusItem) -> bool {
    let window = MainThreadMarker::new()
        .and_then(|main| icon.button(main))
        .and_then(|button| button.window());
    icon.isVisible()
        && window.is_some_and(|window| {
            window
                .occlusionState()
                .contains(NSWindowOcclusionState::Visible)
        })
}

/// Whether the screens are asleep, so that nothing shows on any and nobody looks.
pub fn screens_asleep() -> bool {
    let asleep = |id| CGDisplay::new(id).is_asleep();
    CGDisplay::main().is_asleep()
        && CGDisplay::active_displays().is_ok_and(|all| all.into_iter().all(asleep))
}

/// The sign's window. Made on the main thread, which it never leaves.
#[derive(Debug, Clone, Copy)]
pub struct Sign {
    _main: MainThreadMarker,
}

impl Sign {
    /// Makes it, hidden. `sink` gets each click and must only queue it. Once per process.
    pub fn create(sink: Sink) -> Option<Sign> {
        let main = MainThreadMarker::new()?;
        SINK.set(sink).ok()?;
        // SAFETY: main thread; `on_click` lives as long as the process.
        unsafe { hm_sign_create(Some(on_click)) }.then_some(Sign { _main: main })
    }

    /// Draws the model, the JSON of `SignModel`, and answers with the size it needs.
    pub fn draw(&self, json: &[u8]) -> Option<(f64, f64)> {
        let (mut width, mut height) = (0.0, 0.0);
        // SAFETY: main thread; Swift copies the bytes and writes the two numbers before it returns.
        let drawn =
            unsafe { hm_sign_draw(json.as_ptr(), json.len() as isize, &mut width, &mut height) };
        drawn.then_some((width, height))
    }

    /// Shows it at this frame, in AppKit screen points (bottom-left).
    pub fn place(&self, x: f64, y: f64, width: f64, height: f64) {
        // SAFETY: main thread.
        unsafe { hm_sign_place(x, y, width, height) }
    }

    /// Changes only the live words, in the box that is drawn.
    pub fn words(&self, text: &str) {
        // SAFETY: main thread; Swift copies the bytes before it returns.
        unsafe { hm_sign_words(text.as_ptr(), text.len() as isize) }
    }

    pub fn hide(&self) {
        // SAFETY: main thread.
        unsafe { hm_sign_hide() }
    }

    /// Whether macOS says that some of it can be seen now.
    pub fn shows(&self) -> bool {
        // SAFETY: main thread.
        unsafe { hm_sign_shows() }
    }
}
