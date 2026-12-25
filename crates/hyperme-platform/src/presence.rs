//! Presence and the clock on macOS (specs/92-daily-tasks, design.md, "Presence on macOS"):
//! system notifications turned into [`PresenceEvent`]s for the scheduler and for Hyper (specs/1276-hyper-moves,
//! section 5), whether the screen is locked or the displays asleep now, the seconds since the last input, and a [`Clock`] on the wall clock in the Mac's current zone.
//!
//! The notification names were checked against the macOS 26 SDK headers on 26 November 2026:
//! `NSWorkspaceDidWakeNotification` and `NSWorkspaceWillSleepNotification` (NSWorkspace.h,
//! posted to the workspace's own center), `NSSystemClockDidChangeNotification` (NSDate.h),
//! `NSSystemTimeZoneDidChangeNotification` (NSTimeZone.h) and
//! `NSProcessInfoPowerStateDidChangeNotification` (NSProcessInfo.h, macOS 12 and later).
//! `com.apple.screenIsLocked` and `com.apple.screenIsUnlocked` are distributed notifications
//! that Apple has posted for many years but never documented.
//!
//! `PowerChanged` covers both halves of R-33a (#117): Low Power Mode, and the battery under 20%
//! from IOKit's power sources (`IOPSNotificationCreateRunLoopSource`, IOPowerSources.h). Power is
//! read when either notifies, on wake and at start, and an event goes out only when the answer
//! changes ([`PowerWatch`]); nothing polls.

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::Duration;

use block2::RcBlock;
use hyperme_core::meeting::Left;
use hyperme_core::schedule::Zone;
use hyperme_core::scheduler::{Clock, Presence, PresenceEvent};
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{
    NSApplicationDidChangeScreenParametersNotification, NSWorkspace,
    NSWorkspaceDidWakeNotification, NSWorkspaceScreensDidSleepNotification,
    NSWorkspaceScreensDidWakeNotification, NSWorkspaceSessionDidResignActiveNotification,
    NSWorkspaceWillPowerOffNotification, NSWorkspaceWillSleepNotification,
};
use objc2_core_foundation::{CFRetained, CFRunLoop, CFRunLoopSource, kCFRunLoopCommonModes};
use objc2_foundation::{
    NSDate, NSDistributedNotificationCenter, NSFullUserName, NSLocale, NSNotification,
    NSNotificationCenter, NSNotificationName, NSOperationQueue, NSProcessInfo,
    NSProcessInfoPowerStateDidChangeNotification, NSString, NSSystemClockDidChangeNotification,
    NSSystemTimeZoneDidChangeNotification, NSTimeZone,
};
use objc2_io_kit::IOPSNotificationCreateRunLoopSource;
use time::{UtcDateTime, UtcOffset};
use tokio::sync::mpsc;

use crate::power::{MacPower, PowerWatch};

#[allow(unsafe_code)]
mod ffi {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        /// Seconds since the last event of a type, for a source state. Reads a counter; no
        /// permission needed.
        pub safe fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
    }
}

/// Whether the screen is locked now. The key is not documented, as the lock notifications above;
/// without it the answer is no.
pub fn screen_locked() -> bool {
    use core_foundation::base::{CFType, TCFType};
    use core_foundation::boolean::CFBoolean;
    use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
    use core_foundation::string::CFString;

    #[allow(unsafe_code)]
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        safe fn CGSessionCopyCurrentDictionary() -> CFDictionaryRef;
    }
    let session = CGSessionCopyCurrentDictionary();
    if session.is_null() {
        return false;
    }
    // SAFETY: a dictionary we own (Copy), with string keys.
    #[allow(unsafe_code)]
    let session: CFDictionary<CFString, CFType> =
        unsafe { CFDictionary::wrap_under_create_rule(session) };
    session
        .find(CFString::from_static_string("CGSSessionScreenIsLocked"))
        .and_then(|locked| locked.downcast::<CFBoolean>())
        .is_some_and(bool::from)
}

/// Whether the main display is asleep now; also yes with no display at all.
pub fn displays_asleep() -> bool {
    core_graphics::display::CGDisplay::main().is_asleep()
}

