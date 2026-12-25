//! Where the bubble, the pill, the cards and the quick sheet go (spec 391, R-9, R-10, R-38,
//! R-39, R-41). Pure geometry in logical points, origin top-left and y growing down, as Tauri
//! reports monitors. No window, no platform code: the app asks these functions for frames and
//! applies them.
//!
//! For slice 3b, which saves the size: save it only after a real drag of the grip (`is_drag`),
//! so a click on the grip, on a screen where `fitted` shrank the sheet, never overwrites the
//! remembered size (R-41).

/// The bubble's panel cell; distances in spec 391 are to this cell. 96 pt since the owner chose
/// the bigger Hyper (D-15, 4 December 2026; 60 pt before); the 0.1 bead does not use it.
pub const CELL: f64 = 96.0;
/// How far the bubble, the cards and the sheet stay inside the usable area (R-9, R-10).
pub const MARGIN: f64 = 12.0;
/// The gap between the bubble and the sheet (R-10).
pub const GAP: f64 = 8.0;
/// A press that moves no more than this is a click, not a drag (R-8).
pub const CLICK_SLOP: f64 = 4.0;
/// The smallest sheet: four tabs with counts, three rows and the ask box (R-39).
pub const SHEET_MIN: Size = Size {
    width: 360.0,
    height: 400.0,
};
/// The sheet's starting size, and the size a double-click on the grip restores (R-40).
pub const SHEET_DEFAULT: Size = Size {
    width: 420.0,
    height: 520.0,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// A rectangle in logical points: a screen's usable area, the bubble's cell or a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    pub fn centre(&self) -> Point {
        Point {
            x: self.x + self.width / 2.0,
            y: self.y + self.height / 2.0,
        }
    }

    pub fn size(&self) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    /// Half-open, so a point on the line between two screens belongs to one of them.
    fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    fn distance_to(&self, p: Point) -> f64 {
        let dx = (self.x - p.x).max(p.x - self.right()).max(0.0);
        let dy = (self.y - p.y).max(p.y - self.bottom()).max(0.0);
        dx.hypot(dy)
    }

    /// True when the two rectangles share any area (touching edges do not overlap).
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// True when `inner` lies inside this rectangle, `inset` points in from every edge.
    pub fn holds(&self, inner: &Rect, inset: f64) -> bool {
        const EPS: f64 = 1e-9;
        inner.x >= self.x + inset - EPS
            && inner.y >= self.y + inset - EPS
            && inner.right() <= self.right() - inset + EPS
            && inner.bottom() <= self.bottom() - inset + EPS
    }
}

/// The edge of the usable area nearest the bubble, which sets which way the pill, the cards and
/// the sheet open from it (R-9, R-10). Since #590 the bubble need not touch it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Bottom,
    Top,
    Left,
    Right,
}

/// A corner of the sheet, for the grip (R-38).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Where the bubble sits: the edge of the usable area nearest it and the top-left of its cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub edge: Edge,
    pub origin: Point,
}

impl Place {
    /// The bubble's cell.
    pub fn cell(&self) -> Rect {
        Rect {
            x: self.origin.x,
            y: self.origin.y,
            width: CELL,
            height: CELL,
        }
    }

    /// The default place: the bottom centre of `area`, 12 pt above its bottom (R-1, R-11).
    pub fn bottom_centre(area: Rect) -> Place {
        Place {
            edge: Edge::Bottom,
            origin: Point {
                x: area.x + (area.width - CELL) / 2.0,
                y: area.bottom() - MARGIN - CELL,
            },
        }
    }
}

/// The black dictation pill's size (spec 1364, R-2, R-3, R-7): held, hands-free, and with something
/// open beside Hyper, when it is as wide as the cell so it never leaves it.
pub const PILL_HELD: f64 = 120.0;
pub const PILL_HANDS_FREE: f64 = 140.0;
pub const PILL_BESIDE: f64 = CELL;
pub const PILL_HEIGHT: f64 = 32.0;

/// Where the black dictation pill goes (spec 1364, R-6, R-7): centred on Hyper's `cell`, slid
/// sideways only as far as needed to stay `MARGIN` inside the usable `area`. `open`: a panel or a
/// card is on screen beside Hyper.
pub fn dictation_pill(cell: Rect, area: Rect, hands_free: bool, open: bool) -> Rect {
    let width = match (open, hands_free) {
        (true, _) => PILL_BESIDE,
        (false, true) => PILL_HANDS_FREE,
        (false, false) => PILL_HELD,
    };
    let centre = cell.centre();
    Rect {
        x: slide(centre.x, width, area.x, area.right()),
        y: centre.y - PILL_HEIGHT / 2.0,
        width,
        height: PILL_HEIGHT,
    }
}

/// How a shape grows from the bubble (R-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Growth {
    /// The pill and the cards take the bubble's place.
    InPlace,
    /// The sheet opens 8 pt beyond the bubble, leaving it showing.
    Beside,
}

/// The sheet's frame, the corner its grip is drawn in, and where it lies from the bubble.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    pub frame: Rect,
    pub grip: Corner,
    pub side: PanelSide,
}

/// The smallest and largest sheet for a bubble place (R-39).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub min: Size,
    pub max: Size,
}

/// True when a press that moved by (`dx`, `dy`) is a drag, not a click (R-8).
pub fn is_drag(dx: f64, dy: f64) -> bool {
    dx.hypot(dy) > CLICK_SLOP
}

/// Where the bubble goes when let go with its centre at `centre` (R-9, amended for #590: it
/// stays where it was let go). Returns the index of the screen it lands on and its place there.
/// `screens` are usable areas; `None` when empty.
///
/// The screen under the centre takes it, else the nearest screen. The cell stays where it was
/// let go, moved only as far as needed to be `MARGIN` inside that usable area (never pulled to an
/// edge). Its `edge` is the edge of the area nearest the cell's final centre, which sets which way
/// things open from it; ties go to the bottom, then the top, then the left (so the exact centre of
/// a landscape screen goes to the bottom, where the bubble starts). Taken from the final cell, so
/// a place reloaded through this function keeps its edge.
pub fn drop_at(centre: Point, screens: &[Rect]) -> Option<(usize, Place)> {
    let i = screen_under(centre, screens)?;
    let a = screens[i];
    let half = CELL / 2.0;
    // `min` then `max`, never `f64::clamp`: on an area smaller than the cell the low margin wins
    // instead of a panic.
    let origin = Point {
        x: (centre.x - half)
            .min(a.right() - MARGIN - CELL)
            .max(a.x + MARGIN),
        y: (centre.y - half)
            .min(a.bottom() - MARGIN - CELL)
            .max(a.y + MARGIN),
    };
    let c = Point {
        x: origin.x + half,
        y: origin.y + half,
    };
    let (left, right) = (c.x - a.x, a.right() - c.x);
    let (top, bottom) = (c.y - a.y, a.bottom() - c.y);
    let nearest = left.min(right).min(top).min(bottom);
    let edge = if bottom == nearest {
        Edge::Bottom
    } else if top == nearest {
        Edge::Top
    } else if left == nearest {
        Edge::Left
    } else {
        Edge::Right
    };
    Some((i, Place { edge, origin }))
}

/// The screen under `centre`, else the nearest one; `None` with no screen.
fn screen_under(centre: Point, screens: &[Rect]) -> Option<usize> {
    screens.iter().position(|a| a.contains(centre)).or_else(|| {
        (0..screens.len()).min_by(|&a, &b| {
            screens[a]
                .distance_to(centre)
                .total_cmp(&screens[b].distance_to(centre))
        })
    })
}

/// Puts a remembered place back on screen (R-9): on its own screen if that usable area is still
/// there, else at the bottom centre of `screens[main]` (or the first screen if `main` is out of
/// range). Returns the index of the screen with the place, as `drop_at` does, so the place is always
/// used with its own area. `None` when `screens` is empty.
pub fn restore(
    saved: Place,
    saved_area: Rect,
    screens: &[Rect],
    main: usize,
) -> Option<(usize, Place)> {
    if let Some(i) = screens.iter().position(|a| *a == saved_area) {
        return Some((i, saved));
    }
    let i = if main < screens.len() {
        main
    } else if screens.is_empty() {
        return None;
    } else {
        0
    };
    Some((i, Place::bottom_centre(screens[i])))
}

/// One display for [`fit_window`]: where a window may stand (`whole`: the display below the menu
/// bar, Dock included) and where a moved window goes (`usable`: also clear of the Dock).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Display {
    pub whole: Rect,
    pub usable: Rect,
}

/// Puts a remembered window frame wholly on a display (#1061). `main` is the main display's
/// index. A frame inside a display's `whole` is returned unchanged, so a window the user left
/// over the Dock stays there. Otherwise it goes onto the usable area of the display it overlaps
/// most, or of the main display (the first if `main` is out of range) when it overlaps none,
/// moved the least distance and shrunk only where it is larger than that area. `None` when
/// `displays` is empty.
pub fn fit_window(frame: Rect, displays: &[Display], main: usize) -> Option<Rect> {
    if displays.iter().any(|d| d.whole.holds(&frame, 0.0)) {
        return Some(frame);
    }
    let shared = |d: &Display| {
        let a = d.whole;
        let w = (frame.right().min(a.right()) - frame.x.max(a.x)).max(0.0);
        let h = (frame.bottom().min(a.bottom()) - frame.y.max(a.y)).max(0.0);
        w * h
    };
    let a = displays
        .iter()
        .filter(|d| shared(d) > 0.0)
        .max_by(|a, b| shared(a).total_cmp(&shared(b)))
        .or_else(|| displays.get(main))
        .or_else(|| displays.first())?
        .usable;
    let width = frame.width.min(a.width);
    let height = frame.height.min(a.height);
    Some(Rect {
        x: frame.x.min(a.right() - width).max(a.x),
        y: frame.y.min(a.bottom() - height).max(a.y),
        width,
        height,
    })
}

/// Where a `len` long shape starts along an axis: centred on `centre`, slid only as far as needed
/// to stay `MARGIN` inside `lo`..`hi` (R-10). A shape longer than the room starts at the low margin.
fn slide(centre: f64, len: f64, lo: f64, hi: f64) -> f64 {
    (centre - len / 2.0).min(hi - MARGIN - len).max(lo + MARGIN)
}

/// The largest shape that fits when grown from the bubble at `place` in `area`, 12 pt inside on
/// every side (R-10, R-39). Never negative. Public so a card can fit its rows to it (spec 381
/// R-7).
pub fn room(place: Place, area: Rect, growth: Growth) -> Size {
    let cell = place.cell();
    // Where the shape's edge facing the bubble sits across the edge.
    let near = match (growth, place.edge) {
        (Growth::Beside, _) => near_side(place),
        (Growth::InPlace, Edge::Bottom) => cell.bottom(),
        (Growth::InPlace, Edge::Top) => cell.y,
        (Growth::InPlace, Edge::Left) => cell.x,
        (Growth::InPlace, Edge::Right) => cell.right(),
    };
    let room = match place.edge {
        Edge::Bottom => Size {
            width: area.width - 2.0 * MARGIN,
            height: near - (area.y + MARGIN),
        },
        Edge::Top => Size {
            width: area.width - 2.0 * MARGIN,
            height: (area.bottom() - MARGIN) - near,
        },
        Edge::Left => Size {
            width: (area.right() - MARGIN) - near,
            height: area.height - 2.0 * MARGIN,
        },
        Edge::Right => Size {
            width: near - (area.x + MARGIN),
            height: area.height - 2.0 * MARGIN,
        },
    };
    Size {
        width: room.width.max(0.0),
        height: room.height.max(0.0),
    }
}

/// The frame of a `size` shape grown from the bubble at `place` in `area` (R-10). A shape larger
/// than the room there is shrinks to fit it, so it never leaves the usable area or covers the
/// bubble (for the sheet).
pub fn grow_from(place: Place, area: Rect, size: Size, growth: Growth) -> Rect {
    let max = room(place, area, growth);
    let size = Size {
        width: size.width.min(max.width),
        height: size.height.min(max.height),
    };
    let cell = place.cell();
    let cc = cell.centre();
    let gap = match growth {
        Growth::InPlace => -CELL,
        Growth::Beside => GAP,
    };
    let (x, y) = match place.edge {
        Edge::Bottom => (
            slide(cc.x, size.width, area.x, area.right()),
            cell.y - gap - size.height,
        ),
        Edge::Top => (
            slide(cc.x, size.width, area.x, area.right()),
            cell.bottom() + gap,
        ),
        Edge::Left => (
            cell.right() + gap,
            slide(cc.y, size.height, area.y, area.bottom()),
        ),
        Edge::Right => (
            cell.x - gap - size.width,
            slide(cc.y, size.height, area.y, area.bottom()),
        ),
    };
    Rect {
        x,
        y,
        width: size.width,
        height: size.height,
    }
}

/// Where macOS puts its own questions, such as the one about the sound of the system: the middle
/// of the screen, wide and tall enough for the largest.
fn macos_question(area: Rect) -> Rect {
    let (width, height) = (500.0, area.height * 0.6);
    Rect {
        x: area.centre().x - width / 2.0,
        y: area.centre().y - height / 2.0,
        width,
        height,
    }
}

/// Where the red sign of a meeting goes (spec 1293, R-7): above the bubble's `cell`, or below it
/// near the top of `area`, else to its right or its left. Never over the bubble, nor over `taken`
/// (the pill or a card), nor over a question of macOS. With no room beside the bubble it goes to a
/// top corner: it always has a place, all of it on the screen.
pub fn sign_place(cell: Rect, area: Rect, size: Size, taken: &[Rect]) -> Rect {
    let at = |x: f64, y: f64| Rect {
        x,
        y,
        width: size.width,
        height: size.height,
    };
    let across = slide(cell.centre().x, size.width, area.x, area.right());
    let along = slide(cell.centre().y, size.height, area.y, area.bottom());
    let (top, right) = (area.y + MARGIN, area.right() - MARGIN - size.width);
    let places = [
        at(across, cell.y - GAP - size.height),
        at(across, cell.bottom() + GAP),
        at(cell.right() + GAP, along),
        at(cell.x - GAP - size.width, along),
        at(right, top),
        at(area.x + MARGIN, top),
    ];
    let question = macos_question(area);
    let free = |place: &&Rect| {
        let clear = |other: &Rect| !place.overlaps(other);
        area.holds(place, MARGIN) && clear(&cell) && clear(&question) && taken.iter().all(clear)
    };
    *places.iter().find(free).unwrap_or(&places[4])
}

/// Where the quick sheet lies from the bubble (R-10, owner's rule of 4 December 2026): it opens
/// diagonally toward the screen's middle, beside Hyper's head. Sent to the native bubble so Hyper
/// can look at it; the names match the bubble's `HyperPanel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelSide {
    UpLeft,
    Above,
    UpRight,
    DownLeft,
    Below,
    DownRight,
}

impl PanelSide {
    /// The side as one byte across the C interfaces of Hyper and the quick panel: 1 to 6 in the
    /// order of the bubble's `HyperPanel` (0 is "none" there).
    pub fn byte(self) -> u8 {
        match self {
            PanelSide::UpLeft => 1,
            PanelSide::Above => 2,
            PanelSide::UpRight => 3,
            PanelSide::DownLeft => 4,
            PanelSide::Below => 5,
            PanelSide::DownRight => 6,
        }
    }

    /// The side of its byte; `None` for 0 or a byte no side has.
    pub fn from_byte(byte: u8) -> Option<PanelSide> {
        [
            PanelSide::UpLeft,
            PanelSide::Above,
            PanelSide::UpRight,
            PanelSide::DownLeft,
            PanelSide::Below,
            PanelSide::DownRight,
        ]
        .into_iter()
        .find(|s| s.byte() == byte)
    }
}

