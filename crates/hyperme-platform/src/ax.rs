//! Read-only Accessibility on macOS, shared by the field watcher (spec 93) and the selection
//! probe (spec 151): an owned AX object, attribute reads, the selected range and the secure-field
//! check. Checked against the SDK's `HIServices` headers (`AXUIElement.h`, `AXAttributeConstants.h`,
//! `AXRoleConstants.h`, `AXError.h`) on 29 November 2026.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use core_foundation::base::TCFType;
use core_foundation::string::{CFString, CFStringRef};
use objc2::MainThreadMarker;
use objc2_core_foundation::{
    CFDictionary, CFNotificationCenter, CFNotificationName, CFNotificationSuspensionBehavior,
};

pub(crate) mod ffi {
    use std::ffi::c_void;

    use core_foundation::string::CFStringRef;

    pub type Element = *const c_void;

    /// `kAXValueCFRangeType`.
    pub const VALUE_CF_RANGE: u32 = 4;

    #[repr(C)]
    #[derive(Default)]
    pub struct CFRange {
        pub location: isize,
        pub length: isize,
    }

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        pub fn AXUIElementCreateSystemWide() -> Element;
        pub fn AXUIElementCreateApplication(pid: i32) -> Element;
        pub fn AXUIElementCopyAttributeValue(
            element: Element,
            attribute: CFStringRef,
            value: *mut *const c_void,
        ) -> i32;
        pub fn AXUIElementGetPid(element: Element, pid: *mut i32) -> i32;
        pub fn AXUIElementIsAttributeSettable(
            element: Element,
            attribute: CFStringRef,
            settable: *mut u8,
        ) -> i32;
        pub fn AXUIElementSetMessagingTimeout(element: Element, seconds: f32) -> i32;
        pub fn AXValueGetValue(value: *const c_void, kind: u32, out: *mut c_void) -> u8;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        pub fn CFRelease(object: *const c_void);
        pub fn CFGetTypeID(object: *const c_void) -> usize;
        pub fn CFStringGetTypeID() -> usize;
        pub fn CFHash(object: *const c_void) -> usize;
        pub fn CFBooleanGetValue(boolean: *const c_void) -> u8;
    }

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        /// True while any process has secure input on.
        pub safe fn IsSecureEventInputEnabled() -> u8;
        /// The keyboard input source in use, +1 retained; null if none.
        pub fn TISCopyCurrentKeyboardInputSource() -> *const c_void;
        /// A property of an input source, not retained.
        pub fn TISGetInputSourceProperty(source: *const c_void, key: CFStringRef) -> *const c_void;
        /// `CFBoolean`: the source can type ASCII (false while an input method composes kana
        /// or hanzi, for example).
        pub static kTISPropertyInputSourceIsASCIICapable: CFStringRef;
        /// Posted on the distributed center when the keyboard input source changes.
        pub static kTISNotifySelectedKeyboardInputSourceChanged: CFStringRef;
    }
}

/// Whether the keyboard input source in use types ASCII, remembered so that any thread can ask
/// (#480): macOS 26 asserts that the Text Input Sources calls run on the main queue, and asking
/// from a tokio worker or the card-key tap crashed the app on a bubble click.
pub(crate) struct InputSource {
    ascii: AtomicBool,
}

impl InputSource {
    pub(crate) const fn new() -> Self {
        InputSource {
            // Fail safe: not ASCII, so cards take no keys, until the main thread has looked.
            ascii: AtomicBool::new(false),
        }
    }

    pub(crate) fn ascii(&self) -> bool {
        self.ascii.load(Ordering::Relaxed)
    }

    pub(crate) fn set(&self, ascii: bool) {
        self.ascii.store(ascii, Ordering::Relaxed);
    }
}

static INPUT_SOURCE: InputSource = InputSource::new();

/// Asks Text Input Sources whether the source in use types ASCII. Not while an input method
/// such as Japanese kana or Chinese pinyin is on, whose ↵ may confirm a candidate: cards then
/// take no keys (card keys, second review of PR 334). True when it cannot be told. The marker
/// proves the caller is on the main thread, the only one TIS may run on.
fn read_ascii(_main: MainThreadMarker) -> bool {
    // SAFETY: the source is copied with a +1 count and released once below; the property is
    // read while the source is alive and is a CFBoolean per TextInputSources.h, or null.
    unsafe {
        let source = Owned(ffi::TISCopyCurrentKeyboardInputSource());
        if source.0.is_null() {
            return true;
        }
        let ascii =
            ffi::TISGetInputSourceProperty(source.0, ffi::kTISPropertyInputSourceIsASCIICapable);
        ascii.is_null() || ffi::CFBooleanGetValue(ascii) != 0
    }
}

