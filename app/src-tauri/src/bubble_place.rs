//! Where the native bubble is kept (spec 391, slice 6, R-9, R-11): the place and edge the owner
//! left it at, saved for each screen arrangement and used after a restart, and the usable areas
//! it is kept inside, clear of an auto-hidden Dock's band. Pure, so each rule is tested without a
//! screen; `native_bubble::mac` reads the screens and the file.

use std::collections::BTreeMap;

use hyperme_core::geometry::{self, Edge, Place, Point, Rect};
use serde::{Deserialize, Serialize};

/// The file in the app's data folder that holds the saved places.
pub const FILE: &str = "bubble-place.json";

/// A screen arrangement: the screens' full frames, in order, rounded to the point. Two
/// arrangements with the same screens in the same places are the same arrangement, whatever the
/// Dock or the menu bar take from them (reviews of PR 456).
pub fn arrangement(frames: &[Rect]) -> String {
    frames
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

/// One saved place: the screen it was on (its index in the arrangement), its edge and the
/// top-left of its cell.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Saved {
    screen: usize,
    edge: SavedEdge,
    x: f64,
    y: f64,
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
    #[cfg_attr(
        not(target_os = "macos"),
        expect(dead_code, reason = "used by the macOS app only")
    )]
    pub const fn empty() -> Places {
        Places(BTreeMap::new())
    }

    /// The places in the file; none when it is missing or not ours. Each entry is read on its
    /// own, so one bad entry (a newer build's, a hand edit, a number that is not finite) drops
    /// only itself.
    pub fn parse(text: &str) -> Places {
        let entries: BTreeMap<String, serde_json::Value> =
            serde_json::from_str(text).unwrap_or_default();
        Places(
            entries
                .into_iter()
                .filter_map(|(key, value)| {
                    let saved: Saved = serde_json::from_value(value).ok()?;
                    (saved.x.is_finite() && saved.y.is_finite()).then_some((key, saved))
                })
                .collect(),
        )
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_owned())
    }

    /// Remembers `place` on screen `screen` for the arrangement of `frames` (R-9).
    pub fn put(&mut self, frames: &[Rect], screen: usize, place: Place) {
        self.0.insert(
            arrangement(frames),
            Saved {
                screen,
                edge: place.edge.into(),
                x: place.origin.x,
                y: place.origin.y,
            },
        );
    }

    /// Forgets the place of the arrangement of `frames` (R-11, Reset position).
    pub fn forget(&mut self, frames: &[Rect]) {
        self.0.remove(&arrangement(frames));
    }

    /// Where the bubble goes for the arrangement of `frames` with today's usable `areas` (same
    /// order), or `None` when nothing was saved for it (R-9). The saved place is dropped again
    /// into its screen's usable area as it is now (`geometry::drop_at`, #590): a place 12 pt
    /// inside, an older build's edge place included, comes back as itself, and one the
    /// Dock or the menu bar now overlaps, or a hand edit put off screen, moves only as far as
    /// needed to be 12 pt inside it, never onto an edge.
    pub fn place_for(&self, frames: &[Rect], areas: &[Rect]) -> Option<(usize, Place)> {
        let saved = self.0.get(&arrangement(frames))?;
        let area = *areas.get(saved.screen)?;
        let cell = Place {
            edge: saved.edge.into(),
            origin: Point {
                x: saved.x,
                y: saved.y,
            },
        }
        .cell();
        geometry::drop_at(cell.centre(), &[area]).map(|(_, place)| (saved.screen, place))
    }
}

/// The tallest menu bar, on a screen with a camera notch (37 pt), plus a point. With the menu
/// bar set to hide, macOS gives the whole screen top to the usable area, and a bubble there
/// would sit under the menu bar when it slides down. The notch's own height cannot be read off
/// the main thread, so the tallest is kept clear on every screen.
pub const MENU_BAR_BAND: f64 = 38.0;

/// The usable areas with an auto-hidden menu bar's band kept out at the top of every screen.
/// A menu bar that stays shown is already outside the usable area, so nothing changes.
pub fn clear_of_menu_bar(frames: &[Rect], areas: &[Rect], hides: bool) -> Vec<Rect> {
    let mut out = areas.to_vec();
    if !hides {
        return out;
    }
    for (area, frame) in out.iter_mut().zip(frames) {
        let top = area.y.max(frame.y + MENU_BAR_BAND);
        area.height = (area.bottom() - top).max(0.0);
        area.y = top;
    }
    out
}