/// How the sheet sits for one bubble place: which way it lies, the sheet corner that stays at
/// `anchor` (the corner nearest the bubble), the most room it may take, and how it slides to
/// stay inside (only straight above or below, where the sheet leans and slides along the edge
/// once its leaning side meets the margin). A centred sheet (the bottom centre) keeps `anchor.x`
/// as its middle instead of its fixed corner's side, and grows evenly both ways.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Layout {
    side: PanelSide,
    fixed: Corner,
    anchor: Point,
    max: Size,
    slides: bool,
    centred: bool,
}

/// The opposite corner.
fn opposite(c: Corner) -> Corner {
    match c {
        Corner::TopLeft => Corner::BottomRight,
        Corner::TopRight => Corner::BottomLeft,
        Corner::BottomLeft => Corner::TopRight,
        Corner::BottomRight => Corner::TopLeft,
    }
}

/// The sheet's layout for a bubble at `place` in `area` (R-10, R-38, R-39).
///
/// On the bottom or top edge, the outer thirds are the corners: the sheet sits beside the bubble
/// toward the middle, its bottom (or top) lined up with the bubble's, so it lies up-left,
/// up-right, down-left or down-right. In the middle third it goes straight up (or down), 8 pt
/// from the bubble, lined up with the bubble's side on the side with less room, so it leans to
/// the side with more room; at the exact bottom centre (the default place) it is centred above
/// the bubble instead (owner, 5 December 2026), its grip top left. On a side edge it sits
/// beside the bubble toward the middle, rising from the lower half (the middle included) and
/// dropping from the upper half, as tall as the room on that side (a sheet opened already slid
/// would jump back to its corner at the first drag). Always fully inside, never over the bubble.
fn layout(place: Place, area: Rect) -> Layout {
    const EPS: f64 = 1e-6;
    let cell = place.cell();
    let cc = cell.centre();
    let ac = area.centre();
    let (lo_x, hi_x) = (area.x + MARGIN, area.right() - MARGIN);
    let (lo_y, hi_y) = (area.y + MARGIN, area.bottom() - MARGIN);
    let right_half = cc.x >= ac.x - EPS;
    let lower_half = cc.y >= ac.y - EPS;
    let third = area.width / 3.0;
    let corner_left = cc.x < area.x + third - EPS;
    let corner_right = cc.x > area.right() - third + EPS;
    let size = |w: f64, h: f64| Size {
        width: w.max(0.0),
        height: h.max(0.0),
    };
    // Beside the bubble, toward the middle: left of it or right of it, rising or dropping.
    let beside = |left: bool, up: bool| {
        let x = if left {
            cell.x - GAP
        } else {
            cell.right() + GAP
        };
        let y = if up { cell.bottom() } else { cell.y };
        let side = match (left, up) {
            (true, true) => PanelSide::UpLeft,
            (false, true) => PanelSide::UpRight,
            (true, false) => PanelSide::DownLeft,
            (false, false) => PanelSide::DownRight,
        };
        let fixed = match (left, up) {
            (true, true) => Corner::BottomRight,
            (false, true) => Corner::BottomLeft,
            (true, false) => Corner::TopRight,
            (false, false) => Corner::TopLeft,
        };
        let w = if left { x - lo_x } else { hi_x - x };
        let h = if up { y - lo_y } else { hi_y - y };
        Layout {
            side,
            fixed,
            anchor: Point { x, y },
            max: size(w, h),
            slides: false,
            centred: false,
        }
    };
    match place.edge {
        Edge::Bottom | Edge::Top => {
            let up = place.edge == Edge::Bottom;
            if corner_left || corner_right {
                return beside(corner_right, up);
            }
            // Straight up or down, leaning to the side with more room; centred above the
            // bubble at the exact bottom centre, the default place (D-20), only: a bubble higher
            // on the same vertical line (#590) leans like any other.
            let home = Place::bottom_centre(area).origin;
            let centred = up
                && (place.origin.x - home.x).abs() < EPS
                && (place.origin.y - home.y).abs() < EPS;
            let lean_left = right_half;
            let x = if centred {
                cc.x
            } else if lean_left {
                cell.right()
            } else {
                cell.x
            };
            let y = if up {
                cell.y - GAP
            } else {
                cell.bottom() + GAP
            };
            let fixed = match (lean_left, up) {
                (true, true) => Corner::BottomRight,
                (false, true) => Corner::BottomLeft,
                (true, false) => Corner::TopRight,
                (false, false) => Corner::TopLeft,
            };
            let h = if up { y - lo_y } else { hi_y - y };
            Layout {
                side: if up {
                    PanelSide::Above
                } else {
                    PanelSide::Below
                },
                fixed,
                anchor: Point { x, y },
                max: size(hi_x - lo_x, h),
                slides: true,
                centred,
            }
        }
        Edge::Left => beside(false, lower_half),
        Edge::Right => beside(true, lower_half),
    }
}

/// The frame of a `size` sheet in `layout`, inside `area`.
fn frame_in(l: Layout, area: Rect, size: Size) -> Rect {
    let x = match l.fixed {
        _ if l.centred => l.anchor.x - size.width / 2.0,
        Corner::TopLeft | Corner::BottomLeft => l.anchor.x,
        Corner::TopRight | Corner::BottomRight => l.anchor.x - size.width,
    };
    let y = match l.fixed {
        Corner::TopLeft | Corner::TopRight => l.anchor.y,
        Corner::BottomLeft | Corner::BottomRight => l.anchor.y - size.height,
    };
    // Straight above or below, a sheet wider than its leaning side slides along the edge.
    let x = if l.slides {
        x.min(area.right() - MARGIN - size.width)
            .max(area.x + MARGIN)
    } else {
        x
    };
    Rect {
        x,
        y,
        width: size.width,
        height: size.height,
    }
}

/// Where the sheet lies from a bubble at `place` (R-10): what Hyper looks at.
pub fn panel_side(place: Place, area: Rect) -> PanelSide {
    layout(place, area).side
}

/// The corner of the sheet the grip goes in for a bubble at `place` (R-38): the one farthest
/// from the bubble, opposite the corner that stays beside it.
pub fn grip_corner(place: Place, area: Rect) -> Corner {
    opposite(layout(place, area).fixed)
}

/// The edge of a shape grown `Growth::Beside` that faces the bubble (cards and the pill until
/// slice 6b; the sheet has its own layout).
fn near_side(place: Place) -> f64 {
    let cell = place.cell();
    match place.edge {
        Edge::Bottom => cell.y - GAP,
        Edge::Top => cell.bottom() + GAP,
        Edge::Left => cell.right() + GAP,
        Edge::Right => cell.x - GAP,
    }
}

/// The smallest and largest sheet for a bubble at `place` (R-39): at most the room on the
/// sheet's side of the bubble, 12 pt inside. Where even the smallest does not fit, the minimum
/// gives way to the room there is.
pub fn limits(place: Place, area: Rect) -> Limits {
    let max = layout(place, area).max;
    let min = Size {
        width: SHEET_MIN.width.min(max.width),
        height: SHEET_MIN.height.min(max.height),
    };
    Limits { min, max }
}

/// `s` within `lim`; a side that is not a number (a NaN pointer, say) takes the minimum.
fn clamp_size(s: Size, lim: Limits) -> Size {
    let side = |v: f64, lo: f64, hi: f64| if v.is_nan() { lo } else { v.clamp(lo, hi) };
    Size {
        width: side(s.width, lim.min.width, lim.max.width),
        height: side(s.height, lim.min.height, lim.max.height),
    }
}

/// The remembered size fitted into the room beside the bubble, without changing it (R-41). A
/// remembered size that is not a finite number (a damaged settings file) counts as the default;
/// a negative or too-small one gives the minimum.
pub fn fitted(saved: Size, place: Place, area: Rect) -> Size {
    let saved = if saved.width.is_finite() && saved.height.is_finite() {
        saved
    } else {
        SHEET_DEFAULT
    };
    clamp_size(saved, limits(place, area))
}

/// The sheet as it opens for a bubble at `place` with the remembered size `saved` (R-10, R-38,
/// R-41).
pub fn sheet(place: Place, area: Rect, saved: Size) -> Sheet {
    let l = layout(place, area);
    Sheet {
        frame: frame_in(l, area, fitted(saved, place, area)),
        grip: opposite(l.fixed),
        side: l.side,
    }
}

/// Where the grip of a `size` sheet for a bubble at `place` would be if the sheet never slid
/// (#494, slice 3b): the point `resize` measures the size from. At the grip press, the caller
/// takes the pointer's offset from it (`grip_anchor - pointer`) and adds that offset to every
/// pointer it passes to `resize`, so a sheet that opened already slid does not jump at the first
/// move. For a sheet that did not slide it is the grip itself, and the offset is only where in
/// the grip the press landed. `size` is the sheet's opened frame size (the saved size as
/// `fitted` fits it, `sheet(..).frame.size()`), not the saved size itself.
pub fn grip_anchor(place: Place, area: Rect, size: Size) -> Point {
    let l = layout(place, area);
    let f = frame_in(Layout { slides: false, ..l }, area, size);
    match opposite(l.fixed) {
        Corner::TopLeft => Point { x: f.x, y: f.y },
        Corner::TopRight => Point {
            x: f.right(),
            y: f.y,
        },
        Corner::BottomLeft => Point {
            x: f.x,
            y: f.bottom(),
        },
        Corner::BottomRight => Point {
            x: f.right(),
            y: f.bottom(),
        },
    }
}

/// The sheet while its grip is dragged to `pointer` (R-38, R-39). Stateless: for a sheet that
/// opened already slid (a saved size wider than its leaning side), the caller passes the pointer
/// plus its offset from [`grip_anchor`], taken at the press (slice 3b), or the first move would
/// narrow it. The corner beside the bubble
/// stays put and the grip's corner follows the pointer until a limit stops it; straight above
/// or below, a sheet that reaches the margin on its leaning side slides the other way. A centred
/// sheet (the bottom centre) keeps its middle above the bubble and grows evenly both ways.
pub fn resize(place: Place, area: Rect, pointer: Point) -> Sheet {
    let l = layout(place, area);
    let grip = opposite(l.fixed);
    let wanted = Size {
        width: match grip {
            _ if l.centred => 2.0 * (l.anchor.x - pointer.x),
            Corner::TopLeft | Corner::BottomLeft => l.anchor.x - pointer.x,
            Corner::TopRight | Corner::BottomRight => pointer.x - l.anchor.x,
        },
        height: match grip {
            Corner::TopLeft | Corner::TopRight => l.anchor.y - pointer.y,
            Corner::BottomLeft | Corner::BottomRight => pointer.y - l.anchor.y,
        },
    };
    let size = clamp_size(wanted, limits(place, area));
    Sheet {
        frame: frame_in(l, area, size),
        grip,
        side: l.side,
    }
}

/// How long after a hop the panel may not hop back (spec 1049, 5.2), unless its side has no room
/// at all and no other screen is within [`SEAM_REACH`] (#1235).
pub const HOP_HOLD_MS: f64 = 400.0;

/// How near another screen keeps the whole [`HOP_HOLD_MS`] (#1235): where two screens meet, a hand
/// that wavers changes the screen, and so the side with no room, at every crossing. Wider than a
/// Dock and a menu bar between two screens.
const SEAM_REACH: f64 = 2.0 * CELL;

/// How much more room the other side must have than the panel's own before the panel hops there
/// (#1239, D-10), so Hyper moved a few points back and forth never flips it.
pub const HOP_SLACK: f64 = 24.0;

/// The panel's frame and side for one sample of a drag (spec 1049, R-7), and whether it hopped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follow {
    pub frame: Rect,
    pub side: PanelSide,
    pub hopped: bool,
}

/// Spec 1049, R-7 and section 5.2: the panel's frame for one sample of a drag of Hyper, whose cell
/// is `cell` (anywhere, not only at an edge place), with the panel at `frame` on `side` now,
/// `saved` the remembered size, and `since_hop_ms` the time since the last hop (`None` if none).
///
/// The panel belongs to the screen under the middle of Hyper's cell (the nearest with none). Each
/// axis is taken on its own: the panel keeps its side while it fits, and hops to the other side
/// of Hyper only when at its present size it would pass the 12 pt margin on its side (or it is
/// already shrunk there), the other side has room for the remembered size, and [`HOP_HOLD_MS`]
/// have passed since the last hop, or its side has no room at all and no other screen is near
/// (#1235). A side under
/// [`SHEET_MIN`] is too small to use: it leaves that one as soon as the other side has the minimum
/// (D-10, #1239). In both cases the other side must be [`HOP_SLACK`] better.
/// Otherwise it keeps its side and is as large as the room there allows, up to the remembered
/// size (the minimum gives way; `saved` itself never changes), so it shrinks and grows back
/// live. Straight above or below, the axis along the edge keeps the panel's offset from Hyper and
/// slides to stay 12 pt inside. Beside Hyper, the panel lies at the same 8 pt and the same line
/// as [`sheet`] puts it, so with nothing forced the offset never changes (R-19). The result is
/// always fully inside that screen's usable area. `None` with no screen, or when the panel would
/// have no width or height there (nothing moves). Pure: no allocation, no lock.
pub fn follow(
    cell: Rect,
    frame: Rect,
    side: PanelSide,
    saved: Size,
    screens: &[Rect],
    since_hop_ms: Option<f64>,
) -> Option<Follow> {
    let area = screens[screen_under(cell.centre(), screens)?];
    let saved = if saved.width.is_finite() && saved.height.is_finite() {
        saved
    } else {
        SHEET_DEFAULT
    };
    let want = Size {
        width: saved.width.max(SHEET_MIN.width),
        height: saved.height.max(SHEET_MIN.height),
    };
    let may_hop = since_hop_ms.is_none_or(|t| t >= HOP_HOLD_MS);
    let near_another = screens
        .iter()
        .any(|a| *a != area && a.distance_to(cell.centre()) <= SEAM_REACH);
    let hop = MayHop {
        any: may_hop,
        no_room: !near_another,
    };
    let x_axis = Axis {
        lo: area.x + MARGIN,
        hi: area.right() - MARGIN,
        low_end: cell.x - GAP,
        high_start: cell.right() + GAP,
    };
    let (vertical_end, vertical_start) = match side {
        PanelSide::Above | PanelSide::Below => (cell.y - GAP, cell.bottom() + GAP),
        _ => (cell.bottom(), cell.y),
    };
    let y_axis = Axis {
        lo: area.y + MARGIN,
        hi: area.bottom() - MARGIN,
        low_end: vertical_end,
        high_start: vertical_start,
    };
    let up = matches!(
        side,
        PanelSide::UpLeft | PanelSide::Above | PanelSide::UpRight
    );
    let (y, height, up) = y_axis.place(up, frame.height, want.height, SHEET_MIN.height, hop);
    let (x, width, new_side) = match side {
        PanelSide::Above | PanelSide::Below => {
            // Along the edge: the same offset from Hyper, kept 12 pt inside, centred on where it
            // was when its width changes.
            let width = want.width.min(x_axis.hi - x_axis.lo).max(0.0);
            let x = frame.x + (frame.width - width) / 2.0;
            let x = x.min(x_axis.hi - width).max(x_axis.lo);
            let side = if up {
                PanelSide::Above
            } else {
                PanelSide::Below
            };
            (x, width, side)
        }
        _ => {
            let left = matches!(side, PanelSide::UpLeft | PanelSide::DownLeft);
            let (x, width, left) =
                x_axis.place(left, frame.width, want.width, SHEET_MIN.width, hop);
            let side = match (left, up) {
                (true, true) => PanelSide::UpLeft,
                (false, true) => PanelSide::UpRight,
                (true, false) => PanelSide::DownLeft,
                (false, false) => PanelSide::DownRight,
            };
            (x, width, side)
        }
    };
    // Whatever the axes did, the panel ends fully inside the usable area: Hyper's cell may lie
    // partly outside it during a drag.
    let width = width.min(x_axis.hi - x_axis.lo).max(0.0);
    let height = height.min(y_axis.hi - y_axis.lo).max(0.0);
    // No room at all on its side and none to hop to: no frame (a panel of no size is never drawn).
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    Some(Follow {
        frame: Rect {
            x: x.min(x_axis.hi - width).max(x_axis.lo),
            y: y.min(y_axis.hi - height).max(y_axis.lo),
            width,
            height,
        },
        side: new_side,
        hopped: new_side != side,
    })
}

