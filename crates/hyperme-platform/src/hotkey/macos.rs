//! The macOS hotkey listener: a listen-only Quartz event tap on its own thread, feeding
//! [`Matcher`](super::Matcher). It needs the Input Monitoring permission; without it the tap
//! cannot be created and `start` says so.
//!
//! Listen-only means keys still reach the app in front: Esc too, and Fn, so macOS's own Globe
//! key action (emoji picker or dictation) still runs unless the user sets it to "Do Nothing".
//! A chord that must not reach it is also registered with macOS ([`HeldChord`], #1493).

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use block2::RcBlock;
use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes, kCFRunLoopDefaultMode};
use core_graphics::event::{
    CGEvent, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    CallbackResult, EventField,
};
use foreign_types::ForeignType;
use hyperme_core::config::Hotkey;
use hyperme_core::dictation::Event;
use hyperme_core::traits::{Error, ErrorKind};
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSApplication, NSApplicationDidBecomeActiveNotification,
    NSApplicationDidResignActiveNotification, NSMenuDidBeginTrackingNotification,
    NSMenuDidEndTrackingNotification, NSWindowDidBecomeKeyNotification,
    NSWindowDidResignKeyNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter};
use tokio::sync::mpsc;

use super::{HeldPress, Kind, Matcher, RawKey};

/// Whether a keyboard event tap can be created right now: the real test of Input Monitoring.
/// `CGPreflightListenEventAccess` can stay false after the user grants access until the app
/// restarts, while creating a tap already works; the walkthrough uses both.
pub fn can_listen() -> bool {
    CGEventTap::new(
        CGEventTapLocation::Session,
        CGEventTapPlacement::TailAppendEventTap,
        CGEventTapOptions::ListenOnly,
        vec![CGEventType::FlagsChanged],
        |_proxy, _type, _event| CallbackResult::Keep,
    )
    .is_ok()
}

/// Issue 692: what [`watch_for_a_key`] reports.
#[derive(Debug, Clone)]
pub struct KeyProbe {
    /// A key reached HyperMe: Input Monitoring works.
    pub seen: Arc<AtomicBool>,
    /// True from the start; false once the tap ended or could not be created.
    pub running: Arc<AtomicBool>,
}

/// Issue 692: a listen-only tap on its own thread that sets `seen` at the first key that reaches
/// HyperMe, then ends. With Input Monitoring missing a tap may still be created while no key ever
/// arrives, so a key seen here is the proof that it works. Only started while the preflight says
/// no; the hotkey's own tap is not touched. A tap that cannot be created leaves `running` down and
/// the thread ends at once; one macOS disables is turned back on.
pub fn watch_for_a_key() -> KeyProbe {
    let probe = KeyProbe {
        seen: Arc::new(AtomicBool::new(false)),
        running: Arc::new(AtomicBool::new(true)),
    };
    let (seen, running) = (probe.seen.clone(), probe.running.clone());
    let spawned = std::thread::Builder::new()
        .name("hyperme-key-probe".to_owned())
        .spawn(move || {
            let noted = seen.clone();
            let disabled = Arc::new(AtomicBool::new(false));
            let off = disabled.clone();
            let Ok(tap) = CGEventTap::new(
                CGEventTapLocation::Session,
                CGEventTapPlacement::TailAppendEventTap,
                CGEventTapOptions::ListenOnly,
                vec![
                    CGEventType::FlagsChanged,
                    CGEventType::KeyDown,
                    CGEventType::KeyUp,
                ],
                move |_proxy, event_type, _event| {
                    match event_type {
                        CGEventType::FlagsChanged | CGEventType::KeyDown | CGEventType::KeyUp => {
                            noted.store(true, Ordering::Relaxed);
                        }
                        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                            off.store(true, Ordering::Relaxed);
                        }
                        _ => {}
                    }
                    CallbackResult::Keep
                },
            ) else {
                running.store(false, Ordering::Relaxed);
                return;
            };
            let Ok(source) = tap.mach_port().create_runloop_source(0) else {
                running.store(false, Ordering::Relaxed);
                return;
            };
            // SAFETY: reading Core Foundation's run-loop mode constant, an immutable static.
            #[allow(unsafe_code)]
            let default = unsafe { kCFRunLoopDefaultMode };
            CFRunLoop::get_current().add_source(&source, default);
            tap.enable();
            while !seen.load(Ordering::Relaxed) {
                CFRunLoop::run_in_mode(default, Duration::from_secs(1), false);
                if disabled.swap(false, Ordering::Relaxed) {
                    tap.enable();
                }
            }
            running.store(false, Ordering::Relaxed);
            // The tap and its source are dropped here, which removes them.
        });
    if spawned.is_err() {
        probe.running.store(false, Ordering::Relaxed);
    }
    probe
}

