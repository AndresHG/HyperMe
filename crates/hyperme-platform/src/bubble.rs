//! Native hooks on the pill's panel for the quick sheet (spec 391, design.md "Resizing the
//! sheet"): a local event monitor that sees presses on the panel on the real mouse-down, before
//! the web view does, and a mouse tracking loop for the sheet's grip. Plus the panel's frame and
//! its non-resizable style (the slice 1 spike saw macOS tile the resizable panel).
//!
//! Everything here runs on the main thread and never makes the panel key or activates the app
//! (R-2, R-42): no call below asks for either. The spike harness's focus probes are developer
//! builds only.
#![allow(unsafe_code)]

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSApplication, NSEvent, NSEventMask, NSEventModifierFlags, NSEventTrackingRunLoopMode,
    NSEventType, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSDate, NSPoint, NSRect, NSSize};

/// The kind of mouse event the monitor saw on the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mouse {
    LeftDown,
    LeftDragged,
    LeftUp,
    RightDown,
}

/// A mouse event on the panel, in points from its top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Press {
    pub mouse: Mouse,
    pub x: f64,
    pub y: f64,
    /// Control was held (a Control-click counts as a right-click, R-5).
    pub control: bool,
    /// Seconds since boot, AppKit's event clock.
    pub timestamp: f64,
}

/// Whether the web view still gets the event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Take,
}

/// The pill's panel (tauri-nspanel's `as_panel()` derefs to the window this takes).
#[derive(Clone)]
pub struct Panel(Retained<NSWindow>);

impl std::fmt::Debug for Panel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Panel").finish_non_exhaustive()
    }
}

impl Panel {
    pub fn new(window: &NSWindow) -> Panel {
        Panel(window.retain())
    }

    /// The frame in screen points, bottom-left origin: `(x, y, width, height)`.
    pub fn frame(&self) -> (f64, f64, f64, f64) {
        let f = self.0.frame();
        (f.origin.x, f.origin.y, f.size.width, f.size.height)
    }

    /// Sets the frame in screen points, bottom-left origin, and redraws now.
    pub fn set_frame(&self, (x, y, w, h): (f64, f64, f64, f64)) {
        self.0
            .setFrame_display(NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)), true);
    }

    /// Clears the Resizable bit and nothing else, so macOS never tiles the panel when it is
    /// dragged to a screen edge; the non-activating bit and the rest stay as they were.
    pub fn make_non_resizable(&self) {
        self.0.setStyleMask(non_resizable(self.0.styleMask()));
    }

    /// Whether the panel is the key window (the spike's focus probe).
    #[cfg(debug_assertions)]
    pub fn is_key(&self) -> bool {
        self.0.isKeyWindow()
    }
}

/// The style mask without its Resizable bit.
fn non_resizable(mask: NSWindowStyleMask) -> NSWindowStyleMask {
    mask & !NSWindowStyleMask::Resizable
}

/// A local event monitor on one panel; removed when dropped.
pub struct Monitor {
    monitor: Option<Retained<AnyObject>>,
}

impl std::fmt::Debug for Monitor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Monitor").finish_non_exhaustive()
    }
}

impl Monitor {
    /// Watches the mouse events in `wants` on the panel and nothing else: AppKit is asked only
    /// for those, so other events (a drag, a mouse-up nobody waits for) never reach `on_press`.
    /// `None` off the main thread or with nothing wanted.
    pub fn install(
        panel: &Panel,
        wants: &[Mouse],
        on_press: impl Fn(&Press) -> Verdict + 'static,
    ) -> Option<Monitor> {
        let mtm = MainThreadMarker::new()?;
        let mask = mask_for(wants);
        if mask.is_empty() {
            return None;
        }
        let panel = panel.0.clone();
        let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit hands the monitor a live event.
            let ev = unsafe { event.as_ref() };
            let Some(mouse) = mouse_of(ev.r#type()) else {
                return event.as_ptr();
            };
            // Only presses on this panel; Home and Settings keep theirs.
            if !ev.window(mtm).is_some_and(|w| w == panel) {
                return event.as_ptr();
            }
            let (x, y) = top_left(&panel, ev.locationInWindow());
            let press = Press {
                mouse,
                x,
                y,
                control: ev.modifierFlags().contains(NSEventModifierFlags::Control),
                timestamp: ev.timestamp(),
            };
            match on_press(&press) {
                Verdict::Pass => event.as_ptr(),
                Verdict::Take => std::ptr::null_mut(),
            }
        });
        // SAFETY: the block returns the event it was given or null.
        let monitor =
            unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &block) };
        Some(Monitor { monitor })
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        if let Some(monitor) = self.monitor.take() {
            // SAFETY: the object addLocalMonitor returned.
            unsafe { NSEvent::removeMonitor(&monitor) };
        }
    }
}

