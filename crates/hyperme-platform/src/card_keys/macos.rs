//! The macOS card-key tap: an active Quartz event tap on its own thread that exists only while
//! a card holds its keys. Each key event goes through the card's [`KeyGate`]: declared keys are
//! swallowed and sent to the card, everything else passes to the app in front, and the first
//! other key-down lets go and ends the tap. An active tap needs the Accessibility permission,
//! which paste already asks for; without it the tap cannot be made and cards take clicks.
//!
//! Review of PR 334: the tap stops taking keys at once when its handle is dropped (its loop is stopped),
//! except that it stays up to [`UP_GRACE`] to swallow the releases of keys it took; it lets go
//! when secure input comes on or another app comes to the front; and a panic in the callback
//! passes the event through instead of aborting the app.
//!
//! #1559: ended, the tap is turned off at once, so no key goes through it any more, and removed
//! `OFF_GRACE` later. Removed straight after it handled a key, it took with it the click or key
//! that macOS had waiting behind that key.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use core_foundation::base::TCFType;
use core_foundation::mach_port::CFMachPortRef;
use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes, kCFRunLoopDefaultMode};
use core_graphics::event::{
    CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField,
};

use super::{CardEvent, CardKeyTap, Held, KeyGate, KeyIn, Modifiers, Sink, Verdict, Watch};

/// How often the tap's thread looks at secure input and the front app, while a card holds its
/// keys. Removal itself does not wait for it.
const POLL: Duration = Duration::from_millis(100);

/// The longest the tap stays after it lets go, to swallow the releases of keys it took.
pub const UP_GRACE: Duration = Duration::from_secs(1);

/// How long a tap that was turned off stays before it is removed (#1559): what waited behind its
/// last key has gone on by then. Nothing was lost at 300 ms in 80 rounds, and about half at 0 (run
/// 51794621274).
const OFF_GRACE: Duration = Duration::from_millis(300);

#[allow(unsafe_code)]
unsafe extern "C" {
    fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
}

/// Turns the tap off: every event passes it by. `core-graphics` can only turn one on.
fn turn_off(tap: &CGEventTap<'_>) {
    // SAFETY: the port is the tap's own and alive for the call.
    #[allow(unsafe_code)]
    unsafe {
        CGEventTapEnable(tap.mach_port().as_concrete_TypeRef(), false);
    }
}

/// Secure input is on (a password field has focus): cards never take keys then.
pub fn secure_input_on() -> bool {
    crate::ax::secure_input()
}

/// The keyboard input source types ASCII. With an input method composing (kana, pinyin), an ↵
/// may confirm a candidate, so cards take no keys then (second review of PR 334).
pub fn input_is_ascii() -> bool {
    crate::ax::input_is_ascii()
}

/// Starts keeping `input_is_ascii` current: call once on the main thread at launch (#480).
/// Returns false, and watches nothing, anywhere else.
pub fn watch_input_source() -> bool {
    crate::ax::watch_input_source()
}

fn front_pid() -> Option<i32> {
    crate::paste::macos::frontmost().map(|(pid, _)| pid)
}

/// Holds a card's keys with an active event tap.
#[derive(Debug, Default, Clone, Copy)]
pub struct MacCardKeyTap;

/// What the tap's thread and its handle share.
struct Shared {
    gate: Mutex<KeyGate>,
    /// Let go: the handle was dropped, the gate released, or the context changed.
    stop: AtomicBool,
    /// The tap's run loop, so a drop can end it at once.
    run_loop: Mutex<Option<CFRunLoop>>,
}

impl Shared {
    fn gate(&self) -> MutexGuard<'_, KeyGate> {
        self.gate.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stop_run_loop(&self) {
        if let Some(run_loop) = self
            .run_loop
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
        {
            run_loop.stop();
        }
    }

    /// Ends the run loop now when no release is still owed.
    fn end_if_settled(&self) {
        if !self.gate().pending_ups() {
            self.stop_run_loop();
        }
    }

    fn let_go(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.gate().release();
        self.end_if_settled();
    }
}

/// The tap's thread ends when this is dropped or the gate lets go.
struct MacHeld {
    shared: Arc<Shared>,
}