/// Owns the listener thread, which runs for the life of the app.
#[derive(Debug)]
pub struct HotkeyListener {
    _thread: std::thread::JoinHandle<()>,
}

impl HotkeyListener {
    /// Starts listening for `hotkey` and Esc, sending events to `events`: only with a permit.
    pub fn start(
        _permit: &super::ListenPermit,
        hotkey: &Hotkey,
        events: mpsc::Sender<Event>,
    ) -> Result<Self, Error> {
        let matcher = Matcher::new(hotkey)?;
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("hyperme-hotkey".to_owned())
            .spawn(move || run(matcher, events, ready_tx))
            .map_err(|e| Error {
                kind: ErrorKind::Device,
                message: format!("hotkey thread: {e}"),
            })?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(HotkeyListener { _thread: thread }),
            Ok(Err(error)) => Err(error),
            Err(_) => Err(Error {
                kind: ErrorKind::Device,
                message: "the hotkey listener stopped".to_owned(),
            }),
        }
    }
}

/// The system calls of a registered hotkey. Carbon is a system framework, and this is the only
/// call in macOS that keeps one chord from the app in front without an active event tap.
#[allow(unsafe_code)]
mod carbon {
    use std::ffi::c_void;

    /// `EventHotKeyID`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct HotKeyId {
        pub signature: u32,
        pub id: u32,
    }

    /// `EventTypeSpec`.
    #[repr(C)]
    pub struct EventType {
        pub class: u32,
        pub kind: u32,
    }

    /// `kEventClassKeyboard`, `kEventHotKeyPressed`.
    pub const HOT_KEY_PRESSED: EventType = EventType {
        class: u32::from_be_bytes(*b"keyb"),
        kind: 5,
    };

    pub type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        pub fn GetApplicationEventTarget() -> *mut c_void;
        pub fn InstallEventHandler(
            target: *mut c_void,
            handler: Handler,
            count: usize,
            types: *const EventType,
            data: *mut c_void,
            out: *mut *mut c_void,
        ) -> i32;
        pub fn RegisterEventHotKey(
            keycode: u32,
            modifiers: u32,
            id: HotKeyId,
            target: *mut c_void,
            options: u32,
            out: *mut *mut c_void,
        ) -> i32;
    }
}

/// What a press of the held chord does. Set once: the registration lasts until the process ends.
static PRESSED: OnceLock<Box<dyn Fn(HeldPress) + Send + Sync>> = OnceLock::new();

/// macOS calls this on the main thread at each press of the held chord, once however long it is
/// held. The listener usually tells of the same press; [`Presses`](super::Presses) counts it once.
extern "C" fn held_chord_pressed(_: *mut c_void, _: *mut c_void, _: *mut c_void) -> i32 {
    if let Some(act) = PRESSED.get() {
        act(HeldPress {
            at: Instant::now(),
            secure: crate::ax::secure_input(),
        });
    }
    0
}

/// A chord registered with macOS so that the app in front does not receive it (#1493). It never
/// replaces [`HotkeyListener`]: a registration that is refused, or that another app's exclusive one
/// overrides, never fires. Both report, and [`Presses`](super::Presses) counts each press once.
#[derive(Debug)]
pub struct HeldChord {
    keycode: u32,
    modifiers: u32,
}

impl HeldChord {
    /// `hotkey`, ready to register, from any thread: only with a permit, and `None` where macOS
    /// cannot hold it ([`super::system_chord`]).
    pub fn new(_permit: &super::ListenPermit, hotkey: &Hotkey) -> Option<Self> {
        let (keycode, modifiers) = super::system_chord(hotkey)?;
        Some(HeldChord { keycode, modifiers })
    }

