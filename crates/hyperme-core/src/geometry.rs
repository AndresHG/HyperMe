//! Where the bubble, the pill, the cards and the quick sheet go (spec 391, R-9, R-10, R-38,
//! R-39, R-41). Pure geometry in logical points, origin top-left and y growing down, as Tauri
//! reports monitors. No window, no platform code: the app asks these functions for frames and
//! applies them.
//!
//! For slice 3b, which saves the size: save it only after a real drag of the grip (`is_drag`),
//! so a click on the grip, on a screen where `fitted` shrank the sheet, never overwrites the
//! remembered size (R-41).

/// The bubble's panel cell; distances in spec 391 are to this cell. 60 pt since the owner asked for
/// a big orb of about 56 to 64 pt (3 December 2026); the 0.1 bead does not use it.
pub const CELL: f64 = 60.0;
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

/// The edge of the usable area the bubble sits on (R-9).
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

/// Where the bubble sits: its edge and the top-left of its cell.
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

/// How a shape grows from the bubble (R-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Growth {
    /// The pill and the cards take the bubble's place.
    InPlace,
    /// The sheet opens 8 pt beyond the bubble, leaving it showing.
    Beside,
}

/// The sheet's frame and the corner its grip is drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    pub frame: Rect,
    pub grip: Corner,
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

