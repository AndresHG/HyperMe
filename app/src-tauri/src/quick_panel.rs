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
//! and the `hm_panel_*` functions, not used with `HYPERME_NATIVE_PANEL=0` (R-17a).

// Pure, and tested on every platform (R-16); outside macOS nothing but the tests calls it, since
// its callers are the `mac` glue.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use hyperme_core::geometry::{self, Follow, PanelSide, Place, Rect, Size};
#[cfg(target_os = "macos")]
use hyperme_platform::card_keys::CardKey;
use serde::{Deserialize, Serialize};

use crate::panel_chat::{self, Chat};
use crate::panel_dictations::{self, Act, Dictations};
use crate::panel_todo::{self, Do, TaskId, Todo};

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
    /// Every edit and caret move in the ask box (5.5).
    AskEdited(Edited),
    /// ↵ in the ask box; Rust owns what it does (7.6, [`ask_enter`]).
    AskSubmit(Submit),
    /// The ask box asks for the keyboard; Rust answers with `focus_box`.
    AskFocus,
    /// The box lost the cursor another way than Esc (⌘Tab).
    AskRelease,
    PointerOver(PointerOver),
    Resized(Resized),
    GripReset,
    /// After every placement Swift applied, a hop included.
    Placed(Placed),
    /// Esc in the ask box (5.4).
    AskEscape,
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

/// The ask box's text and caret after an edit, the caret a UTF-16 offset into the text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edited {
    pub text: String,
    pub caret: u32,
    /// The [`Ask::rev`] of the text it was typed on.
    pub rev: u32,
    /// Its number: Swift's edits count up ([`Ask::seen`]).
    pub n: u32,
}

/// ↵ in the ask box: its text, and whether the ↵ is a key repeat (a held ↵, NSEvent's
/// `isARepeat`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submit {
    pub text: String,
    pub repeat: bool,
    /// The [`Ask::rev`] of the text it was pressed on.
    pub rev: u32,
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
    /// The grip was let go: the size is remembered only then (5.3), one write per resize.
    pub done: bool,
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
    /// Hyper's frame at that moment, when the panel is Hyper's child: the two move together, so
    /// the pair says where the panel is whenever this is read, before or after Hyper's own events.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hyper: Option<Frame>,
}

impl Placed {
    /// The side as geometry names it; always `Some` for a decoded event.
    pub fn side(&self) -> Option<PanelSide> {
        side_named(&self.side)
    }
}

/// Each side with its name in `placed`, in the order of [`PanelSide::byte`].
const SIDE_NAMES: [(&str, PanelSide); 6] = [
    ("up_left", PanelSide::UpLeft),
    ("above", PanelSide::Above),
    ("up_right", PanelSide::UpRight),
    ("down_left", PanelSide::DownLeft),
    ("below", PanelSide::Below),
    ("down_right", PanelSide::DownRight),
];

fn side_named(name: &str) -> Option<PanelSide> {
    SIDE_NAMES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// The side's name as `placed` names it (the rig's panel notes, spec 1049 slice 6).
#[cfg(all(target_os = "macos", feature = "rig"))]
pub fn side_name(side: PanelSide) -> &'static str {
    SIDE_NAMES
        .iter()
        .find(|(_, s)| *s == side)
        .map_or("", |(n, _)| n)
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
    // 11 was `dismissed` (issue 1213): a click in another app comes through Hyper's own monitor.
    pub const ASK_ESCAPE: u8 = 12;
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
        kind::ASK_EDITED => {
            let edited: Edited = fields(bytes)?;
            if edited.caret > panel_chat::utf16_len(&edited.text) {
                return Err(Refused::Value("the caret is past the text"));
            }
            Ok(PanelEvent::AskEdited(edited))
        }
        kind::ASK_SUBMIT => Ok(PanelEvent::AskSubmit(fields(bytes)?)),
        kind::ASK_FOCUS => none(bytes, PanelEvent::AskFocus),
        kind::ASK_RELEASE => none(bytes, PanelEvent::AskRelease),
        kind::POINTER_OVER => Ok(PanelEvent::PointerOver(fields(bytes)?)),
        kind::RESIZED => {
            let resized: Resized = fields(bytes)?;
            // Zero or less is the pointer past the panel's other edge: the minimum (R-39).
            if !resized.w.is_finite() || !resized.h.is_finite() {
                return Err(Refused::Value("a size must be finite"));
            }
            Ok(PanelEvent::Resized(resized))
        }
        kind::GRIP_RESET => none(bytes, PanelEvent::GripReset),
        kind::PLACED => {
            let placed: Placed = fields(bytes)?;
            let whole = |f: &Frame| f.x.is_finite() && f.y.is_finite() && size(f.w) && size(f.h);
            if !whole(&placed.frame) || !placed.hyper.as_ref().is_none_or(whole) {
                return Err(Refused::Value(
                    "a frame must be finite, with a positive size",
                ));
            }
            if placed.side().is_none() {
                return Err(Refused::Value("no such side"));
            }
            Ok(PanelEvent::Placed(placed))
        }
        kind::ASK_ESCAPE => none(bytes, PanelEvent::AskEscape),
        other => Err(Refused::Kind(other)),
    }
}

// ---- Slice 2: the switch, the model, the geometry function and the panel's state ----

/// The native panel's window title (`QuickPanel.swift`, AC-1), as the reader finds it.
#[cfg(target_os = "macos")]
pub const TITLE: &str = "Quick panel";

/// R-17a: the environment variable whose `0` brings the web sheet back, until 0.4 removes both.
#[cfg(target_os = "macos")]
pub const SWITCH: &str = "HYPERME_NATIVE_PANEL";

/// R-17a: the native panel, unless the variable is exactly `0`.
pub fn switch_on(value: Option<&str>) -> bool {
    value != Some("0")
}

/// The panel model, version 1 (interface.md, "The model, version 1"). Swift decodes it with
/// `Codable` and reads every field; unknown fields are refused on both sides (AC-3). Every key
/// is always written, `null` when it has nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model {
    pub v: u8,
    pub tab: u8,
    /// The header's date, `Thursday 17 December` (frames A and C); Swift never formats it.
    pub date: String,
    pub tabs: Vec<TabHead>,
    pub rows: Vec<Row>,
    /// "n more in HyperMe" under To do's rows; a click sends `{"row_id":"more","action":"open"}`.
    pub more: Option<String>,
    /// "n done": today's done tasks, folded (5.7).
    pub done_line: Option<String>,
    /// The selected row's id: the selection is Rust's, hover is Swift's (5.4).
    pub selected: Option<String>,
    /// The GitHub offer, shown in the note line under its row (5.6).
    pub offer: Option<Offer>,
    /// The mail row whose ⋯ menu Swift shows now (⇧↵, 5.6).
    pub menu: Option<String>,
    /// The row whose "Remind me later" choices Swift shows now (specs/1291-alerts, R-20).
    pub remind: Option<Remind>,
    /// The row that "6 Pick a day and time" asks about: the ask box is its field, with a button
    /// for a calendar whose day goes back as `day:YYYY-MM-DD` on this row (R-21).
    pub pick: Option<String>,
    /// The panel keys are held (5.4); false once the first key typed into the app in front let
    /// them go, when Swift fades the selection and shows "Click to choose".
    pub held: bool,
    pub empty: String,
    /// The red line: why an action failed (up to two lines), or that To do could not be read.
    pub note: Option<String>,
    /// The note says To do could not be read: Swift shows Retry beside it (7.6). False on a
    /// failed action's note and with no note.
    pub retry: bool,
    /// The quiet line under the rows, in the secondary label colour: "The GitHub issue is still
    /// closed." after ⌘Z took back a tick whose issue the offer's Yes closed (5.6).
    pub info: Option<String>,
    /// Chat's turns and lines, on the Chat tab only (`null` on the others).
    pub chat: Option<panel_chat::ChatModel>,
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

/// A row (5.6; interface.md, "The model, version 1"). Its accessibility id is `row:` + `id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// `<kind>:<id>`: `event:next`, `waiting:connector:<account>`, `task:12`, `mail:14`.
    pub id: String,
    /// `event`, `waiting`, `task` or `mail`.
    pub kind: String,
    /// `calendar`, `approval`, `draft`, `rolled`, `dictionary`, `proposals`, `you`, `github`,
    /// `linear`, `mail` or `other`.
    pub icon: String,
    pub title: String,
    /// A mail row's sender, shown before its subject.
    pub sender: Option<String>,
    /// The short text on the right: `09:30`, `due 16:00`, `new`, `overdue`, a mail thread's age
    /// (`2 h`, `yesterday`); none on a waiting row.
    /// The event card shows it as its time, large on the left (frames A and C).
    pub note: Option<String>,
    /// The event card's line under its title: `in 1 h 30 min`, `now · until 10:00`; null on
    /// every other row.
    pub soon: Option<String>,
    /// The note is a warning: a task due today (`due 16:00`) or overdue. Swift draws it in the
    /// warning colour; every other note is grey.
    pub warn: bool,
    /// The row's buttons, in order: `join`, `review`, `done` and `remind`, or `reply`, `draft`,
    /// `more`.
    pub actions: Vec<String>,
    /// The done circle drawn filled.
    pub done: bool,
    /// When a put-off to-do comes back, at the row's end: `15:30`, `Thu 24, 09:00`
    /// (specs/1291-alerts, R-31). Swift draws the thin line above the first row that has it, and a
    /// click on such a row sends `remind`.
    pub back: Option<String>,
}

/// The choices of "Remind me later" on a row (specs/1291-alerts, R-20, R-31). Picking one sends
/// `remind:<key>`, `bring_back` or, for "6 Pick a day and time", `remind:6`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remind {
    pub row_id: String,
    /// Bring back now is among them: the row is below the thin line.
    pub bring_back: bool,
    pub choices: Vec<RemindItem>,
}

/// One choice: the digit that picks it, its words and when that is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemindItem {
    pub key: u8,
    pub label: String,
    pub at: String,
}

/// The GitHub offer under a ticked row (5.6): Yes and Not now send `offer_yes` and `offer_no`
/// with `row_id`; `keys` is whether ↵ answers it now (armed, and no key held while the tick ran).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub row_id: String,
    /// The short form that fits at 360 pt: "Close #350 in GitHub?" ([`panel_todo::short_question`]).
    pub question: String,
    /// The full question, "Close AndresHG/HyperMe#350 in GitHub too?": the offer's accessibility
    /// label and tooltip.
    pub full: String,
    pub keys: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub placeholder: String,
    pub text: String,
    /// The caret, a UTF-16 offset into `text`: where Rust put dictated words, or Swift's last.
    pub caret: u32,
    /// `idle`, `listening`, `writing` or `working`: where a dictation into the box is.
    pub phase: String,
    /// The line under the box: "", "Listening…" or "Writing…".
    pub line: String,
    /// Moves with each change Rust makes to `text` on its own ([`panel_chat::AskBox::rev`]):
    /// Swift draws a model with a new one and may take one with the same one for late.
    pub rev: u32,
    /// Swift's last edit in `text` ([`panel_chat::AskBox::seen`]): with a new `rev`, Swift puts
    /// what was typed after it on `text` (#1176).
    pub seen: u32,
}

/// The box while it asks when a to-do comes back (specs/1291-alerts, R-21).
pub const PICK_PLACEHOLDER: &str = "Thursday at 5, in 2 days";

/// "Pick a day and time" is over, with a time or without: the box has its own words again. Whether
/// it was open.
fn end_pick(todo: &mut Todo, chat: &mut Chat) -> bool {
    let Some(pick) = todo.pick.take() else {
        return false;
    };
    chat.ask.edited(pick.kept.0, pick.kept.1);
    chat.ask.rev = chat.ask.rev.wrapping_add(1);
    true
}

/// The panel closed (5.5, 5.7): the box empties and New is forgotten; an answer still coming keeps
/// going. A field for a day and time goes, with the words the box kept for after it.
fn end_box(todo: &mut Todo, chat: &mut Chat) {
    todo.pick = None;
    chat.closed();
}

/// Nothing the panel holds, open or closed, `has` what was forgotten (spec 12 R-130). A field for a day
/// goes with its to-do, or when the words that the box kept for after it have that.
fn forget(
    todo: &mut Todo,
    dictations: &mut Dictations,
    chat: &mut Chat,
    has: &dyn Fn(&str) -> bool,
) {
    let pick = todo.pick.as_ref();
    if pick.is_some_and(|pick| has(&pick.line) || has(&pick.kept.0)) {
        end_pick(todo, chat);
    }
    todo.forget(has);
    dictations.forget(has);
    chat.forget(has);
}

/// A question failed ([`Chat::ask_failed`]). While the box asks for a day and time, its words go back
/// to the box's own, which return when the field goes, and never into the field.
fn ask_failed(todo: &mut Todo, chat: &mut Chat, text: &str, thread: Option<i64>, why: String) {
    let Some(pick) = todo.pick.as_mut() else {
        return chat.ask_failed(text, thread, why);
    };
    let field = (
        std::mem::take(&mut chat.ask.text),
        chat.ask.caret,
        chat.ask.rev,
    );
    chat.ask
        .edited(std::mem::take(&mut pick.kept.0), pick.kept.1);
    chat.ask_failed(text, thread, why);
    pick.kept = (std::mem::take(&mut chat.ask.text), chat.ask.caret);
    chat.ask.edited(field.0, field.1);
    chat.ask.rev = field.2;
}

/// The model's version.
pub const MODEL_V: u8 = 1;

/// The model for tab `tab` with To do as `todo` shows it at `now_ms`, Dictations as
/// `dictations` holds it, and the keys `held` or not: To do's rows, lines, selection, offer and
/// menu only on To do; its count on its tab head always, and only when there is a number: a count
/// of 0 is not sent (5.7). Dictations' rows, selection and lines only on Dictations, and To do's
/// lines never there. Chat's turns and lines only on Chat (`chat`), and the ask box on every tab.
pub fn model(
    tab: u8,
    todo: &Todo,
    dictations: &Dictations,
    chat: &Chat,
    now_ms: u64,
    held: bool,
) -> Model {
    let head = |id: &str, title: &str, count: Option<u32>| TabHead {
        id: id.to_owned(),
        title: title.to_owned(),
        count,
    };
    let tab = tab.min(TABS - 1);
    let empty = match tab {
        1 => panel_chat::empty(),
        2 => panel_dictations::EMPTY,
        _ => crate::panel_todo::EMPTY,
    };
    let on = tab == 0;
    let chatted = tab == 1;
    let dictated = tab == 2;
    let pick = todo.pick.as_ref().filter(|_| on);
    Model {
        v: MODEL_V,
        tab,
        date: todo.list.date.clone(),
        tabs: vec![
            head(
                "tab:todo",
                "To do",
                Some(todo.list.count).filter(|&n| n > 0),
            ),
            head("tab:chat", "Chat", None),
            head("tab:dictations", "Dictations", None),
        ],
        rows: if on {
            todo.rows(now_ms).into_iter().map(|(r, _)| r).collect()
        } else if dictated {
            dictations.rows()
        } else {
            Vec::new()
        },
        more: todo.list.more.clone().filter(|_| on),
        done_line: todo.list.done_line.clone().filter(|_| on),
        selected: if dictated {
            dictations.selected_id()
        } else {
            todo.selected_id(now_ms).filter(|_| on)
        },
        offer: todo.offer_view(now_ms).filter(|_| on),
        menu: todo.menu.clone().filter(|_| on),
        remind: todo.remind_view(now_ms).filter(|_| on),
        pick: pick.map(|p| p.row_id.clone()),
        held,
        empty: empty.to_owned(),
        note: if dictated {
            dictations.note.clone()
        } else if chatted {
            chat.note.clone()
        } else {
            pick.and_then(|p| p.refused.clone())
                .or_else(|| todo.note.clone())
        }
        .or_else(|| chat.ask.failure.clone()),
        retry: if dictated {
            dictations.retry && dictations.note.is_some()
        } else if chatted {
            chat.retry && chat.note.is_some()
        } else {
            todo.retry && todo.note.is_some() && pick.is_none_or(|p| p.refused.is_none())
        },
        info: if dictated {
            dictations.info.clone()
        } else if chatted {
            chat.info.clone()
        } else {
            todo.info.clone()
        },
        chat: chatted.then(|| chat.view()),
        ask: Ask {
            placeholder: if pick.is_some() {
                PICK_PLACEHOLDER
            } else {
                "Ask Hyper"
            }
            .to_owned(),
            text: chat.ask.text.clone(),
            caret: chat.ask.caret,
            phase: chat.ask.phase.name().to_owned(),
            line: match pick {
                Some(p) if chat.ask.line.is_empty() => p.line.clone(),
                _ => chat.ask.line.clone(),
            },
            rev: chat.ask.rev,
            seen: chat.ask.seen,
        },
    }
}

/// What ↵ in the ask box does (7.6, spec 391 R-23).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enter {
    /// The box's text is asked (`sheet_ask`).
    Send,
    /// The box's dictation listens: ↵ ends it, as a second click on the microphone does, and
    /// its words land in the box and wait for another ↵.
    EndDictation,
    /// Nothing is sent.
    Wait,
}

/// R-14a, 7.6: ↵ in the box with the box's dictation at `phase`, as a key repeat or not, with a
/// dictation running (`dictating`, the runtime's `busy`: a dictation asked for whose first
/// phase has not come yet, or one ending), an ask on its way (`sending`), and the box's `text`.
/// A held ↵ counts once; ↵ while listening ends the dictation; ↵ while its words are written, a
/// question spoken into the box runs, before the first phase, while an ask is on its way, or
/// with nothing typed, sends nothing (the web box's `askKeys`, `QuickSheet.svelte:374`).
pub fn ask_enter(
    phase: panel_chat::Phase,
    repeat: bool,
    dictating: bool,
    sending: bool,
    text: &str,
) -> Enter {
    use panel_chat::Phase;
    if repeat {
        return Enter::Wait;
    }
    match phase {
        Phase::Listening => Enter::EndDictation,
        Phase::Writing | Phase::Working => Enter::Wait,
        Phase::Idle if dictating || sending || text.trim().is_empty() => Enter::Wait,
        Phase::Idle => Enter::Send,
    }
}

/// One display frame at 60 Hz: a streaming answer is drawn at most once in this long (AC-10).
pub const FRAME_MS: u64 = 16;

/// Coalesces a streaming answer's progress into model updates, at most one every [`FRAME_MS`]
/// (AC-10, R-22a): each change asks for the one draw that shows it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Coalesce {
    last: Option<u64>,
    queued: bool,
}

impl Coalesce {
    /// A change at `now_ms`: how long to wait before the draw that shows it, or `None` when a
    /// draw is queued already and will show it.
    pub fn changed(&mut self, now_ms: u64) -> Option<u64> {
        if self.queued {
            return None;
        }
        self.queued = true;
        Some(
            self.last
                .map_or(0, |last| (last + FRAME_MS).saturating_sub(now_ms)),
        )
    }

    /// The queued draw ran at `now_ms`; a change after it asks for the next one.
    pub fn drawn(&mut self, now_ms: u64) {
        self.queued = false;
        self.last = Some(now_ms);
    }
}

/// Whether ⇧↵ is the panel's now (5.6): only on To do with a mail row selected (its ⋯ menu) or a
/// to-do (its "Remind me later", specs/1291-alerts R-20). Otherwise the card-key holder lets it through to the app in front, as typed.
pub fn wants_shift_return(tab: u8, todo: &Todo, now_ms: u64) -> bool {
    tab == 0 && todo.menu_selected(now_ms)
}

/// [`wants_shift_return`] as the panel last drew it, read by the card-key holder at each key
/// (`card_keys::KeyGate`); false while the panel is closed.
pub static SHIFT_RETURN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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

/// `hm_panel_close`'s cause: nothing takes the panel's place, so it fades out (5.1).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const CLOSE_FADES: u8 = 0;
/// `hm_panel_close`'s cause: something shows in the panel's place (R-14b, R-11), so it goes at once.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const CLOSE_REPLACED: u8 = 1;

/// Whether a view (its kind) shows in the native panel's place, so the panel goes at once (R-14b):
/// a card or a pill state. An empty slot lets it fade, and the sheet is the panel opening again,
/// which takes over from the fade.
#[cfg(target_os = "macos")]
pub fn takes_place(view: Option<&str>) -> bool {
    view.is_some_and(|kind| kind != "idle" && kind != crate::sheet_panel::KIND)
}

/// The commands Rust sends the panel (interface.md, "Commands, Rust to Swift"), behind a trait so
/// the handler is tested with a fake on every platform. Frames are AppKit's. Only the Mac opens,
/// places and closes a panel, so elsewhere those methods are called by nothing but the tests.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub trait Renderer {
    fn geometry_context(&self, values: &[f64]);
    /// Draws `opening` in, unless it is no longer the panel that is open when this runs.
    fn open(&self, opening: u64, model: &[u8], frame: Frame, side: u8, parented: bool);
    fn update(&self, model: &[u8]);
    fn place(&self, frame: Frame, side: u8, hop: bool);
    fn close(&self, cause: u8);
    fn focus_box(&self, on: bool);
}

/// What the runtime does after the panel handled an event (it holds the view slot and the
/// keyboard's bookkeeping).
#[derive(Debug, Clone, PartialEq)]
pub enum Then {
    Nothing,
    /// A touch on the panel: its two quiet minutes start again (R-26).
    Touch,
    /// A touch that showed this tab: To do clears the ring and reads again (5.7).
    Tab(u8),
    /// A touch that runs a command Home uses (R-13).
    Todo(Do),
    /// A touch that runs a command Home's History uses on a dictation (R-12, R-13).
    Dictations(Act),
    /// A touch that runs a command Home's Chat uses (R-13): a copy, a link, Older, a read.
    Chat(panel_chat::Act),
    /// The box's text asked (`sheet_ask`), continuing `thread`: its question already shows on
    /// Chat (5.5).
    Ask {
        text: String,
        thread: Option<i64>,
    },
    /// ↵ while the box's dictation listens: it ends, as a second microphone click.
    EndDictation,
    /// A click on the box's microphone (spec 391 R-16, #1329): a dictation starts into the box,
    /// or the one it started ends; the runtime decides (`ask_mic`), as for the web box's.
    Dictate,
    /// Esc in the box: a dictation into it is cancelled, whatever its phase, and the keyboard goes
    /// back, as `QuickSheet.svelte`'s Esc does. The text is kept and the panel keys are held
    /// again, so a second Esc closes (5.4).
    Escape,
    /// ⌘↑ with no row of its own selected, or the header's "Open in HyperMe" and "n more in
    /// HyperMe": Home at the tab's place (spec 391 R-27; [`pop_out_to`]).
    PopOut,
    /// The ask box let go: the keyboard goes back as the web box's release does.
    Release,
    /// The panel lies on this side now: Hyper turns to it (spec 391 R-54).
    Turn(PanelSide),
    /// The grip moved or was reset (5.3): a touch, and the panel is placed at the size
    /// ([`Panel::resize`]), remembered when the grip is let go.
    Resize(Grip),
}

/// What the grip did (5.3, spec 391 R-38 to R-41).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grip {
    /// Dragged to the pointer's live size (`resized`); `done` on the mouse-up.
    Drag { size: Size, done: bool },
    /// A double-click: back to 420 by 520 (`grip_reset`).
    Reset,
}

/// Where a resize puts the panel, and the size to remember: only when the grip is let go or
/// reset, so a resize writes once, not on every frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resize {
    pub frame: Rect,
    pub side: PanelSide,
    pub save: Option<Size>,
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
    /// The panel keys are held (5.4): true on open, false once typing let them go.
    pub held: bool,
    pub tab: u8,
    /// Hyper's cell when the panel was last placed against it.
    pub cell: Rect,
    pub frame: Rect,
    pub side: PanelSide,
    /// The remembered size as of this opening (5.3, R-41): what the panel follows during a drag
    /// and grows back to, changed only when the grip is let go or reset.
    pub saved: Size,
    /// While the grip is dragged: Hyper's cell and the panel's frame when it was taken. Every size
    /// is laid from them, so the corner beside Hyper stays fixed whatever the way there (R-38).
    pub grip: Option<(Rect, Rect)>,
    /// Which opening of the panel this is: the generation of the view that opened it
    /// (`runtime::show_when`), so work started for one opening never acts on a later one (review
    /// of slice 2, items 2 and 7), and a close only on an older one (#1271).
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

/// The least a grip's drag shortens a side already shown short of its remembered length, in
/// points, to count as the user's choice: the grip's own size (`QuickPanel.swift`).
const CHOSEN_PT: f64 = 12.0;

/// One side of the size a drag of the grip leaves remembered (R-41): how long it is `now`. A side
/// that was shown shorter than its `saved` length for lack of room when the grip was taken
/// (`from`) keeps that length, unless the drag shortened it further, by `CHOSEN_PT` or down to the
/// `least` a panel may be: the room was not the user's choice (#1235).
fn chosen(saved: f64, from: f64, now: f64, least: f64) -> f64 {
    let lacked_room = from < saved - 0.5;
    let shortened = now <= from - CHOSEN_PT || (now <= least && now < from - 0.5);
    if lacked_room && !shortened {
        saved.max(now)
    } else {
        now
    }
}

/// Where a Draft that takes the panel's place opens (R-11): the panel's frame, unless Hyper is by
/// now at another cell than the one `panel` was placed against. A drop or Reset position moves
/// Hyper at once and the panel only when the glide is over; the Draft then opens beside Hyper,
/// as any card does (`None`, #1251). While Hyper is dragged the panel is the one that is right:
/// Hyper's place is kept at the drop. `hyper` is `None` while it is hidden.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn draft_frame(panel: &Panel, hyper: Option<Rect>) -> Option<Rect> {
    let moved =
        hyper.is_some_and(|h| (h.x - panel.cell.x).abs() > 0.5 || (h.y - panel.cell.y).abs() > 0.5);
    (!panel.parented || panel.dragging || !moved).then_some(panel.frame)
}

fn guard(slot: &std::sync::Mutex<Option<Panel>>) -> std::sync::MutexGuard<'_, Option<Panel>> {
    slot.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether opening `opening` is still the panel that is open: work of an opening held up until it
/// closed, or until a newer one opened, draws and changes nothing (#1271).
fn still_open(panel: Option<&Panel>, opening: u64) -> bool {
    panel.is_some_and(|p| p.open && p.opening == opening)
}

/// Closes the panel in `slot` for the view change `ended` that took the sheet away (#1271): only
/// a panel opened before it, so a close that comes late leaves a newer opening alone. Marking it
/// closed, `left` and queueing the commands (the box lets go, then the window goes with cause
/// `hides`; `None` leaves it on screen, R-11) are one step under `slot`: the window's commands
/// are in the order of the state, whatever thread opens it next. The commands `to` queues here
/// must not take `slot`: on the main thread they run at once. Returns the panel as it was.
pub fn close_in(
    slot: &std::sync::Mutex<Option<Panel>>,
    ended: u64,
    to: &impl Renderer,
    hides: Option<u8>,
    left: impl FnOnce(&Panel),
) -> Option<Panel> {
    let mut slot = guard(slot);
    let p = slot.as_mut().filter(|p| p.open && p.opening < ended)?;
    let dragging = p.dragging;
    p.open = false;
    p.dragging = false;
    p.pointer_over = false;
    left(p);
    to.focus_box(false);
    if let Some(cause) = hides {
        to.close(cause);
    }
    // Whether Hyper was being dragged is what `draft_frame` asks of it.
    Some(Panel { dragging, ..*p })
}

/// A panel in `slot` still fading out (`fading`, changed only with `slot` held) goes at once, as
/// something shows in its place (R-14b). Queued with `slot` held, as in [`close_in`]: a panel
/// opened before it stays, and one opened after comes after it (#1271).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn make_way_in(
    slot: &std::sync::Mutex<Option<Panel>>,
    fading: &std::sync::atomic::AtomicBool,
    to: &impl Renderer,
) {
    use std::sync::atomic::Ordering;
    let slot = guard(slot);
    if !slot.is_some_and(|p| p.open) && fading.swap(false, Ordering::SeqCst) {
        to.close(CLOSE_REPLACED);
    }
}

/// Opens the panel as opening `opening` in `slot` on `screen` (Hyper's place, `None` when
/// hidden, and the usable area) at the remembered size `saved`. `end_older` first closes a panel
/// still open from before ([`close_in`]), whose own close is late; a newer opening already there
/// is left alone (#1271). The panel is set first, then `still` (the view slot's check, taken
/// under the runtime's lock, never with `slot` held) says whether the sheet is still the slot's
/// view. A view that took the slot after the check finds the panel set and closes it; one that
/// took it before makes this undo the open, unless the panel was opened again meanwhile. Undoing
/// also takes a window off the screen that was still up for a Draft (R-11): that Draft's own
/// [`orders_out`] no longer does, once a later opening was set.
pub fn open_in(
    slot: &std::sync::Mutex<Option<Panel>>,
    screen: Option<(Option<Place>, Rect)>,
    opening: u64,
    saved: Size,
    to: &impl Renderer,
    end_older: impl FnOnce(),
    still: impl FnOnce() -> bool,
) -> Opened {
    let Some((place, area)) = screen else {
        return Opened::NoScreen;
    };
    // To do's rows come from the reads Home uses once it shows (`mac::open`); the tab it opens
    // on is set there too.
    let p = Panel {
        opening,
        ..Panel::opened(place, area, saved, 0)
    };
    end_older();
    {
        let mut slot = guard(slot);
        if slot.is_some_and(|q| q.opening > opening) {
            return Opened::Replaced;
        }
        *slot = Some(p);
    }
    if still() {
        return Opened::Open(p);
    }
    if let Some(q) = guard(slot)
        .as_mut()
        .filter(|q| q.open && q.opening == opening)
    {
        q.open = false;
        to.close(CLOSE_REPLACED);
    }
    Opened::Replaced
}

