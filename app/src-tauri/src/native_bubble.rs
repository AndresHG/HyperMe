//! The native bubble's host (spec 391, slices 1 and 1a; D-8): whether it exists, where it is,
//! and what each of its events does. The Swift side only reports and draws (R-47); the decisions
//! are here, pure and tested with a fake bubble.
//!
//! A click opens or closes the quick sheet beside the bubble (slice 3, decided by the runtime
//! from the view on screen when it handles the click); a click in another app and the start of a
//! drag close it. Until later slices: a drag leaves the bubble where it was let go (snapping is
//! slice 6); hover and the menu come with slice 1b. Dictation statuses reach the bubble as its
//! activity (`activity_for`, wired for Hyper's spike), and "listening" only from the Recording
//! status, so nothing is ever sent to it between the hotkey's key-down and recording start (R-52).

use hyperme_core::dictation::Status;
use hyperme_core::geometry::{self, Growth, Place, Point, Rect, Size};
use hyperme_platform::native_bubble::{Activity, Bubble, Event};

/// R-52: what a dictation status tells the bubble. "Listening" comes only from Recording (the
/// recorder has already started) or hands-free; `None` leaves the bubble as it is.
pub fn activity_for(status: &Status) -> Option<Activity> {
    match status {
        Status::Recording | Status::Locked => Some(Activity::Listening),
        Status::Transcribing | Status::Cleaning | Status::Pasting => Some(Activity::Working),
        Status::Idle => Some(Activity::Idle),
        _ => None,
    }
}

/// The bubble's activity across one run of the status loop (review of PR 429): it follows each
/// status as `activity_for` says, and when the loop ends (the engine's task is gone) a bubble
/// left listening or working goes back to idle, so it never looks busy when nothing records.
#[derive(Debug, Default)]
pub struct ActivityFollower {
    last: Option<Activity>,
}

impl ActivityFollower {
    /// The activity to send for this status, if it changes anything.
    pub fn status(&mut self, status: &Status) -> Option<Activity> {
        let next = activity_for(status)?;
        (self.last != Some(next)).then(|| {
            self.last = Some(next);
            next
        })
    }

    /// The activity to send once the loop has ended: idle, unless the bubble already is.
    pub fn ended(&mut self) -> Option<Activity> {
        let busy = matches!(self.last, Some(Activity::Listening | Activity::Working));
        busy.then(|| {
            self.last = Some(Activity::Idle);
            Activity::Idle
        })
    }
}

use crate::sheet_panel::Close;

/// R-45, R-37: the native bubble exists only on macOS with the 0.2 preview on. With the preview
/// off it is never created and the pill's page draws the 0.1 bead.
pub fn wanted(mac: bool, preview: bool) -> bool {
    mac && preview
}

/// Where the bubble is, in top-left logical points, with the usable area of its screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub place: Place,
    pub area: Rect,
}

/// The screens as the app sees them: usable areas in top-left logical points, which one is the
/// main screen, and the main screen's full height (AppKit's coordinates flip on it).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Screens {
    pub areas: Vec<Rect>,
    pub main: usize,
    pub main_height: f64,
}