/// How the input-source change is delivered: at once, even while HyperMe is not the active app,
/// which as a menu-bar app is nearly always. The default (coalesced, held while inactive) would
/// leave the remembered answer at ASCII after a switch to kana or pinyin, and a card could then
/// take the ↵ that confirms a candidate (review of #482).
pub(crate) const INPUT_SOURCE_DELIVERY: CFNotificationSuspensionBehavior =
    CFNotificationSuspensionBehavior::DeliverImmediately;

/// The distributed center calls this on the main thread's run loop when the input source
/// changes.
extern "C-unwind" fn input_source_changed(
    _center: *mut CFNotificationCenter,
    _observer: *mut c_void,
    _name: *const CFNotificationName,
    _object: *const c_void,
    _info: *const CFDictionary,
) {
    update(
        &INPUT_SOURCE,
        MainThreadMarker::new().map(|main| move || read_ascii(main)),
    );
}

/// What the change callback does: remembers what `read` says, or, with no reader (never
/// expected: the callback is not on the main thread), not-ASCII, so cards take no keys rather
/// than risk an input method's ↵.
fn update(source: &InputSource, read: Option<impl FnOnce() -> bool>) {
    source.set(read.is_some_and(|read| read()));
}

/// Reads the input source now and again on every change, on the main thread. Call it on the
/// main thread at launch; elsewhere it refuses and returns false. The observer lives as long as
/// the app.
pub(crate) fn watch_input_source() -> bool {
    static WATCHING: AtomicBool = AtomicBool::new(false);
    let Some(main) = MainThreadMarker::new() else {
        tracing::warn!("input source: not watched, not on the main thread");
        return false;
    };
    INPUT_SOURCE.set(read_ascii(main));
    if WATCHING.swap(true, Ordering::SeqCst) {
        return true;
    }
    let Some(center) = CFNotificationCenter::distributed_center() else {
        tracing::warn!("input source: no distributed notification center");
        return true;
    };
    // SAFETY: the name is a CFString constant HIToolbox exports, alive for the process. The
    // observer pointer only identifies this registration (a static's address); the callback
    // matches CFNotificationCallback and reads nothing through its arguments.
    unsafe {
        let name = &*ffi::kTISNotifySelectedKeyboardInputSourceChanged
            .cast::<objc2_core_foundation::CFString>();
        center.add_observer(
            std::ptr::from_ref(&INPUT_SOURCE).cast(),
            Some(input_source_changed),
            Some(name),
            std::ptr::null(),
            INPUT_SOURCE_DELIVERY,
        );
    }
    true
}

/// Whether the keyboard input source in use types ASCII, from any thread (see `InputSource`).
/// False until `watch_input_source` has run.
pub(crate) fn input_is_ascii() -> bool {
    INPUT_SOURCE.ascii()
}

/// `kAXErrorNoValue`: the attribute exists and has no value.
pub(crate) const NO_VALUE: i32 = -25212;

/// Whether secure input is on, as it is while a password field has focus.
pub(crate) fn secure_input() -> bool {
    ffi::IsSecureEventInputEnabled() != 0
}

/// An accessibility object this code owns, released once.
pub(crate) struct Owned(pub(crate) *const c_void);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: created or copied here with a +1 count, released exactly once.
            unsafe { ffi::CFRelease(self.0) };
        }
    }
}

// SAFETY: AXUIElementRef is a CFType; CF objects may be released from any thread.
unsafe impl Send for Owned {}

/// Copies one attribute of `element`: the value, or the AX error code.
pub(crate) fn attribute_or_error(element: ffi::Element, name: &'static str) -> Result<Owned, i32> {
    let name = CFString::from_static_string(name);
    let mut value: *const c_void = std::ptr::null();
    // SAFETY: the element is valid for the call; a returned value is owned by the caller.
    let error = unsafe {
        ffi::AXUIElementCopyAttributeValue(element, name.as_concrete_TypeRef(), &mut value)
    };
    match error {
        0 if !value.is_null() => Ok(Owned(value)),
        0 => Err(NO_VALUE),
        error => Err(error),
    }
}

/// Copies one attribute of `element`, or `None`.
pub(crate) fn attribute(element: ffi::Element, name: &'static str) -> Option<Owned> {
    attribute_or_error(element, name).ok()
}

/// An attribute that is a string.
pub(crate) fn string_attribute(element: ffi::Element, name: &'static str) -> Option<String> {
    let value = attribute(element, name)?;
    // SAFETY: the value is a live CF object; it is wrapped with a retain so `value` still
    // releases its own count.
    unsafe {
        if ffi::CFGetTypeID(value.0) != ffi::CFStringGetTypeID() {
            return None;
        }
        Some(CFString::wrap_under_get_rule(value.0 as CFStringRef).to_string())
    }
}