    /// Registers it, on the main thread only and once for the life of the process, shared with any
    /// other app that registers the same chord. `pressed` runs at each press, on the main thread,
    /// as soon as that thread is free.
    pub fn register(
        self,
        pressed: impl Fn(HeldPress) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        let refused = |message: String| Error {
            kind: ErrorKind::Device,
            message,
        };
        if MainThreadMarker::new().is_none() {
            return Err(refused("not on the main thread".to_owned()));
        }
        if PRESSED.set(Box::new(pressed)).is_err() {
            return Err(refused("a chord is held already".to_owned()));
        }
        let mut out = std::ptr::null_mut();
        // SAFETY: on the main thread, as Carbon's event calls ask. The handler is a plain function
        // that lives as long as the process, the event type is read during the call, and both `out`
        // pointers are valid for writing. Neither reference is released: both last with the process.
        #[allow(unsafe_code)]
        let (handler, registered) = unsafe {
            let target = carbon::GetApplicationEventTarget();
            let handler = carbon::InstallEventHandler(
                target,
                held_chord_pressed,
                1,
                &carbon::HOT_KEY_PRESSED,
                std::ptr::null_mut(),
                &mut out,
            );
            if handler != 0 {
                (handler, 0)
            } else {
                let id = carbon::HotKeyId {
                    signature: u32::from_be_bytes(*b"HYPR"),
                    id: 1,
                };
                // Options 0: shared, never exclusive, so another app's same chord still works.
                let registered = carbon::RegisterEventHotKey(
                    self.keycode,
                    self.modifiers,
                    id,
                    target,
                    0,
                    &mut out,
                );
                (0, registered)
            }
        };
        match (handler, registered) {
            (0, 0) => Ok(()),
            (0, code) => Err(refused(format!("macOS refused the chord ({code})"))),
            (code, _) => Err(refused(format!("macOS refused its handler ({code})"))),
        }
    }
}

#[allow(unsafe_code)]
unsafe extern "C" {
    fn CGEventGetTimestamp(event: *mut core_graphics::sys::CGEvent) -> u64;
}

/// When the system says `event` happened: its own stamp, in nanoseconds on `uptime_ns`'s clock,
/// which on macOS is `Instant`'s too.
fn key_time(event: &CGEvent) -> Option<Instant> {
    // SAFETY: the event is alive for the call, which only reads its stamp.
    #[allow(unsafe_code)]
    let stamp = unsafe { CGEventGetTimestamp(event.as_ptr()) };
    super::pressed_at(stamp, crate::perf_marks::uptime_ns(), Instant::now())
}

/// Tells the card keys from now on whether HyperMe has the keyboard
/// ([`crate::card_keys::keyboard_in_ours`]), for as long as the app runs. It asks for no permission.
/// Called once, on the main thread; off it nothing is known, which counts as having it.
#[allow(unsafe_code)]
pub fn follow_the_keyboard() {
    use crate::card_keys::{Ours, keyboard_in_ours};
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: AppKit's constant strings.
    let news = unsafe {
        [
            (NSWindowDidBecomeKeyNotification, Ours::Window, true),
            (NSWindowDidResignKeyNotification, Ours::Window, false),
            (NSApplicationDidBecomeActiveNotification, Ours::App, true),
            (NSApplicationDidResignActiveNotification, Ours::App, false),
            (NSMenuDidBeginTrackingNotification, Ours::Menu, true),
            (NSMenuDidEndTrackingNotification, Ours::Menu, false),
        ]
    };
    for (name, how, on) in news {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| keyboard_in_ours(how, on));
        // SAFETY: with no queue the block runs where AppKit posts it, the main thread, and it only
        // writes atomics. The observer is never removed, so its token is let go.
        let _ = unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
        };
    }
    let app = NSApplication::sharedApplication(mtm);
    keyboard_in_ours(Ours::Window, app.keyWindow().is_some());
    keyboard_in_ours(Ours::App, app.isActive());
    keyboard_in_ours(Ours::Menu, false);
}