/// The event mask that asks AppKit for exactly these mouse events.
fn mask_for(wants: &[Mouse]) -> NSEventMask {
    wants.iter().fold(NSEventMask::empty(), |mask, mouse| {
        mask | match mouse {
            Mouse::LeftDown => NSEventMask::LeftMouseDown,
            Mouse::LeftDragged => NSEventMask::LeftMouseDragged,
            Mouse::LeftUp => NSEventMask::LeftMouseUp,
            Mouse::RightDown => NSEventMask::RightMouseDown,
        }
    })
}

fn mouse_of(kind: NSEventType) -> Option<Mouse> {
    match kind {
        NSEventType::LeftMouseDown => Some(Mouse::LeftDown),
        NSEventType::LeftMouseDragged => Some(Mouse::LeftDragged),
        NSEventType::LeftMouseUp => Some(Mouse::LeftUp),
        NSEventType::RightMouseDown => Some(Mouse::RightDown),
        _ => None,
    }
}

/// A point in window coordinates (AppKit's bottom-left origin) from the content's top-left.
fn top_left(window: &NSWindow, point: NSPoint) -> (f64, f64) {
    let height = window
        .contentView()
        .map_or(window.frame().size.height, |v| v.bounds().size.height);
    (point.x, height - point.y)
}

/// One step of a resize loop: the pointer in screen points (bottom-left origin) and the event's
/// time on AppKit's clock.
#[derive(Debug, Clone, Copy)]
pub struct Step {
    pub x: f64,
    pub y: f64,
    pub timestamp: f64,
}

/// Runs a mouse tracking loop until the left button comes up, calling `step` for each drag
/// event. Returns at once when the button is already up (a quick press and release). The
/// mouse-up is consumed here; the caller tells the page the press ended.
pub fn track_until_up(mut step: impl FnMut(Step)) -> usize {
    let Some(mtm) = MainThreadMarker::new() else {
        return 0;
    };
    let app = NSApplication::sharedApplication(mtm);
    let mut steps = 0;
    if NSEvent::pressedMouseButtons() & 1 == 0 {
        return 0;
    }
    let mask = NSEventMask::LeftMouseDragged | NSEventMask::LeftMouseUp;
    let until = NSDate::distantFuture();
    loop {
        // SAFETY: AppKit's own run loop mode constant.
        let mode = unsafe { NSEventTrackingRunLoopMode };
        let Some(event) =
            app.nextEventMatchingMask_untilDate_inMode_dequeue(mask, Some(&until), mode, true)
        else {
            break;
        };
        if event.r#type() == NSEventType::LeftMouseUp {
            break;
        }
        let p = NSEvent::mouseLocation();
        step(Step {
            x: p.x,
            y: p.y,
            timestamp: event.timestamp(),
        });
        steps += 1;
    }
    steps
}

/// The pointer in screen points, bottom-left origin.
pub fn mouse_location() -> (f64, f64) {
    let p = NSEvent::mouseLocation();
    (p.x, p.y)
}

/// The spike harness's probes (developer builds only): AppKit's clock, who is frontmost, and a
/// watch on every change of focus.
#[cfg(debug_assertions)]
pub mod probe {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
    use objc2_app_kit::{
        NSApplication, NSApplicationDidBecomeActiveNotification,
        NSMenuDidBeginTrackingNotification, NSMenuDidEndTrackingNotification,
        NSWindowDidBecomeKeyNotification, NSWorkspace,
        NSWorkspaceDidActivateApplicationNotification,
    };
    use objc2_foundation::{
        NSNotification, NSNotificationCenter, NSNotificationName, NSOperationQueue,
    };

    use super::Panel;

    /// AppKit's event clock now (seconds since boot), to compare with event timestamps.
    pub fn uptime() -> f64 {
        objc2_foundation::NSProcessInfo::processInfo().systemUptime()
    }

    /// Whether HyperMe is the active app.
    pub fn app_is_active() -> bool {
        MainThreadMarker::new().is_some_and(|mtm| NSApplication::sharedApplication(mtm).isActive())
    }

    /// The frontmost app's bundle identifier.
    pub fn frontmost() -> String {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .and_then(|app| app.bundleIdentifier())
            .map_or_else(String::new, |id| id.to_string())
    }

