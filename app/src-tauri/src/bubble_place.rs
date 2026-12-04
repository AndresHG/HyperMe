//! Where the native bubble is kept (spec 391, slice 6, R-9, R-11): the place and edge the owner
//! left it at, saved for each screen arrangement and used after a restart, and the usable areas
//! it snaps in, kept clear of an auto-hidden Dock's band. Pure, so each rule is tested without a
//! screen; `native_bubble::mac` reads the screens and the file.

use std::collections::BTreeMap;

use hyperme_core::geometry::{self, Edge, Place, Point, Rect};
use serde::{Deserialize, Serialize};

/// The file in the app's data folder that holds the saved places.
pub const FILE: &str = "bubble-place.json";

/// A screen arrangement: its usable areas, in order, rounded to the point. Two arrangements with
/// the same screens in the same places are the same arrangement.
pub fn arrangement(areas: &[Rect]) -> String {
    areas
        .iter()
        .map(|a| {
            format!(
                "{},{},{}x{}",
                a.x.round(),
                a.y.round(),
                a.width.round(),
                a.height.round()
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// One saved place: the bubble's edge, the top-left of its cell and the usable area it was on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Saved {
    edge: SavedEdge,
    x: f64,
    y: f64,
    area: [f64; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SavedEdge {
    Bottom,
    Top,
    Left,
    Right,
}

impl From<Edge> for SavedEdge {
    fn from(edge: Edge) -> Self {
        match edge {
            Edge::Bottom => SavedEdge::Bottom,
            Edge::Top => SavedEdge::Top,
            Edge::Left => SavedEdge::Left,
            Edge::Right => SavedEdge::Right,
        }
    }
}

impl From<SavedEdge> for Edge {
    fn from(edge: SavedEdge) -> Self {
        match edge {
            SavedEdge::Bottom => Edge::Bottom,
            SavedEdge::Top => Edge::Top,
            SavedEdge::Left => Edge::Left,
            SavedEdge::Right => Edge::Right,
        }
    }
}

/// The saved places, one per screen arrangement.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Places(BTreeMap<String, Saved>);

impl Places {
    /// No saved place.
    pub const fn empty() -> Places {
        Places(BTreeMap::new())
    }

    /// The places in the file; none when it is missing or not ours. A place that is not a finite
    /// number is dropped.
    pub fn parse(text: &str) -> Places {
        let mut places: Places = serde_json::from_str(text).unwrap_or_default();
        places.0.retain(|_, s| {
            [s.x, s.y]
                .iter()
                .chain(s.area.iter())
                .all(|v| v.is_finite())
        });
        places
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Remembers `place` on `area` for the arrangement of `areas` (R-9).
    pub fn put(&mut self, areas: &[Rect], place: Place, area: Rect) {
        self.0.insert(
            arrangement(areas),
            Saved {
                edge: place.edge.into(),
                x: place.origin.x,
                y: place.origin.y,
                area: [area.x, area.y, area.width, area.height],
            },
        );
    }

    /// Forgets the place of the arrangement of `areas` (R-11, Reset position).
    pub fn forget(&mut self, areas: &[Rect]) {
        self.0.remove(&arrangement(areas));
    }

    /// Where the bubble goes for the arrangement of `areas` (R-9): its saved place, kept on its own
    /// screen by `geometry::restore` and inside that screen's usable area, or `None` when nothing
    /// was saved for it.
    pub fn place_for(&self, areas: &[Rect], main: usize) -> Option<(usize, Place)> {
        let saved = self.0.get(&arrangement(areas))?;
        let [x, y, width, height] = saved.area;
        let saved_area = Rect {
            x,
            y,
            width,
            height,
        };
        let place = Place {
            edge: saved.edge.into(),
            origin: Point {
                x: saved.x,
                y: saved.y,
            },
        };
        let (index, place) = geometry::restore(place, saved_area, areas, main)?;
        // A hand-edited file never puts the bubble off its screen: it is snapped there again.
        if areas[index].holds(&place.cell(), 0.0) {
            Some((index, place))
        } else {
            geometry::snap(place.cell().centre(), &areas[index..=index]).map(|(_, p)| (index, p))
        }
    }
}

/// Which side of the screen the Dock is on (`com.apple.dock` `orientation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSide {
    Bottom,
    Left,
    Right,
}

/// The Dock's settings that matter here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dock {
    pub side: DockSide,
    pub auto_hide: bool,
    /// The icons' size in points (`tilesize`).
    pub tile: f64,
}

/// What the Dock takes from the screen's edge when shown: its icons plus its own padding.
/// Measured on a 1512 × 982 pt screen, 4 December 2026: a 50 pt tile size reserved 72 pt.
pub const DOCK_PADDING: f64 = 22.0;

/// With the Dock hidden, macOS still keeps this much of the screen's edge out of the usable area
/// on the Dock's screen; a gap this size or smaller on the Dock's side says the Dock lives there.
const HIDDEN_DOCK_GAP: f64 = 8.0;

/// The usable areas with an auto-hidden Dock's band kept out (the bubble sits just below the
/// Dock's level, so a revealed Dock would cover it). `frames` are the screens' full frames, in
/// the same order and top-left points as `areas`. The band is taken from the screens whose usable
/// area stops just short of the frame on the Dock's side, or from `main` when none does. A Dock
/// that does not hide is already outside the usable area, so nothing changes.
pub fn clear_of_dock(
    frames: &[Rect],
    areas: &[Rect],
    main: usize,
    dock: Option<Dock>,
) -> Vec<Rect> {
    let mut out = areas.to_vec();
    let Some(dock) = dock.filter(|d| d.auto_hide && d.tile.is_finite() && d.tile > 0.0) else {
        return out;
    };
    let band = dock.tile + DOCK_PADDING;
    let gap = |frame: &Rect, area: &Rect| match dock.side {
        DockSide::Bottom => frame.bottom() - area.bottom(),
        DockSide::Left => area.x - frame.x,
        DockSide::Right => frame.right() - area.right(),
    };
    let hosts: Vec<usize> = (0..areas.len().min(frames.len()))
        .filter(|&i| {
            let g = gap(&frames[i], &areas[i]);
            g > 0.0 && g <= HIDDEN_DOCK_GAP
        })
        .collect();
    let hosts = if hosts.is_empty() && main < areas.len().min(frames.len()) {
        vec![main]
    } else {
        hosts
    };
    for i in hosts {
        let (frame, area) = (frames[i], &mut out[i]);
        match dock.side {
            DockSide::Bottom => {
                let bottom = area.bottom().min(frame.bottom() - band);
                area.height = (bottom - area.y).max(0.0);
            }
            DockSide::Left => {
                let left = area.x.max(frame.x + band);
                area.width = (area.right() - left).max(0.0);
                area.x = left;
            }
            DockSide::Right => {
                let right = area.right().min(frame.right() - band);
                area.width = (right - area.x).max(0.0);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two usable areas of AC-4: 1512 × 913 and 1920 × 1050 pt.
    fn small() -> Rect {
        Rect {
            x: 0.0,
            y: 25.0,
            width: 1512.0,
            height: 913.0,
        }
    }

    fn large() -> Rect {
        Rect {
            x: 1512.0,
            y: 0.0,
            width: 1920.0,
            height: 1050.0,
        }
    }

    fn top_left_of_small() -> Place {
        Place {
            edge: Edge::Top,
            origin: Point { x: 12.0, y: 37.0 },
        }
    }

    /// AC-4, R-9: a place saved for one arrangement comes back for it (after a restart: through
    /// the file), and not for another.
    #[test]
    fn a_place_is_saved_per_screen_arrangement() {
        let one = [small()];
        let two = [small(), large()];
        let mut places = Places::default();
        places.put(&one, top_left_of_small(), small());
        let reread = Places::parse(&places.to_json());
        assert_eq!(reread, places);
        assert_eq!(reread.place_for(&one, 0), Some((0, top_left_of_small())));
        assert_eq!(reread.place_for(&two, 0), None);

        let right_of_large = Place {
            edge: Edge::Right,
            origin: Point {
                x: 1512.0 + 1920.0 - 12.0 - geometry::CELL,
                y: 500.0,
            },
        };
        places.put(&two, right_of_large, large());
        assert_eq!(places.place_for(&two, 0), Some((1, right_of_large)));
        assert_eq!(places.place_for(&one, 0), Some((0, top_left_of_small())));
    }

    /// R-11: Reset position forgets the arrangement's place only.
    #[test]
    fn reset_forgets_this_arrangement_only() {
        let one = [small()];
        let two = [small(), large()];
        let mut places = Places::default();
        places.put(&one, top_left_of_small(), small());
        places.put(&two, top_left_of_small(), small());
        places.forget(&one);
        assert_eq!(places.place_for(&one, 0), None);
        assert!(places.place_for(&two, 0).is_some());
    }

    /// A missing, broken or foreign file is no saved place; a non-finite one is dropped; a place
    /// edited off its screen is snapped back onto it.
    #[test]
    fn a_bad_file_never_puts_the_bubble_off_screen() {
        assert_eq!(Places::parse(""), Places::default());
        assert_eq!(Places::parse("not json"), Places::default());
        assert_eq!(Places::parse("[1,2]"), Places::default());
        let key = arrangement(&[small()]);
        let text =
            format!(r#"{{"{key}":{{"edge":"left","x":1e999,"y":0,"area":[0,25,1512,913]}}}}"#);
        assert_eq!(Places::parse(&text), Places::default());

        let text =
            format!(r#"{{"{key}":{{"edge":"left","x":-400,"y":5000,"area":[0,25,1512,913]}}}}"#);
        let (index, place) = Places::parse(&text).place_for(&[small()], 0).unwrap();
        assert_eq!(index, 0);
        assert!(small().holds(&place.cell(), geometry::MARGIN - 1e-9));
    }

    /// Arrangements are told apart by their areas, rounded to the point.
    #[test]
    fn arrangements_are_named_by_their_areas() {
        assert_eq!(arrangement(&[small()]), "0,25,1512x913");
        assert_eq!(
            arrangement(&[small(), large()]),
            "0,25,1512x913;1512,0,1920x1050"
        );
        let nudged = Rect { x: 0.2, ..small() };
        assert_eq!(arrangement(&[nudged]), arrangement(&[small()]));
    }

    fn frame() -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1512.0,
            height: 982.0,
        }
    }

    fn dock(side: DockSide, auto_hide: bool) -> Option<Dock> {
        Some(Dock {
            side,
            auto_hide,
            tile: 50.0,
        })
    }

    /// An auto-hidden Dock at the bottom: macOS leaves 4 pt out of the usable area, and the
    /// bubble must stay above the 72 pt the revealed Dock takes.
    #[test]
    fn an_auto_hidden_docks_band_is_kept_clear() {
        let area = Rect {
            x: 0.0,
            y: 25.0,
            width: 1512.0,
            height: 982.0 - 25.0 - 4.0,
        };
        let clear = clear_of_dock(&[frame()], &[area], 0, dock(DockSide::Bottom, true));
        assert_eq!(clear[0].bottom(), 982.0 - 72.0);
        assert_eq!(clear[0].y, 25.0);
        // The bubble's bottom-centre place sits 12 pt above the band.
        let place = Place::bottom_centre(clear[0]);
        assert_eq!(place.cell().bottom(), 982.0 - 72.0 - geometry::MARGIN);
    }

    /// A Dock that stays shown is already outside the usable area; no Dock, nothing changes.
    #[test]
    fn a_shown_dock_or_none_changes_nothing() {
        let area = Rect {
            x: 0.0,
            y: 25.0,
            width: 1512.0,
            height: 982.0 - 25.0 - 72.0,
        };
        assert_eq!(
            clear_of_dock(&[frame()], &[area], 0, dock(DockSide::Bottom, false)),
            vec![area]
        );
        assert_eq!(clear_of_dock(&[frame()], &[area], 0, None), vec![area]);
    }

    /// A side Dock takes its band from that side, and only on the screen it lives on (the one
    /// whose usable area stops short on that side); with no such screen, from the main one.
    #[test]
    fn a_side_dock_takes_its_band_from_its_own_screen() {
        let left_area = Rect {
            x: 4.0,
            y: 25.0,
            width: 1508.0,
            height: 957.0,
        };
        let other_frame = large();
        let other_area = large();
        let clear = clear_of_dock(
            &[frame(), other_frame],
            &[left_area, other_area],
            0,
            dock(DockSide::Left, true),
        );
        assert_eq!(clear[0].x, 72.0);
        assert_eq!(clear[0].right(), 1512.0);
        assert_eq!(clear[1], other_area);

        let right_area = Rect {
            width: 1512.0 - 4.0,
            ..small()
        };
        let clear = clear_of_dock(&[frame()], &[right_area], 0, dock(DockSide::Right, true));
        assert_eq!(clear[0].right(), 1512.0 - 72.0);

        // No screen shows the hidden Dock's gap: the main screen keeps the band clear.
        let clear = clear_of_dock(
            &[other_frame, frame()],
            &[other_area, small()],
            1,
            dock(DockSide::Bottom, true),
        );
        assert_eq!(clear[0], other_area);
        assert_eq!(clear[1].bottom(), 982.0 - 72.0);
    }
}