/// The selected range, in UTF-16 units: `(location, length)`.
pub(crate) fn selected_range(element: ffi::Element) -> Option<(usize, usize)> {
    let value = attribute(element, "AXSelectedTextRange")?;
    let mut range = ffi::CFRange::default();
    // SAFETY: AXValueGetValue checks the value's kind and writes a CFRange.
    let ok = unsafe {
        ffi::AXValueGetValue(
            value.0,
            ffi::VALUE_CF_RANGE,
            (&raw mut range).cast::<c_void>(),
        )
    };
    (ok != 0 && range.location >= 0 && range.length >= 0)
        .then_some((range.location as usize, range.length as usize))
}

/// Whether the element is a secure text field.
pub(crate) fn is_secure(element: ffi::Element) -> bool {
    let secure = Some("AXSecureTextField");
    string_attribute(element, "AXRole").as_deref() == secure
        || string_attribute(element, "AXSubrole").as_deref() == secure
}

/// Whether an attribute can be set; `None` when the app does not say.
pub(crate) fn settable(element: ffi::Element, name: &'static str) -> Option<bool> {
    let name = CFString::from_static_string(name);
    let mut settable = 0u8;
    // SAFETY: the element is valid for the call and `settable` is a live Boolean.
    let error = unsafe {
        ffi::AXUIElementIsAttributeSettable(element, name.as_concrete_TypeRef(), &mut settable)
    };
    (error == 0).then_some(settable != 0)
}

/// A stable hash of an element, to tell whether focus is still on it.
pub(crate) fn hash(element: ffi::Element) -> usize {
    // SAFETY: the element is a live CF object.
    unsafe { ffi::CFHash(element) }
}

/// The application element of a process, with a messaging timeout so a hung app cannot hold
/// the caller for the system's default of about 6 s. The timeout is set on this element only,
/// never on the system-wide one, which would change it for every AX call HyperMe makes.
pub(crate) fn application(pid: i32, timeout_s: f32) -> Owned {
    // SAFETY: creating an application element has no preconditions; the result is owned.
    let app = Owned(unsafe { ffi::AXUIElementCreateApplication(pid) });
    // SAFETY: the element is valid; a failure leaves the default timeout.
    unsafe { ffi::AXUIElementSetMessagingTimeout(app.0, timeout_s) };
    app
}

/// Sets a messaging timeout on one element.
pub(crate) fn set_timeout(element: ffi::Element, timeout_s: f32) {
    // SAFETY: the element is valid; a failure leaves the default timeout.
    unsafe { ffi::AXUIElementSetMessagingTimeout(element, timeout_s) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #480: the remembered value is read from any thread, and never by asking TIS there:
    /// macOS 26 asserts that TIS runs on the main queue.
    #[test]
    fn the_input_source_is_read_from_any_thread() {
        static SOURCE: InputSource = InputSource::new();
        assert!(
            !SOURCE.ascii(),
            "not ASCII (fail safe) until the main thread has looked"
        );
        SOURCE.set(true);
        assert!(std::thread::spawn(|| SOURCE.ascii()).join().unwrap());
        SOURCE.set(false);
        assert!(!std::thread::spawn(|| SOURCE.ascii()).join().unwrap());
    }

    /// #480: off the main thread (a test thread is one), watching refuses and asks TIS nothing.
    #[test]
    fn only_the_main_thread_may_watch_the_input_source() {
        assert!(!watch_input_source());
        assert!(
            std::thread::spawn(watch_input_source)
                .join()
                .is_ok_and(|ok| !ok)
        );
    }

    /// Code review of #482: a change sets the remembered answer from the reader, so a broken
    /// update path fails here; without a reader (off the main thread) it fails safe.
    #[test]
    fn a_change_updates_the_remembered_answer() {
        let source = InputSource::new();
        update(&source, Some(|| true));
        assert!(source.ascii());
        update(&source, Some(|| false));
        assert!(!source.ascii());
        source.set(true);
        update(&source, None::<fn() -> bool>);
        assert!(!source.ascii());
    }

    /// The callback itself, called off the main thread, asks TIS nothing and fails safe. (The
    /// shared answer is never set to ASCII here: another test reads it at the same time.)
    #[test]
    fn the_change_callback_off_the_main_thread_fails_safe() {
        input_source_changed(
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
        );
        assert!(!INPUT_SOURCE.ascii());
    }

    /// Review of #482: the change must arrive while HyperMe is in the background, its usual
    /// state, or a switch to an input method goes unseen until it is activated.
    #[test]
    fn the_input_source_change_is_delivered_at_once() {
        assert_eq!(
            INPUT_SOURCE_DELIVERY,
            CFNotificationSuspensionBehavior::DeliverImmediately
        );
    }
}
