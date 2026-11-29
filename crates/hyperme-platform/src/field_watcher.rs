//! The macOS field watcher (spec 93, slice D7; design.md, "The watcher on macOS"): after a
//! paste, it watches the focused element through an `AXObserver` on a thread of its own, for at
//! most 60 seconds, and follows the rules of [`hyperme_core::field_watch::FieldWatch`]. Between
//! watches there is no thread and no observer, so it costs nothing at rest (AC-16).

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use core_foundation::base::TCFType;
use core_foundation::runloop::{CFRunLoop, CFRunLoopSource, kCFRunLoopDefaultMode};
use core_foundation::string::{CFString, CFStringRef};
use hyperme_core::field_watch::{End, Field, FieldWatch};
use hyperme_core::traits::FieldWatcher;

use crate::ax::{Owned, attribute, is_secure, secure_input, selected_range, string_attribute};

#[allow(unsafe_code)]
mod ffi {
    use std::ffi::c_void;

    use core_foundation::runloop::CFRunLoopSourceRef;
    use core_foundation::string::CFStringRef;

    pub type Element = *const c_void;
    pub type Observer = *const c_void;
    pub type Callback = unsafe extern "C" fn(Observer, Element, CFStringRef, *mut c_void);

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        pub fn AXObserverCreate(pid: i32, callback: Callback, observer: *mut Observer) -> i32;
        pub fn AXObserverAddNotification(
            observer: Observer,
            element: Element,
            notification: CFStringRef,
            refcon: *mut c_void,
        ) -> i32;
        pub fn AXObserverRemoveNotification(
            observer: Observer,
            element: Element,
            notification: CFStringRef,
        ) -> i32;
        pub fn AXObserverGetRunLoopSource(observer: Observer) -> CFRunLoopSourceRef;
    }

    pub use crate::ax::ffi::*;
}

/// How long to wait for the paste to land in the field, and how often to look.
const LAND_TRIES: u32 = 6;
const LAND_EVERY: Duration = Duration::from_millis(150);

/// What the observer callback saw, on the watch's own thread.
#[derive(Default)]
struct Seen {
    changed: AtomicBool,
    focus: AtomicBool,
}

/// The running watch, for [`FieldWatcher::stop`].
struct Running {
    stop: Arc<AtomicBool>,
    /// The watch thread's run loop while it runs; `None` once it has finished.
    run_loop: Arc<Mutex<Option<CFRunLoop>>>,
}

impl Running {
    fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(run_loop) = &*self.run_loop.lock().unwrap_or_else(PoisonError::into_inner) {
            run_loop.stop();
        }
    }
}

/// Watches the field HyperMe pasted into (R-16, R-20, R-21).
#[derive(Default)]
pub struct MacFieldWatcher {
    running: Mutex<Option<Running>>,
}

impl std::fmt::Debug for MacFieldWatcher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MacFieldWatcher").finish_non_exhaustive()
    }
}

impl MacFieldWatcher {
    pub fn new() -> Self {
        Self::default()
    }
}

impl FieldWatcher for MacFieldWatcher {
    fn watch(&self, pasted: String, done: Box<dyn FnOnce(String, String) + Send>) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(before) = running.take() {
            before.stop();
        }
        let stop = Arc::new(AtomicBool::new(false));
        let run_loop = Arc::new(Mutex::new(None));
        let (thread_stop, thread_loop) = (Arc::clone(&stop), Arc::clone(&run_loop));
        let spawned = std::thread::Builder::new()
            .name("field-watch".to_owned())
            .stack_size(256 * 1024)
            .spawn(move || {
                if let Some((pasted, now)) = run(&pasted, &thread_stop, &thread_loop) {
                    done(pasted, now);
                }
            });
        if spawned.is_ok() {
            *running = Some(Running { stop, run_loop });
        }
    }

    fn stop(&self) {
        if let Some(running) = self
            .running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            running.stop();
        }
    }
}

/// The insertion point, in UTF-16 units.
fn caret(element: ffi::Element) -> Option<usize> {
    selected_range(element).map(|(location, length)| location + length)
}

/// The text of the field, or `None` while secure input is on (R-20).
fn read(element: ffi::Element) -> Option<String> {
    if secure_input() {
        return None;
    }
    string_attribute(element, "AXValue")
}

/// Records what the observer saw; runs on the watch thread, inside its run loop.
#[allow(unsafe_code)]
unsafe extern "C" fn noticed(
    _observer: ffi::Observer,
    _element: ffi::Element,
    notification: CFStringRef,
    refcon: *mut c_void,
) {
    if refcon.is_null() || notification.is_null() {
        return;
    }
    // SAFETY: `refcon` points to the `Seen` that `run` keeps alive until the observer is gone,
    // and the notification name is valid for the call.
    let (seen, name) = unsafe {
        (
            &*(refcon as *const Seen),
            CFString::wrap_under_get_rule(notification).to_string(),
        )
    };
    if name == "AXValueChanged" {
        seen.changed.store(true, Ordering::SeqCst);
    } else {
        seen.focus.store(true, Ordering::SeqCst);
    }
}

