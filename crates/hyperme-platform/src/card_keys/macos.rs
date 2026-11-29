//! The macOS card-key tap: an active Quartz event tap on its own thread that exists only while
//! a card holds its keys. Each key event goes through the card's [`KeyGate`]: declared keys are
//! swallowed and sent to the card, everything else passes to the app in front, and the first
//! other key-down lets go and ends the tap. An active tap needs the Accessibility permission,
//! which paste already asks for; without it the tap cannot be made and cards take clicks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes, kCFRunLoopDefaultMode};
use core_graphics::event::{
    CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField,
};

use super::{CardEvent, CardKeyTap, Held, KeyGate, KeyIn, Modifiers, Sink, Verdict};

/// Secure input is on (a password field has focus): cards never take keys then.
pub fn secure_input_on() -> bool {
    crate::ax::secure_input()
}

/// How often the tap's thread looks whether it should end, while a card holds its keys.
const POLL: Duration = Duration::from_millis(250);

/// Holds a card's keys with an active event tap.
#[derive(Debug, Default, Clone, Copy)]
pub struct MacCardKeyTap;

/// The tap's thread ends when this is dropped or the gate lets go.
struct MacHeld {
    stop: Arc<AtomicBool>,
}

impl Held for MacHeld {}

impl Drop for MacHeld {
    fn drop(&mut self) {
        // Not joined: the drop can come from the sink, on the tap's own thread.
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn modifiers(flags: CGEventFlags) -> Modifiers {
    Modifiers {
        command: flags.contains(CGEventFlags::CGEventFlagCommand),
        other: flags.intersects(
            CGEventFlags::CGEventFlagShift
                | CGEventFlags::CGEventFlagAlternate
                | CGEventFlags::CGEventFlagControl,
        ),
    }
}

impl CardKeyTap for MacCardKeyTap {
    fn hold(&self, gate: KeyGate, sink: Sink) -> Result<Box<dyn Held>, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread_stop = stop.clone();
        std::thread::Builder::new()
            .name("hyperme-card-keys".to_owned())
            .spawn(move || run(gate, sink, thread_stop, ready_tx))
            .map_err(|e| format!("card keys thread: {e}"))?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Box::new(MacHeld { stop })),
            Ok(Err(why)) => Err(why),
            Err(_) => Err("the card keys tap stopped".to_owned()),
        }
    }
}

fn run(
    gate: KeyGate,
    sink: Sink,
    stop: Arc<AtomicBool>,
    ready: std::sync::mpsc::Sender<Result<(), String>>,
) {
    let gate = Arc::new(Mutex::new(gate));
    let tap = {
        let (gate, sink, stop) = (gate.clone(), sink.clone(), stop.clone());
        CGEventTap::new(
            CGEventTapLocation::Session,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            vec![CGEventType::KeyDown, CGEventType::KeyUp],
            move |_proxy, event_type, event| {
                let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                let key = match event_type {
                    CGEventType::KeyDown => KeyIn::Down {
                        code,
                        modifiers: modifiers(event.get_flags()),
                        repeat: event
                            .get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT)
                            != 0,
                    },
                    CGEventType::KeyUp => KeyIn::Up { code },
                    CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                        // Slow, or secure input came on: never take keys behind the user's back.
                        if !stop.swap(true, Ordering::SeqCst) {
                            sink(CardEvent::Lost);
                        }
                        return CallbackResult::Keep;
                    }
                    _ => return CallbackResult::Keep,
                };
                if stop.load(Ordering::SeqCst) {
                    return CallbackResult::Keep;
                }
                let verdict = gate.lock().map(|mut g| g.on(key)).unwrap_or(Verdict::Pass);
                match verdict {
                    Verdict::Take(key) => {
                        sink(CardEvent::Key(key));
                        CallbackResult::Drop
                    }
                    Verdict::Swallow => CallbackResult::Drop,
                    Verdict::Pass => CallbackResult::Keep,
                    Verdict::Release => {
                        stop.store(true, Ordering::SeqCst);
                        sink(CardEvent::Released);
                        CallbackResult::Keep
                    }
                }
            },
        )
    };
    let Ok(tap) = tap else {
        let _ = ready.send(Err(
            "cards cannot take keys: allow HyperMe in System Settings > \
                                Privacy & Security > Accessibility"
                .to_owned(),
        ));
        return;
    };
    let Ok(source) = tap.mach_port().create_runloop_source(0) else {
        let _ = ready.send(Err("could not attach the card keys tap".to_owned()));
        return;
    };
    // SAFETY: reading Core Foundation's run-loop mode constants, which are immutable statics.
    #[allow(unsafe_code)]
    let (common, default) = unsafe { (kCFRunLoopCommonModes, kCFRunLoopDefaultMode) };
    CFRunLoop::get_current().add_source(&source, common);
    tap.enable();
    let _ = ready.send(Ok(()));
    while !stop.load(Ordering::SeqCst) {
        CFRunLoop::run_in_mode(default, POLL, false);
    }
    // Dropping the tap and its source removes them: no tap remains once the card lets go.
}
