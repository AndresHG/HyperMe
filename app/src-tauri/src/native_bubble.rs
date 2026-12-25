//! The native bubble's host (spec 391, slices 1, 1a, 1b, 3 and 6; D-8): whether it exists, where
//! it is, and what each of its events does. The Swift side only reports and draws (R-47); the
//! decisions are here, pure and tested with a fake bubble.
//!
//! A click opens or closes the quick sheet beside the bubble (slice 3, decided by the runtime
//! from the view on screen when it handles the click); a click in another app and the start of a
//! drag close it. Hover and a right-click go to `bubble` (the 400 ms label and the menu, slice
//! 1b). A drag end stays where it was let go, kept inside the usable area (`geometry::drop_at`,
//! #590), gliding in if it was let go partly outside, saved per screen
//! arrangement (`bubble_place`), and a screen change places the bubble again (slice 6).
//! Dictation statuses reach the bubble as its activity (`activity_for`), and "listening" only
//! from the Recording status, so nothing is ever sent to it between the hotkey's key-down and
//! recording start (R-52).

use std::time::Duration;

use hyperme_core::dictation::Status;
use hyperme_core::geometry::{self, Growth, PanelSide, Place, Point, Rect, Size};
use hyperme_core::waiting_mark::Sends;
use hyperme_platform::native_bubble::{Activity, Bubble, Event};

/// R-52: what a dictation status tells the bubble. "Listening" comes only from Recording (the
/// recorder has already started) and its countdown (#1233), "hands-free" from Locked (Hyper's pill
/// with ✕ and ✓, owner, 5 December 2026) and its countdown; "done" from a pasted or copied
/// dictation, "error" from a failed one; `None` leaves the bubble as it is.
pub fn activity_for(status: &Status) -> Option<Activity> {
    match status {
        Status::Recording
        | Status::Ending {
            hands_free: false, ..
        } => Some(Activity::Listening),
        Status::Locked
        | Status::Ending {
            hands_free: true, ..
        } => Some(Activity::HandsFree),
        Status::Transcribing | Status::Cleaning | Status::Pasting => Some(Activity::Working),
        Status::Done { .. } | Status::Copied { .. } => Some(Activity::Done),
        Status::Failed { .. } => Some(Activity::Error),
        Status::Idle => Some(Activity::Idle),
        _ => None,
    }
}

/// How long "done" shows before the bubble goes back to idle (the engine sends Idle at once).
pub const DONE_HOLD: Duration = Duration::from_millis(900);
/// How long "error" shows before idle: a little longer, so it is seen.
pub const ERROR_HOLD: Duration = Duration::from_millis(1500);

/// One activity to send to the bubble, after a delay. A later send cancels a delayed one that
/// has not gone yet (the runtime counts sends), so a new dictation is never turned idle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Send {
    pub activity: Activity,
    pub after: Duration,
}

/// Whether Hyper draws the dictation, so the pill shows no recording or plain working look
/// (spec 391, R-48 as proposed on 5 December 2026): only while it is on screen. A bubble created
/// but hidden ("Show while idle" off) stays hidden during a dictation, so the pill shows it.
pub fn draws_dictation(active: bool, shown: bool) -> bool {
    active && shown
}

/// A click on the hands-free pill's ✓ (`stop`) or ✕, with `last` the activity last sent to the
/// bubble: the command to run, only while that is still hands-free. Esc cancels in any phase of a
/// dictation, so a ✕ that lands after Locked ended (a late click, or one queued while the words
/// went off to be transcribed) must not throw the dictation away (review of PR 515).
pub fn hands_free_press(stop: bool, last: Option<Activity>) -> Option<bool> {
    (last == Some(Activity::HandsFree)).then_some(stop)
}

/// Whether a send still applies when its turn on the main thread comes: an immediate one always
/// does (they all come from the one status task, in order); a held-back one only while no newer
/// send was made since (`sent` was the count when it was made, `now` the count now).
pub fn still_applies(send: Send, sent: u64, now: u64) -> bool {
    send.after.is_zero() || sent == now
}

/// The bubble's activity across one run of the status loop (review of PR 429): it follows each
/// status as `activity_for` says; idle right after done or error is held back so they show
/// briefly; and when the loop ends (the engine's task is gone) a bubble left in any other state
/// goes back to idle at once, so it never looks busy when nothing records.
#[derive(Debug, Default)]
pub struct ActivityFollower {
    last: Option<Activity>,
}

impl ActivityFollower {
    /// What to send for this status, if it changes anything.
    pub fn status(&mut self, status: &Status) -> Option<Send> {
        let next = activity_for(status)?;
        if self.last == Some(next) {
            return None;
        }
        let after = match (self.last, next) {
            (Some(Activity::Done), Activity::Idle) => DONE_HOLD,
            (Some(Activity::Error), Activity::Idle) => ERROR_HOLD,
            _ => Duration::ZERO,
        };
        self.last = Some(next);
        Some(Send {
            activity: next,
            after,
        })
    }

    /// What to send once the loop has ended: idle at once, unless the bubble already is.
    pub fn ended(&mut self) -> Option<Send> {
        let busy = self.last.is_some_and(|a| a != Activity::Idle);
        busy.then(|| {
            self.last = Some(Activity::Idle);
            Send {
                activity: Activity::Idle,
                after: Duration::ZERO,
            }
        })
    }
}

/// The black pill of the recording that runs (spec 1364): decided when it starts and when it turns
/// hands-free, from where Hyper is and whether something is open, and moved again only when Hyper
/// is put somewhere else (R-8).
#[derive(Debug, Default)]
pub struct RecordingPill {
    now: Option<(Activity, bool, Rect)>,
}

impl RecordingPill {
    pub const fn new() -> Self {
        Self { now: None }
    }

    /// The rectangle that goes with `activity`; none when nothing records or Hyper is hidden.
    /// `open`: a panel or a card is on screen ([`crate::pill::stays`]).
    pub fn activity(&mut self, activity: Activity, spot: Option<Spot>, open: bool) -> Option<Rect> {
        self.now = spot
            .filter(|_| activity.listens())
            .map(|spot| (activity, open, pill_from_cell(activity, spot, open)));
        self.now.map(|(_, _, pill)| pill)
    }

    /// Hyper was put at `spot`: the same activity again with its new rectangle, when it changed.
    /// Nothing once the recording is over.
    pub fn moved(&mut self, spot: Spot) -> Option<(Activity, Rect)> {
        let (activity, open, last) = self.now?;
        let pill = pill_from_cell(activity, spot, open);
        self.now = Some((activity, open, pill));
        (pill != last).then_some((activity, pill))
    }
}

/// The pill's rectangle from the cell's bottom-left corner, y up, as Swift adds it to the panel's
/// frame wherever that is.
fn pill_from_cell(activity: Activity, spot: Spot, open: bool) -> Rect {
    let cell = spot.place.cell();
    let pill = geometry::dictation_pill(cell, spot.area, activity == Activity::HandsFree, open);
    Rect {
        x: pill.x - cell.x,
        y: cell.bottom() - pill.bottom(),
        ..pill
    }
}

/// The bubble's voice level gate: at most 30 levels a second, and only while listening; never
/// before the Recording status (so never on the key-down path). The level is the pill's own
/// 0 to 1 number, never audio.
#[derive(Debug, Default)]
pub struct LevelGate {
    last: Option<std::time::Instant>,
}

/// At most 30 a second.
pub const LEVEL_EVERY: Duration = Duration::from_micros(1_000_000 / 30 + 1);

impl LevelGate {
    /// The level to send now, if any.
    pub fn level(&mut self, listening: bool, level: f32, now: std::time::Instant) -> Option<f32> {
        if !listening || !level.is_finite() {
            return None;
        }
        if self
            .last
            .is_some_and(|last| now.duration_since(last) < LEVEL_EVERY)
        {
            return None;
        }
        self.last = Some(now);
        Some(level.clamp(0.0, 1.0))
    }
}

use crate::bubble_place::Places;
use crate::sheet_panel::Close;

/// Where the bubble is, in top-left logical points, with the usable area of its screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub place: Place,
    pub area: Rect,
}

/// The screens as the app sees them: usable areas in top-left logical points (an auto-hidden
/// Dock's band already kept out, `bubble_place::clear_of_dock`), which one is the main screen,
/// and the main screen's full height (AppKit's coordinates flip on it).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Screens {
    pub areas: Vec<Rect>,
    /// The screens' full frames, same order: the arrangement a place is saved for.
    pub frames: Vec<Rect>,
    pub main: usize,
    pub main_height: f64,
}

impl Screens {
    /// The default place: the bottom centre of the main screen (R-1, R-11). `None` with no
    /// screen.
    pub fn start(&self) -> Option<Spot> {
        let area = *self.areas.get(self.main).or(self.areas.first())?;
        Some(Spot {
            place: Place::bottom_centre(area),
            area,
        })
    }

    /// Where the bubble goes for this arrangement (R-9): the place saved for it, else the bottom
    /// centre of the main screen.
    pub fn restored(&self, places: &Places) -> Option<Spot> {
        match places.place_for(&self.frames, &self.areas) {
            Some((index, place)) => Some(Spot {
                place,
                area: self.areas[index],
            }),
            None => self.start(),
        }
    }
}

/// A top-left origin of a `height` tall frame, as AppKit's bottom-left one.
pub fn to_appkit(origin: Point, height: f64, main_height: f64) -> (f64, f64) {
    (origin.x, main_height - origin.y - height)
}

/// An AppKit bottom-left origin of a `height` tall frame, as a top-left one.
pub fn from_appkit(x: f64, y: f64, height: f64, main_height: f64) -> Point {
    Point {
        x,
        y: main_height - y - height,
    }
}

/// R-9: the glide into a place (from a drop partly outside, or Reset position).
pub const GLIDE_MS: u32 = 180;

/// What the app does for one event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Nothing,
    /// The pointer came onto the bubble: the 400 ms label timer starts (R-3, `bubble`).
    Hovered,
    /// The pointer left: the label goes.
    Unhovered,
    /// A right-click or Control-click at this AppKit point: the menu (R-5, `bubble`).
    Menu((f64, f64)),
    /// A click (R-4): the runtime opens or closes the sheet, deciding from the view on screen
    /// when it handles it (issue 410), not here. The label goes.
    Clicked,
    /// Closes the sheet if it is still open (R-26, R-43); a drag start also takes the label.
    CloseSheet(Close),
    /// The bubble glides to this place: where it was let go, kept inside (R-9, #590), saved for
    /// the arrangement; or the bottom centre on Reset position (R-11), whose saved place is
    /// forgotten.
    Glide(Spot),
    /// Put the bubble here, at once.
    Place(Spot),
    /// The bubble stays where it is, said again in AppKit's points for the screens as they are
    /// now: a change of the main screen's height (a resolution, "More space") shifts every AppKit
    /// point while the top-left places stay the same (review of PR 513). At once, and an open
    /// sheet stays open.
    Reaffirm(Spot),
    /// The hands-free pill's ✓ (`stop`) or ✕: the same command as the web pill's buttons
    /// (`runtime::pill_hands_free`, #167 AC-4).
    HandsFree {
        stop: bool,
    },
}