/// Spec 1049, 5.3 (R-38, R-39): the panel's frame while its grip asks for `wanted`, with Hyper's
/// cell at `cell` and the panel at `frame` on `side`. The side never changes (no hop). The size is
/// `wanted` within the minimum and the room on that side of Hyper, 12 pt inside the usable area
/// of the screen under Hyper's middle (the minimum gives way where the room is smaller). The
/// corner beside Hyper stays put: beside it, as [`follow`] lays the panel; straight above or
/// below, the panel's edge on the side it leans to, or its middle when it is centred over Hyper,
/// sliding the other way at the margin. `None` with no screen or no room.
pub fn panel_resize(
    cell: Rect,
    frame: Rect,
    side: PanelSide,
    wanted: Size,
    screens: &[Rect],
) -> Option<Rect> {
    // No hop (no time since one has passed): the side stays, the size is `wanted` within the
    // minimum and the room there, and beside Hyper the corner next to it stays put.
    let f = follow(cell, frame, side, wanted, screens, Some(0.0))?;
    // With no room at all on its side `follow` hops whatever the time (#1235); a resize never does.
    if f.hopped {
        return None;
    }
    if !matches!(side, PanelSide::Above | PanelSide::Below) {
        return Some(f.frame);
    }
    // Straight above or below, `follow` keeps the middle; a resize keeps the edge the panel leans
    // to (`layout`'s fixed corner), or the middle when it is centred over Hyper.
    let area = screens[screen_under(cell.centre(), screens)?];
    let (w, middle, hyper) = (f.frame.width, frame.x + frame.width / 2.0, cell.centre().x);
    let x = if (middle - hyper).abs() < 0.5 {
        hyper - w / 2.0
    } else if middle < hyper {
        frame.right() - w
    } else {
        frame.x
    };
    Some(Rect {
        x: x.min(area.right() - MARGIN - w).max(area.x + MARGIN),
        ..f.frame
    })
}

/// Whether the panel may hop now: from `any` side, or only from one with `no_room` at all, where it
/// would be left off the margin (#1235).
#[derive(Debug, Clone, Copy)]
struct MayHop {
    any: bool,
    no_room: bool,
}

/// One axis of the panel beside Hyper during a drag: the room inside the margins (`lo`..`hi`),
/// where the panel ends on the low side (left or up) and where it starts on the high side.
#[derive(Debug, Clone, Copy)]
struct Axis {
    lo: f64,
    hi: f64,
    low_end: f64,
    high_start: f64,
}

impl Axis {
    fn room(&self, low: bool) -> f64 {
        if low {
            self.low_end - self.lo
        } else {
            self.hi - self.high_start
        }
    }