    /// A change of focus.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Focus {
        /// An app came to the front; its bundle identifier.
        AppActivated(String),
        /// HyperMe became the active app.
        HyperMeActive,
        /// The panel became the key window.
        PanelKey,
        /// A menu of HyperMe's opened or closed.
        MenuOpened,
        MenuClosed,
    }

    /// What `addObserverForName:...` returns, needed to remove the observer.
    type Token = Retained<ProtocolObject<dyn NSObjectProtocol>>;

    /// Watches every change of focus; removed when dropped.
    pub struct FocusWatch {
        tokens: Vec<(Retained<NSNotificationCenter>, Token)>,
    }

    impl std::fmt::Debug for FocusWatch {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("FocusWatch").finish_non_exhaustive()
        }
    }

    impl FocusWatch {
        pub fn start(panel: &Panel, on_focus: impl Fn(Focus) + 'static) -> FocusWatch {
            let on_focus = std::rc::Rc::new(on_focus);
            let mut watch = FocusWatch { tokens: Vec::new() };
            let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
            let local = NSNotificationCenter::defaultCenter();
            // SAFETY: AppKit's constant strings.
            let (activated, active, key, menu_open, menu_closed) = unsafe {
                (
                    NSWorkspaceDidActivateApplicationNotification,
                    NSApplicationDidBecomeActiveNotification,
                    NSWindowDidBecomeKeyNotification,
                    NSMenuDidBeginTrackingNotification,
                    NSMenuDidEndTrackingNotification,
                )
            };
            let f = on_focus.clone();
            watch.observe(&local, menu_open, None, move |_| f(Focus::MenuOpened));
            let f = on_focus.clone();
            watch.observe(&local, menu_closed, None, move |_| f(Focus::MenuClosed));
            let f = on_focus.clone();
            watch.observe(&workspace, activated, None, move |_| {
                f(Focus::AppActivated(frontmost()))
            });
            let f = on_focus.clone();
            watch.observe(&local, active, None, move |_| f(Focus::HyperMeActive));
            let object: &AnyObject = &panel.0;
            watch.observe(&local, key, Some(object), move |_| {
                on_focus(Focus::PanelKey)
            });
            watch
        }

        fn observe(
            &mut self,
            center: &Retained<NSNotificationCenter>,
            name: &NSNotificationName,
            object: Option<&AnyObject>,
            f: impl Fn(&NSNotification) + 'static,
        ) {
            let block = RcBlock::new(move |note: NonNull<NSNotification>| {
                // SAFETY: a live notification.
                f(unsafe { note.as_ref() });
            });
            let queue = NSOperationQueue::mainQueue();
            // SAFETY: the main queue runs the block on the main thread, where the callbacks live.
            let token = unsafe {
                center.addObserverForName_object_queue_usingBlock(
                    Some(name),
                    object,
                    Some(&queue),
                    &block,
                )
            };
            self.tokens.push((center.clone(), token));
        }
    }

    impl Drop for FocusWatch {
        fn drop(&mut self) {
            for (center, token) in self.tokens.drain(..) {
                // SAFETY: the token addObserverForName returned for this center.
                unsafe { center.removeObserver(token.as_ref()) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review of PR 405 (code, 2): making the panel non-resizable clears Resizable and keeps
    /// every other bit, above all the one that keeps it from activating the app (R-2).
    #[test]
    fn non_resizable_clears_only_the_resizable_bit() {
        let pill = NSWindowStyleMask::Borderless
            | NSWindowStyleMask::NonactivatingPanel
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        assert_eq!(
            non_resizable(pill),
            NSWindowStyleMask::NonactivatingPanel | NSWindowStyleMask::FullSizeContentView
        );
        let fixed = NSWindowStyleMask::NonactivatingPanel;
        assert_eq!(non_resizable(fixed), fixed);
    }

    /// Review of PR 405 (code, 3): the monitor asks AppKit only for what the caller wants, so a
    /// drag or a mouse-up nobody waits for never runs the caller's code.
    #[test]
    fn the_monitor_asks_only_for_the_wanted_events() {
        assert_eq!(mask_for(&[Mouse::LeftDown]), NSEventMask::LeftMouseDown);
        assert_eq!(
            mask_for(&[Mouse::LeftDown, Mouse::RightDown]),
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown
        );
        let grip = mask_for(&[Mouse::LeftDown]);
        assert!(!grip.contains(NSEventMask::LeftMouseDragged));
        assert!(!grip.contains(NSEventMask::LeftMouseUp));
        assert!(mask_for(&[]).is_empty());
    }
}
