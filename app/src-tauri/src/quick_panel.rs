//! The native quick panel's events, from Swift to Rust (spec 1049, section 7.2). One callback
//! carries every event as a kind byte and, for those that need it, UTF-8 JSON; [`decode`] turns
//! the two into a [`PanelEvent`] or says why it cannot. Pure, so it builds and is tested on every
//! platform (R-16).
//!
//! Slice 1 has no panel: the rig's `POST /rig/panel/<kind>` (`rig.rs`) decodes what an end to
//! end test sends with this function and answers that no panel took it. Slice 2's Swift callback
//! sends the same bytes through the same function, and the panel's handler takes the result.

use hyperme_core::geometry::PanelSide;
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
}
