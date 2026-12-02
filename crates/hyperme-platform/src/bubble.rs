//! Native hooks on the bubble's panel (spec 391, design.md "Resizing the sheet" and "Hover and
//! right-click"): a tracking area that reports the pointer entering and leaving while another app
//! is in front, and a local event monitor that sees presses on the panel on the real mouse-down,
//! before the web view does. Plus the few AppKit calls the slice 1 spike measures: a window drag
//! from a kept mouse-down, a resize tracking loop, the resize cursor, and who is frontmost.
//!
//! Everything here runs on the main thread and never makes the panel key or activates the app
//! (R-2, R-42): no call below asks for either.
#![allow(unsafe_code)]

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationDidBecomeActiveNotification, NSCursor,
    NSCursorFrameResizeDirections, NSCursorFrameResizePosition, NSEvent, NSEventMask,
    NSEventModifierFlags, NSEventTrackingRunLoopMode, NSEventType,
    NSMenuDidBeginTrackingNotification, NSMenuDidEndTrackingNotification, NSTrackingArea,
    NSTrackingAreaOptions, NSView, NSWindow, NSWindowDidBecomeKeyNotification, NSWorkspace,
    NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::{
    NSDate, NSNotification, NSNotificationCenter, NSNotificationName, NSOperationQueue, NSPoint,
    NSRect, NSSize,
};

/// What the pointer did over the panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pointer {
    Entered,
    Exited,
    /// Moved inside the panel, in points from its top-left corner.
    Moved {
        x: f64,
        y: f64,
    },
    /// AppKit asks for the cursor at this place (only with [`Tracking::cursor`]).
    CursorUpdate {
        x: f64,
        y: f64,
    },
}

/// The kind of mouse event the monitor saw on the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mouse {
    LeftDown,
    LeftDragged,
    LeftUp,
    RightDown,
}

/// A mouse event on the panel, in points from its top-left corner.
#[derive(Debug, Clone)]
pub struct Press {
    pub mouse: Mouse,
    pub x: f64,
    pub y: f64,
    /// Control was held (a Control-click counts as a right-click, R-5).
    pub control: bool,
    /// Seconds since boot, AppKit's event clock.
    pub timestamp: f64,
    event: Retained<NSEvent>,
}

/// Whether the web view still gets the event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Take,
}

/// Which pointer events the tracking area asks for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tracking {
    pub moved: bool,
    pub cursor: bool,
}

struct TrackerIvars {
    on_pointer: Box<dyn Fn(Pointer)>,
    window: Retained<NSWindow>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; the class only adds the tracking
    // owner's methods, called by AppKit on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HyperMeBubbleTracker"]
    #[ivars = TrackerIvars]
    struct Tracker;

    unsafe impl NSObjectProtocol for Tracker {}

    impl Tracker {
        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, _event: &NSEvent) {
            (self.ivars().on_pointer)(Pointer::Entered);
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            (self.ivars().on_pointer)(Pointer::Exited);
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            let (x, y) = top_left(&self.ivars().window, event.locationInWindow());
            (self.ivars().on_pointer)(Pointer::Moved { x, y });
        }

        #[unsafe(method(cursorUpdate:))]
        fn cursor_update(&self, event: &NSEvent) {
            let (x, y) = top_left(&self.ivars().window, event.locationInWindow());
            (self.ivars().on_pointer)(Pointer::CursorUpdate { x, y });
        }
    }
);

/// The bubble's panel (tauri-nspanel's `as_panel()` derefs to the window this takes).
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

    /// Whether the panel is the key window.
    pub fn is_key(&self) -> bool {
        self.0.isKeyWindow()
    }
}

/// The hooks on one panel; removed when dropped.
pub struct Hooks {
    /// The view the tracking area was added to, to remove it from that same view.
    view: Retained<NSView>,
    area: Retained<NSTrackingArea>,
    _tracker: Retained<Tracker>,
    monitor: Option<Retained<AnyObject>>,
}

impl std::fmt::Debug for Hooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hooks").finish_non_exhaustive()
    }
}