/// AC-21: the action for `event` with the bubble at `spot`; `busy` while a dictation records or
/// works. Takes no lock and runs no effect; the host applies the action after the Swift callback
/// has returned.
pub fn on_event(
    event: Event,
    spot: Spot,
    screens: &Screens,
    places: &Places,
    busy: bool,
) -> Action {
    match event {
        Event::Entered => Action::Hovered,
        Event::Left => Action::Unhovered,
        Event::RightClick { x, y } => Action::Menu((x, y)),
        Event::Click => Action::Clicked,
        Event::ClickedOutside => Action::CloseSheet(Close::Outside),
        Event::Cancel => Action::HandsFree { stop: false },
        Event::Finish => Action::HandsFree { stop: true },
        Event::DragStarted => Action::CloseSheet(Close::Drag),
        // R-7: the bubble is not dragged during a dictation (Swift starts none); if one ends
        // anyway it goes back, so the pill stays beside it, and nothing is saved.
        Event::DragEnded { .. } if busy => Action::Place(spot),
        Event::DragEnded {
            frame: (x, y, w, h),
            ..
        } => {
            // The panel's centre where it was let go, in top-left points.
            let origin = from_appkit(x, y, h, screens.main_height);
            let centre = Point {
                x: origin.x + w / 2.0,
                y: origin.y + h / 2.0,
            };
            match geometry::drop_at(centre, &screens.areas) {
                Some((index, place)) => Action::Glide(Spot {
                    place,
                    area: screens.areas[index],
                }),
                // No screen to drop on: back to Rust's place, which stays the one that decides
                // where the bubble is (review of PR 513).
                None => Action::Place(spot),
            }
        }
        Event::ScreensChanged => {
            // The place saved for the new arrangement, if any; else the bubble stays where it is
            // while its screen does; else the main screen's bottom centre.
            let saved = places
                .place_for(&screens.frames, &screens.areas)
                .map(|(index, place)| Spot {
                    place,
                    area: screens.areas[index],
                });
            let still_there = screens
                .areas
                .iter()
                .any(|area| *area == spot.area && area.holds(&spot.place.cell(), 0.0));
            let next = match saved {
                Some(saved) => Some(saved),
                None if still_there => None,
                None => screens.start(),
            };
            match next {
                Some(next) if next != spot => Action::Place(next),
                _ => Action::Reaffirm(spot),
            }
        }
    }
}

/// What the bubble is told about the sheet (R-47, owner's rule of 4 December 2026): whether it is
/// open and, while open, where it lies from the bubble at `spot`, so Hyper can look at it.
pub fn sheet_command(showing: bool, spot: Option<Spot>) -> (bool, Option<PanelSide>) {
    let side = spot
        .filter(|_| showing)
        .map(|s| geometry::panel_side(s.place, s.area));
    (showing, side)
}

/// R-11: Reset position puts the bubble back at the main screen's bottom centre, gliding; not
/// during a dictation (R-7), whose pill is beside the bubble (review of PR 456).
pub fn reset(screens: &Screens, busy: bool) -> Action {
    match screens.start() {
        Some(start) if !busy => Action::Glide(start),
        _ => Action::Nothing,
    }
}

/// R-11 with the saved places (#587): a glide home forgets the place saved for this screen
/// arrangement, so the bottom centre is where the bubble comes back; other arrangements keep
/// theirs. During a dictation nothing moves and nothing is forgotten.
pub fn reset_with(places: &mut Places, screens: &Screens, busy: bool) -> Action {
    let action = reset(screens, busy);
    if matches!(action, Action::Glide(_)) {
        places.forget(&screens.frames);
    }
    action
}

/// Where building Hyper stands (#602). With no screen at launch (every display asleep) it waits
/// for one; a panel that cannot be made leaves the pill's bead for good (R-45).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    Waiting,
    Built,
    Bead,
}

/// What one try at building Hyper found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tried {
    /// No screen to place it on yet.
    NoScreens,
    /// The Swift panel could not be made.
    NoPanel,
    Made,
}

impl Build {
    pub fn after(tried: Tried) -> Build {
        match tried {
            Tried::NoScreens => Build::Waiting,
            Tried::NoPanel => Build::Bead,
            Tried::Made => Build::Built,
        }
    }
}

/// Why a try at building Hyper runs while it waits for a screen (#602).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// A screen change or a wake, or the end of a dictation that put a try off.
    Notified,
    /// The one delayed try after a notified try that still found no screen.
    Retry,
}

/// What a screen appearing does while building stands at `build`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Built or fallen back for good: nothing, so there is never a second panel (AC-3).
    Ignore,
    /// A dictation runs: the try waits for its end, so the dictation is never left half on the
    /// pill and half on a Hyper that missed its statuses.
    AfterDictation,
    Try,
}

pub fn on_screen_change(build: Build, busy: bool) -> Next {
    match build {
        Build::Built | Build::Bead => Next::Ignore,
        Build::Waiting if busy => Next::AfterDictation,
        Build::Waiting => Next::Try,
    }
}

/// How long after a notified try that found no screen the one retry comes: the display list can
/// lag the wake notifications (second review of PR 605).
pub const RETRY_AFTER: Duration = Duration::from_secs(2);

/// Whether a try is followed by one delayed retry: only a notified try that found no screen, so a
/// retry never schedules another and nothing polls.
pub fn retries_later(tried: Tried, cause: Cause) -> bool {
    tried == Tried::NoScreens && cause == Cause::Notified
}

/// Whether an action moves the bubble, so an open sheet, which opened beside the old place, is
/// closed first (review of PR 456). A drag already closed it at its start.
pub fn moves(action: &Action) -> bool {
    matches!(action, Action::Place(_) | Action::Glide(_))
}

/// The bubble's side of an action: only `place` (R-47), at once for [`Action::Place`] and with
/// the 180 ms glide for [`Action::Glide`].
pub fn command(action: &Action, bubble: &dyn Bubble, main_height: f64) {
    let (spot, glide) = match action {
        Action::Place(spot) | Action::Reaffirm(spot) => (spot, 0),
        Action::Glide(spot) => (spot, GLIDE_MS),
        _ => return,
    };
    let (x, y) = to_appkit(spot.place.origin, geometry::CELL, main_height);
    bubble.place(x, y, glide);
}

/// Slice 5 (R-12, D-16): what the mark changed, sent to the bubble: the waiting kind first, so
/// Hyper knows the icon when the ring's moment plays, then the ring. Nothing that did not
/// change is sent ([`hyperme_core::waiting_mark::Mark`] decides).
pub fn mark(sends: Sends, bubble: &dyn Bubble) {
    if let Some(kind) = sends.waiting {
        bubble.set_waiting(kind);
    }
    if let Some((on, breathe)) = sends.ring {
        bubble.set_ring(on, breathe);
    }
}

/// Where a pill or card of `size` goes beside the bubble, so it never covers it: 8 pt beyond
/// its cell, away from its edge (geometry's `Beside`, until slice 6b's `Alongside`).
pub fn beside(spot: Spot, size: (f64, f64)) -> (f64, f64) {
    let frame = geometry::grow_from(
        spot.place,
        spot.area,
        Size {
            width: size.0,
            height: size.1,
        },
        Growth::Beside,
    );
    (frame.x.round(), frame.y.round())
}

/// How tall a card beside the bubble at `spot` may be, in points: the room there on the bubble's
/// own screen, as [`beside`] places it (review of PR 451; spec 381 R-7).
pub fn card_room(spot: Spot) -> f64 {
    geometry::room(spot.place, spot.area, Growth::Beside).height
}

#[cfg(target_os = "macos")]
pub mod mac {
    //! The native bubble in the running app: created in setup on the main thread, its events
    //! queued by the Swift callback and handled on the async runtime.

    use std::cell::Cell;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    use hyperme_platform::native_bubble::macos::NativeBubble;
    use hyperme_platform::native_bubble::{Bubble, Event};
    use hyperme_platform::presence::{self, MacPresence, Observers};
    use tauri::AppHandle;

    use super::{Action, Build, Cause, Next, Screens, Spot, Tried};
    use crate::bubble_place::{self, Dock, DockSide, Places};
    use hyperme_core::geometry::Rect;
    use hyperme_core::hyper_signals::{self, Awake};
    use hyperme_core::scheduler::PresenceEvent;

    thread_local! {
        /// The bubble, on the main thread only (it holds a `MainThreadMarker`).
        static NATIVE: Cell<Option<NativeBubble>> = const { Cell::new(None) };
        /// Where building the bubble stands (#602), on the main thread only.
        static BUILD: Cell<Build> = const { Cell::new(Build::Waiting) };
        /// The screen watch while the bubble waits for a screen (#602).
        static WATCH: Cell<Option<Observers>> = const { Cell::new(None) };
        /// A try at building the bubble is under way (#602).
        static BUILDING: Cell<bool> = const { Cell::new(false) };
        /// What runs once the bubble is built (#602): "Reset position" in the menu.
        static WITH_BUBBLE: Cell<Option<WithBubble>> = const { Cell::new(None) };
    }
    /// What runs once the bubble is built.
    type WithBubble = Box<dyn FnOnce(&AppHandle)>;
    /// A screen appeared during a dictation: the try waits for its end (#602).
    static AFTER_DICTATION: AtomicBool = AtomicBool::new(false);
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    /// Whether anybody can see Hyper (spec 1276, R-4), kept while there is no bubble yet too.
    static AWAKE: Mutex<Awake> = Mutex::new(Awake::new());
    static SHOWN: AtomicBool = AtomicBool::new(false);
    static DRAGGING: AtomicBool = AtomicBool::new(false);
    static SPOT: Mutex<Option<Spot>> = Mutex::new(None);
    /// The saved places (R-9), read once at install and written on each drop and reset.
    static PLACES: Mutex<Places> = Mutex::new(Places::empty());
    /// The count of saves made, and the last one written to the file.
    static SAVES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static WRITTEN: Mutex<u64> = Mutex::new(0);

    /// The native bubble exists (macOS, once created): the pill's page draws no bead.
    pub fn active() -> bool {
        ACTIVE.load(Ordering::Relaxed)
    }

    /// Hyper is on screen and draws the dictation itself ([`super::draws_dictation`]).
    pub fn draws_dictation() -> bool {
        super::draws_dictation(
            ACTIVE.load(Ordering::Relaxed),
            SHOWN.load(Ordering::Relaxed),
        )
    }

    /// Shows or hides the bubble and records it: the one place that does, so whether Hyper or
    /// the pill draws a dictation, hands-free's ✕ and ✓ included, never drifts from what is on
    /// screen (`draws_dictation`; review of PR 515). Only the bubble's creation calls it today. A
    /// later caller that hides Hyper mid-dictation must run the current status through
    /// `pill::change_with` again, so the web pill's hands-free view (its ✕ and ✓) comes back.
    fn set_shown(bubble: &NativeBubble, show: bool) {
        bubble.show(show);
        SHOWN.store(show, Ordering::Relaxed);
    }