impl Held for MacHeld {}

impl Drop for MacHeld {
    fn drop(&mut self) {
        // Not joined: the drop can come from the sink, on the tap's own thread.
        self.shared.let_go();
    }
}

fn modifiers(flags: CGEventFlags) -> Modifiers {
    Modifiers {
        command: flags.contains(CGEventFlags::CGEventFlagCommand),
        shift: flags.contains(CGEventFlags::CGEventFlagShift),
        other: flags
            .intersects(CGEventFlags::CGEventFlagAlternate | CGEventFlags::CGEventFlagControl),
    }
}

impl CardKeyTap for MacCardKeyTap {
    fn hold(&self, gate: KeyGate, sink: Sink) -> Result<Box<dyn Held>, String> {
        let shared = Arc::new(Shared {
            gate: Mutex::new(gate),
            stop: AtomicBool::new(false),
            run_loop: Mutex::new(None),
        });
        let watch = Watch::new(front_pid());
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let thread_shared = shared.clone();
        std::thread::Builder::new()
            .name("hyperme-card-keys".to_owned())
            .spawn(move || run(thread_shared, watch, sink, ready_tx))
            .map_err(|e| format!("card keys thread: {e}"))?;
        match ready_rx.recv() {
            Ok(Ok(())) => Ok(Box::new(MacHeld { shared })),
            Ok(Err(why)) => Err(why),
            Err(_) => Err("the card keys tap stopped".to_owned()),
        }
    }
}

/// One key event through the gate; what the tap does with it. `lost` says whether the user
/// went to another app or to a password field since the card appeared; it is asked only before
/// taking a key, so the 100 ms poll leaves no window (second review of PR 334).
fn on_key(shared: &Shared, sink: &Sink, key: KeyIn, lost: impl Fn() -> bool) -> CallbackResult {
    let stopped = shared.stop.load(Ordering::SeqCst);
    let verdict = shared.gate().on(key);
    match verdict {
        Verdict::Take(_) if !stopped && lost() => {
            if !shared.stop.swap(true, Ordering::SeqCst) {
                sink(CardEvent::Released);
            }
            shared.gate().release();
            // The key was not the card's: the app gets it, and its release passes too.
            if let KeyIn::Down { code, .. } = key {
                shared.gate().forget(code);
            }
            shared.end_if_settled();
            CallbackResult::Keep
        }
        Verdict::Take(key) if !stopped => {
            sink(CardEvent::Key(key));
            CallbackResult::Drop
        }
        Verdict::Tell(key) => {
            if !stopped {
                sink(CardEvent::Key(key));
            }
            CallbackResult::Keep
        }
        // Let go between the gate and here: the key goes to the app.
        Verdict::Take(_) => CallbackResult::Keep,
        Verdict::Swallow => {
            if stopped {
                shared.end_if_settled();
            }
            CallbackResult::Drop
        }
        Verdict::Pass => CallbackResult::Keep,
        Verdict::Release => {
            if !shared.stop.swap(true, Ordering::SeqCst) {
                sink(CardEvent::Released);
            }
            shared.end_if_settled();
            CallbackResult::Keep
        }
    }
}