/// Where the bubble goes when let go with its centre at `centre` (R-9). Returns the index of the
/// screen it snapped to and its place there. `screens` are usable areas; `None` when empty.
///
/// The screen under the centre takes it, else the nearest screen. It goes to the nearest edge;
/// ties go to the bottom, then the top, then the left (so a corner tie with a side goes to the
/// bottom or top, and the exact centre to the bottom, where the bubble starts).
pub fn snap(centre: Point, screens: &[Rect]) -> Option<(usize, Place)> {
    let i = screens
        .iter()
        .position(|a| a.contains(centre))
        .or_else(|| {
            (0..screens.len()).min_by(|&a, &b| {
                screens[a]
                    .distance_to(centre)
                    .total_cmp(&screens[b].distance_to(centre))
            })
        })?;
    let a = screens[i];
    let c = Point {
        x: centre.x.clamp(a.x, a.right()),
        y: centre.y.clamp(a.y, a.bottom()),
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
    Some((i, place_on(a, edge, c)))
}

/// The bubble on `edge` of `area`, its centre as close to `c` along that edge as the margins allow.
fn place_on(area: Rect, edge: Edge, c: Point) -> Place {
    let half = CELL / 2.0;
    let along_x =
        c.x.min(area.right() - MARGIN - half)
            .max(area.x + MARGIN + half);
    let along_y =
        c.y.min(area.bottom() - MARGIN - half)
            .max(area.y + MARGIN + half);
    let origin = match edge {
        Edge::Bottom => Point {
            x: along_x - half,
            y: area.bottom() - MARGIN - CELL,
        },
        Edge::Top => Point {
            x: along_x - half,
            y: area.y + MARGIN,
        },
        Edge::Left => Point {
            x: area.x + MARGIN,
            y: along_y - half,
        },
        Edge::Right => Point {
            x: area.right() - MARGIN - CELL,
            y: along_y - half,
        },
    };
    Place { edge, origin }
}

/// Puts a remembered place back on screen (R-9): on its own screen if that usable area is still
/// there, else at the bottom centre of `screens[main]` (or the first screen if `main` is out of
/// range). Returns the index of the screen with the place, as `snap` does, so the place is always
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

/// The corner of the sheet the grip goes in for a bubble at `place` (R-38): on the far side, and
/// of its two corners the one toward the larger part of the screen.
///
/// "At the centre" allows a small tolerance, so rounding on fractional areas never moves the grip
/// of a bubble at the bottom centre.
pub fn grip_corner(place: Place, area: Rect) -> Corner {
    const EPS: f64 = 1e-6;
    let cc = place.cell().centre();
    let ac = area.centre();
    let right_half = cc.x >= ac.x - EPS;
    let lower_half = cc.y >= ac.y - EPS;
    match place.edge {
        Edge::Bottom if right_half => Corner::TopLeft,
        Edge::Bottom => Corner::TopRight,
        Edge::Top if right_half => Corner::BottomLeft,
        Edge::Top => Corner::BottomRight,
        Edge::Left if lower_half => Corner::TopRight,
        Edge::Left => Corner::BottomRight,
        Edge::Right if lower_half => Corner::TopLeft,
        Edge::Right => Corner::BottomLeft,
    }
}

/// The edge of the sheet facing the bubble, which never moves (R-38).
fn near_side(place: Place) -> f64 {
    let cell = place.cell();
    match place.edge {
        Edge::Bottom => cell.y - GAP,
        Edge::Top => cell.bottom() + GAP,
        Edge::Left => cell.right() + GAP,
        Edge::Right => cell.x - GAP,
    }
}

/// The smallest and largest sheet beside a bubble at `place` (R-39). Where even the smallest does
/// not fit, the minimum gives way to the room there is.
pub fn limits(place: Place, area: Rect) -> Limits {
    let max = room(place, area, Growth::Beside);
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
    Sheet {
        frame: grow_from(place, area, fitted(saved, place, area), Growth::Beside),
        grip: grip_corner(place, area),
    }
}

/// The sheet while its grip is dragged to `pointer` (R-38, R-39). The edge facing the bubble
/// stays put and the far edge follows the pointer. Along the bubble's edge the sheet grows evenly
/// on both sides; once the side away from the grip meets the margin, the grip's side takes the
/// rest. The grip stays under the pointer until a limit stops it.
pub fn resize(place: Place, area: Rect, pointer: Point) -> Sheet {
    let grip = grip_corner(place, area);
    let near = near_side(place);
    let cc = place.cell().centre();
    // Along the bubble's edge: the length that puts the grip's side under the pointer.
    let along = |c: f64, p: f64, lo: f64, hi: f64, grip_low: bool| {
        let (lo, hi) = (lo + MARGIN, hi - MARGIN);
        if grip_low {
            (2.0 * (c - p)).min(hi - p)
        } else {
            (2.0 * (p - c)).min(p - lo)
        }
    };
    let grip_left = matches!(grip, Corner::TopLeft | Corner::BottomLeft);
    let grip_top = matches!(grip, Corner::TopLeft | Corner::TopRight);
    let wanted = match place.edge {
        Edge::Bottom => Size {
            width: along(cc.x, pointer.x, area.x, area.right(), grip_left),
            height: near - pointer.y,
        },
        Edge::Top => Size {
            width: along(cc.x, pointer.x, area.x, area.right(), grip_left),
            height: pointer.y - near,
        },
        Edge::Left => Size {
            width: pointer.x - near,
            height: along(cc.y, pointer.y, area.y, area.bottom(), grip_top),
        },
        Edge::Right => Size {
            width: near - pointer.x,
            height: along(cc.y, pointer.y, area.y, area.bottom(), grip_top),
        },
    };
    let size = clamp_size(wanted, limits(place, area));
    Sheet {
        frame: grow_from(place, area, size, Growth::Beside),
        grip,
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

    fn snap_on(area: Rect, centre: Point) -> Place {
        snap(centre, &[area]).expect("one screen").1
    }

    fn assert_close(a: f64, b: f64, what: &str) {
        assert!((a - b).abs() < 1e-6, "{what}: {a} != {b}");
    }

    /// Every snapped bubble is 12 pt in from its edge and at least 12 pt from the edges beside it.
    fn assert_snapped(area: Rect, place: Place) {
        assert!(
            area.holds(&place.cell(), MARGIN),
            "{place:?} inside {area:?}"
        );
        let c = place.cell();
        match place.edge {
            Edge::Bottom => assert_close(c.bottom(), area.bottom() - MARGIN, "bottom"),
            Edge::Top => assert_close(c.y, area.y + MARGIN, "top"),
            Edge::Left => assert_close(c.x, area.x + MARGIN, "left"),
            Edge::Right => assert_close(c.right(), area.right() - MARGIN, "right"),
        }
    }

    /// Places on every edge, in every corner and at the centre, for the given area.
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
        ]
        .into_iter()
        .map(|p| snap_on(area, p))
        .collect()
    }

    // ---- AC-4: snapping (R-8, R-9, R-11) ----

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

    /// AC-4: let go near the middle of each edge, the bubble snaps to that edge, 12 pt in.
    #[test]
    fn the_bubble_snaps_to_the_nearest_edge() {
        for area in AC4_AREAS {
            let c = area.centre();
            let cases = [
                (pt(c.x + 40.0, area.bottom() - 60.0), Edge::Bottom),
                (pt(c.x - 40.0, area.y + 60.0), Edge::Top),
                (pt(area.x + 60.0, c.y + 30.0), Edge::Left),
                (pt(area.right() - 60.0, c.y - 30.0), Edge::Right),
            ];
            for (p, edge) in cases {
                let place = snap_on(area, p);
                assert_eq!(place.edge, edge, "{p:?} on {area:?}");
                assert_snapped(area, place);
                // Along the edge the bubble stays where it was let go.
                let cc = place.cell().centre();
                match edge {
                    Edge::Bottom | Edge::Top => assert_close(cc.x, p.x, "along"),
                    Edge::Left | Edge::Right => assert_close(cc.y, p.y, "along"),
                }
            }
        }
    }

    /// AC-4: in a corner the nearer edge wins; on a tie with a side, bottom or top wins (R-9).
    #[test]
    fn corners_snap_to_the_nearer_edge_and_ties_go_to_bottom_or_top() {
        for area in AC4_AREAS {
            let (l, r, t, b) = (area.x, area.right(), area.y, area.bottom());
            let cases = [
                // Exact ties with a side.
                (pt(l + 5.0, b - 5.0), Edge::Bottom),
                (pt(r - 5.0, b - 5.0), Edge::Bottom),
                (pt(l + 5.0, t + 5.0), Edge::Top),
                (pt(r - 5.0, t + 5.0), Edge::Top),
                // The nearer edge wins.
                (pt(l + 3.0, b - 9.0), Edge::Left),
                (pt(r - 3.0, b - 9.0), Edge::Right),
                (pt(l + 9.0, t + 3.0), Edge::Top),
                (pt(r - 3.0, t + 9.0), Edge::Right),
            ];
            for (p, edge) in cases {
                let place = snap_on(area, p);
                assert_eq!(place.edge, edge, "{p:?} on {area:?}");
                assert_snapped(area, place);
            }
            // In the corner it keeps 12 pt from the edge beside it too.
            let corner = snap_on(area, pt(l + 1.0, b - 1.0)).cell();
            assert_close(corner.x, l + MARGIN, "side margin");
        }
    }

    /// AC-4: let go at the centre, the bubble goes to the bottom (a tie between top and bottom
    /// goes to the bottom, where it started).
    #[test]
    fn the_centre_snaps_to_the_bottom() {
        for area in AC4_AREAS {
            let place = snap_on(area, area.centre());
            assert_eq!(place, Place::bottom_centre(area));
        }
    }

    /// AC-4: let go across two screens, the screen under the bubble's centre takes it.
    #[test]
    fn between_two_screens_the_screen_under_the_centre_wins() {
        let left_of_line = pt(LAPTOP.right() - 2.0, 400.0);
        let (i, place) = snap(left_of_line, &AREAS).unwrap();
        assert_eq!((i, place.edge), (0, Edge::Right));
        assert_snapped(LAPTOP, place);

        let on_line = pt(DESK.x, 400.0);
        let (i, place) = snap(on_line, &AREAS).unwrap();
        assert_eq!((i, place.edge), (1, Edge::Left));
        assert_snapped(DESK, place);
    }

    /// AC-4: let go off every screen, the nearest screen takes the bubble.
    #[test]
    fn off_every_screen_the_nearest_screen_takes_it() {
        // Below the desk screen (which ends at y 1050) and right of the laptop.
        let (i, place) = snap(pt(2000.0, 1070.0), &AREAS).unwrap();
        assert_eq!((i, place.edge), (1, Edge::Bottom));
        assert_snapped(DESK, place);
        assert_close(place.cell().centre().x, 2000.0, "along");

        // Far left of the laptop.
        let (i, place) = snap(pt(-300.0, 500.0), &AREAS).unwrap();
        assert_eq!((i, place.edge), (0, Edge::Left));
        assert_snapped(LAPTOP, place);

        // Above the laptop's top-left corner: clamped into the corner, then the tie rule.
        let (i, place) = snap(pt(-50.0, -50.0), &AREAS).unwrap();
        assert_eq!((i, place.edge), (0, Edge::Top));
        assert_snapped(LAPTOP, place);

        assert_eq!(snap(pt(0.0, 0.0), &[]), None);
    }

    /// AC-4: a saved place comes back on its screen; with that screen gone it falls back to the
    /// main screen's bottom centre (R-9, R-11).
    #[test]
    fn a_saved_place_for_a_missing_screen_falls_back_to_the_bottom_centre() {
        let saved = snap_on(DESK, pt(DESK.right() - 5.0, 300.0));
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

    /// AC-4: the sheet opens 8 pt beyond the bubble, away from its edge, never over it, inside
    /// the usable area.
    #[test]
    fn the_sheet_opens_eight_points_from_the_bubble() {
        for area in AC4_AREAS {
            for place in places(area) {
                let cell = place.cell();
                let s = sheet(place, area, SHEET_DEFAULT).frame;
                assert_eq!(s.size(), SHEET_DEFAULT, "{place:?}");
                assert!(area.holds(&s, MARGIN), "{s:?} in {area:?}");
                assert!(!s.overlaps(&cell));
                match place.edge {
                    Edge::Bottom => assert_close(cell.y - s.bottom(), GAP, "gap"),
                    Edge::Top => assert_close(s.y - cell.bottom(), GAP, "gap"),
                    Edge::Left => assert_close(s.x - cell.right(), GAP, "gap"),
                    Edge::Right => assert_close(cell.x - s.right(), GAP, "gap"),
                }
            }
        }
    }

    /// AC-4: from the default place the sheet sits centred above the bubble.
    #[test]
    fn from_the_bottom_centre_the_sheet_is_centred_above() {
        let place = Place::bottom_centre(LAPTOP);
        let s = sheet(place, LAPTOP, SHEET_DEFAULT).frame;
        // Cell at y 938 - 12 - CELL; sheet bottom 8 pt above it.
        assert_eq!(
            s,
            Rect {
                x: 546.0,
                y: 938.0 - MARGIN - CELL - GAP - 520.0,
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
            // Corner points tie with the side, so they snap to the bottom or top edge.
            let cases = [
                (pt(c.x, b - 1.0), Edge::Bottom, Corner::TopLeft), // bottom centre
                (pt(r - 1.0, b - 1.0), Edge::Bottom, Corner::TopLeft), // bottom-right corner
                (pt(l + 1.0, b - 1.0), Edge::Bottom, Corner::TopRight), // bottom-left corner
                (pt(c.x, t + 1.0), Edge::Top, Corner::BottomLeft), // top centre
                (pt(r - 1.0, t + 1.0), Edge::Top, Corner::BottomLeft), // top-right corner
                (pt(l + 1.0, t + 1.0), Edge::Top, Corner::BottomRight), // top-left corner
                (pt(l + 3.0, b - 9.0), Edge::Left, Corner::TopRight), // left edge, near bottom
                (pt(l + 1.0, c.y), Edge::Left, Corner::TopRight),  // left edge, middle
                (pt(l + 1.0, c.y + 100.0), Edge::Left, Corner::TopRight), // left edge, below
                (pt(l + 1.0, c.y - 100.0), Edge::Left, Corner::BottomRight), // left edge, above
                (pt(l + 3.0, t + 9.0), Edge::Left, Corner::BottomRight), // left edge, near top
                (pt(r - 3.0, b - 9.0), Edge::Right, Corner::TopLeft), // right edge, near bottom
                (pt(r - 1.0, c.y), Edge::Right, Corner::TopLeft),  // right edge, middle
                (pt(r - 1.0, c.y + 100.0), Edge::Right, Corner::TopLeft), // right edge, below
                (pt(r - 1.0, c.y - 100.0), Edge::Right, Corner::BottomLeft), // right edge, above
                (pt(r - 3.0, t + 9.0), Edge::Right, Corner::BottomLeft), // right edge, near top
            ];
            for (p, edge, corner) in cases {
                let place = snap_on(area, p);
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

    /// The edge of the sheet that faces the bubble.
    fn near_edge(place: Place, f: Rect) -> f64 {
        match place.edge {
            Edge::Bottom => f.bottom(),
            Edge::Top => f.y,
            Edge::Left => f.x,
            Edge::Right => f.right(),
        }
    }

    /// AC-18: during a drag the edge facing the bubble stays put, the sheet stays centred on
    /// the bubble along its edge, and the grip stays under the pointer.
    #[test]
    fn a_grip_drag_keeps_the_near_edge_and_the_centre() {
        for area in AREAS {
            let place = Place::bottom_centre(area);
            let open = sheet(place, area, SHEET_DEFAULT);
            let g = grip_point(open);
            for (dx, dy) in [(-30.0, -40.0), (20.0, 60.0), (-200.0, -100.0), (10.0, -5.0)] {
                let p = pt(g.x + dx, g.y + dy);
                let s = resize(place, area, p);
                assert_eq!(s.grip, open.grip);
                assert_close(
                    near_edge(place, s.frame),
                    near_edge(place, open.frame),
                    "near",
                );
                assert_close(s.frame.centre().x, place.cell().centre().x, "centred");
                let gp = grip_point(s);
                assert_close(gp.x, p.x, "grip x");
                assert_close(gp.y, p.y, "grip y");
            }
        }
    }

    /// AC-18: once one side meets the margin, the sheet grows on the other side only, with the
    /// grip still under the pointer.
    #[test]
    fn past_the_margin_the_other_side_takes_the_rest() {
        let area = LAPTOP;
        // Bubble near the bottom-left: grip top-right, the left side meets the margin first.
        let place = snap_on(area, pt(area.x + 200.0, area.bottom() - 2.0));
        assert_eq!(grip_corner(place, area), Corner::TopRight);
        let p = pt(900.0, 300.0);
        let s = resize(place, area, p);
        assert_close(s.frame.x, area.x + MARGIN, "left side at the margin");
        assert_close(s.frame.right(), p.x, "grip under pointer");
        assert_close(s.frame.y, p.y, "grip under pointer");
        assert_close(near_edge(place, s.frame), place.cell().y - GAP, "near");

        // Mirror: near the bottom-right, grip top-left, the right side holds at the margin.
        let place = snap_on(area, pt(area.right() - 200.0, area.bottom() - 2.0));
        assert_eq!(grip_corner(place, area), Corner::TopLeft);
        let p = pt(500.0, 300.0);
        let s = resize(place, area, p);
        assert_close(
            s.frame.right(),
            area.right() - MARGIN,
            "right side at the margin",
        );
        assert_close(s.frame.x, p.x, "grip under pointer");

        // A side edge: bubble high on the left edge, grip bottom-right; the top meets the margin.
        let place = snap_on(area, pt(area.x + 2.0, area.y + 150.0));
        assert_eq!(grip_corner(place, area), Corner::BottomRight);
        let p = pt(700.0, 800.0);
        let s = resize(place, area, p);
        assert_close(s.frame.y, area.y + MARGIN, "top at the margin");
        assert_close(s.frame.bottom(), p.y, "grip under pointer");
        assert_close(s.frame.right(), p.x, "grip under pointer");
        assert_close(s.frame.x, place.cell().right() + GAP, "near");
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
                // Into the bubble: the minimum.
                let small = resize(place, area, place.cell().centre());
                assert_eq!(small.frame.size(), SHEET_MIN, "{place:?}");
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
        let right = snap_on(LAPTOP, pt(LAPTOP.right() - 1.0, 400.0));
        assert_eq!(
            limits(right, LAPTOP).max,
            size(1512.0 - 12.0 - CELL - 8.0 - 12.0, 913.0 - 24.0)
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

    /// AC-18: a saved 1600 by 900 opens at 1488 by 821 on the laptop and 1600 by 900 on the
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

            let right = snap_on(area, pt(area.right() - 1.0, area.centre().y + 50.0));
            let s = sheet(right, area, saved);
            assert_eq!(s.grip, Corner::TopLeft);
            assert_close(s.frame.right(), right.cell().x - GAP, "left of the bubble");
            assert_eq!(s.frame.size(), saved);

            let high = snap_on(area, pt(area.right() - 1.0, area.y + 100.0));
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
        let right = snap_on(small, pt(419.0, 210.0));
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
}