impl Panel {
    /// The panel as it opens on tab `tab` (R-10, R-14c): beside Hyper at `place`, or with Hyper
    /// hidden (`None`) where Hyper would rest, the bottom centre of `area`, with no parent.
    pub fn opened(place: Option<Place>, area: Rect, saved: Size, tab: u8) -> Panel {
        let parented = place.is_some();
        let place = place.unwrap_or_else(|| Place::bottom_centre(area));
        let sheet = geometry::sheet(place, area, saved);
        Panel {
            open: true,
            parented,
            dragging: false,
            pointer_over: false,
            held: true,
            tab: tab.min(TABS - 1),
            cell: place.cell(),
            frame: sheet.frame,
            side: sheet.side,
            saved,
            grip: None,
            opening: 0,
        }
    }

    /// The model as the panel draws it at `now_ms`, with To do, Dictations and Chat as they hold
    /// it.
    pub fn model(&self, todo: &Todo, dictations: &Dictations, chat: &Chat, now_ms: u64) -> Model {
        model(self.tab, todo, dictations, chat, now_ms, self.held)
    }

    /// The model `hm_panel_open` draws in a new opening's first frame (interface.md): nothing
    /// selected, no offer, menu or undo, and To do as this opening's `read` found it, never the
    /// last opening's rows (`None`: no read could be made before the open, so the last rows show
    /// until the read after it).
    pub fn opening_model(
        &self,
        todo: &mut Todo,
        (dictations, chat): (&Dictations, &Chat),
        read: Option<panel_todo::List>,
        asks: &[(TaskId, String)],
        now_ms: u64,
    ) -> Model {
        todo.opened();
        if let Some(list) = read {
            todo.read(list, now_ms);
        }
        todo.asks_when(asks, now_ms);
        self.model(todo, dictations, chat, now_ms)
    }

    /// Shows tab `n` (a click or ⌘1 to ⌘3): nothing selected and no offer, as the web sheet's
    /// tab switch (`QuickSheet.svelte:154`).
    fn show_tab(
        &mut self,
        n: u8,
        (todo, dictations, chat): (&mut Todo, &mut Dictations, &mut Chat),
        now_ms: u64,
        renderer: &dyn Renderer,
    ) -> Then {
        self.tab = n.min(TABS - 1);
        end_pick(todo, chat);
        todo.shown();
        dictations.shown();
        chat.shown();
        renderer.update(&model_bytes(&self.model(todo, dictations, chat, now_ms)));
        Then::Tab(self.tab)
    }

    /// What To do's answer `done` means for the runtime: a model to draw now, or a command.
    fn todo_then(
        &self,
        done: Do,
        (todo, dictations, chat): (&Todo, &Dictations, &Chat),
        now_ms: u64,
        renderer: &dyn Renderer,
    ) -> Then {
        match done {
            Do::Nothing => Then::Touch,
            Do::Draw => {
                renderer.update(&model_bytes(&self.model(todo, dictations, chat, now_ms)));
                Then::Touch
            }
            Do::PopOut => Then::PopOut,
            Do::Remind { .. } => {
                // The choices are gone from the model at once, so Swift opens them again when asked.
                renderer.update(&model_bytes(&self.model(todo, dictations, chat, now_ms)));
                Then::Todo(done)
            }
            other => Then::Todo(other),
        }
    }

    /// What Dictations' answer `act` means for the runtime: a model to draw now, or a command.
    fn dictations_then(
        &self,
        act: Act,
        (todo, dictations, chat): (&Todo, &Dictations, &Chat),
        now_ms: u64,
        renderer: &dyn Renderer,
    ) -> Then {
        match act {
            Act::Nothing => Then::Touch,
            Act::Draw => {
                renderer.update(&model_bytes(&self.model(todo, dictations, chat, now_ms)));
                Then::Touch
            }
            other => Then::Dictations(other),
        }
    }

    /// What Chat's answer `act` means for the runtime: a model to draw now, a question asked
    /// again (Retry after a failed ask, shown at once as the box's ↵ shows it), or a command.
    fn chat_then(
        &self,
        act: panel_chat::Act,
        (todo, dictations, chat): (&Todo, &Dictations, &mut Chat),
        now_ms: u64,
        renderer: &dyn Renderer,
    ) -> Then {
        use panel_chat::Act as ChatAct;
        match act {
            ChatAct::Nothing => Then::Touch,
            ChatAct::Draw => {
                renderer.update(&model_bytes(&self.model(todo, dictations, chat, now_ms)));
                Then::Touch
            }
            ChatAct::Ask { text, thread } => {
                // Retry asks the failed words again; what the box holds now stays, and so does
                // its `rev`: the text did not change, so a model from before a letter typed just
                // now is still taken for late (review of #1175).
                let held = (
                    std::mem::take(&mut chat.ask.text),
                    chat.ask.caret,
                    chat.ask.rev,
                );
                chat.asked(&text, thread);
                chat.ask.edited(held.0, held.1);
                chat.ask.rev = held.2;
                renderer.update(&model_bytes(&self.model(todo, dictations, chat, now_ms)));
                Then::Ask { text, thread }
            }
            other => Then::Chat(other),
        }
    }

    /// ↵ in the box (5.5, 7.6): its text, then [`ask_enter`]'s rule. A question shows at once
    /// on Chat as the last turn, "Thinking…", and the box empties; it continues the thread Chat
    /// shows only when asked from Chat (`QuickSheet.svelte`'s `continuing`).
    fn submit(
        &mut self,
        submit: &Submit,
        (todo, dictations, chat): (&mut Todo, &mut Dictations, &mut Chat),
        now_ms: u64,
        renderer: &dyn Renderer,
    ) -> Then {
        // Only a send takes Swift's words: ↵ that waits leaves the box's text and caret, so
        // dictated words land at the caret, and a late ↵ never brings a sent question back.
        // A ↵ pressed on text Rust has changed since sends nothing: those words were not on
        // screen yet, and the send would empty the box of them (#1176).
        let a = &chat.ask;
        let picking = todo.pick.is_some();
        // A question on its way does not hold the field's words back.
        let sending = a.sending && !picking;
        match ask_enter(a.phase, submit.repeat, a.dictating, sending, &submit.text) {
            Enter::Wait => Then::Touch,
            Enter::Send if submit.rev != a.rev => Then::Touch,
            Enter::EndDictation => Then::EndDictation,
            Enter::Send if picking => {
                let done = todo.pick_words(submit.text.trim());
                self.todo_then(done, (todo, dictations, chat), now_ms, renderer)
            }
            Enter::Send => {
                let text = submit.text.trim().to_owned();
                let thread = if self.tab == 1 {
                    chat.continuing()
                } else {
                    None
                };
                chat.asked(&text, thread);
                self.tab = 1;
                todo.shown();
                dictations.shown();
                renderer.update(&model_bytes(&self.model(todo, dictations, chat, now_ms)));
                Then::Ask { text, thread }
            }
        }
    }

    /// A panel key the card-key holder took, at `now_ms` (5.4): ⌘1 to ⌘3 show a tab, ⌘↑ opens
    /// Home, and the rest act on To do's or Dictations' rows, on the tab shown; on Chat they do
    /// nothing, and are still taken from the app in front (5.7). Nothing while closed.
    pub fn on_key(
        &mut self,
        key: PanelKey,
        (todo, dictations, chat): (&mut Todo, &mut Dictations, &mut Chat),
        now_ms: u64,
        renderer: &dyn Renderer,
    ) -> Then {
        if !self.open {
            return Then::Nothing;
        }
        match key {
            PanelKey::Tab(n) => self.show_tab(n, (todo, dictations, chat), now_ms, renderer),
            // Q-8: the selected row's own place, as its ⋯ Open in HyperMe or a double-click on a
            // dictation; the header's and "n more"'s clicks stay on the page (`todo_then`).
            PanelKey::PopOut => match pop_out_to(
                self.tab,
                todo.selected_target(now_ms).as_ref(),
                dictations.selected_dictation(),
            ) {
                PopOutTo::Row(id) => Then::Todo(Do::Open(id)),
                PopOutTo::Dictation(id) => Then::Dictations(Act::History(id)),
                // The place is the caller's: it fills it in while To do's state is held.
                PopOutTo::Waiting(row) => Then::Todo(Do::OpenWaiting { row, place: None }),
                PopOutTo::Page => Then::PopOut,
            },
            PanelKey::Todo(k) if self.tab == 0 => {
                let done = todo.key(k, now_ms);
                self.todo_then(done, (todo, dictations, chat), now_ms, renderer)
            }
            PanelKey::Todo(k) if self.tab == 2 => {
                let act = dictations.key(k);
                self.dictations_then(act, (todo, dictations, chat), now_ms, renderer)
            }
            PanelKey::Todo(_) => Then::Touch,
        }
    }

    /// Handles one event from the panel (AC-2). `take_cursor` is the runtime's own check and
    /// bookkeeping for the ask box (`sheet_panel::box_may_take_cursor`, `KeyHolder`); only when
    /// it allows does the box get the keyboard. An intent acts at `now_ms` on the tab shown:
    /// Dictations' `dictations` on Dictations, Chat's `chat` on Chat, To do's `todo` otherwise.
    /// The ask box's events act on `chat.ask` on every tab. Events while closed are dropped.
    pub fn on_event(
        &mut self,
        event: &PanelEvent,
        flip: f64,
        take_cursor: impl FnOnce() -> bool,
        (todo, dictations, chat, now_ms): (&mut Todo, &mut Dictations, &mut Chat, u64),
        renderer: &dyn Renderer,
    ) -> Then {
        if !self.open {
            return Then::Nothing;
        }
        match event {
            PanelEvent::Tab(tab) => {
                self.show_tab(tab.n, (todo, dictations, chat), now_ms, renderer)
            }
            // The box is on every tab, and so is its microphone.
            PanelEvent::Intent(intent) if intent.row_id == "ask" && intent.action == "dictate" => {
                Then::Dictate
            }
            PanelEvent::Intent(intent) if self.tab == 2 => {
                let act = dictations.intent(&intent.row_id, &intent.action);
                self.dictations_then(act, (todo, dictations, chat), now_ms, renderer)
            }
            PanelEvent::Intent(intent) if self.tab == 1 => {
                let act = chat.intent(&intent.row_id, &intent.action);
                self.chat_then(act, (todo, dictations, chat), now_ms, renderer)
            }
            PanelEvent::Intent(intent) => {
                let done = todo.intent(&intent.row_id, &intent.action, now_ms);
                if let Do::Pick(task) = done {
                    // The field is the ask box, by the same leave to take the keyboard.
                    let kept = (chat.ask.text.clone(), chat.ask.caret);
                    if take_cursor() && todo.pick_on(task, kept, now_ms) {
                        chat.ask.clear();
                        renderer.update(&model_bytes(&self.model(todo, dictations, chat, now_ms)));
                        renderer.focus_box(true);
                    }
                    return Then::Touch;
                }
                self.todo_then(done, (todo, dictations, chat), now_ms, renderer)
            }
            PanelEvent::AskFocus => {
                if take_cursor() {
                    renderer.focus_box(true);
                }
                Then::Nothing
            }
            PanelEvent::AskEdited(edited) => {
                let taken = chat
                    .ask
                    .typed(edited.text.clone(), edited.caret, edited.rev, edited.n);
                if !taken {
                    // For the e2e: the letter and Rust's change did cross (#1176).
                    #[cfg(target_os = "macos")]
                    hyperme_platform::perf_marks::mark("ask_edit_left_out");
                }
                Then::Touch
            }
            PanelEvent::AskSubmit(submit) => {
                self.submit(submit, (todo, dictations, chat), now_ms, renderer)
            }
            PanelEvent::AskEscape | PanelEvent::AskRelease => {
                if end_pick(todo, chat) {
                    renderer.update(&model_bytes(&self.model(todo, dictations, chat, now_ms)));
                }
                if matches!(event, PanelEvent::AskEscape) {
                    Then::Escape
                } else {
                    Then::Release
                }
            }
            PanelEvent::PointerOver(p) => {
                self.pointer_over = p.over;
                Then::Touch
            }
            PanelEvent::Placed(placed) => match placed.side() {
                Some(side) => {
                    #[cfg(all(target_os = "macos", feature = "rig"))]
                    crate::rig::note_panel(crate::rig::PanelNote::Placed {
                        side: placed.side.clone(),
                        dragging: self.dragging,
                    });
                    // Where the panel is, with where Hyper was then: at a hop, at the drop, after
                    // a place. Hyper's own events move the two together from there (R-19).
                    self.frame = from_appkit(placed.frame, flip);
                    if let Some(hyper) = placed.hyper {
                        self.cell = from_appkit(hyper, flip);
                    }
                    // Nothing for Hyper to turn to on each frame of the grip's drag.
                    if self.grip.is_some() && self.side == side {
                        return Then::Nothing;
                    }
                    self.side = side;
                    Then::Turn(side)
                }
                None => Then::Nothing,
            },
            PanelEvent::Resized(r) => Then::Resize(Grip::Drag {
                size: Size {
                    width: r.w,
                    height: r.h,
                },
                done: r.done,
            }),
            PanelEvent::GripReset => Then::Resize(Grip::Reset),
        }
    }

    /// A drag of Hyper started: the panel stays open (R-6) and its idle clock waits (R-8).
    pub fn drag_started(&mut self) {
        self.dragging = true;
        self.grip = None;
    }

    /// The drag ended with Hyper's cell at `cell`: nothing is placed and the side stays (5.2,
    /// "Drop", Q-3). The window server carried the child panel with Hyper from where Swift last
    /// said the two were (`placed`, which Swift also sends at the drop: a slide along the edge
    /// depends on the whole way, so Rust never works it out again). Answers what the runtime does:
    /// a touch, so the two quiet minutes count from the drop (R-8), while the panel is open.
    pub fn drag_ended(&mut self, cell: Rect) -> Then {
        if self.dragging && self.parented {
            self.frame.x += cell.x - self.cell.x;
            self.frame.y += cell.y - self.cell.y;
            self.cell = cell;
        }
        self.dragging = false;
        if self.open {
            Then::Touch
        } else {
            Then::Nothing
        }
    }

    /// The grip asked for a size (5.3): the panel's new frame on its side, clamped to the room
    /// there (R-39) with the corner beside Hyper fixed (R-38), and the size to remember. Laid from
    /// where the panel was when the grip was taken, never from the last size. `None` while closed
    /// or during a drag of Hyper, or with no screen.
    pub fn resize(&mut self, grip: Grip, areas: &[Rect]) -> Option<Resize> {
        if !self.open || self.dragging {
            return None;
        }
        let now = (self.cell, self.frame);
        let (wanted, (cell, from)) = match grip {
            Grip::Drag { size, .. } => (size, self.grip.unwrap_or(now)),
            Grip::Reset => (geometry::SHEET_DEFAULT, now),
        };
        self.grip = matches!(grip, Grip::Drag { done: false, .. }).then_some((cell, from));
        let frame = geometry::panel_resize(cell, from, self.side, wanted, areas)?;
        self.frame = frame;
        let least = geometry::SHEET_MIN;
        let save = match grip {
            Grip::Drag { done: true, .. } => Some(Size {
                width: chosen(self.saved.width, from.width, frame.width, least.width),
                height: chosen(self.saved.height, from.height, frame.height, least.height),
            }),
            Grip::Drag { .. } => None,
            Grip::Reset => Some(geometry::SHEET_DEFAULT),
        };
        if let Some(size) = save {
            self.saved = size;
        }
        Some(Resize {
            frame,
            side: self.side,
            save,
        })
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
        dropped: bool,
    ) -> Option<Follow> {
        if self.opening != opening {
            return None;
        }
        self.replace(cell, areas, saved, dropped)
    }

    /// Hyper moved without a drag to `cell` (a glide's end, a screen change; 5.2): the panel,
    /// carried at its offset as Hyper's child, placed again inside the usable area of the screen
    /// under Hyper. `None` while closed or during a drag (a place is never sent then, AC-6a) or
    /// with no screen; otherwise the new frame, and whether it hopped. After a drop (`dropped`)
    /// it keeps its side (Q-3) while the panel is usable there, at `SHEET_MIN` or larger; a hop
    /// the drag already forced and the 400 ms hold put off (a flick into a corner) is made here.
    /// With no other screen near, an axis whose side has no room at all hops alone, and the other
    /// keeps its side (#1235).
    pub fn replace(
        &mut self,
        cell: Rect,
        areas: &[Rect],
        saved: Size,
        dropped: bool,
    ) -> Option<Follow> {
        if !self.open || self.dragging {
            return None;
        }
        self.grip = None;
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
        let lay = |since| geometry::follow(anchor, carried, self.side, saved, areas, since);
        let kept = dropped.then(|| lay(Some(0.0))).flatten().filter(|f| {
            f.frame.width >= geometry::SHEET_MIN.width
                && f.frame.height >= geometry::SHEET_MIN.height
        });
        let f = kept.or_else(|| lay(None))?;
        self.cell = anchor;
        self.frame = f.frame;
        self.side = f.side;
        Some(f)
    }
}

/// A key the panel holds (5.4), as the native panel reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelKey {
    /// ⌘1 to ⌘3: the tab, from 0.
    Tab(u8),
    /// ⌘↑: Home at the selected row's place, else at the tab's ([`pop_out_to`]).
    PopOut,
    /// ↑, ↓, ↵, ⌘↵, ⇧↵ and ⌘Z: To do's rows.
    Todo(panel_todo::Key),
}

/// What a key the sheet's holder took is on the native panel; `None` for Esc (Rust closes the
/// panel itself) and for ⌘4, which does nothing until a fourth tab exists (5.7). macOS only: the
/// holder and its keys are `hyperme-platform`'s, which the app links on the Mac alone.
#[cfg(target_os = "macos")]
pub fn panel_key(key: CardKey) -> Option<PanelKey> {
    use panel_todo::Key;
    Some(match key {
        CardKey::Up => PanelKey::Todo(Key::Up),
        CardKey::Down => PanelKey::Todo(Key::Down),
        CardKey::Return => PanelKey::Todo(Key::Enter),
        CardKey::CmdReturn => PanelKey::Todo(Key::CmdEnter),
        CardKey::ShiftReturn => PanelKey::Todo(Key::ShiftEnter),
        CardKey::CmdZ => PanelKey::Todo(Key::Undo),
        CardKey::CmdUp => PanelKey::PopOut,
        CardKey::CmdDigit(n @ 1..=TABS) => PanelKey::Tab(n - 1),
        _ => return None,
    })
}

/// What ⌘↑ opens in Home (spec 391 R-27, spec 1049 AC-10a, Q-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopOutTo {
    /// The tab's place: To do's Home page, History, or Chat on the thread shown.
    Page,
    /// The selected task's or mail thread's place, as its ⋯ Open in HyperMe ([`Do::Open`]).
    Row(panel_todo::TaskId),
    /// History at the selected dictation, as a double-click on it ([`Act::History`]).
    Dictation(panel_dictations::DictationId),
    /// The selected waiting item's own place, as its Review (4.3's table), then the panel closes.
    Waiting(String),
}

/// What ⌘↑ opens on `tab` (0 To do, 1 Chat, 2 Dictations), given To do's selected row's target
/// and Dictations' selected dictation (Q-8): a task or a mail thread selected on To do opens that
/// row, a waiting item selected opens its own place (4.3's table), a dictation selected on
/// Dictations opens History at it; the event line, no selection, and Chat open the tab's place.
pub fn pop_out_to(
    tab: u8,
    todo: Option<&panel_todo::Target>,
    dictation: Option<panel_dictations::DictationId>,
) -> PopOutTo {
    use panel_todo::Target;
    match (tab, todo, dictation) {
        (0, Some(Target::Task(id) | Target::Mail(id)), _) => PopOutTo::Row(*id),
        (0, Some(Target::Waiting(row)), _) => PopOutTo::Waiting(row.clone()),
        (2, _, Some(id)) => PopOutTo::Dictation(id),
        _ => PopOutTo::Page,
    }
}

/// The `pill_drawn` kind the pill's page reports on a Draft's first frame (R-11).
pub const DRAFT_DRAWN: &str = "draft";

/// R-11: how long the native panel may stay on screen after a Draft took its frame when the page
/// never reports the Draft drawn (a page that is reloading, a card that replaced the Draft at
/// once). A Draft's first frame comes two animation frames and one event after it is sent, about
/// 35 to 50 ms at 60 Hz, so 250 ms is five times that and still short enough that two panels never
/// show for longer than a blink.
pub const DRAFT_DRAWN_WAIT: std::time::Duration = std::time::Duration::from_millis(250);

/// What may order out the native panel a Draft is taking the place of (R-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave<'a> {
    /// The pill's page drew a first frame of this kind (`pill_drawn`).
    Drawn(&'a str),
    /// [`DRAFT_DRAWN_WAIT`] passed since the panel of this opening closed for a Draft.
    Timeout(u64),
}

/// R-11: whether the native panel of opening `leaving`, closed for a Draft but still on screen
/// until the Draft shows, is ordered out now, with the panel's opening and open state `now`. Only
/// once the page drew the Draft, or on the timeout of that same close; never while nothing waits
/// to leave, nor once a later opening owns the window (it opened again).
pub fn orders_out(leaving: Option<u64>, now: Option<(u64, bool)>, why: Leave) -> bool {
    let Some(leaving) = leaving else {
        return false;
    };
    if now != Some((leaving, false)) {
        return false;
    }
    match why {
        Leave::Drawn(kind) => kind == DRAFT_DRAWN,
        Leave::Timeout(of) => of == leaving,
    }
}

/// Whether `event` or `key` switches to Dictations (a click on its tab, ⌘3): its list is then
/// read before the switch draws, so the first frame never shows an older read's rows and no key
/// acts on them (5.7, AC-7; review of PR 1143). Dictations is local, so the read is quick.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn reads_dictations_first(event: Option<&PanelEvent>, key: Option<PanelKey>) -> bool {
    let tab = match (event, key) {
        (Some(PanelEvent::Tab(tab)), _) => tab.n,
        (_, Some(PanelKey::Tab(n))) => n,
        _ => return false,
    };
    tab.min(TABS - 1) == 2
}

/// Whether `event` or `key` shows Chat from another tab (`tab` now): a click on its tab, ⌘2, or
/// ↵ in the box, which may ask from another tab. Its thread is then read before the switch
/// draws, as Dictations' is (5.7). On Chat itself a ↵ keeps the thread shown, which it continues.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn reads_chat_first(event: Option<&PanelEvent>, key: Option<PanelKey>, tab: u8) -> bool {
    match (event, key) {
        (Some(PanelEvent::Tab(t)), _) => t.n == 1,
        (_, Some(PanelKey::Tab(n))) => n == 1,
        (Some(PanelEvent::AskSubmit(_)), _) => tab != 1,
        _ => false,
    }
}

/// What an opening on `tab` reads before its first frame besides To do (read on every tab, for
/// its count), as `(dictations, chat)`: Dictations' list on Dictations and Chat's thread on Chat,
/// so neither flashes the last opening's rows (5.7, R-9).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn opening_reads(tab: u8) -> (bool, bool) {
    (tab == 2, tab == 1)
}

/// Retry on a failed read of Chat (`Act::Read`): the opening its read again is for, given the
/// panel's slot as `(opening, open, tab)` when the read starts; `None` unless the panel is open
/// on Chat, which then has nothing to read again for.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn rereads_chat(panel: Option<(u64, bool, u8)>) -> Option<u64> {
    panel
        .filter(|&(_, open, tab)| open && tab == 1)
        .map(|(opening, _, _)| opening)
}

/// #1142, spec 1049 AC-7: how long To do's re-read at `at` (Unix ms; it reads 5 ms after) still
/// waits at `now` on the wall clock, at most a second at a time, so a Mac that slept past `at`
/// reads within a second of waking; `None` once it is time.
pub fn reread_wait(at: u64, now: u64) -> Option<u64> {
    let left = (at + 5).saturating_sub(now);
    (left > 0).then(|| left.min(1_000))
}

/// How long a streaming answer's queued draw sleeps first: the [`Coalesce::changed`] wait, or no
/// sleep when the draw is due now (AC-10, R-22a).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn frame_sleep(wait: u64) -> Option<std::time::Duration> {
    (wait > 0).then(|| std::time::Duration::from_millis(wait))
}

/// Takes Dictations' read `n` (its `items`) in, unless a read that started later was taken
/// already. Returns whether it was taken.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn take_read(
    dictations: &mut Dictations,
    n: u64,
    items: Option<Vec<panel_dictations::Dictation>>,
) -> bool {
    let newer = dictations.newer_read(n);
    if newer {
        dictations.read(items);
    }
    newer
}

/// R-9 (review of slice 3): whether a read of To do started for `opening` is taken in, with the
/// panel's slot as `(opening, open)`: only while that same opening is the one open.
pub fn takes_read(panel: Option<(u64, bool)>, opening: u64) -> bool {
    panel.is_some_and(|(at, open)| open && at == opening)
}

/// R-11: the perf mark written when the panel a Draft replaced is ordered out, naming why: the
/// Draft's first frame or the [`DRAFT_DRAWN_WAIT`] fallback (`e2e::panel_draft_takes_the_frame`
/// reads it).
pub fn left_mark(why: Leave) -> &'static str {
    match why {
        Leave::Drawn(_) => "panel left drawn",
        Leave::Timeout(_) => "panel left timeout",
    }
}

/// What the sheet's key holder does about the ⋯ menu (5.4, 5.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuKeys {
    /// The menu shows: the panel keys let go, so the menu gets ↑ ↓ ↵ and Esc (Esc closes the
    /// menu, not the panel), as they do for the ask box.
    LetGo,
    /// The menu closed (an item, or no choice): the panel keys are held again.
    Hold,
}