    /// Where the panel starts on this axis, its length, and whether it lies on the low side: it
    /// hops only when it is forced (at `now`, its length now, it would pass the margin, or it is
    /// already shrunk below `want` because its side has no room for it), the other side has room
    /// for `want`, or for `min` when its own does not (D-10), the other side is better by
    /// [`HOP_SLACK`], and it `may` hop; else it keeps its side at `want` or the room there is.
    fn place(&self, low: bool, now: f64, want: f64, min: f64, may: MayHop) -> (f64, f64, bool) {
        const EPS: f64 = 1e-9;
        let room = self.room(low);
        let passes = now > room + EPS || (now + EPS < want && room + EPS < want);
        let other = self.room(!low);
        let fits = other + EPS >= want || (room + EPS < min && other + EPS >= min);
        let may = may.any || (may.no_room && room <= EPS);
        let low = if passes && may && fits && other + EPS >= room + HOP_SLACK {
            !low
        } else {
            low
        };
        let len = want.min(self.room(low)).max(0.0);
        let start = if low {
            self.low_end - len
        } else {
            self.high_start
        };
        (start, len, low)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AC-4 and AC-18's two usable areas: a 14-inch laptop below the menu bar, and a 1080p
    /// screen with the Dock at the bottom, placed to the laptop's right.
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
    const AREAS: [Rect; 2] = [LAPTOP, DESK];
    /// A screen left of and above the main one, so its origin is negative.
    const UPPER_LEFT: Rect = Rect {
        x: -1920.0,
        y: -300.0,
        width: 1920.0,
        height: 1055.0,
    };
    /// AC-4's loops also run on a negative origin.
    const AC4_AREAS: [Rect; 3] = [LAPTOP, DESK, UPPER_LEFT];

    const PILL: Size = Size {
        width: 120.0,
        height: 32.0,
    };
    const CARDS: [Size; 4] = [
        PILL,
        Size {
            width: 360.0,
            height: 96.0,
        },
        Size {
            width: 420.0,
            height: 240.0,
        },
        Size {
            width: 480.0,
            height: 360.0,
        },
    ];

    fn pt(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    fn size(width: f64, height: f64) -> Size {
        Size { width, height }
    }

    fn drop_on(area: Rect, centre: Point) -> Place {
        drop_at(centre, &[area]).expect("one screen").1
    }

    fn assert_close(a: f64, b: f64, what: &str) {
        assert!((a - b).abs() < 1e-6, "{what}: {a} != {b}");
    }

    /// #590 AC-2: a dropped bubble is 12 pt inside its usable area, and its centre is where it
    /// was let go, clamped into that 12 pt inset on each axis on its own (never pulled to an
    /// edge on the other axis).
    fn assert_kept_inside(area: Rect, centre: Point, place: Place) {
        assert!(
            area.holds(&place.cell(), MARGIN),
            "{place:?} inside {area:?}"
        );
        let half = CELL / 2.0;
        let c = place.cell().centre();
        let x = centre
            .x
            .min(area.right() - MARGIN - half)
            .max(area.x + MARGIN + half);
        let y = centre
            .y
            .min(area.bottom() - MARGIN - half)
            .max(area.y + MARGIN + half);
        assert_close(c.x, x, "x");
        assert_close(c.y, y, "y");
    }

    /// Places on every edge, in every corner, at the centre and mid-screen, for the given area.
    fn places(area: Rect) -> Vec<Place> {
        let (l, r, t, b) = (area.x, area.right(), area.y, area.bottom());
        let c = area.centre();
        [
            pt(c.x, b - 1.0),
            pt(c.x, t + 1.0),
            pt(l + 1.0, c.y),
            pt(r - 1.0, c.y),
            pt(l + 1.0, b - 1.0),
            pt(r - 1.0, b - 1.0),
            pt(l + 1.0, t + 1.0),
            pt(r - 1.0, t + 1.0),
            pt(l + 300.0, b - 5.0),
            pt(r - 5.0, t + 200.0),
            c,
            // Mid-screen, off every edge (#590).
            pt(c.x - 300.0, c.y + 150.0),
            pt(c.x + 250.0, c.y - 120.0),
            pt(c.x + 40.0, c.y + 60.0),
        ]
        .into_iter()
        .map(|p| drop_on(area, p))
        .collect()
    }

    // ---- AC-4: dropping (R-8, R-9 as amended for #590, R-11) ----

    /// AC-4: a press of 4 pt or less is a click; past 4 pt it is a drag (R-8).
    #[test]
    fn a_four_point_press_is_a_click() {
        assert!(!is_drag(0.0, 0.0));
        assert!(!is_drag(4.0, 0.0));
        assert!(!is_drag(0.0, -4.0));
        assert!(!is_drag(2.8, 2.8));
        assert!(is_drag(4.1, 0.0));
        assert!(is_drag(3.0, 3.0));
    }

    /// #590 AC-1: let go anywhere at least 12 pt inside the usable area, mid-screen included,
    /// the bubble stays exactly there, on that screen. At the centre of a landscape screen its
    /// edge is the bottom (top and bottom tie), so things open upward.
    #[test]
    fn a_drop_in_the_middle_stays_exactly_there() {
        for area in AC4_AREAS {
            let c = area.centre();
            assert_eq!(drop_on(area, c).edge, Edge::Bottom, "{area:?}");
            for p in [
                c,
                pt(c.x - 300.0, c.y + 150.0),
                pt(c.x + 250.0, c.y - 200.0),
                pt(area.x + MARGIN + CELL / 2.0, area.y + MARGIN + CELL / 2.0),
            ] {
                let (i, place) = drop_at(p, &[area]).unwrap();
                assert_eq!(i, 0);
                assert_close(place.cell().centre().x, p.x, "x");
                assert_close(place.cell().centre().y, p.y, "y");
            }
        }
    }

    /// #590 AC-2: let go near each edge, the bubble is clamped 12 pt inside and keeps where it
    /// was let go along that edge; it is never snapped onto the edge from farther in.
    #[test]
    fn a_drop_near_an_edge_is_clamped_inside_not_snapped() {
        for area in AC4_AREAS {
            let c = area.centre();
            let cases = [
                (pt(c.x + 40.0, area.bottom() - 20.0), Edge::Bottom),
                (pt(c.x - 40.0, area.y + 20.0), Edge::Top),
                (pt(area.x + 20.0, c.y + 30.0), Edge::Left),
                (pt(area.right() - 20.0, c.y - 30.0), Edge::Right),
            ];
            for (p, edge) in cases {
                let place = drop_on(area, p);
                assert_eq!(place.edge, edge, "{p:?} on {area:?}");
                assert_kept_inside(area, p, place);
            }
            // 150 pt in from the bottom it stays 150 pt in: no pull to the edge.
            let p = pt(c.x + 40.0, area.bottom() - 150.0);
            let place = drop_on(area, p);
            assert_eq!(place.edge, Edge::Bottom);
            assert_close(place.cell().centre().y, p.y, "not pulled");
        }
    }

    /// #590 AC-2: let go in a corner or partly off-screen, the bubble is clamped into the corner
    /// 12 pt in on both sides; its edge comes from the final cell (a corner cell is as far from
    /// both edges, so the tie goes to the bottom or the top).
    #[test]
    fn a_drop_in_a_corner_or_partly_off_screen_is_clamped_inside() {
        for area in AC4_AREAS {
            let (l, r, t, b) = (area.x, area.right(), area.y, area.bottom());
            let cases = [
                (pt(l + 3.0, b - 9.0), Edge::Bottom),
                (pt(r - 3.0, b - 9.0), Edge::Bottom),
                (pt(l + 9.0, t + 3.0), Edge::Top),
                (pt(r - 3.0, t + 9.0), Edge::Top),
                // Partly off-screen: the centre is still on this screen.
                (pt(l + 10.0, (t + b) / 2.0 + 40.0), Edge::Left),
                (pt((l + r) / 2.0 - 70.0, b - 2.0), Edge::Bottom),
            ];
            for (p, edge) in cases {
                let place = drop_on(area, p);
                assert_eq!(place.edge, edge, "{p:?} on {area:?}");
                assert_kept_inside(area, p, place);
            }
        }
        // On the laptop (0, 25, 1512 × 913): the bottom-left corner is 12 pt in from the left
        // and from the bottom (938 - 12 - 96 = 830); half off the left edge at mid-height it is
        // 12 pt in, its height where it was let go (521.5 - 48 = 473.5).
        assert_eq!(drop_on(LAPTOP, pt(3.0, 929.0)).origin, pt(12.0, 830.0));
        assert_eq!(drop_on(LAPTOP, pt(10.0, 521.5)).origin, pt(12.0, 473.5));
    }

    /// #590 AC-3, review finding C1: the edge comes from the final cell, so a dropped place fed
    /// back in (as a saved place is on reload) is the same place with the same edge.
    #[test]
    fn a_dropped_place_dropped_again_is_the_same_place_and_edge() {
        for area in AC4_AREAS {
            let (l, r, t, b) = (area.x, area.right(), area.y, area.bottom());
            let c = area.centre();
            for p in [
                pt(l + 5.0, b - 13.0),
                pt(l + 5.0, b - 30.0),
                pt(r - 2.0, t + 7.0),
                pt(c.x, b - 1.0),
                c,
                pt(c.x - 400.0, c.y + 100.0),
                pt(-9000.0, 9000.0),
            ] {
                let place = drop_on(area, p);
                assert_eq!(drop_on(area, place.cell().centre()), place, "{p:?}");
            }
        }
    }

    /// #590 AC-5: from a bubble let go mid-screen the sheet still opens beside it toward the
    /// screen's middle (#487): from the lower left up and right, from the upper middle straight
    /// down, from the left at mid-height up and right, from the upper right down and left; and
    /// the pill and cards open beside it away from its nearest edge, inside, never over it.
    #[test]
    fn a_mid_screen_bubble_opens_things_toward_the_middle() {
        let c = LAPTOP.centre();
        let cases = [
            (
                pt(c.x - 300.0, c.y + 150.0),
                Edge::Bottom,
                PanelSide::UpRight,
            ),
            (pt(c.x + 250.0, c.y - 120.0), Edge::Top, PanelSide::Below),
            (pt(c.x - 500.0, c.y), Edge::Left, PanelSide::UpRight),
            (
                pt(c.x + 500.0, c.y - 100.0),
                Edge::Right,
                PanelSide::DownLeft,
            ),
        ];
        for (p, edge, side) in cases {
            let place = drop_on(LAPTOP, p);
            assert_close(place.cell().centre().x, p.x, "stays");
            assert_eq!(place.edge, edge, "{p:?}");
            let cell = place.cell();
            let s = sheet(place, LAPTOP, SHEET_DEFAULT);
            assert_eq!(s.side, side, "{p:?}");
            assert!(LAPTOP.holds(&s.frame, MARGIN - 1e-9), "{s:?}");
            assert!(!s.frame.overlaps(&cell), "{s:?}");
            assert_close(gap_between(s.frame, cell), GAP, "gap");
            for size in CARDS {
                let f = grow_from(place, LAPTOP, size, Growth::Beside);
                assert!(LAPTOP.holds(&f, MARGIN - 1e-9), "{f:?}");
                assert!(!f.overlaps(&cell), "{f:?}");
            }
        }
    }

    /// #590 review: the sheet is centred above the bubble only at the default place, the bottom
    /// centre (D-20); a bubble higher on the same vertical centre line, the dead centre included,
    /// gets the Above rule and leans left (the right half takes the centre line), its right side
    /// lined up with the bubble's.
    #[test]
    fn only_the_bottom_centre_centres_the_sheet() {
        for area in AC4_AREAS {
            let c = area.centre();
            let home = Place::bottom_centre(area);
            let s = sheet(home, area, SHEET_DEFAULT);
            assert_close(
                s.frame.centre().x,
                home.cell().centre().x,
                "centred at home",
            );
            for y in [c.y, c.y + 150.0, area.bottom() - 200.0] {
                let place = drop_on(area, pt(c.x, y));
                assert_eq!(place.edge, Edge::Bottom, "{y}");
                let s = sheet(place, area, SHEET_DEFAULT);
                assert_eq!((s.side, s.grip), (PanelSide::Above, Corner::TopLeft), "{y}");
                assert_close(s.frame.right(), place.cell().right(), "leans left");
            }
        }
        // The dead centre of the laptop: half its height less the bubble's half, the gap and
        // the margin (456.5 - 48 - 8 - 12), under the 400 pt minimum (Owner to confirm).
        let s = sheet(drop_on(LAPTOP, LAPTOP.centre()), LAPTOP, SHEET_DEFAULT);
        assert_eq!(s.frame.size(), size(420.0, 388.5));
    }

    /// #590 AC-2: a usable area smaller than the cell never panics; the cell sits at its
    /// top-left margin.
    #[test]
    fn an_area_smaller_than_the_cell_gives_its_top_left_margin() {
        let tiny = Rect {
            x: 10.0,
            y: 20.0,
            width: 80.0,
            height: 60.0,
        };
        let place = drop_on(tiny, pt(400.0, 400.0));
        assert_eq!(place.origin, pt(10.0 + MARGIN, 20.0 + MARGIN));
    }

    /// AC-4: let go across two screens of different heights, the screen under the bubble's
    /// centre takes it, clamped inside that screen.
    #[test]
    fn between_two_screens_the_screen_under_the_centre_wins() {
        let left_of_line = pt(LAPTOP.right() - 2.0, 400.0);
        let (i, place) = drop_at(left_of_line, &AREAS).unwrap();
        assert_eq!((i, place.edge), (0, Edge::Right));
        assert_kept_inside(LAPTOP, left_of_line, place);

        let on_line = pt(DESK.x, 400.0);
        let (i, place) = drop_at(on_line, &AREAS).unwrap();
        assert_eq!((i, place.edge), (1, Edge::Left));
        assert_kept_inside(DESK, on_line, place);

        // Low on the taller screen, beside the shorter one's bottom.
        let low = pt(DESK.x + 30.0, 1000.0);
        let (i, place) = drop_at(low, &AREAS).unwrap();
        assert_eq!(i, 1);
        assert_kept_inside(DESK, low, place);
    }

    /// AC-4: let go off every screen, the nearest screen takes the bubble, clamped inside it.
    #[test]
    fn off_every_screen_the_nearest_screen_takes_it() {
        // Below the desk screen (which ends at y 1050) and right of the laptop.
        let p = pt(2000.0, 1070.0);
        let (i, place) = drop_at(p, &AREAS).unwrap();
        assert_eq!((i, place.edge), (1, Edge::Bottom));
        assert_kept_inside(DESK, p, place);
        assert_close(place.cell().centre().x, 2000.0, "along");

        // Far left of the laptop.
        let p = pt(-300.0, 500.0);
        let (i, place) = drop_at(p, &AREAS).unwrap();
        assert_eq!((i, place.edge), (0, Edge::Left));
        assert_kept_inside(LAPTOP, p, place);

        // Above the laptop's top-left corner: clamped into the corner, then the tie rule.
        let p = pt(-50.0, -50.0);
        let (i, place) = drop_at(p, &AREAS).unwrap();
        assert_eq!((i, place.edge), (0, Edge::Top));
        assert_kept_inside(LAPTOP, p, place);

        assert_eq!(drop_at(pt(0.0, 0.0), &[]), None);
    }

    /// AC-4: a saved place comes back on its screen; with that screen gone it falls back to the
    /// main screen's bottom centre (R-9, R-11).
    #[test]
    fn a_saved_place_for_a_missing_screen_falls_back_to_the_bottom_centre() {
        let saved = drop_on(DESK, pt(DESK.right() - 5.0, 300.0));
        assert_eq!(restore(saved, DESK, &AREAS, 0), Some((1, saved)));
        assert_eq!(
            restore(saved, DESK, &[LAPTOP], 0),
            Some((0, Place::bottom_centre(LAPTOP)))
        );
        // A main index out of range falls back to the first screen.
        assert_eq!(
            restore(saved, DESK, &[LAPTOP], 3),
            Some((0, Place::bottom_centre(LAPTOP)))
        );
        // The same screen at another size is another arrangement.
        let resized = Rect {
            height: 1080.0,
            ..DESK
        };
        assert_eq!(
            restore(saved, DESK, &[LAPTOP, resized], 0),
            Some((0, Place::bottom_centre(LAPTOP)))
        );
        assert_eq!(restore(saved, DESK, &[], 0), None);
    }

    // ---- AC-4: growing from the bubble (R-10) ----

    /// AC-4: the pill and every card take the bubble's place and grow away from its edge,
    /// centred on it and slid only to stay 12 pt inside the usable area.
    #[test]
    fn the_pill_and_cards_grow_away_from_the_edge_and_stay_inside() {
        for area in AC4_AREAS {
            for place in places(area) {
                let cell = place.cell();
                let cc = cell.centre();
                for s in CARDS {
                    let f = grow_from(place, area, s, Growth::InPlace);
                    assert_eq!(f.size(), s);
                    assert!(area.holds(&f, MARGIN), "{f:?} in {area:?} for {place:?}");
                    match place.edge {
                        Edge::Bottom => assert_close(f.bottom(), cell.bottom(), "bottom"),
                        Edge::Top => assert_close(f.y, cell.y, "top"),
                        Edge::Left => assert_close(f.x, cell.x, "left"),
                        Edge::Right => assert_close(f.right(), cell.right(), "right"),
                    }
                    // Centred on the bubble unless that would leave the margin.
                    let (centre, along, lo, hi, len) = match place.edge {
                        Edge::Bottom | Edge::Top => {
                            (cc.x, f.centre().x, area.x, area.right(), s.width)
                        }
                        Edge::Left | Edge::Right => {
                            (cc.y, f.centre().y, area.y, area.bottom(), s.height)
                        }
                    };
                    let fits_centred =
                        centre - len / 2.0 >= lo + MARGIN && centre + len / 2.0 <= hi - MARGIN;
                    if fits_centred {
                        assert_close(along, centre, "centred");
                    }
                }
            }
        }
    }

    /// The gap between two frames that do not overlap: along the axis they are apart on.
    fn gap_between(a: Rect, b: Rect) -> f64 {
        (a.x - b.right())
            .max(b.x - a.right())
            .max(a.y - b.bottom())
            .max(b.y - a.bottom())
    }

    /// AC-4, AC-18 (owner's rule, 4 December 2026): on every place of both usable areas the sheet
    /// opens at its default size, fully inside, never over the bubble and 8 pt from it, on the
    /// side `panel_side` names.
    #[test]
    fn the_sheet_opens_eight_points_from_the_bubble_toward_the_middle() {
        for area in AC4_AREAS {
            for place in places(area) {
                let cell = place.cell();
                let s = sheet(place, area, SHEET_DEFAULT);
                let f = s.frame;
                // The default size, fitted to the room on the sheet's side (R-41): the whole default
                // except beside a bubble near the middle of a short screen's side edge.
                assert_eq!(
                    f.size(),
                    fitted(SHEET_DEFAULT, place, area),
                    "{place:?} on {area:?}"
                );
                // On the bottom or top edge itself the whole default fits; a bubble mid-screen
                // (#590) has only the room on its side.
                let touches = match place.edge {
                    Edge::Bottom => (cell.bottom() - (area.bottom() - MARGIN)).abs() < 1e-6,
                    Edge::Top => (cell.y - (area.y + MARGIN)).abs() < 1e-6,
                    Edge::Left | Edge::Right => false,
                };
                if touches {
                    assert_eq!(f.size(), SHEET_DEFAULT, "{place:?} on {area:?}");
                }
                assert!(area.holds(&f, MARGIN - 1e-9), "{f:?} in {area:?}");
                assert!(!f.overlaps(&cell), "{f:?} over {cell:?}");
                assert_close(gap_between(f, cell), GAP, "gap");
                assert_eq!(s.side, panel_side(place, area));
                let (fc, cc) = (f.centre(), cell.centre());
                match s.side {
                    PanelSide::UpLeft => assert!(f.right() <= cell.x && fc.y < cc.y),
                    PanelSide::UpRight => assert!(f.x >= cell.right() && fc.y < cc.y),
                    PanelSide::DownLeft => assert!(f.right() <= cell.x && fc.y > cc.y),
                    PanelSide::DownRight => assert!(f.x >= cell.right() && fc.y > cc.y),
                    PanelSide::Above => assert!(f.bottom() <= cell.y),
                    PanelSide::Below => assert!(f.y >= cell.bottom()),
                }
            }
        }
    }

    /// AC-18, the owner's rule: bottom right → up and left; bottom left → up and right; top right
    /// → down and left; top left → down and right; the middle of an edge → up (or down); a side
    /// edge → toward the middle, up from its lower half and down from its upper half. Each with
    /// the grip in the corner farthest from the bubble.
    #[test]
    fn the_sheet_lies_diagonally_toward_the_middle() {
        for area in AREAS {
            let c = area.centre();
            let (l, r, t, b) = (area.x, area.right(), area.y, area.bottom());
            let third = area.width / 3.0;
            let cases = [
                (pt(r - 1.0, b - 1.0), PanelSide::UpLeft, Corner::TopLeft),
                (pt(l + 1.0, b - 1.0), PanelSide::UpRight, Corner::TopRight),
                (
                    pt(r - 1.0, t + 1.0),
                    PanelSide::DownLeft,
                    Corner::BottomLeft,
                ),
                (
                    pt(l + 1.0, t + 1.0),
                    PanelSide::DownRight,
                    Corner::BottomRight,
                ),
                (
                    pt(r - third + 40.0, b - 1.0),
                    PanelSide::UpLeft,
                    Corner::TopLeft,
                ),
                (
                    pt(l + third - 40.0, b - 1.0),
                    PanelSide::UpRight,
                    Corner::TopRight,
                ),
                (pt(c.x, b - 1.0), PanelSide::Above, Corner::TopLeft),
                (pt(c.x + 100.0, b - 1.0), PanelSide::Above, Corner::TopLeft),
                (pt(c.x - 100.0, b - 1.0), PanelSide::Above, Corner::TopRight),
                (pt(c.x, t + 1.0), PanelSide::Below, Corner::BottomLeft),
                (
                    pt(c.x - 100.0, t + 1.0),
                    PanelSide::Below,
                    Corner::BottomRight,
                ),
                (pt(l + 1.0, c.y), PanelSide::UpRight, Corner::TopRight),
                (
                    pt(l + 1.0, c.y - 100.0),
                    PanelSide::DownRight,
                    Corner::BottomRight,
                ),
                (pt(r - 1.0, c.y + 100.0), PanelSide::UpLeft, Corner::TopLeft),
                (
                    pt(r - 1.0, c.y - 100.0),
                    PanelSide::DownLeft,
                    Corner::BottomLeft,
                ),
            ];
            for (p, side, grip) in cases {
                let place = drop_on(area, p);
                let s = sheet(place, area, SHEET_DEFAULT);
                assert_eq!(
                    (s.side, s.grip),
                    (side, grip),
                    "{p:?} -> {place:?} on {area:?}"
                );
                assert_eq!(panel_side(place, area), side);
                assert_eq!(grip_corner(place, area), grip);
            }
        }
    }

    /// AC-4, AC-18 (owner, 5 December 2026, "Straight up"): from the default place the sheet goes
    /// straight up, centred above the bubble; from the bottom-right corner it sits up and left,
    /// beside the bubble, the bottoms lined up.
    #[test]
    fn the_sheet_from_the_bottom_centre_and_the_bottom_right_corner() {
        for area in AC4_AREAS {
            let place = Place::bottom_centre(area);
            let s = sheet(place, area, SHEET_DEFAULT);
            assert_eq!(s.side, PanelSide::Above);
            assert_close(s.frame.centre().x, place.cell().centre().x, "centred");
            assert_close(s.frame.bottom(), place.cell().y - GAP, "8 pt above");
            // A card beside the bubble there is centred above it too (R-48).
            let card = grow_from(place, area, size(360.0, 96.0), Growth::Beside);
            assert_close(card.centre().x, place.cell().centre().x, "card centred");
            assert_close(card.bottom(), place.cell().y - GAP, "card 8 pt above");
        }
        let place = Place::bottom_centre(LAPTOP);
        let s = sheet(place, LAPTOP, SHEET_DEFAULT).frame;
        // Cell at x 708 (centre 756), y 938 - 12 - CELL; sheet bottom 8 pt above it.
        assert_eq!(
            s,
            Rect {
                x: 756.0 - 210.0,
                y: 938.0 - MARGIN - CELL - GAP - 520.0,
                width: 420.0,
                height: 520.0
            }
        );
        let corner = drop_on(LAPTOP, pt(LAPTOP.right() - 1.0, LAPTOP.bottom() - 1.0));
        let s = sheet(corner, LAPTOP, SHEET_DEFAULT).frame;
        // Cell at x 1404, bottom 926: the sheet's right side 8 pt left of it, bottoms level.
        assert_eq!(
            s,
            Rect {
                x: 1404.0 - GAP - 420.0,
                y: 926.0 - 520.0,
                width: 420.0,
                height: 520.0
            }
        );
    }

    // ---- AC-18: the grip corner (R-38) ----

    /// AC-18: the grip is in the far corner toward the larger part of the screen.
    #[test]
    fn the_grip_goes_in_the_far_corner() {
        for area in AREAS {
            let c = area.centre();
            let (l, r, t, b) = (area.x, area.right(), area.y, area.bottom());
            // Corner points tie with the side, so they open from the bottom or top edge; a cell
            // clamped into a corner ties too (#590), whichever side it was let go nearer.
            let cases = [
                (pt(c.x, b - 1.0), Edge::Bottom, Corner::TopLeft), // bottom centre
                (pt(r - 1.0, b - 1.0), Edge::Bottom, Corner::TopLeft), // bottom-right corner
                (pt(l + 1.0, b - 1.0), Edge::Bottom, Corner::TopRight), // bottom-left corner
                (pt(c.x, t + 1.0), Edge::Top, Corner::BottomLeft), // top centre
                (pt(r - 1.0, t + 1.0), Edge::Top, Corner::BottomLeft), // top-right corner
                (pt(l + 1.0, t + 1.0), Edge::Top, Corner::BottomRight), // top-left corner
                (pt(l + 3.0, b - 9.0), Edge::Bottom, Corner::TopRight), // left, in the corner
                (pt(l + 1.0, c.y), Edge::Left, Corner::TopRight),  // left edge, middle
                (pt(l + 1.0, c.y + 100.0), Edge::Left, Corner::TopRight), // left edge, below
                (pt(l + 1.0, c.y - 100.0), Edge::Left, Corner::BottomRight), // left edge, above
                (pt(l + 3.0, t + 9.0), Edge::Top, Corner::BottomRight), // left, in the corner
                (pt(r - 3.0, b - 9.0), Edge::Bottom, Corner::TopLeft), // right, in the corner
                (pt(r - 1.0, c.y), Edge::Right, Corner::TopLeft),  // right edge, middle
                (pt(r - 1.0, c.y + 100.0), Edge::Right, Corner::TopLeft), // right edge, below
                (pt(r - 1.0, c.y - 100.0), Edge::Right, Corner::BottomLeft), // right edge, above
                (pt(r - 3.0, t + 9.0), Edge::Top, Corner::BottomLeft), // right, in the corner
            ];
            for (p, edge, corner) in cases {
                let place = drop_on(area, p);
                assert_eq!(place.edge, edge, "{p:?} on {area:?}");
                assert_eq!(grip_corner(place, area), corner, "{p:?} -> {place:?}");
                assert_eq!(sheet(place, area, SHEET_DEFAULT).grip, corner);
            }
        }
    }

    // ---- AC-18: resizing (R-38, R-39) ----

    /// The grip's point on a frame.
    fn grip_point(s: Sheet) -> Point {
        let f = s.frame;
        match s.grip {
            Corner::TopLeft => pt(f.x, f.y),
            Corner::TopRight => pt(f.right(), f.y),
            Corner::BottomLeft => pt(f.x, f.bottom()),
            Corner::BottomRight => pt(f.right(), f.bottom()),
        }
    }

    /// The sheet's corner opposite the grip.
    fn fixed_point(s: Sheet) -> Point {
        let f = s.frame;
        match s.grip {
            Corner::BottomRight => pt(f.x, f.y),
            Corner::BottomLeft => pt(f.right(), f.y),
            Corner::TopRight => pt(f.x, f.bottom()),
            Corner::TopLeft => pt(f.right(), f.bottom()),
        }
    }

    /// AC-18: during a drag the corner beside the bubble stays put and the grip stays under the
    /// pointer, wherever the bubble is; at the bottom centre the sheet's middle and its bottom stay
    /// put instead, so it stays centred above the bubble (owner, 5 December 2026).
    #[test]
    fn a_grip_drag_keeps_the_corner_beside_the_bubble() {
        for area in AC4_AREAS {
            for place in places(area) {
                let open = sheet(place, area, SHEET_DEFAULT);
                let g = grip_point(open);
                let away = |v: f64, c: f64| (v - c).signum();
                let cc = place.cell().centre();
                // Centred above the bubble only at the bottom centre (D-20).
                let centred = place == Place::bottom_centre(area);
                for (dx, dy) in [(-30.0, -40.0), (-20.0, -60.0), (-50.0, -10.0)] {
                    // A centred sheet narrows by twice the move, so it widens here instead of
                    // stopping at the minimum.
                    let dx = if centred { -dx } else { dx };
                    let p = pt(g.x + dx * away(g.x, cc.x), g.y + dy * away(g.y, cc.y));
                    let s = resize(place, area, p);
                    assert_eq!(s.grip, open.grip);
                    assert_eq!(s.side, open.side);
                    let (a, b) = (fixed_point(s), fixed_point(open));
                    if centred {
                        assert_close(s.frame.centre().x, cc.x, "centred");
                    } else {
                        assert_close(a.x, b.x, "fixed x");
                    }
                    assert_close(a.y, b.y, "fixed y");
                    let gp = grip_point(s);
                    assert_close(gp.x, p.x, "grip x");
                    // A sheet that opened as short as the room allows (the dead centre of a
                    // short screen, #590, where the minimum gives way to the room) cannot get
                    // shorter: the grip stops at the minimum.
                    let min = limits(place, area).min.height;
                    if open.frame.height - dy.abs() >= min - 1e-9 {
                        assert_close(gp.y, p.y, "grip y");
                    } else {
                        assert_close(s.frame.height, min, "at the minimum");
                    }
                }
            }
        }
    }

    /// AC-18 (D-20): at the bottom centre a grip drag inward narrows the sheet by twice the move,
    /// still centred with the grip under the pointer, and a pointer past the middle gives the
    /// minimum rather than a mirrored sheet (review of PR 532).
    #[test]
    fn a_centred_sheet_narrows_evenly_and_stops_at_the_minimum() {
        for area in AC4_AREAS {
            let place = Place::bottom_centre(area);
            let cc = place.cell().centre();
            let open = sheet(place, area, SHEET_DEFAULT);
            let g = grip_point(open);
            let s = resize(place, area, pt(g.x + 30.0, g.y));
            assert_close(
                s.frame.width,
                SHEET_DEFAULT.width - 60.0,
                "narrowed twice the move",
            );
            assert_close(s.frame.centre().x, cc.x, "centred");
            assert_close(grip_point(s).x, g.x + 30.0, "grip under the pointer");
            for x in [cc.x, cc.x + 100.0, cc.x + 500.0] {
                let s = resize(place, area, pt(x, g.y));
                assert_eq!(s.frame.width, SHEET_MIN.width, "pointer at {x} on {area:?}");
                assert_close(s.frame.centre().x, cc.x, "centred at the minimum");
            }
        }
    }

    /// AC-18: straight above the bubble, a sheet wider than its leaning side stops at the margin
    /// and slides along the edge; beside a bubble on a side edge it never slides, and is as tall
    /// as the room on its side. Never over the bubble.
    #[test]
    fn a_sheet_longer_than_its_side_slides_along_the_edge() {
        let area = LAPTOP;
        // In the middle third, right of centre: leaning left, grip top-left.
        let place = drop_on(area, pt(area.centre().x + 150.0, area.bottom() - 2.0));
        assert_eq!(panel_side(place, area), PanelSide::Above);
        let s = resize(place, area, pt(-500.0, 300.0));
        assert_close(s.frame.x, area.x + MARGIN, "left side at the margin");
        assert_close(s.frame.bottom(), place.cell().y - GAP, "near edge");
        assert_close(s.frame.y, 300.0, "grip height under the pointer");
        assert!(!s.frame.overlaps(&place.cell()));
        // Right edge, low: up and left, as tall as the room above the bubble's bottom, no more.
        let place = drop_on(area, pt(area.right() - 1.0, area.bottom() - 120.0));
        assert_eq!(panel_side(place, area), PanelSide::UpLeft);
        let s = sheet(place, area, size(500.0, 880.0));
        assert_eq!(
            s.frame.size(),
            size(500.0, place.cell().bottom() - area.y - MARGIN)
        );
        assert_close(s.frame.y, area.y + MARGIN, "top at the margin");
        assert_close(s.frame.bottom(), place.cell().bottom(), "bottoms level");
        assert_close(s.frame.right(), place.cell().x - GAP, "beside the bubble");
        assert!(area.holds(&s.frame, MARGIN - 1e-9));
    }

    /// AC-18: the size stops at 360 by 400 and at R-39's largest; the sheet never covers the
    /// bubble or leaves the usable area.
    #[test]
    fn the_size_stops_at_the_limits() {
        for area in AREAS {
            for place in places(area) {
                let lim = limits(place, area);
                let open = sheet(place, area, SHEET_DEFAULT);
                let g = grip_point(open);
                // Into the bubble: the minimum (which gives way to the room, R-39, as at the
                // dead centre of a short screen, #590).
                let small = resize(place, area, place.cell().centre());
                assert_eq!(small.frame.size(), lim.min, "{place:?}");
                // Far off screen beyond the grip: the maximum.
                let far = pt(
                    g.x + 10_000.0 * (g.x - place.cell().centre().x).signum(),
                    g.y + 10_000.0 * (g.y - place.cell().centre().y).signum(),
                );
                let big = resize(place, area, far);
                assert_eq!(big.frame.size(), lim.max, "{place:?}");
                for s in [small, big, open] {
                    assert!(area.holds(&s.frame, MARGIN), "{s:?}");
                    assert!(!s.frame.overlaps(&place.cell()), "{s:?}");
                }
            }
        }
    }

    /// AC-18: R-39's largest is the usable area 12 pt in, less the bubble and the gap.
    #[test]
    fn the_largest_sheet_is_the_room_beside_the_bubble() {
        let place = Place::bottom_centre(LAPTOP);
        assert_eq!(
            limits(place, LAPTOP),
            Limits {
                min: SHEET_MIN,
                max: size(1488.0, 913.0 - 12.0 - CELL - 8.0 - 12.0),
            }
        );
        // On the right edge above the middle the sheet drops from the bubble's top: the room
        // below it, 12 pt from the bottom.
        let right = drop_on(LAPTOP, pt(LAPTOP.right() - 1.0, 400.0));
        assert_eq!(
            limits(right, LAPTOP).max,
            size(
                1512.0 - 12.0 - CELL - 8.0 - 12.0,
                938.0 - 12.0 - (400.0 - CELL / 2.0)
            )
        );
    }

    /// AC-18: on a 420 pt-tall usable area with the bubble on the bottom edge, the sheet takes
    /// all the room above the bubble: the minimum gives way, never the bubble or the edge.
    #[test]
    fn a_short_screen_gives_the_sheet_all_the_room_above_the_bubble() {
        let short = Rect {
            x: 0.0,
            y: 25.0,
            width: 1512.0,
            height: 420.0,
        };
        let place = Place::bottom_centre(short);
        let room = 420.0 - 12.0 - CELL - 8.0 - 12.0;
        let s = sheet(place, short, SHEET_DEFAULT);
        assert_eq!(s.frame.size(), size(420.0, room));
        assert_close(s.frame.y, short.y + MARGIN, "top");
        assert!(!s.frame.overlaps(&place.cell()));
        // Even dragged to the smallest, the height cannot go past the room.
        let small = resize(place, short, place.cell().centre());
        assert_eq!(small.frame.size(), size(360.0, room));
    }

    /// Reviews of PR 487: the thirds' boundaries belong to the middle; a point past them is a
    /// corner.
    #[test]
    fn the_thirds_boundaries_belong_to_the_middle() {
        for area in AREAS {
            let b = area.bottom() - 1.0;
            let third = area.width / 3.0;
            let side_at = |x: f64| panel_side(drop_on(area, pt(x, b)), area);
            assert_eq!(side_at(area.x + third), PanelSide::Above);
            assert_eq!(side_at(area.x + third - 1.0), PanelSide::UpRight);
            assert_eq!(side_at(area.right() - third), PanelSide::Above);
            assert_eq!(side_at(area.right() - third + 1.0), PanelSide::UpLeft);
        }
    }

    /// Reviews of PR 487: straight above, a sheet wider than its leaning side slides past the
    /// bubble's side and stops at the margin, never over the bubble; a right-leaning sheet dragged
    /// out and back keeps its corner beside the bubble and reopens at the frame let go.
    #[test]
    fn a_middle_sheet_slides_past_the_bubble_and_reopens_where_left() {
        let area = LAPTOP;
        let place = drop_on(area, pt(area.centre().x + 150.0, area.bottom() - 2.0));
        let cell = place.cell();
        let lo = area.x + MARGIN;
        // Wider than the room left of the bubble's right side by 100 pt.
        let s = resize(place, area, pt(lo - 100.0, 300.0));
        assert_close(s.frame.x, lo, "at the margin");
        assert_close(
            s.frame.right(),
            cell.right() + 100.0,
            "slid past the bubble's side",
        );
        assert!(!s.frame.overlaps(&cell));
        assert_eq!(sheet(place, area, s.frame.size()), s);

        // Left of centre: leaning right, grip top-right, corner bottom-left beside the bubble.
        let place = drop_on(area, pt(area.centre().x - 100.0, area.bottom() - 2.0));
        let open = sheet(place, area, SHEET_DEFAULT);
        assert_eq!((open.side, open.grip), (PanelSide::Above, Corner::TopRight));
        let g = grip_point(open);
        for (dx, dy) in [(60.0, -40.0), (-30.0, 50.0), (200.0, -100.0)] {
            let s = resize(place, area, pt(g.x + dx, g.y + dy));
            let (a, b) = (fixed_point(s), fixed_point(open));
            assert_close(a.x, b.x, "fixed x");
            assert_close(a.y, b.y, "fixed y");
            assert_close(grip_point(s).x, g.x + dx, "grip x");
            assert_close(grip_point(s).y, g.y + dy, "grip y");
            assert_eq!(sheet(place, area, s.frame.size()), s, "reopens where left");
        }
    }

    /// #494 (slice 3b): a sheet that opened already slid (a saved 1600 × 900 beside a bubble right
    /// of the bottom centre of the 1512 pt laptop, wider than its leaning side) does not jump at
    /// the first grip move. The press takes the pointer's offset from the unslid grip
    /// (`grip_anchor`); a 1 pt move then changes the frame by 1 pt, and it reopens at that frame.
    #[test]
    fn a_sheet_opened_slid_moves_one_point_for_a_one_point_grip_move() {
        let area = LAPTOP;
        let place = drop_on(area, pt(area.centre().x + 150.0, area.bottom() - 2.0));
        let open = sheet(place, area, size(1600.0, 900.0));
        assert_eq!(open.grip, Corner::TopLeft);
        let press = grip_point(open);
        assert_close(press.x, area.x + MARGIN, "opened slid to the margin");
        let anchor = grip_anchor(place, area, open.frame.size());
        assert!(
            anchor.x < press.x,
            "the unslid grip is off screen: {anchor:?}"
        );
        let offset = pt(anchor.x - press.x, anchor.y - press.y);
        let at = |p: Point| resize(place, area, pt(p.x + offset.x, p.y + offset.y));

        // Pressed and not moved: the same frame.
        assert_eq!(at(press).frame, open.frame);
        // 1 pt in and 1 pt down: the sheet is 1 pt narrower and 1 pt shorter, no jump.
        let moved = at(pt(press.x + 1.0, press.y + 1.0));
        assert_close(moved.frame.width, open.frame.width - 1.0, "width");
        assert_close(moved.frame.height, open.frame.height - 1.0, "height");
        assert_close(moved.frame.x, open.frame.x, "still at the margin");
        assert_close(moved.frame.right(), open.frame.right() - 1.0, "far edge");
        assert_close(
            moved.frame.bottom(),
            open.frame.bottom(),
            "bottom beside the bubble",
        );
        assert_eq!(
            sheet(place, area, moved.frame.size()),
            moved,
            "reopens where left"
        );

        // Without the offset the first move would narrow it by the slide (the bug).
        let jumped = resize(place, area, pt(press.x + 1.0, press.y + 1.0));
        assert!(open.frame.width - jumped.frame.width > 400.0, "{jumped:?}");
    }

    /// #494: an unslid sheet's grip is its anchor, so the offset is zero and nothing changes for
    /// the sheets that never slide; a centred one (the bottom centre) keeps its middle.
    #[test]
    fn an_unslid_sheets_grip_anchor_is_its_grip() {
        for area in AC4_AREAS {
            for place in places(area) {
                let open = sheet(place, area, SHEET_DEFAULT);
                let anchor = grip_anchor(place, area, open.frame.size());
                let g = grip_point(open);
                assert_close(anchor.x, g.x, "x");
                assert_close(anchor.y, g.y, "y");
            }
        }
    }

    /// #494: a grip dragged across the point where the sheet starts to slide, from `lo + 1` to
    /// `lo - 1` in quarter points, moves the far edge continuously: a quarter point per step,
    /// first by widening, then by sliding along the edge.
    #[test]
    fn the_far_edge_moves_continuously_as_the_sheet_starts_to_slide() {
        let area = LAPTOP;
        let place = drop_on(area, pt(area.centre().x + 150.0, area.bottom() - 2.0));
        let lo = area.x + MARGIN;
        let y = 300.0;
        let mut last = resize(place, area, pt(lo + 1.0, y)).frame;
        let mut x = lo + 1.0;
        while x > lo - 1.0 {
            x -= 0.25;
            let f = resize(place, area, pt(x, y)).frame;
            assert_close(f.width - last.width, 0.25, "widens a quarter point");
            let far = f.right() - last.right();
            let near = last.x - f.x;
            assert_close(far + near, 0.25, "one edge moves a quarter point");
            assert!(f.x >= lo - 1e-9, "{f:?}");
            last = f;
        }
        assert_close(last.x, lo, "slid");
        assert_close(
            last.right(),
            place.cell().right() + 1.0,
            "far edge past the bubble",
        );
    }

    /// AC-18: the size let go reopens at the same frame; the default is 420 by 520 (R-40).
    #[test]
    fn the_size_let_go_reopens_at_the_same_frame() {
        for area in AREAS {
            for place in places(area) {
                let open = sheet(place, area, SHEET_DEFAULT);
                let g = grip_point(open);
                let dragged = resize(place, area, pt(g.x - 23.0, g.y - 41.0));
                let saved = dragged.frame.size();
                assert_eq!(sheet(place, area, saved), dragged, "{place:?}");
            }
        }
        assert_eq!(SHEET_DEFAULT, size(420.0, 520.0));
    }

    /// AC-18: a saved 1600 by 900 opens at 1488 by 785 on the laptop and 1600 by 900 on the
    /// desk screen, and stays saved as 1600 by 900 (R-41).
    #[test]
    fn a_large_saved_size_is_fitted_per_screen_and_kept() {
        let saved = size(1600.0, 900.0);
        let on_laptop = sheet(Place::bottom_centre(LAPTOP), LAPTOP, saved);
        assert_eq!(
            on_laptop.frame.size(),
            size(1488.0, 913.0 - 12.0 - CELL - 8.0 - 12.0)
        );
        assert_eq!(
            fitted(saved, Place::bottom_centre(LAPTOP), LAPTOP),
            size(1488.0, 913.0 - 12.0 - CELL - 8.0 - 12.0)
        );
        let on_desk = sheet(Place::bottom_centre(DESK), DESK, saved);
        assert_eq!(on_desk.frame.size(), saved);
        assert_eq!(saved, size(1600.0, 900.0));
    }

    /// AC-18: after the bubble moves from the bottom edge to the right edge, the next sheet opens
    /// to its left with the grip in the new far corner (R-41).
    #[test]
    fn a_moved_bubble_opens_the_sheet_on_its_new_side() {
        for area in AREAS {
            let saved = size(700.0, 600.0);
            let bottom = Place::bottom_centre(area);
            assert_eq!(sheet(bottom, area, saved).grip, Corner::TopLeft);

            let right = drop_on(area, pt(area.right() - 1.0, area.centre().y + 50.0));
            let s = sheet(right, area, saved);
            assert_eq!(s.grip, Corner::TopLeft);
            assert_close(s.frame.right(), right.cell().x - GAP, "left of the bubble");
            assert_eq!(s.frame.size(), fitted(saved, right, area));
            assert_eq!(s.side, PanelSide::UpLeft);

            let high = drop_on(area, pt(area.right() - 1.0, area.y + 100.0));
            assert_eq!(sheet(high, area, saved).grip, Corner::BottomLeft);
        }
    }

    /// AC-4: a card larger than the room shrinks to fit, so it never leaves the usable area (R-10).
    #[test]
    fn a_card_larger_than_the_room_shrinks_to_fit() {
        let small = Rect {
            x: 0.0,
            y: 0.0,
            width: 420.0,
            height: 420.0,
        };
        let card = size(480.0, 360.0);
        for place in places(small) {
            let f = grow_from(place, small, card, Growth::InPlace);
            assert!(small.holds(&f, MARGIN), "{f:?} for {place:?}");
            let s = grow_from(place, small, card, Growth::Beside);
            assert!(small.holds(&s, MARGIN), "{s:?} for {place:?}");
            assert!(!s.overlaps(&place.cell()), "{s:?} for {place:?}");
        }
        let right = drop_on(small, pt(419.0, 210.0));
        let f = grow_from(right, small, card, Growth::InPlace);
        assert_eq!(f.size(), size(396.0, 360.0));
        assert_close(f.right(), right.cell().right(), "right");
    }

    /// AC-18: on a fractional area with a negative origin, a bubble at the bottom centre still
    /// gets the top-left grip (R-38).
    #[test]
    fn a_fractional_area_keeps_the_bottom_centre_grip() {
        let area = Rect {
            x: -1860.0,
            y: 0.0,
            width: 1676.32,
            height: 1000.0,
        };
        let place = Place::bottom_centre(area);
        assert_eq!(grip_corner(place, area), Corner::TopLeft);
        let top = Place {
            edge: Edge::Top,
            origin: Point {
                x: place.origin.x,
                y: area.y + MARGIN,
            },
        };
        assert_eq!(grip_corner(top, area), Corner::BottomLeft);
    }

    /// AC-18: a remembered size that is not a number counts as the default; a negative one gives
    /// the minimum; a NaN pointer while resizing gives the minimum (R-39, R-41).
    #[test]
    fn a_damaged_saved_size_falls_back() {
        let place = Place::bottom_centre(LAPTOP);
        for bad in [
            size(f64::NAN, 500.0),
            size(400.0, f64::NAN),
            size(f64::INFINITY, 500.0),
        ] {
            assert_eq!(fitted(bad, place, LAPTOP), SHEET_DEFAULT, "{bad:?}");
        }
        assert_eq!(fitted(size(-50.0, -1.0), place, LAPTOP), SHEET_MIN);
        let s = resize(place, LAPTOP, pt(f64::NAN, f64::NAN));
        assert_eq!(s.frame.size(), SHEET_MIN);
        assert!(LAPTOP.holds(&s.frame, MARGIN));
    }

    // ---- Regression coverage around the bug of 5 December 2026 (the sheet "in very weird
    // places"); these pass on master too, the bug was in the Swift bubble ----

    /// The owner's built-in screen's usable area (1512 × 982 pt, menu bar 33 pt, Dock 65 pt), a
    /// screen to its left and one above it, both with negative origins, as macOS arranges them.
    const BUILT_IN: Rect = Rect {
        x: 0.0,
        y: 33.0,
        width: 1512.0,
        height: 884.0,
    };
    const LEFT_OF_IT: Rect = Rect {
        x: -1920.0,
        y: 0.0,
        width: 1920.0,
        height: 1050.0,
    };
    const ABOVE_IT: Rect = Rect {
        x: -2456.0,
        y: -1415.0,
        width: 2560.0,
        height: 1415.0,
    };

    /// R-9, R-10: the bubble let go in each of the 9 thirds of a screen (3 across, 3 down) lands
    /// to that screen, even among screens at negative coordinates, and the sheet opens on the
    /// side the owner's rule gives, 8 pt from the bubble, never over it, 12 pt inside that
    /// screen. Top row: down and right, straight down, down and left; middle row: up and right
    /// from the left edge, straight up from the bottom centre, up and left from the right edge;
    /// bottom row: up and right, straight up, up and left.
    #[test]
    fn each_third_of_each_screen_opens_the_sheet_beside_the_bubble_on_that_screen() {
        use PanelSide::*;
        let screens = [BUILT_IN, LEFT_OF_IT, ABOVE_IT];
        let expected = [
            [DownRight, Below, DownLeft],
            [UpRight, Above, UpLeft],
            [UpRight, Above, UpLeft],
        ];
        for (index, area) in screens.into_iter().enumerate() {
            for (row, sides) in expected.iter().enumerate() {
                for (column, &side) in sides.iter().enumerate() {
                    let centre = pt(
                        area.x + area.width * (2.0 * column as f64 + 1.0) / 6.0,
                        area.y + area.height * (2.0 * row as f64 + 1.0) / 6.0,
                    );
                    let what = format!("third ({column}, {row}) of {area:?}");
                    let (on, place) = drop_at(centre, &screens).expect("a screen");
                    assert_eq!(on, index, "{what}");
                    assert!(area.holds(&place.cell(), MARGIN), "{what}");
                    let s = sheet(place, area, SHEET_DEFAULT);
                    assert_eq!(s.side, side, "{what}");
                    // The default size, or the room there is beside a bubble at mid-height on
                    // a short screen (R-39), never under the minimum on these screens.
                    assert_eq!(s.frame.width, SHEET_DEFAULT.width, "{what}");
                    assert!(s.frame.height <= SHEET_DEFAULT.height, "{what}");
                    // At the dead centre (#590) the room above is half the screen less the
                    // bubble's half, the gap and the margin: 442 - 68 = 374 on the built-in
                    // screen (under the minimum; Owner to confirm), 525 - 68 = 457 on the one
                    // left of it, the whole default on the tall one above.
                    if (row, column) == (1, 1) {
                        let height = [374.0, 457.0, SHEET_DEFAULT.height][index];
                        assert_eq!(s.frame.height, height, "{what}");
                    } else {
                        assert!(s.frame.height >= SHEET_MIN.height, "{what}");
                    }
                    assert!(area.holds(&s.frame, MARGIN), "{what}: {s:?}");
                    let cell = place.cell();
                    assert!(!s.frame.overlaps(&cell), "{what}");
                    let gap = [
                        cell.x - s.frame.right(),
                        s.frame.x - cell.right(),
                        cell.y - s.frame.bottom(),
                        s.frame.y - cell.bottom(),
                    ];
                    assert!(
                        gap.iter().any(|g| (g - GAP).abs() < 1e-9),
                        "{what}: {gap:?}"
                    );
                    // Beside Hyper's head: the sheet's facing side spans part of the bubble's.
                    let beside_x = s.frame.x < cell.right() && cell.x < s.frame.right();
                    let beside_y = s.frame.y < cell.bottom() && cell.y < s.frame.bottom();
                    assert!(beside_x || beside_y, "{what}");
                }
            }
        }
    }

    /// #1061: the CI runner's one display, 1024 by 768.
    const RUNNER: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 1024.0,
        height: 768.0,
    };

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    /// Displays whose usable area is the whole display (no Dock on them).
    fn same(areas: &[Rect]) -> Vec<Display> {
        areas
            .iter()
            .map(|&a| Display {
                whole: a,
                usable: a,
            })
            .collect()
    }

    /// #1061, R-4: a window the user left over the Dock is kept there; one past the display's
    /// edge moves onto the usable area, clear of the Dock.
    #[test]
    fn a_window_over_the_dock_stays_and_a_moved_one_clears_it() {
        let docked = Display {
            whole: rect(0.0, 25.0, 1512.0, 957.0),
            usable: rect(0.0, 25.0, 1512.0, 885.0),
        };
        let over_dock = rect(100.0, 400.0, 900.0, 580.0);
        assert_eq!(fit_window(over_dock, &[docked], 0), Some(over_dock));
        let past_bottom = rect(100.0, 500.0, 900.0, 600.0);
        assert_eq!(
            fit_window(past_bottom, &[docked], 0),
            Some(rect(100.0, 310.0, 900.0, 600.0))
        );
    }

    /// #1061: a saved frame that fits a display is kept exactly (R-4), on the main display and on
    /// a second one.
    #[test]
    fn a_window_that_fits_stays_where_it_was() {
        let on_laptop = rect(100.0, 60.0, 900.0, 600.0);
        assert_eq!(fit_window(on_laptop, &same(&AREAS), 0), Some(on_laptop));
        let on_desk = rect(2000.0, 200.0, 900.0, 600.0);
        assert_eq!(fit_window(on_desk, &same(&AREAS), 0), Some(on_desk));
    }

    /// #1061's repro: Home at (820, 40) 720 by 480 on a 1024 by 768 display moves left only as far
    /// as it must, keeping its size and its y.
    #[test]
    fn a_window_off_the_right_edge_moves_left_the_least() {
        let home = rect(820.0, 40.0, 720.0, 480.0);
        assert_eq!(
            fit_window(home, &same(&[RUNNER]), 0),
            Some(rect(304.0, 40.0, 720.0, 480.0))
        );
    }

    /// #1061: a window across two displays goes onto the one it overlaps most.
    #[test]
    fn a_window_across_two_displays_goes_to_the_one_it_covers_most() {
        let mostly_on_desk = rect(1312.0, 100.0, 900.0, 600.0);
        assert_eq!(
            fit_window(mostly_on_desk, &same(&AREAS), 0),
            Some(rect(1512.0, 100.0, 900.0, 600.0))
        );
    }

    /// #1061: a window left on a display that is gone goes onto the main display, the least
    /// distance from where it was.
    #[test]
    fn a_window_on_a_missing_display_goes_to_the_main_one() {
        let on_unplugged = rect(3000.0, 300.0, 900.0, 600.0);
        assert_eq!(
            fit_window(on_unplugged, &same(&[LAPTOP]), 0),
            Some(rect(612.0, 300.0, 900.0, 600.0))
        );
        // The main display is not always the first one.
        assert_eq!(
            fit_window(rect(-5000.0, 0.0, 900.0, 600.0), &same(&AREAS), 1),
            Some(rect(1512.0, 0.0, 900.0, 600.0))
        );
    }

    /// #1061: a window larger than the display's usable area shrinks to it, and only then.
    #[test]
    fn a_window_larger_than_the_display_shrinks_to_it() {
        let huge = rect(-50.0, 10.0, 1400.0, 900.0);
        assert_eq!(fit_window(huge, &same(&[RUNNER]), 0), Some(RUNNER));
        let too_tall = rect(100.0, 0.0, 720.0, 900.0);
        assert_eq!(
            fit_window(too_tall, &same(&[RUNNER]), 0),
            Some(rect(100.0, 0.0, 720.0, 768.0))
        );
    }

    /// No display known: nothing to fit to, so the caller keeps its own default.
    #[test]
    fn no_display_gives_no_frame() {
        assert_eq!(fit_window(rect(0.0, 0.0, 720.0, 480.0), &[], 0), None);
    }

    // ---- Spec 1049 AC-5: the panel while Hyper is dragged (R-4, R-7, 5.2) ----

    /// Hyper's cell with its top-left at `x`, `y`.
    fn cell_at(x: f64, y: f64) -> Rect {
        Rect {
            x,
            y,
            width: CELL,
            height: CELL,
        }
    }

    fn moved(r: Rect, dx: f64, dy: f64) -> Rect {
        Rect {
            x: r.x + dx,
            y: r.y + dy,
            ..r
        }
    }

    /// One drag: Hyper's cell at each point of `path`, one sample every 16 ms, the panel moved
    /// with it as a child window is between samples. Returns each sample's cell and result, and
    /// asserts on every one that the panel is fully inside the usable area of the screen under
    /// the middle of Hyper's cell and never over Hyper.
    fn drag(
        start: Sheet,
        cell: Rect,
        path: &[Rect],
        screens: &[Rect],
        saved: Size,
    ) -> Vec<(Rect, Follow)> {
        let (mut frame, mut side) = (start.frame, start.side);
        let (mut prev, mut now, mut last_hop) = (cell, 0.0, None::<f64>);
        let mut out = Vec::new();
        for &c in path {
            now += 16.0;
            // The window server keeps the child at its offset from its parent.
            let carried = moved(frame, c.x - prev.x, c.y - prev.y);
            let f = follow(c, carried, side, saved, screens, last_hop.map(|t| now - t))
                .expect("a screen");
            let (i, _) = drop_at(c.centre(), screens).expect("a screen");
            let area = screens
                .iter()
                .position(|a| a.contains(c.centre()))
                .map_or(screens[i], |j| screens[j]);
            assert!(area.holds(&f.frame, MARGIN), "{f:?} inside {area:?}");
            assert!(!f.frame.overlaps(&c), "{f:?} over Hyper at {c:?}");
            if f.hopped {
                last_hop = Some(now);
            }
            (frame, side, prev) = (f.frame, f.side, c);
            out.push((c, f));
        }
        out
    }

    /// AC-5 (R-19): with nothing forced, the panel keeps its offset from Hyper: right after any
    /// open it is where `sheet` put it, on every place of every screen, and a drop (the same
    /// cell again) changes nothing.
    #[test]
    fn panel_keeps_its_place_when_nothing_is_forced() {
        for area in AC4_AREAS {
            for place in places(area) {
                let s = sheet(place, area, SHEET_DEFAULT);
                let f = follow(
                    place.cell(),
                    s.frame,
                    s.side,
                    SHEET_DEFAULT,
                    &AC4_AREAS,
                    None,
                )
                .expect("a screen");
                assert_eq!(
                    (f.frame, f.side, f.hopped),
                    (s.frame, s.side, false),
                    "{place:?}"
                );
            }
        }
    }

    /// AC-5: a drag from the bottom right of the laptop to its left edge keeps the side and the
    /// offset until the panel would pass the 12 pt margin, hops once to the other side, and
    /// never leaves the usable area; the drop changes nothing.
    #[test]
    fn panel_drag_from_the_bottom_right_to_the_left_edge_hops_once() {
        let place = drop_on(LAPTOP, pt(LAPTOP.right() - 80.0, LAPTOP.bottom() - 80.0));
        let start = sheet(place, LAPTOP, SHEET_DEFAULT);
        assert_eq!(start.side, PanelSide::UpLeft);
        let cell = place.cell();
        let path: Vec<Rect> = (1..)
            .map(|n| moved(cell, -6.0 * n as f64, 0.0))
            .take_while(|c| c.x >= LAPTOP.x + MARGIN)
            .collect();
        let samples = drag(start, cell, &path, &AREAS, SHEET_DEFAULT);
        let hops: Vec<usize> = (0..samples.len())
            .filter(|&i| samples[i].1.hopped)
            .collect();
        assert_eq!(hops.len(), 1, "one hop");
        let hop = hops[0];
        let offset = (start.frame.x - cell.x, start.frame.y - cell.y);
        for (c, f) in &samples[..hop] {
            assert_eq!(f.side, PanelSide::UpLeft);
            assert_eq!(
                (f.frame.x - c.x, f.frame.y - c.y),
                offset,
                "offset kept at {c:?}"
            );
            assert_eq!(f.frame.size(), SHEET_DEFAULT);
        }
        // It hops when the left side would pass the margin, not before.
        let (c, f) = samples[hop];
        assert!(c.x - GAP - SHEET_DEFAULT.width < LAPTOP.x + MARGIN);
        assert!(samples[hop - 1].0.x - GAP - SHEET_DEFAULT.width >= LAPTOP.x + MARGIN);
        assert_eq!(f.side, PanelSide::UpRight);
        assert_eq!(f.frame.x, c.right() + GAP);
        assert_eq!(f.frame.size(), SHEET_DEFAULT);
        // The drop: the same cell and frame again changes nothing.
        let (c, last) = *samples.last().unwrap();
        let again = follow(
            c,
            last.frame,
            last.side,
            SHEET_DEFAULT,
            &AREAS,
            Some(1000.0),
        )
        .unwrap();
        assert_eq!(
            (again.frame, again.side, again.hopped),
            (last.frame, last.side, false)
        );
    }

    /// AC-5: forced back within 400 ms of a hop, the panel does not hop back: it keeps its side
    /// and shrinks to the room; after 400 ms it hops back.
    #[test]
    fn panel_never_hops_back_within_400_ms() {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 900.0,
        };
        let screens = [area];
        let cell = cell_at(500.0, 700.0);
        let left = Rect {
            x: cell.x - GAP - 420.0,
            y: cell.bottom() - 520.0,
            width: 420.0,
            height: 520.0,
        };
        // Left would pass the margin at x = 438, the right fits: a hop.
        let c = cell_at(438.0, 700.0);
        let carried = moved(left, -62.0, 0.0);
        let f = follow(c, carried, PanelSide::UpLeft, SHEET_DEFAULT, &screens, None).unwrap();
        assert!(f.hopped);
        assert_eq!(f.side, PanelSide::UpRight);
        // 100 ms later Hyper is at x = 480: the right has 404 pt, the left fits, no hop back.
        let c2 = cell_at(480.0, 700.0);
        let carried = moved(f.frame, 42.0, 0.0);
        let g = follow(c2, carried, f.side, SHEET_DEFAULT, &screens, Some(100.0)).unwrap();
        assert!(!g.hopped);
        assert_eq!(g.side, PanelSide::UpRight);
        assert_eq!(g.frame.width, 404.0);
        assert!(area.holds(&g.frame, MARGIN));
        // At 400 ms it may: back to the left, at the remembered width.
        let h = follow(c2, g.frame, g.side, SHEET_DEFAULT, &screens, Some(400.0)).unwrap();
        assert!(h.hopped);
        assert_eq!(h.side, PanelSide::UpLeft);
        assert_eq!(h.frame.width, 420.0);
    }