fn run(
    matcher: Matcher,
    events: mpsc::Sender<Event>,
    ready: std::sync::mpsc::Sender<Result<(), Error>>,
) {
    let matcher = Arc::new(Mutex::new(matcher));
    let disabled = Arc::new(AtomicBool::new(false));
    let send = {
        let events = events.clone();
        // Never blocks the event tap; the state machine drains the channel quickly.
        move |event: Event| {
            let _ = events.try_send(event);
        }
    };
    let tap = {
        let matcher = matcher.clone();
        let disabled = disabled.clone();
        let send = send.clone();
        CGEventTap::new(
            CGEventTapLocation::Session,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            vec![
                CGEventType::FlagsChanged,
                CGEventType::KeyDown,
                CGEventType::KeyUp,
            ],
            move |_proxy, event_type, event| {
                let user_data = event.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA);
                if matches!(
                    event_type,
                    CGEventType::FlagsChanged | CGEventType::KeyDown | CGEventType::KeyUp
                ) {
                    crate::card_keys::note_heard(user_data);
                }
                // A key HyperMe posted itself (the paste's ⌘V) is never the hotkey; its key-down
                // still counts as typing for a card that rises just after it, as before the tag
                // (review of PR 1143: no change to the cards' typing grace).
                if crate::card_keys::is_ours(user_data)
                    && matches!(event_type, CGEventType::KeyDown | CGEventType::KeyUp)
                {
                    if matches!(event_type, CGEventType::KeyDown) {
                        crate::card_keys::note_key_down(user_data);
                    }
                    return CallbackResult::Keep;
                }
                let kind = match event_type {
                    CGEventType::FlagsChanged => Kind::FlagsChanged,
                    CGEventType::KeyDown => {
                        // A card that rises now must not catch the user's next ↵ (card keys).
                        crate::card_keys::note_key_down(user_data);
                        Kind::KeyDown
                    }
                    CGEventType::KeyUp => Kind::KeyUp,
                    CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                        disabled.store(true, Ordering::SeqCst);
                        return CallbackResult::Keep;
                    }
                    _ => return CallbackResult::Keep,
                };
                let raw = RawKey {
                    kind,
                    keycode: event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE)
                        as u16,
                    flags: event.get_flags().bits(),
                    repeat: event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT)
                        != 0,
                };
                let result = matcher.lock().map(|mut m| m.on(raw));
                if let Ok(Some(event_out)) = result {
                    // Key-down timing (#441): a real press reaches the app here.
                    if matches!(event_out, Event::KeyDown) {
                        crate::perf_marks::mark("tap");
                    }
                    super::deliver(event_out, || key_time(event), &send);
                }
                CallbackResult::Keep
            },
        )
    };
    let Ok(tap) = tap else {
        let _ = ready.send(Err(Error {
            kind: ErrorKind::Device,
            message: "could not listen for the hotkey. Allow HyperMe in System Settings > \
                      Privacy & Security > Input Monitoring"
                .to_owned(),
        }));
        return;
    };
    let Ok(source) = tap.mach_port().create_runloop_source(0) else {
        let _ = ready.send(Err(Error {
            kind: ErrorKind::Device,
            message: "could not attach the hotkey listener".to_owned(),
        }));
        return;
    };
    // SAFETY: reading Core Foundation's run-loop mode constants, which are immutable statics.
    #[allow(unsafe_code)]
    let (common, default) = unsafe { (kCFRunLoopCommonModes, kCFRunLoopDefaultMode) };
    CFRunLoop::get_current().add_source(&source, common);
    tap.enable();
    let _ = ready.send(Ok(()));
    loop {
        CFRunLoop::run_in_mode(default, Duration::from_secs(1), false);
        // macOS disables a tap that is slow or while secure input is on; turn it back on, and
        // cancel a hold whose release may have been missed.
        if disabled.swap(false, Ordering::SeqCst) {
            if let Ok(Some(event)) = matcher.lock().map(|mut m| m.reset()) {
                send(event);
            }
            tap.enable();
        }
        if events.is_closed() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};

    use super::*;

    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn CGEventSetTimestamp(event: *mut core_graphics::sys::CGEvent, stamp: u64);
    }

    /// #1493: off the main thread nothing is registered, and the caller hears of it. On a thread of
    /// its own, whatever thread the test runs on, so this never reaches the system.
    #[test]
    fn a_chord_registers_on_the_main_thread_only() {
        let permit = super::super::ListenPermit::check(true, None).unwrap();
        let chord = Hotkey::Chord {
            modifiers: vec![hyperme_core::config::Modifier::Option],
            key: "space".to_owned(),
        };
        let held = HeldChord::new(&permit, &chord).unwrap();
        let refused = std::thread::spawn(move || held.register(|_| {}).is_err());
        assert!(refused.join().unwrap());
        assert!(PRESSED.get().is_none());
    }

    /// #1224 AC-10: a key event stamped 43 ms ago was pressed 43 ms ago; one without a stamp has
    /// no press time. The event is made here and never posted.
    #[test]
    fn a_press_time_is_the_events_own_stamp() {
        let source = CGEventSource::new(CGEventSourceStateID::Private).unwrap();
        let event = CGEvent::new_keyboard_event(source, 0, true).unwrap();
        let stamp = |ns| {
            // SAFETY: the event is alive for the call, which only writes its stamp.
            #[allow(unsafe_code)]
            unsafe {
                CGEventSetTimestamp(event.as_ptr(), ns)
            }
        };
        let age = Duration::from_millis(43);
        let before = Instant::now();
        stamp(crate::perf_marks::uptime_ns() - 43_000_000);
        let at = key_time(&event).unwrap();
        // However long the calls take: no later than 43 ms before now, no earlier than 43 ms
        // before the stamp (a millisecond for the two clocks' rounding).
        assert!(at <= Instant::now() - age);
        assert!(at + age + Duration::from_millis(1) >= before);

        stamp(0);
        assert_eq!(key_time(&event), None);
    }
}