/// One watch, start to end, on the current thread. Returns the pasted text and what its
/// stretch holds at the end, when the user changed it.
fn run(
    pasted: &str,
    stop: &AtomicBool,
    run_loop: &Mutex<Option<CFRunLoop>>,
) -> Option<(String, String)> {
    // SAFETY: the system-wide element is created here and owned by `Owned`.
    #[allow(unsafe_code)]
    let system = Owned(unsafe { ffi::AXUIElementCreateSystemWide() });
    // Wait for the paste to land: the keystroke is posted before the app handles it.
    let mut found = None;
    for _ in 0..LAND_TRIES {
        std::thread::sleep(LAND_EVERY);
        if stop.load(Ordering::SeqCst) {
            return None;
        }
        let element = attribute(system.0, "AXFocusedUIElement")?;
        let field = if is_secure(element.0) || secure_input() {
            // R-20: never read a secure field or a field under secure input.
            Field {
                secure_field: true,
                ..Field::default()
            }
        } else {
            Field {
                secure_field: false,
                secure_input: secure_input(),
                value: read(element.0),
                caret_utf16: caret(element.0),
            }
        };
        if field.secure_field {
            return None;
        }
        if let Some(watch) = FieldWatch::start(pasted, field, Instant::now()) {
            found = Some((element, watch));
            break;
        }
    }
    let (element, mut watch) = found?;

    let mut pid = 0;
    let mut observer: ffi::Observer = std::ptr::null();
    // SAFETY: plain calls on a valid element; the observer is owned below.
    #[allow(unsafe_code)]
    let created = unsafe {
        ffi::AXUIElementGetPid(element.0, &mut pid) == 0
            && ffi::AXObserverCreate(pid, noticed, &mut observer) == 0
    };
    if !created || observer.is_null() {
        return None;
    }
    let observer = Owned(observer);
    // SAFETY: as above.
    #[allow(unsafe_code)]
    let app = Owned(unsafe { ffi::AXUIElementCreateApplication(pid) });
    let seen = Box::new(Seen::default());
    let refcon = (&raw const *seen).cast_mut().cast::<c_void>();
    let notes: [(ffi::Element, &'static str); 3] = [
        (element.0, "AXValueChanged"),
        (app.0, "AXFocusedUIElementChanged"),
        (app.0, "AXApplicationDeactivated"),
    ];
    let current = CFRunLoop::get_current();
    // SAFETY: the observer, elements and `seen` all outlive the registrations, which are
    // removed before any of them is dropped; the run loop source is retained by the wrapper.
    #[allow(unsafe_code)]
    let source = unsafe {
        for (on, name) in notes {
            let name = CFString::from_static_string(name);
            ffi::AXObserverAddNotification(observer.0, on, name.as_concrete_TypeRef(), refcon);
        }
        CFRunLoopSource::wrap_under_get_rule(ffi::AXObserverGetRunLoopSource(observer.0))
    };
    // SAFETY: the default mode is a static CF string.
    #[allow(unsafe_code)]
    let mode = unsafe { kCFRunLoopDefaultMode };
    current.add_source(&source, mode);
    *run_loop.lock().unwrap_or_else(PoisonError::into_inner) = Some(current.clone());

    while watch.ended().is_none() {
        if stop.load(Ordering::SeqCst) {
            watch.end(End::NextDictation, || read(element.0));
            break;
        }
        let wait = watch.next_wake().saturating_duration_since(Instant::now());
        CFRunLoop::run_in_mode(mode, wait.max(Duration::from_millis(10)), true);
        let now = Instant::now();
        if seen.focus.swap(false, Ordering::SeqCst) {
            watch.end(End::FocusChanged, || None);
            break;
        }
        if seen.changed.swap(false, Ordering::SeqCst) {
            watch.changed(now);
        }
        watch.wake(now, || read(element.0));
    }

    *run_loop.lock().unwrap_or_else(PoisonError::into_inner) = None;
    current.remove_source(&source, mode);
    // SAFETY: the registrations made above, removed with the same arguments.
    #[allow(unsafe_code)]
    unsafe {
        for (on, name) in notes {
            let name = CFString::from_static_string(name);
            ffi::AXObserverRemoveNotification(observer.0, on, name.as_concrete_TypeRef());
        }
    }
    drop(seen);
    watch.finish()
}