impl Screens {
    /// The bubble's first place: the bottom centre of the main screen (R-1; the saved place is
    /// slice 6). `None` with no screen.
    pub fn start(&self) -> Option<Spot> {
        let area = *self.areas.get(self.main).or(self.areas.first())?;
        Some(Spot {
            place: Place::bottom_centre(area),
            area,
        })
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

/// What the app does for one event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Nothing,
    /// A click (R-4): the runtime opens or closes the sheet, deciding from the view on screen
    /// when it handles it (issue 410), not here.
    Clicked,
    /// Closes the sheet if it is still open (R-26, R-43).
    CloseSheet(Close),
    /// The bubble was let go here, inside the usable area; it stays (snapping is slice 6), so
    /// nothing is sent back.
    Moved(Spot),
    /// Put the bubble here, at once.
    Place(Spot),
}

/// AC-21: the action for `event` with the bubble at `spot`. Takes no lock and runs no effect;
/// the host applies the action after the Swift callback has returned.
pub fn on_event(event: Event, spot: Spot, screens: &Screens) -> Action {
    match event {
        Event::Click => Action::Clicked,
        Event::ClickedOutside => Action::CloseSheet(Close::Outside),
        Event::DragStarted => Action::CloseSheet(Close::Drag),
        Event::DragEnded {
            frame: (x, y, _, h),
            ..
        } => {
            let origin = from_appkit(x, y, h, screens.main_height);
            let centre = Point {
                x: origin.x + geometry::CELL / 2.0,
                y: origin.y + geometry::CELL / 2.0,
            };
            let Some((index, snapped)) = geometry::snap(centre, &screens.areas) else {
                return Action::Nothing;
            };
            // The edge it is nearest, for growing the pill and cards away from it; the place
            // itself is where it was let go, kept inside the usable area so it never covers the
            // menu bar (review of PR 413; slice 6 snaps).
            let area = screens.areas[index];
            let inside = Point {
                x: origin.x.clamp(area.x, area.right() - geometry::CELL),
                y: origin.y.clamp(area.y, area.bottom() - geometry::CELL),
            };
            let spot = Spot {
                place: Place {
                    edge: snapped.edge,
                    origin: inside,
                },
                area,
            };
            if inside == origin {
                Action::Moved(spot)
            } else {
                Action::Place(spot)
            }
        }
        Event::ScreensChanged => {
            let still_there = screens
                .areas
                .iter()
                .any(|area| *area == spot.area && area.holds(&spot.place.cell(), 0.0));
            match screens.start() {
                Some(start) if !still_there => Action::Place(start),
                _ => Action::Nothing,
            }
        }
        Event::Entered | Event::Left | Event::RightClick { .. } => Action::Nothing,
    }
}

/// The bubble's side of an action: only `place` (R-47), and only for [`Action::Place`].
pub fn command(action: &Action, bubble: &dyn Bubble, main_height: f64) {
    if let Action::Place(spot) = action {
        let (x, y) = to_appkit(spot.place.origin, geometry::CELL, main_height);
        bubble.place(x, y, 0);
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

    use hyperme_platform::native_bubble::macos::NativeBubble;
    use hyperme_platform::native_bubble::{Bubble, Event};
    use tauri::AppHandle;

    use super::{Action, Screens, Spot};
    use hyperme_core::geometry::Rect;

    thread_local! {
        /// The bubble, on the main thread only (it holds a `MainThreadMarker`).
        static NATIVE: Cell<Option<NativeBubble>> = const { Cell::new(None) };
    }
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    static SHOWN: AtomicBool = AtomicBool::new(false);
    static SPOT: Mutex<Option<Spot>> = Mutex::new(None);

    /// The native bubble exists (macOS, the preview on): the pill's page draws no bead.
    pub fn active() -> bool {
        ACTIVE.load(Ordering::Relaxed)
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

    fn set_spot(spot: Spot) {
        *SPOT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(spot);
    }

    /// Creates the bubble when the preview is on, at the bottom centre of the main screen, shown
    /// when "Show while idle" is on. Call from setup, on the main thread, before the runtime
    /// first settles the pill. With the preview off it creates nothing (R-37).
    pub fn install(app: &AppHandle, preview: bool, show: bool) {
        if !super::wanted(true, preview) {
            return;
        }
        let Some(screens) = screens(app) else {
            return;
        };
        let Some(start) = screens.start() else {
            return;
        };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Event>();
        // The callback only queues: no lock, no effect (AC-21).
        let Some(bubble) = NativeBubble::create(Box::new(move |event| {
            let _ = tx.send(event);
        })) else {
            return;
        };
        set_spot(start);
        super::command(&Action::Place(start), &bubble, screens.main_height);
        bubble.show(show);
        NATIVE.with(|cell| cell.set(Some(bubble)));
        ACTIVE.store(true, Ordering::Relaxed);
        SHOWN.store(show, Ordering::Relaxed);
        #[cfg(feature = "gate391")]
        crate::gate391::install(app, &bubble);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            while let Some(event) = rx.recv().await {
                handle(&app, event);
            }
        });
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
        let edge = geometry::snap(centre, &screens.areas).map_or(Edge::Bottom, |(_, p)| p.edge);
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

    /// Tells the bubble whether the sheet is open (R-47), as it is when the main thread runs
    /// this, so updates queued in either order end the same way: while it is open the bubble
    /// watches for a click in another app. Nothing without the native bubble.
    pub fn sync_sheet(app: &AppHandle) {
        if !active() {
            return;
        }
        let _ = app.run_on_main_thread(|| {
            NATIVE.with(|cell| {
                if let Some(bubble) = cell.get() {
                    bubble.set_sheet_open(crate::runtime::sheet_showing());
                }
            });
        });
    }

    fn handle(app: &AppHandle, event: Event) {
        #[cfg(feature = "gate391")]
        crate::gate391::event(app, event);
        // Only a drag end and a screen change need the screens (review of PR 413).
        let screens = if matches!(event, Event::DragEnded { .. } | Event::ScreensChanged) {
            let Some(screens) = screens(app) else {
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
        let action = super::on_event(event, spot, &screens);
        match action {
            Action::Nothing => {}
            Action::Clicked => {
                // The gate checks focus on clicks too, so its copy only logs them.
                #[cfg(feature = "gate391")]
                if crate::gate391::on() && !crate::gate391::sheet_check() {
                    return;
                }
                // Click to the sheet's first frame (R-32), with `HYPERME_PERF_LOG` only.
                hyperme_platform::perf_marks::mark("click");
                crate::runtime::bubble_clicked(app);
            }
            Action::CloseSheet(cause) => crate::runtime::close_sheet(app, cause),
            Action::Moved(spot) => set_spot(spot),
            Action::Place(spot) => {
                set_spot(spot);
                let main_height = screens.main_height;
                let _ = app.run_on_main_thread(move || {
                    NATIVE.with(|cell| {
                        if let Some(bubble) = cell.get() {
                            super::command(&action, &bubble, main_height);
                        }
                    });
                });
            }
        }
    }

    /// The screens in top-left logical points, as `runtime::card_origin` reads them.
    fn screens(app: &AppHandle) -> Option<Screens> {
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
        Some(Screens {
            areas: monitors.iter().map(logical).collect(),
            main: main_index,
            main_height: f64::from(main.size().height) / main.scale_factor(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use hyperme_core::geometry::Edge;

    use super::*;

    /// R-52: the bubble hears "listening" only from the Recording status (after the recorder has
    /// started), "working" while the words are processed and "idle" once the dictation is over;
    /// other statuses change nothing.
    #[test]
    fn dictation_statuses_map_to_the_bubble_activity() {
        use hyperme_core::dictation::Status;
        assert_eq!(activity_for(&Status::Recording), Some(Activity::Listening));
        assert_eq!(activity_for(&Status::Locked), Some(Activity::Listening));
        assert_eq!(activity_for(&Status::Transcribing), Some(Activity::Working));
        assert_eq!(activity_for(&Status::Cleaning), Some(Activity::Working));
        assert_eq!(activity_for(&Status::Pasting), Some(Activity::Working));
        assert_eq!(activity_for(&Status::Idle), Some(Activity::Idle));
        assert_eq!(activity_for(&Status::Cancelled), None);
        assert_eq!(activity_for(&Status::StillWorking), None);
    }

    /// Review of PR 429: a cancelled dictation ends idle, Recording then Locked enters listening
    /// once, and a loop that ends mid-dictation leaves the bubble idle, not listening.
    #[test]
    fn the_bubble_ends_idle_after_any_dictation() {
        use hyperme_core::dictation::Status;
        let mut follow = ActivityFollower::default();
        let sent: Vec<_> = [
            Status::Recording,
            Status::Locked,
            Status::Transcribing,
            Status::Cancelled,
            Status::Idle,
        ]
        .iter()
        .filter_map(|s| follow.status(s))
        .collect();
        assert_eq!(
            sent,
            [Activity::Listening, Activity::Working, Activity::Idle]
        );
        assert_eq!(follow.ended(), None);

        let mut follow = ActivityFollower::default();
        assert_eq!(follow.status(&Status::Recording), Some(Activity::Listening));
        assert_eq!(follow.ended(), Some(Activity::Idle));
        assert_eq!(follow.ended(), None);
        assert_eq!(ActivityFollower::default().ended(), None);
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
        assert_eq!(room, 600.0 - 12.0 - 60.0 - 8.0 - 12.0);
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
        fn set_sheet_open(&self, open: bool) {
            self.0.borrow_mut().push(format!("sheet {open}"));
        }
        fn set_activity(&self, activity: Activity) {
            self.0.borrow_mut().push(format!("activity {activity:?}"));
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
            main: 0,
            main_height: 982.0,
        }
    }

    fn start() -> Spot {
        screens().start().unwrap()
    }

    /// AC-1 (native part), R-37, R-45: never created with the preview off, nor off the Mac.
    #[test]
    fn the_native_bubble_exists_only_on_the_mac_with_the_preview_on() {
        assert!(wanted(true, true));
        assert!(!wanted(true, false));
        assert!(!wanted(false, true));
        assert!(!wanted(false, false));
    }

    /// The first place is the bottom centre of the main screen, 12 pt above the Dock (R-1),
    /// sent to Swift in AppKit's bottom-left points.
    #[test]
    fn the_bubble_starts_at_the_bottom_centre_in_appkit_points() {
        let spot = start();
        assert_eq!(spot.place.edge, Edge::Bottom);
        assert_eq!(spot.place.origin, Point { x: 726.0, y: 866.0 });
        let fake = Fake::default();
        command(&Action::Place(spot), &fake, 982.0);
        // 982 - 866 - 60 = 56: the Dock's 44 pt plus the 12 pt margin.
        assert_eq!(*fake.0.borrow(), vec!["place 726 56 0".to_owned()]);
    }

    /// AC-21, AC-11: a click is left to the runtime, which opens or closes the sheet from the
    /// view on screen when it handles it (issue 410); nothing is sent back to the bubble.
    #[test]
    fn a_click_goes_to_the_runtime_and_sends_the_bubble_nothing() {
        let action = on_event(Event::Click, start(), &screens());
        assert_eq!(action, Action::Clicked);
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        assert!(fake.0.borrow().is_empty());
    }

    /// AC-21 (slice 1a): a drag end leaves the bubble where it was let go, converted to top-left
    /// points, with the edge it is nearest for growing cards away from it; nothing is sent back
    /// (snapping is slice 6).
    #[test]
    fn a_drag_end_keeps_the_bubble_where_it_was_let_go() {
        let event = Event::DragEnded {
            frame: (100.0, 500.0, 60.0, 60.0),
            screen: 1,
        };
        let action = on_event(event, start(), &screens());
        let want = Spot {
            place: Place {
                edge: Edge::Left,
                // 982 - 500 - 60.
                origin: Point { x: 100.0, y: 422.0 },
            },
            area: screens().areas[0],
        };
        assert_eq!(action, Action::Moved(want));
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        assert!(fake.0.borrow().is_empty());
    }

    /// Review of PR 413, until slice 6 snaps: a bubble let go partly over the menu bar or off the
    /// screen's usable area is put back inside it, so it never covers menu-bar items; its place
    /// is sent to Swift.
    #[test]
    fn a_drag_end_outside_the_usable_area_is_put_back_inside() {
        // Over the menu bar and past the right edge: AppKit y 940 is top-left y -18.
        let event = Event::DragEnded {
            frame: (1490.0, 940.0, 60.0, 60.0),
            screen: 1,
        };
        let action = on_event(event, start(), &screens());
        let Action::Place(spot) = action else {
            panic!("want a place, got {action:?}");
        };
        assert_eq!(spot.place.origin, Point { x: 1452.0, y: 25.0 });
        assert!(spot.area.holds(&spot.place.cell(), 0.0));
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        // 982 - 25 - 60 = 897.
        assert_eq!(*fake.0.borrow(), vec!["place 1452 897 0".to_owned()]);
    }

    /// Hover and right-click do nothing yet (slice 1b) and send nothing.
    #[test]
    fn hover_and_right_click_do_nothing_yet() {
        for event in [
            Event::Entered,
            Event::Left,
            Event::RightClick { x: 1.0, y: 2.0 },
        ] {
            assert_eq!(on_event(event, start(), &screens()), Action::Nothing);
        }
    }

    /// AC-11, R-26, R-43: a click in another app and the start of a drag close the sheet (the
    /// runtime does nothing when none is open), and send the bubble nothing.
    #[test]
    fn a_click_outside_and_a_drag_start_close_the_sheet() {
        assert_eq!(
            on_event(Event::ClickedOutside, start(), &screens()),
            Action::CloseSheet(Close::Outside)
        );
        let action = on_event(Event::DragStarted, start(), &screens());
        assert_eq!(action, Action::CloseSheet(Close::Drag));
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        assert!(fake.0.borrow().is_empty());
    }

    /// A screen change leaves a bubble that is still on its screen, and puts one whose screen
    /// went (or changed size) back at the main screen's bottom centre with one place command.
    #[test]
    fn a_screen_change_places_the_bubble_again_only_when_its_screen_went() {
        assert_eq!(
            on_event(Event::ScreensChanged, start(), &screens()),
            Action::Nothing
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
        let action = on_event(Event::ScreensChanged, gone, &screens());
        assert_eq!(action, Action::Place(start()));
        let fake = Fake::default();
        command(&action, &fake, 982.0);
        assert_eq!(*fake.0.borrow(), vec!["place 726 56 0".to_owned()]);
    }

    /// Never covered (slice 1, until 6b): the pill and a card open 8 pt above a bottom-edge
    /// bubble, centred on it.
    #[test]
    fn the_pill_and_cards_open_beside_the_bubble_never_over_it() {
        let spot = start();
        let pill = beside(spot, (120.0, 32.0));
        assert_eq!(pill, (696.0, 866.0 - 8.0 - 32.0));
        let card = beside(spot, (360.0, 200.0));
        assert_eq!(card, (576.0, 866.0 - 8.0 - 200.0));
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

    /// AppKit's flip round-trips.
    #[test]
    fn appkit_points_round_trip() {
        let origin = Point { x: 10.0, y: 30.0 };
        let (x, y) = to_appkit(origin, 22.0, 982.0);
        assert_eq!(from_appkit(x, y, 22.0, 982.0), origin);
    }

    /// AC-20: the app links the bubble's Swift runtime from /usr/lib/swift only when every place
    /// that sets the minimum macOS says 13.0. tauri-build sets the deployment target of release
    /// builds from `bundle.macOS.minimumSystemVersion` (10.13 when missing), overriding
    /// .cargo/config.toml; with 10.13 the first gate copy failed at launch (3 December 2026).
    #[test]
    fn every_minimum_macos_is_the_same() {
        let tauri: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json");
        assert_eq!(tauri["bundle"]["macOS"]["minimumSystemVersion"], "13.0");
        assert!(
            include_str!("../../../.cargo/config.toml")
                .contains("MACOSX_DEPLOYMENT_TARGET = \"13.0\"")
        );
        assert!(
            include_str!("../../../scripts/bundle-macos.sh")
                .contains("<key>LSMinimumSystemVersion</key><string>13.0</string>")
        );
    }
}
