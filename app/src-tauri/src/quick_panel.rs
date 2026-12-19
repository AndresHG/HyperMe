//! The native quick panel's events, from Swift to Rust (spec 1049, section 7.2). One callback
//! carries every event as a kind byte and, for those that need it, UTF-8 JSON; [`decode`] turns
//! the two into a [`PanelEvent`] or says why it cannot. Pure, so it builds and is tested on every
//! platform (R-16).
//!
//! The rig's `POST /rig/panel/<kind>` (`rig.rs`) decodes what an end to end test sends with this
//! function; Swift's callback sends the same bytes through it, and the panel's handler
//! ([`Panel::on_event`]) takes the result.
//!
//! Slice 2 adds the rest of interface.md that is pure: the model v1, the geometry function Swift
//! calls during a drag and its context, and the panel's state with its handler, which talks to
//! Swift through [`Renderer`] so it is tested with a fake. [`mac`] is the glue to the running app
//! and the `hm_panel_*` functions, used only with `HYPERME_NATIVE_PANEL=1` (R-17a).

use hyperme_core::geometry::{self, Follow, PanelSide, Place, Rect, Size};
use serde::{Deserialize, Serialize};

/// The panel's tabs, To do, Chat and Dictations (section 5.7); `tab{n}` counts from 0.
pub const TABS: u8 = 3;

/// One event from the panel (7.2). Serialised with its name under `event`, which the rig's answer
/// echoes so a test reads what Rust decoded.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum PanelEvent {
    /// A click or a pressed control on a row: what to do with which row.
    Intent(Intent),
    Tab(Tab),
    AskEdited(Text),
    AskSubmit(Text),
    /// The ask box asks for the keyboard; Rust answers with `focus_box`.
    AskFocus,
    AskRelease,
    PointerOver(PointerOver),
    Resized(Resized),
    GripReset,
    /// After every placement Swift applied, a hop included.
    Placed(Placed),
    /// A click outside the panel.
    Dismissed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub row_id: String,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tab {
    pub n: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointerOver {
    pub over: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resized {
    pub w: f64,
    pub h: f64,
}

/// A frame in AppKit's bottom-left screen points, as every frame crosses (7.2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placed {
    pub frame: Frame,
    /// The side, by the names of `PanelSide` in snake case: `up_left`, `above`, `up_right`,
    /// `down_left`, `below`, `down_right`.
    pub side: String,
}

impl Placed {
    /// The side as geometry names it; always `Some` for a decoded event.
    pub fn side(&self) -> Option<PanelSide> {
        side_named(&self.side)
    }
}

fn side_named(name: &str) -> Option<PanelSide> {
    Some(match name {
        "up_left" => PanelSide::UpLeft,
        "above" => PanelSide::Above,
        "up_right" => PanelSide::UpRight,
        "down_left" => PanelSide::DownLeft,
        "below" => PanelSide::Below,
        "down_right" => PanelSide::DownRight,
        _ => return None,
    })
}

/// Why bytes from the callback are not an event. The callback drops such an event (a newer
/// Swift than this Rust, or a fault), never guesses one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// A kind byte this build does not know.
    Kind(u8),
    /// The JSON does not read as that kind's fields (missing, unknown, or of the wrong type).
    Payload(String),
    /// An event without fields came with some.
    Unexpected,
    /// A field read, but out of range: an empty row id or action, a tab past the last, a size or
    /// frame that is not finite and positive, a side geometry does not name.
    Value(&'static str),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Kind(k) => write!(f, "no event has kind {k}"),
            Refused::Payload(why) => write!(f, "the fields do not read: {why}"),
            Refused::Unexpected => write!(f, "this event has no fields, and some came"),
            Refused::Value(why) => write!(f, "{why}"),
        }
    }
}

/// The kind bytes, in 7.2's order. Swift's side uses the same numbers.
pub mod kind {
    pub const INTENT: u8 = 1;
    pub const TAB: u8 = 2;
    pub const ASK_EDITED: u8 = 3;
    pub const ASK_SUBMIT: u8 = 4;
    pub const ASK_FOCUS: u8 = 5;
    pub const ASK_RELEASE: u8 = 6;
    pub const POINTER_OVER: u8 = 7;
    pub const RESIZED: u8 = 8;
    pub const GRIP_RESET: u8 = 9;
    pub const PLACED: u8 = 10;
    pub const DISMISSED: u8 = 11;
}

/// The event of one callback: its kind byte and its bytes (empty for an event without fields).
pub fn decode(kind: u8, bytes: &[u8]) -> Result<PanelEvent, Refused> {
    fn fields<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, Refused> {
        serde_json::from_slice(bytes).map_err(|e| Refused::Payload(e.to_string()))
    }
    fn none(bytes: &[u8], event: PanelEvent) -> Result<PanelEvent, Refused> {
        if bytes.is_empty() {
            Ok(event)
        } else {
            Err(Refused::Unexpected)
        }
    }
    fn size(v: f64) -> bool {
        v.is_finite() && v > 0.0
    }
    match kind {
        kind::INTENT => {
            let intent: Intent = fields(bytes)?;
            if intent.row_id.is_empty() || intent.action.is_empty() {
                return Err(Refused::Value("an intent needs a row id and an action"));
            }
            Ok(PanelEvent::Intent(intent))
        }
        kind::TAB => {
            let tab: Tab = fields(bytes)?;
            if tab.n >= TABS {
                return Err(Refused::Value("no such tab"));
            }
            Ok(PanelEvent::Tab(tab))
        }
        kind::ASK_EDITED => Ok(PanelEvent::AskEdited(fields(bytes)?)),
        kind::ASK_SUBMIT => Ok(PanelEvent::AskSubmit(fields(bytes)?)),
        kind::ASK_FOCUS => none(bytes, PanelEvent::AskFocus),
        kind::ASK_RELEASE => none(bytes, PanelEvent::AskRelease),
        kind::POINTER_OVER => Ok(PanelEvent::PointerOver(fields(bytes)?)),
        kind::RESIZED => {
            let resized: Resized = fields(bytes)?;
            if !size(resized.w) || !size(resized.h) {
                return Err(Refused::Value("a size must be finite and positive"));
            }
            Ok(PanelEvent::Resized(resized))
        }
        kind::GRIP_RESET => none(bytes, PanelEvent::GripReset),
        kind::PLACED => {
            let placed: Placed = fields(bytes)?;
            let f = placed.frame;
            if !f.x.is_finite() || !f.y.is_finite() || !size(f.w) || !size(f.h) {
                return Err(Refused::Value(
                    "a frame must be finite, with a positive size",
                ));
            }
            if placed.side().is_none() {
                return Err(Refused::Value("no such side"));
            }
            Ok(PanelEvent::Placed(placed))
        }
        kind::DISMISSED => none(bytes, PanelEvent::Dismissed),
        other => Err(Refused::Kind(other)),
    }
}

// ---- Slice 2: the switch, the model, the geometry function and the panel's state ----

/// The native panel's window title (`QuickPanel.swift`, AC-1), as the reader finds it.
#[cfg(target_os = "macos")]
pub const TITLE: &str = "Quick panel";

/// R-17a: the environment variable that turns the native panel on until slice 7.
#[cfg(target_os = "macos")]
pub const SWITCH: &str = "HYPERME_NATIVE_PANEL";

/// R-17a: the native panel only when the variable is exactly `1`.
pub fn switch_on(value: Option<&str>) -> bool {
    value == Some("1")
}

/// The panel model, version 1 (interface.md, "The model, version 1"). Swift decodes it with
/// `Codable` and reads every field; unknown fields are refused on both sides (AC-3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub v: u8,
    pub tab: u8,
    pub tabs: Vec<TabHead>,
    pub rows: Vec<Row>,
    pub empty: String,
    pub note: Option<String>,
    pub ask: Ask,
}

/// One tab's head: its accessibility id, its name and its count (To do's only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TabHead {
    pub id: String,
    pub title: String,
    pub count: Option<u32>,
}

/// A row: slice 3 defines its fields; slice 2 sends none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub placeholder: String,
    pub text: String,
}

/// The model's version.
pub const MODEL_V: u8 = 1;

/// The model for tab `tab` with To do's count `todo`. Slice 2 has no rows: each tab says it is
/// empty, To do in the words of interface.md.
pub fn model(tab: u8, todo: u32) -> Model {
    let head = |id: &str, title: &str, count: Option<u32>| TabHead {
        id: id.to_owned(),
        title: title.to_owned(),
        count,
    };
    let empty = match tab {
        1 => "No chat yet",
        2 => "No dictations yet",
        _ => "Nothing to do right now",
    };
    Model {
        v: MODEL_V,
        tab: tab.min(TABS - 1),
        tabs: vec![
            head("tab:todo", "To do", Some(todo)),
            head("tab:chat", "Chat", None),
            head("tab:dictations", "Dictations", None),
        ],
        rows: Vec::new(),
        empty: empty.to_owned(),
        note: None,
        ask: Ask {
            placeholder: "Ask Hyper".to_owned(),
            text: String::new(),
        },
    }
}

/// The model as the bytes `hm_panel_open` and `hm_panel_update` take.
pub fn model_bytes(model: &Model) -> Vec<u8> {
    serde_json::to_vec(model).unwrap_or_default()
}

/// A frame in AppKit's bottom-left points from geometry's top-left one: `flip` is the primary
/// screen's height (interface.md, "Coordinates and sides").
pub fn to_appkit(r: Rect, flip: f64) -> Frame {
    Frame {
        x: r.x,
        y: flip - (r.y + r.height),
        w: r.width,
        h: r.height,
    }
}