fn run(
    shared: Arc<Shared>,
    watch: Watch,
    sink: Sink,
    ready: std::sync::mpsc::Sender<Result<(), String>>,
) {
    let mut seen = vec![CGEventType::KeyDown, CGEventType::KeyUp];
    if shared.gate().hears_clicks() {
        seen.extend([
            CGEventType::LeftMouseDown,
            CGEventType::RightMouseDown,
            CGEventType::OtherMouseDown,
        ]);
    }
    let tap = {
        let (shared, sink) = (shared.clone(), sink.clone());
        CGEventTap::new(
            CGEventTapLocation::Session,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            seen,
            move |_proxy, event_type, event| {
                // A panic would unwind into the system's callback and abort the app: the event
                // passes through instead.
                catch_unwind(AssertUnwindSafe(|| {
                    let code =
                        event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                    let ours = super::is_ours(
                        event.get_integer_value_field(EventField::EVENT_SOURCE_USER_DATA),
                    );
                    let key = match event_type {
                        // HyperMe's own ⌘V (paste again): never the user typing (spec 1049, 5.4).
                        CGEventType::KeyDown | CGEventType::KeyUp if ours => KeyIn::Ours,
                        CGEventType::KeyDown => KeyIn::Down {
                            code,
                            modifiers: modifiers(event.get_flags()),
                            repeat: event
                                .get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT)
                                != 0,
                        },
                        CGEventType::KeyUp => KeyIn::Up { code },
                        CGEventType::LeftMouseDown
                        | CGEventType::RightMouseDown
                        | CGEventType::OtherMouseDown => KeyIn::Click,
                        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                            // Slow, or secure input came on: never take keys behind the user's
                            // back, and never turn the tap on again.
                            if !shared.stop.swap(true, Ordering::SeqCst) {
                                sink(CardEvent::Lost);
                            }
                            shared.gate().release();
                            shared.stop_run_loop();
                            return CallbackResult::Keep;
                        }
                        _ => return CallbackResult::Keep,
                    };
                    on_key(&shared, &sink, key, || {
                        watch.lost(secure_input_on() || !input_is_ascii(), front_pid())
                    })
                }))
                .unwrap_or(CallbackResult::Keep)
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
    let run_loop = CFRunLoop::get_current();
    run_loop.add_source(&source, common);
    *shared
        .run_loop
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = Some(run_loop);
    tap.enable();
    let _ = ready.send(Ok(()));
    let mut stopped_at: Option<Instant> = None;
    loop {
        CFRunLoop::run_in_mode(default, POLL, false);
        if shared.stop.load(Ordering::SeqCst) {
            let since = *stopped_at.get_or_insert_with(Instant::now);
            if !shared.gate().pending_ups() || since.elapsed() >= UP_GRACE {
                break;
            }
            continue;
        }
        // The user went to a password field or to another app: let go (review of PR 334).
        if watch.lost(secure_input_on() || !input_is_ascii(), front_pid()) {
            if !shared.stop.swap(true, Ordering::SeqCst) {
                sink(CardEvent::Released);
            }
            shared.gate().release();
        }
    }
    turn_off(&tap);
    // The run loop still answers an event macOS had already handed to the tap (the gate, let go,
    // passes it).
    let off = Instant::now();
    while let Some(left) = OFF_GRACE.checked_sub(off.elapsed()) {
        CFRunLoop::run_in_mode(default, left, false);
    }
    // Dropping the tap invalidates its port, which removes it: no tap remains.
    drop(tap);
    *shared
        .run_loop
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = None;
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use super::*;
    use crate::card_keys::CardKey;

    const RETURN: u16 = 36;

    /// Spec 1049 5.4 (spec 391 R-25): the tap reads ⌘ and ⇧ as themselves, and Option or Control
    /// as `other`, which makes the key typing: ⌥↵ and ⌃↵ are never the panel's ↵.
    #[test]
    fn option_or_control_is_other() {
        assert_eq!(
            modifiers(CGEventFlags::CGEventFlagCommand | CGEventFlags::CGEventFlagShift),
            Modifiers {
                command: true,
                shift: true,
                other: false
            }
        );
        assert!(modifiers(CGEventFlags::CGEventFlagAlternate).other);
        assert!(modifiers(CGEventFlags::CGEventFlagControl).other);
    }

    fn shared(keys: &[CardKey]) -> Arc<Shared> {
        Arc::new(Shared {
            gate: Mutex::new(KeyGate::new(keys, false)),
            stop: AtomicBool::new(false),
            run_loop: Mutex::new(None),
        })
    }

    fn recorder() -> (Sink, Arc<StdMutex<Vec<CardEvent>>>) {
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let into = seen.clone();
        (Arc::new(move |e| into.lock().unwrap().push(e)), seen)
    }

    fn down(code: u16) -> KeyIn {
        KeyIn::Down {
            code,
            modifiers: Modifiers::default(),
            repeat: false,
        }
    }

    fn dropped(result: &CallbackResult) -> bool {
        matches!(result, CallbackResult::Drop)
    }

    /// Review of PR 334: a declared key is swallowed and sent; once the handle lets go (the card
    /// closed or was replaced), keys pass to the app, but the release of a key already taken is
    /// still swallowed.
    #[test]
    fn after_letting_go_keys_pass_but_owed_releases_are_swallowed() {
        let shared = shared(&[CardKey::Return, CardKey::Escape]);
        let (sink, seen) = recorder();
        assert!(dropped(&on_key(&shared, &sink, down(RETURN), || false)));
        assert_eq!(*seen.lock().unwrap(), [CardEvent::Key(CardKey::Return)]);
        shared.let_go();
        assert!(shared.stop.load(Ordering::SeqCst));
        assert!(!dropped(&on_key(&shared, &sink, down(RETURN), || false)));
        assert!(dropped(&on_key(
            &shared,
            &sink,
            KeyIn::Up { code: RETURN },
            || false
        )));
        assert!(!shared.gate().pending_ups());
        assert!(!dropped(&on_key(
            &shared,
            &sink,
            KeyIn::Up { code: RETURN },
            || false
        )));
        assert_eq!(
            seen.lock().unwrap().len(),
            1,
            "nothing sent after letting go"
        );
    }

    /// Specs/1291-alerts AC-20 (R-24): a click is told to the card that asks for it and always goes
    /// where it was going; the keys stay held. Once let go, nothing is told.
    #[test]
    fn a_click_is_told_and_passes() {
        let shared = shared(&[CardKey::Digit(1), CardKey::Click]);
        let (sink, seen) = recorder();
        assert!(!dropped(&on_key(&shared, &sink, KeyIn::Click, || true)));
        assert!(!shared.stop.load(Ordering::SeqCst));
        shared.let_go();
        assert!(!dropped(&on_key(&shared, &sink, KeyIn::Click, || false)));
        assert_eq!(*seen.lock().unwrap(), [CardEvent::Key(CardKey::Click)]);
    }

    /// Typing anything else sends Released once and stops the tap; the event passes through.
    #[test]
    fn typing_sends_released_once() {
        let shared = shared(&[CardKey::Return]);
        let (sink, seen) = recorder();
        assert!(!dropped(&on_key(&shared, &sink, down(0), || false)));
        assert!(!dropped(&on_key(&shared, &sink, down(1), || false)));
        assert_eq!(*seen.lock().unwrap(), [CardEvent::Released]);
        assert!(shared.stop.load(Ordering::SeqCst));
    }

    /// A card replaced while its key is down: the old tap lets go, and the key-up it owes is
    /// still swallowed rather than reaching the app alone.
    #[test]
    fn a_replaced_card_keeps_swallowing_its_owed_release() {
        let old = shared(&[CardKey::Return]);
        let (sink, _) = recorder();
        on_key(&old, &sink, down(RETURN), || false);
        let held = MacHeld {
            shared: old.clone(),
        };
        drop(held);
        assert!(old.stop.load(Ordering::SeqCst));
        assert!(
            old.gate().pending_ups(),
            "the tap stays for the owed release"
        );
        assert!(dropped(&on_key(
            &old,
            &sink,
            KeyIn::Up { code: RETURN },
            || false
        )));
    }

    /// Second review of PR 334: a declared key that arrives after the user switched apps or
    /// went to a password field, before the next poll, is not taken: it goes to the app, the
    /// card lets go, and the key's release passes too.
    #[test]
    fn a_key_after_a_context_change_is_not_taken() {
        let shared = shared(&[CardKey::Return]);
        let (sink, seen) = recorder();
        assert!(!dropped(&on_key(&shared, &sink, down(RETURN), || true)));
        assert_eq!(*seen.lock().unwrap(), [CardEvent::Released]);
        assert!(shared.stop.load(Ordering::SeqCst));
        assert!(!shared.gate().pending_ups());
        assert!(!dropped(&on_key(
            &shared,
            &sink,
            KeyIn::Up { code: RETURN },
            || true
        )));
    }

    /// Second review of PR 334, #480, review of #482: before the main thread has looked, cards
    /// take no keys (fail safe); asking from this (non-main) thread does not touch TIS.
    #[test]
    fn unwatched_the_input_source_is_not_ascii() {
        assert!(!input_is_ascii());
    }
}