/// `kCGEventSourceStateCombinedSessionState`.
const COMBINED_SESSION_STATE: i32 = 0;
/// `kCGAnyInputEventType`.
const ANY_INPUT_EVENT: u32 = u32::MAX;

/// Seconds since the user last touched the keyboard, mouse or trackpad. Cheap: read only when
/// a job asks, so it costs nothing at idle.
pub fn seconds_since_input() -> u64 {
    let seconds =
        ffi::CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION_STATE, ANY_INPUT_EVENT);
    if seconds.is_finite() && seconds > 0.0 {
        seconds as u64
    } else {
        0
    }
}

/// How long ago the user last touched the Mac, and how long ago with a key: a counter, as
/// [`seconds_since_input`] (specs/1291-alerts, R-13).
pub fn last_input() -> hyperme_core::alerts::Input {
    // `kCGEventKeyDown`.
    const KEY_DOWN: u32 = 10;
    let since = |event| {
        let seconds = ffi::CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION_STATE, event);
        // Over a year, or no number: as long as it gets.
        Duration::try_from_secs_f64(seconds.clamp(0.0, 4e7)).unwrap_or(Duration::MAX)
    };
    hyperme_core::alerts::Input {
        any: since(ANY_INPUT_EVENT),
        key: since(KEY_DOWN),
    }
}

/// Whether Low Power Mode is on (R-33a).
pub fn low_power_mode() -> bool {
    NSProcessInfo::processInfo().isLowPowerModeEnabled()
}

/// Shared by the observers and IOKit's callback, all on the main thread.
type Watch = Rc<RefCell<PowerWatch<MacPower>>>;

/// Sends `PowerChanged` if the answer changed.
fn check_power(watch: &Watch, tx: &mpsc::UnboundedSender<PresenceEvent>) {
    if let Some(event) = watch.borrow_mut().check() {
        let _ = tx.send(event);
    }
}

/// What IOKit's callback gets as its context.
struct PowerContext {
    watch: Watch,
    tx: mpsc::UnboundedSender<PresenceEvent>,
}

/// IOKit calls this on the main run loop when a power source changes (IOPowerSources.h).
extern "C-unwind" fn power_sources_changed(context: *mut c_void) {
    // SAFETY: `context` is the `PowerContext` that `Observers` keeps boxed until it removes the
    // source from the run loop.
    #[allow(unsafe_code)]
    let context = unsafe { &*(context as *const PowerContext) };
    check_power(&context.watch, &context.tx);
}

/// The presence events from macOS.
#[derive(Debug)]
pub struct MacPresence {
    events: mpsc::UnboundedReceiver<PresenceEvent>,
}

/// The notification observers. They deliver on the main queue, so the app's main run loop must
/// be running; keep this on the main thread for as long as events are wanted. Dropping it
/// removes the observers.
pub struct Observers {
    tokens: Vec<(Retained<NSNotificationCenter>, Token)>,
    /// IOKit's power source notification on the main run loop, and the context its callback
    /// reads. `None` if IOKit gave no source.
    power: Option<(CFRetained<CFRunLoopSource>, Box<PowerContext>)>,
}

/// What `addObserverForName:...` returns, needed to remove the observer.
type Token = Retained<ProtocolObject<dyn NSObjectProtocol>>;

impl std::fmt::Debug for Observers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Observers")
            .field("count", &self.tokens.len())
            .field("power_sources", &self.power.is_some())
            .finish()
    }
}

impl Drop for Observers {
    fn drop(&mut self) {
        if let Some((source, _context)) = &self.power {
            // Removed before the context is freed, so the callback never sees a freed context.
            source.invalidate();
        }
        for (center, token) in &self.tokens {
            // SAFETY: `token` is the object `addObserverForName:...` returned for this center.
            #[allow(unsafe_code)]
            unsafe {
                center.removeObserver(token.as_ref());
            }
        }
    }
}