/// A frame in geometry's top-left points from AppKit's bottom-left one.
pub fn from_appkit(f: Frame, flip: f64) -> Rect {
    Rect {
        x: f.x,
        y: flip - (f.y + f.h),
        width: f.w,
        height: f.h,
    }
}

/// The geometry context's version (its first number).
pub const CONTEXT_V: f64 = 1.0;
/// The most screens the geometry function reads from a context; it allocates nothing, so it
/// reads them into an array of this size.
pub const MAX_SCREENS: usize = 16;

/// The geometry context (interface.md): `[1, flip, saved_w, saved_h, n, then n × (x, y, w, h)]`,
/// each screen's usable area (top-left, as Rust computes it with its Dock and menu-bar rules) in
/// AppKit points. At most [`MAX_SCREENS`] screens.
pub fn context(areas: &[Rect], flip: f64, saved: Size) -> Vec<f64> {
    let areas = &areas[..areas.len().min(MAX_SCREENS)];
    let mut values = vec![
        CONTEXT_V,
        flip,
        saved.width,
        saved.height,
        areas.len() as f64,
    ];
    for a in areas {
        let f = to_appkit(*a, flip);
        values.extend([f.x, f.y, f.w, f.h]);
    }
    values
}

/// What the geometry function answers: no change, moved, hopped.
pub mod moved {
    pub const NO_CHANGE: u8 = 0;
    pub const MOVED: u8 = 1;
    pub const HOPPED: u8 = 2;
}

/// Runs `f` and answers 0 ("no change") if it panics: a panic across `extern "C"` aborts.
fn guarded(f: impl FnOnce() -> u8) -> u8 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(moved::NO_CHANGE)
}

/// The geometry function Swift calls on every sample of a drag (interface.md, "The geometry
/// function"; R-4, R-7, AC-5). Its address goes to `hm_panel_create`; Swift never links it by
/// name. Pure: no lock and no allocation per call. A panic, a context that is short, of another
/// version or with no screen, or a number that is not finite answers 0 and writes nothing.
#[allow(clippy::too_many_arguments)]
pub extern "C" fn panel_geometry(
    context: *const f64,
    count: usize,
    hyper_x: f64,
    hyper_y: f64,
    hyper_w: f64,
    hyper_h: f64,
    panel_x: f64,
    panel_y: f64,
    panel_w: f64,
    panel_h: f64,
    side: u8,
    now_ms: f64,
    last_hop_ms: f64,
    out_frame: *mut f64,
    out_side: *mut u8,
) -> u8 {
    guarded(|| {
        if context.is_null() || out_frame.is_null() || out_side.is_null() {
            return moved::NO_CHANGE;
        }
        // SAFETY: Swift passes the context it copied, `count` numbers long, for the call.
        #[allow(unsafe_code)]
        let values = unsafe { std::slice::from_raw_parts(context, count) };
        let numbers = [
            hyper_x,
            hyper_y,
            hyper_w,
            hyper_h,
            panel_x,
            panel_y,
            panel_w,
            panel_h,
            now_ms,
            last_hop_ms,
        ];
        let Some(answer) = place_in(
            values,
            Frame {
                x: hyper_x,
                y: hyper_y,
                w: hyper_w,
                h: hyper_h,
            },
            Frame {
                x: panel_x,
                y: panel_y,
                w: panel_w,
                h: panel_h,
            },
            side,
            (now_ms, last_hop_ms),
        )
        .filter(|_| numbers.iter().all(|n| n.is_finite())) else {
            return moved::NO_CHANGE;
        };
        let (frame, side, code) = answer;
        if code != moved::NO_CHANGE {
            // SAFETY: Swift passes room for four numbers and one byte, for the call.
            #[allow(unsafe_code)]
            unsafe {
                let out = std::slice::from_raw_parts_mut(out_frame, 4);
                out.copy_from_slice(&[frame.x, frame.y, frame.w, frame.h]);
                *out_side = side;
            }
        }
        code
    })
}

/// The geometry function's work, without pointers: the panel's new AppKit frame, side byte and
/// answer, or `None` for a context or side it cannot read.
fn place_in(
    values: &[f64],
    hyper: Frame,
    panel: Frame,
    side: u8,
    (now, last_hop): (f64, f64),
) -> Option<(Frame, u8, u8)> {
    if values.len() < 5 || values[0] != CONTEXT_V || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let (flip, saved) = (
        values[1],
        Size {
            width: values[2],
            height: values[3],
        },
    );
    let n = values[4];
    if n < 1.0 || n > MAX_SCREENS as f64 || n.fract() != 0.0 {
        return None;
    }
    let n = n as usize;
    if values.len() < 5 + 4 * n {
        return None;
    }
    let mut areas = [Rect {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    }; MAX_SCREENS];
    for (i, area) in areas.iter_mut().take(n).enumerate() {
        let v = &values[5 + 4 * i..9 + 4 * i];
        *area = from_appkit(
            Frame {
                x: v[0],
                y: v[1],
                w: v[2],
                h: v[3],
            },
            flip,
        );
    }
    let side_now = PanelSide::from_byte(side)?;
    let since = (last_hop >= 0.0).then_some(now - last_hop);
    let before = from_appkit(panel, flip);
    let f = geometry::follow(
        from_appkit(hyper, flip),
        before,
        side_now,
        saved,
        &areas[..n],
        since,
    )?;
    let code = if f.hopped {
        moved::HOPPED
    } else if f.frame != before {
        moved::MOVED
    } else {
        moved::NO_CHANGE
    };
    Some((to_appkit(f.frame, flip), f.side.byte(), code))
}

/// The commands Rust sends the panel (interface.md, "Commands, Rust to Swift"), behind a trait so
/// the handler is tested with a fake on every platform. Frames are AppKit's. Only the Mac opens,
/// places and closes a panel, so elsewhere those methods are called by nothing but the tests.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub trait Renderer {
    fn geometry_context(&self, values: &[f64]);
    fn open(&self, model: &[u8], frame: Frame, side: u8, parented: bool);
    fn update(&self, model: &[u8]);
    fn place(&self, frame: Frame, side: u8, hop: bool);
    fn close(&self, cause: u8);
    fn focus_box(&self, on: bool);
}

/// What the runtime does after the panel handled an event (it holds the view slot and the
/// keyboard's bookkeeping).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Then {
    Nothing,
    /// A touch on the panel: its two quiet minutes start again (R-26).
    Touch,
    /// The ask box let go: the keyboard goes back as the web box's release does.
    Release,
    /// The panel lies on this side now: Hyper turns to it (spec 391 R-54).
    Turn(PanelSide),
    /// A click in another app: the panel closes as the sheet does on one.
    Dismissed,
}

/// The native panel as Rust knows it: whether it shows, its tab, where it is (top-left points)
/// and from which cell of Hyper's, and what the pointer and a drag are doing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panel {
    pub open: bool,
    /// A child of Hyper's panel (not when opened with Hyper hidden, R-14c).
    pub parented: bool,
    pub dragging: bool,
    pub pointer_over: bool,
    pub tab: u8,
    pub todo: u32,
    /// Hyper's cell when the panel was last placed against it.
    pub cell: Rect,
    pub frame: Rect,
    pub side: PanelSide,
    /// Which opening of the panel this is (`mac::open` counts them), so work started for one
    /// opening never acts on a later one (review of slice 2, items 2 and 7).
    pub opening: u64,
}

/// What an open came to (review of slice 2, items 2 and 5).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Opened {
    /// Set, and the sheet is still the slot's view: draw it.
    Open(Panel),
    /// A newer view took the slot before the check: the open was undone (R-14b).
    Replaced,
    /// No screen to open on: nothing was set, and the caller ends the sheet.
    NoScreen,
}

/// Opens the panel as opening `opening` in `slot` on `screen` (Hyper's place, `None` when
/// hidden, and the usable area): the panel is set first, then `still` (the view slot's check,
/// taken under the runtime's lock, never with `slot` held) says whether the sheet is still the
/// slot's view. A view that took the slot after the check finds the panel set and closes it; one
/// that took it before makes this undo the open, unless the panel was opened again meanwhile.
pub fn open_in(
    slot: &std::sync::Mutex<Option<Panel>>,
    screen: Option<(Option<Place>, Rect)>,
    opening: u64,
    still: impl FnOnce() -> bool,
) -> Opened {
    fn guard(s: &std::sync::Mutex<Option<Panel>>) -> std::sync::MutexGuard<'_, Option<Panel>> {
        s.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    let Some((place, area)) = screen else {
        return Opened::NoScreen;
    };
    // Slice 2 has no rows: To do's count is 0, so it agrees with "Nothing to do right now";
    // slice 3 fills both from the reads Home uses.
    let p = Panel {
        opening,
        ..Panel::opened(place, area, geometry::SHEET_DEFAULT, 0, 0)
    };
    *guard(slot) = Some(p);
    if still() {
        return Opened::Open(p);
    }
    if let Some(q) = guard(slot)
        .as_mut()
        .filter(|q| q.open && q.opening == opening)
    {
        q.open = false;
    }
    Opened::Replaced
}