/// The holder's move after a key or an intent, from whether it let go for the menu (`let_go`)
/// and whether To do's `menu` names a row now; `None` when nothing changes. A menu that closed
/// after its row left (the model's `menu` already empty) is held again on its `menu_closed`.
pub fn menu_keys(let_go: bool, menu_shown: bool) -> Option<MenuKeys> {
    match (let_go, menu_shown) {
        (false, true) => Some(MenuKeys::LetGo),
        (true, false) => Some(MenuKeys::Hold),
        _ => None,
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
    use std::collections::{HashMap, HashSet};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock};
    use std::time::Instant;

    use hyperme_core::geometry::{PanelSide, Rect};
    use hyperme_core::sheet::Tab;
    use hyperme_platform::card_keys::CardKey;
    use hyperme_platform::quick_panel::macos::NativePanel;
    use hyperme_platform::task_store::SqliteTaskStore;
    use tauri::AppHandle;

    use super::{CLOSE_FADES, CLOSE_REPLACED, Frame, Panel, PanelEvent, Renderer, Then};
    use crate::panel_chat;
    use crate::panel_dictations::{self, Act, Dictation};
    use crate::panel_todo::{self, Do, TaskId, Todo, WaitFrom};
    use crate::sheet::{PlaceView, SheetTab, WaitingFrom, WaitingView};
    use crate::sheet_panel::Close;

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
    /// The usable areas as last sent in the geometry context (top-left), so a resize on every
    /// frame of the grip and a drop read no screen or Dock setting (5.2, 5.3).
    static AREAS: Mutex<Vec<Rect>> = Mutex::new(Vec::new());

    /// Sends the geometry context with the screens' usable `areas` and the remembered `saved`
    /// size, and keeps the areas for the grip.
    fn send_context(main: &Main, areas: &[Rect], flip: f64, saved: hyperme_core::geometry::Size) {
        *AREAS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = areas.to_vec();
        main.geometry_context(&super::context(areas, flip, saved));
    }

    fn areas() -> Vec<Rect> {
        AREAS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn panel() -> MutexGuard<'static, Option<Panel>> {
        PANEL
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn flip() -> f64 {
        f64::from_bits(FLIP.load(Ordering::Relaxed))
    }

    /// R-17a: the native panel is the quick panel whenever the native bubble is active, unless the
    /// app started with `HYPERME_NATIVE_PANEL=0` (read once): then it is the web sheet.
    pub fn enabled() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        let switch =
            *ON.get_or_init(|| super::switch_on(std::env::var(super::SWITCH).ok().as_deref()));
        super::native(switch, crate::native_bubble::mac::active())
    }

    /// The to-dos, with their titles, that the next opening asks about.
    static ASKS: Mutex<Vec<(TaskId, String)>> = Mutex::new(Vec::new());

    fn lock_asks() -> MutexGuard<'static, Vec<(TaskId, String)>> {
        ASKS.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The next opening shows To do with its field asking when `about` come back
    /// (specs/1291-alerts, R-25); none for an opening that did not come.
    pub fn asks_when(about: Vec<(TaskId, String)>) {
        *lock_asks() = about;
    }

    /// The native panel shows now.
    pub fn is_open() -> bool {
        panel().is_some_and(|p| p.open)
    }

    /// The rig's `GET /rig/panel-selection` (spec 1049 AC-10a, Q-8): the open panel's selected
    /// row, as its model sends it (To do's or Dictations', none on Chat); ⌘↑ opens that row's own
    /// place, or the page for the event line (4.3's table);
    /// `None` while no panel shows. The rig's keys go around the key holder, so the row is not
    /// drawn selected there (`held` is false); this is the selection itself. PANEL, then TODO.
    #[cfg(feature = "rig")]
    pub fn rig_selection() -> Option<Option<String>> {
        let guard = panel();
        let tab = guard.as_ref().filter(|p| p.open)?.tab;
        let state = todo();
        Some(match tab {
            0 => state.todo.selected_id(now_ms()),
            2 => state.dictations.selected_id(),
            _ => None,
        })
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
        fn open(&self, opening: u64, model: &[u8], frame: Frame, side: u8, parented: bool) {
            let model = model.to_vec();
            self.run(move |p| {
                // Closed again before the main thread got here (a card took the slot): nothing
                // opens (R-14b), nor when a newer opening is on its way with its own (#1271).
                if super::still_open(panel().as_ref(), opening) {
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
            // One that would fade goes at once when a card or a pill state shows by now (R-14b).
            // Without the runtime's lock: the main thread must not wait for it, or a thread that
            // held it while waiting for the main thread would never let go (#1250).
            self.run(move |p| {
                p.close(if crate::runtime::place_taken() {
                    CLOSE_REPLACED
                } else {
                    cause
                })
            });
        }
        fn focus_box(&self, on: bool) {
            let app = self.0.clone();
            self.run(move |p| {
                // Issue 1266 AC-4: the box may have let go since, or a paste into the app in front
                // may be on its way (issue 561): then it waits for that paste to be over.
                if on && !crate::runtime::box_may_take_key(p.is_key()) {
                    crate::runtime::box_takes_key_later(app);
                    return;
                }
                p.focus_box(on);
            });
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
                // Each event Swift sent, for the e2e's evidence (`HYPERME_PERF_LOG` only).
                hyperme_platform::perf_marks::mark(&format!("panel_event_{kind}"));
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

    /// Opens the native panel as the view slot's `sheet` shown at generation `opening` (R-14b):
    /// beside Hyper, as its child, or with Hyper hidden where Hyper would rest, with no parent
    /// (R-14c).
    /// Not under the runtime's lock; the slot is checked again after the panel is set
    /// ([`super::open_in`]). Never from the main thread: its commands would run at once, ahead of
    /// a close another thread queued before (#1271), and wait for ever for the panel's state held
    /// here (#1176).
    pub fn open(app: &AppHandle, opening: u64) -> super::Opened {
        let screens = crate::native_bubble::mac::screens(app);
        let screen = crate::runtime::screen(app).filter(|_| screens.is_some());
        // 5.3: the remembered size, read on every open.
        let saved = crate::settings::quick_panel_size(app);
        let opened = super::open_in(
            &PANEL,
            screen,
            opening,
            saved,
            &Main(app.clone()),
            // Fading, so that this opening takes over from it (5.1).
            || close(app, opening, false),
            || crate::runtime::sheet_still_shown(app, opening),
        );
        let (super::Opened::Open(mut p), Some(screens)) = (opened, screens) else {
            return opened;
        };
        let asks = std::mem::take(&mut *lock_asks());
        // 5.7: To do while the ring is on and the first time each day, else the last tab.
        let tab = crate::tasks::today_now(app).map_or(0, |today| {
            panel_todo::opening_tab(
                !asks.is_empty() || crate::home::today_new(app),
                crate::sheet::last_closed().map(|l| (native_tab(l.tab), l.day)),
                today,
            )
        });
        // Interface.md `hm_panel_open`: the first frame draws this opening's read of To do (its
        // count shows on every tab), so it never flashes the last opening's rows. The read is
        // local and synchronous (R-9; about 4 ms); one that would wait reads again after the open.
        let n = todo().todo.next_read();
        let read = now_or_never(read(app));
        let read_after = read.is_none();
        // Dictations shown first: its read (local, synchronous) is drawn in the first frame too.
        let (reads_dictations, reads_chat) = super::opening_reads(tab);
        let dictated =
            reads_dictations.then(|| (todo().dictations.next_read(), dictations_now(app)));
        // So is Chat's thread, with an answer still coming from before the close (5.7).
        let chatted = reads_chat.then(|| chat_first(app));
        // Held until the opening is queued, so a model made after this one comes after it (#1176).
        let mut guard = panel();
        let bytes = {
            // Closed, or opened anew, while this one read: what follows is the newer opening's
            // (its rows, its offer, its menu).
            if !super::still_open(guard.as_ref(), opening) {
                return super::Opened::Replaced;
            }
            // Opened again during its fade: Swift takes over from it (5.1).
            FADING.store(false, Ordering::SeqCst);
            if let Some(q) = guard.as_mut() {
                q.tab = tab;
            }
            p.tab = tab;
            let mut t = todo();
            let list = read.filter(|_| t.todo.newer_read(n)).map(|r| {
                read_again(app, opening, r.again);
                r.keep(&mut t)
            });
            let t = &mut *t;
            t.dictations.opened();
            if let Some((n, items)) = dictated
                && t.dictations.newer_read(n)
            {
                t.dictations.read(items);
            }
            t.chat.opened();
            if let Some((n, thread)) = chatted
                && t.chat.newer_read(n)
            {
                t.chat.read(thread);
            }
            MENU_LET_GO.store(false, Ordering::SeqCst);
            let now = now_ms();
            let model = p.opening_model(&mut t.todo, (&t.dictations, &t.chat), list, &asks, now);
            note_shift_return(&p, &t.todo, now);
            super::model_bytes(&model)
        };
        let flip = screens.main_height;
        FLIP.store(flip.to_bits(), Ordering::Relaxed);
        let main = Main(app.clone());
        send_context(&main, &screens.areas, flip, saved);
        #[cfg(feature = "rig")]
        note_place(p.frame, false);
        main.open(
            opening,
            &bytes,
            super::to_appkit(p.frame, flip),
            p.side.byte(),
            p.parented,
        );
        drop(guard);
        if tab == 0 {
            // Opened from an alert to ask when, it lets nothing go (specs/1291-alerts, R-25).
            if !asks.is_empty() {
                crate::tasks::asks_when(app);
            }
            // To do shown clears both parts of the ring (5.7).
            crate::sheet::shown(app, SheetTab::Today);
            crate::sheet::shown(app, SheetTab::Waiting);
        }
        if read_after {
            refresh(app);
        }
        super::Opened::Open(p)
    }

    /// The rig's note of a place sent to Swift (`frame` top-left points), spec 1049 slice 6.
    #[cfg(feature = "rig")]
    fn note_place(frame: Rect, hop: bool) {
        crate::rig::note_panel(crate::rig::PanelNote::Place {
            x: frame.x,
            y: frame.y,
            w: frame.width,
            h: frame.height,
            hop,
        });
    }

    /// The sheet ended (`runtime::set_view`, R-14b) with the view change `ended`: the native
    /// panel closes, its box letting go first. With `replaced` something takes its place and it
    /// goes at once, one still fading out too ([`make_way`]); else it fades. Nothing else when it
    /// is not open, or opened since.
    pub fn close(app: &AppHandle, ended: u64, replaced: bool) {
        let cause = if replaced {
            CLOSE_REPLACED
        } else {
            CLOSE_FADES
        };
        if close_for(app, ended, Some(cause)).is_none() && replaced {
            make_way(app);
        }
    }

    /// The panel closed with a fade (5.1) and nothing has shown since: it may still be on screen.
    /// Changed with PANEL held.
    static FADING: AtomicBool = AtomicBool::new(false);

    /// A card or a pill state is about to show: a panel still fading out goes first, so the two
    /// are never on screen together (R-14b). A held card rises right after the close.
    pub fn make_way(app: &AppHandle) {
        super::make_way_in(&PANEL, &FADING, &Main(app.clone()));
    }

    /// [`super::close_in`] on the panel, and what goes with it.
    fn close_for(app: &AppHandle, ended: u64, hides: Option<u8>) -> Option<Panel> {
        super::close_in(&PANEL, ended, &Main(app.clone()), hides, |p| {
            // Before the close is queued: a card shown from here on ends the fade ([`make_way`]),
            // and one shown before is found when the close runs (`Renderer::close`).
            FADING.store(hides == Some(CLOSE_FADES), Ordering::SeqCst);
            #[cfg(feature = "rig")]
            crate::rig::note_panel(crate::rig::PanelNote::Closed);
            super::SHIFT_RETURN.store(false, Ordering::SeqCst);
            {
                let mut t = todo();
                let t = &mut *t;
                super::end_box(&mut t.todo, &mut t.chat);
            }
            // Spec 391 R-14: it opens on this tab again today.
            let _ = crate::sheet::closed_on(app, sheet_tab(p.tab));
        })
    }

    /// The opening whose panel closed for a Draft and is still on screen (R-11).
    static LEAVING: Mutex<Option<u64>> = Mutex::new(None);

    /// R-11: a Draft takes the sheet's place. The panel closes now as Rust knows it (its events
    /// and keys go nowhere, its box lets go), but stays on screen until the page reports the
    /// Draft's first frame ([`drawn`]) or [`super::DRAFT_DRAWN_WAIT`] passed, so neither shows
    /// alone or both for longer than a frame. Returns the panel as it closed, for the Draft's
    /// place ([`super::draft_frame`]); `None` when the panel was not open.
    pub fn close_for_draft(app: &AppHandle, ended: u64) -> Option<Panel> {
        let p = close_for(app, ended, None)?;
        *LEAVING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(p.opening);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(super::DRAFT_DRAWN_WAIT).await;
            leave(&app, super::Leave::Timeout(p.opening));
        });
        Some(p)
    }

    /// The pill's page drew the first frame of `kind` (`runtime::pill_drawn`): a Draft's orders
    /// out the panel it took the place of (R-11).
    pub fn drawn(app: &AppHandle, kind: &str) {
        leave(app, super::Leave::Drawn(kind));
    }

    /// Orders out the panel waiting to leave when [`super::orders_out`] says so; once.
    fn leave(app: &AppHandle, why: super::Leave) {
        // Queued with the panel's state held, as in `close_in`: an opening comes after it (#1271).
        let guard = panel();
        let now = guard.map(|p| (p.opening, p.open));
        let mut leaving = LEAVING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if super::orders_out(*leaving, now, why) && leaving.take().is_some() {
            hyperme_platform::perf_marks::mark(super::left_mark(why));
            Main(app.clone()).close(CLOSE_REPLACED);
        }
    }

    /// The ask box takes or lets go of the keyboard (`hm_panel_focus_box`). Nothing while closed,
    /// nor when the box's hold on the cursor changed before the main thread got here: a close
    /// still finishing never takes it from the next opening (#1271).
    pub fn focus_box(app: &AppHandle, on: bool) {
        if is_open() {
            // On the main thread `Main::focus_box` runs at once, with its wait for a paste (#1266).
            let main = Main(app.clone());
            Main(app.clone()).run(move |_| {
                if crate::runtime::ask_box_is(on) {
                    main.focus_box(on);
                }
            });
        }
    }

    /// The native panel is the key window now, or becomes it at the drop of a drag of Hyper. On
    /// the main thread only (elsewhere, or before the panel's C side was registered, false); it
    /// registers nothing.
    pub fn key_on_main() -> bool {
        // Off the main thread NATIVE is that thread's own, always empty: a caller there would
        // read "not key" and pass the keyboard on wrongly, so debug builds stop it (#1163).
        debug_assert!(
            tauri_nspanel::objc2::MainThreadMarker::new().is_some(),
            "key_on_main off the main thread"
        );
        NATIVE.with(Cell::get).is_some_and(|native| native.is_key())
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

    /// The drag ended with Hyper's cell at `cell` (top-left): nothing moves, the side stays
    /// (Q-3), and the two quiet minutes count from the drop (R-8).
    pub fn drag_ended(app: &AppHandle, cell: Rect) {
        let done = panel()
            .as_mut()
            .filter(|p| p.open)
            .map(|p| p.drag_ended(cell));
        #[cfg(feature = "rig")]
        if done.is_some() {
            crate::rig::note_panel(crate::rig::PanelNote::DragEnded);
        }
        if let Some(done) = done {
            then(app, done);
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
    /// inside the usable area (AC-6a), on its side after a drop (`dropped`, Q-3). Never during a
    /// drag (`Panel::replace`).
    pub fn bubble_moved(app: &AppHandle, cell: Rect, glide_ms: u32, dropped: bool) {
        let Some(opening) = panel().filter(|p| p.open).map(|p| p.opening) else {
            return;
        };
        #[cfg(feature = "rig")]
        crate::rig::note_panel(crate::rig::PanelNote::HyperMoved);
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
                let saved = p.saved;
                // Closed and opened again during the glide: that opening placed itself.
                let placed = p
                    .replace_for(opening, cell, &screens.areas, saved, dropped)
                    .filter(|f| super::sent_again(before, f));
                // With the panel's state held: a close is noted after it.
                #[cfg(feature = "rig")]
                if let Some(f) = &placed {
                    note_place(f.frame, f.hopped);
                }
                (placed, saved)
            };
            let (placed, saved) = placed;
            let main = Main(app.clone());
            // Swift waits for this context after a screen change (it marks its copy stale).
            send_context(&main, &screens.areas, flip, saved);
            if let Some(f) = placed {
                main.place(super::to_appkit(f.frame, flip), f.side.byte(), f.hopped);
            }
        });
    }

    // ---- Slice 3: To do (spec 1049, 5.6, 5.7, R-9 to R-13) ----

    /// To do's state while the panel shows, with what its rows act on that stays here: each
    /// waiting row's place, and each mail row's thread. Lock order: PANEL, then TODO, then the
    /// runtime's lock (`deliver` asks `claim_ask_cursor` holding both). The main thread takes
    /// PANEL (`Renderer::open`'s `still_open`, `native_bubble`'s `side`), so neither PANEL nor TODO
    /// is ever held across a wait on the main thread (`sheet_review`, Home or Settings opening:
    /// bind what is needed, let the guard go, then call; review of slice 3).
    #[derive(Default)]
    struct ToDo {
        todo: Todo,
        /// Dictations' state (slice 4), under the same lock.
        dictations: panel_dictations::Dictations,
        /// Chat's state and the ask box's (slice 5), under the same lock; kept across closes, so
        /// an answer still coming shows at the next opening (5.7).
        chat: panel_chat::Chat,
        places: HashMap<String, PlaceView>,
        threads: HashMap<TaskId, (String, String)>,
    }

    static TODO: LazyLock<Mutex<ToDo>> = LazyLock::new(Mutex::default);

    fn todo() -> MutexGuard<'static, ToDo> {
        TODO.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Milliseconds on a clock that only goes forward, for the offer's arm and a tick's stay.
    fn now_ms() -> u64 {
        static START: LazyLock<Instant> = LazyLock::new(Instant::now);
        u64::try_from(START.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// A waiting row's id: its source and what it is about, unique in the list (interface.md,
    /// "The model": `waiting:connector:<account>`, `waiting:stale_task:<task>`,
    /// `waiting:dictionary`, `waiting:proposals`).
    fn wait_ids(waiting: &[WaitingView]) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for w in waiting {
            let base = match (&w.from, &w.review) {
                (WaitingFrom::Connector, PlaceView::Account { account }) => {
                    format!("waiting:connector:{account}")
                }
                (WaitingFrom::StaleTask, PlaceView::Today { task }) => {
                    format!("waiting:stale_task:{task}")
                }
                (WaitingFrom::Connector, _) => "waiting:connector".to_owned(),
                (WaitingFrom::StaleTask, _) => "waiting:stale_task".to_owned(),
                (WaitingFrom::Dictionary, _) => "waiting:dictionary".to_owned(),
                (WaitingFrom::Proposals, _) => "waiting:proposals".to_owned(),
            };
            let n = ids
                .iter()
                .filter(|id| **id == base || id.starts_with(&format!("{base}#")))
                .count();
            ids.push(if n == 0 {
                base
            } else {
                format!("{base}#{}", n + 1)
            });
        }
        ids
    }

    /// To do's source from the reads Home uses (R-9, R-13): Today cut to the next event (all its
    /// lines), and what waits; with the place each waiting row's Review opens.
    fn source_of(
        today: Option<&crate::tasks::SheetToday>,
        waiting: &[WaitingView],
        from_meetings: usize,
    ) -> (panel_todo::Source, HashMap<String, PlaceView>) {
        let ids = wait_ids(waiting);
        let places = ids
            .iter()
            .cloned()
            .zip(waiting.iter().map(|w| w.review.clone()))
            .chain([(panel_todo::FROM_MEETINGS.to_owned(), PlaceView::Home)])
            .collect();
        let waits = ids
            .into_iter()
            .zip(waiting)
            .map(|(id, w)| panel_todo::Wait {
                id,
                from: match w.from {
                    WaitingFrom::Connector => WaitFrom::Connector,
                    WaitingFrom::StaleTask => WaitFrom::StaleTask,
                    WaitingFrom::Dictionary => WaitFrom::Dictionary,
                    WaitingFrom::Proposals => WaitFrom::Proposals,
                },
                summary: w.summary.clone(),
            })
            .collect();
        let lines = |rows: &[crate::tasks::LineRow]| -> Vec<panel_todo::Line> {
            rows.iter()
                .map(|l| panel_todo::Line {
                    id: l.id,
                    title: l.title.clone(),
                    marks: l.marks.clone(),
                    reply: l.reply,
                    source: l.source.key.clone(),
                    sender: l.sender.clone(),
                    returned: l.returned,
                    back: l.back.clone(),
                })
                .collect()
        };
        let source = panel_todo::Source {
            event: today
                .and_then(|t| t.page.meetings.iter().find(|m| !m.past))
                .map(|m| panel_todo::Event {
                    title: m.title.clone(),
                    start: m.start.clone(),
                    soon: if m.now {
                        Some(format!("now · until {}", m.end))
                    } else {
                        m.starts_in_min.map(panel_todo::in_minutes)
                    },
                    link: m.link.clone(),
                }),
            waiting: waits,
            lines: today.map(|t| lines(&t.page.lines)).unwrap_or_default(),
            later: today.map(|t| lines(&t.page.later)).unwrap_or_default(),
            from_meetings,
            done_today: today.map_or(0, |t| t.page.done_today),
        };
        (source, places)
    }

    /// The Reply tasks whose thread Not now hid and that stays hidden (no newer message since,
    /// [`panel_todo::still_hidden`]), and the hidden threads a newer message showed again, which
    /// the store forgets. `received` is each cached thread's last message: Unix seconds and its
    /// mark ([`panel_todo::mark`]).
    fn hidden_now(
        threads: &[(TaskId, String, String)],
        hidden: &[(String, String, i64, String)],
        received: &HashMap<(String, String), (i64, String)>,
    ) -> (HashSet<TaskId>, Vec<(String, String)>) {
        let mut tasks = HashSet::new();
        let mut shown = Vec::new();
        for (account, thread, at, mark) in hidden {
            let key = (account.clone(), thread.clone());
            let now = received.get(&key).map(|(at, mark)| (*at, mark.as_str()));
            if panel_todo::still_hidden((*at, mark), now) {
                tasks.extend(
                    threads
                        .iter()
                        .filter(|(_, a, t)| a == account && t == thread)
                        .map(|(id, _, _)| *id),
                );
            } else {
                shown.push(key);
            }
        }
        (tasks, shown)
    }

    /// Each cached mail thread's last message: Unix seconds and its mark.
    fn received(store: &SqliteTaskStore) -> HashMap<(String, String), (i64, String)> {
        use hyperme_core::sync::MailStore;
        store
            .all(None)
            .unwrap_or_default()
            .into_iter()
            .map(|t| {
                let mark = panel_todo::mark(t.sender.address.as_deref().unwrap_or(""), &t.snippet);
                ((t.account, t.id), (t.received_at.unix_timestamp(), mark))
            })
            .collect()
    }

    /// One read of To do from the stores (R-9: local only): its rows, each waiting row's place
    /// and each Reply task's thread.
    struct Read {
        list: panel_todo::List,
        /// When to read again by itself ([`panel_todo::read_again_at`]), in Unix ms.
        again: Option<u64>,
        places: HashMap<String, PlaceView>,
        threads: HashMap<TaskId, (String, String)>,
    }

    impl Read {
        /// Into To do's state (TODO held, under PANEL); the rows are the caller's.
        fn keep(self, t: &mut ToDo) -> panel_todo::List {
            t.places = self.places;
            t.threads = self.threads;
            self.list
        }
    }

    /// A future that never waits polled to its end on this thread, or `None` if it would wait.
    /// To do's reads are SQLite behind `async` signatures (`sheet_tasks_now`), so they end on the
    /// first poll (about 4 ms, `docs/results/2026-12-02-quick-sheet-reads.md`).
    fn now_or_never<F: std::future::Future>(f: F) -> Option<F::Output> {
        let mut f = std::pin::pin!(f);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        match f.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(out) => Some(out),
            std::task::Poll::Pending => None,
        }
    }

    /// One read of To do from the stores (R-9: local only), drawn if the panel still shows at
    /// `opening`, and only if no read that started after it was taken in already (review of
    /// slice 3: a late, older read never replaces a newer one).
    async fn read_todo(app: &AppHandle, opening: u64) {
        let n = todo().todo.next_read();
        #[cfg(feature = "rig")]
        let began = crate::runtime::unix_ms();
        let read = read(app).await;
        {
            let guard = panel();
            if !super::takes_read(guard.map(|p| (p.opening, p.open)), opening) {
                return;
            }
            let mut t = todo();
            if !t.todo.newer_read(n) {
                return;
            }
            read_again(app, opening, read.again);
            let list = read.keep(&mut t);
            t.todo.read(list, now_ms());
            #[cfg(feature = "rig")]
            crate::rig::note_todo_read(began);
        }
        draw(app);
    }

    /// To do as the stores have it now (R-9: local only); threads a newer message showed again
    /// are forgotten by the store.
    async fn read(app: &AppHandle) -> Read {
        let tasks = crate::tasks::sheet_tasks_now(app, usize::MAX).await;
        // Spec 1049 7.6, AC-7: a rig build can make this read fail (`POST /rig/todo-read-fault`).
        #[cfg(feature = "rig")]
        let tasks = tasks.and_then(|t| match crate::rig::todo_read_fails() {
            true => Err("the rig's To do read fault is on".to_owned()),
            false => Ok(t),
        });
        let tasks = tasks
            .inspect_err(|e| tracing::warn!("quick panel: tasks: {e}"))
            .ok();
        let stale = tasks.as_ref().map(|t| t.stale.clone()).unwrap_or_default();
        let waiting = crate::sheet::waiting_now(app, &stale);
        let threads = tasks
            .as_ref()
            .map(|t| t.threads.clone())
            .unwrap_or_default();
        let from_meetings = crate::meetings::meetings_waiting(app.clone())
            .inspect_err(|e| tracing::warn!("quick panel: items of meetings: {e}"))
            .map_or(0, |items| items.len());
        let today = tasks.as_ref().map(|t| &t.today);
        let (source, places) = source_of(today, &waiting, from_meetings);
        let store = crate::tasks::shared_store(app);
        let received = store.as_deref().map(received).unwrap_or_default();
        let hidden = match &store {
            Some(store) => {
                let stored = store.hidden_mail().unwrap_or_else(|e| {
                    tracing::warn!("quick panel: hidden mail: {e}");
                    Vec::new()
                });
                let (hidden, shown) = hidden_now(&threads, &stored, &received);
                for (account, thread) in shown {
                    let _ = store.unhide_mail(&account, &thread);
                }
                hidden
            }
            None => HashSet::new(),
        };
        let mut list = panel_todo::build(&source, &hidden);
        // A mail row's note is its thread's age (frames A and C), against To do's day start.
        if let Ok((day_start, offset)) = crate::tasks::today_starts_ms(app)
            .inspect_err(|e| tracing::warn!("quick panel: today's start: {e}"))
        {
            // Unix ms, as the thread's time and the day's start: not `now_ms`, which counts from
            // the app's start.
            let now = i64::try_from(crate::runtime::unix_ms()).unwrap_or(i64::MAX);
            for (row, target) in &mut list.rows {
                let panel_todo::Target::Mail(id) = target else {
                    continue;
                };
                let at = threads.iter().find(|(task, _, _)| task == id).and_then(
                    |(_, account, thread)| received.get(&(account.clone(), thread.clone())),
                );
                if let Some((secs, _)) = at {
                    row.note = Some(panel_todo::mail_age(secs * 1000, now, day_start, offset));
                }
            }
        }
        list.date = tasks
            .as_ref()
            .and_then(|t| panel_todo::long_day(&t.today.page.today))
            .unwrap_or_default();
        list.unread = tasks.is_none();
        let next_day = crate::tasks::next_day_starts_ms(app)
            .inspect_err(|e| tracing::warn!("quick panel: the day's end: {e}"))
            .ok()
            .and_then(|at| u64::try_from(at).ok());
        Read {
            again: panel_todo::read_again_at(&list, crate::runtime::unix_ms(), next_day),
            list,
            places,
            threads: threads
                .into_iter()
                .map(|(id, account, thread)| (id, (account, thread)))
                .collect(),
        }
    }

    /// Reads To do again and draws it, while the panel shows (R-9; a task added elsewhere, a
    /// tick, a reply arriving: #1107).
    /// PANEL is taken on the async runtime, not the caller's thread, so a caller holding another
    /// lock (the runtime's, say) never takes PANEL after it.
    pub fn refresh(app: &AppHandle) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let Some(opening) = panel().filter(|p| p.open).map(|p| p.opening) else {
                return;
            };
            read_todo(&app, opening).await;
        });
    }

    /// Reads To do again at `at` (Unix ms) if the panel still shows at `opening` then (frames A and C: the
    /// event's "in 45 min" and the header's date). One timer for each opening and time: a later
    /// read that asks for the same time adds none, and one that asks for another replaces it.
    fn read_again(app: &AppHandle, opening: u64, at: Option<u64>) {
        static NEXT: Mutex<Option<(u64, u64)>> = Mutex::new(None);
        let Some(at) = at else {
            return;
        };
        let next = Some((opening, at));
        if std::mem::replace(&mut *NEXT.lock().unwrap_or_else(|p| p.into_inner()), next) == next {
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            // On the wall clock, a second at a time (#1142): a sleeping Mac stops the timer's
            // clock, so one long sleep would read the day's turn as late as the Mac slept.
            // It ends when the panel no longer shows at `opening` (a reopening reads To do anyway),
            // so a closed panel never wakes once a second until the day's turn (review of #1175).
            while let Some(ms) = super::reread_wait(at, crate::runtime::unix_ms()) {
                let shows =
                    super::takes_read(panel().as_ref().map(|p| (p.opening, p.open)), opening);
                if !shows || *NEXT.lock().unwrap_or_else(|p| p.into_inner()) != next {
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
            }
            if *NEXT.lock().unwrap_or_else(|p| p.into_inner()) == next {
                read_todo(&app, opening).await;
            }
        });
    }

    /// Today's tasks changed outside the panel (`tasks::today_changed`): To do follows.
    pub fn todo_changed(app: &AppHandle) {
        if enabled() {
            refresh(app);
        }
    }

    /// Draws the panel's model now, and again when a ticked row folds or the offer arms. Queued
    /// with the panel's state held, as every model is: Swift gets them in the order they were made
    /// (#1176).
    fn draw(app: &AppHandle) {
        let now = now_ms();
        let guard = panel();
        let Some(p) = guard.filter(|p| p.open) else {
            return;
        };
        let (bytes, later) = {
            let t = todo();
            note_shift_return(&p, &t.todo, now);
            let later = [t.todo.folds_at(now), t.todo.arms_at(now)]
                .into_iter()
                .flatten()
                .min();
            (
                super::model_bytes(&p.model(&t.todo, &t.dictations, &t.chat, now)),
                later,
            )
        };
        Main(app.clone()).update(&bytes);
        drop(guard);
        if let Some(at) = later {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(at.saturating_sub(now) + 5))
                    .await;
                draw(&app);
            });
        }
    }

    /// ⇧↵ follows the selection ([`super::wants_shift_return`]): the holder reads the flag at
    /// each key, so it is set wherever a model is made.
    fn note_shift_return(p: &Panel, todo: &Todo, now_ms: u64) {
        super::SHIFT_RETURN.store(
            p.open && super::wants_shift_return(p.tab, todo, now_ms),
            Ordering::SeqCst,
        );
    }

    /// The native tab as the sheet's: To do is Today's place.
    fn sheet_tab(tab: u8) -> SheetTab {
        match tab {
            1 => SheetTab::Chat,
            2 => SheetTab::Dictations,
            _ => SheetTab::Today,
        }
    }

    /// The sheet's tab as the native one: Today and Waiting are To do.
    fn native_tab(tab: Tab) -> u8 {
        match tab {
            Tab::Today | Tab::Waiting => 0,
            Tab::Chat => 1,
            Tab::Dictations => 2,
        }
    }

    /// A tab shown (on open, a click, ⌘1 to ⌘3): To do clears both parts of the ring and reads
    /// again (5.7, spec 391 R-13). Dictations was read before the switch drew
    /// ([`dictations_first`]).
    fn tab_shown(app: &AppHandle, tab: u8) {
        if tab == 0 {
            crate::sheet::shown(app, SheetTab::Today);
            crate::sheet::shown(app, SheetTab::Waiting);
            refresh(app);
        }
    }

    /// A read of Dictations for a switch to it ([`super::reads_dictations_first`]), made before
    /// PANEL and TODO are held (TODO only for the read's number), so the switch's first frame
    /// shows it.
    fn dictations_first(app: &AppHandle) -> (u64, Option<Vec<Dictation>>) {
        let n = todo().dictations.next_read();
        (n, dictations_now(app))
    }

    // ---- Slice 4: Dictations (spec 1049, 5.7, R-12, R-13) ----

    /// The last ten dictations as Home's History reads them (`home_page`, R-13: local only), or
    /// `None` when the history could not be read.
    fn dictations_now(app: &AppHandle) -> Option<Vec<Dictation>> {
        use hyperme_core::schedule::Zone;
        use hyperme_platform::presence::MacClock;
        let items = crate::home::home_page(app.clone(), None, panel_dictations::LIMIT)
            .inspect_err(|e| tracing::warn!("quick panel: dictations: {e}"))
            .ok()?;
        Some(
            items
                .into_iter()
                .map(|i| dictation_of(i, |at| MacClock.offset_at(at)))
                .collect(),
        )
    }

    /// One History item as Dictations shows it, its clock in the zone's offset at its start.
    pub(super) fn dictation_of(
        i: crate::home::ItemView,
        offset_at: impl Fn(time::UtcDateTime) -> time::UtcOffset,
    ) -> Dictation {
        let at = time::UtcDateTime::from_unix_timestamp_nanos(i128::from(i.started_ms) * 1_000_000)
            .unwrap_or_else(|_| time::UtcDateTime::now());
        Dictation {
            id: i.id,
            at: panel_dictations::clock(i.started_ms, offset_at(at)),
            text: i.text.filter(|t| i.state == "done" && !t.is_empty()),
            failed: i.state == "failed",
            message: i.message,
            has_audio: i.has_audio,
        }
    }

    /// Reads Dictations again and draws it, while the panel shows it at `opening`; a read that
    /// started before another ended is dropped.
    fn read_dictations(app: &AppHandle, opening: u64) {
        let n = todo().dictations.next_read();
        let items = dictations_now(app);
        {
            let guard = panel();
            if !super::takes_read(guard.map(|p| (p.opening, p.open)), opening) {
                return;
            }
            if !super::take_read(&mut todo().dictations, n, items) {
                return;
            }
        }
        draw(app);
    }

    /// Reads Dictations again while the panel shows it (5.7: on a tab switch to it, after a
    /// dictation ends or a retry ends). PANEL is taken on the async runtime, as [`refresh`].
    fn dictations_refresh(app: &AppHandle) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let Some(opening) = panel().filter(|p| p.open && p.tab == 2).map(|p| p.opening) else {
                return;
            };
            read_dictations(&app, opening);
        });
    }

    /// The history changed outside the panel (`home::emit_changed`: a dictation ended):
    /// Dictations follows while it shows.
    pub fn dictations_changed(app: &AppHandle) {
        if enabled() {
            dictations_refresh(app);
        }
    }

    /// A retry moved on (`home::emit_retry`, from the panel or Home): its row says "Retrying…"
    /// while it works, and Dictations is read again once it ended.
    pub fn dictation_retry(app: &AppHandle, id: panel_dictations::DictationId, working: bool) {
        if !enabled() {
            return;
        }
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            todo().dictations.retry_moved(id, working);
            if working {
                draw(&app);
            } else {
                dictations_refresh(&app);
            }
        });
    }

    /// Something was forgotten (spec 12 R-130): the panel loses what `has` it, and reads again. The web
    /// sheet, whose page has its own, closes.
    pub fn forget(app: &AppHandle, has: &dyn Fn(&str) -> bool) {
        lock_asks().retain(|(_, title)| !has(title));
        {
            let mut t = todo();
            let t = &mut *t;
            super::forget(&mut t.todo, &mut t.dictations, &mut t.chat, has);
        }
        if !enabled() {
            crate::runtime::close_sheet(app, Close::Page);
            return;
        }
        draw(app);
        refresh(app);
        chat_refresh(app);
        dictations_refresh(app);
    }

    /// Runs what Dictations asked (R-13): the same commands Home's History uses, then draws.
    /// The To do lock is never held across them (Home opening waits on the main thread).
    async fn act(app: AppHandle, act: Act) {
        let app = &app;
        match act {
            Act::Nothing | Act::Draw => return,
            Act::Copy(id) => {
                let done = crate::home::home_copy(app.clone(), id).await;
                let mut t = todo();
                match done {
                    Ok(()) => t.dictations.copied(),
                    Err(why) => t.dictations.failed(why),
                }
            }
            Act::Paste(id) => {
                let done = crate::home::paste_front(app, id).await;
                let mut t = todo();
                match done {
                    Ok(o) => t.dictations.pasted(o.pasted, o.notice),
                    Err(why) => t.dictations.failed(why),
                }
            }
            Act::History(id) => {
                // R-12: Home's History at that dictation; the panel closes, as ⌘↑ does.
                crate::home::open_dictation(app, id);
                crate::runtime::close_sheet(app, Close::Page);
                return;
            }
            Act::Retry(id) => {
                if let Err(why) = crate::home::home_retry(app.clone(), id) {
                    todo().dictations.retry_failed(id, why);
                }
            }
            Act::Read => {
                dictations_refresh(app);
                return;
            }
        }
        draw(app);
    }

    // ---- Slice 5: Chat and the ask box (spec 1049, 5.5, 5.7, 7.6, R-13) ----

    /// The tab the open panel shows, or To do's while closed.
    fn shown_tab() -> u8 {
        panel().filter(|p| p.open).map_or(0, |p| p.tab)
    }

    /// The newest thread with its turns, as Home's Chat reads them (`chat_threads`, `chat_turns`;
    /// local only, R-9), or `Err` when it could not be read.
    fn chat_now(app: &AppHandle) -> Result<Option<panel_chat::Thread>, ()> {
        let threads = crate::chats::chat_threads(app.clone(), None, 1);
        // Spec 1049 7.6, AC-7: a rig build can make this read fail (`POST /rig/chat-read-fault`).
        #[cfg(feature = "rig")]
        let threads = threads.and_then(|t| match crate::rig::chat_read_fails() {
            true => Err("the rig's Chat read fault is on".to_owned()),
            false => Ok(t),
        });
        let threads = threads.map_err(|e| tracing::warn!("quick panel: chat: {e}"))?;
        let Some(thread) = threads.into_iter().next() else {
            return Ok(None);
        };
        let turns = crate::chats::chat_turns(app.clone(), thread.id)
            .map_err(|e| tracing::warn!("quick panel: chat: {e}"))?;
        Ok(Some(chat_thread_of(&thread, turns)))
    }

    /// A thread and its turns as Home's Chat has them, as Chat shows them.
    pub(super) fn chat_thread_of(
        thread: &crate::chats::ThreadView,
        turns: Vec<crate::chats::TurnView>,
    ) -> panel_chat::Thread {
        panel_chat::Thread {
            id: thread.id,
            mail: thread.mail,
            turns: turns
                .into_iter()
                .map(|t| panel_chat::Turn {
                    id: t.id,
                    // A state this build does not know is still being asked: it copies nothing.
                    state: panel_chat::Asked::named(&t.state).unwrap_or(panel_chat::Asked::Asking),
                    question: t.question,
                    answer: t.answer,
                    said: t.note,
                    message: t.message,
                })
                .collect(),
        }
    }

    /// A read of Chat for a switch to it ([`super::reads_chat_first`]), made before PANEL and
    /// TODO are held (TODO only for the read's number), so the switch's first frame shows it.
    fn chat_first(app: &AppHandle) -> (u64, Result<Option<panel_chat::Thread>, ()>) {
        let n = todo().chat.next_read();
        (n, chat_now(app))
    }

    /// Reads Chat again and draws it, while the panel shows it (Retry on a failed read).
    fn chat_refresh(app: &AppHandle) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let Some(opening) = super::rereads_chat(panel().map(|p| (p.opening, p.open, p.tab)))
            else {
                return;
            };
            let (n, thread) = chat_first(&app);
            {
                let guard = panel();
                if !super::takes_read(guard.map(|p| (p.opening, p.open)), opening) {
                    return;
                }
                let mut t = todo();
                if t.chat.newer_read(n) {
                    t.chat.read(thread);
                }
            }
            draw(&app);
        });
    }

    /// Asks the box's `text` through `sheet_ask`, the web box's own command (R-13): a question
    /// streams on Chat and the thread is read once it is answered; a command's card takes the
    /// panel's place (R-53); a failure is the red line with Retry. It goes on after a close
    /// (5.7), and draws only while the panel shows.
    async fn ask(app: AppHandle, text: String, thread: Option<i64>) {
        use crate::ask_box::SheetAsked;
        let asked = crate::ask_box::sheet_ask(app.clone(), thread, text.clone()).await;
        match asked {
            Ok(SheetAsked::Thread { .. }) => {
                let n = todo().chat.next_read();
                let read = chat_now(&app);
                todo().chat.answered(n, read);
            }
            Ok(SheetAsked::Card) => todo().chat.carded(),
            Err(why) => {
                let mut t = todo();
                let t = &mut *t;
                super::ask_failed(&mut t.todo, &mut t.chat, &text, thread, why);
            }
        }
        draw(&app);
    }

    /// Runs what Chat asked (R-13): the commands Home's Chat uses, then draws.
    async fn chat_act(app: AppHandle, act: panel_chat::Act) {
        use panel_chat::Act as ChatAct;
        match act {
            ChatAct::Nothing | ChatAct::Draw => return,
            ChatAct::Copy(text) => {
                let done = crate::home::copy_text(&text).await;
                let mut t = todo();
                match done {
                    Ok(()) => t.chat.copied(),
                    Err(why) => t.chat.failed(why),
                }
            }
            ChatAct::Open { href, thread } => {
                // 5.7: the link opens in the browser and the panel stays, as Join does.
                let opener = app.clone();
                let opened = tauri::async_runtime::spawn_blocking(move || {
                    crate::chats::chat_open_link(opener, href, thread)
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
                match opened {
                    Ok(()) => return,
                    Err(why) => todo().chat.failed(why),
                }
            }
            ChatAct::Older => {
                // Spec 391 R-20: Home's Chat, then the panel closes, as ⌘↑ does.
                let _ = crate::sheet::sheet_pop_out(app.clone(), SheetTab::Chat, None);
                crate::runtime::close_sheet(&app, Close::Page);
                return;
            }
            ChatAct::Ask { text, thread } => {
                ask(app, text, thread).await;
                return;
            }
            ChatAct::Read => {
                chat_refresh(&app);
                return;
            }
        }
        draw(&app);
    }

    /// Progress draws, at most one a frame (AC-10).
    static FRAMES: Mutex<super::Coalesce> = Mutex::new(super::Coalesce {
        last: None,
        queued: false,
    });

    fn frames() -> MutexGuard<'static, super::Coalesce> {
        FRAMES
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// An answer streaming (`chat://progress`, from `chats::ask_in_page`): the pending turn
    /// takes it, kept across a close (5.7), and while the panel shows the change is drawn at
    /// most once a frame (AC-10).
    pub fn chat_progress(app: &AppHandle, thread: i64, text: &str) {
        if !enabled() {
            return;
        }
        // TODO is let go before PANEL is taken (lock order: PANEL, then TODO).
        let changed = todo().chat.progress(thread, text);
        if !changed || !is_open() {
            return;
        }
        let Some(wait) = frames().changed(now_ms()) else {
            return;
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Some(sleep) = super::frame_sleep(wait) {
                tokio::time::sleep(sleep).await;
            }
            frames().drawn(now_ms());
            draw(&app);
        });
    }

    /// Where the box's dictation is (`ask-phase`, 5.5): the model's `phase`. Its line comes with
    /// [`ask_status`], as the web sheet's does, so the idle after a failure never wipes it.
    pub fn ask_phase(app: &AppHandle, phase: crate::sheet_panel::BoxPhase) {
        use crate::sheet_panel::BoxPhase;
        if !enabled() {
            return;
        }
        {
            let mut t = todo();
            t.chat.ask.phase = match phase {
                BoxPhase::Idle => panel_chat::Phase::Idle,
                BoxPhase::Listening => panel_chat::Phase::Listening,
                BoxPhase::Writing => panel_chat::Phase::Writing,
                BoxPhase::Working => panel_chat::Phase::Working,
            };
        }
        draw(app);
    }

    /// The line under the box for a dictation's status (`ask-status`, spec 391 R-26, Q-1 "Keep
    /// it open"; 5.5): a failure is the red line, any other the quiet line under the box.
    pub fn ask_status(app: &AppHandle, line: String, failed: bool) {
        if !enabled() {
            return;
        }
        todo().chat.dictation_line(line, failed);
        draw(app);
    }

    /// A dictation's words for the box (`ask-text`, 5.5): in at the caret, and drawn.
    pub fn ask_text(app: &AppHandle, text: &str) {
        if !enabled() {
            return;
        }
        todo().chat.ask.insert(text);
        draw(app);
    }

    fn failed(app: &AppHandle, why: String) {
        todo().todo.failed(why);
        draw(app);
    }

    /// The mail thread of Reply task `task`, as the last read found it.
    fn thread_of(task: TaskId) -> Option<(String, String)> {
        todo().threads.get(&task).cloned()
    }

    /// Runs what To do asked (R-13): the same commands Home's Today and the web sheet use, then
    /// To do is read and drawn again. Nothing here sends, saves or creates outside the Mac
    /// before the user's own yes on a card (R-11).
    async fn run(app: AppHandle, done: Do) {
        let app = &app;
        let result = match done {
            // Retry: the note is cleared; the read below is the retry (7.6).
            Do::Nothing | Do::Draw | Do::PopOut | Do::Retry | Do::Pick(_) => Ok(()),
            Do::Tick { task, n } => {
                match crate::tasks::tasks_act(app.clone(), task, "done".to_owned(), None).await {
                    Ok(offer) => {
                        todo().todo.ticked(n, offer.map(|o| o.question), now_ms());
                        Ok(())
                    }
                    Err(why) => {
                        todo().todo.tick_failed(n, why);
                        draw(app);
                        return;
                    }
                }
            }
            Do::Untick(id) => {
                let entry = panel_todo::Undo::Tick(id);
                match crate::tasks::tasks_act(app.clone(), id, "undone".to_owned(), None).await {
                    Ok(_) => {
                        todo().todo.undone(entry);
                        Ok(())
                    }
                    Err(why) => {
                        // A task no longer done can never be undone: its entry leaves the stack.
                        let gone = why == crate::tasks::NOT_DONE;
                        todo().todo.undo_failed(entry, why, gone);
                        draw(app);
                        return;
                    }
                }
            }
            Do::Remind {
                tasks,
                action,
                value,
            } => match crate::tasks::remind(app, &tasks, action, value.as_deref()).await {
                Ok(_) => {
                    let picked = {
                        let mut t = todo();
                        let t = &mut *t;
                        if let Some(first) = tasks.first() {
                            t.todo.put_off(*first);
                        }
                        t.todo.pick.as_ref().is_some_and(|p| p.tasks == tasks)
                            && super::end_pick(&mut t.todo, &mut t.chat)
                    };
                    if picked {
                        crate::runtime::ask_release(app, true);
                    }
                    // An open Home shows it moved.
                    crate::tasks::today_moved(app);
                    Ok(())
                }
                Err(why) => {
                    todo().todo.not_put_off(&tasks, why);
                    draw(app);
                    return;
                }
            },
            Do::PutBack(id) => {
                let entry = panel_todo::Undo::PutOff(id);
                match crate::tasks::tasks_act(app.clone(), id, "put_back".to_owned(), None).await {
                    Ok(_) => {
                        todo().todo.undone(entry);
                        crate::tasks::today_moved(app);
                        Ok(())
                    }
                    Err(why) => {
                        let gone = why == crate::tasks::CHANGED_SINCE;
                        todo().todo.undo_failed(entry, why, gone);
                        draw(app);
                        return;
                    }
                }
            }
            Do::Answer { task, close } => {
                crate::tasks::tasks_close_at_source(app.clone(), task, close)
                    .await
                    .map(|_| {
                        if close {
                            todo().todo.closed_at_source(task);
                        }
                    })
            }
            Do::Join(url) => crate::tasks::tasks_open_meeting(url),
            Do::Review(row) => {
                // Lock order (review of slice 3): TODO is let go before `sheet_review`, which
                // waits on the main thread (Home or Settings opening); the main thread may wait
                // for PANEL, held by `draw`, `key` or `deliver` while they wait for TODO.
                let place = todo().places.get(&row).cloned();
                match place {
                    Some(place) => crate::sheet::sheet_review(app.clone(), place),
                    None => Ok(()),
                }
            }
            // Q-8: ⌘↑ on a waiting item opens its place as Review does, then the panel closes as
            // every ⌘↑ does. The place came with the command (`key`), so no TODO lock is taken
            // here before `sheet_review`. With no place, To do's page, as `Then::PopOut`.
            Do::OpenWaiting { row, place } => match place {
                Some(place) => crate::sheet::sheet_review(app.clone(), place.into())
                    .map(|()| crate::runtime::close_sheet(app, Close::Page)),
                None => {
                    // Every waiting row has a place (`source_of` builds both from one read); one
                    // without is a gap there, said here rather than hidden by the page.
                    tracing::warn!(row, "quick panel: ⌘↑ on a waiting item with no place");
                    crate::sheet::sheet_pop_out(app.clone(), sheet_tab(0), None)
                        .map(|()| crate::runtime::close_sheet(app, Close::Page))
                }
            },
            Do::Reply(id) => {
                let done = crate::tasks::tasks_reply(app.clone(), id).await;
                todo().todo.settled(id);
                // As the web sheet: Reply opens Gmail, then the panel closes.
                done.map(|()| crate::runtime::close_sheet(app, Close::Page))
            }
            Do::Draft(id) => {
                // R-11: the start of the Draft's way to its first frame (e2e::panel_draft_takes_the_frame).
                hyperme_platform::perf_marks::mark("panel draft asked");
                let done = crate::tasks::tasks_draft(app.clone(), id).await;
                todo().todo.settled(id);
                done
            }
            Do::Summarise(id) => match thread_of(id).and_then(|(account, thread)| {
                use hyperme_core::sync::MailStore;
                crate::tasks::shared_store(app)?
                    .all(Some(&account))
                    .ok()?
                    .into_iter()
                    .find(|t| t.id == thread)
            }) {
                Some(meta) => {
                    crate::mail_summary::summarise_thread(app, &meta);
                    Ok(())
                }
                None => Err("This task has no mail to summarise".to_owned()),
            },
            Do::Open(id) => crate::sheet::sheet_review(app.clone(), PlaceView::Today { task: id })
                .map(|()| crate::runtime::close_sheet(app, Close::Page)),
            Do::NotNow(id) => not_now(app, id, true).map(|()| todo().todo.hid(id)),
            Do::Unhide(id) => {
                let entry = panel_todo::Undo::NotNow(id);
                match not_now(app, id, false) {
                    Ok(()) => {
                        todo().todo.undone(entry);
                        Ok(())
                    }
                    Err(why) => {
                        todo().todo.undo_failed(entry, why, false);
                        draw(app);
                        return;
                    }
                }
            }
        };
        match result {
            Ok(()) => {
                draw(app);
                refresh(app);
            }
            Err(why) => failed(app, why),
        }
    }

    /// Hides (`hide`) or shows again the thread of Reply task `task` (5.6): kept on disk with
    /// its last message's time, so a newer message shows it again.
    fn not_now(app: &AppHandle, task: TaskId, hide: bool) -> Result<(), String> {
        let (account, thread) = thread_of(task).ok_or("This task has no mail thread")?;
        let store = crate::tasks::shared_store(app).ok_or("The task list is not open")?;
        if !hide {
            return store.unhide_mail(&account, &thread);
        }
        let (at, mark) = received(&store)
            .remove(&(account.clone(), thread.clone()))
            .unwrap_or_default();
        store.hide_mail(&account, &thread, at, &mark)
    }

    /// What the runtime does after the panel handled an event or a key.
    fn then(app: &AppHandle, then: Then) {
        match then {
            Then::Nothing => {}
            Then::Touch => crate::runtime::touch_sheet(app),
            Then::Tab(n) => {
                crate::runtime::touch_sheet(app);
                tab_shown(app, n);
            }
            Then::Todo(done) => {
                crate::runtime::touch_sheet(app);
                tauri::async_runtime::spawn(run(app.clone(), done));
            }
            Then::Dictations(done) => {
                crate::runtime::touch_sheet(app);
                tauri::async_runtime::spawn(act(app.clone(), done));
            }
            Then::Chat(act) => {
                crate::runtime::touch_sheet(app);
                tauri::async_runtime::spawn(chat_act(app.clone(), act));
            }
            Then::Ask { text, thread } => {
                crate::runtime::touch_sheet(app);
                tauri::async_runtime::spawn(ask(app.clone(), text, thread));
            }
            Then::EndDictation => {
                crate::runtime::touch_sheet(app);
                // The box's own dictation listens, so this is its stop (`Mic::Stop`).
                let _ = crate::runtime::ask_mic(app, false);
            }
            Then::Dictate => {
                crate::runtime::touch_sheet(app);
                // Refused (another dictation runs, or is still written): the red line says why.
                if let Err(why) = crate::runtime::ask_mic(app, false) {
                    ask_status(app, why, true);
                }
            }
            Then::Escape => {
                // Nothing is cancelled when no dictation is the box's own.
                let _ = crate::runtime::ask_mic(app, true);
                crate::runtime::ask_release(app, true);
            }
            Then::PopOut => {
                let tab = panel().map_or(0, |p| p.tab);
                // Spec 391 R-27: Chat opens on the thread shown.
                let thread = (tab == 1).then(|| todo().chat.continuing()).flatten();
                let _ = crate::sheet::sheet_pop_out(app.clone(), sheet_tab(tab), thread);
                crate::runtime::close_sheet(app, Close::Page);
            }
            Then::Release => crate::runtime::ask_release(app, false),
            // Spec 391 R-54: Hyper turns to the side Swift placed it on.
            Then::Turn(_) => crate::native_bubble::mac::sync_sheet(app),
            Then::Resize(grip) => {
                crate::runtime::touch_sheet(app);
                resize(app, grip);
            }
        }
    }

    /// The grip moved or was reset (5.3): the panel is placed at the size, clamped to the room on
    /// its side, with no hop; a size let go or reset is remembered and goes to Swift in the
    /// geometry context, which a drag follows.
    fn resize(app: &AppHandle, grip: super::Grip) {
        let areas = areas();
        let Some(r) = panel()
            .as_mut()
            .filter(|p| p.open)
            .and_then(|p| p.resize(grip, &areas))
        else {
            return;
        };
        let (main, flip) = (Main(app.clone()), flip());
        #[cfg(feature = "rig")]
        note_place(r.frame, false);
        main.place(super::to_appkit(r.frame, flip), r.side.byte(), false);
        if let Some(size) = r.save {
            crate::settings::save_quick_panel_size(app, size);
            send_context(&main, &areas, flip, size);
        }
    }

    /// The panel keys were held or let go (5.4: the first key typed into the app in front lets
    /// them go): the model says so, and Swift fades the selection and shows "Click to choose".
    pub fn keys_held(app: &AppHandle, held: bool) {
        let changed = {
            let mut guard = panel();
            match guard.as_mut().filter(|p| p.open && p.held != held) {
                Some(p) => {
                    p.held = held;
                    true
                }
                None => false,
            }
        };
        if changed {
            draw(app);
        }
    }

    /// The choices of "Remind me later" with their times now, read before a key or an intent that
    /// may show them. Without them the menu still has Pick a day and time.
    fn choices_now(app: &AppHandle) -> Vec<super::RemindItem> {
        crate::tasks::tasks_remind_choices(app.clone())
            .inspect_err(|e| tracing::warn!("quick panel: the reminder's choices: {e}"))
            .unwrap_or_default()
            .into_iter()
            .map(|c| super::RemindItem {
                key: c.key,
                label: c.label,
                at: c.at,
            })
            .collect()
    }

    /// A key the sheet's holder took while the native panel shows (5.4): Esc is the runtime's;
    /// the rest go to the panel ([`super::panel_key`]). Returns whether the panel took it.
    pub fn key(app: &AppHandle, key: CardKey) -> bool {
        let Some(k) = super::panel_key(key) else {
            return is_open();
        };
        let fresh = (is_open() && super::reads_dictations_first(None, Some(k)))
            .then(|| dictations_first(app));
        let thread = (is_open() && super::reads_chat_first(None, Some(k), shown_tab()))
            .then(|| chat_first(app));
        let choices = matches!(k, super::PanelKey::Todo(_)).then(|| choices_now(app));
        let (done, menu) = {
            let mut guard = panel();
            let Some(p) = guard.as_mut().filter(|p| p.open) else {
                return false;
            };
            let mut t = todo();
            let t = &mut *t;
            if let Some(choices) = choices {
                t.todo.choices = choices;
            }
            if let Some((n, items)) = fresh {
                super::take_read(&mut t.dictations, n, items);
            }
            if let Some((n, thread)) = thread
                && t.chat.newer_read(n)
            {
                t.chat.read(thread);
            }
            let now = now_ms();
            let mut done = p.on_key(
                k,
                (&mut t.todo, &mut t.dictations, &mut t.chat),
                now,
                &Main(app.clone()),
            );
            // Q-8: a waiting item's place is taken now, under TODO, and travels in the command.
            if let Then::Todo(Do::OpenWaiting { row, place }) = &mut done {
                *place = t.places.get(row).cloned().map(Into::into);
            }
            note_shift_return(p, &t.todo, now);
            (done, t.todo.menu_shown())
        };
        menu_keys(app, menu);
        then(app, done);
        true
    }

    /// The holder let go of the panel keys for the ⋯ menu (5.4, 5.6); false again on each open.
    static MENU_LET_GO: AtomicBool = AtomicBool::new(false);

    /// The panel keys follow the ⋯ menu ([`super::menu_keys`]): let go while it shows, held again
    /// once it closed. `menu` is whether To do's `menu` names a row now.
    fn menu_keys(app: &AppHandle, menu: bool) {
        match super::menu_keys(MENU_LET_GO.load(Ordering::SeqCst), menu) {
            Some(super::MenuKeys::LetGo) => {
                MENU_LET_GO.store(true, Ordering::SeqCst);
                crate::runtime::panel_menu_keys(app, true);
            }
            Some(super::MenuKeys::Hold) => {
                MENU_LET_GO.store(false, Ordering::SeqCst);
                crate::runtime::panel_menu_keys(app, false);
            }
            None => {}
        }
    }

    /// The ask box's `rev` and last edit taken, which an event the rig injects carries as Swift's
    /// would (`rig.rs`).
    #[cfg(feature = "rig")]
    pub fn ask_at() -> (u32, u32) {
        let t = todo();
        (t.chat.ask.rev, t.chat.ask.seen)
    }

    /// One decoded event from Swift or the rig (AC-2): handled by [`Panel::on_event`], then what
    /// the runtime does with it. Returns whether an open panel took it.
    pub fn deliver(app: &AppHandle, event: PanelEvent) -> bool {
        let fresh = (is_open() && super::reads_dictations_first(Some(&event), None))
            .then(|| dictations_first(app));
        let thread = (is_open() && super::reads_chat_first(Some(&event), None, shown_tab()))
            .then(|| chat_first(app));
        // 7.6: ↵ waits while a dictation runs whose first phase has not come yet; read before
        // PANEL is taken (lock order: PANEL before the runtime's lock).
        let dictating =
            matches!(event, PanelEvent::AskSubmit(_)).then(|| crate::runtime::dictation_busy(app));
        let choices = matches!(event, PanelEvent::Intent(_)).then(|| choices_now(app));
        let (done, menu) = {
            let mut guard = panel();
            let Some(p) = guard.as_mut().filter(|p| p.open) else {
                return false;
            };
            let mut t = todo();
            let t = &mut *t;
            if let Some(choices) = choices {
                t.todo.choices = choices;
            }
            if let Some((n, items)) = fresh {
                super::take_read(&mut t.dictations, n, items);
            }
            if let Some((n, thread)) = thread
                && t.chat.newer_read(n)
            {
                t.chat.read(thread);
            }
            if let Some(dictating) = dictating {
                t.chat.ask.dictating = dictating;
            }
            let now = now_ms();
            let done = p.on_event(
                &event,
                flip(),
                || {
                    // A mark either way, so a box that took no cursor says where the chain
                    // stopped (e2e::panel_dictation_into_box; the live night of 21 December 2026).
                    let claimed = crate::runtime::claim_ask_cursor(app)
                        .inspect_err(|e| tracing::warn!("quick panel: the ask box's cursor: {e}"))
                        .is_ok();
                    hyperme_platform::perf_marks::mark(if claimed {
                        "ask_focus_claimed"
                    } else {
                        "ask_focus_refused"
                    });
                    claimed
                },
                (&mut t.todo, &mut t.dictations, &mut t.chat, now),
                &Main(app.clone()),
            );
            note_shift_return(p, &t.todo, now);
            (done, t.todo.menu_shown())
        };
        // Only an intent opens or closes the menu (`menu_opened`, `menu_closed`, an item).
        if matches!(event, PanelEvent::Intent(_)) {
            menu_keys(app, menu);
        }
        then(app, done);
        true
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use hyperme_core::geometry::SHEET_DEFAULT;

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

        /// Spec 1049 interface.md, `hm_panel_open`, R-9: a read that ends on its first poll is
        /// drawn in the opening's first frame; one that would wait is left for the read after
        /// the open.
        #[test]
        fn a_read_that_would_wait_is_left_for_after_the_open() {
            assert_eq!(now_or_never(async { 4 }), Some(4));
            assert_eq!(now_or_never(std::future::pending::<u8>()), None);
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
            // Spec 1049 5.7: the tab shown, which decides whether ↵ in the box reads Chat first.
            *panel() = Some(Panel::opened(None, area, SHEET_DEFAULT, 1));
            assert_eq!(shown_tab(), 1);
            *panel() = Some(Panel::opened(None, area, SHEET_DEFAULT, 2));
            assert_eq!(shown_tab(), 2);
            let shown = Panel::opened(None, area, SHEET_DEFAULT, 0);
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
            *panel() = Some(Panel {
                open: false,
                ..Panel::opened(None, area, SHEET_DEFAULT, 1)
            });
            assert_eq!(shown_tab(), 0, "To do's while closed");
            assert!(!drag_started());
            *panel() = None;
            FLIP.store(900.5_f64.to_bits(), Ordering::Relaxed);
            assert_eq!(flip(), 900.5);
        }

        fn view(from: WaitingFrom, review: PlaceView) -> WaitingView {
            WaitingView {
                from,
                summary: "s".to_owned(),
                review,
            }
        }

        /// Spec 1049 interface.md ("The model": `id` carries the kind): each waiting row's id
        /// names its source and what it is about, and stays unique when two items share both.
        #[test]
        fn waiting_rows_have_unique_ids() {
            let account = |a: &str| PlaceView::Account {
                account: a.to_owned(),
            };
            let ids = wait_ids(&[
                view(WaitingFrom::Connector, account("google:personal")),
                view(WaitingFrom::Connector, account("google:personal")),
                view(WaitingFrom::Connector, account("github")),
                view(WaitingFrom::StaleTask, PlaceView::Today { task: 9 }),
                view(WaitingFrom::Dictionary, PlaceView::Dictionary),
                view(WaitingFrom::Proposals, PlaceView::Home),
            ]);
            assert_eq!(
                ids,
                [
                    "waiting:connector:google:personal",
                    "waiting:connector:google:personal#2",
                    "waiting:connector:github",
                    "waiting:stale_task:9",
                    "waiting:dictionary",
                    "waiting:proposals",
                ]
            );
        }

        fn line(id: i64, reply: bool) -> crate::tasks::LineRow {
            crate::tasks::LineRow {
                id,
                title: format!("t{id}"),
                marks: vec!["due 16:00".to_owned()],
                stale: false,
                rolled: 0,
                reply,
                source: crate::tasks::SourceTag {
                    key: if reply { "mail" } else { "github" }.to_owned(),
                    label: String::new(),
                },
                sender: reply.then(|| "Sam".to_owned()),
                link: None,
                returned: false,
                back: None,
            }
        }

        fn meeting(title: &str, past: bool) -> crate::tasks::MeetingRow {
            crate::tasks::MeetingRow {
                title: title.to_owned(),
                start: "09:30".to_owned(),
                end: "10:00".to_owned(),
                link: Some("https://meet.example/abc".to_owned()),
                starts_in_min: None,
                now: false,
                past,
            }
        }

        /// Spec 1049 R-9, R-13: To do reads the same Today and waiting items Home does: the next
        /// event not ended, every line with its marks, source and sender, today's done count,
        /// and each waiting row's Review place kept by its id.
        #[test]
        fn to_do_reads_what_home_reads() {
            let today = crate::tasks::SheetToday {
                page: crate::tasks::TodayPage {
                    today: "2026-12-19".to_owned(),
                    tomorrow: "2026-12-20".to_owned(),
                    meetings: vec![
                        meeting("Earlier", true),
                        crate::tasks::MeetingRow {
                            starts_in_min: Some(90),
                            ..meeting("Standup", false)
                        },
                    ],
                    lines: vec![line(12, false), line(14, true)],
                    waiting: Vec::new(),
                    done_today: 3,
                    has_new: false,
                    later: Vec::new(),
                },
                count: 2,
            };
            let waiting = [view(WaitingFrom::Dictionary, PlaceView::Dictionary)];
            let (src, places) = source_of(Some(&today), &waiting, 2);
            assert_eq!(
                src.event,
                Some(panel_todo::Event {
                    title: "Standup".to_owned(),
                    start: "09:30".to_owned(),
                    soon: Some("in 1 h 30 min".to_owned()),
                    link: Some("https://meet.example/abc".to_owned()),
                })
            );
            assert_eq!(src.waiting[0].id, "waiting:dictionary");
            assert_eq!(src.waiting[0].from, WaitFrom::Dictionary);
            assert_eq!(places["waiting:dictionary"], PlaceView::Dictionary);
            assert_eq!(src.from_meetings, 2);
            assert_eq!(places[panel_todo::FROM_MEETINGS], PlaceView::Home);
            assert_eq!(src.done_today, 3);
            let l = &src.lines[1];
            assert_eq!(
                (l.id, l.reply, l.source.as_str(), l.sender.as_deref()),
                (14, true, "mail", Some("Sam"))
            );
            assert_eq!(src.lines[0].marks, ["due 16:00"]);
            let (none, _) = source_of(None, &[], 0);
            assert_eq!(none, panel_todo::Source::default());
        }

        /// Spec 1049 5.6, AC-8: a thread hidden by Not now hides its Reply task until a newer
        /// message than the one it was hidden at; then the store forgets it.
        #[test]
        fn hidden_threads_hide_their_tasks_until_a_new_message() {
            let threads = [
                (14, "g".to_owned(), "t1".to_owned()),
                (15, "g".to_owned(), "t2".to_owned()),
                (16, "g".to_owned(), "t3".to_owned()),
            ];
            let was = panel_todo::mark("sam@example.com", "Lunch on Thursday?");
            let hidden = [
                ("g".to_owned(), "t1".to_owned(), 100, was.clone()),
                ("g".to_owned(), "t2".to_owned(), 100, was.clone()),
                ("g".to_owned(), "t3".to_owned(), 100, was.clone()),
            ];
            let new = panel_todo::mark("sam@example.com", "Thursday works");
            let received = HashMap::from([
                (("g".to_owned(), "t1".to_owned()), (100, was.clone())),
                (("g".to_owned(), "t2".to_owned()), (160, new)),
                // Review of slice 3 (critic 2): a date HyperMe cannot read stands at each pull's
                // time; with no new message the thread stays hidden.
                (("g".to_owned(), "t3".to_owned()), (220, was)),
            ]);
            let (tasks, shown) = hidden_now(&threads, &hidden, &received);
            assert_eq!(tasks, HashSet::from([14, 16]));
            assert_eq!(shown, [("g".to_owned(), "t2".to_owned())]);
        }

        /// Spec 1049 5.7 (spec 391 R-14): the native tabs and the sheet's map both ways for the
        /// last closed tab and ⌘↑: To do is Today's place, and the sheet's Waiting is To do.
        #[test]
        fn the_native_tabs_map_to_the_sheets() {
            assert_eq!(sheet_tab(0), SheetTab::Today);
            assert_eq!(sheet_tab(1), SheetTab::Chat);
            assert_eq!(sheet_tab(2), SheetTab::Dictations);
            for (tab, n) in [
                (Tab::Today, 0),
                (Tab::Waiting, 0),
                (Tab::Chat, 1),
                (Tab::Dictations, 2),
            ] {
                assert_eq!(native_tab(tab), n);
            }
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
        let cases: [(u8, &str, PanelEvent); 12] = [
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
                r#"{"text":"¿qué hay hoy?","caret":13,"rev":2,"n":7}"#,
                PanelEvent::AskEdited(Edited {
                    text: "¿qué hay hoy?".into(),
                    caret: 13,
                    rev: 2,
                    n: 7,
                }),
            ),
            (
                kind::ASK_SUBMIT,
                r#"{"text":"what is on","repeat":false,"rev":2}"#,
                PanelEvent::AskSubmit(Submit {
                    text: "what is on".into(),
                    repeat: false,
                    rev: 2,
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
                r#"{"w":420,"h":520.5,"done":false}"#,
                PanelEvent::Resized(Resized {
                    w: 420.0,
                    h: 520.5,
                    done: false,
                }),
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
                    hyper: None,
                }),
            ),
            (
                kind::PLACED,
                r#"{"frame":{"x":1,"y":2,"w":420,"h":520},"hyper":{"x":3,"y":4,"w":96,"h":96},"side":"above"}"#,
                PanelEvent::Placed(Placed {
                    frame: Frame {
                        x: 1.0,
                        y: 2.0,
                        w: 420.0,
                        h: 520.0,
                    },
                    side: "above".into(),
                    hyper: Some(Frame {
                        x: 3.0,
                        y: 4.0,
                        w: 96.0,
                        h: 96.0,
                    }),
                }),
            ),
            (kind::ASK_ESCAPE, "", PanelEvent::AskEscape),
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
        assert_eq!(decode(13, b"{}"), Err(Refused::Kind(13)));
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
            (kind::ASK_SUBMIT, r#"{"text":"hi"}"#),
            (
                kind::ASK_SUBMIT,
                r#"{"text":"hi","repeat":false,"shift":true}"#,
            ),
            (kind::ASK_EDITED, r#"{"text":"hi"}"#),
            (
                kind::ASK_EDITED,
                r#"{"text":"hi","caret":-1,"rev":0,"n":1}"#,
            ),
            // Slice 6: `done` is always sent.
            (kind::RESIZED, r#"{"w":420,"h":520}"#),
        ] {
            assert!(
                matches!(decode(k, json.as_bytes()), Err(Refused::Payload(_))),
                "kind {k} {json}"
            );
        }
        assert_eq!(decode(11, b""), Err(Refused::Kind(11)));
        assert_eq!(decode(kind::ASK_ESCAPE, b"{}"), Err(Refused::Unexpected));
        for (k, json) in [
            (kind::INTENT, r#"{"row_id":"","action":"tick"}"#),
            (kind::TAB, r#"{"n":3}"#),
            // A caret past the text (UTF-16: "😀" is two units).
            (kind::ASK_EDITED, r#"{"text":"😀","caret":3,"rev":0,"n":1}"#),
            (
                kind::PLACED,
                r#"{"frame":{"x":0,"y":0,"w":420,"h":520},"hyper":{"x":0,"y":0,"w":0,"h":96},"side":"above"}"#,
            ),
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
            serde_json::to_value(PanelEvent::AskRelease).unwrap(),
            serde_json::json!({"event": "ask_release"})
        );
    }

    // ---- Slice 2 ----

    use std::cell::{Cell, RefCell};
    use std::sync::atomic::{AtomicBool, Ordering};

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

    /// A golden model file in the Swift package, which `QuickPanelTests` decodes.
    fn golden_path(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../crates/hyperme-platform/swift/HyperMeBubble/Tests/HyperMeBubbleTests/panel-model/{name}"
        ))
    }

    /// `model` is the golden file `name` as JSON (key by key, every key written;
    /// `HYPERME_UPDATE_GOLDEN=1` rewrites it), and the file reads back as `model`; an unknown key
    /// at the top or in a row is refused, as Swift refuses it.
    fn holds_golden(model: &Model, name: &str) {
        let path = golden_path(name);
        let ours = serde_json::to_value(model).unwrap();
        if std::env::var("HYPERME_UPDATE_GOLDEN").as_deref() == Ok("1") {
            std::fs::write(&path, serde_json::to_string_pretty(&ours).unwrap() + "\n").unwrap();
        }
        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(ours, value, "{name}");
        let mut extra = value.clone();
        extra["extra"] = serde_json::json!(1);
        assert!(serde_json::from_value::<Model>(extra).is_err());
        let mut row_extra = value.clone();
        if let Some(row) = row_extra["rows"].get_mut(0) {
            row["extra"] = serde_json::json!(1);
            assert!(serde_json::from_value::<Model>(row_extra).is_err());
        }
        assert_eq!(&serde_json::from_value::<Model>(value).unwrap(), model);
    }

    /// Spec 1049 AC-3: the model of an empty panel on To do serialises as the golden file the
    /// Swift test decodes (`QuickPanelTests::testDecodesGoldenModel`), with every key written.
    /// A renamed field fails here and there.
    #[test]
    fn golden_model() {
        holds_golden(
            &model(
                0,
                &Todo::default(),
                &Dictations::default(),
                &Chat::default(),
                0,
                true,
            ),
            "v1-empty.json",
        );
    }

    /// Spec 1049 5.7 ("counts show only when there is a number"): To do with nothing to do sends
    /// no count, on every tab; with something to do it sends the number.
    #[test]
    fn a_zero_count_is_not_sent() {
        let mut todo = Todo::default();
        assert_eq!(todo.list.count, 0);
        for tab in 0..TABS {
            assert_eq!(
                model(
                    tab,
                    &todo,
                    &Dictations::default(),
                    &Chat::default(),
                    0,
                    true
                )
                .tabs[0]
                    .count,
                None,
                "tab {tab}"
            );
        }
        todo.list.count = 2;
        assert_eq!(
            model(1, &todo, &Dictations::default(), &Chat::default(), 0, true).tabs[0].count,
            Some(2)
        );
    }

    /// Spec 1049 7.6, AC-7: the model asks Swift for Retry only while the note says To do could
    /// not be read; a failed action's note goes without it.
    #[test]
    fn retry_is_sent_only_with_a_failed_read() {
        let mut todo = Todo::default();
        let unread = panel_todo::List {
            unread: true,
            ..panel_todo::List::default()
        };
        todo.read(unread, 0);
        let m = model(0, &todo, &Dictations::default(), &Chat::default(), 0, true);
        assert_eq!(
            (m.note.as_deref(), m.retry),
            (Some(panel_todo::READ_FAILED), true)
        );
        todo.failed("Couldn't reach Gmail.".to_owned());
        assert!(!model(0, &todo, &Dictations::default(), &Chat::default(), 0, true).retry);
    }

    fn row(id: &str, kind: &str, icon: &str, title: &str, actions: &[&str]) -> Row {
        Row {
            id: id.to_owned(),
            kind: kind.to_owned(),
            icon: icon.to_owned(),
            title: title.to_owned(),
            sender: None,
            note: None,
            soon: None,
            warn: false,
            actions: actions.iter().map(|a| (*a).to_owned()).collect(),
            done: false,
            back: None,
        }
    }

    /// Spec 1049 AC-3, interface.md "The model, version 1": To do with each kind of row, the
    /// "n more" and "n done" lines, a selection and the GitHub offer is the golden file
    /// `v1-todo.json`, the file Swift's test decodes too (the plan's example, as written).
    #[test]
    fn golden_model_todo() {
        let some = |s: &str| Some(s.to_owned());
        let model = Model {
            v: MODEL_V,
            tab: 0,
            date: "Thursday 17 December".into(),
            tabs: vec![
                TabHead {
                    id: "tab:todo".into(),
                    title: "To do".into(),
                    count: Some(4),
                },
                TabHead {
                    id: "tab:chat".into(),
                    title: "Chat".into(),
                    count: None,
                },
                TabHead {
                    id: "tab:dictations".into(),
                    title: "Dictations".into(),
                    count: None,
                },
            ],
            rows: vec![
                Row {
                    note: some("09:30"),
                    soon: some("in 1 h 30 min"),
                    ..row(
                        "event:evt-standup",
                        "event",
                        "calendar",
                        "Standup",
                        &["join"],
                    )
                },
                row(
                    "waiting:connector:gmail",
                    "waiting",
                    "approval",
                    "Gmail asks to send a message",
                    &["review"],
                ),
                Row {
                    note: some("overdue"),
                    warn: true,
                    ..row("task:12", "task", "you", "Call the bank", &["done"])
                },
                Row {
                    note: some("due 16:00"),
                    warn: true,
                    done: true,
                    ..row("task:13", "task", "github", "Fix the login page", &["done"])
                },
                Row {
                    note: some("due 17:00"),
                    warn: true,
                    ..row("task:15", "task", "you", "Send the invoice", &["done"])
                },
                Row {
                    note: some("new"),
                    ..row("task:16", "task", "linear", "Plan the sprint", &["done"])
                },
                row(
                    "task:17",
                    "task",
                    "you",
                    "Write the quarterly summary of every team's numbers for the board meeting",
                    &["done"],
                ),
                Row {
                    sender: some("Sam Rivera"),
                    note: some("2 h"),
                    ..row(
                        "mail:14",
                        "mail",
                        "mail",
                        "Lunch on Thursday?",
                        &["reply", "draft", "more"],
                    )
                },
            ],
            more: some("2 more in HyperMe"),
            done_line: some("3 done"),
            selected: some("task:12"),
            offer: Some(Offer {
                row_id: "task:13".into(),
                question: "Close #350 in GitHub?".into(),
                full: "Close AndresHG/HyperMe#350 in GitHub too?".into(),
                keys: true,
            }),
            menu: None,
            remind: None,
            pick: None,
            held: true,
            empty: panel_todo::EMPTY.to_owned(),
            note: None,
            retry: false,
            info: None,
            chat: None,
            ask: Ask {
                placeholder: "Ask Hyper".into(),
                text: String::new(),
                caret: 0,
                phase: "idle".into(),
                line: String::new(),
                rev: 0,
                seen: 0,
            },
        };
        holds_golden(&model, "v1-todo.json");
    }

    /// To do with a to-do put off below another, at 10:30 on a Thursday (specs/1291-alerts).
    fn todo_put_off() -> Todo {
        use panel_todo::{Line, Source, build};
        let line = |id, title: &str| Line {
            id,
            title: title.to_owned(),
            marks: Vec::new(),
            reply: false,
            source: "you".to_owned(),
            sender: None,
            returned: false,
            back: None,
        };
        let src = Source {
            lines: vec![line(12, "Send the invoice")],
            later: vec![
                Line {
                    marks: vec!["due 16:00".to_owned()],
                    back: Some("15:30".to_owned()),
                    ..line(21, "Call the bank")
                },
                Line {
                    back: Some("Thu 24, 09:00".to_owned()),
                    ..line(22, "Water the plants")
                },
            ],
            ..Source::default()
        };
        let mut todo = Todo::default();
        let mut list = build(&src, &std::collections::HashSet::new());
        list.date = "Thursday 17 December".to_owned();
        todo.read(list, 0);
        todo.choices = [
            (1, "In 30 minutes", "11:00"),
            (2, "In 1 hour", "11:30"),
            (3, "In 3 hours", "13:30"),
            (4, "Tomorrow", "Fri 18, 09:00"),
            (5, "Monday", "Mon 21, 09:00"),
        ]
        .map(|(key, label, at)| RemindItem {
            key,
            label: label.to_owned(),
            at: at.to_owned(),
        })
        .to_vec();
        todo
    }

    /// Specs/1291-alerts AC-14, AC-15 (R-20, R-21, R-30, R-31): a to-do that can be put off, two
    /// that are, the choices open on one and its field: the golden file `v1-todo-put-off.json`,
    /// which Swift's test decodes too.
    #[test]
    fn golden_model_todo_put_off() {
        let mut todo = todo_put_off();
        todo.selected = Some(1);
        todo.remind = Some("task:21".to_owned());
        assert!(todo.pick_on(21, (String::new(), 0), 0));
        let model = model(0, &todo, &Dictations::default(), &Chat::default(), 0, true);
        holds_golden(&model, "v1-todo-put-off.json");
    }

    /// Specs/1291-alerts AC-13, AC-14 (R-21): "6 Pick a day and time" makes the ask box its field,
    /// only when the box may take the keyboard: ↵ sends its words as a time and never as a
    /// question, a refusal is the red line, and Esc or another tab gives the box its own words back.
    #[test]
    fn the_ask_box_is_the_field_for_a_day_and_time() {
        let fake = Fake::default();
        let mut panel = open_panel();
        let (mut todo, mut dictations, mut chat) =
            (todo_put_off(), Dictations::default(), Chat::default());
        chat.ask.edited("What is left".to_owned(), 4);
        let pick = PanelEvent::Intent(Intent {
            row_id: "task:12".to_owned(),
            action: "remind:6".to_owned(),
        });
        let mut send = |event: &PanelEvent, allowed: bool, todo: &mut Todo, chat: &mut Chat| {
            let state = (todo, &mut dictations, chat, 0);
            let then = panel.on_event(event, FLIP, || allowed, state, &fake);
            (then, panel.tab)
        };
        send(&pick, false, &mut todo, &mut chat);
        assert_eq!(
            (todo.pick.is_some(), chat.ask.text.as_str()),
            (false, "What is left")
        );

        send(&pick, true, &mut todo, &mut chat);
        assert_eq!(chat.ask.text, "");
        assert_eq!(*fake.calls.borrow(), ["update tab 0", "focus_box true"]);
        let submit = |chat: &Chat, text: &str| {
            PanelEvent::AskSubmit(Submit {
                text: text.to_owned(),
                repeat: false,
                rev: chat.ask.rev,
            })
        };
        let words = submit(&chat, "today at 1");
        assert_eq!(
            send(&words, true, &mut todo, &mut chat),
            (
                Then::Todo(Do::Remind {
                    tasks: vec![12],
                    action: "remind_words",
                    value: Some("today at 1".to_owned()),
                }),
                0
            )
        );
        todo.not_put_off(&[12], "That time has already passed".to_owned());
        let shown = model(0, &todo, &Dictations::default(), &chat, 0, true);
        assert_eq!(shown.note.as_deref(), Some("That time has already passed"));
        assert_eq!(shown.ask.placeholder, PICK_PLACEHOLDER);

        let rev = chat.ask.rev;
        assert_eq!(
            send(&PanelEvent::AskEscape, true, &mut todo, &mut chat).0,
            Then::Escape
        );
        assert_eq!(todo.pick, None);
        assert_eq!(
            (chat.ask.text.as_str(), chat.ask.caret),
            ("What is left", 4)
        );
        assert_ne!(chat.ask.rev, rev, "Swift draws the box's own words again");

        send(&pick, true, &mut todo, &mut chat);
        send(&PanelEvent::Tab(Tab { n: 1 }), true, &mut todo, &mut chat);
        assert_eq!((todo.pick, chat.ask.text.as_str()), (None, "What is left"));
    }

    /// Specs/1291-alerts AC-13 (R-21): a click elsewhere ends the field and gives the box its own words
    /// back; closing the panel ends it too, with the box empty as after any close (spec 1049 5.5), so
    /// the next question is never read as a day.
    #[test]
    fn letting_the_box_go_or_closing_ends_the_field() {
        let fake = Fake::default();
        let mut panel = open_panel();
        let (mut todo, mut dictations, mut chat) =
            (todo_put_off(), Dictations::default(), Chat::default());
        assert!(todo.pick_on(12, ("What is left".to_owned(), 4), 0));
        chat.ask.edited("thurs".to_owned(), 5);
        let state = (&mut todo, &mut dictations, &mut chat, 0);
        let then = panel.on_event(&PanelEvent::AskRelease, FLIP, || true, state, &fake);
        assert_eq!(then, Then::Release);
        assert_eq!(todo.pick, None);
        assert_eq!(
            (chat.ask.text.as_str(), chat.ask.caret),
            ("What is left", 4)
        );
        assert_eq!(*fake.calls.borrow(), ["update tab 0"]);

        assert!(todo.pick_on(12, ("What is left".to_owned(), 4), 0));
        chat.ask.edited("thurs".to_owned(), 5);
        end_box(&mut todo, &mut chat);
        assert_eq!((todo.pick, chat.ask.text.as_str()), (None, ""));
    }

    /// Specs/1291-alerts AC-14 (R-20): a choice is drawn at once, without its menu, so ⇧↵ straight
    /// after it asks Swift for the choices anew.
    #[test]
    fn a_choice_takes_its_menu_off_the_model() {
        let fake = Fake::default();
        let mut panel = open_panel();
        let (mut todo, mut dictations, mut chat) =
            (todo_put_off(), Dictations::default(), Chat::default());
        todo.remind = Some("task:12".to_owned());
        let choice = PanelEvent::Intent(Intent {
            row_id: "task:12".to_owned(),
            action: "remind:2".to_owned(),
        });
        let state = (&mut todo, &mut dictations, &mut chat, 0);
        let then = panel.on_event(&choice, FLIP, || true, state, &fake);
        assert!(matches!(then, Then::Todo(Do::Remind { tasks, .. }) if tasks == [12]));
        assert_eq!(*fake.calls.borrow(), ["update tab 0"]);
        assert_eq!(todo.remind_view(0), None);
    }

    /// Specs/1291-alerts AC-13 (R-21; spec 1049 5.5): a question that fails while the box asks for a
    /// day and time gives its words back to the box's own text, not to the field.
    #[test]
    fn a_question_that_fails_leaves_the_field_alone() {
        let (mut todo, mut chat) = (todo_put_off(), Chat::default());
        chat.asked("What is left", None);
        assert!(todo.pick_on(12, (chat.ask.text.clone(), chat.ask.caret), 0));
        chat.ask.edited("thurs".to_owned(), 5);
        let rev = chat.ask.rev;
        ask_failed(
            &mut todo,
            &mut chat,
            "What is left",
            None,
            "No connection".to_owned(),
        );
        assert_eq!(
            (chat.ask.text.as_str(), chat.ask.caret, chat.ask.rev),
            ("thurs", 5, rev)
        );
        assert_eq!(chat.note.as_deref(), Some("No connection"));
        assert!(end_pick(&mut todo, &mut chat));
        assert_eq!(
            (chat.ask.text.as_str(), chat.ask.caret),
            ("What is left", 12)
        );
    }

    /// Spec 1049 AC-8, 5.6, R-14a (`OFFER_ARM_MS` and `keyedWhileActing`, `QuickSheet.svelte:75`,
    /// `:177`, `:247`): ↵ answers the GitHub offer only once it has been on screen 400 ms, and an
    /// early ↵ is swallowed, never taken as the next row's action; an offer that came while a key
    /// was pressed during the tick (the second ↵ of a double ↵) is answered only by a click. The
    /// model's `keys` says which, so Swift shows the ⏎ hint only when ↵ answers.
    #[test]
    fn offer_arm_and_held_key() {
        use panel_todo::{Key, Line, Source, build};
        let src = Source {
            lines: vec![
                Line {
                    id: 13,
                    title: "Fix the login page".into(),
                    marks: Vec::new(),
                    reply: false,
                    source: "github".into(),
                    sender: None,
                    returned: false,
                    back: None,
                },
                Line {
                    id: 14,
                    title: "Call the bank".into(),
                    marks: Vec::new(),
                    reply: false,
                    source: "you".into(),
                    sender: None,
                    returned: false,
                    back: None,
                },
            ],
            ..Source::default()
        };
        let ask = || Some("Close it in GitHub too?".to_owned());
        let fresh = || {
            let mut todo = Todo::default();
            todo.read(build(&src, &std::collections::HashSet::new()), 0);
            todo.selected = Some(0);
            todo
        };

        // Armed after 400 ms: an early ↵ does nothing and keeps the offer, a later one says yes.
        let mut todo = fresh();
        assert_eq!(todo.key(Key::Enter, 0), Do::Tick { task: 13, n: 1 });
        todo.ticked(1, ask(), 1000);
        let offer = model(
            0,
            &todo,
            &Dictations::default(),
            &Chat::default(),
            1000,
            true,
        )
        .offer
        .unwrap();
        assert_eq!((offer.row_id.as_str(), offer.keys), ("task:13", false));
        assert_eq!(todo.key(Key::Enter, 1399), Do::Nothing);
        assert!(todo.offer.is_some(), "an early ↵ leaves the offer");
        assert_eq!(todo.arms_at(1399), Some(1400));
        assert!(
            model(
                0,
                &todo,
                &Dictations::default(),
                &Chat::default(),
                1400,
                true
            )
            .offer
            .unwrap()
            .keys
        );
        assert_eq!(
            todo.key(Key::Enter, 1400),
            Do::Answer {
                task: 13,
                close: true
            }
        );
        assert_eq!(
            model(
                0,
                &todo,
                &Dictations::default(),
                &Chat::default(),
                1400,
                true
            )
            .offer,
            None
        );

        // A key while the tick ran (a double ↵): ↵ never answers, however long it shows.
        let mut todo = fresh();
        assert_eq!(todo.key(Key::Enter, 0), Do::Tick { task: 13, n: 1 });
        assert_eq!(todo.key(Key::Enter, 10), Do::Nothing);
        todo.ticked(1, ask(), 1000);
        assert!(
            !model(
                0,
                &todo,
                &Dictations::default(),
                &Chat::default(),
                9000,
                true
            )
            .offer
            .unwrap()
            .keys
        );
        assert_eq!(todo.arms_at(9000), None);
        assert_eq!(todo.key(Key::Enter, 9000), Do::Nothing);
        assert_eq!(
            todo.intent("task:13", "offer_yes", 9000),
            Do::Answer {
                task: 13,
                close: true
            }
        );

        // Not now is a click too; another key leaves the offer unanswered and does its own job.
        let mut todo = fresh();
        todo.key(Key::Enter, 0);
        todo.ticked(1, ask(), 0);
        assert_eq!(
            todo.intent("task:13", "offer_no", 10),
            Do::Answer {
                task: 13,
                close: false
            }
        );
        let mut todo = fresh();
        todo.key(Key::Enter, 0);
        todo.ticked(1, ask(), 0);
        assert_eq!(todo.key(Key::Down, 5000), Do::Draw);
        assert_eq!(todo.offer, None);
        assert_eq!(todo.selected_id(5000).as_deref(), Some("task:14"));
    }

    /// Spec 1049 5.4, 5.7: the keys the sheet's holder takes are the native panel's: ↑ ↓ ↵ ⌘↵ ⇧↵
    /// and ⌘Z for To do's rows, ⌘1 to ⌘3 for the tabs, ⌘↑ for Home; Esc is the runtime's own and
    /// ⌘4 does nothing.
    #[cfg(target_os = "macos")]
    #[test]
    fn panel_keys_map_to_the_panel() {
        use panel_todo::Key;
        let cases = [
            (CardKey::Up, Some(PanelKey::Todo(Key::Up))),
            (CardKey::Down, Some(PanelKey::Todo(Key::Down))),
            (CardKey::Return, Some(PanelKey::Todo(Key::Enter))),
            (CardKey::CmdReturn, Some(PanelKey::Todo(Key::CmdEnter))),
            (CardKey::ShiftReturn, Some(PanelKey::Todo(Key::ShiftEnter))),
            (CardKey::CmdZ, Some(PanelKey::Todo(Key::Undo))),
            (CardKey::CmdUp, Some(PanelKey::PopOut)),
            (CardKey::CmdDigit(1), Some(PanelKey::Tab(0))),
            (CardKey::CmdDigit(3), Some(PanelKey::Tab(2))),
            (CardKey::CmdDigit(4), None),
            (CardKey::Escape, None),
        ];
        for (card, want) in cases {
            assert_eq!(panel_key(card), want, "{card:?}");
        }
    }

    /// Spec 1049 R-9 (review of slice 3): a read of To do is taken in only while the panel it
    /// was started for is the one open; never after it closed, nor into a later opening.
    #[test]
    fn a_read_is_taken_only_by_its_own_open_panel() {
        assert!(takes_read(Some((3, true)), 3));
        assert!(!takes_read(Some((3, false)), 3));
        assert!(!takes_read(Some((4, true)), 3));
        assert!(!takes_read(None, 3));
    }

    /// Spec 1049 R-11, AC-8: the perf mark of the panel's leaving says why it left, so the end to
    /// end check tells the Draft's first frame from the 250 ms fallback.
    #[test]
    fn the_leaving_mark_says_why() {
        assert_eq!(left_mark(Leave::Drawn(DRAFT_DRAWN)), "panel left drawn");
        assert_eq!(left_mark(Leave::Timeout(7)), "panel left timeout");
    }

    /// Spec 1049 R-11, AC-8: the native panel a Draft took the place of is ordered out only once
    /// the page reports the Draft's first frame (`pill_drawn("draft")`) or on the timeout of that
    /// same close; not on another kind's frame, not with nothing leaving, and never once the
    /// panel opened again.
    #[test]
    fn the_panel_leaves_only_once_the_draft_is_drawn() {
        let closed = Some((7, false));
        assert!(orders_out(Some(7), closed, Leave::Drawn(DRAFT_DRAWN)));
        assert!(orders_out(Some(7), closed, Leave::Timeout(7)));
        // Another first frame (a dictation's, the web sheet's) is not the Draft's.
        assert!(!orders_out(Some(7), closed, Leave::Drawn("recording")));
        assert!(!orders_out(Some(7), closed, Leave::Drawn("sheet")));
        // The timeout of an earlier close.
        assert!(!orders_out(Some(7), closed, Leave::Timeout(6)));
        // Nothing waits to leave (a normal close ordered it out at once).
        assert!(!orders_out(None, closed, Leave::Drawn(DRAFT_DRAWN)));
        // Opened again, by this or a later opening: the window is the new panel's.
        assert!(!orders_out(
            Some(7),
            Some((7, true)),
            Leave::Drawn(DRAFT_DRAWN)
        ));
        assert!(!orders_out(Some(7), Some((8, true)), Leave::Timeout(7)));
        assert!(!orders_out(
            Some(7),
            Some((8, false)),
            Leave::Drawn(DRAFT_DRAWN)
        ));
        assert!(!orders_out(Some(7), None, Leave::Drawn(DRAFT_DRAWN)));
        assert!(DRAFT_DRAWN_WAIT <= std::time::Duration::from_millis(250));
    }

    /// Spec 1049 interface.md `hm_panel_open`, R-9: a new opening's first frame draws this
    /// opening's read of To do, not the last opening's rows, with nothing selected and no menu;
    /// only with no read before the open do the last rows show until the read after it.
    #[test]
    fn the_opening_model_is_this_openings_read() {
        let task = |id: i64, title: &str| panel_todo::Line {
            id,
            title: title.to_owned(),
            marks: Vec::new(),
            reply: false,
            source: "you".to_owned(),
            sender: None,
            returned: false,
            back: None,
        };
        let list = |lines| {
            panel_todo::build(
                &panel_todo::Source {
                    lines,
                    ..panel_todo::Source::default()
                },
                &std::collections::HashSet::new(),
            )
        };
        let panel = open_panel();
        let mut todo = Todo::default();
        todo.read(list(vec![task(1, "Old row")]), 0);
        todo.key(panel_todo::Key::Down, 0);
        assert!(todo.selected_id(0).is_some());

        let opened = panel.opening_model(
            &mut todo,
            (&Dictations::default(), &Chat::default()),
            Some(list(vec![task(2, "New row")])),
            &[],
            10,
        );
        let titles: Vec<&str> = opened.rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(titles, ["New row"]);
        assert_eq!(opened.tabs[0].count, Some(1));
        assert_eq!((opened.selected, opened.menu), (None, None));

        // No read before the open: the last rows, nothing selected.
        let kept = panel.opening_model(
            &mut todo,
            (&Dictations::default(), &Chat::default()),
            None,
            &[],
            20,
        );
        assert_eq!(kept.rows[0].title, "New row");
        assert_eq!(kept.selected, None);

        // Opened from an alert, the box asks when at once (specs/1291-alerts AC-20, R-25); the next
        // opening asks nothing.
        let mut open = |asks: &[(TaskId, String)]| {
            let chat = Chat::default();
            let shown =
                panel.opening_model(&mut todo, (&Dictations::default(), &chat), None, asks, 30);
            (shown.pick, shown.ask.line, shown.ask.placeholder)
        };
        assert_eq!(
            open(&[(2, "New row".to_owned())]),
            (
                Some("task:2".to_owned()),
                "When to remind you of New row".to_owned(),
                PICK_PLACEHOLDER.to_owned()
            )
        );
        assert_eq!(open(&[]).0, None);
    }

    /// Spec 1049 5.4, 5.6 (AC-8): while the ⋯ menu shows (⇧↵, or Swift's `menu_opened` on a
    /// click) the panel keys let go so the menu gets ↑ ↓ ↵ Esc; once it closed (`menu_closed` or
    /// an item) they are held again, also when its row left first; otherwise nothing changes.
    #[test]
    fn the_keys_let_go_while_the_menu_shows() {
        assert_eq!(menu_keys(false, true), Some(MenuKeys::LetGo));
        assert_eq!(menu_keys(true, false), Some(MenuKeys::Hold));
        assert_eq!(menu_keys(true, true), None);
        assert_eq!(menu_keys(false, false), None);
        // Through To do: ⇧↵ opens it, Esc in the menu (its `menu_closed`) closes only the menu.
        let mut todo = Todo::default();
        todo.read(
            panel_todo::build(
                &panel_todo::Source {
                    lines: vec![panel_todo::Line {
                        id: 14,
                        title: "Lunch on Thursday?".to_owned(),
                        marks: Vec::new(),
                        reply: true,
                        source: "mail".to_owned(),
                        sender: Some("Sam Rivera".to_owned()),
                        returned: false,
                        back: None,
                    }],
                    ..panel_todo::Source::default()
                },
                &std::collections::HashSet::new(),
            ),
            0,
        );
        todo.key(panel_todo::Key::Down, 0);
        todo.key(panel_todo::Key::ShiftEnter, 0);
        assert_eq!(menu_keys(false, todo.menu.is_some()), Some(MenuKeys::LetGo));
        assert_eq!(
            todo.intent("mail:14", "menu_closed", 0),
            panel_todo::Do::Draw
        );
        assert_eq!(menu_keys(true, todo.menu.is_some()), Some(MenuKeys::Hold));
    }

    /// R-17a: the native panel unless the app starts with `HYPERME_NATIVE_PANEL=0`, the way back to
    /// the web sheet; any other value keeps it, so a slip leaves nobody on the old one.
    #[test]
    fn only_0_brings_the_web_sheet_back() {
        for on in [None, Some("1"), Some(""), Some("false"), Some("00")] {
            assert!(switch_on(on), "{on:?}");
        }
        assert!(!switch_on(Some("0")));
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
        /// The row ids of each model drawn by `update`.
        drawn: RefCell<Vec<Vec<String>>>,
    }

    impl Renderer for Fake {
        fn geometry_context(&self, values: &[f64]) {
            self.calls
                .borrow_mut()
                .push(format!("context {}", values.len()));
        }
        fn open(&self, _: u64, model: &[u8], frame: Frame, side: u8, parented: bool) {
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
            self.drawn
                .borrow_mut()
                .push(m.rows.into_iter().map(|r| r.id).collect());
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
        Panel::opened(Some(Place::bottom_centre(LAPTOP)), LAPTOP, SHEET_DEFAULT, 0)
    }

    /// Spec 1049 AC-2: an event from the panel reaches its handler: a tab click draws the model
    /// on that tab; `placed` keeps Rust's frame and side and turns
    /// Hyper; the box's release gives the keyboard back. Nothing reaches a closed panel.
    #[test]
    fn an_event_reaches_the_handler() {
        let fake = Fake::default();
        let mut panel = open_panel();
        let tab = decode(kind::TAB, br#"{"n":2}"#).unwrap();
        assert_eq!(
            panel.on_event(
                &tab,
                FLIP,
                || true,
                (
                    &mut Todo::default(),
                    &mut Dictations::default(),
                    &mut Chat::default(),
                    0
                ),
                &fake
            ),
            Then::Tab(2)
        );
        assert_eq!(*fake.calls.borrow(), ["update tab 2"]);
        assert_eq!(panel.tab, 2);
        let placed = decode(
            kind::PLACED,
            br#"{"frame":{"x":100,"y":200,"w":420,"h":520},"side":"down_right"}"#,
        )
        .unwrap();
        assert_eq!(
            panel.on_event(
                &placed,
                FLIP,
                || true,
                (
                    &mut Todo::default(),
                    &mut Dictations::default(),
                    &mut Chat::default(),
                    0
                ),
                &fake
            ),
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
            panel.on_event(
                &release,
                FLIP,
                || true,
                (
                    &mut Todo::default(),
                    &mut Dictations::default(),
                    &mut Chat::default(),
                    0
                ),
                &fake
            ),
            Then::Release
        );
        panel.open = false;
        assert_eq!(
            panel.on_event(
                &tab,
                FLIP,
                || true,
                (
                    &mut Todo::default(),
                    &mut Dictations::default(),
                    &mut Chat::default(),
                    0
                ),
                &fake
            ),
            Then::Nothing
        );
        assert_eq!(fake.calls.borrow().len(), 1);
    }

    /// Spec 1049 AC-2: `ask_focus` is a request: the box gets `focus_box(true)` only when the
    /// runtime's check (`box_may_take_cursor`, with its `KeyHolder` bookkeeping) allows it.
    #[test]
    fn ask_focus_gets_focus_box_only_when_allowed() {
        let focus = decode(kind::ASK_FOCUS, b"").unwrap();
        let fake = Fake::default();
        let mut panel = open_panel();
        panel.on_event(
            &focus,
            FLIP,
            || false,
            (
                &mut Todo::default(),
                &mut Dictations::default(),
                &mut Chat::default(),
                0,
            ),
            &fake,
        );
        assert!(fake.calls.borrow().is_empty());
        let asked = std::cell::Cell::new(0);
        panel.on_event(
            &focus,
            FLIP,
            || {
                asked.set(asked.get() + 1);
                true
            },
            (
                &mut Todo::default(),
                &mut Dictations::default(),
                &mut Chat::default(),
                0,
            ),
            &fake,
        );
        assert_eq!(asked.get(), 1);
        assert_eq!(*fake.calls.borrow(), ["focus_box true"]);
    }

    /// Spec 1049 R-14c, AC-10b: opened with Hyper hidden, the panel has no parent and lies beside
    /// where Hyper would rest, the bottom centre; with Hyper shown, beside Hyper, as its child.
    #[test]
    fn opened_with_hyper_hidden_has_no_parent() {
        let hidden = Panel::opened(None, LAPTOP, SHEET_DEFAULT, 0);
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
        let shown = Panel::opened(Some(place), LAPTOP, SHEET_DEFAULT, 0);
        assert!(shown.parented);
        assert_eq!(
            shown.side,
            geometry::sheet(place, LAPTOP, SHEET_DEFAULT).side
        );
        assert_eq!(shown.cell, place.cell());
    }

    // ---- Slice 6: resize, hop and drop ----

    /// Hyper at the laptop's bottom right, in its right third: the panel opens up-left of it.
    fn bottom_right() -> Place {
        Place {
            edge: Edge::Bottom,
            origin: Point {
                x: 1300.0,
                y: LAPTOP.bottom() - geometry::MARGIN - geometry::CELL,
            },
        }
    }

    fn size(width: f64, height: f64) -> Size {
        Size { width, height }
    }

    fn drag(width: f64, height: f64, done: bool) -> Grip {
        Grip::Drag {
            size: size(width, height),
            done,
        }
    }

    fn handle(panel: &mut Panel, event: &PanelEvent) -> Then {
        panel.on_event(
            event,
            FLIP,
            || true,
            (
                &mut Todo::default(),
                &mut Dictations::default(),
                &mut Chat::default(),
                0,
            ),
            &Fake::default(),
        )
    }

    /// Spec 1049 AC-5, 5.3 (spec 391 R-38, R-39): the grip's size is kept between the minimum and
    /// the room on the panel's side, 12 pt inside the usable area, and the corner beside Hyper
    /// never moves: beside Hyper (up-left at the bottom right), straight above it leaning left
    /// (its right edge stays), and centred over it at the bottom centre (its middle stays).
    #[test]
    fn resize_clamps_to_the_room() {
        let lean = Place {
            edge: Edge::Bottom,
            origin: Point {
                x: 900.0,
                ..bottom_right().origin
            },
        };
        // Where the corner beside Hyper is: the panel's right edge, or its middle, and its bottom.
        type Near = fn(Rect) -> (f64, f64);
        let cases: [(Place, PanelSide, Near); 3] = [
            (bottom_right(), PanelSide::UpLeft, |f| {
                (f.right(), f.bottom())
            }),
            (lean, PanelSide::Above, |f| (f.right(), f.bottom())),
            (Place::bottom_centre(LAPTOP), PanelSide::Above, |f| {
                (f.x + f.width / 2.0, f.bottom())
            }),
        ];
        for (place, side, near) in cases {
            let mut panel = Panel::opened(Some(place), LAPTOP, SHEET_DEFAULT, 0);
            assert_eq!(panel.side, side, "{place:?}");
            let corner = near(panel.frame);
            let cell = place.cell();
            // The room on the panel's side, 12 pt inside the laptop's usable area.
            let room = match side {
                PanelSide::UpLeft => size(
                    cell.x - geometry::GAP - (LAPTOP.x + geometry::MARGIN),
                    cell.bottom() - (LAPTOP.y + geometry::MARGIN),
                ),
                _ => size(
                    LAPTOP.width - 2.0 * geometry::MARGIN,
                    cell.y - geometry::GAP - (LAPTOP.y + geometry::MARGIN),
                ),
            };
            for (wanted, got) in [
                (size(500.0, 450.0), size(500.0, 450.0)),
                (size(10.0, 10.0), geometry::SHEET_MIN),
                (size(5000.0, 5000.0), room),
            ] {
                let what = format!("{place:?} asked {wanted:?}");
                let r = panel
                    .resize(drag(wanted.width, wanted.height, false), &[LAPTOP])
                    .expect(&what);
                assert_eq!((r.frame.size(), r.side), (got, side), "{what}");
                assert_eq!(panel.frame, r.frame, "{what}");
                assert!(LAPTOP.holds(&r.frame, geometry::MARGIN), "{what}: {r:?}");
                if wanted.width < 5000.0 {
                    assert_eq!(near(r.frame), corner, "{what}: the corner beside Hyper");
                }
            }
        }
    }

    /// Spec 1049 5.3: a late `resized` places nothing while Hyper is dragged or once the panel
    /// closed, and remembers nothing.
    #[test]
    fn no_resize_while_hyper_is_dragged_or_closed() {
        let mut dragged = open_panel();
        dragged.drag_started();
        let mut closed = open_panel();
        closed.open = false;
        for mut panel in [dragged, closed] {
            let before = panel.frame;
            assert!(panel.resize(drag(500.0, 450.0, true), &[LAPTOP]).is_none());
            assert_eq!((panel.frame, panel.saved), (before, SHEET_DEFAULT));
        }
    }

    /// Spec 1049 5.3 (spec 391 R-41): `resized` is the grip; the live sizes while it is dragged
    /// are placed and never remembered, and the size the panel shows when it is let go (`done`)
    /// is, once.
    #[test]
    fn resize_saves_only_on_done() {
        let mut panel = open_panel();
        let live = decode(kind::RESIZED, br#"{"w":500,"h":450,"done":false}"#).unwrap();
        assert_eq!(
            handle(&mut panel, &live),
            Then::Resize(drag(500.0, 450.0, false))
        );
        let r = panel.resize(drag(500.0, 450.0, false), &[LAPTOP]).unwrap();
        assert_eq!(r.save, None);
        assert_eq!(panel.saved, SHEET_DEFAULT);
        let up = decode(kind::RESIZED, br#"{"w":5000,"h":450,"done":true}"#).unwrap();
        assert_eq!(
            handle(&mut panel, &up),
            Then::Resize(drag(5000.0, 450.0, true))
        );
        let r = panel.resize(drag(5000.0, 450.0, true), &[LAPTOP]).unwrap();
        let shown = size(LAPTOP.width - 2.0 * geometry::MARGIN, 450.0);
        assert_eq!((r.frame.size(), r.save), (shown, Some(shown)));
        assert_eq!(panel.saved, shown, "followed by the next drag and opening");
    }

    /// #1235 (R-41): the panel shown shorter than its remembered 700 for lack of room. A drag of
    /// the grip that changes the width, or moves by a point or two, keeps the 700; one that makes
    /// the panel clearly shorter remembers that.
    #[test]
    fn a_side_short_of_room_keeps_its_remembered_length() {
        // Dragged past the length remembered: the new one is.
        assert_eq!(chosen(700.0, 600.0, 720.0, 400.0), 720.0);
        let short = Rect {
            height: 600.0,
            ..LAPTOP
        };
        let open = || {
            Panel::opened(
                Some(Place::bottom_centre(short)),
                short,
                size(500.0, 700.0),
                0,
            )
        };
        let shown = open().frame.size();
        assert!(shown.width == 500.0 && shown.height < 690.0, "{shown:?}");
        for (dw, dh, want) in [
            (40.0, 0.0, size(540.0, 700.0)),
            (-1.0, -2.0, size(499.0, 700.0)),
            (0.0, 30.0, size(500.0, 700.0)),
            (0.0, -40.0, size(500.0, shown.height - 40.0)),
        ] {
            let mut panel = open();
            let grip = drag(shown.width + dw, shown.height + dh, true);
            let r = panel.resize(grip, &[short]).unwrap();
            assert_eq!((r.save, panel.saved), (Some(want), want), "{dw} {dh}");
        }
        // Shown just over the least a panel may be, so there is no room for 12 pt less.
        assert_eq!(chosen(700.0, 406.0, 400.0, 400.0), 400.0);
        assert_eq!(chosen(700.0, 400.0, 400.0, 400.0), 700.0);
    }

    /// #1251 (R-11): a Draft opens at the panel's frame while Hyper is where the panel was placed
    /// against it, or hidden; once Hyper has moved and the panel not yet, beside Hyper.
    #[test]
    fn a_draft_opens_beside_hyper_when_the_panel_lags_behind() {
        let mut panel = open_panel();
        let here = panel.cell;
        let moved = cell(here.x - 200.0, here.y);
        assert_eq!(draft_frame(&panel, Some(here)), Some(panel.frame));
        assert_eq!(draft_frame(&panel, Some(moved)), None);
        assert_eq!(draft_frame(&panel, None), Some(panel.frame));
        // Dragged: as `close_in` hands the panel over, which ends the drag in the slot.
        panel.dragging = true;
        let slot = std::sync::Mutex::new(Some(panel));
        let closed = close_in(&slot, u64::MAX, &Fake::default(), None, |_| ()).unwrap();
        assert_eq!(draft_frame(&closed, Some(moved)), Some(panel.frame));
        assert!(guard(&slot).is_some_and(|p| !p.dragging));
        panel.dragging = false;
        panel.parented = false;
        assert_eq!(draft_frame(&panel, Some(moved)), Some(panel.frame));
    }

    /// Spec 1049 5.3 (spec 391 R-40): a double-click on the grip places the panel at 420 by 520
    /// and remembers that, even where the room shows it smaller.
    #[test]
    fn grip_reset_saves_the_default() {
        let mut panel = open_panel();
        panel.resize(drag(700.0, 700.0, true), &[LAPTOP]).unwrap();
        let reset = decode(kind::GRIP_RESET, b"").unwrap();
        assert_eq!(handle(&mut panel, &reset), Then::Resize(Grip::Reset));
        let r = panel.resize(Grip::Reset, &[LAPTOP]).unwrap();
        assert_eq!(
            (r.frame.size(), r.save),
            (SHEET_DEFAULT, Some(SHEET_DEFAULT))
        );
        assert_eq!(panel.saved, SHEET_DEFAULT);
        let short = Rect {
            height: 450.0,
            ..LAPTOP
        };
        let mut panel = Panel::opened(
            Some(Place::bottom_centre(short)),
            short,
            size(700.0, 700.0),
            0,
        );
        let r = panel.resize(Grip::Reset, &[short]).unwrap();
        assert!(r.frame.height < SHEET_DEFAULT.height, "{r:?}");
        assert_eq!(r.save, Some(SHEET_DEFAULT));
    }

    /// `placed` as Swift sends it for the panel at `frame` on `side` with Hyper's cell at `hyper`.
    fn placed(frame: Rect, side: &str, hyper: Rect) -> PanelEvent {
        PanelEvent::Placed(Placed {
            frame: to_appkit(frame, FLIP),
            side: side.into(),
            hyper: Some(to_appkit(hyper, FLIP)),
        })
    }

    /// Spec 1049 AC-6 (5.2, R-54, #1107): a `placed` with another side during a drag of Hyper is
    /// a hop: Rust's side follows, so Hyper's sheet side does (`Then::Turn`, read back by
    /// `native_bubble::mac::sync_sheet`), and the drag's rest moves the panel with Hyper from
    /// there, not by the whole drag again.
    #[test]
    fn a_hop_moves_hypers_side() {
        let mut panel = Panel::opened(Some(bottom_right()), LAPTOP, SHEET_DEFAULT, 0);
        assert_eq!(panel.side, PanelSide::UpLeft);
        panel.drag_started();
        let at = cell(400.0, 700.0);
        let hopped = Rect {
            x: at.right() + geometry::GAP,
            y: at.bottom() - 520.0,
            ..panel.frame
        };
        assert_eq!(
            handle(&mut panel, &placed(hopped, "up_right", at)),
            Then::Turn(PanelSide::UpRight)
        );
        assert_eq!(panel.side, PanelSide::UpRight);
        // The same side again, with no grip held, still turns Hyper: only the grip's own frames
        // have nothing to turn.
        assert_eq!(
            handle(&mut panel, &placed(hopped, "up_right", at)),
            Then::Turn(PanelSide::UpRight)
        );
        assert_eq!(panel.drag_ended(cell(300.0, 650.0)), Then::Touch);
        assert_eq!(
            panel.frame,
            Rect {
                x: hopped.x - 100.0,
                y: hopped.y - 50.0,
                ..hopped
            }
        );
    }

    /// Spec 1049 AC-6, 5.2 "Drop" (Q-3, R-8; reviews of PR 1232): straight above Hyper, dragged
    /// to the right edge and back in one drag, the panel slides and keeps the offset the slide
    /// left, which the drop alone cannot say. Replayed sample by sample through the geometry
    /// function as Swift does, Rust's frame is the panel's own at the drop, whichever of the
    /// panel's and Hyper's events is handled first, and the glide after it sends no place.
    #[test]
    fn drop_after_a_slide_is_where_the_panel_is() {
        for panel_first in [true, false] {
            let mut panel = open_panel();
            assert_eq!(panel.side, PanelSide::Above);
            let (home, opened) = (panel.cell, panel.frame);
            panel.drag_started();
            // The panel's offset from Hyper is kept between samples, as a child window.
            let (mut hyper, mut frame) = (home, opened);
            for dx in [0.0, 200.0, 400.0, 600.0, 400.0, 200.0, 0.0] {
                let next = cell(home.x + dx, home.y);
                frame.x += next.x - hyper.x;
                hyper = next;
                let f = geometry::follow(
                    hyper,
                    frame,
                    PanelSide::Above,
                    SHEET_DEFAULT,
                    &[LAPTOP],
                    None,
                )
                .unwrap();
                assert!(!f.hopped);
                frame = f.frame;
            }
            assert!(opened.x - frame.x > 50.0, "it slid: {frame:?}");
            let report = placed(frame, "above", hyper);
            if panel_first {
                handle(&mut panel, &report);
                panel.drag_ended(hyper);
            } else {
                panel.drag_ended(hyper);
                handle(&mut panel, &report);
            }
            assert_eq!(
                (panel.frame, panel.cell),
                (frame, hyper),
                "panel's event first: {panel_first}"
            );
            assert!(panel.holds_pointer((frame.x + 1.0, frame.y + 1.0)));
            let before = (panel.frame, panel.side);
            let f = panel
                .replace(hyper, &[LAPTOP], SHEET_DEFAULT, true)
                .unwrap();
            assert!(!sent_again(before, &f), "{f:?}");
        }
    }

    /// Spec 1049 5.2 "Drop" (Q-3): let go where its side has no room for the remembered size but
    /// has for the smallest, and the other side has room for both, the panel keeps its side
    /// through the glide after the drop, smaller; Reset position's glide may hop. The two quiet
    /// minutes count from the drop (R-8), and a closed panel does nothing.
    #[test]
    fn drop_keeps_the_side_and_restarts_idle() {
        // 380 pt to Hyper's left, inside the margin and the gap.
        let left = cell(400.0, 700.0);
        let mut panel = Panel::opened(Some(bottom_right()), LAPTOP, SHEET_DEFAULT, 0);
        panel.drag_started();
        assert_eq!(panel.drag_ended(left), Then::Touch);
        assert!(!panel.holds_idle_at(None));
        let mut reset = panel;
        let f = panel.replace(left, &[LAPTOP], SHEET_DEFAULT, true).unwrap();
        assert_eq!((f.side, f.hopped), (PanelSide::UpLeft, false));
        assert_eq!(f.frame.width, 380.0);
        let f = reset
            .replace(left, &[LAPTOP], SHEET_DEFAULT, false)
            .unwrap();
        assert_eq!((f.side, f.hopped), (PanelSide::UpRight, true));
        let mut closed = open_panel();
        closed.open = false;
        closed.drag_started();
        assert_eq!(closed.drag_ended(left), Then::Nothing);
    }

    /// Spec 1049 5.2 "Drop" (review of PR 1232): flicked towards the left edge, the panel may be let
    /// go inside the 400 ms hold with its side too narrow to use, or with no room at all. The hop
    /// the drag forced is made after the glide, at the remembered size and inside the margin; it is
    /// never left a sliver or partly off screen.
    #[test]
    fn a_flick_let_go_inside_the_hold_still_hops() {
        for x in [200.0, 100.0, 4.0] {
            let mut panel = Panel::opened(Some(bottom_right()), LAPTOP, SHEET_DEFAULT, 0);
            let hyper = cell(x, 700.0);
            panel.drag_started();
            panel.drag_ended(hyper);
            let f = panel
                .replace(hyper, &[LAPTOP], SHEET_DEFAULT, true)
                .unwrap();
            assert_eq!((f.side, f.hopped), (PanelSide::UpRight, true), "{x}");
            assert_eq!(f.frame.size(), SHEET_DEFAULT, "{x}");
            assert!(LAPTOP.holds(&f.frame, geometry::MARGIN), "{x}: {f:?}");
            assert_eq!(panel.frame, f.frame);
        }
    }

    /// #1239 AC-5, AC-8 (D-10): the same for a panel made as wide or as tall as the laptop
    /// allows, where the other side never holds the whole size: let go with its side too small, it
    /// is on the other side, usable and inside the margin.
    #[test]
    fn a_very_wide_or_tall_panel_let_go_on_an_unusable_side_hops() {
        let size = |width, height| Size { width, height };
        let bottom = Place::bottom_centre(LAPTOP);
        let (wide, tall) = (size(1488.0, 520.0), size(420.0, 785.0));
        for (place, hyper, saved, side) in [
            (bottom_right(), cell(100.0, 830.0), wide, PanelSide::UpRight),
            (bottom_right(), cell(12.0, 830.0), wide, PanelSide::UpRight),
            (bottom, cell(708.0, 60.0), tall, PanelSide::Below),
            (bottom, cell(708.0, 45.0), tall, PanelSide::Below),
        ] {
            let mut panel = Panel::opened(Some(place), LAPTOP, saved, 0);
            panel.drag_started();
            panel.drag_ended(hyper);
            let f = panel.replace(hyper, &[LAPTOP], saved, true).unwrap();
            assert_eq!((f.side, f.hopped), (side, true), "{hyper:?}");
            assert!(LAPTOP.holds(&f.frame, geometry::MARGIN), "{f:?}");
            assert!(f.frame.width >= geometry::SHEET_MIN.width, "{f:?}");
            assert!(f.frame.height >= geometry::SHEET_MIN.height, "{f:?}");
            // Let go again in the same place, nothing moves.
            let again = panel.replace(hyper, &[LAPTOP], saved, true).unwrap();
            assert_eq!((again.frame, again.hopped), (f.frame, false));
        }
    }

    /// #1239 AC-5, AC-7 (review): on small screens too, where the other side is usable but barely:
    /// the panel let go on a side with a strip, or no room at all, is on the other one.
    #[test]
    fn on_a_small_screen_a_panel_let_go_on_a_strip_hops() {
        for (width, height, (x, y), below, saved) in [
            (1280.0, 706.0, (21.0, 467.7), true, (1080.0, 480.0)),
            (1147.0, 650.0, (849.0, 473.9), true, (721.0, 611.0)),
            (1024.0, 570.0, (530.0, 459.6), true, (891.0, 461.0)),
            (1024.0, 545.0, (12.0, 49.0), false, (420.0, 520.0)),
            // Up to the top and back inside the hold: worse than before #1239 (second review).
            (1024.0, 540.0, (464.0, 469.0), true, (420.0, 520.0)),
        ] {
            let area = Rect {
                x: 0.0,
                y: 37.0,
                width,
                height,
            };
            let saved = Size {
                width: saved.0,
                height: saved.1,
            };
            let mut panel = Panel::opened(Some(Place::bottom_centre(area)), area, saved, 0);
            let hyper = cell(x, y);
            panel.side = if below {
                PanelSide::Below
            } else {
                PanelSide::Above
            };
            panel.cell = hyper;
            panel.frame.y = if below {
                hyper.bottom() + 8.0
            } else {
                hyper.y - 8.0 - panel.frame.height
            };
            panel.drag_started();
            panel.drag_ended(hyper);
            let f = panel.replace(hyper, &[area], saved, true).unwrap();
            let want = if below {
                PanelSide::Above
            } else {
                PanelSide::Below
            };
            assert_eq!((f.side, f.hopped), (want, true), "{width} by {height}");
            assert!(area.holds(&f.frame, geometry::MARGIN), "{f:?}");
            assert!(f.frame.height >= geometry::SHEET_MIN.height, "{f:?}");
        }
    }

    /// #1243 (5.1, R-14b): the panel fades only when nothing takes its place, also when a card came
    /// between the sheet's end and the close. The numbers are interface.md's.
    #[cfg(target_os = "macos")] // `sheet_panel` is the Mac's
    #[test]
    fn the_panel_fades_only_when_nothing_takes_its_place() {
        for view in [None, Some("idle"), Some(crate::sheet_panel::KIND)] {
            assert!(!takes_place(view), "{view:?}");
        }
        for view in ["card", "recording"] {
            assert!(takes_place(Some(view)), "{view}");
        }
        assert_eq!((CLOSE_FADES, CLOSE_REPLACED), (0, 1));
    }

    /// Spec 1049 AC-5, 5.3 (spec 391 R-38; reviews of PR 1232): every size of one drag of the grip
    /// is laid from where the panel was when the grip was taken, so past the margin (where the
    /// panel slides and its middle passes Hyper's) and back gives the frame it had, for a panel
    /// leaning left and one centred near an edge, and an earlier frame's late `placed` changes
    /// nothing. The next drag starts from where this one left the panel.
    #[test]
    fn resize_past_the_margin_and_back_returns() {
        let bottom = bottom_right().origin.y;
        for (hyper, x) in [(cell(900.0, bottom), 576.0), (cell(252.0, bottom), 90.0)] {
            let mut panel = open_panel();
            panel.cell = hyper;
            panel.frame.x = x;
            let start = panel.frame;
            let mut last = start.width;
            for w in [500.0, 700.0, 900.0, 1200.0, 1000.0, 600.0] {
                let r = panel.resize(drag(w, 520.0, false), &[LAPTOP]).unwrap();
                assert_eq!(r.frame.width, w, "{hyper:?} from {last}");
                assert!(LAPTOP.holds(&r.frame, geometry::MARGIN), "{r:?}");
                last = w;
                let late = placed(start, "above", hyper);
                assert_eq!(handle(&mut panel, &late), Then::Nothing);
            }
            let r = panel.resize(drag(420.0, 520.0, true), &[LAPTOP]).unwrap();
            assert_eq!(r.frame, start, "{hyper:?}");
            assert_eq!(panel.grip, None);
        }
    }

    /// Spec 1049 5.3 (spec 391 R-39, R-40; review of PR 1232): the pointer pulled past the panel's
    /// other edge asks for zero or less: the panel is at its minimum, and let go there, the
    /// minimum is remembered.
    #[test]
    fn a_grip_pulled_past_the_other_edge_is_the_minimum() {
        let mut panel = open_panel();
        let up = decode(kind::RESIZED, br#"{"w":-40,"h":0,"done":true}"#).unwrap();
        assert_eq!(
            handle(&mut panel, &up),
            Then::Resize(drag(-40.0, 0.0, true))
        );
        let r = panel.resize(drag(-40.0, 0.0, true), &[LAPTOP]).unwrap();
        assert_eq!(
            (r.frame.size(), r.save),
            (geometry::SHEET_MIN, Some(geometry::SHEET_MIN))
        );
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
            panel.replace(cell(100.0, 100.0), &[LAPTOP], SHEET_DEFAULT, false),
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
            closed.replace(cell(100.0, 100.0), &[LAPTOP], SHEET_DEFAULT, false),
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
        panel.replace(snap, &[LAPTOP], SHEET_DEFAULT, false);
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
        let opened = open_in(
            &slot,
            area,
            1,
            SHEET_DEFAULT,
            &Fake::default(),
            || (),
            || {
                seen.set(
                    slot.lock()
                        .unwrap()
                        .is_some_and(|p| p.open && p.opening == 1),
                );
                true
            },
        );
        assert!(seen.get(), "set before the check");
        assert_eq!(opened, Opened::Open(slot.lock().unwrap().unwrap()));
        let replaced = open_in(
            &slot,
            area,
            2,
            SHEET_DEFAULT,
            &Fake::default(),
            || (),
            || false,
        );
        assert_eq!(replaced, Opened::Replaced);
        assert!(!slot.lock().unwrap().unwrap().open, "undone");
        // Opened again (5) while 4 was being checked: undoing 4 leaves 5 alone.
        let late = open_in(
            &slot,
            area,
            4,
            SHEET_DEFAULT,
            &Fake::default(),
            || (),
            || {
                *slot.lock().unwrap() = Some(Panel {
                    opening: 5,
                    ..open_panel()
                });
                false
            },
        );
        assert_eq!(late, Opened::Replaced);
        assert!(
            slot.lock()
                .unwrap()
                .is_some_and(|p| p.open && p.opening == 5)
        );
        // Item 5: no screen, nothing set.
        let empty = std::sync::Mutex::new(None::<Panel>);
        assert_eq!(
            open_in(
                &empty,
                None,
                6,
                SHEET_DEFAULT,
                &Fake::default(),
                || (),
                || true
            ),
            Opened::NoScreen
        );
        assert!(empty.lock().unwrap().is_none());
    }

    /// A renderer that lets another thread's work in as soon as the panel's slot is free while
    /// the commands of a close are sent (#1271).
    struct Racing<'a> {
        slot: &'a std::sync::Mutex<Option<Panel>>,
        fake: &'a Fake,
        other: RefCell<Option<Box<dyn FnOnce() + 'a>>>,
    }

    impl Racing<'_> {
        fn let_in(&self) {
            if self.slot.try_lock().is_ok()
                && let Some(other) = self.other.take()
            {
                other();
            }
        }
    }

    impl Renderer for Racing<'_> {
        fn geometry_context(&self, _: &[f64]) {}
        fn open(&self, _: u64, _: &[u8], _: Frame, _: u8, _: bool) {}
        fn update(&self, _: &[u8]) {}
        fn place(&self, _: Frame, _: u8, _: bool) {}
        fn close(&self, cause: u8) {
            self.let_in();
            self.fake.close(cause);
        }
        fn focus_box(&self, on: bool) {
            self.let_in();
            self.fake.focus_box(on);
        }
    }

    /// #1271 AC-2: a close marks the panel closed and queues its commands in one step, so an
    /// opening on another thread comes before both or after both, never between them, where its
    /// window would go while Rust holds it for open.
    #[test]
    fn an_opening_never_comes_between_a_close_and_its_commands() {
        let area = Some((Some(Place::bottom_centre(LAPTOP)), LAPTOP));
        for hides in [Some(0), None] {
            let slot = std::sync::Mutex::new(None::<Panel>);
            let fake = Fake::default();
            open_in(
                &slot,
                area,
                1,
                SHEET_DEFAULT,
                &Fake::default(),
                || (),
                || true,
            );
            let opens = || {
                open_in(
                    &slot,
                    area,
                    3,
                    SHEET_DEFAULT,
                    &Fake::default(),
                    || (),
                    || true,
                );
                fake.calls.borrow_mut().push("open 3".to_owned());
            };
            let racing = Racing {
                slot: &slot,
                fake: &fake,
                other: RefCell::new(Some(Box::new(opens))),
            };
            assert!(close_in(&slot, 2, &racing, hides, |_| ()).is_some());
            racing.let_in();
            let mut want = vec!["focus_box false", "close 0", "open 3"];
            if hides.is_none() {
                want.remove(1);
            }
            assert_eq!(*fake.calls.borrow(), want);
            assert!(guard(&slot).is_some_and(|p| p.open && p.opening == 3));
        }
    }

    /// #1271 AC-1: a close that comes late, for a view change older than the open panel's
    /// opening, leaves that panel alone; the opening itself ended the older panel, first.
    #[test]
    fn a_late_close_leaves_a_newer_opening_alone() {
        let area = Some((Some(Place::bottom_centre(LAPTOP)), LAPTOP));
        let slot = std::sync::Mutex::new(None::<Panel>);
        let fake = Fake::default();
        let left = Cell::new(0);
        let close = |ended, hides| {
            close_in(&slot, ended, &fake, hides, |p| left.set(p.opening)).map(|p| p.opening)
        };
        open_in(
            &slot,
            area,
            1,
            SHEET_DEFAULT,
            &Fake::default(),
            || (),
            || true,
        );
        // The view ended at 2; before its close got here, the panel opened again at 3.
        let end_older = || {
            assert_eq!(close(3, Some(0)), Some(1));
        };
        let opened = open_in(&slot, area, 3, SHEET_DEFAULT, &fake, end_older, || true);
        assert!(matches!(opened, Opened::Open(p) if p.opening == 3));
        assert_eq!(*fake.calls.borrow(), ["focus_box false", "close 0"]);
        assert_eq!(left.get(), 1, "the older opening left once, as any close");
        for hides in [Some(0), None] {
            assert_eq!(close(2, hides), None);
        }
        assert!(guard(&slot).is_some_and(|p| p.open && p.opening == 3));
        assert_eq!(fake.calls.borrow().len(), 2, "nothing more is sent");
        // Its own end closes it, once.
        assert_eq!(close(4, Some(0)), Some(3));
        assert_eq!(close(4, Some(0)), None);
        assert_eq!(fake.calls.borrow().len(), 4);
    }

    /// #1271 AC-4: an opening held up until a newer one is on screen changes nothing.
    #[test]
    fn a_late_opening_leaves_a_newer_one_alone() {
        let area = Some((Some(Place::bottom_centre(LAPTOP)), LAPTOP));
        let slot = std::sync::Mutex::new(None::<Panel>);
        let newer = open_in(
            &slot,
            area,
            3,
            SHEET_DEFAULT,
            &Fake::default(),
            || (),
            || true,
        );
        let late = open_in(
            &slot,
            area,
            1,
            SHEET_DEFAULT,
            &Fake::default(),
            || (),
            || false,
        );
        assert_eq!(late, Opened::Replaced);
        assert_eq!(newer, Opened::Open(guard(&slot).unwrap()));
        // What it still has to draw and set, once held up after its own check, is dropped too.
        let now = *guard(&slot);
        assert!(still_open(now.as_ref(), 3));
        assert!(!still_open(now.as_ref(), 1), "a newer one is open");
        let closed = now.map(|p| Panel { open: false, ..p });
        assert!(!still_open(closed.as_ref(), 3), "closed since");
        assert!(!still_open(None, 3));
    }

    /// #1271: the panel closed for a Draft and its window is still up; Hyper is clicked and yet
    /// another view takes the slot before that opening is checked. Undoing it takes the window
    /// off the screen, as the Draft's own order out is refused from then on.
    #[test]
    fn an_opening_undone_leaves_no_window_of_an_older_one() {
        let area = Some((Some(Place::bottom_centre(LAPTOP)), LAPTOP));
        let slot = std::sync::Mutex::new(None::<Panel>);
        let fake = Fake::default();
        open_in(&slot, area, 1, SHEET_DEFAULT, &fake, || (), || true);
        close_in(&slot, 2, &fake, None, |_| ());
        let undone = open_in(&slot, area, 3, SHEET_DEFAULT, &fake, || (), || false);
        assert_eq!(undone, Opened::Replaced);
        let now = guard(&slot).map(|p| (p.opening, p.open));
        assert!(!orders_out(Some(1), now, Leave::Timeout(1)));
        assert_eq!(*fake.calls.borrow(), ["focus_box false", "close 1"]);
    }

    /// #1243, #1271: a card ends a fade once, before anything opened after it; a panel opened
    /// again during its fade stays, and its next fade can still be ended.
    #[test]
    fn a_card_ends_a_fade_and_never_a_newer_opening() {
        let area = Some((Some(Place::bottom_centre(LAPTOP)), LAPTOP));
        let slot = std::sync::Mutex::new(None::<Panel>);
        let fading = AtomicBool::new(true);
        let fake = Fake::default();
        open_in(&slot, area, 1, SHEET_DEFAULT, &fake, || (), || true);
        make_way_in(&slot, &fading, &fake);
        assert!(fake.calls.borrow().is_empty(), "the open panel stays");
        assert!(fading.load(Ordering::SeqCst));
        close_in(&slot, 2, &fake, None, |_| ());
        fake.calls.borrow_mut().clear();
        let opens = || {
            open_in(&slot, area, 3, SHEET_DEFAULT, &fake, || (), || true);
            fake.calls.borrow_mut().push("open 3".to_owned());
        };
        let racing = Racing {
            slot: &slot,
            fake: &fake,
            other: RefCell::new(Some(Box::new(opens))),
        };
        make_way_in(&slot, &fading, &racing);
        racing.let_in();
        make_way_in(&slot, &fading, &fake);
        assert_eq!(*fake.calls.borrow(), ["close 1", "open 3"]);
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
        assert_eq!(
            panel.replace_for(1, moved, &[LAPTOP], SHEET_DEFAULT, false),
            None
        );
        assert_eq!(panel.cell, home);
        assert!(
            panel
                .replace_for(2, moved, &[LAPTOP], SHEET_DEFAULT, false)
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
        let mut panel = Panel::opened(Some(place), LAPTOP, SHEET_DEFAULT, 0);
        let home = Place::bottom_centre(LAPTOP).cell();
        let f = panel
            .replace(home, &[LAPTOP, DESK], SHEET_DEFAULT, false)
            .expect("placed again");
        assert!(LAPTOP.holds(&f.frame, geometry::MARGIN), "{f:?}");
        assert!(!f.frame.overlaps(&home));
        assert_eq!((panel.frame, panel.cell), (f.frame, home));
        // The laptop's screen went: the panel follows Hyper onto the desk.
        let on_desk = cell(1600.0, 900.0);
        let f = panel
            .replace(on_desk, &[DESK], SHEET_DEFAULT, false)
            .unwrap();
        assert!(DESK.holds(&f.frame, geometry::MARGIN), "{f:?}");
    }

    /// Spec 1049 5.6 (coordinator, 19 December 2026): the holder takes ⇧↵ only while To do
    /// shows with a mail row selected; with a task, nothing selected or another tab it reaches
    /// the app in front.
    #[test]
    fn shift_return_is_the_panels_only_on_a_selected_row_with_a_menu() {
        use panel_todo::{Line, Source, build};
        let line = |id, reply| Line {
            id,
            title: "Lunch on Thursday?".into(),
            marks: Vec::new(),
            reply,
            source: if reply { "mail" } else { "you" }.into(),
            sender: None,
            returned: false,
            back: None,
        };
        let mut todo = Todo::default();
        let src = Source {
            lines: vec![line(12, false), line(14, true)],
            ..Source::default()
        };
        todo.read(build(&src, &std::collections::HashSet::new()), 0);
        assert!(!wants_shift_return(0, &todo, 0));
        todo.selected = Some(0);
        assert!(wants_shift_return(0, &todo, 0));
        todo.selected = Some(1);
        assert!(wants_shift_return(0, &todo, 0));
        assert!(!wants_shift_return(1, &todo, 0));
    }

    /// Interface.md, "The model, version 1": slice 2 has no rows, so each tab says it is empty in
    /// its own words; Chat and Dictations never show To do's line.
    #[test]
    fn each_tab_says_it_is_empty() {
        assert_eq!(
            model(
                0,
                &Todo::default(),
                &Dictations::default(),
                &Chat::default(),
                0,
                true
            )
            .empty,
            panel_todo::EMPTY
        );
        assert_eq!(
            model(
                1,
                &Todo::default(),
                &Dictations::default(),
                &Chat::default(),
                0,
                true
            )
            .empty,
            "No chats yet"
        );
        assert_eq!(
            model(
                2,
                &Todo::default(),
                &Dictations::default(),
                &Chat::default(),
                0,
                true
            )
            .empty,
            "No dictations yet"
        );
    }

    /// Spec 1049 5.7, R-13: To do's rows, lines, selection and offer show only on To do, while
    /// its count stays on its tab head; an intent reaches To do and asks for Home's command, ⌘2
    /// shows Chat, To do's keys do nothing on Chat, and ⌘↑ opens Home.
    #[test]
    fn to_do_shows_on_its_tab_and_its_intents_and_keys_reach_it() {
        use panel_todo::{Key, Line, Source, build};
        let mut todo = Todo::default();
        todo.read(
            build(
                &Source {
                    lines: vec![Line {
                        id: 12,
                        title: "Call the bank".into(),
                        marks: vec!["overdue".into()],
                        reply: false,
                        source: "you".into(),
                        sender: None,
                        returned: false,
                        back: None,
                    }],
                    done_today: 2,
                    ..Source::default()
                },
                &std::collections::HashSet::new(),
            ),
            0,
        );
        todo.selected = Some(0);
        let on = model(0, &todo, &Dictations::default(), &Chat::default(), 0, true);
        assert_eq!(on.rows.len(), 1);
        assert_eq!(on.selected.as_deref(), Some("task:12"));
        assert_eq!(on.done_line.as_deref(), Some("2 done"));
        assert_eq!(on.tabs[0].count, Some(1));
        let off = model(1, &todo, &Dictations::default(), &Chat::default(), 0, true);
        assert!(off.rows.is_empty());
        assert_eq!((off.selected, off.done_line), (None, None));
        assert_eq!(off.tabs[0].count, Some(1));

        let fake = Fake::default();
        let mut panel = open_panel();
        // 5.4: the model says whether the keys are held, as the panel knows it.
        assert!(
            panel
                .model(&todo, &Dictations::default(), &Chat::default(), 0)
                .held
        );
        panel.held = false;
        assert!(
            !panel
                .model(&todo, &Dictations::default(), &Chat::default(), 0)
                .held
        );
        let tick = decode(kind::INTENT, br#"{"row_id":"task:12","action":"done"}"#).unwrap();
        assert_eq!(
            panel.on_event(
                &tick,
                FLIP,
                || true,
                (
                    &mut todo,
                    &mut Dictations::default(),
                    &mut Chat::default(),
                    0
                ),
                &fake
            ),
            Then::Todo(Do::Tick { task: 12, n: 1 })
        );
        let down = PanelKey::Todo(Key::Down);
        assert_eq!(
            panel.on_key(
                down,
                (&mut todo, &mut Dictations::default(), &mut Chat::default()),
                0,
                &fake
            ),
            Then::Touch
        );
        assert_eq!(*fake.calls.borrow(), ["update tab 0"]);
        assert_eq!(
            panel.on_key(
                PanelKey::Tab(1),
                (&mut todo, &mut Dictations::default(), &mut Chat::default()),
                0,
                &fake
            ),
            Then::Tab(1)
        );
        assert_eq!(todo.selected, None);
        assert_eq!(
            panel.on_key(
                down,
                (&mut todo, &mut Dictations::default(), &mut Chat::default()),
                0,
                &fake
            ),
            Then::Touch
        );
        assert_eq!(todo.selected, None, "To do's keys wait on Chat");
        assert_eq!(
            panel.on_key(
                PanelKey::PopOut,
                (&mut todo, &mut Dictations::default(), &mut Chat::default()),
                0,
                &fake
            ),
            Then::PopOut
        );
        panel.open = false;
        assert_eq!(
            panel.on_key(
                down,
                (&mut todo, &mut Dictations::default(), &mut Chat::default()),
                0,
                &fake
            ),
            Then::Nothing
        );
    }

    /// Spec 1049 5.7, AC-7 (review of PR 1143): a switch to Dictations, by a click on its tab or
    /// ⌘3, reads it before the switch draws: the first frame shows the new read, never the rows
    /// of an older one, so no key acts on them. A read that a later one overtook is dropped.
    #[test]
    fn a_switch_to_dictations_draws_a_fresh_read_first() {
        use panel_dictations::Dictation;
        let tab = |n| decode(kind::TAB, format!(r#"{{"n":{n}}}"#).as_bytes()).unwrap();
        assert!(reads_dictations_first(Some(&tab(2)), None));
        assert!(!reads_dictations_first(Some(&tab(0)), None));
        assert!(reads_dictations_first(None, Some(PanelKey::Tab(2))));
        assert!(!reads_dictations_first(None, Some(PanelKey::Tab(1))));
        assert!(!reads_dictations_first(
            None,
            Some(PanelKey::Todo(panel_todo::Key::Down))
        ));

        let mut d = three_dictations();
        let late = d.next_read();
        let n = d.next_read();
        let newest = Dictation {
            id: 42,
            at: "10:01".into(),
            text: Some("A new one.".into()),
            failed: false,
            message: None,
            has_audio: true,
        };
        assert!(take_read(&mut d, n, Some(vec![newest])));
        assert!(
            !take_read(&mut d, late, None),
            "an overtaken read is dropped"
        );
        let fake = Fake::default();
        let mut panel = open_panel();
        panel.on_event(
            &tab(2),
            FLIP,
            || true,
            (&mut Todo::default(), &mut d, &mut Chat::default(), 0),
            &fake,
        );
        assert_eq!(*fake.drawn.borrow(), [vec!["dictation:42".to_owned()]]);
    }

    /// Spec 1049 AC-7 (5.4, 5.7): on Chat, ↓, ↵ and ⌘↵ never act on Dictations' rows.
    #[test]
    fn chat_keys_never_reach_dictations() {
        use panel_todo::Key;
        let mut todo = Todo::default();
        let mut d = three_dictations();
        let fake = Fake::default();
        let mut panel = open_panel();
        panel.on_key(
            PanelKey::Tab(1),
            (&mut todo, &mut d, &mut Chat::default()),
            0,
            &fake,
        );
        for k in [Key::Down, Key::Enter, Key::CmdEnter] {
            assert_eq!(
                panel.on_key(
                    PanelKey::Todo(k),
                    (&mut todo, &mut d, &mut Chat::default()),
                    0,
                    &fake
                ),
                Then::Touch,
                "{k:?}"
            );
        }
        assert_eq!(d.selected, None);
    }

    /// Spec 1049 AC-7 (7.6): Retry stands beside Dictations' note only after a failed read, not
    /// after a failed copy or paste.
    #[test]
    fn dictations_retry_only_with_a_failed_read() {
        let mut d = three_dictations();
        d.failed("Couldn't copy.".into());
        let m = model(2, &Todo::default(), &d, &Chat::default(), 0, true);
        assert_eq!(
            (m.note.as_deref(), m.retry),
            (Some("Couldn't copy."), false)
        );
        d.read(None);
        let m = model(2, &Todo::default(), &d, &Chat::default(), 0, true);
        assert_eq!(
            (m.note.as_deref(), m.retry),
            (Some(panel_dictations::READ_FAILED), true)
        );
    }

    /// Spec 1049 5.5 (a failure is one red line with Retry): Retry stands beside Chat's note
    /// after a failed read or ask, not after a failed copy or link.
    #[test]
    fn chat_retry_only_with_a_failed_read_or_ask() {
        let mut chat = a_thread();
        chat.failed("Only web links open from Chat".into());
        let m = model(1, &Todo::default(), &Dictations::default(), &chat, 0, true);
        assert_eq!(
            (m.note.as_deref(), m.retry),
            (Some("Only web links open from Chat"), false)
        );
        chat.read(Err(()));
        let m = model(1, &Todo::default(), &Dictations::default(), &chat, 0, true);
        assert_eq!(
            (m.note.as_deref(), m.retry),
            (Some(panel_chat::READ_FAILED), true)
        );
    }

    /// Spec 1049 AC-7 (5.7, R-9): a tab number past the last tab shows Dictations, and the read
    /// before the switch happens for it too (tabs 0 to 2: a_switch_to_dictations_draws_a_fresh_read_first).
    #[test]
    fn reads_first_follows_the_tab_shown() {
        for n in 3..=u8::MAX {
            let mut panel = open_panel();
            let shown = panel.on_key(
                PanelKey::Tab(n),
                (
                    &mut Todo::default(),
                    &mut Dictations::default(),
                    &mut Chat::default(),
                ),
                0,
                &Fake::default(),
            );
            assert_eq!(
                reads_dictations_first(None, Some(PanelKey::Tab(n))),
                shown == Then::Tab(2),
                "{n}"
            );
        }
    }

    /// Spec 1049 AC-7 (5.7): a History item as Dictations' row: its time in the zone's offset at
    /// the dictation's own start, its text only when done and not empty, failed only when failed.
    #[cfg(target_os = "macos")]
    #[test]
    fn dictation_of_an_item() {
        let item = |state: &str, text: Option<&str>| crate::home::ItemView {
            id: 7,
            started_ms: 1_766_137_320_000, // 2025-12-19 09:42:00 UTC
            app: None,
            language: None,
            text: text.map(str::to_owned),
            state: state.to_owned(),
            message: None,
            has_audio: true,
            sample: false,
            actions: Vec::new(),
            heard: None,
            audio_ms: 0,
            instruction: None,
        };
        // The offset is the zone's at the dictation's own start, not at any other instant.
        let offset = |at: time::UtcDateTime| {
            if at.unix_timestamp() == 1_766_137_320 {
                time::UtcOffset::from_hms(1, 0, 0).unwrap()
            } else {
                time::UtcOffset::UTC
            }
        };
        let d = mac::dictation_of(item("done", Some("Hi.")), offset);
        assert_eq!(
            (d.at.as_str(), d.text.as_deref(), d.failed),
            ("10:42", Some("Hi."), false)
        );
        let d = mac::dictation_of(item("done", Some("")), offset);
        assert_eq!(d.text, None);
        let d = mac::dictation_of(item("failed", Some("partial")), offset);
        assert_eq!((d.text, d.failed), (None, true));
        let d = mac::dictation_of(item("working", Some("partial")), offset);
        assert_eq!((d.text, d.failed), (None, false));
    }

    /// Three dictations, as the golden file and the wiring test use them: a done one with a long
    /// text, a second done one, and a failed one with its audio.
    fn three_dictations() -> Dictations {
        use panel_dictations::Dictation;
        let done = |id, at: &str, text: &str| Dictation {
            id,
            at: at.into(),
            text: Some(text.into()),
            failed: false,
            message: None,
            has_audio: true,
        };
        let mut d = Dictations::default();
        d.read(Some(vec![
            done(
                41,
                "09:42",
                "Remind me to send the quarterly numbers to the team before Friday's review, and \
                 attach last week's slides so everyone can compare the two.",
            ),
            done(40, "09:15", "Sounds good, see you at noon."),
            Dictation {
                id: 39,
                at: "08:58".into(),
                text: None,
                failed: true,
                message: Some("Couldn't reach the speech service".into()),
                has_audio: true,
            },
        ]));
        d
    }

    /// Spec 1049 AC-11, interface.md "The model, version 1": Dictations with a long done line, a
    /// second one and a failed one with Retry, the first selected and "Copied" on the quiet line,
    /// is the golden file `v1-dictations.json`, which Swift's test decodes and draws.
    #[test]
    fn golden_model_dictations() {
        let mut d = three_dictations();
        d.selected = Some(0);
        d.copied();
        // The header's date is To do's, on every tab.
        let mut todo = Todo::default();
        todo.list.date = "Thursday 17 December".into();
        holds_golden(
            &model(2, &todo, &d, &Chat::default(), 0, true),
            "v1-dictations.json",
        );
    }

    /// Spec 1049 AC-7, R-12, R-13: on Dictations a click's `copy`, a double-click's `history` and
    /// Retry reach Home's commands, ↓ selects and ⌘↵ pastes again; To do's lines never show
    /// there, and Dictations' never on To do; ⇧↵ and To do's intents do nothing there.
    #[test]
    fn dictations_take_their_intents_and_keys_on_their_tab() {
        use panel_dictations::Act;
        use panel_todo::Key;
        let mut todo = Todo::default();
        todo.failed("Couldn't reach Gmail.".into());
        todo.info = Some(panel_todo::STILL_CLOSED.into());
        let mut d = three_dictations();
        let fake = Fake::default();
        let mut panel = open_panel();
        assert_eq!(
            panel.on_key(
                PanelKey::Tab(2),
                (&mut todo, &mut d, &mut Chat::default()),
                0,
                &fake
            ),
            Then::Tab(2)
        );
        let intent = |row: &str, action: &str| {
            decode(
                kind::INTENT,
                format!(r#"{{"row_id":"{row}","action":"{action}"}}"#).as_bytes(),
            )
            .unwrap()
        };
        let on = |panel: &mut Panel, e: &PanelEvent, todo: &mut Todo, d: &mut Dictations| {
            panel.on_event(e, FLIP, || true, (todo, d, &mut Chat::default(), 0), &fake)
        };
        assert_eq!(
            on(
                &mut panel,
                &intent("dictation:40", "copy"),
                &mut todo,
                &mut d
            ),
            Then::Dictations(Act::Copy(40))
        );
        assert_eq!(
            on(
                &mut panel,
                &intent("dictation:40", "history"),
                &mut todo,
                &mut d
            ),
            Then::Dictations(Act::History(40))
        );
        assert_eq!(
            on(
                &mut panel,
                &intent("dictation:39", "retry"),
                &mut todo,
                &mut d
            ),
            Then::Dictations(Act::Retry(39))
        );
        assert_eq!(
            on(&mut panel, &intent("task:12", "done"), &mut todo, &mut d),
            Then::Touch
        );
        d.selected = None;
        let key = |k| PanelKey::Todo(k);
        assert_eq!(
            panel.on_key(
                key(Key::Down),
                (&mut todo, &mut d, &mut Chat::default()),
                0,
                &fake
            ),
            Then::Touch
        );
        assert_eq!(
            panel.on_key(
                key(Key::CmdEnter),
                (&mut todo, &mut d, &mut Chat::default()),
                0,
                &fake
            ),
            Then::Dictations(Act::Paste(41))
        );
        assert_eq!(
            panel.on_key(
                key(Key::Enter),
                (&mut todo, &mut d, &mut Chat::default()),
                0,
                &fake
            ),
            Then::Dictations(Act::Copy(41))
        );
        assert_eq!(
            panel.on_key(
                key(Key::ShiftEnter),
                (&mut todo, &mut d, &mut Chat::default()),
                0,
                &fake
            ),
            Then::Touch
        );
        d.copied();
        let shown = panel.model(&todo, &d, &Chat::default(), 0);
        assert_eq!(shown.rows.len(), 3);
        assert_eq!(shown.selected.as_deref(), Some("dictation:41"));
        assert_eq!(
            (shown.note, shown.retry, shown.info.as_deref()),
            (None, false, Some("Copied"))
        );
        assert_eq!(shown.empty, panel_dictations::EMPTY);
        let to_do = model(0, &todo, &d, &Chat::default(), 0, true);
        assert_eq!(to_do.note.as_deref(), Some("Couldn't reach Gmail."));
        assert_eq!(to_do.info.as_deref(), Some(panel_todo::STILL_CLOSED));
        // A tab switch clears Dictations' selection, as To do's.
        panel.on_key(
            PanelKey::Tab(0),
            (&mut todo, &mut d, &mut Chat::default()),
            0,
            &fake,
        );
        assert_eq!(d.selected, None);
    }

    // ---- Slice 5: Chat and the ask box ----

    /// Spec 1049 AC-10, 7.6, R-14a (spec 391 R-23, the web box's `askKeys`): ↵ in the box sends
    /// its words only when nothing of a dictation is on its way; a held ↵ counts once; ↵ while
    /// listening ends the dictation and sends nothing; ↵ during "Writing…", while a question
    /// spoken into the box runs, before the first phase, while an ask is on its way, or with
    /// nothing typed sends nothing.
    #[test]
    fn ask_enter_phases() {
        use panel_chat::Phase::{Idle, Listening, Working, Writing};
        assert_eq!(ask_enter(Idle, false, false, false, "Hi"), Enter::Send);
        assert_eq!(ask_enter(Idle, true, false, false, "Hi"), Enter::Wait);
        assert_eq!(
            ask_enter(Listening, false, true, false, "Hi"),
            Enter::EndDictation
        );
        assert_eq!(
            ask_enter(Listening, true, true, false, ""),
            Enter::Wait,
            "the ↵ that ended the dictation, held, never ends or sends again"
        );
        for phase in [Writing, Working] {
            assert_eq!(
                ask_enter(phase, false, true, false, "Hi"),
                Enter::Wait,
                "{phase:?}"
            );
        }
        assert_eq!(
            ask_enter(Idle, false, true, false, "Hi"),
            Enter::Wait,
            "a dictation whose first phase has not come"
        );
        assert_eq!(ask_enter(Idle, false, false, true, "Hi"), Enter::Wait);
        assert_eq!(ask_enter(Idle, false, false, false, " \n "), Enter::Wait);
    }

    /// Spec 1049 AC-10 (R-22a: one update per frame): a streaming answer's changes are drawn at
    /// most once a frame: the first at once, none more while one is queued, and the next one a
    /// frame after the last draw.
    #[test]
    fn progress_draws_at_most_once_a_frame() {
        let mut frames = Coalesce::default();
        assert_eq!(frames.changed(100), Some(0));
        assert_eq!(frames.changed(101), None);
        assert_eq!(frames.changed(110), None);
        frames.drawn(100);
        assert_eq!(frames.changed(104), Some(FRAME_MS - 4));
        assert_eq!(frames.changed(110), None);
        frames.drawn(116);
        assert_eq!(frames.changed(140), Some(0));
    }

    /// Spec 1049 AC-10 (R-22a: one update per frame), with `mac::chat_progress`'s sleep: a stream
    /// that changes every 3 ms, each queued draw made after its [`frame_sleep`], is drawn at least
    /// a frame apart, and still drawn as it comes (not only at its end).
    #[test]
    fn a_stream_is_drawn_at_most_once_a_frame() {
        let mut frames = Coalesce::default();
        let mut queued: Option<u64> = None;
        let mut draws = Vec::new();
        for now in (0..200).step_by(3) {
            if let Some(at) = queued.filter(|&at| at <= now) {
                frames.drawn(at);
                draws.push(at);
                queued = None;
            }
            if let Some(wait) = frames.changed(now) {
                let slept = frame_sleep(wait).map_or(0, |d| d.as_millis() as u64);
                queued = Some(now + slept);
            }
        }
        draws.extend(queued);
        assert!(draws.len() >= 10, "{draws:?}");
        assert!(
            draws.windows(2).all(|w| w[1] - w[0] >= FRAME_MS),
            "{draws:?}"
        );
    }

    /// Spec 1049 AC-7 (5.7, R-9): an opening reads first the list of the tab it opens on, besides
    /// To do's: Dictations' on Dictations, Chat's thread on Chat, nothing more on To do.
    #[test]
    fn an_opening_reads_its_tab_first() {
        assert_eq!(opening_reads(0), (false, false));
        assert_eq!(opening_reads(1), (false, true));
        assert_eq!(opening_reads(2), (true, false));
    }

    /// #1142, AC-7: the re-read waits on the wall clock a second at a time, so after a sleep
    /// past its time it reads at once rather than as late as the Mac slept.
    #[test]
    fn the_reread_waits_on_the_wall_clock() {
        assert_eq!(reread_wait(100_000, 10_000), Some(1_000));
        assert_eq!(reread_wait(100_000, 99_700), Some(305));
        assert_eq!(reread_wait(100_000, 100_005), None);
        assert_eq!(reread_wait(100_000, 3_700_000), None);
    }

    /// Spec 1049 AC-7 (5.7, 7.6): Retry on a failed read of Chat reads again for the opening that
    /// shows Chat, and for nothing when the panel is closed or shows another tab.
    #[test]
    fn retry_reads_chat_again_only_on_chat() {
        assert_eq!(rereads_chat(Some((7, true, 1))), Some(7));
        assert_eq!(rereads_chat(Some((7, true, 0))), None);
        assert_eq!(rereads_chat(Some((7, true, 2))), None);
        assert_eq!(rereads_chat(Some((7, false, 1))), None);
        assert_eq!(rereads_chat(None), None);
    }

    fn intent(row: &str, action: &str) -> PanelEvent {
        decode(
            kind::INTENT,
            format!(r#"{{"row_id":"{row}","action":"{action}"}}"#).as_bytes(),
        )
        .unwrap()
    }

    /// A thread with a finished answer holding a link and a failed turn, as the golden file and
    /// the wiring test use it.
    fn a_thread() -> Chat {
        use panel_chat::{Asked, Thread, Turn};
        let mut chat = Chat::default();
        chat.read(Ok(Some(Thread {
            id: 9,
            mail: false,
            turns: vec![
                Turn {
                    id: 31,
                    question: "What's on tomorrow?".into(),
                    answer: Some(
                        "Standup at 09:30 and the design review at 14:00. The agenda is at \
                         https://example.com/agenda."
                            .into(),
                    ),
                    said: None,
                    state: Asked::Answered,
                    message: None,
                },
                Turn {
                    id: 32,
                    question: "Who is in the review?".into(),
                    answer: None,
                    said: None,
                    state: Asked::Failed,
                    message: Some("Couldn't reach the model".into()),
                },
            ],
        })));
        chat
    }

    /// The header's date, as To do reads it, on every tab.
    fn dated() -> Todo {
        let mut todo = Todo::default();
        todo.list.date = "Thursday 17 December".into();
        todo
    }

    /// Spec 1049 AC-3, AC-7 (interface.md, "Chat"): Chat with a done answer and its link range,
    /// a failed turn, "Copied", and words in the box with their caret is the golden file
    /// `v1-chat.json`, which Swift's test decodes and draws.
    #[test]
    fn golden_model_chat() {
        let mut chat = a_thread();
        chat.copied();
        chat.ask.edited("And on Friday?".into(), 14);
        holds_golden(
            &model(1, &dated(), &Dictations::default(), &chat, 0, true),
            "v1-chat.json",
        );
    }

    /// Spec 1049 AC-3, AC-7 (spec 391 R-22): Chat with no thread says "No chats yet" and sends
    /// no turn: `v1-chat-empty.json`.
    #[test]
    fn golden_model_chat_empty() {
        let m = model(
            1,
            &dated(),
            &Dictations::default(),
            &Chat::default(),
            0,
            true,
        );
        assert_eq!(m.empty, "No chats yet");
        holds_golden(&m, "v1-chat-empty.json");
    }

    /// Spec 1049 AC-3, AC-10: a question asked from the box streaming its answer as the last turn,
    /// while a dictation into the box is being written: `v1-chat-streaming.json`.
    #[test]
    fn golden_model_chat_streaming() {
        let mut chat = a_thread();
        chat.asked("And on Friday?", Some(9));
        chat.progress(9, "On Friday you have");
        chat.ask.phase = panel_chat::Phase::Writing;
        chat.ask.line = "Writing…".to_owned();
        holds_golden(
            &model(1, &dated(), &Dictations::default(), &chat, 0, true),
            "v1-chat-streaming.json",
        );
    }

    /// Spec 1049 AC-7, AC-10 (5.5, 5.7, R-13): ↵ in the box from To do asks a new thread and shows
    /// it at once on Chat, "Thinking…", the box emptied; ↵ again while it is on its way sends
    /// nothing; from Chat a question continues the thread shown. On Chat a click's `copy`, a
    /// link's `open`, Older and a failed ask's Retry reach Home's Chat commands, New draws the
    /// emptied tab, and To do's intents and keys do nothing there.
    #[test]
    fn the_box_asks_and_chat_takes_its_intents() {
        use panel_chat::Act as ChatAct;
        let fake = Fake::default();
        let mut panel = open_panel();
        let mut todo = Todo::default();
        let mut d = Dictations::default();
        let mut chat = a_thread();
        let submit = |text: &str, repeat: bool, rev: u32| {
            decode(
                kind::ASK_SUBMIT,
                format!(r#"{{"text":"{text}","repeat":{repeat},"rev":{rev}}}"#).as_bytes(),
            )
            .unwrap()
        };
        let mut on = |panel: &mut Panel, e: &PanelEvent, chat: &mut Chat| {
            panel.on_event(e, FLIP, || true, (&mut todo, &mut d, chat, 0), &fake)
        };
        assert_eq!(
            on(&mut panel, &submit(" What now? ", false, 0), &mut chat),
            Then::Ask {
                text: "What now?".into(),
                thread: None
            },
            "asked from To do, a question starts a thread"
        );
        assert_eq!(panel.tab, 1);
        let shown = panel.model(&Todo::default(), &Dictations::default(), &chat, 0);
        let last = shown.chat.unwrap().turns.pop().unwrap();
        assert_eq!(
            (last.id.as_str(), last.state.as_str()),
            (panel_chat::PENDING, "thinking")
        );
        assert_eq!(shown.ask.text, "");
        assert_eq!(*fake.calls.borrow(), ["update tab 1"]);
        assert_eq!(
            on(&mut panel, &submit("Again", false, chat.ask.rev), &mut chat),
            Then::Touch,
            "while it is on its way"
        );
        chat.carded();
        assert_eq!(
            on(&mut panel, &submit("Then?", false, chat.ask.rev), &mut chat),
            Then::Ask {
                text: "Then?".into(),
                thread: Some(9)
            },
            "from Chat it continues the thread shown"
        );
        let n = chat.next_read();
        chat.answered(n, Err(()));
        chat.read(Ok(None));
        let mut chat = a_thread();
        assert_eq!(
            on(&mut panel, &intent("turn:31", "copy"), &mut chat),
            Then::Chat(ChatAct::Copy(
                "Standup at 09:30 and the design review at 14:00. The agenda is at \
                 https://example.com/agenda."
                    .into()
            ))
        );
        assert_eq!(
            on(&mut panel, &intent("turn:31/link:0", "open"), &mut chat),
            Then::Chat(ChatAct::Open {
                href: "https://example.com/agenda".into(),
                thread: Some(9)
            })
        );
        assert_eq!(
            on(&mut panel, &intent("turn:32", "copy"), &mut chat),
            Then::Touch
        );
        assert_eq!(
            on(&mut panel, &intent("task:12", "done"), &mut chat),
            Then::Touch
        );
        assert_eq!(
            on(&mut panel, &intent("chat", "older"), &mut chat),
            Then::Chat(ChatAct::Older)
        );
        let drawn = fake.calls.borrow().len();
        assert_eq!(
            on(&mut panel, &intent("chat", "new"), &mut chat),
            Then::Touch
        );
        assert_eq!(
            fake.calls.borrow().len(),
            drawn + 1,
            "New draws the emptied tab"
        );
        assert!(chat.fresh);
        // A failed ask's Retry asks the same words again, shown at once; the box keeps its words.
        chat.asked("Lunch?", None);
        chat.ask_failed("Lunch?", None, "No connection".into());
        chat.ask.edited("typed since".into(), 5);
        let rev = chat.ask.rev;
        assert_eq!(
            on(&mut panel, &intent("ask", "retry"), &mut chat),
            Then::Ask {
                text: "Lunch?".into(),
                thread: None
            }
        );
        assert_eq!((chat.ask.text.as_str(), chat.ask.caret), ("typed since", 5));
        assert_eq!(
            chat.ask.rev, rev,
            "#1163: Retry leaves the box's text, so its rev stays"
        );
        assert!(chat.ask.sending);
        // 5.7: ↑ ↓ ↵ ⌘↵ do nothing on Chat.
        let before = chat.clone();
        for k in [
            panel_todo::Key::Up,
            panel_todo::Key::Down,
            panel_todo::Key::Enter,
            panel_todo::Key::CmdEnter,
        ] {
            assert_eq!(
                panel.on_key(
                    PanelKey::Todo(k),
                    (&mut Todo::default(), &mut Dictations::default(), &mut chat),
                    0,
                    &fake
                ),
                Then::Touch,
                "{k:?}"
            );
        }
        assert_eq!(chat, before);
    }

    /// Spec 1049 5.4, 5.5, 7.6 (`QuickSheet.svelte:268`, `:383`): every edit reaches the box's
    /// text and caret; Esc in the box while its dictation listens cancels the dictation, then
    /// gives the keyboard back as the web sheet's Esc does; otherwise it only gives the keyboard
    /// back; the text is kept either way (a second Esc, the panel keys held again, closes); ⌘Tab
    /// away is a release, not an Esc.
    #[test]
    fn esc_in_the_box_cancels_a_dictation_first() {
        let fake = Fake::default();
        let mut panel = open_panel();
        let mut chat = Chat::default();
        let mut on = |e: &PanelEvent, chat: &mut Chat| {
            panel.on_event(
                e,
                FLIP,
                || true,
                (&mut Todo::default(), &mut Dictations::default(), chat, 0),
                &fake,
            )
        };
        let edited = decode(
            kind::ASK_EDITED,
            r#"{"text":"¿Y mañana?","caret":2,"rev":0,"n":1}"#.as_bytes(),
        )
        .unwrap();
        assert_eq!(on(&edited, &mut chat), Then::Touch);
        assert_eq!((chat.ask.text.as_str(), chat.ask.caret), ("¿Y mañana?", 2));
        let escape = decode(kind::ASK_ESCAPE, b"").unwrap();
        for phase in [
            panel_chat::Phase::Idle,
            panel_chat::Phase::Listening,
            panel_chat::Phase::Writing,
            panel_chat::Phase::Working,
        ] {
            chat.ask.phase = phase;
            assert_eq!(on(&escape, &mut chat), Then::Escape, "{phase:?}");
        }
        assert_eq!(chat.ask.text, "¿Y mañana?", "the text is kept");
        assert_eq!(
            on(&decode(kind::ASK_RELEASE, b"").unwrap(), &mut chat),
            Then::Release
        );
        assert!(fake.calls.borrow().is_empty(), "nothing to draw");
    }

    /// #1329, AC-1 (spec 391 R-16): a click on the box's microphone is the runtime's on every
    /// tab, also while the box listens (a second click ends it); it draws nothing, and no tab's
    /// rows take it. Nothing while closed.
    #[test]
    fn the_box_s_microphone_dictates_on_every_tab() {
        let click = intent("ask", "dictate");
        for tab in 0..3 {
            for phase in [panel_chat::Phase::Idle, panel_chat::Phase::Listening] {
                let fake = Fake::default();
                let mut panel = open_panel();
                panel.tab = tab;
                let mut chat = Chat::default();
                chat.ask.phase = phase;
                chat.ask.edited("Note: end".into(), 6);
                let before = chat.clone();
                let mut on = |panel: &mut Panel| {
                    panel.on_event(
                        &click,
                        FLIP,
                        || panic!("the runtime's click takes the cursor itself"),
                        (
                            &mut Todo::default(),
                            &mut Dictations::default(),
                            &mut chat,
                            0,
                        ),
                        &fake,
                    )
                };
                assert_eq!(on(&mut panel), Then::Dictate, "tab {tab}, {phase:?}");
                panel.open = false;
                assert_eq!(on(&mut panel), Then::Nothing);
                assert_eq!(chat, before, "the box keeps its text and caret");
                assert!(fake.calls.borrow().is_empty());
            }
        }
    }

    /// Spec 1049 5.7, AC-7: Chat's thread is read before a switch to it draws (a click on its
    /// tab, ⌘2), and before ↵ in the box from another tab, which shows Chat; ↵ on Chat keeps the
    /// thread shown, which it continues.
    #[test]
    fn a_switch_to_chat_reads_it_first() {
        let tab = |n| decode(kind::TAB, format!(r#"{{"n":{n}}}"#).as_bytes()).unwrap();
        let submit = decode(kind::ASK_SUBMIT, br#"{"text":"hi","repeat":false,"rev":0}"#).unwrap();
        assert!(reads_chat_first(Some(&tab(1)), None, 0));
        assert!(!reads_chat_first(Some(&tab(2)), None, 0));
        assert!(reads_chat_first(None, Some(PanelKey::Tab(1)), 2));
        assert!(!reads_chat_first(None, Some(PanelKey::PopOut), 0));
        assert!(reads_chat_first(Some(&submit), None, 0));
        assert!(!reads_chat_first(Some(&submit), None, 1));
        assert!(!reads_chat_first(Some(&intent("chat", "new")), None, 1));
    }

    /// Spec 1049 5.5, AC-10: the ask box is the same on every tab: its text, caret, phase and
    /// line, from Chat's state.
    #[test]
    fn the_box_shows_on_every_tab() {
        let mut chat = Chat::default();
        chat.ask.edited("Hola".into(), 4);
        chat.ask.phase = panel_chat::Phase::Listening;
        chat.ask.line = "Listening…".to_owned();
        for tab in 0..TABS {
            let m = model(
                tab,
                &Todo::default(),
                &Dictations::default(),
                &chat,
                0,
                true,
            );
            assert_eq!(
                (
                    m.ask.text.as_str(),
                    m.ask.caret,
                    m.ask.phase.as_str(),
                    m.ask.line.as_str()
                ),
                ("Hola", 4, "listening", "Listening…"),
                "{tab}"
            );
            assert_eq!(m.chat.is_some(), tab == 1, "{tab}");
        }
    }

    /// Spec 1049 AC-10 and spec 391 R-26 (Q-1, "Keep it open"): while the panel shows, a
    /// dictation's state with words appears with the box on every tab, from the web sheet's own
    /// line (`sheet_panel::sheet_line`): a quiet one under the box, a failure as the red line
    /// without Retry; the next status takes it away, and the idle after a failure keeps it.
    #[test]
    fn a_dictation_s_words_show_with_the_box() {
        let shown = |chat: &Chat, tab: u8| {
            let m = model(tab, &Todo::default(), &Dictations::default(), chat, 0, true);
            (m.ask.line, m.note, m.retry)
        };
        let mut chat = Chat::default();
        chat.dictation_line("Nothing heard".into(), false);
        for tab in 0..TABS {
            assert_eq!(
                shown(&chat, tab),
                ("Nothing heard".to_owned(), None, false),
                "{tab}"
            );
        }
        chat.dictation_line("No connection".into(), true);
        for tab in 0..TABS {
            assert_eq!(
                shown(&chat, tab),
                (String::new(), Some("No connection".to_owned()), false),
                "{tab}"
            );
        }
        // A tab's own failure is the red line before the dictation's.
        let mut todo = Todo::default();
        todo.note = Some("Couldn't tick it".into());
        let m = model(0, &todo, &Dictations::default(), &chat, 0, true);
        assert_eq!(m.note.as_deref(), Some("Couldn't tick it"));
        // The next dictation's status takes the failure away; so does the next opening.
        chat.dictation_line(String::new(), false);
        assert_eq!(shown(&chat, 1), (String::new(), None, false));
        chat.dictation_line("No connection".into(), true);
        chat.opened();
        assert_eq!(shown(&chat, 2), (String::new(), None, false));
    }

    /// Spec 1049 AC-10, spec 391 R-26: the lines above are the web sheet's own
    /// (`sheet_panel::sheet_line`, macOS only), and the engine's idle after a failure says
    /// nothing new, so the failure stays.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_dictation_s_words_are_the_web_sheet_s() {
        use hyperme_core::dictation::Status;
        let line = |status: &Status| crate::sheet_panel::sheet_line(status, false, true);
        let failed = Status::Failed {
            message: "No connection".into(),
            retry: false,
        };
        assert_eq!(
            line(&Status::NothingHeard).as_deref(),
            Some("Nothing heard")
        );
        assert_eq!(line(&failed).as_deref(), Some("No connection"));
        assert_eq!(line(&Status::Recording).as_deref(), Some(""));
        assert_eq!(line(&Status::Idle), None);
    }

    /// Spec 1049 AC-10, 7.6 (spec 391 R-23): ↵ that waits ("Writing…", or a question on its
    /// way) changes neither the box's text nor its caret, so the dictated words land at the
    /// caret; ↵ that sends asks the words Swift sent, and a second ↵ before the emptied model
    /// arrives leaves Rust's box empty.
    #[test]
    fn enter_that_waits_keeps_the_caret() {
        let fake = Fake::default();
        let mut panel = open_panel();
        let mut chat = Chat::default();
        let on = |panel: &mut Panel, e: &PanelEvent, chat: &mut Chat| {
            panel.on_event(
                e,
                FLIP,
                || true,
                (&mut Todo::default(), &mut Dictations::default(), chat, 0),
                &fake,
            )
        };
        let edited = decode(
            kind::ASK_EDITED,
            r#"{"text":"Note:  end","caret":6,"rev":0,"n":1}"#.as_bytes(),
        );
        on(&mut panel, &edited.unwrap(), &mut chat);
        chat.ask.phase = panel_chat::Phase::Writing;
        let submit = |text: &str, rev: u32| {
            decode(
                kind::ASK_SUBMIT,
                format!(r#"{{"text":"{text}","repeat":false,"rev":{rev}}}"#).as_bytes(),
            )
            .unwrap()
        };
        assert_eq!(
            on(&mut panel, &submit("Note:  end", 0), &mut chat),
            Then::Touch
        );
        assert_eq!((chat.ask.text.as_str(), chat.ask.caret), ("Note:  end", 6));
        chat.ask.insert("The meeting moved to Friday.");
        assert_eq!(chat.ask.text, "Note: The meeting moved to Friday. end");
        chat.ask.phase = panel_chat::Phase::Idle;
        // #1176: pressed before the dictated words were on screen, ↵ sends nothing and keeps them.
        assert_eq!(
            on(&mut panel, &submit("Note:  end", 0), &mut chat),
            Then::Touch
        );
        assert_eq!(chat.ask.text, "Note: The meeting moved to Friday. end");
        assert_eq!(
            on(&mut panel, &submit("Lunch?", 1), &mut chat),
            Then::Ask {
                text: "Lunch?".into(),
                thread: None
            }
        );
        assert!(chat.ask.sending && chat.ask.text.is_empty());
        assert_eq!(on(&mut panel, &submit("Lunch?", 2), &mut chat), Then::Touch);
        assert_eq!((chat.ask.text.as_str(), chat.ask.caret), ("", 0));
    }

    /// Interface.md, "The model, version 1": the model never names a tab it does not list, so
    /// Swift never reads past `tabs`; a tab beyond the last is the last.
    #[test]
    fn the_model_names_only_a_tab_it_lists() {
        for tab in [TABS, TABS + 1, u8::MAX] {
            let m = model(
                tab,
                &Todo::default(),
                &Dictations::default(),
                &Chat::default(),
                0,
                true,
            );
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
        let mut panel = Panel::opened(None, LAPTOP, SHEET_DEFAULT, 0);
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
        let panel = Panel::opened(place, LAPTOP, SHEET_DEFAULT, TABS);
        assert_eq!(
            panel
                .model(
                    &Todo::default(),
                    &Dictations::default(),
                    &Chat::default(),
                    0
                )
                .empty,
            "No dictations yet"
        );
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

    /// Spec 1049 AC-10a, Q-8 (yes): ⌘↑ opens the selected task or mail thread, or History at the
    /// selected dictation; with nothing selected, on a row with no place of its own (the event
    /// line), or on Chat, it opens the tab's place; a waiting item opens its own place (4.3).
    #[test]
    fn pop_out_opens_the_selected_row() {
        use panel_todo::Target;
        let task = Target::Task(12);
        let mail = Target::Mail(14);
        let event = Target::Event(Some("https://meet.example.com/x".into()));
        let waiting = Target::Waiting("waiting:0".into());
        assert_eq!(pop_out_to(0, Some(&task), None), PopOutTo::Row(12));
        assert_eq!(pop_out_to(0, Some(&mail), Some(40)), PopOutTo::Row(14));
        assert_eq!(pop_out_to(0, None, Some(40)), PopOutTo::Page);
        assert_eq!(pop_out_to(0, Some(&event), None), PopOutTo::Page);
        assert_eq!(
            pop_out_to(0, Some(&waiting), None),
            PopOutTo::Waiting("waiting:0".into())
        );
        assert_eq!(
            pop_out_to(2, Some(&task), Some(40)),
            PopOutTo::Dictation(40)
        );
        assert_eq!(pop_out_to(2, Some(&task), None), PopOutTo::Page);
        assert_eq!(pop_out_to(1, Some(&task), Some(40)), PopOutTo::Page);
    }

    /// Spec 1049 AC-10a, Q-8: the key ⌘↑ asks for the command the row's own Open uses: To do's
    /// [`Do::Open`] (its ⋯ Open in HyperMe) on a selected task or mail row, [`Do::OpenWaiting`]
    /// (its Review's place, which the runtime fills in) on a selected waiting item, Dictations'
    /// [`Act::History`] (its double-click) on a selected dictation, and the tab's place with
    /// nothing selected. The header's "Open in HyperMe", a click, stays the page's with a row
    /// selected.
    #[test]
    fn the_pop_out_key_opens_the_selected_row() {
        use panel_todo::{Line, Source, Wait, WaitFrom, build};
        let line = |id, reply| Line {
            id,
            title: "Lunch on Thursday?".into(),
            marks: Vec::new(),
            reply,
            source: if reply { "mail" } else { "you" }.into(),
            sender: None,
            returned: false,
            back: None,
        };
        let mut todo = Todo::default();
        todo.read(
            build(
                &Source {
                    waiting: vec![Wait {
                        id: "waiting:connector:test@example.com".into(),
                        from: WaitFrom::Connector,
                        summary: "Gmail asks before it sends".into(),
                    }],
                    lines: vec![line(12, false), line(14, true)],
                    ..Source::default()
                },
                &std::collections::HashSet::new(),
            ),
            0,
        );
        let mut d = three_dictations();
        let fake = Fake::default();
        let mut panel = open_panel();
        let key = |panel: &mut Panel, todo: &mut Todo, d: &mut Dictations| {
            panel.on_key(PanelKey::PopOut, (todo, d, &mut Chat::default()), 0, &fake)
        };
        assert_eq!(key(&mut panel, &mut todo, &mut d), Then::PopOut);
        // The rows: the waiting item, then the task, then the mail thread (5.7).
        todo.selected = Some(0);
        assert_eq!(
            key(&mut panel, &mut todo, &mut d),
            Then::Todo(Do::OpenWaiting {
                row: "waiting:connector:test@example.com".into(),
                place: None,
            })
        );
        todo.selected = Some(1);
        assert_eq!(key(&mut panel, &mut todo, &mut d), Then::Todo(Do::Open(12)));
        todo.selected = Some(2);
        assert_eq!(key(&mut panel, &mut todo, &mut d), Then::Todo(Do::Open(14)));
        assert_eq!(
            panel.on_event(
                &intent("home", "open"),
                FLIP,
                || true,
                (&mut todo, &mut d, &mut Chat::default(), 0),
                &fake
            ),
            Then::PopOut,
            "the header's Open in HyperMe stays the page's"
        );
        panel.tab = 2;
        assert_eq!(key(&mut panel, &mut todo, &mut d), Then::PopOut);
        d.selected = Some(1);
        assert_eq!(
            key(&mut panel, &mut todo, &mut d),
            Then::Dictations(Act::History(40))
        );
        panel.tab = 1;
        assert_eq!(key(&mut panel, &mut todo, &mut d), Then::PopOut);
    }

    /// Spec 12 AC-97: what was forgotten is on no tab and in no box, open or closed, and no Retry
    /// sends it; what has none of it stays.
    #[test]
    fn the_panel_keeps_nothing_that_was_forgotten() {
        use panel_chat::{Act, Asked, Thread, Turn};
        let words = "Ana Ruiz runs the support team";
        let has = |text: &str| text.contains("runs the support team");
        let turn = |question: &str, answer: &str| Turn {
            id: 1,
            question: question.to_owned(),
            answer: Some(answer.to_owned()),
            said: None,
            state: Asked::Answered,
            message: None,
        };
        let thread = |turn| Thread {
            id: 4,
            mail: false,
            turns: vec![turn],
        };
        let dictation = |id, text: &str| panel_dictations::Dictation {
            id,
            at: "09:42".to_owned(),
            text: Some(text.to_owned()),
            failed: false,
            message: None,
            has_audio: true,
        };
        let (mut todo, mut dictations, mut chat) =
            (todo_put_off(), Dictations::default(), Chat::default());
        let mut told = todo.list.rows[0].clone();
        told.0.title = words.to_owned();
        let rows = todo.list.rows.clone();
        todo.list.rows.push(told);
        dictations.read(Some(vec![
            dictation(1, words),
            dictation(2, "Buy oat milk"),
        ]));
        let said = Turn {
            said: Some(words.to_owned()),
            ..turn("Who is Ana?", "Yes")
        };
        for turn in [turn(words, "Yes"), turn("Who is Ana?", words), said] {
            chat.read(Ok(Some(thread(turn))));
            forget(&mut todo, &mut dictations, &mut chat, &has);
            assert!(chat.view().turns.is_empty());
        }
        assert_eq!(todo.list.rows, rows);
        let left: Vec<_> = dictations.rows().into_iter().map(|row| row.title).collect();
        assert_eq!(left, ["Buy oat milk"]);

        // It could not be asked: its words are in the box again, and behind Retry.
        chat.asked(words, None);
        chat.ask_failed(words, None, "No connection".to_owned());
        forget(&mut todo, &mut dictations, &mut chat, &has);
        assert_eq!((chat.ask.text.as_str(), &chat.note), ("", &None));
        assert_eq!(chat.intent("ask", "retry"), Act::Nothing);

        // Kept while the box asks for a day.
        assert!(todo.pick_on(12, (words.to_owned(), 4), 0));
        chat.ask.edited("thurs".to_owned(), 5);
        forget(&mut todo, &mut dictations, &mut chat, &has);
        assert_eq!((&todo.pick, chat.ask.text.as_str()), (&None, ""));

        chat.read(Ok(Some(thread(turn("Who is Ana?", "Ana Ruiz")))));
        chat.asked("Who sells?", Some(4));
        chat.ask_failed("Who sells?", Some(4), "No connection".to_owned());
        let before = (todo.clone(), dictations.clone(), chat.clone());
        forget(&mut todo, &mut dictations, &mut chat, &has);
        assert_eq!((todo, dictations, chat), before);
    }
}