impl MacPresence {
    /// Starts observing. The first event is always `Launched` (R-15).
    pub fn start() -> (MacPresence, Observers) {
        let (tx, events) = mpsc::unbounded_channel();
        #[cfg(feature = "rig")]
        let _ = RIG_EVENTS.set(tx.clone());
        let _ = tx.send(PresenceEvent::Launched);
        let mut observers = Observers {
            tokens: Vec::new(),
            power: None,
        };
        let watch: Watch = Rc::new(RefCell::new(PowerWatch::new(MacPower)));
        // Launched at low power: the scheduler starts thinking power is fine.
        check_power(&watch, &tx);

        let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
        let local = NSNotificationCenter::defaultCenter();
        let distributed: Retained<NSNotificationCenter> =
            Retained::into_super(NSDistributedNotificationCenter::defaultCenter());
        let locked = NSString::from_str("com.apple.screenIsLocked");
        let unlocked = NSString::from_str("com.apple.screenIsUnlocked");

        // SAFETY: these are Foundation and AppKit's own constant strings.
        #[allow(unsafe_code)]
        let (wake, sleep, displays_off, displays_on, clock, zone, power) = unsafe {
            (
                NSWorkspaceDidWakeNotification,
                NSWorkspaceWillSleepNotification,
                NSWorkspaceScreensDidSleepNotification,
                NSWorkspaceScreensDidWakeNotification,
                NSSystemClockDidChangeNotification,
                NSSystemTimeZoneDidChangeNotification,
                NSProcessInfoPowerStateDidChangeNotification,
            )
        };

        let fixed = |event: PresenceEvent| {
            move |tx: &mpsc::UnboundedSender<PresenceEvent>| {
                let _ = tx.send(event);
            }
        };
        {
            let watch = watch.clone();
            // The battery may have drained or charged while the Mac slept (design.md).
            observe(&mut observers, &workspace, wake, &tx, move |tx| {
                let _ = tx.send(PresenceEvent::Woke);
                check_power(&watch, tx);
            });
        }
        observe(
            &mut observers,
            &workspace,
            sleep,
            &tx,
            fixed(PresenceEvent::Asleep),
        );
        observe(
            &mut observers,
            &workspace,
            displays_off,
            &tx,
            fixed(PresenceEvent::DisplaysOff),
        );
        observe(
            &mut observers,
            &workspace,
            displays_on,
            &tx,
            fixed(PresenceEvent::DisplaysOn),
        );
        observe(
            &mut observers,
            &distributed,
            &locked,
            &tx,
            fixed(PresenceEvent::Locked),
        );
        observe(
            &mut observers,
            &distributed,
            &unlocked,
            &tx,
            fixed(PresenceEvent::Unlocked),
        );
        observe(
            &mut observers,
            &local,
            clock,
            &tx,
            fixed(PresenceEvent::ClockChanged),
        );
        observe(&mut observers, &local, zone, &tx, |tx| {
            // The cached system zone is stale until reset (NSTimeZone.h).
            NSTimeZone::resetSystemTimeZone();
            let _ = tx.send(PresenceEvent::ZoneChanged);
        });
        {
            let watch = watch.clone();
            observe(&mut observers, &local, power, &tx, move |tx| {
                check_power(&watch, tx);
            });
        }
        observers.power = watch_power_sources(PowerContext {
            watch,
            tx: tx.clone(),
        });
        (MacPresence { events }, observers)
    }

    /// The same events, passed on by whoever read them first: one stream serves the scheduler and Hyper.
    pub fn relayed(events: mpsc::UnboundedReceiver<PresenceEvent>) -> MacPresence {
        MacPresence { events }
    }

    /// The next event if one is waiting, without blocking.
    pub fn try_event(&mut self) -> Option<PresenceEvent> {
        self.events.try_recv().ok()
    }
}

/// Adds IOKit's power source notification to the main run loop, in the common modes so it also
/// fires while a menu is open.
fn watch_power_sources(
    context: PowerContext,
) -> Option<(CFRetained<CFRunLoopSource>, Box<PowerContext>)> {
    let context = Box::new(context);
    let pointer = &*context as *const PowerContext as *mut c_void;
    // SAFETY: the callback only reads the context, which lives in `Observers` until the source
    // is invalidated.
    #[allow(unsafe_code)]
    let source =
        unsafe { IOPSNotificationCreateRunLoopSource(Some(power_sources_changed), pointer) }?;
    // SAFETY: a constant CFString exported by CoreFoundation.
    #[allow(unsafe_code)]
    let common = unsafe { kCFRunLoopCommonModes };
    CFRunLoop::main()?.add_source(Some(&source), common);
    Some((source, context))
}