impl Panel {
    /// The panel as it opens on tab `tab` (R-10, R-14c): beside Hyper at `place`, or with Hyper
    /// hidden (`None`) where Hyper would rest, the bottom centre of `area`, with no parent.
    pub fn opened(place: Option<Place>, area: Rect, saved: Size, tab: u8, todo: u32) -> Panel {
        let parented = place.is_some();
        let place = place.unwrap_or_else(|| Place::bottom_centre(area));
        let sheet = geometry::sheet(place, area, saved);
        Panel {
            open: true,
            parented,
            dragging: false,
            pointer_over: false,
            tab: tab.min(TABS - 1),
            todo,
            cell: place.cell(),
            frame: sheet.frame,
            side: sheet.side,
            opening: 0,
        }
    }

    /// The model as the panel draws it now.
    pub fn model(&self) -> Model {
        model(self.tab, self.todo)
    }

    /// Handles one event from the panel (AC-2). `take_cursor` is the runtime's own check and
    /// bookkeeping for the ask box (`sheet_panel::box_may_take_cursor`, `KeyHolder`); only when
    /// it allows does the box get the keyboard. Events while closed are dropped.
    pub fn on_event(
        &mut self,
        event: &PanelEvent,
        flip: f64,
        take_cursor: impl FnOnce() -> bool,
        renderer: &dyn Renderer,
    ) -> Then {
        if !self.open {
            return Then::Nothing;
        }
        match event {
            PanelEvent::Tab(tab) => {
                self.tab = tab.n;
                renderer.update(&model_bytes(&self.model()));
                Then::Touch
            }
            PanelEvent::AskFocus => {
                if take_cursor() {
                    renderer.focus_box(true);
                }
                Then::Nothing
            }
            PanelEvent::AskRelease => Then::Release,
            PanelEvent::PointerOver(p) => {
                self.pointer_over = p.over;
                Then::Touch
            }
            PanelEvent::Placed(placed) => match placed.side() {
                Some(side) => {
                    self.frame = from_appkit(placed.frame, flip);
                    self.side = side;
                    Then::Turn(side)
                }
                None => Then::Nothing,
            },
            PanelEvent::Dismissed => Then::Dismissed,
            // Rows, the ask box's text and the grip come in slices 3, 5 and 6.
            PanelEvent::Intent(_)
            | PanelEvent::AskEdited(_)
            | PanelEvent::AskSubmit(_)
            | PanelEvent::Resized(_)
            | PanelEvent::GripReset => Then::Nothing,
        }
    }

    /// A drag of Hyper started: the panel stays open (R-6) and its idle clock waits (R-8).
    pub fn drag_started(&mut self) {
        self.dragging = true;
    }

    /// The drag ended with Hyper's cell at `cell`, where the panel is now at its offset from it:
    /// nothing is placed (5.2, "Drop"), but the window server carried the child panel with
    /// Hyper, so its frame moves by the drag (R-19).
    pub fn drag_ended(&mut self, cell: Rect) {
        if self.dragging && self.parented {
            self.frame.x += cell.x - self.cell.x;
            self.frame.y += cell.y - self.cell.y;
            self.cell = cell;
        }
        self.dragging = false;
    }

    /// Whether the idle close waits (R-8), with the pointer at `at` (top-left points) when it
    /// could be read: a drag, the pointer inside the frame, or (unread) Swift's `pointer_over`.
    /// A pointer read outside clears `pointer_over`, so a panel that stopped showing without a
    /// close never holds the close forever.
    pub fn holds_idle_at(&mut self, at: Option<(f64, f64)>) -> bool {
        if !self.open {
            return false;
        }
        if self.dragging {
            return true;
        }
        match at {
            Some(at) if self.holds_pointer(at) => true,
            Some(_) => {
                self.pointer_over = false;
                false
            }
            None => self.pointer_over,
        }
    }

    /// Whether the pointer at `at` (top-left points) is inside the panel's frame (R-8).
    pub fn holds_pointer(&self, at: (f64, f64)) -> bool {
        let f = self.frame;
        self.open && at.0 >= f.x && at.0 < f.right() && at.1 >= f.y && at.1 < f.bottom()
    }

    /// The primary screen's height went from `old` to `new` (both known): the panel's and Hyper's
    /// windows stay where they are in AppKit's points, so their top-left frames move by the change.
    pub fn rebase(&mut self, old: f64, new: f64) {
        if old > 0.0 && new > 0.0 && old != new {
            self.frame.y += new - old;
            self.cell.y += new - old;
        }
    }

    /// [`Panel::replace`] for the opening `opening` only: `None` when the panel was closed and
    /// opened again since that work started (review of slice 2, item 7).
    pub fn replace_for(
        &mut self,
        opening: u64,
        cell: Rect,
        areas: &[Rect],
        saved: Size,
    ) -> Option<Follow> {
        if self.opening != opening {
            return None;
        }
        self.replace(cell, areas, saved)
    }

    /// Hyper moved without a drag to `cell` (a glide's end, a screen change; 5.2): the panel,
    /// carried at its offset as Hyper's child, placed again inside the usable area of the screen
    /// under Hyper. `None` while closed or during a drag (a place is never sent then, AC-6a) or
    /// with no screen; otherwise the new frame, and whether it hopped.
    pub fn replace(&mut self, cell: Rect, areas: &[Rect], saved: Size) -> Option<Follow> {
        if !self.open || self.dragging {
            return None;
        }
        let carried = if self.parented {
            Rect {
                x: self.frame.x + cell.x - self.cell.x,
                y: self.frame.y + cell.y - self.cell.y,
                ..self.frame
            }
        } else {
            self.frame
        };
        let anchor = if self.parented { cell } else { self.cell };
        let f = geometry::follow(anchor, carried, self.side, saved, areas, None)?;
        self.cell = anchor;
        self.frame = f.frame;
        self.side = f.side;
        Some(f)
    }
}

/// The cursor's position in physical pixels as points, on a screen of `scale` pixels a point
/// (`mac::holds_idle`, R-8).
fn points(x: f64, y: f64, scale: f64) -> (f64, f64) {
    (x / scale, y / scale)
}

/// Whether a place after Hyper moved without a drag goes to Swift (`mac::bubble_moved`, AC-6a):
/// only when the frame or the side changed, or the panel hopped.
/// R-17a: the native panel needs both the switch and the native bubble.
fn native(switch: bool, bubble: bool) -> bool {
    switch && bubble
}

fn sent_again(before: (Rect, PanelSide), f: &Follow) -> bool {
    (f.frame, f.side) != before || f.hopped
}