    /// Where the bubble is while it shows; `None` with no native bubble or while it is hidden.
    pub fn spot() -> Option<Spot> {
        if !SHOWN.load(Ordering::Relaxed) {
            return None;
        }
        *SPOT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Where the bubble is, or goes when it shows again; `None` before there is a native bubble.
    pub fn kept_spot() -> Option<Spot> {
        *SPOT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn set_spot(spot: Spot) {
        *SPOT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(spot);
    }

    /// Nobody can see the screen: asleep, locked, or its displays are off (spec 1291, "Away").
    pub fn away() -> bool {
        !awake().on()
    }

    /// A lost notification does not silence every alert (spec 1291): an old absence is set right by
    /// the Mac's own state. Not in a rig build, whose lock is pretend.
    pub fn check_away(app: &AppHandle) {
        if cfg!(feature = "rig") || !away() {
            return;
        }
        let quiet = last_event().map_or(Duration::MAX, |at| at.elapsed());
        if hyper_signals::missed_the_return(
            quiet,
            presence::screen_locked(),
            presence::displays_asleep(),
        ) {
            somebody_there(app);
        }
    }

    /// When the last presence event came.
    fn last_event() -> std::sync::MutexGuard<'static, Option<Instant>> {
        static LAST_EVENT: Mutex<Option<Instant>> = Mutex::new(None);
        LAST_EVENT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn awake() -> std::sync::MutexGuard<'static, Awake> {
        AWAKE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Starts the one stream of presence events (spec 1276, section 5) and tells Hyper what it needs
    /// of it; the events go on to the scheduler through what this returns, whether or not anybody
    /// reads them there. Once, from setup, on the main thread, where the observers must live.
    pub fn watch_presence(app: &AppHandle) -> MacPresence {
        let (presence, observers) = MacPresence::start();
        // They deliver on the main queue and stop when dropped: kept for the life of the app.
        std::mem::forget(observers);
        // The state at launch, which no notification says.
        for (true_now, event) in [
            (presence::screen_locked(), PresenceEvent::Locked),
            (presence::displays_asleep(), PresenceEvent::DisplaysOff),
        ] {
            if true_now {
                saw(app, event);
            }
        }
        let (tx, events) = tokio::sync::mpsc::unbounded_channel();
        let app = app.clone();
        tauri::async_runtime::spawn(hyper_signals::relay(
            presence,
            move |event| saw(&app, event),
            tx,
        ));
        MacPresence::relayed(events)
    }

    fn saw(app: &AppHandle, event: PresenceEvent) {
        // Before the answer changes: whoever it wakes must not find the event old.
        *last_event() = Some(Instant::now());
        if awake().event(event).is_some() {
            send_awake(app);
        }
    }

    /// The user pressed the dictation key or touched Hyper, so somebody is there, whatever the last
    /// notification said: a lost one cannot leave Hyper still for good. Any thread.
    pub fn somebody_there(app: &AppHandle) {
        let changed = awake().somebody_there();
        if changed.is_some() {
            send_awake(app);
        }
    }

    /// Sends the answer as it is when the main thread gets to it, so two sends never cross.
    fn send_awake(app: &AppHandle) {
        crate::tasks::alerts_changed();
        let _ = app.run_on_main_thread(|| {
            let on = awake().on();
            with_native(|b| b.set_awake(on));
        });
    }

    /// Creates the bubble at the place saved for this screen arrangement or else the bottom
    /// centre of the main screen (R-9), shown when "Show while idle" is on. Call from setup, on
    /// the main thread, before the runtime first settles the pill. If the panel cannot be made,
    /// the pill's page draws the bead instead, as on Linux and Windows (R-45). With no screen yet
    /// (every display asleep at launch, #602) it waits, and builds the bubble when a screen
    /// appears. `with_bubble` runs once, on the main thread, when the bubble is built, now or
    /// later: what needs the bubble, such as "Reset position" in the menu.
    pub fn install(app: &AppHandle, with_bubble: impl FnOnce(&AppHandle) + 'static) {
        WITH_BUBBLE.with(|cell| cell.set(Some(Box::new(with_bubble))));
        let build = Build::after(try_build(app));
        BUILD.with(|cell| cell.set(build));
        match build {
            Build::Built => run_with_bubble(app),
            Build::Bead => {}
            Build::Waiting => {
                let app = app.clone();
                let watch = hyperme_platform::presence::watch_screens(move || {
                    screen_changed(&app, Cause::Notified)
                });
                WATCH.with(|cell| cell.set(Some(watch)));
            }
        }
    }

    /// Whether the bubble waits for a screen (#602), for the log once it is installed. Main
    /// thread.
    pub fn waiting() -> bool {
        BUILD.with(Cell::get) == Build::Waiting
    }

    fn run_with_bubble(app: &AppHandle) {
        if let Some(f) = WITH_BUBBLE.with(Cell::take) {
            f(app);
        }
    }

    /// A screen may have appeared (#602): builds the bubble while it waits, on the main thread.
    fn screen_changed(app: &AppHandle, cause: Cause) {
        // Never two tries at once, should AppKit post a watched notification inline while the
        // panel is made (second review of PR 605).
        if BUILDING.with(Cell::get) {
            return;
        }
        let busy = crate::runtime::bubble_now(app).busy;
        match super::on_screen_change(BUILD.with(Cell::get), busy) {
            Next::Ignore => return,
            Next::AfterDictation => {
                AFTER_DICTATION.store(true, Ordering::SeqCst);
                // The dictation may have ended between the read of `busy` and the store, its
                // `dictation_ended` finding nothing to do: then the try runs now (review of
                // 149cd81).
                if crate::runtime::bubble_now(app).busy
                    || !AFTER_DICTATION.swap(false, Ordering::SeqCst)
                {
                    return;
                }
            }
            Next::Try => {}
        }
        BUILDING.with(|cell| cell.set(true));
        let tried = try_build(app);
        BUILDING.with(|cell| cell.set(false));
        let build = Build::after(tried);
        BUILD.with(|cell| cell.set(build));
        if super::retries_later(tried, cause) {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(super::RETRY_AFTER).await;
                let handle = app.clone();
                let _ = handle.run_on_main_thread(move || screen_changed(&app, Cause::Retry));
            });
        }
        if build == Build::Waiting {
            return;
        }
        // Built or fallen back for good: nothing more to watch. Dropped on a later turn of the
        // main thread, outside the notification's block; `run_on_main_thread` runs at once when
        // called on the main thread, so it is called from a task.
        let handle = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = handle.run_on_main_thread(|| drop(WATCH.with(Cell::take)));
        });
        if build == Build::Built {
            tracing::info!("a screen appeared: Hyper built");
            // It is lit: with no screen at launch, `displays_asleep` said the displays were off.
            saw(app, PresenceEvent::DisplaysOn);
            run_with_bubble(app);
            crate::runtime::bubble_built(app);
            crate::waiting_mark::resend(app);
        }
    }

    /// The dictation ended (its Idle status): a try put off by it runs now (#602). Any thread.
    pub fn dictation_ended(app: &AppHandle) {
        if AFTER_DICTATION.swap(false, Ordering::SeqCst) {
            let handle = app.clone();
            let app = app.clone();
            let _ = handle.run_on_main_thread(move || screen_changed(&app, Cause::Notified));
        }
    }

    /// "Show while idle", as the config has it now (on when it cannot be read).
    fn show_while_idle(app: &AppHandle) -> bool {
        crate::runtime::config(app)
            .ok()
            .as_deref()
            .is_none_or(|c| c.dictation.show_while_idle)
    }

    /// One try at building the bubble, on the main thread.
    fn try_build(app: &AppHandle) -> Tried {
        let Some(screens) = screens(app) else {
            return Tried::NoScreens;
        };
        let places = load_places(app);
        let Some(start) = screens.restored(&places) else {
            return Tried::NoScreens;
        };
        *PLACES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = places;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Event>();
        // The callback only queues: no lock, no effect (AC-21).
        let Some(bubble) = NativeBubble::create(Box::new(move |event| {
            let _ = tx.send(event);
        })) else {
            return Tried::NoPanel;
        };
        set_spot(start);
        super::command(&Action::Place(start), &bubble, screens.main_height);
        bubble.set_awake(awake().on());
        set_shown(&bubble, show_while_idle(app));
        NATIVE.with(|cell| cell.set(Some(bubble)));
        ACTIVE.store(true, Ordering::Relaxed);
        #[cfg(feature = "gate391")]
        crate::gate391::install(app, &bubble);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(event) = rx.recv().await {
                handle(&app, event);
            }
        });
        Tried::Made
    }

    /// Runs `f` with the bubble, on the main thread only (the dictation's activity, the gate's
    /// focus checks).
    pub fn with_native(f: impl FnOnce(&NativeBubble)) {
        NATIVE.with(|cell| {
            if let Some(bubble) = cell.get() {
                f(&bubble);
            }
        });
    }

    /// The gate's runs put the bubble in the middle of the main screen's usable area, away from
    /// the owner's own HyperMe at the bottom centre, and Rust knows it is there, so the sheet
    /// opens beside it.
    #[cfg(feature = "gate391")]
    pub fn gate_centre(app: &AppHandle, bubble: &NativeBubble) {
        use hyperme_core::geometry::{self, Edge, Place, Point};
        let Some(screens) = screens(app) else {
            return;
        };
        let Some(start) = screens.start() else {
            return;
        };
        let area = start.area;
        let half = geometry::CELL / 2.0;
        let centre = area.centre();
        let edge = geometry::drop_at(centre, &screens.areas).map_or(Edge::Bottom, |(_, p)| p.edge);
        let spot = Spot {
            place: Place {
                edge,
                origin: Point {
                    x: (centre.x - half).round(),
                    y: (centre.y - half).round(),
                },
            },
            area,
        };
        set_spot(spot);
        super::command(&Action::Place(spot), bubble, screens.main_height);
    }

    /// Sends what the mark changed (slice 5), on the main thread; nothing without a native
    /// bubble (Linux and Windows keep today's dot). Only queues (on the main thread it runs at
    /// once, touching nothing but the bubble), so the caller may hold the mark's lock.
    pub fn send_mark(app: &AppHandle, sends: hyperme_core::waiting_mark::Sends) {
        if !active() || sends == hyperme_core::waiting_mark::Sends::default() {
            return;
        }
        let _ = app.run_on_main_thread(move || with_native(|bubble| super::mark(sends, bubble)));
    }

    /// Tells the bubble whether the sheet is open (R-47), as it is when the main thread runs
    /// this, so updates queued in either order end the same way: while it is open the bubble
    /// watches for a click in another app. Nothing without the native bubble.
    pub fn sync_sheet(app: &AppHandle) {
        if !active() {
            return;
        }
        let _ = app.run_on_main_thread(|| {
            let (open, side) = super::sheet_command(crate::runtime::sheet_showing(), spot());
            // Spec 1049 R-54: the native panel's side is the one Swift last placed it on.
            let side = crate::quick_panel::mac::side().filter(|_| open).or(side);
            NATIVE.with(|cell| {
                if let Some(bubble) = cell.get() {
                    #[cfg(feature = "rig")]
                    crate::rig::note_panel(crate::rig::PanelNote::HyperSide {
                        open,
                        side: side.map(|s| crate::quick_panel::side_name(s).to_owned()),
                    });
                    bubble.set_sheet_open(open, side);
                }
            });
        });
    }

    /// Spec 1049, slice 1: the rig's click on Hyper (`POST /rig/bubble-click`, `rig.rs`), the
    /// event Swift's callback queues for a click, handled by the same code. An end to end test
    /// opens the panel this way, with no pointer event posted.
    #[cfg(feature = "rig")]
    pub fn rig_click(app: &AppHandle) {
        handle(app, Event::Click);
    }

    /// The user drags Hyper: no alert rises meanwhile (spec 1291 R-6).
    pub fn dragging() -> bool {
        DRAGGING.load(Ordering::Relaxed)
    }

    fn handle(app: &AppHandle, event: Event) {
        #[cfg(feature = "gate391")]
        crate::gate391::event(app, event);
        // A click ends it too: were a drag's end ever lost, no alert would speak again.
        if matches!(
            event,
            Event::DragStarted | Event::DragEnded { .. } | Event::Click
        ) && DRAGGING.swap(matches!(event, Event::DragStarted), Ordering::Relaxed) != dragging()
        {
            crate::tasks::alerts_changed();
        }
        // Not the pointer's entry: Hyper can come under a pointer that nobody moves.
        if matches!(
            event,
            Event::Click | Event::RightClick { .. } | Event::DragStarted
        ) {
            somebody_there(app);
        }
        // A display plugged in again may come without `DisplaysOn`.
        if matches!(event, Event::ScreensChanged) && !presence::displays_asleep() {
            saw(app, PresenceEvent::DisplaysOn);
        }
        // Only a drag end and a screen change need the screens (review of PR 413).
        let screens = if matches!(event, Event::DragEnded { .. } | Event::ScreensChanged) {
            let Some(screens) = screens(app) else {
                // A drag ended with the screens unreadable: the bubble goes back to Rust's place,
                // never left where Rust does not know it is (review of PR 513).
                let spot = *SPOT
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if matches!(event, Event::DragEnded { .. })
                    && let (Some(spot), Some(height)) = (spot, main_height(app))
                {
                    place(app, Action::Place(spot), spot, height, false);
                }
                return;
            };
            screens
        } else {
            Screens::default()
        };
        let Some(spot) = *SPOT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        else {
            return;
        };
        let places = PLACES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        let busy = matches!(event, Event::DragEnded { .. }) && crate::runtime::bubble_now(app).busy;
        // Spec 1049 R-8: the native panel's drag ends where Hyper was let go; nothing moves.
        if let Event::DragEnded {
            frame: (x, y, w, h),
            ..
        } = event
        {
            let origin = super::from_appkit(x, y, h, screens.main_height);
            crate::quick_panel::mac::drag_ended(
                app,
                Rect {
                    x: origin.x,
                    y: origin.y,
                    width: w,
                    height: h,
                },
            );
        }
        let action = super::on_event(event, spot, &screens, &places, busy);
        match action {
            Action::Nothing => {}
            Action::Hovered => crate::bubble::mac::pointer_entered(app),
            Action::Unhovered => crate::bubble::mac::pointer_exited(app),
            Action::Menu(at) => crate::bubble::mac::right_clicked(app, at),
            Action::Clicked => {
                crate::bubble::mac::dismiss(app);
                // The gate checks focus on clicks too, so its copy only logs them.
                #[cfg(feature = "gate391")]
                if crate::gate391::on() && !crate::gate391::sheet_check() {
                    return;
                }
                // Click to the sheet's first frame (R-32), with `HYPERME_PERF_LOG` only.
                hyperme_platform::perf_marks::mark("click");
                crate::runtime::bubble_clicked(app);
            }
            Action::CloseSheet(cause) => {
                if cause == crate::sheet_panel::Close::Drag {
                    crate::bubble::mac::dismiss(app);
                    // Spec 1049 R-6: a drag no longer closes the native panel; it moves with
                    // Hyper. The web sheet still closes (R-17a).
                    if crate::quick_panel::mac::drag_started() {
                        return;
                    }
                }
                crate::runtime::close_sheet(app, cause);
            }
            Action::Glide(spot) => {
                save_place(app, &screens, spot);
                let dropped = matches!(event, Event::DragEnded { .. });
                place(app, action, spot, screens.main_height, dropped);
            }
            Action::Place(to) | Action::Reaffirm(to) => {
                // #1221: R-9 moving Hyper on its own is logged, so a click that lands where
                // Hyper was (the live rig's) can be told from one where it never was.
                if matches!(action, Action::Place(_)) && matches!(event, Event::ScreensChanged) {
                    tracing::info!(
                        "the screens changed: Hyper moved from {:?} in {:?} to {:?} in {:?} (R-9)",
                        spot.place.origin,
                        spot.area,
                        to.place.origin,
                        to.area
                    );
                }
                place(app, action, to, screens.main_height, false)
            }
            Action::HandsFree { stop } => {
                if let Some(stop) =
                    super::hands_free_press(stop, crate::runtime::bubble_activity_now())
                {
                    crate::runtime::pill_hands_free(app.clone(), stop);
                }
            }
        }
    }

    /// Records the bubble's new place and sends it, on the main thread. An open sheet closes
    /// first, once (it opened beside the old place). The pill's panel, which stays on screen at
    /// rest, follows to the bubble's side, so the menu popped from it opens on the bubble's
    /// screen (reviews of PR 456). `dropped`: the glide after a drag, which keeps the panel's side.
    fn place(app: &AppHandle, action: Action, spot: Spot, main_height: f64, dropped: bool) {
        // Spec 1049 (5.2): the native panel is Hyper's child and moves with it; it is placed
        // again inside the usable area once the move ends. The web sheet still closes.
        let native_open = crate::quick_panel::mac::is_open();
        if super::moves(&action) && !native_open {
            crate::runtime::close_sheet(app, crate::sheet_panel::Close::Moved);
        }
        set_spot(spot);
        let _ = app.run_on_main_thread(move || {
            NATIVE.with(|cell| {
                if let Some(bubble) = cell.get() {
                    super::command(&action, &bubble, main_height);
                }
            });
        });
        // Spec 1364 R-8: after the place, so the pill is drawn for where Hyper now is.
        crate::runtime::pill_moved(app, spot);
        crate::runtime::bubble_moved(app);
        if native_open {
            let glide = if matches!(action, Action::Glide(_)) {
                super::GLIDE_MS
            } else {
                0
            };
            crate::quick_panel::mac::bubble_moved(app, spot.place.cell(), glide, dropped);
        }
    }

    /// R-11: "Reset position" in the menu puts the bubble back at the bottom centre of the main
    /// screen, gliding, and forgets the place saved for this screen arrangement; nothing during
    /// a dictation. Run on a task: the menu's handler is on the main thread, and reading the
    /// screens and writing the file belong off it.
    pub fn reset_position(app: &AppHandle) {
        if !active() {
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let Some(screens) = screens(&app) else {
                return;
            };
            let busy = crate::runtime::bubble_now(&app).busy;
            let action = edit_places(&app, |places| {
                let action = super::reset_with(places, &screens, busy);
                (action != Action::Nothing).then_some(action)
            });
            if let Some(action @ Action::Glide(start)) = action {
                crate::bubble::mac::dismiss(&app);
                place(&app, action, start, screens.main_height, false);
            }
        });
    }

    fn places_path(app: &AppHandle) -> std::path::PathBuf {
        crate::runtime::data_dir(app).join(bubble_place::FILE)
    }

    fn load_places(app: &AppHandle) -> Places {
        std::fs::read_to_string(places_path(app))
            .map(|text| Places::parse(&text))
            .unwrap_or_default()
    }

    /// Saves `spot` for the arrangement of `screens` (Reset position forgets it with
    /// `super::reset_with`, through `edit_places`).
    fn save_place(app: &AppHandle, screens: &Screens, spot: Spot) {
        edit_places(app, |places| {
            let index = screens.areas.iter().position(|a| *a == spot.area)?;
            places.put(&screens.frames, index, spot.place);
            Some(())
        });
    }

    /// Changes the saved places with `edit` and writes them when it answers `Some`; `None`
    /// leaves the file as it is. The file is written on a blocking task, atomically (a temporary
    /// file renamed over it), and a write older than the last one written is skipped, so saves
    /// never land out of order (review of PR 456).
    fn edit_places<T>(app: &AppHandle, edit: impl FnOnce(&mut Places) -> Option<T>) -> Option<T> {
        let (answer, text, seq) = {
            let mut places = PLACES
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let answer = edit(&mut places)?;
            (
                answer,
                places.to_json(),
                SAVES.fetch_add(1, Ordering::SeqCst) + 1,
            )
        };
        let path = places_path(app);
        tauri::async_runtime::spawn_blocking(move || {
            let mut written = WRITTEN
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if seq <= *written {
                return;
            }
            match hyperme_platform::whole_file::write_atomically(&path, &text) {
                Ok(()) => *written = seq,
                Err(error) => tracing::warn!("could not save the bubble's place: {error}"),
            }
        });
        Some(answer)
    }

    /// The main screen's full height in logical points (AppKit's coordinates flip on it).
    pub fn main_height(app: &AppHandle) -> Option<f64> {
        let main = app.primary_monitor().ok()??;
        Some(f64::from(main.size().height) / main.scale_factor())
    }

    /// The screens in top-left logical points, as `runtime::card_origin` reads them.
    pub(crate) fn screens(app: &AppHandle) -> Option<Screens> {
        let main = app.primary_monitor().ok()??;
        let monitors = app.available_monitors().ok()?;
        let logical = |m: &tauri::Monitor| {
            let scale = m.scale_factor();
            let area = m.work_area();
            Rect {
                x: f64::from(area.position.x) / scale,
                y: f64::from(area.position.y) / scale,
                width: f64::from(area.size.width) / scale,
                height: f64::from(area.size.height) / scale,
            }
        };
        let main_index = monitors
            .iter()
            .position(|m| m.position() == main.position() && m.size() == main.size())
            .unwrap_or(0);
        let frame = |m: &tauri::Monitor| {
            let scale = m.scale_factor();
            Rect {
                x: f64::from(m.position().x) / scale,
                y: f64::from(m.position().y) / scale,
                width: f64::from(m.size().width) / scale,
                height: f64::from(m.size().height) / scale,
            }
        };
        let areas: Vec<Rect> = monitors.iter().map(logical).collect();
        let frames: Vec<Rect> = monitors.iter().map(frame).collect();
        let areas = bubble_place::clear_of_dock(&frames, &areas, main_index, dock());
        let hides = hyperme_platform::native_bubble::macos::menu_bar_hides();
        Some(Screens {
            areas: bubble_place::clear_of_menu_bar(&frames, &areas, hides),
            frames,
            main: main_index,
            main_height: f64::from(main.size().height) / main.scale_factor(),
        })
    }

    /// The Dock's side, auto-hide and icon size, read from its settings.
    fn dock() -> Option<Dock> {
        let prefs = hyperme_platform::native_bubble::macos::dock_prefs();
        let side = match prefs.orientation.as_deref() {
            Some("left") => DockSide::Left,
            Some("right") => DockSide::Right,
            _ => DockSide::Bottom,
        };
        // macOS's own default icon size when the setting was never changed.
        let tile = prefs.tile.unwrap_or(48.0);
        Some(Dock {
            side,
            auto_hide: prefs.auto_hide,
            tile: Dock::tile_with_magnification(tile, prefs.magnification, prefs.large),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use hyperme_core::geometry::Edge;
    use hyperme_platform::native_bubble::WaitingKind;

    use super::*;

    /// AC-12, D-16: a change of what waits sends exactly one waiting command, kind before ring;
    /// the same state again sends nothing; a look at Waiting clears it with one command each.
    #[test]
    fn a_change_of_what_waits_sends_one_command_and_repeats_none() {
        use hyperme_core::waiting_mark::{Group, Mark, Unseen};
        let bubble = Fake::default();
        let mut state = Mark::default();
        mark(state.update(&[]), &bubble);
        assert!(bubble.0.borrow().is_empty(), "nothing waits: nothing sent");
        let items = [
            Unseen {
                key: "dictionary:a".into(),
                kind: WaitingKind::Other,
                group: Group::Waiting,
            },
            Unseen {
                key: "connector:g".into(),
                kind: WaitingKind::Connector,
                group: Group::Waiting,
            },
        ];
        mark(state.update(&items), &bubble);
        assert_eq!(*bubble.0.borrow(), ["waiting 3", "ring true true"]);
        bubble.0.borrow_mut().clear();
        mark(state.update(&items), &bubble);
        mark(state.update(&items), &bubble);
        assert!(bubble.0.borrow().is_empty(), "repeats send none");
        mark(state.look(Group::Waiting), &bubble);
        assert_eq!(*bubble.0.borrow(), ["waiting 0", "ring false false"]);
    }

    /// R-48 (review of PR 506): Hyper draws the dictation only while it is on screen; created
    /// but hidden, or never created (Linux, Windows, a failed create), the pill does.
    #[test]
    fn hyper_draws_the_dictation_only_while_it_shows() {
        assert!(draws_dictation(true, true));
        assert!(!draws_dictation(true, false));
        assert!(!draws_dictation(false, false));
        assert!(!draws_dictation(false, true));
    }

    /// R-48 (review of PR 506): never a dictation with nothing on screen. Whatever the pill no
    /// longer draws while Hyper shows, Hyper draws as listening or working, over every status.
    #[test]
    fn what_the_pill_stops_drawing_hyper_draws() {
        use crate::pill::{change_for, change_with, every_status};
        for status in every_status() {
            if change_with(&status, true) != change_for(&status) {
                let activity = activity_for(&status);
                assert!(
                    activity.is_some_and(|a| a.listens() || a == Activity::Working),
                    "{status:?}"
                );
            }
        }
        // Hands-free is Hyper's pill with its ✕ and ✓ (owner, 5 December 2026: "when I do the
        // double FN. It only works on the old pill. The new pill doesn't work").
        assert_ne!(
            change_with(&hyperme_core::dictation::Status::Locked, true),
            change_for(&hyperme_core::dictation::Status::Locked)
        );
        assert_eq!(
            activity_for(&hyperme_core::dictation::Status::Locked),
            Some(Activity::HandsFree)
        );
    }

    /// R-52: the bubble hears "listening" only from the Recording status (after the recorder has
    /// started), "working" while the words are processed, "done" for a pasted or copied
    /// dictation, "error" for a failed one and "idle" once it is over; other statuses change
    /// nothing.
    #[test]
    fn dictation_statuses_map_to_the_bubble_activity() {
        use hyperme_core::dictation::Status;
        assert_eq!(activity_for(&Status::Recording), Some(Activity::Listening));
        // Locked is hands-free: Hyper's pill with ✕ and ✓ (owner, 5 December 2026).
        assert_eq!(activity_for(&Status::Locked), Some(Activity::HandsFree));
        assert_eq!(activity_for(&Status::Transcribing), Some(Activity::Working));
        assert_eq!(activity_for(&Status::Cleaning), Some(Activity::Working));
        assert_eq!(activity_for(&Status::Pasting), Some(Activity::Working));
        let done = Status::Done {
            raw: false,
            via: None,
        };
        assert_eq!(activity_for(&done), Some(Activity::Done));
        assert_eq!(
            activity_for(&Status::Copied { raw: true }),
            Some(Activity::Done)
        );
        let failed = Status::Failed {
            message: "no network".into(),
            retry: true,
        };
        assert_eq!(activity_for(&failed), Some(Activity::Error));
        assert_eq!(activity_for(&Status::Idle), Some(Activity::Idle));
        assert_eq!(activity_for(&Status::Cancelled), None);
        assert_eq!(activity_for(&Status::NothingHeard), None);
        assert_eq!(activity_for(&Status::StillWorking), None);
    }

    /// What the bubble ends showing after `statuses` and the loop's end: a later send cancels a
    /// delayed one, as the runtime's count of sends does.
    fn final_activity(statuses: &[hyperme_core::dictation::Status], ends: bool) -> Vec<Send> {
        let mut follow = ActivityFollower::default();
        let mut sent: Vec<Send> = statuses.iter().filter_map(|s| follow.status(s)).collect();
        if ends {
            sent.extend(follow.ended());
        }
        sent
    }

    /// Review of PR 429 and the coordinator's ask: every status sequence ends idle; done and
    /// error show briefly first (idle is held back), a cancelled one and a loop that ends
    /// mid-dictation go idle at once.
    #[test]
    fn every_dictation_ends_idle_with_done_and_error_shown_briefly() {
        use hyperme_core::dictation::Status;
        let done = Status::Done {
            raw: false,
            via: None,
        };
        let failed = Status::Failed {
            message: "x".into(),
            retry: false,
        };
        let now = Duration::ZERO;
        let send = |activity, after| Send { activity, after };
        assert_eq!(
            final_activity(
                &[
                    Status::Recording,
                    Status::Transcribing,
                    Status::Pasting,
                    done.clone(),
                    Status::Idle
                ],
                true
            ),
            [
                send(Activity::Listening, now),
                send(Activity::Working, now),
                send(Activity::Done, now),
                send(Activity::Idle, DONE_HOLD),
            ]
        );
        assert_eq!(
            final_activity(
                &[
                    Status::Recording,
                    Status::Transcribing,
                    failed.clone(),
                    Status::Idle
                ],
                true
            )
            .last(),
            Some(&send(Activity::Idle, ERROR_HOLD))
        );
        let sequences: Vec<(Vec<Status>, bool)> = vec![
            (
                vec![Status::Recording, Status::Cancelled, Status::Idle],
                true,
            ),
            (
                vec![Status::Recording, Status::Locked, Status::Transcribing],
                true,
            ),
            (vec![Status::Recording, done.clone()], true),
            (vec![Status::Recording, failed.clone()], true),
            (
                vec![done.clone(), Status::Idle, Status::Recording, Status::Idle],
                false,
            ),
            (
                vec![Status::Recording, Status::NothingHeard, Status::Idle],
                false,
            ),
        ];
        for (statuses, ends) in sequences {
            let sent = final_activity(&statuses, ends);
            assert_eq!(
                sent.last().map(|s| s.activity),
                Some(Activity::Idle),
                "{statuses:?}"
            );
        }
        // A loop that ends mid-dictation goes idle at once, and only once.
        let mut follow = ActivityFollower::default();
        follow.status(&Status::Recording);
        assert_eq!(follow.ended(), Some(send(Activity::Idle, now)));
        assert_eq!(follow.ended(), None);
        assert_eq!(ActivityFollower::default().ended(), None);
    }

    /// Review of PR 462: done shows even though idle is sent straight after it (an immediate send
    /// always applies), and a held-back idle is dropped once a newer send was made.
    #[test]
    fn only_a_held_back_send_can_be_overtaken() {
        let done = Send {
            activity: Activity::Done,
            after: Duration::ZERO,
        };
        let held = Send {
            activity: Activity::Idle,
            after: DONE_HOLD,
        };
        assert!(
            still_applies(done, 1, 2),
            "idle was counted before done reached Swift"
        );
        assert!(still_applies(held, 2, 2));
        assert!(!still_applies(held, 2, 3), "a new recording came meanwhile");
    }

    /// The voice level reaches the bubble at most 30 times a second, only while listening, as
    /// a 0 to 1 number.
    #[test]
    fn the_level_is_sent_at_most_30_times_a_second_while_listening() {
        let start = std::time::Instant::now();
        let mut gate = LevelGate::default();
        assert_eq!(gate.level(false, 0.5, start), None, "not before listening");
        let sent = (0..100)
            .filter(|i| {
                let now = start + Duration::from_millis(10 * i);
                gate.level(true, 0.5, now).is_some()
            })
            .count();
        assert!(sent <= 30, "{sent} in one second");
        assert!(sent >= 25, "{sent} in one second");
        let mut gate = LevelGate::default();
        assert_eq!(gate.level(true, 1.7, start), Some(1.0));
        let later = start + Duration::from_secs(1);
        assert_eq!(gate.level(true, -0.2, later), Some(0.0));
        assert_eq!(gate.level(true, f32::NAN, later + LEVEL_EVERY), None);
    }

    /// Review of PR 451: the morning card's rows are fitted to the screen the bubble is on, the
    /// way the card is placed beside it: on a short second screen, the room above the bubble
    /// there (600 pt less the bubble's cell, the gap and both margins), not the main screen's.
    #[test]
    fn a_card_fits_the_room_beside_the_bubble_on_its_screen() {
        let short = Rect {
            x: 1512.0,
            y: 200.0,
            width: 1280.0,
            height: 600.0,
        };
        let spot = Spot {
            place: Place::bottom_centre(short),
            area: short,
        };
        let room = card_room(spot);
        assert_eq!(room, 600.0 - 12.0 - 96.0 - 8.0 - 12.0);
        // A card that tall placed beside the bubble stays on that screen.
        let (_, y) = beside(spot, (360.0, room));
        assert!(y >= short.y + 12.0, "{y}");
        // A bubble on the left edge has the screen's height less both margins.
        let left = Spot {
            place: Place {
                edge: Edge::Left,
                origin: hyperme_core::geometry::Point {
                    x: short.x + 12.0,
                    y: 400.0,
                },
            },
            area: short,
        };
        assert_eq!(card_room(left), 600.0 - 24.0);
    }

    /// A fake bubble that records every command.
    #[derive(Default)]
    struct Fake(RefCell<Vec<String>>);

    impl Bubble for Fake {
        fn is_native(&self) -> bool {
            true
        }
        fn show(&self, on: bool) {
            self.0.borrow_mut().push(format!("show {on}"));
        }
        fn place(&self, x: f64, y: f64, glide_ms: u32) {
            self.0
                .borrow_mut()
                .push(format!("place {x} {y} {glide_ms}"));
        }
        fn set_label(&self, text: Option<&str>) {
            self.0.borrow_mut().push(format!("label {text:?}"));
        }
        fn set_ring(&self, on: bool, breathe: bool) {
            self.0.borrow_mut().push(format!("ring {on} {breathe}"));
        }
        fn set_waiting(&self, kind: WaitingKind) {
            self.0.borrow_mut().push(format!("waiting {}", kind.raw()));
        }
        fn set_sheet_open(&self, open: bool, side: Option<PanelSide>) {
            self.0.borrow_mut().push(format!("sheet {open} {side:?}"));
        }
        fn set_activity(&self, activity: Activity, pill: Option<Rect>) {
            let pill = pill.map_or(String::new(), |p| {
                format!(" {} {} {} {}", p.x, p.y, p.width, p.height)
            });
            self.0
                .borrow_mut()
                .push(format!("activity {activity:?}{pill}"));
        }
        fn set_level(&self, level: f32) {
            self.0.borrow_mut().push(format!("level {level}"));
        }
        fn set_countdown(&self, left_s: u8) {
            self.0.borrow_mut().push(format!("countdown {left_s}"));
        }
        fn set_awake(&self, on: bool) {
            self.0.borrow_mut().push(format!("awake {on}"));
        }
    }

    /// A 1512 × 982 main screen with the menu bar (25 pt) and a Dock (44 pt).
    fn screens() -> Screens {
        Screens {
            areas: vec![Rect {
                x: 0.0,
                y: 25.0,
                width: 1512.0,
                height: 913.0,
            }],
            frames: vec![Rect {
                x: 0.0,
                y: 0.0,
                width: 1512.0,
                height: 982.0,
            }],
            main: 0,
            main_height: 982.0,
        }
    }

    fn start() -> Spot {
        screens().start().unwrap()
    }

    /// The first place is the bottom centre of the main screen, 12 pt above the Dock (R-1),
    /// sent to Swift in AppKit's bottom-left points.
    #[test]
    fn the_bubble_starts_at_the_bottom_centre_in_appkit_points() {
        let spot = start();
        assert_eq!(spot.place.edge, Edge::Bottom);
        assert_eq!(spot.place.origin, Point { x: 708.0, y: 830.0 });
        let fake = Fake::default();
        command(&Action::Place(spot), &fake, 982.0);
        // 982 - 830 - 96 = 56: the Dock's 44 pt plus the 12 pt margin.
        assert_eq!(*fake.0.borrow(), vec!["place 708 56 0".to_owned()]);
    }

    fn on(event: Event, spot: Spot) -> Action {
        on_event(event, spot, &screens(), &Places::default(), false)
    }

    /// AC-21, AC-11: a click is left to the runtime, which opens or closes the sheet from the
    /// view on screen when it handles it (issue 410); nothing is sent back to the bubble.
    #[test]
    fn a_click_goes_to_the_runtime_and_sends_the_bubble_nothing() {
        let action = on(Event::Click, start());
        assert_eq!(action, Action::Clicked);
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        assert!(fake.0.borrow().is_empty());
    }

    /// AC-1, AC-21, slice 1b: the pointer's entry and exit go to the hover label's timer, and a
    /// right-click (or Control-click) to the menu at the point the bubble reports; none sends the
    /// bubble a place.
    #[test]
    fn hover_and_right_click_go_to_the_label_and_the_menu() {
        assert_eq!(on(Event::Entered, start()), Action::Hovered);
        assert_eq!(on(Event::Left, start()), Action::Unhovered);
        let action = on(Event::RightClick { x: 756.0, y: 80.0 }, start());
        assert_eq!(action, Action::Menu((756.0, 80.0)));
        let fake = Fake::default();
        for action in [Action::Hovered, Action::Unhovered, action] {
            command(&action, &fake, 982.0);
        }
        assert!(fake.0.borrow().is_empty());
    }

    /// #167, spec 391 R-51 (owner, 5 December 2026: "when I do the double FN. It only works on
    /// the old pill. The new pill doesn't work"): the ✕ on Hyper's hands-free pill cancels and
    /// the ✓ finishes, as the web pill's buttons, and neither sends the bubble anything.
    #[test]
    fn the_hands_free_buttons_cancel_and_finish() {
        assert_eq!(
            on(Event::Cancel, start()),
            Action::HandsFree { stop: false }
        );
        let action = on(Event::Finish, start());
        assert_eq!(action, Action::HandsFree { stop: true });
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        assert!(fake.0.borrow().is_empty());
    }

    /// Review of PR 515: the ✕ and ✓ act only while the bubble still shows hands-free. A ✕ that
    /// lands after Transcribing (the dictation already sent) or at any other time does nothing,
    /// since Esc would cancel a dictation in any phase.
    #[test]
    fn a_late_hands_free_click_does_nothing() {
        use hyperme_core::dictation::Status;
        let hands_free = activity_for(&Status::Locked);
        assert_eq!(hands_free_press(false, hands_free), Some(false));
        assert_eq!(hands_free_press(true, hands_free), Some(true));
        for status in [
            Status::Recording,
            Status::Transcribing,
            Status::Cleaning,
            Status::Pasting,
            Status::Idle,
        ] {
            for stop in [false, true] {
                assert_eq!(
                    hands_free_press(stop, activity_for(&status)),
                    None,
                    "{status:?}"
                );
            }
        }
        assert_eq!(hands_free_press(false, None), None);
    }

    /// AC-11, R-26, R-43: a click in another app and the start of a drag close the sheet (the
    /// runtime does nothing when none is open), and send the bubble nothing.
    #[test]
    fn a_click_outside_and_a_drag_start_close_the_sheet() {
        assert_eq!(
            on(Event::ClickedOutside, start()),
            Action::CloseSheet(Close::Outside)
        );
        let action = on(Event::DragStarted, start());
        assert_eq!(action, Action::CloseSheet(Close::Drag));
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        assert!(fake.0.borrow().is_empty());
    }

    /// A drag end with the cell's top-left at `origin` (top-left points) on `screens`.
    fn let_go(origin: Point, screens: &Screens) -> Action {
        let (x, y) = to_appkit(origin, geometry::CELL, screens.main_height);
        let event = Event::DragEnded {
            frame: (x, y, geometry::CELL, geometry::CELL),
            screen: 1,
        };
        on_event(event, start(), screens, &Places::default(), false)
    }

    /// AC-21, R-9, #590 AC-2: a drag end near the left edge is kept inside through
    /// `geometry::drop_at` (12 pt in, not moved along the edge) and sends exactly one place command,
    /// with the 180 ms glide, in AppKit points.
    #[test]
    fn a_drag_end_is_kept_inside_and_glides_with_one_place_command() {
        // Let go partly past the left edge, a little below the middle.
        let action = let_go(Point { x: -20.0, y: 422.0 }, &screens());
        let want = Spot {
            place: Place {
                edge: Edge::Left,
                origin: Point { x: 12.0, y: 422.0 },
            },
            area: screens().areas[0],
        };
        assert_eq!(action, Action::Glide(want));
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        // 982 - 422 - 96 = 464.
        assert_eq!(*fake.0.borrow(), vec!["place 12 464 180".to_owned()]);
    }

    /// #590 AC-1: a drag end in the middle of the screen stays exactly where it was let go: one
    /// place command at the drop frame (a glide of no distance, so nothing visibly moves), and
    /// that is the place saved (`Glide` is the action that saves).
    #[test]
    fn a_drag_end_in_the_middle_stays_where_it_was_let_go() {
        let dropped = Point { x: 600.5, y: 300.0 };
        let action = let_go(dropped, &screens());
        let Action::Glide(spot) = action else {
            panic!("{action:?}");
        };
        assert_eq!(spot.place.origin, dropped);
        assert_eq!(spot.area, screens().areas[0]);
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        let (x, y) = to_appkit(dropped, geometry::CELL, 982.0);
        assert_eq!(*fake.0.borrow(), vec![format!("place {x} {y} 180")]);
    }

    /// R-7, review of PR 456: a drag that ends during a dictation puts the bubble back where it
    /// was, at once, so the pill stays beside it; it is not saved (only `Glide` is).
    #[test]
    fn a_drag_end_during_a_dictation_goes_back() {
        let (x, y) = to_appkit(Point { x: 100.0, y: 422.0 }, geometry::CELL, 982.0);
        let event = Event::DragEnded {
            frame: (x, y, geometry::CELL, geometry::CELL),
            screen: 1,
        };
        let action = on_event(event, start(), &screens(), &Places::default(), true);
        assert_eq!(action, Action::Place(start()));
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        assert_eq!(*fake.0.borrow(), vec!["place 708 56 0".to_owned()]);
    }

    /// AC-4 (moving half), R-9, R-10, R-48: on usable areas of 1512 × 913 and 1920 × 1050 pt side
    /// by side, a bubble let go in each corner, on each edge, at the centre, between the screens
    /// and off every screen lands where `geometry::drop_at` says (its clamp and tie rules are
    /// proved by `hyperme_core::geometry`'s own tests, such as
    /// `a_drop_in_a_corner_or_partly_off_screen_is_clamped_inside`), inside the usable area
    /// and 12 pt in; a drop in the middle stays there (#590 AC-1, AC-5); the sheet then opens 8 pt from it toward the screen's middle, and a pill
    /// and a card beside it, never over it and inside the area.
    #[test]
    fn every_place_let_go_is_kept_inside_and_things_grow_away_from_its_edge() {
        let small = screens().areas[0];
        let large = Rect {
            x: 1512.0,
            y: 0.0,
            width: 1920.0,
            height: 1050.0,
        };
        let both = Screens {
            areas: vec![small, large],
            frames: vec![screens().frames[0], large],
            main: 0,
            main_height: 982.0,
        };
        let half = geometry::CELL / 2.0;
        let mut drops = Vec::new();
        for area in [small, large] {
            let (l, r, t, b) = (area.x, area.right(), area.y, area.bottom());
            let (cx, cy) = (area.centre().x, area.centre().y);
            drops.extend([
                (l + 5.0, t + 5.0),
                (r - 5.0, t + 5.0),
                (l + 5.0, b - 5.0),
                (r - 5.0, b - 5.0),
                (cx, t + 20.0),
                (cx, b - 20.0),
                (l + 20.0, cy),
                (r - 20.0, cy),
                (cx, cy),
            ]);
        }
        // Between the two screens, and off every screen.
        drops.extend([
            (1512.0, 500.0),
            (-300.0, -300.0),
            (5000.0, 2000.0),
            (700.0, 5000.0),
        ]);
        for (x, y) in drops {
            let centre = Point { x, y };
            let action = let_go(
                Point {
                    x: x - half,
                    y: y - half,
                },
                &both,
            );
            let (index, place) = geometry::drop_at(centre, &both.areas).unwrap();
            let area = both.areas[index];
            assert_eq!(action, Action::Glide(Spot { place, area }), "at {x},{y}");
            let cell = place.cell();
            assert!(area.holds(&cell, geometry::MARGIN - 1e-9), "at {x},{y}");

            let sheet = crate::sheet_panel::frame(place, area);
            assert!(!sheet.overlaps(&cell), "sheet at {x},{y}");
            assert!(area.holds(&sheet, 0.0), "sheet at {x},{y}");
            // 8 pt from the bubble on the side the owner's rule gives (diagonally toward the
            // middle, or straight up or down from the middle of an edge).
            let gap = (sheet.x - cell.right())
                .max(cell.x - sheet.right())
                .max(sheet.y - cell.bottom())
                .max(cell.y - sheet.bottom());
            assert!(
                (gap - geometry::GAP).abs() <= 0.5,
                "sheet gap {gap} at {x},{y}"
            );

            let spot = Spot { place, area };
            for size in [crate::geometry::PILL_SIZE, (360.0, 200.0)] {
                let (fx, fy) = beside(spot, size);
                let frame = Rect {
                    x: fx,
                    y: fy,
                    width: size.0,
                    height: size.1,
                };
                assert!(!frame.overlaps(&cell), "{size:?} at {x},{y}");
                assert!(area.holds(&frame, 0.0), "{size:?} at {x},{y}");
            }
        }
    }

    /// R-9, slice 6: a screen change puts the bubble at the place saved for the new arrangement;
    /// with none saved, a bubble still on its screen stays, and one whose screen went (or changed
    /// size) goes back to the main screen's bottom centre, each with one place command at once.
    #[test]
    fn a_screen_change_uses_the_saved_place_else_keeps_or_resets() {
        assert_eq!(
            on(Event::ScreensChanged, start()),
            Action::Reaffirm(start())
        );
        let gone = Spot {
            place: Place {
                edge: Edge::Bottom,
                origin: Point {
                    x: 2000.0,
                    y: 900.0,
                },
            },
            area: Rect {
                x: 1512.0,
                y: 0.0,
                width: 1920.0,
                height: 1080.0,
            },
        };
        let action = on(Event::ScreensChanged, gone);
        assert_eq!(action, Action::Place(start()));
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        assert_eq!(*fake.0.borrow(), vec!["place 708 56 0".to_owned()]);

        // The owner left it top right on this arrangement before: it goes back there.
        let area = screens().areas[0];
        let saved = Place {
            edge: Edge::Top,
            origin: Point {
                x: area.right() - 12.0 - geometry::CELL,
                y: area.y + 12.0,
            },
        };
        let mut places = Places::default();
        places.put(&screens().frames, 0, saved);
        let action = on_event(Event::ScreensChanged, gone, &screens(), &places, false);
        assert_eq!(action, Action::Place(Spot { place: saved, area }));
        let already = Spot { place: saved, area };
        assert_eq!(
            on_event(Event::ScreensChanged, already, &screens(), &places, false),
            Action::Reaffirm(already)
        );
    }

    /// Review of PR 513: the main screen's height changed (a resolution, "More space") while a
    /// screen above keeps its top-left area: the bubble on it stays, said again at once in the
    /// new AppKit points, and an open sheet stays open.
    #[test]
    fn a_new_main_height_says_the_place_again_in_appkit_points() {
        let above = Rect {
            x: -200.0,
            y: -1415.0,
            width: 2560.0,
            height: 1415.0,
        };
        let taller = |main_height: f64| Screens {
            areas: vec![screens().areas[0], above],
            frames: vec![
                screens().frames[0],
                Rect {
                    y: -1440.0,
                    height: 1440.0,
                    ..above
                },
            ],
            main: 0,
            main_height,
        };
        let spot = Spot {
            place: geometry::drop_at(
                Point {
                    x: 1000.0,
                    y: -10.0,
                },
                &[above],
            )
            .unwrap()
            .1,
            area: above,
        };
        let action = on_event(
            Event::ScreensChanged,
            spot,
            &taller(1117.0),
            &Places::default(),
            false,
        );
        assert_eq!(action, Action::Reaffirm(spot));
        assert!(!moves(&action), "an open sheet stays open");
        let (before, after) = (Fake::default(), Fake::default());
        command(&action, &before, 982.0);
        command(&action, &after, 1117.0);
        let (x, y) = to_appkit(spot.place.origin, geometry::CELL, 1117.0);
        assert_eq!(*after.0.borrow(), vec![format!("place {x} {y} 0")]);
        assert_ne!(*before.0.borrow(), *after.0.borrow());
    }

    /// Review of PR 513: a drop Rust cannot place (no screen known) sends the bubble back to
    /// Rust's place, so Swift never keeps a place Rust does not know.
    #[test]
    fn a_drop_with_no_screen_goes_back_to_rusts_place() {
        let spot = start();
        let none = Screens {
            main_height: 982.0,
            ..Screens::default()
        };
        let action = on_event(
            Event::DragEnded {
                frame: (900.0, 500.0, geometry::CELL, geometry::CELL),
                screen: 1,
            },
            spot,
            &none,
            &Places::default(),
            false,
        );
        assert_eq!(action, Action::Place(spot));
    }

    /// Regression coverage for the owner's "the panel is being opened from the old position"
    /// (5 December 2026; passes on master too, the bug was in Swift, which reported a lagging
    /// frame): a drag to a new place, then a click. The drop's frame gives the new place,
    /// which is the spot when the click comes (events are handled in order), so the sheet
    /// anchors beside the new place, never the old.
    #[test]
    fn a_drag_then_a_click_opens_the_sheet_beside_the_new_place() {
        let screens = screens();
        let area = screens.areas[0];
        let old = start();
        // Dragged from the bottom centre up to the right edge, 300 pt from the top.
        let dropped = Point {
            x: area.right() - 60.0,
            y: 300.0,
        };
        let (x, y) = to_appkit(dropped, geometry::CELL, screens.main_height);
        let action = on_event(
            Event::DragEnded {
                frame: (x, y, geometry::CELL, geometry::CELL),
                screen: 1,
            },
            old,
            &screens,
            &Places::default(),
            false,
        );
        let Action::Glide(new) = action else {
            panic!("{action:?}");
        };
        assert_eq!(new.place.edge, Edge::Right);
        assert_ne!(new, old);
        // The click that follows is handled with the new spot.
        assert_eq!(
            on_event(
                Event::Click,
                new,
                &Screens::default(),
                &Places::default(),
                false
            ),
            Action::Clicked
        );
        let sheet = crate::sheet_panel::frame(new.place, new.area);
        let cell = new.place.cell();
        assert_eq!(sheet.right(), cell.x - geometry::GAP);
        assert!(
            sheet.y < cell.bottom() && cell.y < sheet.bottom(),
            "{sheet:?}"
        );
        let old_sheet = crate::sheet_panel::frame(old.place, old.area);
        assert_ne!(sheet, old_sheet);
        assert!(!sheet.overlaps(&cell));
    }

    /// Regression coverage around the bug of 5 December 2026 (R-9, R-10; passes on master too,
    /// the bug was in Swift): the owner's arrangement with two screens above and to
    /// the left of the built-in one (negative coordinates). A drop on the upper screen, reported
    /// in AppKit's bottom-left points, lands on that screen, and the sheet opens beside the
    /// bubble there, inside that screen. A place saved for a screen that is gone from the list
    /// gives the main screen's bottom centre.
    #[test]
    fn a_drop_on_a_screen_above_opens_the_sheet_there_and_a_gone_screen_resets() {
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        let screens = Screens {
            areas: vec![
                rect(0.0, 33.0, 1512.0, 884.0),
                rect(-5016.0, -1415.0, 2560.0, 1415.0),
                rect(-2456.0, -1415.0, 2560.0, 1415.0),
            ],
            frames: vec![
                rect(0.0, 0.0, 1512.0, 982.0),
                rect(-5016.0, -1440.0, 2560.0, 1440.0),
                rect(-2456.0, -1440.0, 2560.0, 1440.0),
            ],
            main: 0,
            main_height: 982.0,
        };
        // Let go near the bottom-right of the right-hand upper screen: its cell's top-left at
        // (-50, -150) top-left, which is (-50, 982 + 150 - 96) in AppKit's points.
        let (x, y) = to_appkit(
            Point {
                x: -50.0,
                y: -150.0,
            },
            geometry::CELL,
            982.0,
        );
        let action = on_event(
            Event::DragEnded {
                frame: (x, y, geometry::CELL, geometry::CELL),
                screen: 3,
            },
            screens.start().unwrap(),
            &screens,
            &Places::default(),
            false,
        );
        let Action::Glide(spot) = action else {
            panic!("{action:?}");
        };
        assert_eq!(spot.area, screens.areas[2]);
        assert_eq!(spot.place.edge, Edge::Bottom);
        let frame = crate::sheet_panel::frame(spot.place, spot.area);
        assert!(spot.area.holds(&frame, geometry::MARGIN), "{frame:?}");
        assert!(!frame.overlaps(&spot.place.cell()));
        assert_eq!(
            sheet_command(true, Some(spot)),
            (true, Some(PanelSide::UpLeft))
        );

        // Saved on the upper screen; with that screen gone (its area and frame both), the
        // bubble goes to the main screen's bottom centre, never off every screen.
        let mut places = Places::default();
        places.put(&screens.frames, 2, spot.place);
        assert_eq!(screens.restored(&places), Some(spot));
        let gone = Screens {
            areas: screens.areas[..2].to_vec(),
            frames: screens.frames[..2].to_vec(),
            ..screens.clone()
        };
        assert_eq!(gone.restored(&places), gone.start());
        let only_built_in = Screens {
            areas: screens.areas[..1].to_vec(),
            frames: screens.frames[..1].to_vec(),
            ..screens.clone()
        };
        assert_eq!(only_built_in.restored(&places), only_built_in.start());
    }

    /// Owner's rule of 4 December 2026: the bubble is told the sheet's side while it is open (up
    /// and left from the bottom-right corner, straight up from the bottom centre), and none when
    /// it is closed.
    #[test]
    fn the_bubble_is_told_where_the_open_sheet_lies() {
        let area = screens().areas[0];
        let corner = Spot {
            place: geometry::drop_at(
                Point {
                    x: area.right() - 1.0,
                    y: area.bottom() - 1.0,
                },
                &[area],
            )
            .unwrap()
            .1,
            area,
        };
        assert_eq!(
            sheet_command(true, Some(corner)),
            (true, Some(PanelSide::UpLeft))
        );
        assert_eq!(
            sheet_command(true, Some(start())),
            (true, Some(PanelSide::Above))
        );
        assert_eq!(sheet_command(false, Some(corner)), (false, None));
        assert_eq!(sheet_command(true, None), (true, None));
        let fake = Fake::default();
        let (open, side) = sheet_command(true, Some(corner));
        fake.set_sheet_open(open, side);
        assert_eq!(*fake.0.borrow(), vec!["sheet true Some(UpLeft)".to_owned()]);
    }

    /// R-11, R-7, review of PR 456, #590 AC-4: Reset position glides the bubble to the main
    /// screen's bottom centre with one place command, and does nothing during a dictation.
    #[test]
    fn reset_position_glides_home_but_not_during_a_dictation() {
        let action = reset(&screens(), false);
        assert_eq!(action, Action::Glide(start()));
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        assert_eq!(*fake.0.borrow(), vec!["place 708 56 180".to_owned()]);
        assert_eq!(reset(&screens(), true), Action::Nothing);
        assert_eq!(reset(&Screens::default(), false), Action::Nothing);
    }

    /// #587 (spec 391, R-11, #454): Reset position forgets the place saved for this screen
    /// arrangement, so the bubble comes back at the bottom centre next time, and keeps the places
    /// of other arrangements; during a dictation it forgets nothing.
    #[test]
    fn reset_position_forgets_only_this_arrangements_place() {
        let here = screens();
        let mut other = screens();
        other.frames.push(Rect {
            x: 1512.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        });
        other.areas.push(other.frames[1]);
        let corner = Place {
            edge: Edge::Bottom,
            origin: Point { x: 100.0, y: 830.0 },
        };
        let mut places = Places::default();
        places.put(&here.frames, 0, corner);
        places.put(&other.frames, 1, corner);
        assert_ne!(here.restored(&places), Some(start()));
        let elsewhere = other.restored(&places);
        assert_ne!(
            elsewhere,
            other.start(),
            "the other arrangement's own place"
        );

        assert_eq!(reset_with(&mut places, &here, true), Action::Nothing);
        assert_ne!(
            here.restored(&places),
            Some(start()),
            "kept during a dictation"
        );

        assert_eq!(
            reset_with(&mut places, &here, false),
            Action::Glide(start())
        );
        assert_eq!(here.restored(&places), Some(start()));
        assert_eq!(other.restored(&places), elsewhere);
    }

    /// Review of PR 456: what moves the bubble (Reset position, a screen change, a drop) closes
    /// an open sheet first (`Close::Moved`; the runtime closes it once); hover, menu and clicks
    /// do not.
    #[test]
    fn moving_the_bubble_closes_the_sheet_first() {
        let gone = Spot {
            place: Place {
                edge: Edge::Bottom,
                origin: Point {
                    x: 2000.0,
                    y: 900.0,
                },
            },
            area: Rect {
                x: 1512.0,
                y: 0.0,
                width: 1920.0,
                height: 1080.0,
            },
        };
        assert!(moves(&on(Event::ScreensChanged, gone)));
        assert!(moves(&reset(&screens(), false)));
        for action in [
            Action::Nothing,
            Action::Hovered,
            Action::Unhovered,
            Action::Menu((1.0, 2.0)),
            Action::Clicked,
            Action::CloseSheet(Close::Drag),
        ] {
            assert!(!moves(&action), "{action:?}");
        }
    }

    /// R-9: after a restart the bubble starts at the place saved for this arrangement, else at
    /// the main screen's bottom centre.
    #[test]
    fn the_bubble_starts_at_its_saved_place() {
        assert_eq!(screens().restored(&Places::default()), Some(start()));
        let area = screens().areas[0];
        let saved = Place {
            edge: Edge::Left,
            origin: Point { x: 12.0, y: 300.0 },
        };
        let mut places = Places::default();
        places.put(&screens().frames, 0, saved);
        assert_eq!(
            screens().restored(&places),
            Some(Spot { place: saved, area })
        );
    }

    /// Never covered (slice 1, until 6b): the pill and a card open 8 pt above a bottom-edge
    /// bubble, centred on it.
    #[test]
    fn the_pill_and_cards_open_beside_the_bubble_never_over_it() {
        let spot = start();
        let pill = beside(spot, (120.0, 32.0));
        assert_eq!(pill, (696.0, 830.0 - 8.0 - 32.0));
        let card = beside(spot, (360.0, 200.0));
        assert_eq!(card, (576.0, 830.0 - 8.0 - 200.0));
        let cell = spot.place.cell();
        for ((x, y), (w, h)) in [(pill, (120.0, 32.0)), (card, (360.0, 200.0))] {
            let frame = Rect {
                x,
                y,
                width: w,
                height: h,
            };
            assert!(!frame.overlaps(&cell));
        }
    }

    /// #602, AC-1 to AC-3: with no screen at launch HyperMe waits, and a screen appearing tries
    /// again (put off to the end of a dictation that runs); a panel that cannot be made falls
    /// back to the bead for good (R-45); once built or fallen back, a screen change does nothing,
    /// so there is never a second panel. A notified try that still finds no screen gets one
    /// delayed retry, and a retry none, so nothing polls.
    #[test]
    fn hyper_waits_for_a_screen_and_is_built_once() {
        let waiting = Build::after(Tried::NoScreens);
        assert_eq!(on_screen_change(waiting, false), Next::Try);
        assert_eq!(on_screen_change(waiting, true), Next::AfterDictation);
        for done in [Build::after(Tried::Made), Build::after(Tried::NoPanel)] {
            assert_eq!(on_screen_change(done, false), Next::Ignore, "{done:?}");
            assert_eq!(on_screen_change(done, true), Next::Ignore, "{done:?}");
        }
        assert_eq!(Build::after(Tried::NoPanel), Build::Bead);

        assert!(retries_later(Tried::NoScreens, Cause::Notified));
        assert!(!retries_later(Tried::NoScreens, Cause::Retry));
        assert!(!retries_later(Tried::Made, Cause::Notified));
        assert!(!retries_later(Tried::NoPanel, Cause::Notified));
    }

    /// AppKit's flip round-trips.
    #[test]
    fn appkit_points_round_trip() {
        let origin = Point { x: 10.0, y: 30.0 };
        let (x, y) = to_appkit(origin, 22.0, 982.0);
        assert_eq!(from_appkit(x, y, 22.0, 982.0), origin);
    }

    /// AC-20: the app links the bubble's Swift runtime from /usr/lib/swift only when every place
    /// that sets the minimum macOS says 14.2. tauri-build sets the deployment target of release
    /// builds from `bundle.macOS.minimumSystemVersion` (10.13 when missing), overriding
    /// .cargo/config.toml; with 10.13 the first gate copy failed at launch (3 December 2026).
    #[test]
    fn every_minimum_macos_is_the_same() {
        let tauri: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
        assert_eq!(tauri["bundle"]["macOS"]["minimumSystemVersion"], "14.2");
        assert!(
            include_str!("../../../.cargo/config.toml")
                .contains("MACOSX_DEPLOYMENT_TARGET = \"14.2\"")
        );
        assert!(
            include_str!("../../../scripts/bundle-macos.sh")
                .contains("<key>LSMinimumSystemVersion</key><string>14.2</string>")
        );
    }

    /// Hyper with its cell's corner at (`x`, `y`) on the screens' first area.
    fn hyper_at(x: f64, y: f64) -> Spot {
        let area = screens().areas[0];
        let centre = Point {
            x: x + 48.0,
            y: y + 48.0,
        };
        let (_, place) = geometry::drop_at(centre, &[area]).unwrap();
        Spot { place, area }
    }

    /// Spec 1364, AC-7: the width is decided at Recording and again at Locked, from what is open
    /// then; the leaving words of the last dictation are not something open.
    #[test]
    fn the_pill_is_decided_at_its_moments() {
        use crate::pill::stays;
        let spot = Some(hyper_at(700.0, 400.0));
        let rect = |x, width| {
            Some(Rect {
                x,
                y: 32.0,
                width,
                height: 32.0,
            })
        };
        let mut pill = RecordingPill::default();
        // A card is up when the recording starts, and gone when it turns hands-free.
        assert_eq!(
            pill.activity(Activity::Listening, spot, stays(Some("card"))),
            rect(0.0, 96.0)
        );
        assert_eq!(
            pill.activity(Activity::HandsFree, spot, stays(None)),
            rect(-22.0, 140.0)
        );
        assert_eq!(pill.activity(Activity::Working, spot, false), None);
        // The last dictation's words are leaving.
        assert_eq!(
            pill.activity(Activity::Listening, spot, stays(Some("done"))),
            rect(-12.0, 120.0)
        );
        assert_eq!(
            pill.activity(Activity::HandsFree, spot, stays(Some("sheet"))),
            rect(0.0, 96.0)
        );
        // At the left edge it slides right, only sideways.
        let edge = Some(hyper_at(0.0, 400.0));
        assert_eq!(
            pill.activity(Activity::Listening, edge, false),
            rect(0.0, 120.0)
        );
        assert_eq!(
            pill.activity(Activity::Listening, None, false),
            None,
            "Hyper is hidden: the web pill draws it"
        );
    }

    /// Spec 1364, AC-7: a screens change that puts Hyper at the other side while it records sends
    /// the place, then the same activity with the new rectangle and the same width. Not once the
    /// recording is over, and not when the rectangle is the same.
    #[test]
    fn a_screens_change_sends_the_pill_again() {
        let left = hyper_at(0.0, 400.0);
        let right = hyper_at(1500.0, 400.0);
        let bubble = Fake::default();
        let mut pill = RecordingPill::default();
        let send = |pill: Option<(Activity, Rect)>| {
            if let Some((activity, rect)) = pill {
                bubble.set_activity(activity, Some(rect));
            }
        };
        send(
            pill.activity(Activity::Listening, Some(left), false)
                .map(|rect| (Activity::Listening, rect)),
        );
        command(&Action::Place(right), &bubble, 982.0);
        send(pill.moved(right));
        command(&Action::Reaffirm(right), &bubble, 982.0);
        send(pill.moved(right));
        assert_eq!(
            *bubble.0.borrow(),
            [
                "activity Listening 0 32 120 32",
                "place 1404 486 0",
                "activity Listening -24 32 120 32",
                "place 1404 486 0",
            ]
        );
        pill.activity(Activity::Working, Some(right), false);
        assert_eq!(pill.moved(left), None, "the recording is over");
    }

    /// Spec 1364, AC-13, R-17: whatever comes before Recording, the bubble hears of no recording,
    /// and Recording is one command that carries the rectangle.
    #[test]
    fn nothing_reaches_the_bubble_before_recording() {
        for before in crate::pill::every_status() {
            let records = matches!(
                before,
                Status::Recording | Status::Locked | Status::Ending { .. }
            );
            assert_eq!(
                activity_for(&before).is_some_and(|a| a.listens()),
                records,
                "{before:?}"
            );
        }
        let bubble = Fake::default();
        let mut follow = ActivityFollower::default();
        let mut pill = RecordingPill::default();
        for status in [Status::Idle, Status::Recording] {
            if let Some(send) = follow.status(&status) {
                let rect = pill.activity(send.activity, Some(start()), false);
                bubble.set_activity(send.activity, rect);
            }
        }
        assert_eq!(
            *bubble.0.borrow(),
            ["activity Idle", "activity Listening -12 32 120 32"]
        );
    }
}