impl Hooks {
    /// Installs the tracking area and the press monitor on the panel. `None` off the main
    /// thread or without a content view.
    pub fn install(
        panel: &Panel,
        tracking: Tracking,
        on_pointer: impl Fn(Pointer) + 'static,
        on_press: impl Fn(&Press) -> Verdict + 'static,
    ) -> Option<Hooks> {
        let mtm = MainThreadMarker::new()?;
        let window = panel.0.clone();
        let view = window.contentView()?;
        let tracker = mtm.alloc::<Tracker>().set_ivars(TrackerIvars {
            on_pointer: Box::new(on_pointer),
            window: window.clone(),
        });
        // SAFETY: NSObject's init on a freshly allocated object.
        let tracker: Retained<Tracker> = unsafe { msg_send![super(tracker), init] };
        // Active always: the bubble's app is never active (R-2), and the area must still fire.
        let mut options = NSTrackingAreaOptions::ActiveAlways
            | NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::InVisibleRect;
        if tracking.moved {
            options |= NSTrackingAreaOptions::MouseMoved;
        }
        if tracking.cursor {
            options |= NSTrackingAreaOptions::CursorUpdate;
        }
        // SAFETY: the owner is an NSObject that answers the tracking messages; it lives as
        // long as the area (both are dropped with the hooks).
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                mtm.alloc::<NSTrackingArea>(),
                view.bounds(),
                options,
                Some(&tracker),
                None,
            )
        };
        view.addTrackingArea(&area);

        let panel = window.clone();
        let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit hands the monitor a live event.
            let ev = unsafe { event.as_ref() };
            let mouse = match ev.r#type() {
                NSEventType::LeftMouseDown => Mouse::LeftDown,
                NSEventType::LeftMouseDragged => Mouse::LeftDragged,
                NSEventType::LeftMouseUp => Mouse::LeftUp,
                NSEventType::RightMouseDown => Mouse::RightDown,
                _ => return event.as_ptr(),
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
                // SAFETY: a live event, retained for the drag that may follow.
                event: match unsafe { Retained::retain(event.as_ptr()) } {
                    Some(event) => event,
                    // Could not keep it: the event goes on to the page untouched.
                    None => return event.as_ptr(),
                },
            };
            match on_press(&press) {
                Verdict::Pass => event.as_ptr(),
                Verdict::Take => std::ptr::null_mut(),
            }
        });
        let mask = NSEventMask::LeftMouseDown
            | NSEventMask::LeftMouseDragged
            | NSEventMask::LeftMouseUp
            | NSEventMask::RightMouseDown;
        // SAFETY: the block returns the event it was given or null.
        let monitor =
            unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &block) };
        Some(Hooks {
            view,
            area,
            _tracker: tracker,
            monitor,
        })
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        self.view.removeTrackingArea(&self.area);
        if let Some(monitor) = self.monitor.take() {
            // SAFETY: the object addLocalMonitor returned.
            unsafe { NSEvent::removeMonitor(&monitor) };
        }
    }
}

/// A point in window coordinates (AppKit's bottom-left origin) from the content's top-left.
fn top_left(window: &NSWindow, point: NSPoint) -> (f64, f64) {
    let height = window
        .contentView()
        .map_or(window.frame().size.height, |v| v.bounds().size.height);
    (point.x, height - point.y)
}

impl Press {
    /// Hands the kept mouse-down to the window server, which moves the panel until mouse-up
    /// (AppKit's `performWindowDragWithEvent:`). Call it with the mouse-down of the press.
    pub fn start_window_drag(&self, panel: &Panel) {
        panel.0.performWindowDragWithEvent(&self.event);
    }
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

/// AppKit's event clock now (seconds since boot), to compare with event timestamps.
pub fn uptime() -> f64 {
    objc2_foundation::NSProcessInfo::processInfo().systemUptime()
}

/// The diagonal resize cursor of a top-right grip (macOS 15 and later).
fn resize_cursor() -> Retained<NSCursor> {
    NSCursor::frameResizeCursorFromPosition_inDirections(
        NSCursorFrameResizePosition::TopRight,
        NSCursorFrameResizeDirections::All,
    )
}

/// Sets the resize cursor (the spike checks whether it shows while another app is in front).
pub fn set_resize_cursor() {
    resize_cursor().set();
}

/// Sets the arrow cursor.
pub fn set_arrow_cursor() {
    NSCursor::arrowCursor().set();
}

/// Whether the cursor the window server shows now looks like the resize cursor: same hot spot
/// and image size. `None` when the system cursor cannot be read.
// Deprecated for screen capture; here it only answers which cursor shows (the spike).
#[allow(deprecated)]
pub fn system_cursor_is_resize() -> Option<bool> {
    let shown = NSCursor::currentSystemCursor()?;
    let resize = resize_cursor();
    let same_spot = shown.hotSpot() == resize.hotSpot();
    let same_size = shown.image().size() == resize.image().size();
    Some(same_spot && same_size)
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

/// Watches every change of focus: an app activated (any app), HyperMe becoming active, the
/// panel becoming key. Removed when dropped.
pub struct FocusWatch {
    tokens: Vec<(Retained<NSNotificationCenter>, Token)>,
}

/// What `addObserverForName:...` returns, needed to remove the observer.
type Token = Retained<ProtocolObject<dyn NSObjectProtocol>>;

impl std::fmt::Debug for FocusWatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FocusWatch").finish_non_exhaustive()
    }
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
    /// A menu of HyperMe's opened or closed (any menu: the bubble's is the only one in a check).
    MenuOpened,
    MenuClosed,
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
        {
            let on_focus = on_focus.clone();
            watch.observe(&local, menu_open, None, move |_| {
                on_focus(Focus::MenuOpened)
            });
        }
        {
            let on_focus = on_focus.clone();
            watch.observe(&local, menu_closed, None, move |_| {
                on_focus(Focus::MenuClosed)
            });
        }
        {
            let on_focus = on_focus.clone();
            watch.observe(&workspace, activated, None, move |_| {
                on_focus(Focus::AppActivated(frontmost()));
            });
        }
        {
            let on_focus = on_focus.clone();
            watch.observe(&local, active, None, move |_| {
                on_focus(Focus::HyperMeActive)
            });
        }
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