/// The native panel in the running app (macOS): the panel's state, its `hm_panel_*` commands
/// queued to the main thread, and its events queued by the Swift callback and handled on the async
/// runtime. Used only when [`mac::enabled`] (R-17a); otherwise the web sheet is as before.
#[cfg(target_os = "macos")]
pub mod mac {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Mutex, MutexGuard, OnceLock};

    use hyperme_core::geometry::{PanelSide, Rect, SHEET_DEFAULT};
    use hyperme_platform::quick_panel::macos::NativePanel;
    use tauri::AppHandle;

    use super::{Frame, Panel, PanelEvent, Renderer, Then};

    thread_local! {
        /// The panel's C side, on the main thread only (it holds a `MainThreadMarker`).
        static NATIVE: Cell<Option<NativePanel>> = const { Cell::new(None) };
    }
    /// `hm_panel_create` was tried (once per process, R-5: it builds no window).
    static CREATED: AtomicBool = AtomicBool::new(false);
    /// The panel as Rust knows it; `None` before its first open. Never taken in the Swift
    /// callback, which only queues (AC-2). Lock order: PANEL before the runtime's lock, never the
    /// other way: `deliver` asks `claim_ask_cursor` (the runtime's lock) while it holds PANEL, so
    /// no code may take PANEL while it holds the runtime's lock (`close` and `open` run after it
    /// is released, and `open_in`'s check takes it without PANEL held).
    static PANEL: Mutex<Option<Panel>> = Mutex::new(None);
    /// The primary screen's height for AppKit's coordinates, as last read (f64 bits).
    static FLIP: AtomicU64 = AtomicU64::new(0);

    fn panel() -> MutexGuard<'static, Option<Panel>> {
        PANEL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn flip() -> f64 {
        f64::from_bits(FLIP.load(Ordering::Relaxed))
    }

    /// R-17a: the native panel replaces the web sheet only when the app started with
    /// `HYPERME_NATIVE_PANEL=1` (read once) and the native bubble is active.
    pub fn enabled() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        let switch =
            *ON.get_or_init(|| super::switch_on(std::env::var(super::SWITCH).ok().as_deref()));
        super::native(switch, crate::native_bubble::mac::active())
    }

    /// The native panel shows now.
    pub fn is_open() -> bool {
        panel().is_some_and(|p| p.open)
    }

    /// The side the open panel lies on, as Swift last placed it; `None` while closed.
    pub fn side() -> Option<PanelSide> {
        panel().filter(|p| p.open).map(|p| p.side)
    }

    /// Rust's commands, each queued to the main thread in the order sent (interface.md).
    struct Main(AppHandle);

    impl Main {
        fn run(&self, f: impl FnOnce(&NativePanel) + Send + 'static) {
            let app = self.0.clone();
            let _ = self.0.run_on_main_thread(move || {
                if let Some(native) = native(&app) {
                    f(&native);
                }
            });
        }
    }

    fn tuple(f: Frame) -> (f64, f64, f64, f64) {
        (f.x, f.y, f.w, f.h)
    }

    impl Renderer for Main {
        fn geometry_context(&self, values: &[f64]) {
            let values = values.to_vec();
            self.run(move |p| p.geometry_context(&values));
        }
        fn open(&self, model: &[u8], frame: Frame, side: u8, parented: bool) {
            let model = model.to_vec();
            self.run(move |p| {
                // Closed again before the main thread got here (a card took the slot): nothing
                // opens (R-14b).
                if is_open() {
                    p.open(&model, tuple(frame), side, parented);
                }
            });
        }
        fn update(&self, model: &[u8]) {
            let model = model.to_vec();
            self.run(move |p| p.update(&model));
        }
        fn place(&self, frame: Frame, side: u8, hop: bool) {
            self.run(move |p| p.place(tuple(frame), side, hop));
        }
        fn close(&self, cause: u8) {
            self.run(move |p| p.close(cause));
        }
        fn focus_box(&self, on: bool) {
            self.run(move |p| p.focus_box(on));
        }
    }

    /// The panel's C side, registered on first use (main thread). Its events are queued by the
    /// callback, which takes no lock and runs no effect (AC-2), and handled on the async runtime.
    fn native(app: &AppHandle) -> Option<NativePanel> {
        if let Some(native) = NATIVE.with(Cell::get) {
            return Some(native);
        }
        if CREATED.swap(true, Ordering::SeqCst) {
            return None;
        }
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(u8, Vec<u8>)>();
        let Some(native) = NativePanel::create(queue(tx), super::panel_geometry) else {
            tracing::warn!("the native quick panel could not be created");
            return None;
        };
        NATIVE.with(|cell| cell.set(Some(native)));
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            while let Some((kind, bytes)) = rx.recv().await {
                match super::decode(kind, &bytes) {
                    Ok(event) => {
                        deliver(&app, event);
                    }
                    Err(why) => tracing::debug!("quick panel event {kind} dropped: {why}"),
                }
            }
        });
        Some(native)
    }

    /// The Swift callback's sink: it only queues the copied bytes (AC-2, spec 391 AC-21).
    fn queue(
        tx: tokio::sync::mpsc::UnboundedSender<(u8, Vec<u8>)>,
    ) -> Box<dyn Fn(u8, Vec<u8>) + Send + Sync> {
        Box::new(move |kind, bytes| {
            let _ = tx.send((kind, bytes));
        })
    }

    /// Opens the native panel as the view slot's `sheet` shown at `generation` (R-14b): beside
    /// Hyper, as its child, or with Hyper hidden where Hyper would rest, with no parent (R-14c).
    /// Not under the runtime's lock; the slot is checked again after the panel is set
    /// ([`super::open_in`]).
    pub fn open(app: &AppHandle, generation: u64) -> super::Opened {
        static OPENINGS: AtomicU64 = AtomicU64::new(0);
        let screens = crate::native_bubble::mac::screens(app);
        let screen = crate::runtime::screen(app).filter(|_| screens.is_some());
        let opening = OPENINGS.fetch_add(1, Ordering::Relaxed) + 1;
        let opened = super::open_in(&PANEL, screen, opening, || {
            crate::runtime::sheet_still_shown(app, generation)
        });
        let (super::Opened::Open(p), Some(screens)) = (opened, screens) else {
            return opened;
        };
        let flip = screens.main_height;
        FLIP.store(flip.to_bits(), Ordering::Relaxed);
        let main = Main(app.clone());
        main.geometry_context(&super::context(&screens.areas, flip, SHEET_DEFAULT));
        main.open(
            &super::model_bytes(&p.model()),
            super::to_appkit(p.frame, flip),
            p.side.byte(),
            p.parented,
        );
        opened
    }

    /// The sheet ended (`runtime::set_view`, R-14b): the native panel closes, its box letting go
    /// first. Nothing when it is not open.
    pub fn close(app: &AppHandle) {
        {
            let mut guard = panel();
            let Some(p) = guard.as_mut().filter(|p| p.open) else {
                return;
            };
            p.open = false;
            p.dragging = false;
            p.pointer_over = false;
        }
        let main = Main(app.clone());
        main.focus_box(false);
        // Interface.md gives the cause no values yet; 0 until a slice needs them.
        main.close(0);
    }

    /// The ask box takes or lets go of the keyboard (`hm_panel_focus_box`). Nothing while closed.
    pub fn focus_box(app: &AppHandle, on: bool) {
        if is_open() {
            Main(app.clone()).focus_box(on);
        }
    }

    /// A drag of Hyper started (R-6): the open panel stays and its idle clock waits. Returns
    /// whether the native panel is open, so the caller does not close it.
    pub fn drag_started() -> bool {
        let mut guard = panel();
        match guard.as_mut().filter(|p| p.open) {
            Some(p) => {
                p.drag_started();
                true
            }
            None => false,
        }
    }

    /// The drag ended with Hyper's cell at `cell` (top-left): nothing moves, and the two quiet
    /// minutes count from the drop (R-8).
    pub fn drag_ended(app: &AppHandle, cell: Rect) {
        let open = {
            let mut guard = panel();
            match guard.as_mut().filter(|p| p.open) {
                Some(p) => {
                    p.drag_ended(cell);
                    true
                }
                None => false,
            }
        };
        if open {
            crate::runtime::touch_sheet(app);
        }
    }

    /// Whether the idle close waits ([`Panel::holds_idle_at`]): a drag, or the pointer over the
    /// panel, read from the cursor where it can be (top-left points), else Swift's `pointer_over`.
    pub fn holds_idle(app: &AppHandle) -> bool {
        if !is_open() {
            return false;
        }
        let at = app.cursor_position().ok().map(|at| {
            let scale = app
                .monitor_from_point(at.x, at.y)
                .ok()
                .flatten()
                .map_or(1.0, |m| m.scale_factor());
            super::points(at.x, at.y, scale)
        });
        panel().as_mut().is_some_and(|p| p.holds_idle_at(at))
    }

    /// Hyper moved without a drag to `cell` (Reset position's glide, a screen change, a drop's
    /// glide; 5.2): once the move is over, the open panel gets the screens again and is placed
    /// inside the usable area (AC-6a). Never during a drag (`Panel::replace`).
    pub fn bubble_moved(app: &AppHandle, cell: Rect, glide_ms: u32) {
        let Some(opening) = panel().filter(|p| p.open).map(|p| p.opening) else {
            return;
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if glide_ms > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(u64::from(glide_ms) + 20))
                    .await;
            }
            let Some(screens) = crate::native_bubble::mac::screens(&app) else {
                return;
            };
            let flip = screens.main_height;
            let old = f64::from_bits(FLIP.swap(flip.to_bits(), Ordering::Relaxed));
            let placed = {
                let mut guard = panel();
                let Some(p) = guard.as_mut() else {
                    return;
                };
                // A new primary height (a screen change): the stored frames, top-left, follow.
                p.rebase(old, flip);
                let before = (p.frame, p.side);
                // Closed and opened again during the glide: that opening placed itself.
                p.replace_for(opening, cell, &screens.areas, SHEET_DEFAULT)
                    .filter(|f| super::sent_again(before, f))
            };
            let main = Main(app.clone());
            main.geometry_context(&super::context(&screens.areas, flip, SHEET_DEFAULT));
            if let Some(f) = placed {
                main.place(super::to_appkit(f.frame, flip), f.side.byte(), f.hopped);
            }
        });
    }

    /// One decoded event from Swift or the rig (AC-2): handled by [`Panel::on_event`], then what
    /// the runtime does with it. Returns whether an open panel took it.
    pub fn deliver(app: &AppHandle, event: PanelEvent) -> bool {
        let then = {
            let mut guard = panel();
            let Some(p) = guard.as_mut().filter(|p| p.open) else {
                return false;
            };
            p.on_event(
                &event,
                flip(),
                || crate::runtime::claim_ask_cursor(app).is_ok(),
                &Main(app.clone()),
            )
        };
        match then {
            Then::Nothing => {}
            Then::Touch => crate::runtime::touch_sheet(app),
            Then::Release => crate::runtime::ask_release(app, false),
            // Spec 391 R-54: Hyper turns to the side Swift placed it on.
            Then::Turn(_) => crate::native_bubble::mac::sync_sheet(app),
            Then::Dismissed => crate::runtime::close_sheet(app, crate::sheet_panel::Close::Outside),
        }
        true
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Spec 1049 AC-2: the event callback's sink returns while the panel's state is locked:
        /// it only queues, and takes no lock.
        #[test]
        fn the_callback_takes_no_lock() {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(u8, Vec<u8>)>();
            let sink = queue(tx);
            let held = panel();
            let (done_tx, done_rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                hyperme_platform::quick_panel::deliver(sink.as_ref(), 2, br#"{"n":1}"#);
                let _ = done_tx.send(());
            });
            assert!(
                done_rx
                    .recv_timeout(std::time::Duration::from_secs(2))
                    .is_ok(),
                "the callback waited on a lock"
            );
            drop(held);
            assert_eq!(rx.try_recv().unwrap(), (2, br#"{"n":1}"#.to_vec()));
        }

        /// Spec 1049 interface.md: a frame goes to `hm_panel_open` and `hm_panel_place` as x, y,
        /// width and height, in that order.
        #[test]
        fn a_frame_goes_to_swift_as_x_y_w_h() {
            let f = Frame {
                x: 1.0,
                y: -2.0,
                w: 3.0,
                h: 4.0,
            };
            assert_eq!(tuple(f), (1.0, -2.0, 3.0, 4.0));
        }

        /// Spec 1049 R-6 and R-14b: what the runtime reads of the panel follows its state: open
        /// and its side only while it shows, a drag taken only by an open panel, and the primary
        /// screen's height as last stored.
        #[test]
        fn the_runtime_reads_the_panel_as_it_is() {
            let area = Rect {
                x: 0.0,
                y: 0.0,
                width: 1440.0,
                height: 900.0,
            };
            let shown = Panel::opened(None, area, SHEET_DEFAULT, 0, 0);
            *panel() = Some(shown);
            assert!(is_open());
            assert_eq!(side(), Some(shown.side));
            assert!(drag_started());
            assert!(panel().is_some_and(|p| p.dragging));
            *panel() = Some(Panel {
                open: false,
                ..shown
            });
            assert!(!is_open());
            assert_eq!(side(), None);
            assert!(!drag_started());
            *panel() = None;
            FLIP.store(900.5_f64.to_bits(), Ordering::Relaxed);
            assert_eq!(flip(), 900.5);
        }

        /// Spec 1049 R-17a: without the native bubble (none runs in a test) the web sheet stays,
        /// whatever the switch says.
        #[test]
        fn no_native_panel_without_the_bubble() {
            assert!(!enabled());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Spec 1049 AC-2 (slice 1's part): each event of 7.2 decodes from its kind byte and JSON, so
    /// an end to end test's injected event and Swift's are the same bytes.
    #[test]
    fn every_event_of_7_2_decodes() {
        let cases: [(u8, &str, PanelEvent); 11] = [
            (
                kind::INTENT,
                r#"{"row_id":"task:7","action":"tick"}"#,
                PanelEvent::Intent(Intent {
                    row_id: "task:7".into(),
                    action: "tick".into(),
                }),
            ),
            (kind::TAB, r#"{"n":2}"#, PanelEvent::Tab(Tab { n: 2 })),
            (
                kind::ASK_EDITED,
                r#"{"text":"¿qué hay hoy?"}"#,
                PanelEvent::AskEdited(Text {
                    text: "¿qué hay hoy?".into(),
                }),
            ),
            (
                kind::ASK_SUBMIT,
                r#"{"text":"what is on"}"#,
                PanelEvent::AskSubmit(Text {
                    text: "what is on".into(),
                }),
            ),
            (kind::ASK_FOCUS, "", PanelEvent::AskFocus),
            (kind::ASK_RELEASE, "", PanelEvent::AskRelease),
            (
                kind::POINTER_OVER,
                r#"{"over":true}"#,
                PanelEvent::PointerOver(PointerOver { over: true }),
            ),
            (
                kind::RESIZED,
                r#"{"w":420,"h":520.5}"#,
                PanelEvent::Resized(Resized { w: 420.0, h: 520.5 }),
            ),
            (kind::GRIP_RESET, "", PanelEvent::GripReset),
            (
                kind::PLACED,
                r#"{"frame":{"x":-1200,"y":40,"w":420,"h":520},"side":"up_left"}"#,
                PanelEvent::Placed(Placed {
                    frame: Frame {
                        x: -1200.0,
                        y: 40.0,
                        w: 420.0,
                        h: 520.0,
                    },
                    side: "up_left".into(),
                }),
            ),
            (kind::DISMISSED, "", PanelEvent::Dismissed),
        ];
        for (k, json, want) in cases {
            assert_eq!(decode(k, json.as_bytes()), Ok(want), "kind {k}");
        }
    }

    /// Spec 1049 AC-2: bytes that are not one of 7.2's events are refused with the reason, never
    /// read as another event: an unknown kind, fields missing, unknown or of the wrong type,
    /// fields on an event that has none, and values out of range.
    #[test]
    fn what_is_not_an_event_is_refused() {
        assert_eq!(decode(0, b""), Err(Refused::Kind(0)));
        assert_eq!(decode(12, b"{}"), Err(Refused::Kind(12)));
        for (k, json) in [
            (kind::INTENT, r#"{"row_id":"task:7"}"#),
            (
                kind::INTENT,
                r#"{"row_id":"task:7","action":"tick","extra":1}"#,
            ),
            (kind::TAB, r#"{"n":"1"}"#),
            (kind::TAB, ""),
            (kind::POINTER_OVER, r#"{"over":1}"#),
            (kind::ASK_SUBMIT, "not json"),
        ] {
            assert!(
                matches!(decode(k, json.as_bytes()), Err(Refused::Payload(_))),
                "kind {k} {json}"
            );
        }
        assert_eq!(decode(kind::DISMISSED, b"{}"), Err(Refused::Unexpected));
        for (k, json) in [
            (kind::INTENT, r#"{"row_id":"","action":"tick"}"#),
            (kind::TAB, r#"{"n":3}"#),
            (kind::RESIZED, r#"{"w":0,"h":520}"#),
            (
                kind::PLACED,
                r#"{"frame":{"x":0,"y":0,"w":420,"h":520},"side":"left"}"#,
            ),
            (
                kind::PLACED,
                r#"{"frame":{"x":0,"y":0,"w":-1,"h":520},"side":"above"}"#,
            ),
        ] {
            assert!(
                matches!(decode(k, json.as_bytes()), Err(Refused::Value(_))),
                "kind {k} {json}"
            );
        }
    }

    /// Spec 1049 AC-6's `placed{frame, side}`: every side name reads as geometry's side, the six
    /// of the bubble's side byte (`panel_raw`), so Hyper can turn to the side Rust was told.
    #[test]
    fn placed_names_every_side_of_geometry() {
        let names = [
            ("up_left", PanelSide::UpLeft),
            ("above", PanelSide::Above),
            ("up_right", PanelSide::UpRight),
            ("down_left", PanelSide::DownLeft),
            ("below", PanelSide::Below),
            ("down_right", PanelSide::DownRight),
        ];
        for (name, side) in names {
            let json = format!(r#"{{"frame":{{"x":0,"y":0,"w":420,"h":520}},"side":"{name}"}}"#);
            match decode(kind::PLACED, json.as_bytes()) {
                Ok(PanelEvent::Placed(placed)) => assert_eq!(placed.side(), Some(side)),
                other => panic!("{name}: {other:?}"),
            }
        }
    }

    /// Spec 1049 AC-2: the rig's answer echoes the decoded event with its name, so an end to end
    /// test reads what Rust understood (`scripts/rig-e2e-lib.sh`, `rig_post`).
    #[test]
    fn a_decoded_event_echoes_with_its_name() {
        let event = decode(kind::TAB, br#"{"n":0}"#).unwrap();
        assert_eq!(
            serde_json::to_value(&event).unwrap(),
            serde_json::json!({"event": "tab", "n": 0})
        );
        assert_eq!(
            serde_json::to_value(PanelEvent::Dismissed).unwrap(),
            serde_json::json!({"event": "dismissed"})
        );
    }

    // ---- Slice 2 ----

    use std::cell::RefCell;

    use hyperme_core::geometry::{Edge, Point, SHEET_DEFAULT};

    /// The primary screen's height in these tests: the laptop of spec 391 AC-4, menu bar included.
    const FLIP: f64 = 982.0;
    const LAPTOP: Rect = Rect {
        x: 0.0,
        y: 25.0,
        width: 1512.0,
        height: 913.0,
    };
    const DESK: Rect = Rect {
        x: 1512.0,
        y: 0.0,
        width: 1920.0,
        height: 1050.0,
    };

    /// Spec 1049 AC-3: the model of an empty panel on To do serialises as the golden file the
    /// Swift test decodes (`QuickPanelTests::decodes_golden_model`); `HYPERME_UPDATE_GOLDEN=1`
    /// rewrites it. A renamed field fails here and there.
    #[test]
    fn golden_model() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../crates/hyperme-platform/swift/HyperMeBubble/Tests/HyperMeBubbleTests/panel-model/v1-empty.json",
        );
        let ours = serde_json::to_value(model(0, 0)).unwrap();
        if std::env::var("HYPERME_UPDATE_GOLDEN").as_deref() == Ok("1") {
            let text = serde_json::to_string_pretty(&ours).unwrap() + "\n";
            std::fs::write(&path, text).unwrap();
        }
        let golden: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(ours, golden);
        // Unknown fields are refused, as Swift refuses them.
        let mut extra = golden.clone();
        extra["more"] = serde_json::json!(1);
        assert!(serde_json::from_value::<Model>(extra).is_err());
        assert_eq!(
            serde_json::from_value::<Model>(golden).unwrap(),
            model(0, 0)
        );
    }

    /// R-17a: the native panel only with `HYPERME_NATIVE_PANEL=1`.
    #[test]
    fn the_switch_is_only_1() {
        assert!(switch_on(Some("1")));
        for off in [None, Some(""), Some("0"), Some("true"), Some("yes")] {
            assert!(!switch_on(off), "{off:?}");
        }
    }

    /// Calls the exported geometry function as Swift does; `None` when it wrote nothing.
    fn call(
        context: &[f64],
        hyper: Frame,
        panel: Frame,
        side: u8,
        now: f64,
        last_hop: f64,
    ) -> (u8, Option<(Frame, u8)>) {
        let mut out = [f64::NAN; 4];
        let mut out_side = 0xffu8;
        let code = panel_geometry(
            context.as_ptr(),
            context.len(),
            hyper.x,
            hyper.y,
            hyper.w,
            hyper.h,
            panel.x,
            panel.y,
            panel.w,
            panel.h,
            side,
            now,
            last_hop,
            out.as_mut_ptr(),
            &mut out_side,
        );
        let wrote = (out_side != 0xff).then_some((
            Frame {
                x: out[0],
                y: out[1],
                w: out[2],
                h: out[3],
            },
            out_side,
        ));
        (code, wrote)
    }

    fn cell(x: f64, y: f64) -> Rect {
        Rect {
            x,
            y,
            width: geometry::CELL,
            height: geometry::CELL,
        }
    }

    /// Spec 1049 AC-5: frames cross in bottom-left points and match the top-left geometry. The
    /// panel carried at its offset by a move of Hyper is no change; a panel that lags is put
    /// where `follow` puts it, in AppKit points.
    #[test]
    fn geometry_fn_converts_both_ways() {
        let areas = [LAPTOP, DESK];
        let ctx = context(&areas, FLIP, SHEET_DEFAULT);
        let place = Place {
            edge: Edge::Bottom,
            origin: Point {
                x: 1300.0,
                y: 800.0,
            },
        };
        let s = geometry::sheet(place, LAPTOP, SHEET_DEFAULT);
        let moved_cell = cell(1290.0, 790.0);
        let carried = Rect {
            x: s.frame.x - 10.0,
            y: s.frame.y - 10.0,
            ..s.frame
        };
        let (code, wrote) = call(
            &ctx,
            to_appkit(moved_cell, FLIP),
            to_appkit(carried, FLIP),
            s.side.byte(),
            100.0,
            -1.0,
        );
        assert_eq!((code, wrote), (moved::NO_CHANGE, None));
        // Lagging: the panel still at its old frame.
        let (code, wrote) = call(
            &ctx,
            to_appkit(moved_cell, FLIP),
            to_appkit(s.frame, FLIP),
            s.side.byte(),
            100.0,
            -1.0,
        );
        assert_eq!(code, moved::MOVED);
        let (frame, side) = wrote.unwrap();
        assert_eq!(side, s.side.byte());
        assert_eq!(from_appkit(frame, FLIP), carried);
        assert_eq!(to_appkit(from_appkit(frame, FLIP), FLIP), frame);
    }

    /// Spec 1049 AC-5: a hop answers 2 with the new side's byte.
    #[test]
    fn geometry_fn_hop_returns_2_with_the_new_side() {
        let ctx = context(&[LAPTOP], FLIP, SHEET_DEFAULT);
        // Up-left of a Hyper 438 pt from the left: 420 pt no longer fit on the left.
        let hyper = cell(438.0, 700.0);
        let panel = Rect {
            x: hyper.x - 8.0 - 420.0,
            y: hyper.bottom() - 520.0,
            width: 420.0,
            height: 520.0,
        };
        let (code, wrote) = call(
            &ctx,
            to_appkit(hyper, FLIP),
            to_appkit(panel, FLIP),
            PanelSide::UpLeft.byte(),
            1000.0,
            -1.0,
        );
        assert_eq!(code, moved::HOPPED);
        let (frame, side) = wrote.unwrap();
        assert_eq!(side, PanelSide::UpRight.byte());
        assert_eq!(from_appkit(frame, FLIP).x, hyper.right() + 8.0);
        // Within 400 ms of the last hop it does not hop.
        let (code, wrote) = call(
            &ctx,
            to_appkit(hyper, FLIP),
            to_appkit(panel, FLIP),
            PanelSide::UpLeft.byte(),
            1000.0,
            700.0,
        );
        assert_eq!(code, moved::MOVED);
        assert_eq!(wrote.unwrap().1, PanelSide::UpLeft.byte());
        // 500 ms after the last hop it may hop again: the time since is now less the last hop.
        let (code, wrote) = call(
            &ctx,
            to_appkit(hyper, FLIP),
            to_appkit(panel, FLIP),
            PanelSide::UpLeft.byte(),
            1000.0,
            500.0,
        );
        assert_eq!(
            (code, wrote.unwrap().1),
            (moved::HOPPED, PanelSide::UpRight.byte())
        );
    }

    /// Spec 1049 AC-5: a short context, another version, no screen, a side byte no side has, or a
    /// number that is not finite answers 0 and writes nothing.
    #[test]
    fn geometry_fn_refuses_what_it_cannot_read() {
        let ctx = context(&[LAPTOP], FLIP, SHEET_DEFAULT);
        let hyper = to_appkit(cell(438.0, 700.0), FLIP);
        let panel = to_appkit(
            Rect {
                x: 10.0,
                y: 314.0,
                width: 420.0,
                height: 520.0,
            },
            FLIP,
        );
        let side = PanelSide::UpLeft.byte();
        let mut other_version = ctx.clone();
        other_version[0] = 2.0;
        let mut no_screen = ctx.clone();
        no_screen[4] = 0.0;
        let mut nan_area = ctx.clone();
        nan_area[6] = f64::NAN;
        for bad in [
            &ctx[..8],
            &ctx[..4],
            &[][..],
            &other_version[..],
            &no_screen[..],
            &nan_area[..],
        ] {
            assert_eq!(
                call(bad, hyper, panel, side, 0.0, -1.0),
                (0, None),
                "{bad:?}"
            );
        }
        assert_eq!(call(&ctx, hyper, panel, 0, 0.0, -1.0), (0, None));
        assert_eq!(call(&ctx, hyper, panel, 9, 0.0, -1.0), (0, None));
        let nan = Frame {
            x: f64::INFINITY,
            ..hyper
        };
        assert_eq!(call(&ctx, nan, panel, side, 0.0, -1.0), (0, None));
        assert_eq!(call(&ctx, hyper, panel, side, f64::NAN, -1.0), (0, None));
    }

    /// Spec 1049 AC-5: a panic inside the geometry function answers "no change".
    #[test]
    fn geometry_fn_panic_returns_0() {
        assert_eq!(guarded(|| panic!("a bug in geometry")), moved::NO_CHANGE);
        assert_eq!(guarded(|| moved::HOPPED), moved::HOPPED);
    }

    /// Interface.md: the context lists every usable area in AppKit points after the version,
    /// `flip` and the remembered size.
    #[test]
    fn the_context_lists_each_usable_area_in_appkit_points() {
        let ctx = context(&[LAPTOP, DESK], FLIP, SHEET_DEFAULT);
        assert_eq!(
            ctx,
            vec![
                1.0, FLIP, 420.0, 520.0, 2.0, //
                0.0, 44.0, 1512.0, 913.0, //
                1512.0, -68.0, 1920.0, 1050.0,
            ]
        );
    }

    #[derive(Default)]
    struct Fake {
        calls: RefCell<Vec<String>>,
    }

    impl Renderer for Fake {
        fn geometry_context(&self, values: &[f64]) {
            self.calls
                .borrow_mut()
                .push(format!("context {}", values.len()));
        }
        fn open(&self, model: &[u8], frame: Frame, side: u8, parented: bool) {
            let m: Model = serde_json::from_slice(model).unwrap();
            self.calls
                .borrow_mut()
                .push(format!("open tab {} {frame:?} {side} {parented}", m.tab));
        }
        fn update(&self, model: &[u8]) {
            let m: Model = serde_json::from_slice(model).unwrap();
            self.calls
                .borrow_mut()
                .push(format!("update tab {}", m.tab));
        }
        fn place(&self, frame: Frame, side: u8, hop: bool) {
            self.calls
                .borrow_mut()
                .push(format!("place {frame:?} {side} {hop}"));
        }
        fn close(&self, cause: u8) {
            self.calls.borrow_mut().push(format!("close {cause}"));
        }
        fn focus_box(&self, on: bool) {
            self.calls.borrow_mut().push(format!("focus_box {on}"));
        }
    }

    fn open_panel() -> Panel {
        Panel::opened(
            Some(Place::bottom_centre(LAPTOP)),
            LAPTOP,
            SHEET_DEFAULT,
            0,
            0,
        )
    }

    /// Spec 1049 AC-2: an event from the panel reaches its handler: a tab click draws the model
    /// on that tab; a click outside closes it; `placed` keeps Rust's frame and side and turns
    /// Hyper; the box's release gives the keyboard back. Nothing reaches a closed panel.
    #[test]
    fn an_event_reaches_the_handler() {
        let fake = Fake::default();
        let mut panel = open_panel();
        let tab = decode(kind::TAB, br#"{"n":2}"#).unwrap();
        assert_eq!(panel.on_event(&tab, FLIP, || true, &fake), Then::Touch);
        assert_eq!(*fake.calls.borrow(), ["update tab 2"]);
        assert_eq!(panel.tab, 2);
        let placed = decode(
            kind::PLACED,
            br#"{"frame":{"x":100,"y":200,"w":420,"h":520},"side":"down_right"}"#,
        )
        .unwrap();
        assert_eq!(
            panel.on_event(&placed, FLIP, || true, &fake),
            Then::Turn(PanelSide::DownRight)
        );
        assert_eq!(
            panel.frame,
            Rect {
                x: 100.0,
                y: FLIP - 720.0,
                width: 420.0,
                height: 520.0
            }
        );
        let release = decode(kind::ASK_RELEASE, b"").unwrap();
        assert_eq!(
            panel.on_event(&release, FLIP, || true, &fake),
            Then::Release
        );
        let outside = decode(kind::DISMISSED, b"").unwrap();
        assert_eq!(
            panel.on_event(&outside, FLIP, || true, &fake),
            Then::Dismissed
        );
        panel.open = false;
        assert_eq!(panel.on_event(&tab, FLIP, || true, &fake), Then::Nothing);
        assert_eq!(fake.calls.borrow().len(), 1);
    }

    /// Spec 1049 AC-2: `ask_focus` is a request: the box gets `focus_box(true)` only when the
    /// runtime's check (`box_may_take_cursor`, with its `KeyHolder` bookkeeping) allows it.
    #[test]
    fn ask_focus_gets_focus_box_only_when_allowed() {
        let focus = decode(kind::ASK_FOCUS, b"").unwrap();
        let fake = Fake::default();
        let mut panel = open_panel();
        panel.on_event(&focus, FLIP, || false, &fake);
        assert!(fake.calls.borrow().is_empty());
        let asked = std::cell::Cell::new(0);
        panel.on_event(
            &focus,
            FLIP,
            || {
                asked.set(asked.get() + 1);
                true
            },
            &fake,
        );
        assert_eq!(asked.get(), 1);
        assert_eq!(*fake.calls.borrow(), ["focus_box true"]);
    }

    /// Spec 1049 R-14c, AC-10b: opened with Hyper hidden, the panel has no parent and lies beside
    /// where Hyper would rest, the bottom centre; with Hyper shown, beside Hyper, as its child.
    #[test]
    fn opened_with_hyper_hidden_has_no_parent() {
        let hidden = Panel::opened(None, LAPTOP, SHEET_DEFAULT, 0, 0);
        let home = Place::bottom_centre(LAPTOP);
        assert!(!hidden.parented);
        assert_eq!(
            hidden.frame,
            geometry::sheet(home, LAPTOP, SHEET_DEFAULT).frame
        );
        let place = Place {
            edge: Edge::Right,
            origin: Point {
                x: 1400.0,
                y: 300.0,
            },
        };
        let shown = Panel::opened(Some(place), LAPTOP, SHEET_DEFAULT, 0, 0);
        assert!(shown.parented);
        assert_eq!(
            shown.side,
            geometry::sheet(place, LAPTOP, SHEET_DEFAULT).side
        );
        assert_eq!(shown.cell, place.cell());
    }

    /// Spec 1049 AC-6a, R-8: during a drag Rust sends no place, and the idle close waits; the
    /// drop moves nothing.
    #[test]
    fn place_during_drag_dropped() {
        let mut panel = open_panel();
        let before = panel;
        panel.drag_started();
        assert!(panel.holds_idle_at(None));
        assert_eq!(
            panel.replace(cell(100.0, 100.0), &[LAPTOP], SHEET_DEFAULT),
            None
        );
        let dropped = cell(before.cell.x - 50.0, before.cell.y - 40.0);
        panel.drag_ended(dropped);
        assert!(!panel.holds_idle_at(None));
        assert_eq!(panel.cell, dropped);
        // The window server carried the child panel with Hyper: Rust's frame moved by the drag.
        let carried = Rect {
            x: before.frame.x - 50.0,
            y: before.frame.y - 40.0,
            ..before.frame
        };
        assert_eq!((panel.frame, panel.side), (carried, before.side));
        // Closed, nothing is placed either.
        let mut closed = open_panel();
        closed.open = false;
        assert_eq!(
            closed.replace(cell(100.0, 100.0), &[LAPTOP], SHEET_DEFAULT),
            None
        );
    }

    /// Spec 1049 R-19, AC-6a: a panel above Hyper at the bottom centre, dragged 300 pt along the
    /// bottom and dropped, then placed again after the drop's glide, keeps its offset to Hyper;
    /// and the pointer test of the idle close (R-8) reads the frame where the panel now is.
    #[test]
    fn drag_drop_then_replace_keeps_the_offset() {
        let mut panel = open_panel();
        assert_eq!(panel.side, PanelSide::Above);
        let before = panel;
        panel.drag_started();
        let dropped = cell(before.cell.x - 300.0, before.cell.y);
        panel.drag_ended(dropped);
        let centre = |f: Rect| (f.x + f.width / 2.0, f.y + f.height / 2.0);
        assert!(panel.holds_pointer(centre(Rect {
            x: before.frame.x - 300.0,
            ..before.frame
        })));
        assert!(!panel.holds_pointer((before.frame.right() - 1.0, before.frame.y + 1.0)));
        // The drop's glide snaps Hyper 10 pt further.
        let snap = cell(dropped.x - 10.0, dropped.y);
        panel.replace(snap, &[LAPTOP], SHEET_DEFAULT);
        assert_eq!(panel.side, PanelSide::Above);
        assert!(
            (panel.frame.x - snap.x - (before.frame.x - before.cell.x)).abs() < 1e-9,
            "{:?} against {:?}",
            panel.frame,
            snap
        );
    }

    /// Spec 1049 R-14b (review of slice 2, item 2): the panel is set before the view slot is
    /// checked again, so a card that takes the slot after the check finds it open and closes it;
    /// a card that took it before the check undoes the open. Undoing never closes a panel opened
    /// since. Item 5: with no screen nothing opens, so the caller ends the sheet.
    #[test]
    fn a_card_between_the_check_and_the_open_wins() {
        let slot = std::sync::Mutex::new(None::<Panel>);
        let area = Some((Some(Place::bottom_centre(LAPTOP)), LAPTOP));
        let seen = std::cell::Cell::new(false);
        let opened = open_in(&slot, area, 1, || {
            seen.set(
                slot.lock()
                    .unwrap()
                    .is_some_and(|p| p.open && p.opening == 1),
            );
            true
        });
        assert!(seen.get(), "set before the check");
        assert_eq!(opened, Opened::Open(slot.lock().unwrap().unwrap()));
        let replaced = open_in(&slot, area, 2, || false);
        assert_eq!(replaced, Opened::Replaced);
        assert!(!slot.lock().unwrap().unwrap().open, "undone");
        // Opened again (5) while 4 was being checked: undoing 4 leaves 5 alone.
        let late = open_in(&slot, area, 4, || {
            *slot.lock().unwrap() = Some(Panel {
                opening: 5,
                ..open_panel()
            });
            false
        });
        assert_eq!(late, Opened::Replaced);
        assert!(
            slot.lock()
                .unwrap()
                .is_some_and(|p| p.open && p.opening == 5)
        );
        // Item 5: no screen, nothing set.
        let empty = std::sync::Mutex::new(None::<Panel>);
        assert_eq!(open_in(&empty, None, 6, || true), Opened::NoScreen);
        assert!(empty.lock().unwrap().is_none());
    }

    /// Spec 1049 R-8: the cursor's pixels become points by the screen's scale, so the pointer
    /// over the panel holds the idle close on a Retina screen.
    #[test]
    fn the_cursor_becomes_points_by_the_scale() {
        assert_eq!(points(300.0, 120.0, 2.0), (150.0, 60.0));
    }

    /// Spec 1049 AC-6a: after a move without a drag, a place goes to Swift only when the frame
    /// or the side changed, or the panel hopped.
    #[test]
    fn only_a_changed_place_is_sent_again() {
        let frame = LAPTOP;
        let moved = Rect { x: 10.0, ..LAPTOP };
        let f = |frame, side, hopped| Follow {
            frame,
            side,
            hopped,
        };
        let before = (frame, PanelSide::Above);
        assert!(!sent_again(before, &f(frame, PanelSide::Above, false)));
        assert!(sent_again(before, &f(moved, PanelSide::Above, false)));
        assert!(sent_again(before, &f(frame, PanelSide::Below, false)));
        assert!(sent_again(before, &f(frame, PanelSide::Above, true)));
    }

    /// Spec 1049 R-17a: the switch alone or the bubble alone never turns the native panel on.
    #[test]
    fn the_native_panel_needs_the_switch_and_the_bubble() {
        assert!(native(true, true));
        assert!(!native(true, false));
        assert!(!native(false, true));
    }

    /// Spec 1049 AC-6a (review of slice 2, item 7): a place computed for one opening of the panel
    /// (a glide's end, after its sleep) is dropped when the panel was closed and opened again.
    #[test]
    fn a_place_for_an_earlier_opening_is_dropped() {
        let mut panel = Panel {
            opening: 2,
            ..open_panel()
        };
        let home = Place::bottom_centre(LAPTOP).cell();
        let moved = cell(home.x - 400.0, home.y);
        assert_eq!(panel.replace_for(1, moved, &[LAPTOP], SHEET_DEFAULT), None);
        assert_eq!(panel.cell, home);
        assert!(
            panel
                .replace_for(2, moved, &[LAPTOP], SHEET_DEFAULT)
                .is_some()
        );
    }

    /// Spec 1049 (interface.md, "Coordinates and sides"; review of slice 2): the primary screen's
    /// height changed, so the stored top-left frames, unchanged in AppKit's points where the
    /// windows are, move by the change.
    #[test]
    fn a_new_primary_height_rebases_the_frames() {
        let mut panel = open_panel();
        let before = panel;
        panel.rebase(FLIP, FLIP + 120.0);
        assert_eq!(panel.frame.y, before.frame.y + 120.0);
        assert_eq!(panel.cell.y, before.cell.y + 120.0);
        assert_eq!(
            to_appkit(panel.frame, FLIP + 120.0),
            to_appkit(before.frame, FLIP)
        );
    }

    /// Spec 1049 R-8 (review of slice 2, NIT): `pointer_over` holds the idle close only while the
    /// pointer is in the panel's frame; a pointer read outside clears it, so a panel that stopped
    /// showing without a close (Hyper hidden) never holds the close forever. Unread, it holds.
    #[test]
    fn pointer_over_holds_only_while_inside() {
        let mut panel = open_panel();
        let f = panel.frame;
        let inside = (f.x + 1.0, f.y + 1.0);
        let outside = (f.x - 1.0, f.y - 1.0);
        panel.pointer_over = true;
        assert!(panel.holds_idle_at(None));
        assert!(panel.holds_idle_at(Some(inside)));
        assert!(!panel.holds_idle_at(Some(outside)));
        assert!(!panel.pointer_over, "cleared");
        assert!(panel.holds_idle_at(Some(inside)), "inside holds by itself");
        panel.drag_started();
        assert!(panel.holds_idle_at(Some(outside)), "a drag holds");
    }

    /// Spec 1049 AC-6a (5.2): after Reset position's glide, or a screen change, Rust places the
    /// open panel again inside the usable area of the screen under Hyper.
    #[test]
    fn replaced_after_glide() {
        // Open beside Hyper at the laptop's top right; Reset glides Hyper to the bottom centre,
        // carrying the panel below the screen's bottom.
        let place = Place {
            edge: Edge::Top,
            origin: Point { x: 1300.0, y: 40.0 },
        };
        let mut panel = Panel::opened(Some(place), LAPTOP, SHEET_DEFAULT, 0, 0);
        let home = Place::bottom_centre(LAPTOP).cell();
        let f = panel
            .replace(home, &[LAPTOP, DESK], SHEET_DEFAULT)
            .expect("placed again");
        assert!(LAPTOP.holds(&f.frame, geometry::MARGIN), "{f:?}");
        assert!(!f.frame.overlaps(&home));
        assert_eq!((panel.frame, panel.cell), (f.frame, home));
        // The laptop's screen went: the panel follows Hyper onto the desk.
        let on_desk = cell(1600.0, 900.0);
        let f = panel.replace(on_desk, &[DESK], SHEET_DEFAULT).unwrap();
        assert!(DESK.holds(&f.frame, geometry::MARGIN), "{f:?}");
    }

    /// Interface.md, "The model, version 1": slice 2 has no rows, so each tab says it is empty in
    /// its own words; Chat and Dictations never show To do's line.
    #[test]
    fn each_tab_says_it_is_empty() {
        assert_eq!(model(0, 0).empty, "Nothing to do right now");
        assert_eq!(model(1, 0).empty, "No chat yet");
        assert_eq!(model(2, 0).empty, "No dictations yet");
    }

    /// Interface.md, "The model, version 1": the model never names a tab it does not list, so
    /// Swift never reads past `tabs`; a tab beyond the last is the last.
    #[test]
    fn the_model_names_only_a_tab_it_lists() {
        for tab in [TABS, TABS + 1, u8::MAX] {
            let m = model(tab, 0);
            assert_eq!(usize::from(m.tab), m.tabs.len() - 1, "{tab}");
        }
    }

    /// Interface.md, "The geometry function": Swift's pointers are optional. A null context or a
    /// null out pointer answers 0, and nothing is read or written through it, on a call that
    /// moves the panel when every pointer is there.
    #[test]
    fn geometry_fn_null_pointers_return_0() {
        let ctx = context(&[LAPTOP], FLIP, SHEET_DEFAULT);
        let place = Place {
            edge: Edge::Bottom,
            origin: Point {
                x: 1300.0,
                y: 800.0,
            },
        };
        let s = geometry::sheet(place, LAPTOP, SHEET_DEFAULT);
        let hyper = to_appkit(cell(1290.0, 790.0), FLIP);
        let panel = to_appkit(s.frame, FLIP);
        let geometry = |context: *const f64, out: *mut f64, out_side: *mut u8| {
            panel_geometry(
                context,
                ctx.len(),
                hyper.x,
                hyper.y,
                hyper.w,
                hyper.h,
                panel.x,
                panel.y,
                panel.w,
                panel.h,
                s.side.byte(),
                100.0,
                -1.0,
                out,
                out_side,
            )
        };
        let mut out = [f64::NAN; 4];
        let mut side = 0xffu8;
        assert_eq!(
            geometry(ctx.as_ptr(), out.as_mut_ptr(), &mut side),
            moved::MOVED
        );
        let mut out = [f64::NAN; 4];
        let mut side = 0xffu8;
        assert_eq!(
            geometry(std::ptr::null(), out.as_mut_ptr(), &mut side),
            moved::NO_CHANGE
        );
        assert_eq!(
            geometry(ctx.as_ptr(), std::ptr::null_mut(), &mut side),
            moved::NO_CHANGE
        );
        assert_eq!(
            geometry(ctx.as_ptr(), out.as_mut_ptr(), std::ptr::null_mut()),
            moved::NO_CHANGE
        );
        assert!(
            out.iter().all(|n| n.is_nan()) && side == 0xff,
            "nothing written"
        );
    }

    /// Spec 1049 AC-5: a context the function cannot read (short, a screen count that is not a
    /// whole number or is over [`MAX_SCREENS`], fewer areas than it says) is refused by reading
    /// it, not by a panic the guard turns into 0: in the app a panic writes a crash file and a
    /// backtrace (spec 200), which no sample of a drag may do.
    #[test]
    fn geometry_refuses_a_bad_context_without_a_panic() {
        let ctx = context(&[LAPTOP], FLIP, SHEET_DEFAULT);
        let hyper = to_appkit(cell(438.0, 700.0), FLIP);
        let panel = to_appkit(
            Rect {
                x: 10.0,
                y: 314.0,
                width: 420.0,
                height: 520.0,
            },
            FLIP,
        );
        let side = PanelSide::UpLeft.byte();
        let mut half = ctx.clone();
        half[4] = 1.5;
        let mut over = ctx[..5].to_vec();
        over[4] = MAX_SCREENS as f64 + 1.0;
        for _ in 0..=MAX_SCREENS {
            over.extend_from_slice(&ctx[5..9]);
        }
        // Two screens named, one screen's values sent.
        let mut short = ctx[..9].to_vec();
        short[4] = 2.0;
        for bad in [
            &ctx[..4],
            &[][..],
            &ctx[..8],
            &half[..],
            &over[..],
            &short[..],
        ] {
            assert_eq!(
                place_in(bad, hyper, panel, side, (0.0, -1.0)),
                None,
                "{bad:?}"
            );
        }
    }

    /// Spec 1049 AC-5: the function reads every usable area of the context, up to
    /// [`MAX_SCREENS`]: with Hyper on the second of two screens, and on the last of sixteen, a
    /// panel lagging behind a move of Hyper is put where `follow` puts it on that screen.
    #[test]
    fn geometry_fn_reads_every_screen() {
        let sixteen: Vec<Rect> = (0..MAX_SCREENS)
            .map(|i| Rect {
                x: 1920.0 * i as f64,
                y: 0.0,
                width: 1920.0,
                height: 1050.0,
            })
            .collect();
        for areas in [&[LAPTOP, DESK][..], &sixteen[..]] {
            let last = *areas.last().unwrap();
            let home = Place::bottom_centre(last);
            let s = geometry::sheet(home, last, SHEET_DEFAULT);
            let moved_cell = cell(home.cell().x - 10.0, home.cell().y - 10.0);
            let want =
                geometry::follow(moved_cell, s.frame, s.side, SHEET_DEFAULT, areas, None).unwrap();
            assert!(last.holds(&want.frame, geometry::MARGIN), "{want:?}");
            assert_ne!(want.frame, s.frame);
            let (code, wrote) = call(
                &context(areas, FLIP, SHEET_DEFAULT),
                to_appkit(moved_cell, FLIP),
                to_appkit(s.frame, FLIP),
                s.side.byte(),
                100.0,
                -1.0,
            );
            assert_eq!(
                (code, wrote),
                (
                    moved::MOVED,
                    Some((to_appkit(want.frame, FLIP), want.side.byte()))
                ),
                "{} screens",
                areas.len()
            );
        }
    }

    /// Spec 1049 R-14c, R-19: a panel opened with Hyper hidden has no parent, so the window server
    /// does not carry it with a drag of Hyper, and the drop leaves its frame where it is.
    #[test]
    fn a_drop_moves_only_a_child_panel() {
        let mut panel = Panel::opened(None, LAPTOP, SHEET_DEFAULT, 0, 0);
        let before = panel;
        panel.drag_started();
        panel.drag_ended(cell(before.cell.x - 50.0, before.cell.y - 40.0));
        assert_eq!(panel.frame, before.frame);
    }

    /// Interface.md, "Coordinates and sides": the primary screen's height is unknown (0) until it
    /// is first read (`mac::FLIP` starts at 0), so a change from or to an unknown height moves
    /// nothing; only a change between two known heights rebases.
    #[test]
    fn an_unknown_primary_height_rebases_nothing() {
        for (old, new) in [(0.0, FLIP), (FLIP, 0.0)] {
            let mut panel = open_panel();
            let before = panel;
            panel.rebase(old, new);
            assert_eq!(
                (panel.frame, panel.cell),
                (before.frame, before.cell),
                "{old} to {new}"
            );
        }
    }

    /// Spec 1049 R-10 and interface.md, "The model, version 1": a panel asked to open on a tab
    /// past the last opens on the last, and says that tab's own empty line, not To do's.
    #[test]
    fn opened_past_the_last_tab_shows_the_last() {
        let place = Some(Place::bottom_centre(LAPTOP));
        let panel = Panel::opened(place, LAPTOP, SHEET_DEFAULT, TABS, 0);
        assert_eq!(panel.model().empty, "No dictations yet");
    }

    /// Spec 1049 R-8: the frame holds the pointer on its left and top edges but not on its right
    /// and bottom ones, so two frames side by side never both hold one point.
    #[test]
    fn the_right_and_bottom_edges_are_outside() {
        let panel = open_panel();
        let f = panel.frame;
        assert!(panel.holds_pointer((f.x, f.y)));
        assert!(!panel.holds_pointer((f.right(), f.y + 1.0)));
        assert!(!panel.holds_pointer((f.x + 1.0, f.bottom())));
    }
}
