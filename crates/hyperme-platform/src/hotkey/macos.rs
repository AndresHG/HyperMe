//! The macOS hotkey listener: a listen-only Quartz event tap on its own thread, feeding
//! [`Matcher`](super::Matcher). It needs the Input Monitoring permission; without it the tap
//! cannot be created and `start` says so.
//!
//! Listen-only means keys still reach the app in front: Esc too, and Fn, so macOS's own Globe
//! key action (emoji picker or dictation) still runs unless the user sets it to "Do Nothing".

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes, kCFRunLoopDefaultMode};
use core_graphics::event::{
    CGEvent, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    CallbackResult, EventField,
};
use foreign_types::ForeignType;
use hyperme_core::config::Hotkey;
use hyperme_core::dictation::Event;
use hyperme_core::traits::{Error, ErrorKind};
use tokio::sync::mpsc;

use super::{Kind, Matcher, RawKey};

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

#[allow(unsafe_code)]
unsafe extern "C" {
    fn CGEventGetTimestamp(event: *mut core_graphics::sys::CGEvent) -> u64;
}

/// When the system says `event` happened: its own stamp, in nanoseconds on `uptime_ns`'s clock,
/// which on macOS is `Instant`'s too.
fn press_time(event: &CGEvent) -> Option<Instant> {
    // SAFETY: the event is alive for the call, which only reads its stamp.
    #[allow(unsafe_code)]
    let stamp = unsafe { CGEventGetTimestamp(event.as_ptr()) };
    super::pressed_at(stamp, crate::perf_marks::uptime_ns(), Instant::now())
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
                let keycode =
                    event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                let repeat =
                    event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0;
                // A key HyperMe posted itself (the paste's ⌘V) is never the hotkey; its key-down
                // still counts as typing for a card that rises just after it, as before the tag
                // (review of PR 1143: no change to the cards' typing grace).
                if crate::card_keys::is_ours(
                    event.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA),
                ) && matches!(event_type, CGEventType::KeyDown | CGEventType::KeyUp)
                {
                    if matches!(event_type, CGEventType::KeyDown) {
                        crate::card_keys::note_key_down(keycode, repeat);
                    }
                    return CallbackResult::Keep;
                }
                let kind = match event_type {
                    CGEventType::FlagsChanged => Kind::FlagsChanged,
                    CGEventType::KeyDown => {
                        // A card that rises now must not catch the user's next ↵ (card keys).
                        crate::card_keys::note_key_down(keycode, repeat);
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
                    keycode,
                    flags: event.get_flags().bits(),
                    repeat,
                };
                let result = matcher.lock().map(|mut m| m.on(raw));
                if let Ok(Some(event_out)) = result {
                    // Key-down timing (#441): a real press reaches the app here.
                    if matches!(event_out, Event::KeyDown) {
                        crate::perf_marks::mark("tap");
                    }
                    super::deliver(event_out, || press_time(event), &send);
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
        let at = press_time(&event).unwrap();
        // However long the calls take: no later than 43 ms before now, no earlier than 43 ms
        // before the stamp (a millisecond for the two clocks' rounding).
        assert!(at <= Instant::now() - age);
        assert!(at + age + Duration::from_millis(1) >= before);

        stamp(0);
        assert_eq!(press_time(&event), None);
    }
}