/// Observes `name` on `center`; `send` sends what the notification means. The scheduler may have
/// stopped; then a send has nowhere to go and is ignored.
fn observe(
    observers: &mut Observers,
    center: &Retained<NSNotificationCenter>,
    name: &NSNotificationName,
    tx: &mpsc::UnboundedSender<PresenceEvent>,
    send: impl Fn(&mpsc::UnboundedSender<PresenceEvent>) + 'static,
) {
    let tx = tx.clone();
    on_main(observers, center, name, move || send(&tx));
}

/// Runs `f` on the main thread each time `name` is posted on `center`, until `observers` is
/// dropped.
fn on_main(
    observers: &mut Observers,
    center: &Retained<NSNotificationCenter>,
    name: &NSNotificationName,
    f: impl Fn() + 'static,
) {
    let block = RcBlock::new(move |_note: NonNull<NSNotification>| f());
    let queue = NSOperationQueue::mainQueue();
    // SAFETY: no object filter; the main queue runs blocks on the main thread, the only thread
    // `f` runs on.
    #[allow(unsafe_code)]
    let token = unsafe {
        center.addObserverForName_object_queue_usingBlock(Some(name), None, Some(&queue), &block)
    };
    observers.tokens.push((center.clone(), token));
}

/// Runs `on_change` on the main thread each time a screen may have appeared: the screen
/// arrangement changed, or the displays or the Mac woke (#602: launched with every display
/// asleep, the app sees no screen until then). Nothing polls; dropping the result stops it.
pub fn watch_screens(on_change: impl Fn() + 'static) -> Observers {
    let mut observers = Observers {
        tokens: Vec::new(),
        power: None,
    };
    let on_change = Rc::new(on_change);
    let local = NSNotificationCenter::defaultCenter();
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: AppKit's own constant strings.
    #[allow(unsafe_code)]
    let (screens, screens_woke, woke) = unsafe {
        (
            NSApplicationDidChangeScreenParametersNotification,
            NSWorkspaceScreensDidWakeNotification,
            NSWorkspaceDidWakeNotification,
        )
    };
    for (center, name) in [
        (&local, screens),
        (&workspace, screens_woke),
        (&workspace, woke),
    ] {
        let on_change = on_change.clone();
        on_main(&mut observers, center, name, move || on_change());
    }
    observers
}

/// Runs `on_left` on the main thread each time the Mac is left, as a meeting counts it (spec 1293,
/// R-12): it goes to sleep or is locked, the user logs out or turns it off, or another user's
/// session comes to the front. Nothing polls; dropping the result stops it.
pub fn watch_leaving(on_left: impl Fn(Left) + 'static) -> Observers {
    let mut observers = Observers {
        tokens: Vec::new(),
        power: None,
    };
    let on_left = Rc::new(on_left);
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    let distributed: Retained<NSNotificationCenter> =
        Retained::into_super(NSDistributedNotificationCenter::defaultCenter());
    let locked = NSString::from_str("com.apple.screenIsLocked");
    // SAFETY: AppKit's own constant strings.
    #[allow(unsafe_code)]
    let (sleep, power_off, other_user) = unsafe {
        (
            NSWorkspaceWillSleepNotification,
            NSWorkspaceWillPowerOffNotification,
            NSWorkspaceSessionDidResignActiveNotification,
        )
    };
    for (center, name, left) in [
        (&workspace, sleep, Left::Asleep),
        (&distributed, &*locked, Left::Locked),
        (&workspace, power_off, Left::LoggedOut),
        (&workspace, other_user, Left::OtherUser),
    ] {
        let on_left = on_left.clone();
        on_main(&mut observers, center, name, move || on_left(left));
    }
    observers
}

impl Presence for MacPresence {
    async fn next_event(&mut self) -> Option<PresenceEvent> {
        self.events.recv().await
    }

    fn seconds_since_input(&self) -> u64 {
        seconds_since_input()
    }
}