/// Writes `text` to `path` atomically: a temporary file beside it, renamed over it, so a crash
/// or a second writer never leaves half a file.
pub fn write_atomically(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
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

impl Dock {
    /// The Dock's icon size as it may grow under the pointer: magnified icons reach `large`.
    pub fn tile_with_magnification(tile: f64, magnification: bool, large: Option<f64>) -> f64 {
        match large {
            Some(large) if magnification && large.is_finite() => tile.max(large),
            _ => tile,
        }
    }
}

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

    /// The screens' full frames for `small()` and `large()`.
    fn small_frame() -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width: 1512.0,
            height: 982.0,
        }
    }

    fn large_frame() -> Rect {
        Rect {
            x: 1512.0,
            y: 0.0,
            width: 1920.0,
            height: 1080.0,
        }
    }

    /// AC-4, R-9: a place saved for one arrangement comes back for it (after a restart: through
    /// the file), and not for another.
    #[test]
    fn a_place_is_saved_per_screen_arrangement() {
        let one = [small_frame()];
        let two = [small_frame(), large_frame()];
        let mut places = Places::default();
        places.put(&one, 0, top_left_of_small());
        let reread = Places::parse(&places.to_json());
        assert_eq!(reread, places);
        assert_eq!(
            reread.place_for(&one, &[small()]),
            Some((0, top_left_of_small()))
        );
        assert_eq!(reread.place_for(&two, &[small(), large()]), None);

        let right_of_large = Place {
            edge: Edge::Right,
            origin: Point {
                x: 1512.0 + 1920.0 - 12.0 - geometry::CELL,
                y: 500.0,
            },
        };
        places.put(&two, 1, right_of_large);
        assert_eq!(
            places.place_for(&two, &[small(), large()]),
            Some((1, right_of_large))
        );
        assert_eq!(
            places.place_for(&one, &[small()]),
            Some((0, top_left_of_small()))
        );
    }

    /// Reviews of PR 456: the arrangement is the screens, not what the Dock or the menu bar
    /// leave of them. With a bigger Dock the same arrangement keeps its place, moved up just out
    /// of the Dock (#590 AC-3: kept inside, 12 pt above the Dock).
    #[test]
    fn a_dock_change_keeps_the_place_inside_the_new_area() {
        let one = [small_frame()];
        let bottom_right = Place {
            edge: Edge::Bottom,
            origin: Point {
                x: 1512.0 - 12.0 - geometry::CELL,
                y: small().bottom() - 12.0 - geometry::CELL,
            },
        };
        let mut places = Places::default();
        places.put(&one, 0, bottom_right);
        let bigger_dock = Rect {
            height: small().height - 40.0,
            ..small()
        };
        let (index, place) = places.place_for(&one, &[bigger_dock]).unwrap();
        assert_eq!(index, 0);
        assert_eq!(place.edge, Edge::Bottom);
        assert_eq!(place.origin.x, bottom_right.origin.x);
        assert_eq!(place.cell().bottom(), bigger_dock.bottom() - 12.0);
    }

    /// #590 AC-3: a place in the middle of the screen is saved for the arrangement and comes
    /// back exactly there after a restart (through the file), with its edge; the file still
    /// carries `edge`, so an older build can read it.
    #[test]
    fn a_mid_screen_place_is_saved_and_restored() {
        let one = [small_frame()];
        let (_, middle) = geometry::drop_at(small().centre(), &[small()]).unwrap();
        let mut places = Places::default();
        places.put(&one, 0, middle);
        let json = places.to_json();
        let entry: serde_json::Value = serde_json::from_str(&json).unwrap();
        let entry = &entry[arrangement(&one)];
        assert_eq!(entry["edge"], "bottom");
        assert!(serde_json::from_value::<Saved>(entry.clone()).is_ok());
        let reread = Places::parse(&json);
        assert_eq!(reread.place_for(&one, &[small()]), Some((0, middle)));
        assert_eq!(middle.cell().centre(), small().centre());
    }

    /// #590 AC-3: a file written by an older build, which snapped every place onto an edge,
    /// still loads to the same cell: on an edge it is the same place and edge; clamped into a
    /// corner as a left-edge place, it is the same cell, its edge now the corner's tie (bottom).
    #[test]
    fn an_older_builds_edge_places_load_to_the_same_cell() {
        let key = arrangement(&[small_frame()]);
        let left = format!(r#"{{"{key}":{{"screen":0,"edge":"left","x":12,"y":300}}}}"#);
        let (_, place) = Places::parse(&left)
            .place_for(&[small_frame()], &[small()])
            .unwrap();
        assert_eq!(
            place,
            Place {
                edge: Edge::Left,
                origin: Point { x: 12.0, y: 300.0 },
            }
        );
        let bottom_y = small().bottom() - geometry::MARGIN - geometry::CELL;
        let corner = format!(r#"{{"{key}":{{"screen":0,"edge":"left","x":12,"y":{bottom_y}}}}}"#);
        let (_, place) = Places::parse(&corner)
            .place_for(&[small_frame()], &[small()])
            .unwrap();
        assert_eq!(
            place.origin,
            Point {
                x: 12.0,
                y: bottom_y
            }
        );
        assert_eq!(place.edge, Edge::Bottom);
    }

    /// R-11: Reset position forgets the arrangement's place only.
    #[test]
    fn reset_forgets_this_arrangement_only() {
        let one = [small_frame()];
        let two = [small_frame(), large_frame()];
        let mut places = Places::default();
        places.put(&one, 0, top_left_of_small());
        places.put(&two, 0, top_left_of_small());
        places.forget(&one);
        assert_eq!(places.place_for(&one, &[small()]), None);
        assert!(places.place_for(&two, &[small(), large()]).is_some());
    }

    /// A missing, broken or foreign file is no saved place; a bad entry drops only itself; a
    /// place edited off its screen is moved just inside it, and one mid-screen stays (#590
    /// AC-3); a screen index past the arrangement is no place.
    #[test]
    fn a_bad_file_never_puts_the_bubble_off_screen() {
        assert_eq!(Places::parse(""), Places::default());
        assert_eq!(Places::parse("not json"), Places::default());
        assert_eq!(Places::parse("[1,2]"), Places::default());
        let key = arrangement(&[small_frame()]);
        let text = format!(
            r#"{{"{key}":{{"screen":0,"edge":"left","x":"far","y":0}},"other":{{"screen":0,"edge":"top","x":5,"y":6}}}}"#
        );
        let places = Places::parse(&text);
        assert_eq!(places.place_for(&[small_frame()], &[small()]), None);
        assert_eq!(places.0.len(), 1, "the good entry stays");

        let corner = Point {
            x: small().x + geometry::MARGIN,
            y: small().bottom() - geometry::MARGIN - geometry::CELL,
        };
        for ((x, y), want) in [
            ((-400.0, 5000.0), corner),
            ((700.0, 400.0), Point { x: 700.0, y: 400.0 }),
        ] {
            let text = format!(r#"{{"{key}":{{"screen":0,"edge":"left","x":{x},"y":{y}}}}}"#);
            let (index, place) = Places::parse(&text)
                .place_for(&[small_frame()], &[small()])
                .unwrap();
            assert_eq!(index, 0);
            assert!(small().holds(&place.cell(), geometry::MARGIN - 1e-9));
            assert_eq!(place.origin, want, "({x}, {y})");
        }
        let text = format!(r#"{{"{key}":{{"screen":3,"edge":"left","x":12,"y":300}}}}"#);
        assert_eq!(
            Places::parse(&text).place_for(&[small_frame()], &[small()]),
            None
        );
    }

    /// Arrangements are told apart by their screens' frames, rounded to the point.
    #[test]
    fn arrangements_are_named_by_their_screens() {
        assert_eq!(arrangement(&[small_frame()]), "0,0,1512x982");
        assert_eq!(
            arrangement(&[small_frame(), large_frame()]),
            "0,0,1512x982;1512,0,1920x1080"
        );
        let nudged = Rect {
            x: 0.2,
            ..small_frame()
        };
        assert_eq!(arrangement(&[nudged]), arrangement(&[small_frame()]));
    }

    /// Review of PR 456: a menu bar set to hide gets its band kept clear at the top of every
    /// screen; one that stays shown is already out of the usable area.
    #[test]
    fn an_auto_hidden_menu_bar_is_kept_clear() {
        let whole = frame();
        let clear = clear_of_menu_bar(&[whole], &[whole], true);
        assert_eq!(clear[0].y, MENU_BAR_BAND);
        assert_eq!(clear[0].bottom(), whole.bottom());
        let place = geometry::drop_at(Point { x: 700.0, y: 0.0 }, &clear)
            .unwrap()
            .1;
        assert_eq!(place.origin.y, MENU_BAR_BAND + geometry::MARGIN);
        // The second screen's top too.
        let clear = clear_of_menu_bar(&[whole, large_frame()], &[whole, large()], true);
        assert_eq!(clear[1].y, MENU_BAR_BAND);
        assert_eq!(
            clear_of_menu_bar(&[whole], &[small()], false),
            vec![small()]
        );
        assert_eq!(
            clear_of_menu_bar(&[whole], &[small()], true)[0].y,
            MENU_BAR_BAND
        );
    }

    /// Review of PR 456: the file is replaced whole, through a temporary file that does not stay.
    #[test]
    fn the_places_file_is_written_atomically() {
        let dir = std::env::temp_dir().join(format!("hyperme-bubble-place-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        write_atomically(&path, "{\"a\":1}").unwrap();
        write_atomically(&path, "{}").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
        assert!(!path.with_extension("json.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Reviews of PR 456: with magnification on, the band is as tall as the magnified icons.
    #[test]
    fn magnified_icons_widen_the_band() {
        assert_eq!(Dock::tile_with_magnification(50.0, true, Some(96.0)), 96.0);
        assert_eq!(Dock::tile_with_magnification(50.0, false, Some(96.0)), 50.0);
        assert_eq!(Dock::tile_with_magnification(50.0, true, None), 50.0);
        assert_eq!(Dock::tile_with_magnification(50.0, true, Some(30.0)), 50.0);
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