    /// #1235: Hyper thrown across the laptop and straight back, sooner than 400 ms after the hop,
    /// leaves the panel's new side with no room at all. It hops back at once, so it stays inside
    /// the margin on every sample (`drag` asserts it).
    #[test]
    fn panel_thrown_to_the_edge_and_back_stays_inside() {
        let right = drop_on(LAPTOP, pt(LAPTOP.right() - 60.0, 700.0));
        let left = drop_on(LAPTOP, pt(60.0, 700.0));
        let bottom = Place::bottom_centre(LAPTOP);
        let across = LAPTOP.width - 2.0 * MARGIN - CELL;
        let up = LAPTOP.height - 2.0 * MARGIN - CELL;
        for (place, dx, dy) in [
            (right, -across, 0.0),
            (left, across, 0.0),
            (bottom, 0.0, -up),
        ] {
            for ms in [100.0, 150.0, 200.0] {
                let cell = place.cell();
                let n = (ms / 16.0_f64).floor();
                let there = (1..=n as usize).map(|i| i as f64 / n);
                let back = (0..n as usize).rev().map(|i| i as f64 / n);
                let path: Vec<Rect> = there
                    .chain(back)
                    .map(|t| moved(cell, dx * t, dy * t))
                    .collect();
                let start = sheet(place, LAPTOP, SHEET_DEFAULT);
                let samples = drag(start, cell, &path, &[LAPTOP], SHEET_DEFAULT);
                let hops = samples.iter().filter(|(_, f)| f.hopped).count();
                assert_eq!(hops, 2, "there and back in {ms} ms each, by {dx}, {dy}");
                assert_eq!(samples.last().unwrap().1.side, start.side);
            }
        }
    }