/// Posts the clock-change, zone-change and displays notifications to this process's own centers,
/// for the probe's self-test. Nothing outside the process sees them.
pub fn post_local_test_notifications() {
    let center = NSNotificationCenter::defaultCenter();
    let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: Foundation and AppKit's own constant strings.
    #[allow(unsafe_code)]
    let posts = unsafe {
        [
            (&center, NSSystemClockDidChangeNotification),
            (&center, NSSystemTimeZoneDidChangeNotification),
            (&workspace, NSWorkspaceScreensDidSleepNotification),
            (&workspace, NSWorkspaceScreensDidWakeNotification),
        ]
    };
    for (center, name) in posts {
        // SAFETY: no object and no user info.
        #[allow(unsafe_code)]
        unsafe {
            center.postNotificationName_object(name, None);
        }
    }
}

/// Posts "the Mac woke" to this process's own workspace center, so it takes the way of a real one
/// to everything that observes it, the one presence stream among them. Call it on the main thread
/// (`POST /rig/clock/<ms>`, spec 1291 slice 1a; a rig build only).
#[cfg(feature = "rig")]
pub fn rig_post_wake() {
    // SAFETY: AppKit's own constant string; no object and no user info.
    #[allow(unsafe_code)]
    unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .postNotificationName_object(NSWorkspaceDidWakeNotification, None);
    }
}

/// The presence stream's sender, for [`rig_event`].
#[cfg(feature = "rig")]
static RIG_EVENTS: std::sync::OnceLock<mpsc::UnboundedSender<PresenceEvent>> =
    std::sync::OnceLock::new();

/// Puts `event` on the one presence stream as if macOS had sent it: a lock is a notification every
/// app on the Mac hears, so a test never posts a real one (`POST /rig/presence/<event>`, spec 1291
/// slice 2c). Returns whether the stream was there.
#[cfg(feature = "rig")]
pub fn rig_event(event: PresenceEvent) -> bool {
    RIG_EVENTS.get().is_some_and(|tx| tx.send(event).is_ok())
}

/// Runs the current thread's run loop for `duration`, so notifications on the main queue are
/// delivered. For the probe and tests; the app's main thread already runs one.
pub fn run_loop_for(duration: Duration) {
    // SAFETY: `kCFRunLoopDefaultMode` is a constant CFString exported by CoreFoundation.
    #[allow(unsafe_code)]
    let mode = unsafe { core_foundation::runloop::kCFRunLoopDefaultMode };
    core_foundation::runloop::CFRunLoop::run_in_mode(mode, duration, false);
}

/// The Mac's time zone as an IANA name, such as `Europe/Madrid`, for the prompts that state it
/// (spec 27, R-9; spec 271, R-14).
pub fn zone_name() -> String {
    NSTimeZone::systemTimeZone().name().to_string()
}

/// The user's name as macOS has it, for the notes of a meeting (spec 1293, R-34).
pub fn user_name() -> String {
    NSFullUserName().to_string()
}

/// The first of the user's languages, as a tag such as `es-ES` (spec 1293, R-18).
pub fn mac_language() -> Option<String> {
    let first = NSLocale::preferredLanguages().firstObject();
    first.map(|tag| tag.to_string())
}

/// Wall time, the Mac's current zone and a Tokio timer. After a sleep the timer is late, which
/// the scheduler fixes by recomputing on `Woke` (design.md, "Why recompute on wake").
#[derive(Debug, Clone, Copy, Default)]
pub struct MacClock;

impl Zone for MacClock {
    fn offset_at(&self, at: UtcDateTime) -> UtcOffset {
        let date = NSDate::dateWithTimeIntervalSince1970(at.unix_timestamp() as f64);
        let seconds = NSTimeZone::systemTimeZone().secondsFromGMTForDate(&date);
        i32::try_from(seconds)
            .ok()
            .and_then(|s| UtcOffset::from_whole_seconds(s).ok())
            .unwrap_or(UtcOffset::UTC)
    }
}

impl Clock for MacClock {
    fn now(&self) -> UtcDateTime {
        UtcDateTime::now()
    }

    async fn sleep_until(&self, at: UtcDateTime) {
        let wait = at - self.now();
        if wait.is_positive() {
            tokio::time::sleep(wait.unsigned_abs()).await;
        }
    }
}