    /// #1235: what the 400 ms are for. Hyper moved to and fro where each side in turn is a little
    /// too narrow never hops twice within them; near the laptop's middle it never hops at all.
    #[test]
    fn panel_does_not_flicker_on_a_drag_near_the_middle() {
        let narrow = Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 900.0,
        };
        // To and fro between `low` and `high`, a turn every 96 ms.
        let sway = |low: f64, high: f64| -> Vec<Rect> {
            (1..=240)
                .map(|n| f64::from(n % 12) / 6.0)
                .map(|t| if t <= 1.0 { t } else { 2.0 - t })
                .map(|t| cell_at(high + (low - high) * t, 700.0))
                .collect()
        };
        let hops = |area: Rect, low: f64, high: f64| -> Vec<usize> {
            let cell = cell_at(high, 700.0);
            // To Hyper's left, as a panel opened at the right edge is while it is dragged here.
            let start = Sheet {
                frame: Rect {
                    x: cell.x - GAP - SHEET_DEFAULT.width,
                    y: cell.bottom() - SHEET_DEFAULT.height,
                    width: SHEET_DEFAULT.width,
                    height: SHEET_DEFAULT.height,
                },
                grip: Corner::TopLeft,
                side: PanelSide::UpLeft,
            };
            let samples = drag(start, cell, &sway(low, high), &[area], SHEET_DEFAULT);
            (0..samples.len())
                .filter(|&i| samples[i].1.hopped)
                .collect()
        };
        let forced = hops(narrow, 430.0, 475.0);
        assert!(forced.len() > 2, "{forced:?}");
        // 25 samples of 16 ms are the 400 ms.
        assert!(forced.windows(2).all(|w| w[1] - w[0] >= 25), "{forced:?}");
        assert_eq!(hops(LAPTOP, 600.0, 800.0), Vec::<usize>::new());
    }

    /// #1235 (both reviews): Hyper held where two screens meet, its middle wavering from one to the
    /// other, leaves the panel's side with no room at each crossing. The 400 ms hold still counts
    /// there: also with screens of different heights, and with a large Dock and a menu bar, 188 pt,
    /// between them, which needs nearly 100 pt of [`SEAM_REACH`].
    #[test]
    fn panel_does_not_flicker_where_two_screens_meet() {
        let below = Rect { y: 975.0, ..LAPTOP };
        let above = Rect {
            height: 762.0,
            ..LAPTOP
        };
        let short = Rect {
            height: 500.0,
            ..DESK
        };
        for (screens, middle, side, across) in [
            (AREAS, pt(1512.0, 748.0), PanelSide::UpLeft, true),
            ([LAPTOP, short], pt(1512.0, 480.0), PanelSide::UpLeft, true),
            ([above, below], pt(700.0, 881.0), PanelSide::Above, false),
        ] {
            let mut cell = cell_at(middle.x - CELL / 2.0, middle.y - CELL / 2.0);
            let (home, mut side) = (cell, side);
            let mut frame = Rect {
                x: cell.x - GAP - 420.0,
                y: cell.y - GAP - 520.0,
                width: 420.0,
                height: 520.0,
            };
            let mut hops: Vec<u32> = Vec::new();
            for n in 0..120 {
                // 3 pt to each side, a crossing every 64 ms.
                let d = if n / 4 % 2 == 0 { -3.0 } else { 3.0 };
                let to = if across {
                    moved(home, d, 0.0)
                } else {
                    moved(home, 0.0, d)
                };
                frame = moved(frame, to.x - cell.x, to.y - cell.y);
                cell = to;
                let since = hops.last().map(|h| f64::from(n - h) * 16.0);
                // With no answer the panel stays where Hyper carried it.
                if let Some(f) = follow(cell, frame, side, SHEET_DEFAULT, &screens, since) {
                    (frame, side) = (f.frame, f.side);
                    if f.hopped {
                        hops.push(n);
                    }
                }
            }
            // 25 samples of 16 ms are the 400 ms.
            assert!(
                hops.windows(2).all(|w| w[1] - w[0] >= 25),
                "{screens:?}: {hops:?}"
            );
        }
    }

    /// #1235: only a side with no room at all ends the 400 ms hold early; a strip does not.
    #[test]
    fn panel_on_a_small_side_keeps_the_400_ms() {
        for (room, hops) in [(200.0, false), (1.0, false), (0.0, true)] {
            let cell = cell_at(LAPTOP.right() - MARGIN - room - GAP - CELL, 700.0);
            let frame = Rect {
                x: cell.right() + GAP,
                y: cell.bottom() - 520.0,
                width: 420.0,
                height: 520.0,
            };
            let side = PanelSide::UpRight;
            let f = follow(cell, frame, side, SHEET_DEFAULT, &AREAS[..1], Some(100.0)).unwrap();
            assert_eq!(f.hopped, hops, "{room} pt of room");
        }
    }

    /// 5.3: the grip never makes the panel hop, not even from a side with no room at all (#1235).
    #[test]
    fn panel_resize_with_no_room_gives_nothing() {
        let cell = cell_at(LAPTOP.right() - MARGIN - CELL, 700.0);
        let frame = Rect {
            x: cell.right() + GAP,
            y: 300.0,
            width: 420.0,
            height: 496.0,
        };
        let resized = panel_resize(cell, frame, PanelSide::UpRight, SHEET_DEFAULT, &[LAPTOP]);
        assert_eq!(resized, None);
    }

    /// AC-5 (R-39): where neither side fits, the panel keeps its side and shrinks to the room,
    /// the minimum giving way; the remembered size is not changed, so it grows back to it when
    /// the room returns.
    #[test]
    fn panel_shrinks_when_neither_side_fits_and_grows_back() {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width: 1512.0,
            height: 700.0,
        };
        let screens = [area];
        let place = drop_on(area, pt(60.0, 200.0));
        let start = sheet(place, area, SHEET_DEFAULT);
        assert_eq!(start.side, PanelSide::DownRight);
        let cell = place.cell();
        // Down 148 pt, where neither side is usable (below 388 pt, above 384), then up 200 pt, where below has it again.
        let path: Vec<Rect> = (1..=37)
            .map(|n| moved(cell, 0.0, 4.0 * n as f64))
            .chain((1..=50).map(|n| moved(cell, 0.0, 148.0 - 4.0 * n as f64)))
            .collect();
        let samples = drag(start, cell, &path, &screens, SHEET_DEFAULT);
        assert!(
            samples
                .iter()
                .all(|(_, f)| f.side == PanelSide::DownRight && !f.hopped)
        );
        let smallest = samples
            .iter()
            .map(|(_, f)| f.frame.height)
            .fold(f64::INFINITY, f64::min);
        assert!(
            smallest < SHEET_MIN.height,
            "the minimum gave way: {smallest}"
        );
        let (_, last) = samples.last().unwrap();
        assert_eq!(
            last.frame.size(),
            SHEET_DEFAULT,
            "grown back to the remembered size"
        );
    }

    /// Whether the panel's side is big enough to use on both axes.
    fn usable(f: &Rect) -> bool {
        f.width >= SHEET_MIN.width && f.height >= SHEET_MIN.height
    }

    /// #1239 AC-1, AC-2, AC-8 (D-10; the verifier's two cases on PR 1232): a panel made as tall as
    /// the laptop allows, dragged up to the top, ended 4 pt high and outside the margin; one made as
    /// wide, dragged to the left edge, ended 7 pt wide and partly off the screen. Each hops once,
    /// is inside the margin on the way (`drag`), and is usable at the end.
    #[test]
    fn panel_very_tall_or_very_wide_hops_when_its_side_is_unusable() {
        let steps = 188; // 3 s
        let line = |from: Rect, dx: f64, dy: f64| -> Vec<Rect> {
            (1..=steps)
                .map(|n| f64::from(n) / f64::from(steps))
                .map(|u| moved(from, dx * u, dy * u))
                .collect()
        };
        let tall = Size {
            width: 420.0,
            height: 785.0,
        };
        let place = Place::bottom_centre(LAPTOP);
        let cell = place.cell();
        for y in [60.0, 45.0, 40.0] {
            let path = line(cell, 0.0, y - cell.y);
            let samples = drag(sheet(place, LAPTOP, tall), cell, &path, &[LAPTOP], tall);
            assert_eq!(samples.iter().filter(|(_, f)| f.hopped).count(), 1, "{y}");
            let last = samples.last().unwrap().1;
            assert_eq!(last.side, PanelSide::Below, "{y}");
            assert!(usable(&last.frame), "{y}: {last:?}");
        }
        let wide = Size {
            width: 1488.0,
            height: 520.0,
        };
        let place = drop_on(LAPTOP, pt(LAPTOP.right() - 60.0, 878.0));
        let cell = place.cell();
        for x in [60.0, 20.0, 12.0] {
            let path = line(cell, x - cell.x, 0.0);
            let samples = drag(sheet(place, LAPTOP, wide), cell, &path, &[LAPTOP], wide);
            assert_eq!(samples.iter().filter(|(_, f)| f.hopped).count(), 1, "{x}");
            assert!(samples.iter().all(|(_, f)| usable(&f.frame)), "{x}");
            let last = samples.last().unwrap().1;
            assert_eq!(last.side, PanelSide::UpRight, "{x}");
        }
    }

    /// #1239 AC-1, AC-3: it leaves an unusable side for one that is usable and [`HOP_SLACK`]
    /// better, and from there a few points back do not flip it.
    #[test]
    fn panel_hop_from_an_unusable_side_does_not_flip() {
        // The two sides beside Hyper share 744 pt: 360 and 360 + the slack.
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width: 2.0 * MARGIN + CELL + 2.0 * GAP + 2.0 * SHEET_MIN.width + HOP_SLACK,
            height: 900.0,
        };
        let wide = Size {
            width: 700.0,
            height: 520.0,
        };
        // Hyper with exactly `room` to its left.
        let at = |room: f64| cell_at(MARGIN + room + GAP, 700.0);
        let laid = |room: f64, side, frame| {
            follow(at(room), frame, side, wide, &[area], Some(HOP_HOLD_MS)).unwrap()
        };
        let min = SHEET_MIN.width;
        let start = laid(min, PanelSide::UpLeft, cell_at(0.0, 0.0));
        assert!(!start.hopped, "360 pt is usable");
        let f = laid(min - 1.0, start.side, start.frame);
        assert_eq!((f.side, f.hopped), (PanelSide::UpRight, true));
        assert_eq!(f.frame.width, min + HOP_SLACK + 1.0);
        for back in [0.0, 5.0, HOP_SLACK] {
            let g = laid(min + back, f.side, f.frame);
            assert!(!g.hopped, "{back} pt back");
        }
        let g = laid(min + HOP_SLACK + 1.0, f.side, f.frame);
        assert_eq!((g.side, g.hopped), (PanelSide::UpLeft, true));
        // AC-4: neither side usable, the other one the better: it keeps its side and shrinks.
        let narrow = Rect {
            width: area.width - HOP_SLACK - 2.0,
            ..area
        };
        let h = follow(
            at(min - 1.0),
            start.frame,
            start.side,
            wide,
            &[narrow],
            None,
        )
        .unwrap();
        assert_eq!((h.side, h.hopped), (PanelSide::UpLeft, false));
        assert_eq!(h.frame.width, min - 1.0);
    }

    /// #1239 AC-7: over many drags, at the default size and the largest the grip gives, on the laptop
    /// and on areas so small that both sides are near the smallest size: every sample is inside the
    /// margin (`drag` asserts it), and is under the smallest size on an axis only when the other
    /// side is too, or is not [`HOP_SLACK`] better; except inside the 400 ms after a hop (5.2).
    #[test]
    fn panel_of_any_size_stays_inside_and_usable() {
        let area_of = |width, height| Rect {
            x: 0.0,
            y: 25.0,
            width,
            height,
        };
        let areas = [
            LAPTOP,
            area_of(1280.0, 706.0),
            area_of(1147.0, 650.0),
            area_of(1024.0, 570.0),
            area_of(1024.0, 545.0),
        ];
        let sizes = [
            (420.0, 520.0),
            (420.0, 785.0),
            (1488.0, 520.0),
            (1488.0, 785.0),
            (360.0, 400.0),
        ];
        for (area, (width, height)) in areas.iter().flat_map(|a| sizes.map(|s| (*a, s))) {
            let saved = Size { width, height };
            // Hyper's corner at the ends and the middle of the area, less its cell and margin.
            let (across, down) = (area.width - 120.0, area.height - 120.0);
            for place in places(area) {
                let from = place.cell();
                for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5)] {
                    let to = pt(area.x + MARGIN + u * across, area.y + MARGIN + v * down);
                    let path: Vec<Rect> = (1..=250)
                        .map(|n| f64::from(n) / 250.0)
                        .map(|t| moved(from, (to.x - from.x) * t, (to.y - from.y) * t))
                        .collect();
                    let mut held = 0;
                    for (c, f) in drag(sheet(place, area, saved), from, &path, &[area], saved) {
                        // 25 samples of 16 ms are the hold.
                        held = if f.hopped { 25 } else { held - 1 };
                        if held <= 0 {
                            assert_usable_or_no_better(&f, c, area);
                        }
                    }
                }
            }
        }
    }

    /// The panel is at least the smallest usable size on each axis where the other side has that
    /// size and is [`HOP_SLACK`] better.
    fn assert_usable_or_no_better(f: &Follow, c: Rect, area: Rect) {
        let (above_hyper, beside) = match f.side {
            PanelSide::UpLeft | PanelSide::UpRight => (true, true),
            PanelSide::DownLeft | PanelSide::DownRight => (false, true),
            PanelSide::Above => (true, false),
            PanelSide::Below => (false, false),
        };
        let left = matches!(f.side, PanelSide::UpLeft | PanelSide::DownLeft);
        // Beside Hyper the panel leans on its far edge; above or below, on the near one and a gap.
        let (top, bottom) = if beside {
            (c.bottom(), c.y)
        } else {
            (c.y - GAP, c.bottom() + GAP)
        };
        let above = top - area.y - MARGIN;
        let below = area.bottom() - MARGIN - bottom;
        let to_left = c.x - GAP - area.x - MARGIN;
        let to_right = area.right() - MARGIN - c.right() - GAP;
        let fine = |now: f64, min: f64, other: f64| {
            now + 1e-6 >= min || other < min || other < now + HOP_SLACK
        };
        let height = if above_hyper { below } else { above };
        let width = if left { to_right } else { to_left };
        assert!(
            fine(f.frame.height, SHEET_MIN.height, height),
            "{height} pt on the other side of {c:?} in {area:?}: {f:?}"
        );
        assert!(
            !beside || fine(f.frame.width, SHEET_MIN.width, width),
            "{width} pt on the other side of {c:?} in {area:?}: {f:?}"
        );
    }

    /// #1239 AC-3 (reviews): neither hop flips when Hyper moves a few points where the two sides
    /// are equal: both about the whole remembered size, or both about the smallest usable one.
    #[test]
    fn panel_between_two_equal_sides_does_not_flip() {
        let small = Rect {
            x: 0.0,
            y: 0.0,
            width: 1280.0,
            height: 728.0,
        };
        // 492.5 pt up and down, 688 pt left and right, then 397 to 403 pt up and down.
        for (area, x, y, width, height) in [
            (LAPTOP, 300.0, 433.5, 420.0, 492.0),
            (LAPTOP, 708.0, 300.0, 688.0, 420.0),
            (small, 900.0, 313.0, 420.0, 520.0),
        ] {
            let saved = Size { width, height };
            let (mut frame, mut side, mut hops) = (cell_at(x, y), PanelSide::UpLeft, 0);
            for n in 0..40 {
                let d = if n % 2 == 0 { -4.0 } else { 4.0 };
                let f = follow(cell_at(x + d, y + d), frame, side, saved, &[area], None).unwrap();
                // The first two lay it out.
                hops += usize::from(f.hopped && n > 1);
                (frame, side) = (f.frame, f.side);
            }
            assert_eq!(hops, 0, "{hops} hops at {x}, {y}");
        }
    }

    /// AC-5: across two screens the panel belongs to the screen under the middle of Hyper's
    /// cell and stays fully inside its usable area (asserted on every sample by `drag`).
    #[test]
    fn panel_stays_on_the_screen_under_hyper() {
        let place = drop_on(LAPTOP, pt(LAPTOP.right() - 300.0, LAPTOP.bottom() - 80.0));
        let start = sheet(place, LAPTOP, SHEET_DEFAULT);
        let cell = place.cell();
        let path: Vec<Rect> = (1..=200)
            .map(|n| moved(cell, 4.0 * n as f64, -(n as f64)))
            .collect();
        let samples = drag(start, cell, &path, &AREAS, SHEET_DEFAULT);
        let (c, f) = samples.last().unwrap();
        assert!(DESK.contains(c.centre()));
        assert!(DESK.holds(&f.frame, MARGIN));
    }

    /// AC-5: no screen, no frame.
    #[test]
    fn panel_with_no_room_gives_nothing() {
        // Spec 1049 R-7 (review of slice 2, item 6): above Hyper at the very top of a short
        // screen there is no room, and the side below is too small to use as well (D-10): no frame
        // of no height is given (Swift would drop it while Rust kept it).
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 500.0,
        };
        let cell = cell_at(450.0, 0.0);
        let frame = Rect {
            x: 340.0,
            y: 0.0,
            width: 420.0,
            height: 400.0,
        };
        assert_eq!(
            follow(cell, frame, PanelSide::Above, SHEET_DEFAULT, &[area], None),
            None
        );
    }

    #[test]
    fn panel_with_no_screen_gives_nothing() {
        let s = sheet(Place::bottom_centre(LAPTOP), LAPTOP, SHEET_DEFAULT);
        assert_eq!(
            follow(cell_at(0.0, 0.0), s.frame, s.side, SHEET_DEFAULT, &[], None),
            None
        );
    }

    /// Interface.md, "Coordinates and sides": a side crosses as the byte of
    /// `hm_bubble_set_sheet_open`, 1 UpLeft to 6 DownRight, and comes back as the same side; 0
    /// (none) and a byte no side has are no side.
    #[test]
    fn panel_side_bytes_are_the_interfaces() {
        let sides = [
            (1, PanelSide::UpLeft),
            (2, PanelSide::Above),
            (3, PanelSide::UpRight),
            (4, PanelSide::DownLeft),
            (5, PanelSide::Below),
            (6, PanelSide::DownRight),
        ];
        for (byte, side) in sides {
            assert_eq!(side.byte(), byte, "{side:?}");
            assert_eq!(PanelSide::from_byte(byte), Some(side), "{byte}");
        }
        assert_eq!(PanelSide::from_byte(0), None);
        assert_eq!(PanelSide::from_byte(7), None);
    }

    /// AC-5 (R-7): room of exactly the panel's size is room. A panel whose far edge lies exactly
    /// on the 12 pt margin keeps its side and does not hop; a shrunk panel whose side has exactly
    /// the remembered size again grows back there instead of hopping; and a forced hop takes the
    /// other side when that side has exactly the remembered size.
    #[test]
    fn panel_exact_room_fits() {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 900.0,
        };
        let up_left = |c: Rect, width: f64| Rect {
            x: c.x - GAP - width,
            y: c.bottom() - 520.0,
            width,
            height: 520.0,
        };
        // Hyper at x = 440: the left has 440 - 8 - 12 = 420 pt, the right 444 pt.
        let c = cell_at(440.0, 700.0);
        let f = follow(
            c,
            up_left(c, 420.0),
            PanelSide::UpLeft,
            SHEET_DEFAULT,
            &[area],
            None,
        )
        .unwrap();
        assert_eq!(
            (f.side, f.frame.x, f.hopped),
            (PanelSide::UpLeft, MARGIN, false)
        );
        // Shrunk to 380 pt with the 420 pt back on its side: it grows there.
        let f = follow(
            c,
            up_left(c, 380.0),
            PanelSide::UpLeft,
            SHEET_DEFAULT,
            &[area],
            None,
        )
        .unwrap();
        assert_eq!(
            (f.side, f.frame.width, f.hopped),
            (PanelSide::UpLeft, 420.0, false)
        );
        // On a 900 pt wide screen, Hyper at x = 364: the left has 344 pt, the right exactly 420.
        let narrow = Rect {
            width: 900.0,
            ..area
        };
        let c = cell_at(364.0, 700.0);
        let f = follow(
            c,
            up_left(c, 420.0),
            PanelSide::UpLeft,
            SHEET_DEFAULT,
            &[narrow],
            None,
        )
        .unwrap();
        assert_eq!(
            (f.side, f.frame.x, f.frame.width, f.hopped),
            (PanelSide::UpRight, c.right() + GAP, 420.0, true)
        );
    }

    /// AC-5 (R-7, R-39): straight above Hyper, a panel narrower than the remembered size grows
    /// back to it evenly both ways, centred where it was.
    #[test]
    fn panel_above_grows_back_centred() {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width: 1500.0,
            height: 900.0,
        };
        let c = cell_at(702.0, 790.0);
        let narrow = Rect {
            x: 560.0,
            y: c.y - GAP - 520.0,
            width: 380.0,
            height: 520.0,
        };
        let f = follow(c, narrow, PanelSide::Above, SHEET_DEFAULT, &[area], None).unwrap();
        assert_eq!(
            (f.side, f.frame.x, f.frame.width),
            (PanelSide::Above, 540.0, 420.0)
        );
    }

    /// R-7: during a drag Hyper's cell may lie partly off the usable area (here past its bottom
    /// right corner, its middle off the screen); the panel still ends fully inside, 12 pt in.
    #[test]
    fn panel_stays_inside_with_hyper_past_the_corner() {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width: 1000.0,
            height: 900.0,
        };
        let c = cell_at(998.0, 810.0);
        let frame = Rect {
            x: c.x - GAP - 420.0,
            y: c.bottom() - 520.0,
            width: 420.0,
            height: 520.0,
        };
        let f = follow(c, frame, PanelSide::UpLeft, SHEET_DEFAULT, &[area], None).unwrap();
        assert!(area.holds(&f.frame, MARGIN), "{f:?}");
        assert_eq!(
            (f.frame, f.side),
            (
                Rect {
                    x: 568.0,
                    y: 368.0,
                    width: 420.0,
                    height: 520.0
                },
                PanelSide::UpLeft
            )
        );
    }

    /// R-7: a remembered size that is not a number counts as the default size, so the panel never
    /// takes its minimum on that axis instead.
    #[test]
    fn panel_with_a_saved_size_not_a_number_takes_the_default() {
        let place = Place::bottom_centre(LAPTOP);
        let s = sheet(place, LAPTOP, SHEET_DEFAULT);
        let saved = Size {
            width: 420.0,
            height: f64::NAN,
        };
        let f = follow(place.cell(), s.frame, s.side, saved, &AREAS, None).unwrap();
        assert_eq!(f.frame.size(), SHEET_DEFAULT);
    }

    /// Spec 1049 AC-5, 5.3 (spec 391 R-38, R-39): straight above or below Hyper, a resize keeps the panel's
    /// edge on the side it leans to, or its middle when that is Hyper's (within half a point), and
    /// slides the other way at the margin. It stays 8 pt from Hyper.
    #[test]
    fn panel_resize_over_hyper_keeps_the_edge_it_leans_to() {
        // Hyper's middle is at 948.
        let cell = Rect {
            x: 900.0,
            y: 800.0,
            width: CELL,
            height: CELL,
        };
        // Where the panel starts (420 wide), the width asked, where it starts then.
        for (x, wanted, want) in [
            (576.0, 500.0, 496.0), // leaning left: its right edge stays
            (900.0, 500.0, 900.0), // leaning right: its left edge stays
            (738.0, 500.0, 698.0), // centred: its middle stays
            (738.5, 500.0, 738.5), // half a point off is leaning
            (900.0, 700.0, 800.0), // the right margin
            (576.0, 1100.0, 12.0), // the left margin
        ] {
            let frame = Rect {
                x,
                y: 272.0,
                width: 420.0,
                height: 520.0,
            };
            let size = Size {
                width: wanted,
                height: 450.0,
            };
            assert_eq!(
                panel_resize(cell, frame, PanelSide::Above, size, &AREAS),
                Some(Rect {
                    x: want,
                    y: 342.0,
                    width: wanted,
                    height: 450.0,
                }),
                "{x} at {wanted} wide"
            );
        }
        // Below Hyper, the same along the edge: leaning left, its right edge stays.
        let high = Rect { y: 100.0, ..cell };
        let frame = Rect {
            x: 576.0,
            y: 204.0,
            width: 420.0,
            height: 520.0,
        };
        let size = Size {
            width: 500.0,
            height: 450.0,
        };
        assert_eq!(
            panel_resize(high, frame, PanelSide::Below, size, &AREAS),
            Some(Rect {
                x: 496.0,
                y: 204.0,
                width: 500.0,
                height: 450.0,
            })
        );
    }

    /// Spec 1364, AC-7: from every edge, corner and the middle of each screen the pill is 12 pt
    /// inside the area at both widths and level with Hyper; with something open it is the cell's
    /// width and never leaves the cell.
    #[test]
    fn the_dictation_pill_fits_everywhere() {
        for area in [LAPTOP, DESK, UPPER_LEFT] {
            let xs = [area.x, area.centre().x, area.right()];
            let ys = [area.y, area.centre().y, area.bottom()];
            for (x, y) in xs.iter().flat_map(|x| ys.iter().map(move |y| (*x, *y))) {
                let (_, place) = drop_at(Point { x, y }, &[area]).unwrap();
                let cell = place.cell();
                for (hands_free, width) in [(false, 120.0), (true, 140.0)] {
                    let pill = dictation_pill(cell, area, hands_free, false);
                    assert_eq!((pill.width, pill.height), (width, 32.0));
                    assert!(area.holds(&pill, MARGIN), "{pill:?} in {area:?}");
                    assert_eq!(pill.centre().y, cell.centre().y);
                    if x == area.centre().x {
                        assert_eq!(pill.centre().x, cell.centre().x, "slid for nothing");
                    }
                    let beside = dictation_pill(cell, area, hands_free, true);
                    assert_eq!(beside.width, 96.0);
                    assert!(cell.holds(&beside, 0.0), "{beside:?} leaves {cell:?}");
                }
            }
        }
    }

    /// Spec 1293, AC-5 (R-7): the sign goes above Hyper, or below it near the top, and moves aside
    /// for a card. Wherever Hyper is, all of the sign is on the screen, over neither Hyper, nor the
    /// card, nor a question of macOS.
    #[test]
    fn the_sign_of_a_meeting_covers_nothing() {
        let small = Size {
            width: 220.0,
            height: 28.0,
        };
        let open = Size {
            width: 340.0,
            height: 120.0,
        };
        let rest = Place::bottom_centre(LAPTOP).cell();
        let above = sign_place(rest, LAPTOP, small, &[]);
        assert_eq!(above.bottom(), rest.y - GAP);
        assert_eq!(above.centre().x, rest.centre().x);
        let top = Rect { y: 37.0, ..rest };
        assert_eq!(sign_place(top, LAPTOP, small, &[]).y, top.bottom() + GAP);

        for area in [LAPTOP, DESK, UPPER_LEFT] {
            for size in [small, open] {
                for (across, down) in (0..=10).flat_map(|a| (0..=10).map(move |d| (a, d))) {
                    let room = |length: f64| length - 2.0 * MARGIN - CELL;
                    let centre = Point {
                        x: area.x + MARGIN + CELL / 2.0 + room(area.width) * across as f64 / 10.0,
                        y: area.y + MARGIN + CELL / 2.0 + room(area.height) * down as f64 / 10.0,
                    };
                    let (_, place) = drop_at(centre, &[area]).unwrap();
                    let card = Size {
                        width: 420.0,
                        height: 200.0,
                    };
                    let card = grow_from(place, area, card, Growth::Beside);
                    for taken in [&[][..], &[card][..]] {
                        let sign = sign_place(place.cell(), area, size, taken);
                        assert!(area.holds(&sign, MARGIN), "{sign:?} in {area:?}");
                        assert!(!sign.overlaps(&place.cell()), "{sign:?}");
                        assert!(!sign.overlaps(&macos_question(area)), "{sign:?}");
                        assert!(taken.iter().all(|card| !sign.overlaps(card)), "{sign:?}");
                    }
                }
            }
        }
    }
}
