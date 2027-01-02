//! What the pill shows for each state of the dictation (docs/UX.md, "The pill"). Pure, so the
//! table is tested without a window; `main.rs` sends the view to the page and shows, sizes and
//! hides the panel.

use hyperme_core::config::{Config, ResolvedTask, Role};
use hyperme_core::dictation::{Status, UNDO_FOR};
use hyperme_core::microphones::{Moved, Silent};
use serde::Serialize;
#[cfg(target_os = "macos")]
use std::sync::atomic::{AtomicU64, Ordering};

/// The look of one state, sent to the pill's page (`app/web/src/pill`) as an event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "PillView")]
pub struct View {
    /// `recording`, `locked`, `working`, `done`, `raw`, `quiet`, `undo`, `notice`, `error` or `retry`,
    /// `idle` for the bead and `sheet` for the quick sheet (spec 391); the page picks the icon
    /// and colour from it.
    pub kind: &'static str,
    /// The few words shown, or empty.
    pub label: String,
    /// Hide after this many ms; `None` stays until the next state or a click.
    pub hide_after_ms: Option<u64>,
    /// A click retries the failed dictation (R-31).
    pub retry: bool,
    /// A click gives back this dictation, cancelled a moment ago (#1486). Not for the page: the
    /// click asks Rust.
    #[serde(skip)]
    pub undo: Option<i64>,
}

/// Whether the panel shows macOS's own shadow for this view (docs/DESIGN.md, "Windows"; the
/// spike in docs/results/2026-11-28-pill-shadow.md). macOS draws it from the panel's pixels, so
/// it follows the capsule and the card; the 14-point bead stays without one, because its outline
/// comes out jagged at that size.
pub fn wants_shadow(kind: &str) -> bool {
    kind != "idle"
}

/// What the panel does for a status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Show(View),
    /// Nothing to show, for example a cancelled dictation.
    Hide,
    /// The previous view stays as it is (its own timer hides it).
    Keep,
    /// Nothing shows because Hyper draws the dictation (spec 391, R-48): the panel empties as
    /// when a pill state takes its place, so a card on it leaves as [`AnswerLeaves::FollowUp`].
    Clear,
}

fn show(kind: &'static str, label: &str, hide_after_ms: Option<u64>) -> Change {
    Change::Show(View {
        kind,
        label: label.to_owned(),
        hide_after_ms,
        retry: false,
        undo: None,
    })
}

/// The pill for a status, as docs/UX.md's table of states says.
pub fn change_for(status: &Status) -> Change {
    match status {
        Status::Recording => show("recording", "", None),
        // #167 AC-6: hands-free, with ✕ (cancel) at the left and a stop button at the right.
        Status::Locked => show("locked", "", None),
        // #1233 AC-3: the last seconds stand in the bars' place, in the same pill.
        Status::Ending { left_s, hands_free } => show(
            if *hands_free { "locked" } else { "recording" },
            &format!("0:{left_s:02}"),
            None,
        ),
        Status::Transcribing | Status::Cleaning | Status::Pasting => show("working", "", None),
        Status::Done {
            raw: false,
            via: None,
        } => show("done", "Pasted", Some(600)),
        // specs/96, R-27: a fallback that answered is named, and stays long enough to read.
        Status::Done {
            raw: false,
            via: Some(name),
        } => show("done", &format!("Pasted · via {name}"), Some(1500)),
        // R-12, R-20.
        Status::Done { raw: true, .. } => show("raw", "Raw text", Some(2000)),
        Status::Copied { raw } => show(if *raw { "raw" } else { "done" }, "Copied", Some(1500)),
        // R-14.
        Status::NothingHeard => show("quiet", "Nothing heard", Some(1500)),
        // R-17.
        Status::SecureInput => show("notice", "Not available in password fields", Some(2000)),
        Status::StillWorking => show("working", "Still working", None),
        // R-6: nothing pasted, and nothing to read; the pill just goes.
        Status::Cancelled => Change::Hide,
        // #1486 AC-1.
        Status::CancelledKept { id } => Change::Show(View {
            kind: "undo",
            label: "Cancelled · Undo".to_owned(),
            hide_after_ms: Some(UNDO_FOR.as_millis() as u64),
            retry: false,
            undo: Some(*id),
        }),
        // R-19 to R-21. The message already names the provider and never holds a key.
        Status::Failed {
            message,
            retry: false,
        } => show("error", message, Some(4000)),
        // R-31: stays until clicked.
        Status::Failed {
            message,
            retry: true,
        } => Change::Show(View {
            kind: "retry",
            label: format!("{} · Retry", short(message)),
            hide_after_ms: None,
            retry: true,
            undo: None,
        }),
        Status::Idle => Change::Keep,
        // Spec 151, R-22.
        Status::Editing => show("working", "Editing…", None),
        // R-21, R-26.
        Status::Replaced { via: None } => show("done", "Replaced · ⌘Z to undo", Some(1500)),
        Status::Replaced { via: Some(name) } => show(
            "done",
            &format!("Replaced · via {name} · ⌘Z to undo"),
            Some(2000),
        ),
        // R-18, R-19: the runtime shows the card once the edit has ended.
        Status::Edited { .. } => Change::Keep,
        // R-4.
        Status::SelectTextFirst => show("quiet", "Select text first", Some(2000)),
        // R-16.
        Status::NotAnEdit => show("quiet", "Not an edit", Some(2000)),
        // Spec 27, R-18: the route first, while the question handler answers.
        Status::Question => show("working", "Question", None),
        // Spec 271: the handler's card holds the answer; the pill only closes.
        Status::Answered => show("done", "Answered", Some(600)),
        // Spec 27, R-18: the route first, while the command handler works it out.
        Status::Action => show("working", "Action", None),
        // Spec 27: the handler's card follows once the dictation is idle.
        Status::Acted => Change::Keep,
        // R-10.
        Status::SelectionTooLong { limit } => show(
            "quiet",
            &format!(
                "Selection too long to edit (limit {} words)",
                thousands(*limit)
            ),
            Some(3000),
        ),
    }
}

/// What the panel shows once a state is over: the bead when "Show while idle" is on (U-13,
/// brought forward by the owner on 26 November 2026), otherwise nothing.
pub fn rest(show_while_idle: bool) -> Change {
    if show_while_idle {
        show("idle", "", None)
    } else {
        Change::Hide
    }
}

/// What the panel shows at rest with the bubble drawn natively or not (spec 391): the native
/// bubble draws itself, so the pill's page draws no bead and its panel is ordered out, and the
/// owner never sees two bubbles (R-45). Without it, [`rest`] as in 0.1.
pub fn rest_for(show_while_idle: bool, native_bubble: bool) -> Change {
    rest(show_while_idle && !native_bubble)
}

/// The pill for a status with Hyper on screen or not (spec 391, R-48 as proposed on
/// 5 December 2026): Hyper draws the recording, hands-free with its ✕ and ✓ (owner, the same day),
/// its countdown (#1233) and the plain working state itself (R-51), so the pill shows none of them
/// and the owner never sees two dictation pills; every state with words still shows beside it. Without it (Linux,
/// Windows, or Hyper hidden), [`change_for`].
pub fn change_with(status: &Status, hyper_shown: bool) -> Change {
    match change_for(status) {
        Change::Show(view)
            if hyper_shown
                && (matches!(view.kind, "recording" | "locked")
                    || (view.kind == "working" && view.label.is_empty())) =>
        {
            Change::Clear
        }
        other => other,
    }
}

/// Whether what is on the panel stays while a dictation runs: the sheet or a card (issue 561). The
/// words of the last dictation do not.
pub fn stays(kind: Option<&str>) -> bool {
    matches!(kind, Some("sheet" | "card"))
}

/// The pill for a dictation's status with `kind` on the panel (issue 561): the sheet or a card
/// stays, whether or not Hyper is shown (owner, 6 December 2026, Q-2: "Sheet stays"); otherwise
/// [`change_with`]. A dictation's own result (a command's, question's or edit's card) takes the
/// panel through its card, not through this; its message goes to [`dictation_message`].
pub fn dictation_panel(status: &Status, kind: Option<&str>, hyper_shown: bool) -> Change {
    if stays(kind) {
        Change::Keep
    } else {
        change_with(status, hyper_shown)
    }
}

/// The message a kept sheet or card gets for a status (issue 561, Q-1, owner: "Keep it open"):
/// the pill of every state that carries words for the user, which the sheet says under its ask
/// box and a card leaves to show once it closes. A plain paste, a cancel, "Still working" and a
/// dictation's route have none: Hyper's look says it.
pub fn dictation_message(status: &Status) -> Option<View> {
    let says = matches!(
        status,
        Status::Done { raw: true, .. }
            | Status::Copied { .. }
            | Status::NothingHeard
            | Status::SecureInput
            | Status::Failed { .. }
            | Status::Replaced { .. }
            | Status::SelectTextFirst
            | Status::NotAnEdit
            | Status::SelectionTooLong { .. }
    );
    match change_for(status) {
        Change::Show(view) if says => Some(view),
        _ => None,
    }
}

/// Whether the provider fallback notice (spec 96, R-28) waits instead of showing: during a
/// dictation, and while the sheet or a card is on the panel, which it would replace (issue 561),
/// or a cancelled dictation can still be undone (#1486).
pub fn notice_waits(busy: bool, kind: Option<&str>) -> bool {
    busy || stays(kind) || kind == Some("undo")
}

/// Whether the pill's page gets the voice level: only without Hyper on screen. With it, Hyper
/// draws every set of bars, hands-free's included (spec 391, R-48, R-51).
pub fn page_wants_level(hyper_shown: bool) -> bool {
    !hyper_shown
}

#[cfg(test)]
/// Every status, one of each variant, for the R-48 tests here and in `native_bubble`: a new
/// variant fails to compile here until it is added, so they cover the whole set (review of
/// PR 506).
pub(crate) fn every_status() -> Vec<Status> {
    let all = vec![
        Status::Idle,
        Status::Recording,
        Status::Locked,
        Status::Ending {
            left_s: 10,
            hands_free: false,
        },
        Status::Ending {
            left_s: 9,
            hands_free: true,
        },
        Status::Transcribing,
        Status::Cleaning,
        Status::Pasting,
        Status::Done {
            raw: false,
            via: None,
        },
        Status::Done {
            raw: false,
            via: Some("Groq".into()),
        },
        Status::Done {
            raw: true,
            via: None,
        },
        Status::Cancelled,
        Status::CancelledKept { id: 7 },
        Status::NothingHeard,
        Status::StillWorking,
        Status::SecureInput,
        Status::Failed {
            message: "no network".into(),
            retry: false,
        },
        Status::Failed {
            message: "no network".into(),
            retry: true,
        },
        Status::Copied { raw: false },
        Status::Copied { raw: true },
        Status::Editing,
        Status::Replaced { via: None },
        Status::Replaced {
            via: Some("Groq".into()),
        },
        Status::Edited { text: "x".into() },
        Status::SelectTextFirst,
        Status::NotAnEdit,
        Status::SelectionTooLong { limit: 5000 },
        Status::Question,
        Status::Answered,
        Status::Action,
        Status::Acted,
    ];
    for status in &all {
        match status {
            Status::Idle
            | Status::Recording
            | Status::Locked
            | Status::Ending { .. }
            | Status::Transcribing
            | Status::Cleaning
            | Status::Pasting
            | Status::Done { .. }
            | Status::Cancelled
            | Status::CancelledKept { .. }
            | Status::NothingHeard
            | Status::StillWorking
            | Status::SecureInput
            | Status::Failed { .. }
            | Status::Copied { .. }
            | Status::Editing
            | Status::Replaced { .. }
            | Status::Edited { .. }
            | Status::SelectTextFirst
            | Status::NotAnEdit
            | Status::SelectionTooLong { .. }
            | Status::Question
            | Status::Answered
            | Status::Action
            | Status::Acted => {}
        }
    }
    all
}

/// What becomes of an answer card's thread when the card leaves the panel (spec 271).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerLeaves {
    /// Something takes the card's place (a pill state, another card, or a dictation Hyper draws):
    /// the thread waits for the dictation, which a question continues (R-5); `cancel` stops an
    /// answer still streaming.
    FollowUp { thread: i64, cancel: bool },
    /// The panel empties for good: the card is closed, its answer stops and, with Keep chats off,
    /// its thread goes (R-20, R-23).
    Closed { thread: i64 },
}

/// The fate of the card leaving the panel: `replaced` when something takes its place.
pub fn answer_leaves(card: Option<&Card>, replaced: bool) -> Option<AnswerLeaves> {
    let Some(Card::Answer(answer)) = card else {
        return None;
    };
    let thread = answer.thread;
    Some(if replaced {
        AnswerLeaves::FollowUp {
            thread,
            cancel: answer_unfinished(answer),
        }
    } else {
        AnswerLeaves::Closed { thread }
    })
}

/// An answer card `old` leaves because card `new` takes its place on the panel (issue 561: a
/// dictation no longer empties the panel first, so the card under it is replaced directly). Its
/// thread closes (R-20) unless `new` is that thread's own answer (a follow-up, R-5); its stream is
/// cancelled only when `new` is no answer, since a new answer's stream has replaced it already
/// (`chats::Slot`). `None` when `old` is no answer or stays.
pub fn answer_replaced(old: Option<&Card>, new: &Card) -> Option<(i64, bool)> {
    let Some(Card::Answer(old)) = old else {
        return None;
    };
    match new {
        Card::Answer(new) if new.thread == old.thread => None,
        Card::Answer(_) => Some((old.thread, false)),
        _ => Some((old.thread, true)),
    }
}

/// What the pill's panel does, from what is on it when the main thread gets to it (review of
/// PR 413: a decision taken under the lock and queued could run after a later one and leave a
/// card letting clicks through).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelSync {
    pub ordered_in: bool,
    /// Whether clicks go through the panel; `None` leaves the setting alone, as 0.1 does.
    pub ignores_mouse: Option<bool>,
}

/// With the native bubble the empty panel stays on screen at rest, transparent and letting
/// clicks through, because WebKit stops drawing an ordered-out panel and is slow to wake for the
/// next pill (spec 391, R-52). Without it (Linux, Windows): the mouse setting untouched.
pub fn panel_sync(showing: bool, native_bubble: bool) -> PanelSync {
    PanelSync {
        ordered_in: showing || native_bubble,
        ignores_mouse: native_bubble.then_some(!showing),
    }
}

/// Whether the pill's page draws anything for a view of `kind` (`None`: no view). The native
/// quick panel as the slot's sheet (spec 1049 R-14b) leaves the page empty: Swift draws the
/// panel. Then the empty, transparent panel beside Hyper lets clicks through as at rest; it
/// took them, over the ask box's middle, and a real click on the box never reached it
/// (e2e::panel_dictation_into_box, live::panel_ask_box_cursor, 21 December 2026).
pub fn page_draws(kind: Option<&str>, native_panel: bool) -> bool {
    kind.is_some_and(|k| !(native_panel && k == "sheet"))
}

/// How the pill's panel gives the keyboard back to the app in front (spec 391, R-24).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyBack {
    /// A field still holds the keys, or the panel is not key (the user went to another app).
    Nothing,
    /// Nothing shows: the panel is ordered out and synced back in, unseen.
    Reorder,
    /// A sheet, pill or card shows: an unseen window takes key status and is ordered out, so
    /// the panel never leaves the screen (issue 606: ordering it out flashed the sheet).
    PassOn,
}

pub fn key_back(field_holds: bool, panel_is_key: bool, showing: bool) -> KeyBack {
    if field_holds || !panel_is_key {
        KeyBack::Nothing
    } else if showing {
        KeyBack::PassOn
    } else {
        KeyBack::Reorder
    }
}

/// What giving the keyboard back does to the native quick panel (spec 1049), key or not, when it
/// gets to the main thread: it passes the keyboard on, unless the ask box holds it by then, as
/// the next opening's does when a close was late (#1271).
#[cfg(target_os = "macos")]
pub fn native_key_back(holder: KeyHolder, panel_is_key: bool) -> KeyBack {
    key_back(holder == KeyHolder::AskBox, panel_is_key, true)
}

/// The few panel calls `apply_sync` makes, so a test can stand in for the panel.
pub trait PanelOps {
    fn order(&self, ordered_in: bool);
    fn ignore_mouse(&self, on: bool);
    fn shadow_off(&self);
}

pub fn apply_sync(panel: &impl PanelOps, sync: PanelSync) {
    if let Some(ignores) = sync.ignores_mouse {
        panel.ignore_mouse(ignores);
        if ignores {
            // Nothing shows: no outline of the last state.
            panel.shadow_off();
        }
    }
    panel.order(sync.ordered_in);
}

/// Width of the panel at rest: the 14 pt bead with a little room around it, so only the bead
/// itself takes clicks.
pub const BEAD_WIDTH: f64 = 22.0;

/// Width of the hands-free pill: the 63 pt bars with a 20 pt button and a little room on each
/// side (#167 AC-6).
pub const LOCKED_WIDTH: f64 = 140.0;

/// "Speech: speechmatics: the connection dropped: ..." becomes "Connection lost" for the pill;
/// the full message stays in the menu's status line.
fn short(message: &str) -> String {
    if let Some(edit) = message.strip_prefix("Edit: ") {
        return edit_short(edit);
    }
    // "Speech: Speechmatics is busy: too many sessions at once…" becomes "Speechmatics busy".
    if let Some((before, _)) = message.split_once(" is busy: ") {
        let provider = before.rsplit(": ").next().unwrap_or(before);
        return format!("{provider} busy");
    }
    // Spec 12, R-130: the whole sentence does not fit beside Retry.
    #[cfg(target_os = "macos")]
    if message == hyperme_platform::forgetting::Stop::Changing.to_string() {
        return "Your knowledge is changing right now".to_owned();
    }
    // Spec 151, R-24.
    if message == "Edit took too long" {
        "Edit took too long"
    } else if message.contains("rejected") {
        "Key rejected"
    } else {
        "Connection lost"
    }
    .to_owned()
}

/// Spec 151, R-25, AC-13 (review of PR 324): what failed in an edit, naming the provider the
/// message starts with ("groq: the key was rejected…" becomes "Groq key rejected").
fn edit_short(edit: &str) -> String {
    if edit.starts_with("the model gave no text") {
        return "No text from the model".to_owned();
    }
    let provider = edit.split(':').next().unwrap_or("").trim();
    let mut name = provider.chars();
    let name: String = name
        .next()
        .map(|c| c.to_uppercase().chain(name).collect())
        .unwrap_or_else(|| "The edit model".to_owned());
    if edit.contains("rejected") {
        format!("{name} key rejected")
    } else if edit.contains("could not reach") || edit.contains("broke off") {
        format!("{name} unreachable")
    } else {
        format!("{name} edit failed")
    }
}

/// Width of the pill for a label, in points: the 120 pt capsule, wider for longer words.
/// The state's mark sits at the left edge and the label in the exact centre, so the label has
/// 14 pt padding plus the mark's 16 pt (8 pt mark, 8 pt gap) on both sides.
pub fn width_for(view: &View) -> f64 {
    if view.kind == "idle" {
        return BEAD_WIDTH;
    }
    if view.kind == "locked" {
        return LOCKED_WIDTH;
    }
    let chars = view.label.chars().count() as f64;
    if chars == 0.0 {
        120.0
    } else {
        (2.0 * (14.0 + 16.0) + chars * 7.2)
            .clamp(120.0, 420.0)
            .round()
    }
}

// ---- The morning card (specs/92-daily-tasks, slice 7: R-15 to R-19, AC-8, AC-9) ----

use hyperme_core::brief::{MorningCard, Part};
use hyperme_core::tasks::Group;

/// Width of a card from the pill (docs/UX.md: up to 360 pt).
pub const CARD_WIDTH: f64 = 360.0;
/// An unanswered card shrinks back into the dot after this long (docs/UX.md, "Alerts").
/// Read by the macOS runtime only.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const CARD_LINGER_MS: u64 = 60_000;

/// One task on the morning card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct CardLine {
    pub title: String,
    /// `due 10:00`, `overdue`, `unblocked`, `rolled 2`, or empty.
    pub mark: String,
    /// `due`, `unblocked` or empty: the page's colour for the mark and the line's dot.
    pub tone: &'static str,
}

/// The morning card as the pill's page draws it (docs/ux/daily-cards.svg). Parts that do not
/// exist are `None` and take no room; parts waiting for a sync say "Updating…" (R-18).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "MorningCard")]
pub struct CardView {
    pub title: String,
    pub yesterday: Option<String>,
    pub meetings: Option<String>,
    pub tasks: Vec<CardLine>,
    /// "2 waiting on blockers · 3 more in Today".
    pub footer: Option<String>,
    pub mail: Option<String>,
    /// The stale question, once (R-14).
    pub stale: Option<String>,
    /// Spec 381 R-7, with a mail part: "n more" under the to-dos, which opens Today.
    pub todos_more: Option<String>,
    /// Spec 381 R-7: mail waiting for you, with a mail feed.
    pub mail_part: Option<MailPartView>,
}

/// The morning card's mail part (spec 381 R-4, R-7): the count, as many threads as fit, newest
/// first, then "n more" (opens Today).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "MailPart")]
pub struct MailPartView {
    /// "Mail waiting for you · 8", or "· Updating…" while the pull runs (R-8).
    pub title: String,
    pub rows: Vec<MailRowView>,
    pub more: Option<String>,
}

/// One thread waiting for you on the card, as plain text, with Reply (R-4, R-5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "MailRow")]
pub struct MailRowView {
    /// The thread's id: what Reply sends back, so a card shown again with other rows never
    /// opens another thread (review of PR 451).
    pub thread: String,
    /// The account it came from (`google:personal`): what Draft writes from (spec 381 R-11).
    pub account: String,
    pub sender: String,
    pub subject: String,
    pub preview: String,
    /// `09:12` today, `1 Dec` on an earlier day.
    pub time: String,
    /// What Reply opens: that thread in Gmail. The page sends back the thread's id only.
    pub link: Option<String>,
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The morning card's words from its model (R-17), with every row it may show (spec 381:
/// up to six to-dos and five mail items). The app fits the card to the screen with
/// [`morning_view_in`]; tests read the whole card.
#[cfg(test)]
pub fn morning_view(card: &MorningCard) -> CardView {
    morning_view_in(card, None)
}

/// The morning card's words, fitted to `room` points of screen height when given (spec 381
/// R-7): to-dos drop first, then mail items, never below three of each. With no mail part in
/// the model (no mail feed) it is the two-part card, whatever the room.
pub fn morning_view_in(card: &MorningCard, room: Option<f64>) -> CardView {
    let mut view = base_view(card);
    let Some(mail) = &card.mail else {
        return view;
    };
    let items: &[hyperme_core::brief::MailLine] = match mail {
        Part::Ready(list) => list,
        Part::Pending => &[],
    };
    // Spec 92's other lines as one foot line (R-7): waiting on blockers, proposals, yesterday.
    let mut footer = Vec::new();
    if card.waiting_on > 0 {
        footer.push(format!("{} waiting on blockers", card.waiting_on));
    }
    if card.proposals > 0 {
        footer.push(plural(card.proposals as usize, "proposal", "proposals"));
    }
    footer.extend(view.yesterday.take());
    view.footer = (!footer.is_empty()).then(|| footer.join(" · "));
    view.mail = None;
    let title = match mail {
        Part::Pending => Some("Mail waiting for you · Updating…".to_owned()),
        Part::Ready(list) if list.is_empty() => None,
        Part::Ready(list) => Some(format!("Mail waiting for you · {}", list.len())),
    };
    let row = |m: &hyperme_core::brief::MailLine| MailRowView {
        thread: m.thread.clone(),
        account: m.account.clone(),
        sender: m.sender.clone(),
        subject: m.subject.clone(),
        preview: m.preview.clone(),
        time: if m.at.date() == card.date {
            format!("{:02}:{:02}", m.at.hour(), m.at.minute())
        } else {
            let month = m.at.month().to_string();
            format!("{} {}", m.at.day(), &month[..3])
        },
        link: m.link.clone(),
    };
    let tasks = view.tasks.clone();
    let shown = |t: usize, m: usize, view: &mut CardView| {
        view.tasks = tasks[..t].to_vec();
        let more = card.more + (tasks.len() - t);
        view.todos_more = (more > 0).then(|| format!("{more} more"));
        view.mail_part = title.clone().map(|title| MailPartView {
            title,
            rows: items[..m].iter().map(row).collect(),
            more: (items.len() > m).then(|| format!("{} more", items.len() - m)),
        });
    };
    let (mut t, mut m) = (
        tasks.len().min(hyperme_core::brief::MORNING_TODOS),
        items.len().min(hyperme_core::brief::MORNING_MAIL),
    );
    if let Some(room) = room {
        // What is not a row, with room kept for both "n more" lines whatever is dropped.
        shown(t, m, &mut view);
        view.todos_more.get_or_insert_with(String::new);
        if let Some(part) = view.mail_part.as_mut() {
            part.more.get_or_insert_with(String::new);
        }
        let fixed = card_size(&view).1 - t as f64 * CARD_ROW - m as f64 * MAIL_ROW;
        (t, m) = hyperme_core::brief::fit_rows(
            tasks.len(),
            items.len(),
            room - fixed,
            CARD_ROW,
            MAIL_ROW,
        );
    }
    shown(t, m, &mut view);
    view
}

/// Those of the to-dos' moments `keys` that the card drawn as `view` shows (spec 1291 R-12): on a
/// short screen it drops the last ones, which keep their own alert, as one it only counts does.
pub fn moments_shown(card: &MorningCard, view: &CardView, mut keys: Vec<String>) -> Vec<String> {
    let shown = &card.top[..view.tasks.len().min(card.top.len())];
    keys.retain(|key| {
        let task = hyperme_core::alerts::task_of(key);
        shown.iter().any(|line| Some(line.id) == task)
    });
    keys
}

/// The morning card's and the day answer's line while the mail pull is off because a tool is
/// switched Off (issue #745, AC-3; words on card #794).
pub const MAIL_OFF: &str = "Mail is not updating: check its tools in Settings";

/// 0.2's morning card (spec 92, R-17).
fn base_view(card: &MorningCard) -> CardView {
    let title = format!("Good morning · {} {}", card.date.weekday(), card.date.day());
    let yesterday = card.yesterday.filter(|y| y.done + y.moved > 0).map(|y| {
        if y.moved > 0 {
            format!("Yesterday: {} done, {} moved", y.done, y.moved)
        } else {
            format!("Yesterday: {} done", y.done)
        }
    });
    let meetings = match &card.meetings {
        Part::Pending => Some("Meetings: Updating…".to_owned()),
        Part::Ready(list) if list.is_empty() => None,
        Part::Ready(list) => {
            let first = &list[0];
            Some(format!(
                "{} · first: {}, {:02}:{:02}",
                plural(list.len(), "meeting", "meetings"),
                first.title,
                first.start.hour(),
                first.start.minute()
            ))
        }
    };
    let tasks = card
        .top
        .iter()
        .map(|line| {
            let (mark, tone) = match (line.group, line.due) {
                // One that is back after it was put off keeps its due mark (specs/1291-alerts,
                // R-23): as Home's row, nothing for a day still to come.
                (Group::Due | Group::Back, Some(due)) if due.date < card.date => {
                    ("overdue".to_owned(), "due")
                }
                (Group::Due | Group::Back, Some(due)) if due.date == card.date => (
                    due.time.map_or("due today".to_owned(), |t| {
                        format!("due {:02}:{:02}", t.hour(), t.minute())
                    }),
                    "due",
                ),
                (Group::Unblocked { .. }, _) => ("unblocked".to_owned(), "unblocked"),
                (Group::RolledOver, _) if line.rolled > 0 => {
                    (format!("rolled {}", line.rolled), "")
                }
                _ => (String::new(), ""),
            };
            CardLine {
                title: line.title.clone(),
                mark,
                tone,
            }
        })
        .collect();
    let mut footer = Vec::new();
    if card.waiting_on > 0 {
        footer.push(format!("{} waiting on blockers", card.waiting_on));
    }
    if card.more > 0 {
        footer.push(format!("{} more in Today", card.more));
    }
    let mail = match card.mail_to_answer {
        // Issue #745, AC-3 (words on card #794): in place of a count that no longer changes.
        _ if card.mail_off => Some(MAIL_OFF.to_owned()),
        Part::Pending => Some("Mail: Updating…".to_owned()),
        Part::Ready(0) => None,
        Part::Ready(n) => Some(plural(n as usize, "mail to answer", "mails to answer")),
    };
    let stale = (!card.stale.is_empty()).then(|| {
        format!(
            "{} rolled over 3 times or more: keep, pick a day or drop in Today",
            plural(card.stale.len(), "task", "tasks")
        )
    });
    CardView {
        title,
        yesterday,
        meetings,
        tasks,
        footer: (!footer.is_empty()).then(|| footer.join(" · ")),
        mail,
        stale,
        todos_more: None,
        mail_part: None,
    }
}

/// Where Reply may go: Gmail's web app, nothing else (spec 381 R-5).
pub const GMAIL_WEB: &str = "https://mail.google.com/";

/// Reply on the morning card's row for `thread` (spec 381 R-5): hands that thread's Gmail link
/// to `open` and does nothing else. No model, no MCP tool, nothing created. The row is found by
/// its thread id among the rows on screen, never by position (review of PR 451).
/// The mail row for `thread` on the morning card on screen, if it still shows (spec 381).
pub fn mail_row<'a>(card: Option<&'a Card>, thread: &str) -> Option<&'a MailRowView> {
    match card {
        Some(Card::Morning(view)) => view
            .mail_part
            .as_ref()
            .and_then(|p| p.rows.iter().find(|r| r.thread == thread)),
        _ => None,
    }
}

pub fn open_mail_reply(
    card: Option<&Card>,
    thread: &str,
    open: impl FnOnce(&str) -> Result<(), String>,
) -> Result<(), String> {
    let link = mail_row(card, thread)
        .and_then(|r| r.link.clone())
        .ok_or("That mail is no longer on the card")?;
    if !link.starts_with(GMAIL_WEB) {
        return Err("Reply opens Gmail only".to_owned());
    }
    open(&link)
}

/// The morning card's content as the answer to a day question (spec 271, R-6; spec 92, R-20):
/// the same parts, titled for any hour of the day.
pub fn day_view(card: &MorningCard) -> CardView {
    day_view_in(card, None)
}

/// [`day_view`] fitted to `room` points of screen height (spec 381 R-7).
pub fn day_view_in(card: &MorningCard, room: Option<f64>) -> CardView {
    CardView {
        title: format!("Today · {} {}", card.date.weekday(), card.date.day()),
        ..morning_view_in(card, room)
    }
}

impl CardView {
    /// The card as plain lines, for the Chat thread that keeps a day answer (spec 271, R-6).
    pub fn text(&self) -> String {
        let mut lines = vec![self.title.clone()];
        lines.extend(self.yesterday.clone());
        lines.extend(self.meetings.clone());
        lines.extend(self.tasks.iter().map(|t| {
            if t.mark.is_empty() {
                format!("• {}", t.title)
            } else {
                format!("• {} ({})", t.title, t.mark)
            }
        }));
        lines.extend(self.todos_more.as_ref().map(|m| format!("{m} in Today")));
        lines.extend(self.footer.clone());
        lines.extend(self.mail.clone());
        // Spec 381 R-31a: the mail part as its count only; no sender, subject or preview.
        lines.extend(self.mail_part.as_ref().map(|p| p.title.clone()));
        lines.extend(self.stale.clone());
        if lines.len() == 1 {
            lines.push("Nothing planned for today.".to_owned());
        }
        lines.join("\n")
    }
}

/// An alert from the dot (docs/UX.md, "Alerts"): a title, one line, and a button that opens
/// where the fix is. Never takes focus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "AlertCard")]
pub struct AlertView {
    pub title: String,
    pub detail: String,
    /// The main button's word, such as `Fix`.
    pub action: String,
    /// A `hyperme://settings/...` link the main button opens, when there is one.
    pub link: Option<String>,
    /// Text the main button copies instead, for an edit that could not be pasted (spec 151,
    /// R-18, R-19).
    pub copy: Option<String>,
    /// Later, on an alert with to-dos (specs/1291-alerts, R-24).
    pub later: Option<LaterView>,
}

/// Later on an alert: the to-dos it puts off, and its choices while they are open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LaterView {
    /// The to-dos this card names: a click sends them back, so it never puts off another's.
    pub todos: Vec<i64>,
    /// Empty while closed.
    pub choices: Vec<RemindChoice>,
}

/// One choice of "Remind me later" as a menu or an alert shows it (specs/1291-alerts, R-20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct RemindChoice {
    /// The digit that picks it: 1 to 5, and on an alert 0 and 6 too.
    pub key: u8,
    pub label: String,
    /// When that is: "15:30", "Thu 24, 09:00". Empty for the two only an alert has.
    pub at: String,
}

impl AlertView {
    /// The choices of Later, while they are open.
    pub fn choices(&self) -> &[RemindChoice] {
        (self.later.as_ref()).map_or(&[], |later| later.choices.as_slice())
    }
}

/// Lines a card's text takes at the callout size, at most [`EDIT_LINES`]: about 46 characters
/// fit the card's 320 points.
pub fn text_lines(text: &str) -> usize {
    wrapped_lines(text).clamp(1, EDIT_LINES)
}

/// The lines `text` takes on a card, wrapped at about 46 characters.
fn wrapped_lines(text: &str) -> usize {
    wrapped_at(text, 46)
}

fn wrapped_at(text: &str, letters: usize) -> usize {
    text.lines()
        .map(|line| line.chars().count().div_ceil(letters).max(1))
        .sum::<usize>()
}

/// The letters counted in a line of a card drawn whole (`CommandView::whole`): fewer than fit, since a
/// line breaks at a space.
#[cfg(target_os = "macos")]
const WHOLE_LETTERS: usize = 34;

/// An edit's text shows up to this many lines; longer text scrolls (`Card.svelte` uses 120 px).
pub const EDIT_LINES: usize = 6;

/// Spec 151, R-18, R-19: the edited text, when focus moved or the text is read-only, with Copy.
pub fn edited_card(text: &str) -> Card {
    Card::Alert(AlertView {
        title: "Edited text".to_owned(),
        detail: text.trim().to_owned(),
        action: "Copy".to_owned(),
        link: None,
        copy: Some(text.to_owned()),
        later: None,
    })
}

/// "2,000": a word count as the pill writes it.
fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Where a voice command's card is (spec 27, slice 6). macOS only, like the command handler.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum CommandStep {
    /// Saved: Undo (⌘Z) for 10 seconds (R-13, R-15).
    Done,
    /// Undone: Paste as text (↵) (R-15).
    Undone,
    /// A best guess or a ticket's preview: the main action (↵), and Paste as text when offered
    /// (⌘↵) (R-13, R-23).
    Confirm,
    /// A pick, 1 to 3 (R-24).
    Choose,
    /// A line to read.
    Notice,
}

/// "Transcribe?" (spec 1293, R-5), only with Meetings on: the words are those of
/// `hyperme_core::meeting_card`, and so is what is started.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "MeetingCard")]
pub struct MeetingView {
    /// Which card this is: a click and a key answer only this one.
    pub serial: u64,
    pub title: String,
    pub language: String,
    /// The button that changes it.
    pub other_language: String,
    pub who_reads: String,
    /// The button that stops asking for the app of the call, on a card that came by itself (R-46).
    pub never: Option<String>,
    /// Whether it may hold its keys: not beside a dictation nor right after one (R-3).
    pub keys: bool,
}

/// A voice command's card (spec 27, slice 6): what was understood, and what the keys do. Its
/// `Debug` holds none of its lines: a deep draft's are what it asked for (spec 507 R-37).
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "CommandCard")]
pub struct CommandView {
    /// Which card this is: the page sends it back with a click, and only the card on screen is
    /// answered ([`CommandSlot`]).
    pub serial: u64,
    pub step: CommandStep,
    pub title: String,
    /// What was understood, a line each.
    pub lines: Vec<String>,
    /// The lines wrap, so that nothing is cut: a change the agent prepared (spec 922, AC-25).
    pub whole: bool,
    /// The choices of a choice card, keyed 1, 2, 3.
    pub options: Vec<String>,
    /// The one of them, from 1, that the main button acts on: a deep draft's project (spec 507
    /// R-4a). A key only moves it.
    pub chosen: Option<u8>,
    /// The word of the button that ⌘K presses, on a card without a draft: the start card's tool
    /// servers (spec 507 R-67).
    pub more: Option<String>,
    /// The main button's word: Undo, Paste as text, Save, Create issue.
    pub main: Option<String>,
    /// The second button's word: Paste as text on a best guess.
    pub second: Option<String>,
    /// The third button's words, on a row of its own: Include the selected text (#1567).
    pub third: Option<String>,
    /// The line shown in the attention colour, if any: a ticket's tracker that HyperMe picked
    /// rather than the user named ("GitHub · owner/name, last used"; spec 382 R-16a).
    pub attention: Option<u32>,
    /// Similar open issues under the lines (spec 382 R-28): key and title; a click opens the
    /// issue's link, which only the app holds.
    pub similar: Vec<SimilarRow>,
    /// A quiet line: "Could not check for similar issues" (R-29).
    pub note: Option<String>,
    /// A reply draft's preview (spec 381 R-18, R-19): drawn in place of `lines`.
    pub draft: Option<Box<DraftView>>,
    /// A Draft's state, shown at the quick sheet's size and place beside Hyper rather than as a
    /// card (spec 577 R-1, R-1a, D-1): set by every `mail_draft` view builder. The page draws it
    /// as the draft panel.
    pub sheet_frame: bool,
    /// What a deep task's agent asks while it waits (spec 507 R-23, R-24): drawn in place of `lines`,
    /// in the running card's place.
    pub ask: Option<Box<AskView>>,
    /// A step runs ("Writing a draft…", "Saving…"): with `sheet_frame`, the panel does not close
    /// on a timer (spec 577 R-14), and the page draws the state quietly with the bar disabled.
    pub working: Option<Working>,
    /// How the draft panel draws this state's words and main button (spec 577 R-2).
    pub tone: Tone,
    /// Unix ms after which a `sheet_frame` view holds no keys (spec 577 R-10, R-12a): set when it
    /// first holds them ([`start_key_window`]), carried over by a rebuild and a restore.
    #[serde(skip)]
    pub keys_until: Option<std::num::NonZeroU64>,
    /// The Draft write whose result this view is (spec 577 R-5, R-15c): checked once when it is
    /// armed, so a closed write's result never shows.
    #[serde(skip)]
    pub write: Option<std::num::NonZeroU64>,
    /// The card that was there, drawn again by the user's own key or click on it, and nothing new to
    /// read: it takes ↵ and its numbers at once ([`Card::by_hand`]).
    #[serde(skip)]
    pub by_hand: bool,
}

#[cfg(target_os = "macos")]
impl std::fmt::Debug for CommandView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommandView")
            .field("serial", &self.serial)
            .field("step", &self.step)
            .field("title", &self.title)
            .field("lines", &self.lines.len())
            .field("main", &self.main)
            .field("second", &self.second)
            .field("draft", &self.draft)
            .field("working", &self.working)
            .finish_non_exhaustive()
    }
}

/// A reply draft as its card shows it (spec 381 R-12, R-17 to R-19): the exact arguments ↵
/// sends, the blanks to highlight, the marks and the warnings. Its `Debug` holds no mail text,
/// address or subject (R-30).
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "DraftCard")]
pub struct DraftView {
    /// "Google · personal".
    pub account: String,
    /// The addresses ↵ sends to, joined; empty when the rules left nobody (R-17).
    pub to: String,
    /// Who of To is Hyper's guess, a line each (spec 922, R-33): only on a draft the agent prepared.
    pub guesses: Vec<String>,
    pub subject: String,
    /// The draft's text, whole: the draft panel scrolls it in place.
    pub text: String,
    /// Each square-bracket blank, highlighted where it appears (R-12). They do not block ↵.
    pub blanks: Vec<String>,
    /// Links, addresses and phone numbers not in the user's words (R-19), each with its words.
    pub marks: Vec<DraftMark>,
    /// "Reply-To differs from the sender" and the like: warnings, not blocks.
    pub warnings: Vec<String>,
    /// A deep draft's lists under ⌘K (spec 507 R-32): empty on any other.
    pub notes: Vec<DraftNotes>,
    /// ↵ saves: To has someone (R-17).
    pub ready: bool,
    /// ⌘K's actions are open: Open in Gmail (R-18).
    pub more: bool,
    /// The Edit form is open: To, Subject and Text, ⌘↵ applies, Esc leaves (R-17, R-18 as
    /// amended, owner, 4 December 2026). The pill takes focus only while it is.
    pub editing: bool,
    /// The Edit form as the user had typed it when a command's card parked the draft (issue
    /// 561): it fills the form again when the draft comes back. The fields above stay what ↵
    /// sends until the form is applied.
    pub form: Option<DraftForm>,
    /// A change was recorded in the Edit form during this Draft, even if the form was then
    /// cancelled (spec 577, "Typed"): the draft panel holds no keys from then on (R-12).
    #[serde(skip)]
    pub typed: bool,
    /// The Draft was parked and came back, or was parked as it finished (spec 577 R-7e, R-8c):
    /// it holds no keys for the rest of that Draft, and the page does not put the cursor in an
    /// Edit form it comes back in.
    pub restored: bool,
}

/// One list a deep draft's card shows under ⌘K: Sources, Open questions or Refused.
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct DraftNotes {
    pub title: String,
    pub lines: Vec<DraftNote>,
}

/// A line of the agent's, as plain text, with what to look at twice in it and why.
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct DraftNote {
    pub text: String,
    pub marked: Vec<String>,
    pub words: Vec<String>,
}

/// How the draft panel draws a state's words and main button (spec 577 R-2; the style
/// coordinator's answer 4, 7 December 2026). Every card that is not a Draft state is `Plain`.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "DraftTone", rename_all = "lowercase")]
pub enum Tone {
    /// Words in the label colour, the main button in the accent.
    Plain,
    /// Words in the secondary colour, the main button plain: drafts off.
    Quiet,
    /// Words in red, up to two lines: the Draft could not go on.
    Failed,
}

/// Which step a Draft's working state shows (spec 577 R-14, R-7c).
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Working {
    /// "Writing a draft…": the thread is read and the reply written.
    Writing,
    /// "Saving…": the one write runs.
    Saving,
    /// A deep draft's run (spec 507 R-19): its lines change while it lives.
    Deep,
}

/// Whether `view` is a Draft's "Writing a draft…" state or a deep draft's run, told by its view
/// and not its words, so the caller of [`on_ready`] knows the Draft's own writing state from its saving state.
#[cfg(target_os = "macos")]
pub fn is_writing(view: &CommandView) -> bool {
    matches!(view.working, Some(Working::Writing | Working::Deep))
}

/// What a draft's Edit form holds (issue 561).
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct DraftForm {
    pub to: String,
    pub subject: String,
    pub text: String,
}

#[cfg(target_os = "macos")]
impl std::fmt::Debug for DraftForm {
    /// No mail text, address or subject (spec 381 R-30).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DraftForm")
            .field("text", &self.text.chars().count())
            .finish_non_exhaustive()
    }
}

/// The question card (spec 507 R-23 to R-27a). What each key does is Rust's to say
/// (`deep_draft::ask`): the page only tells which it got.
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AskView {
    pub id: u64,
    /// Clicked: the card has the keyboard.
    pub held: bool,
    pub question: Option<AskQuestion>,
    pub call: Option<AskCall>,
    /// Not the agent's: HyperMe asks before the project's servers start (R-65).
    pub servers: Option<AskServers>,
}

/// One of the agent's questions, `at` of `of`.
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AskQuestion {
    pub text: DraftNote,
    /// None when only the user's own words will do.
    pub options: Vec<AskOption>,
    pub several: bool,
    pub at: u32,
    pub of: u32,
}

#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AskOption {
    pub label: DraftNote,
    pub description: DraftNote,
    pub picked: bool,
}

/// A call of a tool HyperMe does not know.
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AskCall {
    pub server: String,
    pub tool: String,
    pub arguments: Vec<DraftNote>,
    /// More of them waits behind ⌘K, and `A` with it.
    pub cut: bool,
    /// Their end has been in view: until then `A` does nothing.
    pub seen: bool,
    /// Why the user can't allow it.
    pub warning: Option<String>,
    pub may_allow: bool,
}

/// The tool servers a project has of its own, before any of them starts (spec 507 R-65).
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AskServers {
    pub servers: Vec<AskServer>,
    pub not_used: Vec<AskNotUsed>,
    /// What HyperMe did not look at, after those.
    pub not_read: String,
    /// What a yes means, a paragraph each.
    pub after: Vec<String>,
    /// The end has been in view: until then `A` does nothing.
    pub seen: bool,
    pub may_allow: bool,
}

/// Each of `parts` and `sets` is drawn in marks of its own, so that none passes for another.
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AskServer {
    pub name: String,
    pub does: String,
    pub parts: Vec<String>,
    pub sets: Vec<String>,
}

#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AskNotUsed {
    pub name: String,
    pub why: String,
}

/// Who may make the pill's panel key (R-23: otherwise typing stays in the app in front): nobody,
/// the quick sheet's ask box while it has the cursor (spec 391, R-24), or a draft's Edit form
/// while it is open (spec 381 R-18 as amended, owner, 4 December 2026), or a deep task's question
/// card once it is clicked (spec 507 R-27a). One at a time: the form and the question are on a card,
/// never on the sheet. `runtime` keeps it in one atomic the panel's
/// `canBecomeKeyWindow` reads.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum KeyHolder {
    Nobody = 0,
    AskBox = 1,
    EditForm = 2,
    AskCard = 3,
}

#[cfg(target_os = "macos")]
impl KeyHolder {
    pub fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::AskBox,
            2 => Self::EditForm,
            3 => Self::AskCard,
            _ => Self::Nobody,
        }
    }

    /// Whether the ask box's hold on the cursor is `on`: the native panel is told only what is
    /// still so when it is told (#1271).
    pub fn ask_box_is(self, on: bool) -> bool {
        (self == Self::AskBox) == on
    }

    /// `who` lets go: the holder after, which is `who`'s only if `who` held it.
    pub fn released(self, who: Self) -> Self {
        if self == who { Self::Nobody } else { self }
    }

    /// After any view change: the leave of an Edit form and of a question card ends (security review
    /// of PR 470; only `card_draft_edit` gives it again, once its form is on screen, and only a click
    /// on the question on screen gives a question's, spec 507 R-27a), while the ask box keeps the
    /// cursor through the sheet's own updates and loses it only when the sheet ends (spec 391).
    pub fn after_view_change(self) -> Self {
        self.released(Self::EditForm).released(Self::AskCard)
    }
}

/// Whether the native panel's ask box may take the keyboard now (issue 1266 AC-4): the box still
/// holds it, and no paste is on its way to the app in front (issue 561). A panel that is key
/// already takes nothing: a dictation into the box counts as a paste too, and a click in the box
/// right after it keeps the cursor.
#[cfg(target_os = "macos")]
pub fn box_may_take_key(holder: KeyHolder, pasting: bool, key_already: bool) -> bool {
    holder == KeyHolder::AskBox && (key_already || !pasting)
}

/// Whether a paste must ask the main thread if a panel of HyperMe's is key (issue 1266). A panel
/// becomes key only after a field of its own claimed the keyboard ([`KeyHolder`]), so the claims
/// are counted, and the main thread settles the count when it sees nobody holding the keyboard and
/// no panel key. Settled, a paste goes at once and waits for nobody; a settle that never came only
/// means asking.
#[cfg(target_os = "macos")]
#[derive(Debug)]
pub struct KeyClaims {
    claims: AtomicU64,
    settled: AtomicU64,
}

#[cfg(target_os = "macos")]
impl KeyClaims {
    pub const fn new() -> Self {
        KeyClaims {
            claims: AtomicU64::new(0),
            settled: AtomicU64::new(0),
        }
    }

    /// A field claims the keyboard: called before and after the holder is stored, and before
    /// anything is queued to make a panel key. Before, so a paste never sees the holder's leave
    /// uncounted; after, so a settle that ran between the two is undone.
    pub fn claim(&self) {
        self.claims.fetch_add(1, Ordering::SeqCst);
    }

    /// The claims so far, for [`KeyClaims::settle`]: read before the holder and the panels, so a
    /// claim made meanwhile is never settled.
    pub fn count(&self) -> u64 {
        self.claims.load(Ordering::SeqCst)
    }

    /// On the main thread: the first `count` claims are over, if nobody holds the keyboard and no
    /// panel is key.
    pub fn settle(&self, count: u64, holder: KeyHolder, any_key: bool) {
        if holder == KeyHolder::Nobody && !any_key {
            self.settled.store(count, Ordering::SeqCst);
        }
    }

    /// No panel can be key: every claim is over.
    pub fn settled(&self) -> bool {
        self.claims.load(Ordering::SeqCst) == self.settled.load(Ordering::SeqCst)
    }
}

/// Whether the pill may take focus with `view` on its panel and `card` in its slot: only when
/// the view is a card and that card is a draft's open Edit form (owner, 4 December 2026) or a deep
/// task's question (spec 507 R-27a). A dictation's pill, another card, the card closed or the form closed all say no.
#[cfg(target_os = "macos")]
pub fn focus_after(view: Option<&View>, card: Option<&Card>) -> bool {
    view.is_some_and(|v| v.kind == "card")
        && matches!(card, Some(Card::Command(c))
            if c.ask.is_some() || c.draft.as_ref().is_some_and(|d| d.editing))
}

/// The ask of a deep task on `card`.
#[cfg(target_os = "macos")]
pub fn ask_on(card: Option<&Card>) -> Option<&AskView> {
    match card {
        Some(Card::Command(view)) => view.ask.as_deref(),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
impl std::fmt::Debug for DraftView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DraftView")
            .field("account", &self.account)
            .field("text", &self.text.chars().count())
            .field("marks", &self.marks.len())
            .field("ready", &self.ready)
            .finish_non_exhaustive()
    }
}

/// One mark on a draft (R-19).
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct DraftMark {
    pub text: String,
    /// "from the mail" or "not from you or the mail".
    pub words: String,
}

/// ⌘K on a draft's card: its actions open or close (R-18).
#[cfg(target_os = "macos")]
pub fn draft_more(view: &mut CommandView) {
    if let Some(draft) = view.draft.as_mut() {
        draft.more = !draft.more;
    }
}

/// Edit on a draft's card: the form opens (owner, 4 December 2026).
#[cfg(target_os = "macos")]
pub fn draft_edit(view: &mut CommandView) {
    if let Some(draft) = view.draft.as_mut() {
        draft.editing = true;
        draft.more = false;
    }
}

/// What the draft's Edit form holds as typed, which the page keeps Rust told of (issue 561):
/// nothing leaves the Mac.
#[cfg(target_os = "macos")]
#[derive(Clone, PartialEq, Eq)]
pub struct DraftBuffer {
    pub serial: u64,
    pub to: String,
    pub subject: String,
    pub text: String,
}

/// A draft's card to park when another card or the quick sheet takes its place (issue 561, Q-3;
/// spec 577 R-8, R-8a): only the card on screen, held by the command `current`, in its preview
/// or its Edit form. Its fields stay what ↵ sends; with the form open, the form as typed
/// (`buffer`, when it is this card's) rides along in `form`, so the draft comes back in its Edit
/// form with the edits, and Esc there still shows what ↵ sends. `typed` stays with it, and it is
/// marked restored: it holds no keys when it comes back (R-8c).
#[cfg(target_os = "macos")]
pub fn parked_draft(
    card: Option<&Card>,
    current: Option<u64>,
    buffer: Option<&DraftBuffer>,
) -> Option<CommandView> {
    let Some(Card::Command(view)) = card else {
        return None;
    };
    if Some(view.serial) != current || view.draft.is_none() {
        return None;
    }
    let mut view = view.clone();
    if let Some(draft) = view.draft.as_mut() {
        if draft.editing {
            draft.form = Some(match buffer.filter(|b| b.serial == view.serial) {
                Some(typed) => DraftForm {
                    to: typed.to.clone(),
                    subject: typed.subject.clone(),
                    text: typed.text.clone(),
                },
                None => draft.form.clone().unwrap_or_else(|| DraftForm {
                    to: draft.to.clone(),
                    subject: draft.subject.clone(),
                    text: draft.text.clone(),
                }),
            });
        }
        draft.more = false;
        draft.restored = true;
    }
    Some(view)
}

/// Whether `card`, taking a Draft's place, parks it quietly (spec 577 R-8e): he called it (an
/// edit's text, a question's answer, the morning card); an alert he did not call plays the
/// moment. Of the cards that rise on their own only the alert parks one (spec 1291 R-6).
#[cfg(target_os = "macos")]
pub fn parks_quietly(card: &Card) -> bool {
    !matches!(card, Card::Alert(alert) if alert.copy.is_none())
}

/// The Draft whose step a new command card replaces (issue 561, Q-3; spec 577 R-8a): the Draft on
/// screen ([`parked_draft`]), or one armed to come back but not shown yet (`restoring`, its
/// serial and view), so a card armed in that gap parks it again instead of dropping it.
#[cfg(target_os = "macos")]
pub fn replaced_draft(
    card: Option<&Card>,
    current: Option<u64>,
    buffer: Option<&DraftBuffer>,
    restoring: Option<(u64, CommandView)>,
) -> Option<CommandView> {
    parked_draft(card, current, buffer).or_else(|| {
        restoring
            .filter(|(serial, _)| Some(*serial) == current)
            .map(|(_, view)| view)
    })
}

/// Parks `item` in `slot` unless a Draft is parked there already (spec 577 R-5a): a parked
/// Draft is never dropped to park another. Returns `item` back when the slot was full, for the
/// caller to drop.
#[cfg(target_os = "macos")]
pub fn park_into<T>(slot: &mut Option<T>, item: T) -> Option<T> {
    if slot.is_some() {
        return Some(item);
    }
    *slot = Some(item);
    None
}

/// How long a draft panel state holds its keys from when it first holds them (spec 577 R-10,
/// R-12a, D-3).
#[cfg(target_os = "macos")]
pub const KEY_WINDOW_MS: u64 = 60_000;

/// A draft panel view first holds its keys at `now_ms`: its 60 s window starts, once (spec 577
/// R-10, R-12a). Any other view, or one whose window has started, is left as it is.
#[cfg(target_os = "macos")]
pub fn start_key_window(view: &mut CommandView, now_ms: u64) {
    if view.sheet_frame && view.keys_until.is_none() {
        view.keys_until = std::num::NonZeroU64::new(now_ms + KEY_WINDOW_MS);
    }
}

/// What is left of a key window that ends at `keys_until`, at `now_ms` on the wall clock that
/// [`Card::keys`] reads (spec 577 R-12a, R-21): `None` before it started or once it is over, and
/// never more than [`KEY_WINDOW_MS`], so a clock set back cannot stretch it.
#[cfg(target_os = "macos")]
pub fn window_left(keys_until: Option<std::num::NonZeroU64>, now_ms: u64) -> Option<u64> {
    let until = keys_until?.get();
    (until > now_ms).then(|| (until - now_ms).min(KEY_WINDOW_MS))
}

/// A Draft's view rebuilt (⌘↵ on the Edit form, through `mail_draft::rebuilt`) in the place of
/// `old` (spec 577 R-12, B-new): `typed`, restored and the key window carry over, and an applied
/// edit (`applied`) counts as typed, so ⌘↵ never gives the preview its keys back.
#[cfg(target_os = "macos")]
pub fn draft_rebuilt(old: &CommandView, mut new: CommandView, applied: bool) -> CommandView {
    new.keys_until = old.keys_until;
    if let (Some(was), Some(draft)) = (old.draft.as_deref(), new.draft.as_mut()) {
        draft.typed = was.typed || applied;
        draft.restored = was.restored;
    }
    new
}

/// What a Draft whose write has finished does (spec 577 R-7c, R-7d, R-7e): shown, or parked
/// when a dictation runs, or another card, the sheet or a cancelled dictation's Undo (#1583) holds
/// the panel (anything but the Draft's own "Writing a draft…" state, `own_writing_shown`). A
/// parked one is marked restored, so it
/// holds no keys when it shows: it appeared while the owner was doing something else.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ready {
    Show(CommandView),
    Park(CommandView),
}

/// See [`Ready`]: a finished Draft's view, with whether a dictation runs (`busy`), the panel's
/// view kind and whether the Draft's own writing state is on it.
#[cfg(target_os = "macos")]
pub fn on_ready(
    mut view: CommandView,
    busy: bool,
    kind: Option<&str>,
    own_writing_shown: bool,
) -> Ready {
    let taken = (stays(kind) || kind == Some("undo")) && !own_writing_shown;
    match view.draft.as_mut() {
        Some(draft) if busy || taken => {
            draft.restored = true;
            Ready::Park(view)
        }
        _ => Ready::Show(view),
    }
}

/// What rises when the panel is free again (issue 561; spec 577 R-7c).
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// A dictation's message a card kept.
    Message,
    /// The parked Draft.
    Draft,
    /// An edit's text that gave its place to an alert (spec 1291 R-6).
    Text,
    /// The running line of a deep draft (spec 507 R-45).
    Run,
    /// A waiting fallback notice.
    Notice,
}

/// The pick of `after_kept_panel`: nothing during a dictation; with the parked Draft's own
/// "Writing a draft…" state on the panel (`parked_writing_shown`), only that Draft, in its place
/// (spec 577 R-7c, A5); otherwise, with neither the sheet nor a card on the panel, a kept
/// message, then the parked Draft, then an edit's text an alert took the place of (`text`), then
/// the deep draft that runs (`run`), then a fallback notice ([`notice_waits`]). An empty panel
/// counts, so a Draft whose writing state a dictation's message replaced still rises (W1).
#[cfg(target_os = "macos")]
#[allow(clippy::too_many_arguments)]
pub fn kept_pick(
    busy: bool,
    kind: Option<&str>,
    parked_writing_shown: bool,
    message: bool,
    parked: bool,
    text: bool,
    run: bool,
    notice: bool,
) -> Option<Kept> {
    if busy {
        None
    } else if parked_writing_shown && kind == Some("card") {
        parked.then_some(Kept::Draft)
    } else if notice_waits(false, kind) {
        None
    } else if message {
        Some(Kept::Message)
    } else if parked {
        Some(Kept::Draft)
    } else if text {
        Some(Kept::Text)
    } else if run {
        Some(Kept::Run)
    } else {
        notice.then_some(Kept::Notice)
    }
}

/// What the panel does once `hide_as` has emptied it (issue 561; spec 577 R-8a, R-8f, R-16,
/// R-18).
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Freed {
    /// A card held while the sheet was open or a Draft showed rises.
    Held,
    /// What a card kept rises ([`kept_pick`]): a dictation's message, the parked Draft, a notice.
    Kept,
}

/// See [`Freed`]: with the sheet just ended and a card held, that card first, unless a Draft is
/// parked; then, only when the panel was closed (`closed`, not a dictation's pill in its place),
/// what a card kept, and failing that the held card. `None`: the panel rests. `message`: a
/// dictation's, or an edit's text (spec 1291 R-6), which rises the same way.
#[cfg(target_os = "macos")]
#[allow(clippy::too_many_arguments)]
pub fn panel_freed(
    sheet_ended: bool,
    closed: bool,
    busy: bool,
    message: bool,
    parked: bool,
    run: bool,
    notice: bool,
    held: bool,
) -> Option<Freed> {
    // During a dictation a card that rises is refused, so it stays held until the end (#1583).
    let rises = held && !busy && held_may_rise(None, parked);
    if sheet_ended && rises {
        return Some(Freed::Held);
    }
    if !closed {
        return None;
    }
    if kept_pick(busy, None, false, message, parked, false, run, notice).is_some() {
        Some(Freed::Kept)
    } else {
        rises.then_some(Freed::Held)
    }
}

/// Whether cards held while the sheet was open or a Draft showed may rise now (spec 577 R-8f):
/// only on an empty panel or the bead at rest, with no Draft parked, so a held card never covers
/// the card that parked a Draft.
#[cfg(target_os = "macos")]
pub fn held_may_rise(kind: Option<&str>, parked: bool) -> bool {
    !parked && kind.is_none_or(|kind| kind == "idle")
}

/// Whether cards that rise on their own wait instead of showing (spec 391 R-53, spec 577 R-8f
/// as amended): while the quick sheet is open, while a draft panel state shows, while a cancelled
/// dictation can still be undone (#1583), and while a Draft is parked (`parked`), so one never
/// covers the card that parked it. And while "Transcribe?" is up, 20 seconds: replaced, it is a no
/// for the whole call (spec 1293 R-46).
#[cfg(target_os = "macos")]
pub fn holds_rising(kind: Option<&str>, card: Option<&Card>, parked: bool) -> bool {
    parked
        || match kind {
            Some("sheet" | "undo") => true,
            Some("card") => {
                card.is_some_and(|card| card.sheet_frame() || matches!(card, Card::Meeting(_)))
            }
            _ => false,
        }
}

/// What holds the alert's place (spec 1291 R-6), last touched `untouched` ago. `parked`: a Draft is
/// parked already. `own`: how the card rose on its own, if it did; a morning card that did not is
/// the answer to a question. A card that goes back into the dot by itself has not to give way: the
/// alert rises when it goes. So does a done card, by its own clock (issue 1361): a dictation of two
/// minutes over it must not cost its Undo. `text_waits`: an edit's text gave way already.
#[cfg(target_os = "macos")]
pub fn alert_place(
    card: Option<&Card>,
    own: Option<&OwnCard>,
    parked: bool,
    text_waits: bool,
    untouched: std::time::Duration,
) -> hyperme_core::alerts::Place {
    use hyperme_core::alerts::Place;
    let done = matches!(card, Some(Card::Command(view)) if view.step == CommandStep::Done);
    // It stays until it is answered, so a meeting to join passes it, and it is back after.
    let stays = own.is_some_and(OwnCard::is_stopped);
    match card {
        None => Place::Free,
        Some(_) if own.is_some_and(OwnCard::is_alert) => Place::Free,
        Some(Card::Morning(_)) if own.is_some() => Place::Morning,
        Some(Card::Command(view)) if view.sheet_frame => Place::Draft {
            untouched,
            // Nor does one of a Draft's other states, or a second Draft: only one is parked. A deep
            // draft's run is a Draft that comes back by itself (spec 507 R-45), unless its question
            // has the keyboard.
            editing: match (&view.draft, view.working) {
                (_, Some(Working::Deep)) => view.ask.as_ref().is_some_and(|ask| ask.held),
                (draft, _) => parked || draft.as_ref().is_none_or(|draft| draft.editing),
            },
        },
        Some(card) => Place::Card {
            // Nor a second text: only one is kept.
            untouched: if !stays && (card.lingers() || done || (text_waits && card.is_text())) {
                std::time::Duration::ZERO
            } else {
                untouched
            },
        },
    }
}

/// How long a Draft's form or a deep task's question has had no key and no dictated word before the
/// notice that a recording stopped takes its place. Long enough to stop and think: the next keys, ↵
/// among them, would go to the app in front (coordinator, 25 December 2026).
#[cfg(target_os = "macos")]
const WRITING_PAUSE: std::time::Duration = std::time::Duration::from_secs(20);

/// Whether the user is writing in the card's field, open as `holder` says: the card was last touched
/// `touched` ago, by a key in it, the pointer or dictated words. Not the keys typed in other apps:
/// notes taken in a call would hold the notice back for as long as they are written.
#[cfg(target_os = "macos")]
pub fn writes_in_a_field(holder: KeyHolder, touched: std::time::Duration) -> bool {
    matches!(holder, KeyHolder::EditForm | KeyHolder::AskCard) && touched < WRITING_PAUSE
}

/// Whether the notice that a recording stopped may take the place of `card` (spec 1293): losing part
/// of a meeting without knowing is lost data, so it does not wait for a card that can stay. A Draft,
/// a deep task's card and an edit's text give way, since they come back whole, unless the user is
/// `typing` in them or their place to wait is taken (`parked`, `text_waits`). Any other command's
/// card, an answer, one that did not rise on its own (`own`) and "Transcribe?" would be lost, and go
/// by themselves soon. Once it was `seen`, it only comes back to an empty panel.
#[cfg(target_os = "macos")]
pub fn stopped_may_show(
    card: Option<&Card>,
    own: bool,
    seen: bool,
    typing: bool,
    parked: bool,
    text_waits: bool,
) -> bool {
    match card {
        None => true,
        Some(_) if seen => false,
        Some(Card::Command(view)) if view.sheet_frame => {
            let comes_back =
                view.working == Some(Working::Deep) || (view.draft.is_some() && !parked);
            comes_back && !typing
        }
        Some(Card::Command(_) | Card::Meeting(_) | Card::Answer(_)) => false,
        Some(card) if card.is_text() => !text_waits,
        Some(_) => own,
    }
}

/// The panel's frame for `card` with the native bubble at `place` (`None`: no bubble, so the
/// sheet goes where the bubble would rest and a card at the bottom centre) on the screen area
/// `area` (spec 577 R-1, R-4, R-17, R-19): a draft panel state at the quick sheet's frame, any
/// other card at its size, as [`frame_beside`] places it.
#[cfg(target_os = "macos")]
pub fn card_frame(
    card: &Card,
    place: Option<hyperme_core::geometry::Place>,
    area: hyperme_core::geometry::Rect,
) -> hyperme_core::geometry::Rect {
    if card.sheet_frame() {
        crate::sheet_panel::frame_for(place, area)
    } else {
        frame_beside(place, area, card.size())
    }
}

/// Where a panel of `size` goes: beside the native bubble at `place` so it never covers it
/// (spec 391, slice 1), or at the bottom centre of `area` with no bubble on screen, like the pill.
#[cfg(target_os = "macos")]
pub fn frame_beside(
    place: Option<hyperme_core::geometry::Place>,
    area: hyperme_core::geometry::Rect,
    size: (f64, f64),
) -> hyperme_core::geometry::Rect {
    let (x, y) = match place {
        Some(place) => {
            crate::native_bubble::beside(crate::native_bubble::Spot { place, area }, size)
        }
        None => crate::geometry::bottom_centre(
            crate::geometry::Rect {
                x: area.x,
                y: area.y,
                width: area.width,
                height: area.height,
            },
            size,
        ),
    };
    hyperme_core::geometry::Rect {
        x,
        y,
        width: size.0,
        height: size.1,
    }
}

/// Esc on the Edit form: the card as it was.
#[cfg(target_os = "macos")]
pub fn draft_edit_cancel(view: &mut CommandView) {
    if let Some(draft) = view.draft.as_mut() {
        draft.editing = false;
        draft.form = None;
    }
}

/// One similar open issue on a ticket's card (spec 382 R-28).
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SimilarRow {
    pub identifier: String,
    pub title: String,
    /// It has a link a click opens.
    pub link: bool,
}

/// A voice command's step, held for the one card that shows it (spec 27, slice 6; review of
/// PR 355). Arming gives the card its serial; a click or a key acts only with the serial of the
/// card on screen, and a step is taken once. Clearing it (Esc, key-down, the card going) makes
/// every later answer a no-op, so a stale card can never write: a ticket is never created from a
/// preview the user moved on from, and ⌘Z never undoes from a card that has gone.
#[cfg(target_os = "macos")]
#[derive(Debug)]
pub struct CommandSlot<S> {
    serial: u64,
    held: Option<(u64, S)>,
    /// When the last card was armed.
    armed: Option<std::time::Instant>,
}

#[cfg(target_os = "macos")]
impl<S> Default for CommandSlot<S> {
    fn default() -> Self {
        CommandSlot {
            serial: 0,
            held: None,
            armed: None,
        }
    }
}

#[cfg(target_os = "macos")]
impl<S> CommandSlot<S> {
    /// Holds `step` for a new card: its serial, and the step it replaced, if any, whose command
    /// the caller ends (review of PR 355).
    pub fn arm(&mut self, step: S) -> (u64, Option<S>) {
        self.serial += 1;
        self.armed = Some(std::time::Instant::now());
        let replaced = self.held.replace((self.serial, step)).map(|(_, step)| step);
        (self.serial, replaced)
    }

    /// The card came so short ago that a click on it may be the second of a double click on the one
    /// before, as [`AlertUp::just_opened`].
    pub fn just_armed(&self, now: std::time::Instant) -> bool {
        self.armed
            .is_some_and(|at| now.saturating_duration_since(at) < DOUBLE_CLICK)
    }

    /// The step, once, if `serial` is the card on screen.
    pub fn take_for(&mut self, serial: u64) -> Option<S> {
        match &self.held {
            Some((held, _)) if *held == serial => self.held.take().map(|(_, step)| step),
            _ => None,
        }
    }

    /// The serial of the card that holds a step, if one does.
    pub fn current(&self) -> Option<u64> {
        self.held.as_ref().map(|(serial, _)| *serial)
    }

    /// The step held, whatever its card: for the end of a command whose card went (Esc, a new
    /// dictation, the card replaced or gone). Afterwards no serial takes anything.
    pub fn take(&mut self) -> Option<S> {
        self.held.take().map(|(_, step)| step)
    }

    /// The step held, without taking it.
    pub fn step(&self) -> Option<&S> {
        self.held.as_ref().map(|(_, step)| step)
    }

    /// The step held by the card `serial`, to change in place (a draft's Edit).
    pub fn step_for_mut(&mut self, serial: u64) -> Option<&mut S> {
        self.held
            .as_mut()
            .filter(|(held, _)| *held == serial)
            .map(|(_, step)| step)
    }
}

/// Whether the panel still shows a command card whose step was taken (`held`: the serial of the
/// step held now): its answer led to no other card, so it goes.
#[cfg(target_os = "macos")]
pub fn command_card_left(card: Option<&Card>, held: Option<u64>) -> bool {
    matches!(card, Some(Card::Command(_))) && held.is_none()
}

/// The command "Close" or Esc drops: the one held, but none when the key's card (`serial`) is no
/// longer on screen, so a newer command card keeps its command (#545). `None`: a click, which
/// answers the card on screen.
#[cfg(target_os = "macos")]
pub fn command_dismissed<S, C, T: hyperme_platform::card_keys::CardKeyTap>(
    cards: &hyperme_platform::card_keys::CardSlot<C, T>,
    command: &mut CommandSlot<S>,
    serial: Option<u64>,
) -> Option<S> {
    if cards.answers(serial) {
        command.take()
    } else {
        None
    }
}

/// The step a card's second button (or ⌘↵) takes, once, and a Draft's card as it would be parked
/// ([`parked_draft`]). `serial` is the command's, never a key's: the panel's keys count apart. A
/// Draft whose card is not the one on the panel keeps its step.
#[cfg(target_os = "macos")]
pub fn second_of<S>(
    card: Option<&Card>,
    slot: &mut CommandSlot<S>,
    buffer: Option<&DraftBuffer>,
    serial: u64,
) -> Option<(S, Option<CommandView>)> {
    if !shows_command(card, serial) {
        return None;
    }
    Some((
        slot.take_for(serial)?,
        parked_draft(card, Some(serial), buffer),
    ))
}

/// Whether `card`, on the panel, is the command card with `serial`: a click read under another
/// card acts on nothing (spec 577 R-13a, #545).
#[cfg(target_os = "macos")]
pub fn shows_command(card: Option<&Card>, serial: u64) -> bool {
    matches!(card, Some(Card::Command(view)) if view.serial == serial)
}

/// The serial of the command `card` shows, if it is a command's card.
#[cfg(target_os = "macos")]
pub fn command_serial(card: &Card) -> Option<u64> {
    match card {
        Card::Command(view) => Some(view.serial),
        _ => None,
    }
}

/// Whether "Transcribe?" with this serial is the card on the panel.
#[cfg(target_os = "macos")]
pub fn shows_meeting(card: Option<&Card>, serial: u64) -> bool {
    matches!(card, Some(Card::Meeting(view)) if view.serial == serial)
}

/// Where the done card `serial` is (issue 1361). Its clock follows the card and not the command, so
/// no way of ending the command leaves the card up for ever.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoneCard {
    /// On the panel, with its Undo.
    Up,
    /// On the panel, its command over: an Undo under way, or a next card that could not show.
    LeftBehind,
    /// Not on the panel, whatever is.
    Gone,
}

#[cfg(target_os = "macos")]
impl DoneCard {
    /// `card` is what the panel shows, `current` the command that waits for an answer.
    pub fn of(card: Option<&Card>, current: Option<u64>, serial: u64) -> Self {
        if !shows_command(card, serial) {
            Self::Gone
        } else if current == Some(serial) {
            Self::Up
        } else {
            Self::LeftBehind
        }
    }
}

/// What a key on a card does.
#[cfg(target_os = "macos")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardAnswer {
    /// "Open Today" on the morning card.
    OpenToday,
    /// Copy on the edited-text card (spec 151, R-19a).
    Copy,
    /// An alert's main button.
    Action,
    /// Later or Close.
    Dismiss,
    /// ↵ on the answer card: copy the answer (spec 271, R-3).
    CopyAnswer,
    /// ⌘↵ on the answer card: paste it where the cursor is.
    PasteAnswer,
    /// ⌘O on the answer card: Home at Chat.
    OpenChat,
    /// ⌘R on the answer card: ask again (spec 271, R-3).
    Regenerate,
    /// A command card's main action (spec 27, slice 6).
    CommandMain,
    /// A command card's second action: Paste as text.
    CommandSecond,
    /// The yes to "Transcribe?" with this serial (spec 1293, R-3).
    Transcribe(u64),
    /// ⌘K on it: the other language.
    MeetingLanguage(u64),
    /// ⇧↵, a command card's third action: Include the selected text (#1567).
    CommandThird,
    /// A pick on a command's choice card, 1 to 3.
    Pick(u8),
    /// ⌘K on a draft's card: its actions (spec 381 R-18).
    CommandMore,
    /// ⌘K on an alert with to-dos: the choices of Later (spec 1291 R-24).
    Later,
    /// A digit of those choices.
    PutOff(u8),
    /// Esc from them: back to the alert.
    LaterBack,
    /// Esc on the question card of this number (spec 507 R-27a).
    AskEsc(u64),
}

/// The answer card (spec 271, R-1 to R-4; docs/ux/chat.svg): the question as its title, up to
/// four lines of the answer as it streams, and "Open in Chat" whatever its length (spec 391,
/// R-29).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "AnswerCard")]
pub struct AnswerView {
    /// The thread the answer is kept in, which "Open in Chat" opens by its id (spec 391, R-29).
    pub thread: i64,
    pub title: String,
    /// The answer so far, "Thinking…" before its first word, or empty on a failure.
    pub text: String,
    /// The whole answer has arrived: copy and paste are on.
    pub done: bool,
    /// What failed (R-24): the card offers Retry and Paste as text.
    pub failed: Option<String>,
    /// A line under the answer, such as "Copied, not pasted: another app is in front".
    pub note: Option<String>,
    /// `text` is the agent's steps so far, not an answer (spec 922, section 8).
    pub working: bool,
    /// What HyperMe itself says under the agent's answer, such as an account it could not read: a
    /// line each, never cut with the answer (spec 922, R-14). Copy and Paste leave it out.
    pub added: Vec<String>,
    /// The turn that keeps `used`, for `chat_open_used`; 0 with nothing used.
    pub turn: i64,
    /// What the agent's answer used, in its order (spec 922, R-21).
    pub used: Vec<UsedView>,
    /// The agent answers, not Chat: the card offers the title, the person's own words, as text
    /// (spec 922, R-13a).
    pub by_agent: bool,
}

/// Something an answer used (spec 922, R-21), for the card and for Chat's page. Its address never
/// reaches a page: `chat_open_used` opens it by its place in the list (R-30).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "UsedItem")]
pub struct UsedView {
    pub title: String,
    /// Its day, and its time unless it lasts all day: "Tue 8 Dec, 13:00–14:00".
    pub when: String,
    /// When it starts, which is all the card has room for: "Tue 8 Dec, 13:00".
    pub starts: String,
    /// It has a page to open, or is a to-do, which opens Home.
    pub opens: bool,
}

impl From<&hyperme_core::agent::label::Used> for UsedView {
    fn from(used: &hyperme_core::agent::label::Used) -> Self {
        UsedView {
            title: used.title.clone(),
            when: used.when.clone(),
            starts: used.starts.clone(),
            opens: used.page.is_some() || used.source == hyperme_core::agent::todos::TODOS,
        }
    }
}

/// The answer has not come yet: no whole answer and no failure (review of PR 338).
pub fn answer_unfinished(view: &AnswerView) -> bool {
    !view.done && view.failed.is_none()
}

/// The card that showed at one generation of the panel (#707): every show and every close moves
/// the generation on, under the panel's lock, so a later card or none has taken its place once
/// the generation differs. A stream keeps the one its card took, and acts on the panel only
/// through it: never a bare number another card's could be passed for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CardAt(u64);

impl CardAt {
    /// The card that showed when the panel took `generation`.
    pub fn at(generation: u64) -> Self {
        CardAt(generation)
    }

    /// Whether that card is still the one on screen, the panel being at `now`.
    pub fn on_screen(self, now: u64) -> bool {
        self.0 == now
    }
}

/// Whether `on_screen` is the answer card that showed at `mine`, still waiting for its answer,
/// the panel being at `now` (#707): only then may its stream close it.
pub fn own_unfinished_answer(on_screen: Option<&Card>, now: u64, mine: CardAt) -> bool {
    mine.on_screen(now) && matches!(on_screen, Some(Card::Answer(view)) if answer_unfinished(view))
}

/// Paints the card shown at `generation` unless a later show has painted already (#707): the
/// shows take their generations in order under the panel's lock, and paint under `painted`, so
/// the page gets them in that order and an older card never paints over a newer one. Returns
/// whether it painted.
pub fn paint_in_order(
    painted: &std::sync::Mutex<u64>,
    generation: u64,
    paint: impl FnOnce(),
) -> bool {
    let mut last = painted
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if generation < *last {
        return false;
    }
    *last = generation;
    paint();
    true
}

/// The same answer card with a note under it (review of PR 338).
pub fn with_note(view: &AnswerView, note: &str) -> Card {
    Card::Answer(AnswerView {
        note: Some(note.to_owned()),
        ..view.clone()
    })
}

/// The same answer card as the agent's (spec 922, R-13a). Only `chats.rs` asks for it, which is the Mac's.
#[cfg(target_os = "macos")]
pub fn by_agent(card: Card) -> Card {
    match card {
        Card::Answer(view) => Card::Answer(AnswerView {
            by_agent: true,
            ..view
        }),
        other => other,
    }
}

/// Where an answer stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerState {
    Thinking,
    /// The agent's steps so far, a line each (spec 922, section 8).
    Working(String),
    Streaming(String),
    Done(String),
    /// The agent's whole answer: `note` is what HyperMe adds, a paragraph for each thing.
    Worked {
        turn: i64,
        text: String,
        note: Option<String>,
        used: Vec<UsedView>,
    },
    Failed(String),
}

/// Lines of answer the card shows (R-2).
const ANSWER_LINES: usize = 4;

/// Things an answer used that the card shows; Chat has them all (`Card.svelte`, `USED`).
const USED_ROWS: usize = 3;

/// The newest of the agent's steps that fit the card whole, so the one going on now always shows.
fn latest_steps(steps: &str) -> String {
    let lines: Vec<&str> = steps.lines().collect();
    let mut room = ANSWER_LINES;
    let mut from = lines.len();
    while from > 0 {
        let needs = wrapped_lines(lines[from - 1]);
        // The newest shows even when it is longer than the card.
        if needs > room && from < lines.len() {
            break;
        }
        room = room.saturating_sub(needs);
        from -= 1;
    }
    lines[from..].join("\n")
}

/// The answer card for `question` in `thread`.
pub fn answer_card(thread: i64, question: &str, state: AnswerState) -> Card {
    let mut view = AnswerView {
        thread,
        title: question.trim().to_owned(),
        text: String::new(),
        done: false,
        failed: None,
        note: None,
        working: false,
        added: Vec::new(),
        turn: 0,
        used: Vec::new(),
        by_agent: false,
    };
    match state {
        AnswerState::Thinking => view.text = "Thinking…".to_owned(),
        AnswerState::Working(steps) => {
            view.text = latest_steps(&steps);
            view.working = true;
        }
        AnswerState::Streaming(text) => view.text = text,
        AnswerState::Done(text) => {
            view.text = text;
            view.done = true;
        }
        AnswerState::Worked {
            turn,
            text,
            note,
            used,
        } => {
            view.text = text;
            view.done = true;
            view.added = note
                .iter()
                .flat_map(|note| note.split("\n\n"))
                .map(str::to_owned)
                .collect();
            view.turn = turn;
            view.used = used;
        }
        AnswerState::Failed(message) => view.failed = Some(message),
    }
    Card::Answer(view)
}

/// A card the pill grows into: the morning card, an alert or an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "lowercase")]
#[serde(rename = "PillCard")]
pub enum Card {
    Morning(CardView),
    Alert(AlertView),
    Answer(AnswerView),
    #[cfg(target_os = "macos")]
    Command(CommandView),
    #[cfg(target_os = "macos")]
    Meeting(MeetingView),
}

/// A card that rises on its own (spec 391, R-30): the morning card, a nudge, a job that failed
/// twice, a connector's "Needs your OK". Every other card (a command, an answer, an edit) was
/// just asked for. While the sheet is open it is held and rings the bubble instead (R-53); left
/// without an answer it shrinks back into the bubble as its mark (R-31).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnCard {
    /// Stable for the same thing, so the mark counts it once.
    pub key: String,
    /// The mark it leaves when held or not answered; `None` when its item already waits
    /// elsewhere (a connector's OK is a waiting item) or it has no place in the sheet (a failed
    /// job, which Settings shows).
    pub missed: Option<hyperme_core::waiting_mark::WaitingKind>,
    /// What the alert is about (spec 1291), and the to-dos the morning card is the alert of
    /// (R-12). `None` for the other cards that rise on their own.
    pub alert: Option<AlertUp>,
    /// It holds no keys: it is back after an alert took its place (spec 1291 R-6), or is the notice
    /// that a recording stopped.
    pub back: bool,
}

/// The alert on screen (`hyperme_core::alerts`, spec 1291). It is never held, and leaves no mark
/// of its own: its moments stay open until they are answered or let go.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AlertUp {
    /// The moments it shows. Esc, Close and Open Today answer them all (R-7).
    pub keys: Vec<String>,
    /// The moments Join answers; `None` when the main button is Open Today, and empty once it was
    /// pressed, so a second press joins nothing.
    pub joins: Option<Vec<String>>,
    /// It holds no keys (R-13).
    pub clicks: bool,
    /// The to-dos Later puts off; empty once it did, so a second press puts off nothing.
    pub todos: Vec<i64>,
    /// The moment "At 16:00" lets go, when Later offers it (R-20).
    pub ahead: Option<String>,
    /// Since when the choices of Later are open (R-24).
    pub choosing: Option<std::time::Instant>,
    /// The user closed those choices with Back or Esc: the alert they come back to is not new to them
    /// ([`Card::by_hand`]).
    pub by_hand: bool,
    /// What it is about, or what ↵ does, changed behind the open choices, which do not show it.
    pub changed: bool,
}

/// Whether the card on screen, `on`, offers the same choices as `view`, drawn in its place.
#[cfg(target_os = "macos")]
pub fn same_choices(on: Option<&Card>, view: &CommandView) -> bool {
    matches!(on, Some(Card::Command(on)) if !on.options.is_empty() && on.options == view.options)
}

/// Whether the "Transcribe?" of a call may take the place of this alert (spec 1293 R-47): one of a
/// meeting to join, since the user has joined. Not with to-dos in it, nor under his hands.
#[cfg(target_os = "macos")]
pub fn call_card_may_take(up: &AlertUp) -> bool {
    up.joins.is_some() && up.todos.is_empty() && up.choosing.is_none()
}

/// The choices of Later close by themselves after this long (spec 1291 R-24).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const CHOOSING_FOR: std::time::Duration = std::time::Duration::from_secs(15);

/// The longest between the two presses of a double click, as macOS has it by default.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(500);

impl AlertUp {
    /// Later, or Back on its choices: `open` since `now`.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn choose(&mut self, open: bool, now: std::time::Instant) {
        self.choosing = open.then_some(now);
        self.by_hand = !open;
        self.changed &= !open;
    }

    /// `want`, drawn as `new` in the place of this alert's card `on`, is the one the user went back to
    /// only if it is about the same moments and ↵ does the same as when they opened the choices.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn goes_on_as(&self, want: &mut AlertUp, on: &AlertView, new: &AlertView) {
        let same = self.keys == want.keys && (&on.action, &on.link) == (&new.action, &new.link);
        let changed = self.changed || !same;
        want.changed = changed && !new.choices().is_empty();
        want.by_hand = self.by_hand && !changed;
    }

    /// The to-dos a press of Later is about: those it shows now and, for a click, only those the
    /// card that was clicked `named` (R-7).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn later(&self, named: Option<&[i64]>) -> Vec<i64> {
        let mut todos = self.todos.clone();
        todos.retain(|id| named.is_none_or(|named| named.contains(id)));
        todos
    }

    /// The choices of Later opened so short ago that a click on one is the second of a double click
    /// on Later. A key means what it says at once.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn just_opened(&self, now: std::time::Instant) -> bool {
        self.choosing
            .is_some_and(|at| now.saturating_duration_since(at) < DOUBLE_CLICK)
    }

    /// How much longer the choices of Later stay open; `None` when they are closed.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn choosing_left(&self, now: std::time::Instant) -> Option<std::time::Duration> {
        CHOOSING_FOR
            .checked_sub(now.saturating_duration_since(self.choosing?))
            .filter(|left| !left.is_zero())
    }
}

/// Whether the alert on screen, `on`, keeps the keys it has when it is drawn again as `new`;
/// `holding`: it has them now. They are held anew when ↵ would do something else, so a press meant
/// for what was there does not act (spec 1291 R-9), and when the choices of Later open. When they
/// close, or Later comes or goes, only if the user has typed nothing since (R-24).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn alert_keeps_keys(on: &AlertView, new: &AlertView, holding: bool) -> bool {
    let (was, is) = (!on.choices().is_empty(), !new.choices().is_empty());
    let same = was == is && on.later.is_some() == new.later.is_some();
    let opens = is && !was;
    (&on.action, &on.link) == (&new.action, &new.link) && !opens && (same || !holding)
}

/// Whether the answer on screen, `on`, is drawn again as one with other keys: the agent's, once it has
/// its answer ([`Card::keys`]).
#[cfg(target_os = "macos")]
pub fn answer_keys_change(on: Option<&Card>, new: &Card) -> bool {
    matches!((on, new), (Some(on @ Card::Answer(_)), Card::Answer(_)) if on.keys(0) != new.keys(0))
}

/// The mark a moment leaves when it waits unseen or was let go: a to-do or a meeting has one,
/// whichever of its moments it is.
pub fn alert_mark(key: &str) -> (String, hyperme_core::waiting_mark::WaitingKind) {
    use hyperme_core::waiting_mark::WaitingKind;
    let kind = match hyperme_core::alerts::task_of(key) {
        Some(_) => WaitingKind::Task,
        None => WaitingKind::Meeting,
    };
    (format!("card:{}", hyperme_core::alerts::about(key)), kind)
}

/// The key of the alert of a to-do or a meeting ([`OwnCard::moments`]).
const MOMENTS: &str = "card:moments";
/// The key of the notice that a recording stopped ([`OwnCard::stopped`]).
const STOPPED: &str = "card:recording";

impl OwnCard {
    /// The morning card: its items are in Today. `moments`: the to-dos' moments it is the alert of
    /// (spec 1291 R-12). It takes clicks until `runtime::say_alert` has looked who is there.
    pub fn morning(moments: Vec<String>) -> Self {
        OwnCard {
            key: "card:morning".to_owned(),
            missed: Some(hyperme_core::waiting_mark::WaitingKind::Task),
            alert: (!moments.is_empty()).then(|| AlertUp {
                keys: moments,
                clicks: true,
                ..AlertUp::default()
            }),
            back: false,
        }
    }

    /// The morning card on screen, or held, is drawn again as `new`: it stays the alert only of the
    /// to-dos that one is about, and the others' moments, still open, wait (spec 1291 R-12). By the
    /// to-do, whose moment may have become its next.
    pub fn redrawn(&mut self, new: &OwnCard) {
        use hyperme_core::alerts::task_of;
        let still = |key: &String| {
            let mut keys = new.alert.iter().flat_map(|up| &up.keys);
            keys.any(|k| task_of(k) == task_of(key))
        };
        if let Some(up) = &mut self.alert {
            up.keys.retain(still);
        }
        self.alert.take_if(|up| up.keys.is_empty());
    }

    /// The alert of a to-do or a meeting.
    pub fn moments(up: AlertUp) -> Self {
        OwnCard {
            key: MOMENTS.to_owned(),
            missed: None,
            alert: Some(up),
            back: false,
        }
    }

    /// Whether it is the alert of a to-do or a meeting, and not a card that stands for one.
    pub fn is_alert(&self) -> bool {
        self.key == MOMENTS
    }

    /// The notice that a recording stopped, or did not start (spec 1293). It takes clicks only, so it
    /// takes no key from what the user is typing.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn stopped() -> Self {
        OwnCard {
            key: STOPPED.to_owned(),
            missed: Some(hyperme_core::waiting_mark::WaitingKind::Meeting),
            alert: None,
            back: true,
        }
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn is_stopped(&self) -> bool {
        self.key == STOPPED
    }

    /// Whether it is held while the user paused the alerts (spec 1291 R-61). Not the notice of a
    /// permission: dictation, which is not paused, does not work without it. Nor that a recording
    /// stopped (spec 1293), which the user must know then. An alert waits as its open moments.
    pub fn waits_for_the_pause(&self) -> bool {
        !self.is_alert()
            && !self.is_stopped()
            && self.key != format!("card:{}", crate::permission_notice::CARD_KEY)
    }

    /// Whether it is an alert that names a meeting: the morning card waits for it (spec 1291 R-12).
    pub fn names_a_meeting(&self) -> bool {
        use hyperme_core::alerts::task_of;
        let mut keys = self.alert.iter().flat_map(|up| &up.keys);
        self.is_alert() && keys.any(|key| task_of(key).is_none())
    }

    /// The alert that a job failed twice (spec 92, R-36), or that a connector needs an OK
    /// (spec 166, R-8): neither leaves a mark of its own.
    pub fn alert(key: &str) -> Self {
        OwnCard {
            key: format!("card:{key}"),
            missed: None,
            alert: None,
            back: false,
        }
    }

    /// The connector's account and server a "Needs your OK" alert is about.
    pub fn needs_ok(&self) -> Option<&str> {
        self.key.strip_prefix("card:needs-ok:")
    }
}

/// Takes out the held cards that are free to rise, and leaves those that wait for a pause of the
/// alerts, `paused` while it runs (spec 1291 R-61). Dropped, what is taken does not rise later.
pub fn take_held<C>(held: &mut Vec<(C, OwnCard)>, paused: bool) -> Vec<(C, OwnCard)> {
    let (waits, free) = std::mem::take(held)
        .into_iter()
        .partition(|(_, own)| paused && own.waits_for_the_pause());
    *held = waits;
    free
}

/// Whether [`take_held`] would take any.
pub fn any_held<C>(held: &[(C, OwnCard)], paused: bool) -> bool {
    (held.iter()).any(|(_, own)| !(paused && own.waits_for_the_pause()))
}

/// R-53 (review of PR 535): which held card rises when the sheet closes: the newest that still
/// applies. Its mark still waits (`missed`: a look at Today ends it,
/// its item then shown), and a connector's alert only while `needs_ok` still lists its account
/// and server. The others stay as their marks.
pub fn held_rises<C>(
    held: Vec<(C, OwnCard)>,
    missed: impl Fn(&str) -> bool,
    needs_ok: impl Fn(&str) -> bool,
) -> Option<(C, OwnCard)> {
    held.into_iter()
        .rev()
        .find(|(_, own)| match (own.missed, own.needs_ok()) {
            (Some(_), _) => missed(&own.key),
            (None, Some(server)) => needs_ok(server),
            (None, None) => true,
        })
}

/// Whether a card may show now: an update only over a card of its kind still on screen, and
/// nothing over a dictation in progress except that dictation's own question card (spec 271,
/// R-1, R-6).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn card_may_show(update: bool, same_on_screen: bool, busy: bool, question: bool) -> bool {
    !(update && !same_on_screen) && !(busy && !question)
}

/// The engine's closing pill ("Answered", or a failure) is skipped while the question's own
/// card is on screen: the card holds the answer or says what failed (spec 271, R-1, R-24).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn closing_pill_skipped(question_card_up: bool, status: &Status) -> bool {
    question_card_up && matches!(status, Status::Answered | Status::Failed { .. })
}

/// An answer card shrinks back into the dot after 30 s without a key or the pointer over it
/// (spec 271, R-4).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const ANSWER_LINGER_MS: u64 = 30_000;

impl Card {
    /// The user's own key or click on the card brought what it shows, and it is not new to them: the
    /// choices of an alert's Later (spec 1291 R-24), the alert again after Back (`up`), and the start
    /// card of a deep task with another project chosen (spec 507 R-4a). Its keys are its own at once.
    #[cfg(target_os = "macos")]
    pub fn by_hand(&self, up: Option<&AlertUp>) -> bool {
        match self {
            Card::Alert(alert) => !alert.choices().is_empty() || up.is_some_and(|up| up.by_hand),
            Card::Command(view) => view.by_hand,
            _ => false,
        }
    }

    /// The keys the card takes while it holds them (card keys, docs/UX.md rule 2): ↵ for the
    /// main action and Esc to close; the answer card also ⌘↵ to paste and ⌘O to open Chat
    /// (spec 271, R-3). macOS only, like the platform crate it names. A draft panel state holds
    /// none once its 60 s window is over at `now_ms` (spec 577 R-10, R-12a), and a Draft none
    /// once typed in or restored (R-8c, R-12).
    #[cfg(target_os = "macos")]
    pub fn keys(&self, now_ms: u64) -> Vec<hyperme_platform::card_keys::CardKey> {
        use hyperme_platform::card_keys::CardKey;
        match self {
            // Spec 1291 R-24: the digits only while the choices are open, and a click then closes
            // them. ⌘K stays the card's, so one held down is not typing.
            Card::Alert(alert) if !alert.choices().is_empty() => (alert.choices().iter())
                .map(|choice| CardKey::Digit(choice.key))
                .chain([CardKey::Escape, CardKey::CmdK, CardKey::Click])
                .collect(),
            Card::Alert(alert) if alert.later.is_some() => {
                vec![CardKey::Return, CardKey::CmdK, CardKey::Escape]
            }
            Card::Morning(_) | Card::Alert(_) => vec![CardKey::Return, CardKey::Escape],
            // Spec 922 R-33: the agent's card has ↵ and ⌘↵ once there is something to copy or paste.
            Card::Answer(view) if view.by_agent && !view.done => {
                let mut keys = vec![CardKey::CmdO, CardKey::CmdR, CardKey::Escape];
                if view.failed.is_some() {
                    keys.push(CardKey::CmdReturn);
                }
                keys
            }
            Card::Answer(_) => vec![
                CardKey::Return,
                CardKey::CmdReturn,
                CardKey::CmdO,
                CardKey::CmdR,
                CardKey::Escape,
            ],
            // The Edit form takes its keys in the page, with the panel key: the tap lets go.
            Card::Command(view)
                if view
                    .draft
                    .as_ref()
                    .is_some_and(|d| d.editing || d.typed || d.restored) =>
            {
                vec![]
            }
            Card::Command(view) if view.keys_until.is_some_and(|until| now_ms >= until.get()) => {
                vec![]
            }
            Card::Meeting(view) if !view.keys => vec![],
            Card::Meeting(_) => vec![CardKey::Return, CardKey::CmdK, CardKey::Escape],
            // Spec 507 R-27a: only Esc, and nothing once the card has the keyboard: the page hears it.
            Card::Command(CommandView { ask: Some(ask), .. }) => match ask.held {
                true => vec![],
                false => vec![CardKey::Escape],
            },
            Card::Command(view) => {
                let mut keys = match view.step {
                    // Spec 12 R-13: a done card may also offer what the new fact replaces.
                    CommandStep::Done => std::iter::once(CardKey::CmdZ)
                        .chain((1..=view.options.len().min(9) as u8).map(CardKey::Digit))
                        .collect(),
                    CommandStep::Undone => vec![CardKey::Return],
                    // Spec 381 R-17: a draft with nobody in To takes no ↵.
                    CommandStep::Confirm if view.draft.as_ref().is_some_and(|d| !d.ready) => {
                        vec![]
                    }
                    CommandStep::Confirm if view.second.is_some() => {
                        vec![CardKey::Return, CardKey::CmdReturn]
                    }
                    CommandStep::Confirm => vec![CardKey::Return],
                    CommandStep::Choose => (1..=view.options.len().min(9) as u8)
                        .map(CardKey::Digit)
                        .collect(),
                    CommandStep::Notice => vec![],
                };
                // Spec 507 R-4a: the start card's projects.
                if view.chosen.is_some() {
                    keys.extend((1..=view.options.len().min(9) as u8).map(CardKey::Digit));
                }
                // Paste as text on a card whose words no History entry keeps (R-20, R-21).
                if view.second.is_some() && view.step != CommandStep::Confirm {
                    keys.push(CardKey::CmdReturn);
                }
                // #1567. Not ⌘R: that reloads the page the text may be selected on.
                if view.third.is_some() {
                    keys.push(CardKey::ShiftReturn);
                }
                // Spec 381 R-18: ⌘K on a draft's card.
                if view.draft.is_some() || view.more.is_some() {
                    keys.push(CardKey::CmdK);
                }
                keys.push(CardKey::Escape);
                keys
            }
        }
    }

    /// Whether the card is a draft panel state, drawn at the quick sheet's frame (spec 577 D-1).
    #[cfg(target_os = "macos")]
    pub fn sheet_frame(&self) -> bool {
        matches!(self, Card::Command(view) if view.sheet_frame)
    }

    /// Whether one of the card's texts `has` something: all that the page gets of it, so that no
    /// field is left out.
    #[cfg(target_os = "macos")]
    pub fn says(&self, has: &dyn Fn(&str) -> bool) -> bool {
        fn any(json: &serde_json::Value, has: &dyn Fn(&str) -> bool) -> bool {
            match json {
                serde_json::Value::String(text) => has(text),
                serde_json::Value::Array(some) => some.iter().any(|one| any(one, has)),
                serde_json::Value::Object(some) => some.values().any(|one| any(one, has)),
                _ => false,
            }
        }
        serde_json::to_value(self).is_ok_and(|card| any(&card, has))
    }

    /// Whether the card holds an edit's text ([`edited_card`]).
    #[cfg(target_os = "macos")]
    pub fn is_text(&self) -> bool {
        matches!(self, Card::Alert(alert) if alert.copy.is_some())
    }

    /// Whether the card goes back into the dot after [`Card::linger_ms`] unanswered: not an
    /// edit's text (spec 151, review of PR 324), a draft's Edit form (spec 381), nor a Draft's
    /// preview or its writing and saving states, which hold text he would lose (spec 577 R-14).
    /// The other draft panel states (read first, saved, failed, drafts off, nothing saved) keep
    /// the linger. A done card has its own time (issue 1361).
    #[cfg(target_os = "macos")]
    pub fn lingers(&self) -> bool {
        match self {
            Card::Alert(alert) => alert.copy.is_none(),
            Card::Command(view) if view.draft.as_ref().is_some_and(|d| d.editing) => false,
            Card::Command(view) if view.step == CommandStep::Done => false,
            Card::Command(view) => {
                !(view.sheet_frame && (view.draft.is_some() || view.working.is_some()))
            }
            // The recorder closes it, after its own 20 s (spec 1293, R-2).
            Card::Meeting(_) => false,
            _ => true,
        }
    }

    /// How long the card stays unanswered before it goes back into the dot.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn linger_ms(&self) -> u64 {
        match self {
            Card::Answer(_) => ANSWER_LINGER_MS,
            _ => CARD_LINGER_MS,
        }
    }

    /// What a key the card holds does (card keys, docs/UX.md rule 2): ↵ is the main action
    /// (Copy on the edited-text card, spec 151 R-19a), Esc closes. A key the card does not hold
    /// at `now_ms` ([`Card::keys`]) does nothing (spec 577 R-12, R-12a).
    #[cfg(target_os = "macos")]
    pub fn answer(
        &self,
        key: hyperme_platform::card_keys::CardKey,
        now_ms: u64,
    ) -> Option<CardAnswer> {
        use hyperme_platform::card_keys::CardKey;
        if !self.keys(now_ms).contains(&key) {
            return None;
        }
        match (self, key) {
            (Card::Morning(_), CardKey::Return) => Some(CardAnswer::OpenToday),
            (Card::Answer(_), CardKey::Return) => Some(CardAnswer::CopyAnswer),
            (Card::Answer(_), CardKey::CmdReturn) => Some(CardAnswer::PasteAnswer),
            (Card::Answer(_), CardKey::CmdO) => Some(CardAnswer::OpenChat),
            (Card::Answer(_), CardKey::CmdR) => Some(CardAnswer::Regenerate),
            (Card::Alert(alert), key) if !alert.choices().is_empty() => match key {
                CardKey::Digit(n) => Some(CardAnswer::PutOff(n)),
                CardKey::Escape => Some(CardAnswer::LaterBack),
                _ => None,
            },
            (Card::Alert(_), CardKey::CmdK) => Some(CardAnswer::Later),
            (Card::Alert(alert), CardKey::Return) if alert.copy.is_some() => Some(CardAnswer::Copy),
            (Card::Alert(_), CardKey::Return) => Some(CardAnswer::Action),
            (Card::Meeting(view), CardKey::Return) => Some(CardAnswer::Transcribe(view.serial)),
            (Card::Meeting(view), CardKey::CmdK) => Some(CardAnswer::MeetingLanguage(view.serial)),
            (Card::Command(CommandView { ask: Some(ask), .. }), _) => {
                (key == CardKey::Escape).then_some(CardAnswer::AskEsc(ask.id))
            }
            (Card::Command(view), _) if view.draft.as_ref().is_some_and(|d| d.editing) => None,
            (Card::Command(view), CardKey::Return)
                if view.draft.as_ref().is_some_and(|d| !d.ready) =>
            {
                None
            }
            (Card::Command(view), CardKey::CmdK) if view.draft.is_some() || view.more.is_some() => {
                Some(CardAnswer::CommandMore)
            }
            (Card::Command(view), key) if key != CardKey::Escape => match (view.step, key) {
                (CommandStep::Done, CardKey::CmdZ)
                | (CommandStep::Undone | CommandStep::Confirm, CardKey::Return) => {
                    Some(CardAnswer::CommandMain)
                }
                (_, CardKey::CmdReturn) if view.second.is_some() => Some(CardAnswer::CommandSecond),
                (_, CardKey::ShiftReturn) if view.third.is_some() => Some(CardAnswer::CommandThird),
                (
                    CommandStep::Choose | CommandStep::Confirm | CommandStep::Done,
                    CardKey::Digit(n),
                ) if (1..=view.options.len()).contains(&usize::from(n)) => {
                    Some(CardAnswer::Pick(n))
                }
                _ => None,
            },
            (_, CardKey::Escape) => Some(CardAnswer::Dismiss),
            _ => None,
        }
    }

    /// The panel's size for this card.
    pub fn size(&self) -> (f64, f64) {
        match self {
            Card::Morning(view) => card_size(view),
            // Spec 151 (review of PR 324): an edit's text gets up to six lines, then scrolls.
            Card::Alert(alert) if alert.copy.is_some() => (
                CARD_WIDTH,
                2.0 * CARD_PAD
                    + CARD_TITLE
                    + text_lines(&alert.detail) as f64 * CARD_LINE
                    + CARD_KEYS,
            ),
            // Spec 1291 R-10: a meeting's times, and the rest under "Also".
            Card::Alert(alert) => (
                CARD_WIDTH,
                2.0 * CARD_PAD
                    + CARD_TITLE
                    + alert.detail.lines().count().max(1) as f64 * CARD_LINE
                    + alert.choices().len() as f64 * CARD_ROW
                    + CARD_KEYS,
            ),
            // One size while it streams, so the panel never jumps (R-2): four lines and "More".
            // What the agent's answer came with takes its lines once, at the end (spec 922).
            Card::Answer(view) => {
                let added: usize = view.added.iter().map(|line| wrapped_lines(line)).sum();
                let used = match view.used.len() {
                    0 => 0,
                    n => 1 + n.min(USED_ROWS),
                };
                (
                    CARD_WIDTH,
                    2.0 * CARD_PAD
                        + CARD_TITLE
                        + (ANSWER_LINES + added + used + 1) as f64 * CARD_LINE
                        + CARD_KEYS,
                )
            }
            // The language, who reads the text, the reminder and Copy message.
            #[cfg(target_os = "macos")]
            Card::Meeting(view) => (
                CARD_WIDTH,
                2.0 * CARD_PAD
                    + CARD_TITLE
                    + (3 + text_lines(&view.who_reads)) as f64 * CARD_LINE
                    + CARD_KEYS,
            ),
            // Spec 27: a line per thing understood, a row per choice (`.task` in the page).
            #[cfg(target_os = "macos")]
            Card::Command(view) => (
                CARD_WIDTH,
                2.0 * CARD_PAD
                    + CARD_TITLE
                    + match view.whole {
                        true => (view.lines.iter())
                            .map(|line| wrapped_at(line, WHOLE_LETTERS))
                            .sum::<usize>(),
                        false => view.lines.len(),
                    } as f64
                        * CARD_LINE
                    + view.options.len() as f64 * CARD_ROW
                    // Spec 382 R-28: "Similar open issues" and a line per issue, or the quiet
                    // line (R-29).
                    + if view.similar.is_empty() {
                        0.0
                    } else {
                        (view.similar.len() + 1) as f64 * CARD_LINE
                    }
                    + if view.note.is_some() { CARD_LINE } else { 0.0 }
                    + if view.third.is_some() { CARD_LINE } else { 0.0 }
                    + CARD_KEYS,
            ),
        }
    }
}

/// Heights in points; the pill's `Card.svelte` uses the same ones, so the panel fits the card exactly.
/// `--space-5` in the page.
pub const CARD_PAD: f64 = 20.0;
pub const CARD_TITLE: f64 = 24.0;
pub const CARD_LINE: f64 = 20.0;
pub const CARD_ROW: f64 = 32.0;
pub const CARD_KEYS: f64 = 42.0;
/// A mail item on the morning card (spec 381 R-4): two 20 pt lines in a raised row, and its
/// gap (`.mail` in the page).
pub const MAIL_ROW: f64 = 48.0;

/// The panel's size for a card.
pub fn card_size(view: &CardView) -> (f64, f64) {
    let lines = [
        view.yesterday.is_some(),
        view.meetings.is_some(),
        view.footer.is_some(),
        view.mail.is_some(),
        view.stale.is_some(),
        view.todos_more.is_some(),
        view.mail_part.is_some(),
        view.mail_part.as_ref().is_some_and(|p| p.more.is_some()),
    ]
    .iter()
    .filter(|&&on| on)
    .count() as f64;
    let tasks = view.tasks.len() as f64;
    let mails = view.mail_part.as_ref().map_or(0, |p| p.rows.len()) as f64;
    let height = 2.0 * CARD_PAD
        + CARD_TITLE
        + lines * CARD_LINE
        + tasks * CARD_ROW
        + mails * MAIL_ROW
        + CARD_KEYS;
    (CARD_WIDTH, height)
}

/// The alert after three fallbacks in a row: which provider keeps failing, which one stood in,
/// and a link to the role's row in Settings → Providers (R-28).
/// `commands` is the model that runs voice commands (spec 1037, R-12a).
pub fn fallback_notice(config: &Config, role: Role, commands: &ResolvedTask) -> Card {
    let name = |id: &str| {
        config
            .provider(id)
            .map_or_else(|| id.to_owned(), |p| p.name.clone())
    };
    let (main, spare) = match role {
        Role::Speech => (
            config.speech.provider.clone(),
            config.speech.fallback.as_ref(),
        ),
        Role::Cleanup => (
            config.cleanup.provider.clone(),
            config.cleanup.fallback.as_ref(),
        ),
        // Commands fall back to cleanup's fallback (spec 27, R-21).
        Role::Commands => (commands.provider.clone(), config.cleanup.fallback.as_ref()),
    };
    let spare = spare.map_or_else(|| "the fallback".to_owned(), |f| name(&f.provider));
    Card::Alert(AlertView {
        title: format!("{} keeps failing", name(&main)),
        detail: format!(
            "{} {} in a row went to {spare}. Nothing was changed.",
            hyperme_core::fallback::STREAK,
            match role {
                Role::Speech => "dictations",
                Role::Cleanup => "cleanups",
                Role::Commands => "commands",
            }
        ),
        action: "Open".to_owned(),
        link: Some(format!("hyperme://settings/providers/{}", role.section())),
        copy: None,
        later: None,
    })
}

/// Issue #1036: the alert at the start of a spell of the cleanup provider's limit (its rate
/// limit or quota). With a fallback, it says the fallback cleans meanwhile; with none, that text
/// is pasted without cleanup, and Open leads to the cleanup row, where the fallback is set.
pub fn limit_notice(config: &Config, notice: hyperme_core::fallback::LimitNotice) -> Card {
    let name = |id: &str| {
        config
            .provider(id)
            .map_or_else(|| id.to_owned(), |p| p.name.clone())
    };
    use hyperme_core::fallback::LimitNotice;
    // A fallback on the main provider (another of its models, as Groq limits each model on its
    // own) is named by its model, without its vendor prefix (review 2 of PR 1039).
    let spare = config.cleanup.fallback.as_ref().map(|f| {
        if f.provider == config.cleanup.provider {
            f.model.rsplit('/').next().unwrap_or(&f.model).to_owned()
        } else {
            name(&f.provider)
        }
    });
    // Each detail fits the alert's one line (the E2E's images of PR 1039); Open goes to the
    // cleanup row of Settings, where the fallback is set.
    let detail = match (notice, spare) {
        (LimitNotice::Fallback, Some(spare)) => {
            format!("{spare} cleans your text until it resets.")
        }
        // A fallback is set but failed too (reviews of PR 1039).
        (LimitNotice::Raw, Some(spare)) => format!("{spare} failed too. Pasted without cleanup."),
        (_, None) => "Pasted without cleanup. Open to add a fallback.".to_owned(),
    };
    Card::Alert(AlertView {
        title: format!("{} limit reached", name(&config.cleanup.provider)),
        detail,
        action: "Open".to_owned(),
        link: Some(format!(
            "hyperme://settings/providers/{}",
            Role::Cleanup.section()
        )),
        copy: None,
        later: None,
    })
}

/// Whether a dictation's closing pill tells of a move away from a silent microphone (#723, the
/// owner's answer on #832): a plain paste, or nothing heard. "Raw text" and "via" keep their own
/// caveat, which no other place shows. Drawn as "Raw text" is (a result with a caveat), and held
/// long enough to read.
pub fn tells_moved(status: &Status) -> bool {
    matches!(
        status,
        Status::Done {
            raw: false,
            via: None
        } | Status::NothingHeard
    )
}

/// The words of a dictation's close that tells its move ([`tells_moved`]), for the pill, or for
/// the sheet's line or a card's waiting message when one of them stays on the panel.
pub fn moved_view(status: &Status, moved: &Moved) -> Option<View> {
    tells_moved(status).then(|| View {
        kind: "raw",
        label: moved_line(moved, *status == Status::NothingHeard),
        hide_after_ms: Some(4000),
        retry: false,
        undo: None,
    })
}

/// The few words for a move, the same for the move and its first skip: the microphone that gave
/// no sound and the one that recorded, by the name the system lists. Short, so a headset's full
/// name ("Alexis's AirPods Pro") fits the pill's 420 pt. With nothing heard, it says so first and
/// leaves out the name, so it never reads as a success.
fn moved_line(moved: &Moved, nothing_heard: bool) -> String {
    let from = match moved.from {
        Silent::Mac => "Mac mic",
        Silent::Display => "Display mic",
    };
    if nothing_heard {
        format!("Nothing heard · {from} silent")
    } else {
        format!("{from} silent · used {}", moved.to)
    }
}

#[cfg(test)]
mod moved_tests {
    use super::*;

    /// An invented headset name as long as macOS's own ("<name>'s AirPods Pro Max").
    const HEADSET: &str = "Alexis's AirPods Pro Max";

    fn moved(from: Silent, skipped: bool) -> Moved {
        Moved {
            from,
            to: HEADSET.into(),
            skipped,
        }
    }

    fn said(status: &Status, m: &Moved) -> View {
        moved_view(status, m).expect("a close that tells the move")
    }

    /// #723, #832: a dictation that moved says so on its closing pill, once, in place of
    /// "Pasted", drawn as "Raw text" is; its first skip says the same; with nothing heard it
    /// says that first. Every line fits the pill with a full headset name.
    #[test]
    fn a_move_is_told_on_the_closing_pill() {
        let done = Status::Done {
            raw: false,
            via: None,
        };
        let view = said(&done, &moved(Silent::Mac, false));
        assert_eq!(
            (view.kind, view.label.as_str(), view.hide_after_ms),
            (
                "raw",
                "Mac mic silent · used Alexis's AirPods Pro Max",
                Some(4000)
            )
        );
        assert_eq!(said(&done, &moved(Silent::Mac, true)).label, view.label);
        assert_eq!(
            said(&Status::NothingHeard, &moved(Silent::Mac, false)).label,
            "Nothing heard · Mac mic silent"
        );
        let longest = said(&done, &moved(Silent::Display, true));
        assert_eq!(
            longest.label,
            "Display mic silent · used Alexis's AirPods Pro Max"
        );
        assert!(width_for(&longest) <= 420.0, "{}", width_for(&longest));
    }

    /// #723, #832: a status that is not a dictation's close, or a close that carries its own
    /// caveat ("Raw text", "via"), does not tell the move.
    #[test]
    fn only_a_plain_close_tells_the_move() {
        let m = moved(Silent::Mac, false);
        for status in [
            Status::Recording,
            Status::Cancelled,
            Status::Done {
                raw: true,
                via: None,
            },
            Status::Done {
                raw: false,
                via: Some("OpenAI".into()),
            },
        ] {
            assert_eq!(moved_view(&status, &m), None, "{status:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    /// specs/96, AC-13: the notice names the failing provider and the one that stood in, and
    /// links to the role's row; it changes nothing.
    #[test]
    fn the_fallback_notice_links_to_the_role_row() {
        use hyperme_core::config::{self, Config, DEFAULT_CONFIG, Role};
        let text = config::set_fallback(
            DEFAULT_CONFIG,
            Role::Speech,
            Some(("openai-speech", "gpt-live-transcribe")),
        )
        .unwrap();
        let config = Config::parse(&text, std::path::Path::new("c.toml")).unwrap();
        let commands = config::automatic_commands(&config, &|_| false).task;
        let super::Card::Alert(alert) = super::fallback_notice(&config, Role::Speech, &commands)
        else {
            panic!("an alert");
        };
        assert_eq!(alert.title, "Speechmatics keeps failing");
        assert!(
            alert
                .detail
                .contains("3 dictations in a row went to OpenAI"),
            "{}",
            alert.detail
        );
        assert_eq!(
            alert.link.as_deref(),
            Some("hyperme://settings/providers/speech")
        );
    }

    /// Issue #1036, AC-3: with no fallback, the limit notice names the provider, says the text
    /// is pasted without cleanup and points to the cleanup fallback; with one, it names it.
    #[test]
    fn the_limit_notice_says_what_happens_and_where_to_fix_it() {
        use hyperme_core::config::{self, Config, DEFAULT_CONFIG, Role};
        use hyperme_core::fallback::LimitNotice;
        let alert = |config: &Config, notice| match super::limit_notice(config, notice) {
            super::Card::Alert(alert) => alert,
            other => panic!("an alert, not {other:?}"),
        };
        let none = alert(&Config::default(), LimitNotice::Raw);
        assert_eq!(none.title, "Groq limit reached");
        assert_eq!(
            none.detail,
            "Pasted without cleanup. Open to add a fallback."
        );
        assert_eq!(
            none.link.as_deref(),
            Some("hyperme://settings/providers/cleanup")
        );
        let with = |provider, model| {
            let text = config::set_fallback(DEFAULT_CONFIG, Role::Cleanup, Some((provider, model)))
                .unwrap();
            Config::parse(&text, std::path::Path::new("c.toml")).unwrap()
        };
        let other = with("openai", "gpt-6-luna");
        assert_eq!(
            alert(&other, LimitNotice::Fallback).detail,
            "OpenAI cleans your text until it resets."
        );
        // A fallback that failed too is not told to set one.
        assert_eq!(
            alert(&other, LimitNotice::Raw).detail,
            "OpenAI failed too. Pasted without cleanup."
        );
        // Another model of the same provider is named by its model, without its vendor prefix.
        let same = with("groq", "openai/gpt-oss-120b");
        assert_eq!(
            alert(&same, LimitNotice::Fallback).detail,
            "gpt-oss-120b cleans your text until it resets."
        );
        // Each fits the alert's one line, which cut the first wording (E2E images of PR 1039).
        for config in [&Config::default(), &other, &same] {
            for notice in [LimitNotice::Fallback, LimitNotice::Raw] {
                let detail = alert(config, notice).detail;
                assert!(detail.chars().count() <= 48, "{detail}");
            }
        }
    }

    use super::*;

    fn view(status: Status) -> View {
        match change_for(&status) {
            Change::Show(view) => view,
            other => panic!("{status:?} gives {other:?}"),
        }
    }

    /// docs/UX.md, "The pill": each state, its copy and how long it stays.
    #[test]
    fn the_states_match_the_ux_table() {
        assert_eq!(view(Status::Recording).kind, "recording");
        // #167 AC-6: hands-free has its own look, wide enough for its two buttons.
        let locked = view(Status::Locked);
        assert_eq!(
            (locked.kind, locked.label.as_str(), locked.hide_after_ms),
            ("locked", "", None)
        );
        assert_eq!(width_for(&locked), LOCKED_WIDTH);
        // #1233 AC-3: the countdown keeps the pill it counts in, its kind and its width.
        for (hands_free, before) in [(false, Status::Recording), (true, Status::Locked)] {
            let before = view(before);
            for (left_s, label) in [(10, "0:10"), (1, "0:01")] {
                let counting = view(Status::Ending { left_s, hands_free });
                assert_eq!(
                    (
                        counting.kind,
                        counting.label.as_str(),
                        counting.hide_after_ms
                    ),
                    (before.kind, label, None)
                );
                assert_eq!(width_for(&counting), width_for(&before));
            }
        }
        assert_eq!(view(Status::Transcribing).kind, "working");
        assert_eq!(view(Status::Cleaning).kind, "working");
        let done = view(Status::Done {
            raw: false,
            via: None,
        });
        assert_eq!(
            (done.kind, done.label.as_str(), done.hide_after_ms),
            ("done", "Pasted", Some(600))
        );
        // specs/96, AC-10: the fallback that answered is named.
        let via = view(Status::Done {
            raw: false,
            via: Some("OpenAI".to_owned()),
        });
        assert_eq!(
            (via.kind, via.label.as_str()),
            ("done", "Pasted · via OpenAI")
        );
        let raw = view(Status::Done {
            raw: true,
            via: None,
        });
        assert_eq!(
            (raw.kind, raw.label.as_str(), raw.hide_after_ms),
            ("raw", "Raw text", Some(2000))
        );
        let quiet = view(Status::NothingHeard);
        assert_eq!(
            (quiet.label.as_str(), quiet.hide_after_ms),
            ("Nothing heard", Some(1500))
        );
        let notice = view(Status::SecureInput);
        assert_eq!(
            (notice.label.as_str(), notice.hide_after_ms),
            ("Not available in password fields", Some(2000))
        );
        assert_eq!(change_for(&Status::Cancelled), Change::Hide);
        // #1486 AC-1: only a cancelled dictation that was kept offers Undo, by its id, for 3 s.
        let undo = view(Status::CancelledKept { id: 7 });
        assert_eq!(
            (
                undo.label.as_str(),
                undo.hide_after_ms,
                undo.undo,
                undo.retry
            ),
            ("Cancelled · Undo", Some(3000), Some(7), false)
        );
        assert_eq!(change_for(&Status::Idle), Change::Keep);
        assert_eq!(view(Status::StillWorking).label, "Still working");
    }

    /// R-19 to R-21: errors show the message for 4 s; R-31: a saved dictation offers Retry until
    /// clicked.
    #[test]
    fn errors_and_retry() {
        let error = view(Status::Failed {
            message: "speechmatics: the key was rejected. Check it in Settings".into(),
            retry: false,
        });
        assert_eq!(
            (error.kind, error.hide_after_ms, error.retry),
            ("error", Some(4000), false)
        );
        assert!(error.label.contains("speechmatics"));

        let retry = view(Status::Failed {
            message: "Speech: speechmatics: the connection dropped".into(),
            retry: true,
        });
        assert_eq!(
            (
                retry.kind,
                retry.label.as_str(),
                retry.hide_after_ms,
                retry.retry
            ),
            ("retry", "Connection lost · Retry", None, true)
        );
    }

    /// Spec 12 AC-97 (R-130): a question spoken while Forget is under way was not lost with the connection,
    /// and the pill says so in words that fit in its widest with Retry.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_question_refused_by_forget_is_not_a_lost_connection() {
        let refused = view(Status::Failed {
            message: hyperme_platform::forgetting::Stop::Changing.to_string(),
            retry: true,
        });
        assert!(width_for(&refused) < 420.0, "{}", refused.label);
        assert_eq!(
            refused.label,
            "Your knowledge is changing right now · Retry"
        );
    }

    /// A speech provider at its plan's limit of sessions at once says it is busy, not that the
    /// connection was lost: 62 of the owner's dictations showed "Connection lost" for
    /// Speechmatics' `quota_exceeded` (28 and 29 November 2026).
    #[test]
    fn a_busy_provider_is_not_a_lost_connection() {
        let busy = view(Status::Failed {
            message: "Speech: Speechmatics is busy: too many sessions at once. Try again.".into(),
            retry: true,
        });
        assert_eq!(busy.label, "Speechmatics busy · Retry");
    }

    /// The bead at rest (U-13, brought forward by the owner): with "Show while idle" on, the
    /// pill rests as the small bead instead of hiding; off, it hides as before.
    #[test]
    fn at_rest_the_pill_becomes_the_bead_or_hides() {
        let Change::Show(bead) = rest(true) else {
            panic!("the bead shows while idle");
        };
        assert_eq!(
            (bead.kind, bead.label.as_str(), bead.hide_after_ms),
            ("idle", "", None)
        );
        assert_eq!(width_for(&bead), BEAD_WIDTH);
        assert_eq!(rest(false), Change::Hide);
    }

    /// Spec 391, R-45, AC-1: never two bubbles. With the native bubble the pill's page draws no
    /// bead and its panel goes; without it (Linux, Windows), the bead as before.
    #[test]
    fn with_the_native_bubble_the_page_draws_no_bead_at_rest() {
        assert_eq!(rest_for(true, true), Change::Hide);
        assert_eq!(rest_for(false, true), Change::Hide);
        assert_eq!(rest_for(true, false), rest(true));
        assert_eq!(rest_for(false, false), rest(false));
    }

    /// Spec 391, R-48 and AC-22 as proposed on 5 December 2026 (owner: "I see the old black pill
    /// and the new Avatar transformed into a dictation pill"): while Hyper shows, it draws the
    /// recording and the plain working state itself, so the pill's page shows neither; every
    /// state with words (done, errors, retry, "Still working", "Editing…") is unchanged. Hands-free
    /// too is Hyper's, with its ✕ and ✓ (owner, 5 December 2026: "when I do the double FN. It only
    /// works on the old pill. The new pill doesn't work"). Without Hyper on screen (Linux,
    /// Windows, Hyper hidden), the pill as in 0.1, hands-free bars and buttons included.
    #[test]
    fn while_hyper_shows_the_pill_draws_no_recording_look() {
        let drawn_by_hyper = [
            Status::Recording,
            Status::Locked,
            Status::Transcribing,
            Status::Cleaning,
            Status::Pasting,
        ];
        for status in every_status() {
            assert_eq!(
                change_with(&status, false),
                change_for(&status),
                "{status:?}"
            );
            let expected =
                if drawn_by_hyper.contains(&status) || matches!(status, Status::Ending { .. }) {
                    Change::Clear
                } else {
                    change_for(&status)
                };
            assert_eq!(change_with(&status, true), expected, "{status:?}");
        }
    }

    /// Issue 561, AC-1 (Q-2: B, "Sheet stays"): with the sheet or a card on the panel, no status
    /// of a dictation changes the panel, whether or not Hyper is shown. Anywhere else (rest, a pill
    /// state), as before.
    #[test]
    fn a_dictation_leaves_the_sheet_or_a_card_on_the_panel() {
        for status in every_status() {
            for kind in ["sheet", "card"] {
                for hyper in [true, false] {
                    assert_eq!(
                        dictation_panel(&status, Some(kind), hyper),
                        Change::Keep,
                        "{kind} {hyper} {status:?}"
                    );
                }
            }
            for kind in [None, Some("idle"), Some("recording"), Some("done")] {
                for hyper in [true, false] {
                    assert_eq!(
                        dictation_panel(&status, kind, hyper),
                        change_with(&status, hyper),
                        "{kind:?} {status:?}"
                    );
                }
            }
        }
    }

    /// Issue 561, Q-1 (owner: "Keep it open"), AC-16, AC-17: with the sheet or a card kept, the
    /// states that carry words for the user leave their pill as a message; a plain paste, a
    /// cancel and a dictation's route show only Hyper's look.
    #[test]
    fn a_kept_panel_gets_the_message_of_each_state_with_words() {
        let silent = [
            Status::Idle,
            Status::Recording,
            Status::Locked,
            Status::Transcribing,
            Status::Cleaning,
            Status::Pasting,
            Status::Done {
                raw: false,
                via: None,
            },
            Status::Done {
                raw: false,
                via: Some("Groq".into()),
            },
            Status::Cancelled,
            Status::CancelledKept { id: 7 },
            Status::StillWorking,
            Status::Editing,
            Status::Edited { text: "x".into() },
            Status::Question,
            Status::Answered,
            Status::Action,
            Status::Acted,
        ];
        for status in every_status() {
            let message = dictation_message(&status);
            if silent.contains(&status) || matches!(status, Status::Ending { .. }) {
                assert_eq!(message, None, "{status:?}");
                continue;
            }
            let Change::Show(view) = change_for(&status) else {
                panic!("{status:?} has a pill");
            };
            assert_eq!(message, Some(view), "{status:?}");
        }
    }

    /// Issue 561, AC-14: the fallback notice waits during a dictation and while the sheet or a
    /// card is up; it shows at rest or over a pill state.
    #[test]
    fn the_fallback_notice_never_opens_over_the_sheet_or_a_card() {
        assert!(notice_waits(true, None));
        assert!(notice_waits(false, Some("sheet")));
        assert!(notice_waits(false, Some("card")));
        assert!(notice_waits(false, Some("undo")));
        assert!(!notice_waits(false, None));
        assert!(!notice_waits(false, Some("idle")));
        assert!(!notice_waits(false, Some("done")));
    }

    /// Spec 391, R-51, QS-12 (owner, 5 December 2026): with Hyper shown, Locked shows no web
    /// pill, since Hyper's own pill has the ✕ and ✓; with Hyper hidden (Linux, Windows, "Show
    /// while idle" off) the web pill keeps its hands-free bars and buttons, as in 0.1.
    #[test]
    fn locked_with_hyper_shown_hides_the_web_hands_free_pill() {
        assert_eq!(change_with(&Status::Locked, true), Change::Clear);
        let Change::Show(view) = change_with(&Status::Locked, false) else {
            panic!("without Hyper the hands-free pill shows");
        };
        assert_eq!(view.kind, "locked");
    }

    /// Spec 391, R-48, R-51: the page gets the level only when it draws bars, which with Hyper
    /// on screen is never: Hyper draws them, hands-free's included.
    #[test]
    fn the_page_gets_the_level_only_when_it_draws_bars() {
        assert!(page_wants_level(false));
        assert!(!page_wants_level(true));
    }

    fn answer(thread: i64, done: bool) -> Card {
        Card::Answer(AnswerView {
            thread,
            title: "Q".into(),
            text: String::new(),
            done,
            failed: None,
            note: None,
            working: false,
            added: Vec::new(),
            turn: 0,
            used: Vec::new(),
            by_agent: false,
        })
    }

    /// Review of PR 506 (spec 271, R-5, R-20): a dictation Hyper draws takes an answer card's
    /// place as the recording pill did, so a question asked over it continues its thread and the
    /// thread is never deleted; only an answer still streaming stops. A panel emptied for good
    /// closes the card, as before.
    #[test]
    fn a_dictation_hyper_draws_keeps_the_answer_thread_for_a_follow_up() {
        let replaced = |card: &Card| answer_leaves(Some(card), true);
        assert_eq!(
            replaced(&answer(7, true)),
            Some(AnswerLeaves::FollowUp {
                thread: 7,
                cancel: false
            })
        );
        assert_eq!(
            replaced(&answer(7, false)),
            Some(AnswerLeaves::FollowUp {
                thread: 7,
                cancel: true
            })
        );
        assert_eq!(
            answer_leaves(Some(&answer(7, true)), false),
            Some(AnswerLeaves::Closed { thread: 7 })
        );
        assert_eq!(answer_leaves(None, true), None);
        let alert = Card::Alert(AlertView {
            title: "t".into(),
            detail: "d".into(),
            action: "Fix".into(),
            link: None,
            copy: None,
            later: None,
        });
        assert_eq!(answer_leaves(Some(&alert), true), None);
    }

    /// Issue 561, AC-5: a card that replaces an answer card closes its thread and stops its
    /// stream; another thread's answer closes it without stopping the new stream; the same
    /// thread's answer (a follow-up) leaves it alone.
    #[test]
    fn a_card_in_an_answer_cards_place_closes_its_thread() {
        let alert = Card::Alert(AlertView {
            title: "t".into(),
            detail: "d".into(),
            action: "Fix".into(),
            link: None,
            copy: None,
            later: None,
        });
        assert_eq!(
            answer_replaced(Some(&answer(7, false)), &alert),
            Some((7, true))
        );
        assert_eq!(
            answer_replaced(Some(&answer(7, true)), &answer(8, false)),
            Some((7, false))
        );
        assert_eq!(
            answer_replaced(Some(&answer(7, true)), &answer(7, false)),
            None
        );
        assert_eq!(answer_replaced(Some(&alert), &answer(7, false)), None);
        assert_eq!(answer_replaced(None, &alert), None);
    }

    /// Spec 1049 R-14b, #1181: while the native quick panel is the slot's sheet the pill's
    /// panel draws nothing and lets clicks through, so a click on the ask box under it reaches
    /// the native panel; the web sheet, a pill or a card on the panel still take clicks.
    #[test]
    fn the_pill_panel_lets_clicks_through_while_the_native_panel_is_the_sheet() {
        let native = panel_sync(page_draws(Some("sheet"), true), true);
        assert_eq!(
            native,
            PanelSync {
                ordered_in: true,
                ignores_mouse: Some(true)
            }
        );
        for (kind, native_panel) in [("sheet", false), ("listening", true), ("card", true)] {
            assert_eq!(
                panel_sync(page_draws(Some(kind), native_panel), true).ignores_mouse,
                Some(false),
                "{kind}, native panel {native_panel}"
            );
        }
        assert!(!page_draws(None, true));
        assert!(!page_draws(None, false));
    }

    /// Spec 391, R-52: the pill's first frame is no slower than 0.1's. WebKit stops drawing an
    /// ordered-out panel and takes about 45 ms to wake it (gate, 3 December 2026: 158 ms with the
    /// panel ordered out, 112 ms with the bead keeping it on screen), so with the native bubble
    /// the empty panel stays on screen at rest, letting clicks through. Without the native bubble
    /// the mouse setting is never touched (review of PR 413), and the panel goes as before.
    #[test]
    fn with_the_native_bubble_the_empty_panel_stays_on_screen_at_rest() {
        let rest = panel_sync(false, true);
        assert!(rest.ordered_in);
        assert_eq!(rest.ignores_mouse, Some(true));
        assert_eq!(
            panel_sync(true, true),
            PanelSync {
                ordered_in: true,
                ignores_mouse: Some(false)
            }
        );
        assert_eq!(
            panel_sync(false, false),
            PanelSync {
                ordered_in: false,
                ignores_mouse: None
            }
        );
        assert_eq!(
            panel_sync(true, false),
            PanelSync {
                ordered_in: true,
                ignores_mouse: None
            }
        );
    }

    /// Issue 1266 AC-1, AC-2: the claims are settled at start and once the main thread saw nobody
    /// hold the keyboard and no panel key; never while a field holds it, a panel is key, or a
    /// claim came after the count was read.
    #[cfg(target_os = "macos")]
    #[test]
    fn key_claims_settle_only_when_no_panel_can_be_key() {
        use KeyHolder::{AskBox, EditForm, Nobody};
        let claims = KeyClaims::new();
        assert!(claims.settled(), "no field was ever used");
        claims.claim();
        assert!(!claims.settled());
        for (holder, key) in [(AskBox, false), (EditForm, false), (Nobody, true)] {
            claims.settle(claims.count(), holder, key);
            assert!(!claims.settled(), "{holder:?}, a panel key: {key}");
        }
        let before = claims.count();
        claims.claim();
        claims.settle(before, Nobody, false);
        assert!(!claims.settled(), "a claim after the count was read");
        claims.settle(claims.count(), Nobody, false);
        assert!(claims.settled());
        claims.claim();
        assert!(!claims.settled(), "claimed again");
    }

    /// Issue 1266 AC-4: the native box takes the keyboard only while it still holds it and no
    /// paste is on its way, unless its panel is key already.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_box_takes_the_keyboard_only_while_it_holds_it_and_nothing_pastes() {
        assert!(box_may_take_key(KeyHolder::AskBox, false, false));
        assert!(!box_may_take_key(KeyHolder::AskBox, true, false));
        assert!(box_may_take_key(KeyHolder::AskBox, true, true));
        assert!(!box_may_take_key(KeyHolder::Nobody, false, true));
        assert!(!box_may_take_key(KeyHolder::EditForm, false, false));
    }

    /// Issue 606 (spec 391, R-24, R-26): Esc in the ask box gives the keyboard back while the
    /// sheet stays open, so the panel the sheet is drawn in is never ordered out. Only an empty
    /// panel is, and a panel that is no longer key is left alone.
    #[test]
    fn giving_the_keyboard_back_never_orders_out_what_shows() {
        assert_eq!(key_back(false, true, true), KeyBack::PassOn);
        assert_eq!(key_back(false, true, false), KeyBack::Reorder);
        // ⌘Tab away blurs the box: the keyboard is already gone, the sheet stays as it is.
        assert_eq!(key_back(false, false, true), KeyBack::Nothing);
        // The box or an Edit form still holds the keys: they stay with it.
        assert_eq!(key_back(true, true, true), KeyBack::Nothing);
    }

    /// #1271 AC-5: the box let go and the panel closed, and before that reached the main thread
    /// the next opening's box took the cursor: neither the box nor the keyboard is taken from it.
    /// With nobody holding it, both are, as on every close.
    #[test]
    #[cfg(target_os = "macos")]
    fn a_late_give_back_never_takes_the_next_openings_cursor() {
        let next = KeyHolder::AskBox;
        assert!(!next.ask_box_is(false), "the box is not told to let go");
        assert_eq!(native_key_back(next, true), KeyBack::Nothing);
        assert!(next.ask_box_is(true));
        for holder in [KeyHolder::Nobody, KeyHolder::EditForm] {
            assert!(holder.ask_box_is(false));
            assert!(!holder.ask_box_is(true), "nor to take what it lost");
            assert_eq!(native_key_back(holder, true), KeyBack::PassOn);
        }
        // Another window is key, or none: nothing to pass on.
        assert_eq!(native_key_back(KeyHolder::Nobody, false), KeyBack::Nothing);
    }

    #[derive(Default)]
    struct FakePanel(std::cell::RefCell<(bool, Option<bool>, bool)>);

    impl PanelOps for FakePanel {
        fn order(&self, ordered_in: bool) {
            self.0.borrow_mut().0 = ordered_in;
        }
        fn ignore_mouse(&self, on: bool) {
            self.0.borrow_mut().1 = Some(on);
        }
        fn shadow_off(&self) {
            self.0.borrow_mut().2 = false;
        }
    }

    /// Review of PR 413: a hide and a show queue their panel work separately, and the main thread
    /// may run it in either order. Each piece reads what is showing when it runs, so a card that
    /// showed last always takes clicks and an empty panel always lets them through, whichever ran
    /// first.
    #[test]
    fn the_panel_follows_what_shows_whichever_order_the_queue_runs() {
        use std::sync::atomic::{AtomicBool, Ordering};
        // What a queued sync does when the main thread runs it: read what shows now.
        fn sync(panel: &FakePanel, showing: &AtomicBool) {
            apply_sync(panel, panel_sync(showing.load(Ordering::SeqCst), true));
        }
        // hide() then show_card_as(): a card shows last, so it must take clicks; and a show
        // then a hide: the empty panel must let clicks through.
        for (first, last, want_ignores) in [(false, true, false), (true, false, true)] {
            let showing = AtomicBool::new(first);
            // Both syncs are queued; the state has moved on to `last` before either runs.
            showing.store(last, Ordering::SeqCst);
            let queued: [fn(&FakePanel, &AtomicBool); 2] = [sync, sync];
            for reversed in [false, true] {
                let panel = FakePanel::default();
                let order: Vec<_> = if reversed {
                    queued.iter().rev().collect()
                } else {
                    queued.iter().collect()
                };
                for run in order {
                    run(&panel, &showing);
                }
                let (ordered_in, ignores, _) = *panel.0.borrow();
                assert!(ordered_in);
                assert_eq!(
                    ignores,
                    Some(want_ignores),
                    "showing last {last}, reversed {reversed}"
                );
            }
        }
    }

    /// The label sits in the exact centre: the state's mark is drawn at the left edge, so the
    /// pill keeps the same room on the right (owner, 26 November 2026: "Pasted" sat right of
    /// centre).
    #[test]
    fn labels_have_room_for_the_mark_on_both_sides() {
        let quiet = width_for(&view(Status::NothingHeard));
        assert!(quiet >= 2.0 * (14.0 + 16.0) + 13.0 * 7.2, "{quiet}");
    }

    #[test]
    fn longer_labels_widen_the_pill() {
        assert_eq!(width_for(&view(Status::Recording)), 120.0);
        assert_eq!(
            width_for(&view(Status::Done {
                raw: false,
                via: None
            })),
            120.0
        );
        let notice = width_for(&view(Status::SecureInput));
        assert!(notice > 250.0 && notice <= 420.0, "{notice}");
        // The state's line, the gap and "Nothing heard" fit without an ellipsis: 14 px padding
        // each side, 14 px line, 8 px gap and about 7.2 px a character.
        let quiet = width_for(&view(Status::NothingHeard));
        assert!(quiet >= 14.0 * 2.0 + 14.0 + 8.0 + 13.0 * 7.2, "{quiet}");
    }
}

/// The input level for the meter, 0 to 1, from one frame of PCM16 (R-4): its RMS on a decibel
/// scale from -50 dBFS (silence) to 0 dBFS.
pub fn level(frame: &[i16]) -> f32 {
    if frame.is_empty() {
        return 0.0;
    }
    let mean_square = frame
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum::<f64>()
        / frame.len() as f64;
    let rms = mean_square.sqrt() / f64::from(i16::MAX);
    if rms <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * rms.log10();
    ((db + 50.0) / 50.0).clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod level_tests {
    use super::level;

    /// R-4: silence reads 0, full scale reads 1, speech-like levels fall in between.
    #[test]
    fn level_follows_loudness() {
        assert_eq!(level(&[]), 0.0);
        assert_eq!(level(&[0; 480]), 0.0);
        assert!((level(&[i16::MAX; 480]) - 1.0).abs() < 0.01);
        let quiet = level(&[300; 480]);
        let loud = level(&[8000; 480]);
        assert!(0.0 < quiet && quiet < loud && loud < 1.0, "{quiet} {loud}");
    }

    /// The page must ask for the current view once its listeners exist: the bead's view is sent
    /// at launch, before the page has loaded, and was lost, so the bead showed the hidden
    /// recording bars in an opaque square (owner, 26 November 2026).
    #[test]
    fn the_page_asks_for_the_current_view_when_it_loads() {
        let page = include_str!("../../web/src/pill/Pill.svelte");
        assert!(page.contains(".then(() => commands.pillView())"));
        // Hidden means nothing drawn: no capsule, no bars left over from the warm-up.
        assert!(page.contains(".pill.hidden, .pill.card, .pill.sheet { display: none; }"));
    }

    /// scripts/measure-pill.sh times the first frame from the page's mark; without it the
    /// harness has nothing to measure.
    #[test]
    fn the_page_marks_the_first_recording_frame() {
        let page = include_str!("../../web/src/pill/Pill.svelte");
        assert!(page.contains(
            "requestAnimationFrame(() => requestAnimationFrame(() => commands.pillDrawn(kind)))"
        ));
    }

    /// The native shadow is on for the capsule, its states and the card, off for the bead
    /// (spike of 28 November 2026: the bead's shadow outline was jagged).
    #[test]
    fn the_shadow_is_native_except_for_the_bead() {
        for kind in ["recording", "locked", "working", "done", "error", "card"] {
            assert!(super::wants_shadow(kind), "{kind}");
        }
        assert!(!super::wants_shadow("idle"));
    }

    // ---- The morning card ----

    /// The card's padding is `--space-5` in the page and `CARD_PAD` here, so the panel fits the
    /// card exactly (docs/DESIGN.md, 4-point grid).
    #[test]
    fn the_card_padding_matches_the_page() {
        let page = include_str!("../../web/src/pill/Card.svelte");
        assert_eq!(CARD_PAD, 20.0);
        assert!(page.contains("padding: var(--space-5); border-radius: var(--radius-sheet);"));
    }

    use super::{
        CARD_KEYS, CARD_LINE, CARD_PAD, CARD_ROW, CARD_TITLE, CARD_WIDTH, card_size, day_view,
        morning_view,
    };

    use hyperme_core::brief::{DayCounts, Meeting, MorningCard, Part, TaskLine};
    use hyperme_core::tasks::{Due, Group};
    use time::{Date, Month, Time};

    fn day(d: u8) -> Date {
        Date::from_calendar_date(2026, Month::November, d).unwrap()
    }

    fn line(title: &str, group: Group, due: Option<Due>, rolled: u32) -> TaskLine {
        TaskLine {
            id: 1,
            title: title.into(),
            group,
            due,
            rolled,
            stale: false,
            new: false,
            mirror: None,
        }
    }

    fn card() -> MorningCard {
        MorningCard {
            date: day(27),
            meetings: Part::Pending,
            top: Vec::new(),
            more: 0,
            waiting_on: 0,
            proposals: 0,
            mail_to_answer: Part::Pending,
            yesterday: None,
            stale: Vec::new(),
            mail: None,
            mail_off: false,
        }
    }

    /// Review of PR 334: the morning card and alerts take ↵ and Esc.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_morning_card_takes_return_and_escape() {
        use hyperme_platform::card_keys::CardKey;
        let morning = super::Card::Morning(morning_view(&card()));
        assert_eq!(morning.keys(0), [CardKey::Return, CardKey::Escape]);
    }

    /// Spec 151, R-19a (amended with card keys): the edited-text card takes ↵ for Copy and Esc
    /// for Close, like any card that holds its keys.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_edited_text_card_takes_return_for_copy_and_escape_for_close() {
        use super::CardAnswer;
        use hyperme_platform::card_keys::CardKey;
        let edited = super::edited_card("Shorter text.");
        assert_eq!(edited.keys(0), [CardKey::Return, CardKey::Escape]);
        assert_eq!(edited.answer(CardKey::Return, 0), Some(CardAnswer::Copy));
        assert_eq!(edited.answer(CardKey::Escape, 0), Some(CardAnswer::Dismiss));
        let morning = super::Card::Morning(morning_view(&card()));
        assert_eq!(
            morning.answer(CardKey::Return, 0),
            Some(CardAnswer::OpenToday)
        );
    }

    /// AC-9, R-18: before the syncs, the card says "Updating…" for meetings and mail, and
    /// nothing else takes room.
    #[test]
    fn a_card_before_the_syncs_says_updating() {
        let view = morning_view(&card());
        assert_eq!(view.title, "Good morning · Friday 27");
        assert_eq!(view.meetings.as_deref(), Some("Meetings: Updating…"));
        assert_eq!(view.mail.as_deref(), Some("Mail: Updating…"));
        assert_eq!(
            (view.yesterday, view.footer, view.stale),
            (None, None, None)
        );
        assert_eq!(
            card_size(&morning_view(&card())),
            (
                CARD_WIDTH,
                2.0 * CARD_PAD + CARD_TITLE + 2.0 * CARD_LINE + CARD_KEYS
            )
        );
    }

    /// R-17, docs/ux/daily-cards.svg: the date, yesterday, the meetings with the first one's
    /// time, up to five tasks with their marks, waiting and more, and mail to answer; empty
    /// parts take no room.
    #[test]
    fn a_full_card_matches_the_mockup() {
        let mut c = card();
        c.meetings = Part::Ready(vec![
            Meeting {
                title: "Weekly planning".into(),
                start: Time::from_hms(10, 30, 0).unwrap(),
                end: Time::from_hms(11, 0, 0).unwrap(),
                account: None,
                link: None,
            },
            Meeting {
                title: "1:1".into(),
                start: Time::from_hms(15, 0, 0).unwrap(),
                end: Time::from_hms(15, 30, 0).unwrap(),
                account: None,
                link: None,
            },
        ]);
        c.top = vec![
            line(
                "Call the dentist",
                Group::Due,
                Some(Due {
                    date: day(27),
                    time: Some(Time::from_hms(10, 0, 0).unwrap()),
                }),
                0,
            ),
            line(
                "Send Ana the numbers",
                Group::Unblocked {
                    blocker_dropped: false,
                },
                None,
                0,
            ),
            line("Review the copy", Group::Planned, None, 0),
            line("Book the room", Group::RolledOver, None, 2),
        ];
        c.more = 3;
        c.waiting_on = 2;
        c.mail_to_answer = Part::Ready(4);
        c.yesterday = Some(DayCounts {
            captured: 1,
            done: 6,
            moved: 2,
            dropped: 0,
        });
        let view = morning_view(&c);
        assert_eq!(
            view.yesterday.as_deref(),
            Some("Yesterday: 6 done, 2 moved")
        );
        assert_eq!(
            view.meetings.as_deref(),
            Some("2 meetings · first: Weekly planning, 10:30")
        );
        let marks: Vec<(&str, &str)> = view
            .tasks
            .iter()
            .map(|t| (t.mark.as_str(), t.tone))
            .collect();
        assert_eq!(
            marks,
            [
                ("due 10:00", "due"),
                ("unblocked", "unblocked"),
                ("", ""),
                ("rolled 2", "")
            ]
        );
        assert_eq!(
            view.footer.as_deref(),
            Some("2 waiting on blockers · 3 more in Today")
        );
        assert_eq!(view.mail.as_deref(), Some("4 mails to answer"));
        let (_, h) = card_size(&view);
        assert_eq!(
            h,
            2.0 * CARD_PAD + CARD_TITLE + 4.0 * CARD_LINE + 4.0 * CARD_ROW + CARD_KEYS
        );

        c.meetings = Part::Ready(Vec::new());
        c.mail_to_answer = Part::Ready(0);
        let view = morning_view(&c);
        assert_eq!(
            (view.meetings, view.mail),
            (None, None),
            "nothing to say, no line"
        );
    }

    /// Specs/1291-alerts AC-17 (R-23): a to-do that is back after its due time says so on the
    /// card, as in Home; one due another day says nothing.
    #[test]
    fn a_todo_that_is_back_keeps_its_due_mark() {
        let due = |date| {
            Some(Due {
                date,
                time: Some(Time::from_hms(10, 0, 0).unwrap()),
            })
        };
        let mut c = card();
        c.top = vec![
            line("Send the report", Group::Back, due(c.date), 0),
            line(
                "Pay the rent",
                Group::Back,
                due(c.date.previous_day().unwrap()),
                0,
            ),
            line(
                "Book the room",
                Group::Back,
                due(c.date.next_day().unwrap()),
                0,
            ),
        ];
        let marks: Vec<String> = morning_view(&c).tasks.into_iter().map(|t| t.mark).collect();
        assert_eq!(marks, ["due 10:00", "overdue", ""]);
    }

    /// Spec 271, AC-4 (R-6; spec 92, R-20): "what's on today?" shows the same content as the
    /// morning card, titled for any hour, and the thread keeps it as plain lines.
    #[test]
    fn the_day_answer_is_the_morning_card_as_text() {
        let mut c = card();
        c.meetings = Part::Ready(vec![Meeting {
            title: "Weekly planning".into(),
            start: Time::from_hms(10, 30, 0).unwrap(),
            end: Time::from_hms(11, 0, 0).unwrap(),
            account: None,
            link: None,
        }]);
        c.top = vec![
            line(
                "Call the dentist",
                Group::Due,
                Some(Due {
                    date: day(27),
                    time: Some(Time::from_hms(10, 0, 0).unwrap()),
                }),
                0,
            ),
            line("Write the notes", Group::RolledOver, None, 0),
        ];
        c.more = 3;
        c.mail_to_answer = Part::Ready(0);
        let view = day_view(&c);
        let morning = morning_view(&c);
        assert_eq!(view.title, "Today · Friday 27");
        assert_eq!(
            (&view.meetings, &view.tasks, &view.footer, &view.mail),
            (
                &morning.meetings,
                &morning.tasks,
                &morning.footer,
                &morning.mail
            )
        );
        assert_eq!(
            view.text(),
            "Today · Friday 27\n\
             1 meeting · first: Weekly planning, 10:30\n\
             • Call the dentist (due 10:00)\n\
             • Write the notes\n\
             3 more in Today"
        );
        let empty = day_view(&MorningCard {
            mail_to_answer: Part::Ready(0),
            meetings: Part::Ready(Vec::new()),
            ..card()
        });
        assert_eq!(
            empty.text(),
            "Today · Friday 27\nNothing planned for today."
        );
    }

    /// Review of PR 338: an answer still coming is unfinished (a dictation replacing its card
    /// cancels it); a whole answer or a failure is not; a note keeps the rest of the card.
    #[test]
    fn an_unfinished_answer_and_a_note() {
        use super::{AnswerState, answer_card, answer_unfinished, with_note};
        let view = |state| match answer_card(1, "Q", state) {
            super::Card::Answer(v) => v,
            _ => unreachable!(),
        };
        assert!(answer_unfinished(&view(AnswerState::Thinking)));
        assert!(answer_unfinished(&view(AnswerState::Streaming(
            "Li".into()
        ))));
        assert!(!answer_unfinished(&view(AnswerState::Done("Lima.".into()))));
        assert!(!answer_unfinished(&view(AnswerState::Failed(
            "Took too long".into()
        ))));
        let done = view(AnswerState::Done("Lima.".into()));
        let super::Card::Answer(noted) = with_note(&done, "Copied, not pasted") else {
            unreachable!()
        };
        assert_eq!(noted.note.as_deref(), Some("Copied, not pasted"));
        assert_eq!(noted.text, "Lima.");
    }

    /// Spec 271, AC-1 (R-1, R-24): the question's own card shows while its dictation is still
    /// busy and is not replaced by the engine's closing pill; any other card waits, and the
    /// pill still shows when no question card is up.
    #[test]
    fn the_question_card_shows_during_its_dictation_and_stays() {
        use super::{card_may_show, closing_pill_skipped};
        use hyperme_core::dictation::Status;
        assert!(card_may_show(false, false, true, true));
        assert!(!card_may_show(false, false, true, false));
        assert!(card_may_show(true, true, true, true), "streaming updates");
        assert!(
            !card_may_show(true, false, false, true),
            "no update over another card"
        );
        let failed = Status::Failed {
            message: "groq unreachable".into(),
            retry: false,
        };
        assert!(closing_pill_skipped(true, &Status::Answered));
        assert!(closing_pill_skipped(true, &failed));
        assert!(!closing_pill_skipped(false, &Status::Answered));
        assert!(!closing_pill_skipped(true, &Status::Idle));
    }

    /// Spec 271, AC-2 (R-1, R-2), as amended by spec 391 R-29: the answer card has one size
    /// while it streams, room for four lines and the "Open in Chat" line, whatever the answer's
    /// length; a failure says what failed and offers Retry (R-24).
    #[test]
    fn the_answer_card_holds_four_lines() {
        use super::{AnswerState, answer_card};
        let thinking = answer_card(7, "What is the capital of Peru?", AnswerState::Thinking);
        let short = answer_card(
            7,
            "What is the capital of Peru?",
            AnswerState::Done("Lima.".into()),
        );
        let twelve: String = (1..=12).map(|n| format!("Line {n}\n")).collect();
        let long = answer_card(7, "List twelve things", AnswerState::Done(twelve));
        let wrapped = answer_card(7, "Explain", AnswerState::Streaming("word ".repeat(80)));
        let height = 2.0 * CARD_PAD + CARD_TITLE + 5.0 * CARD_LINE + CARD_KEYS;
        for card in [&thinking, &short, &long, &wrapped] {
            assert_eq!(card.size(), (CARD_WIDTH, height));
        }
        let super::Card::Answer(view) = &thinking else {
            panic!()
        };
        assert_eq!(
            (view.title.as_str(), view.text.as_str()),
            ("What is the capital of Peru?", "Thinking…")
        );
        let super::Card::Answer(view) = &short else {
            panic!()
        };
        assert!(view.done);
        let failed = answer_card(
            7,
            "Will it rain?",
            AnswerState::Failed("Took too long".into()),
        );
        let super::Card::Answer(view) = &failed else {
            panic!()
        };
        assert_eq!(view.failed.as_deref(), Some("Took too long"));
        assert_eq!(view.thread, 7);
    }

    /// Spec 922 AC-14 (section 8): the card shows the agent's steps as they start, the newest
    /// always whole: older ones go when four lines are not enough. Its size stays the answer's.
    #[test]
    fn spec922_the_card_shows_the_newest_steps() {
        use super::{AnswerState, answer_card};
        let shown = |steps: &str| {
            let card = answer_card(7, "last lunch?", AnswerState::Working(steps.to_owned()));
            let thinking = answer_card(7, "last lunch?", AnswerState::Thinking);
            assert_eq!(card.size(), thinking.size());
            let super::Card::Answer(view) = card else {
                panic!()
            };
            assert!(view.working && !view.done);
            view.text
        };
        assert_eq!(shown("One\n"), "One");
        assert_eq!(
            shown("One\nTwo\nThree\nFour\nFive\n"),
            "Two\nThree\nFour\nFive"
        );
        let long = format!("Looking at your calendar: {}", "word ".repeat(12));
        assert_eq!(
            shown(&format!("One\nTwo\nThree\n{long}\n")),
            format!("Two\nThree\n{long}")
        );
        let longest = "word ".repeat(60);
        assert_eq!(shown(&format!("One\n{longest}\n")), longest);
    }

    /// Spec 922 AC-14 (R-14, R-21): the agent's answer comes with what HyperMe adds and what it
    /// used, each on lines of its own that the card grows by, three used at most; no address
    /// reaches the page. The answer, which Copy and Paste take, holds no line of HyperMe's.
    #[test]
    fn spec922_the_card_grows_by_what_the_answer_came_with() {
        use super::{AnswerState, UsedView, answer_card};
        use hyperme_core::agent::label::Used;
        // The table `agent_calendar.rs` holds the real dates to.
        let table: serde_json::Value =
            serde_json::from_str(include_str!("../../web/src/lib/pieces/used-when.json")).unwrap();
        let said = |of: &str| table["overnight"][of].as_str().unwrap().to_owned();
        let lunch = Used {
            source: "google:personal".into(),
            id: "e-1".into(),
            title: "Lunch".into(),
            when: said("when"),
            starts: said("starts"),
            page: Some("https://calendar.google.com/calendar/event?eid=1".into()),
        };
        let card = |note: Option<&str>, used: usize| {
            answer_card(
                7,
                "last lunch?",
                AnswerState::Worked {
                    turn: 9,
                    text: "On Tuesday.".into(),
                    note: note.map(str::to_owned),
                    used: vec![UsedView::from(&lunch); used],
                },
            )
        };
        let lines = |card: &super::Card| {
            let plain = answer_card(7, "last lunch?", AnswerState::Done("On Tuesday.".into()));
            (card.size().1 - plain.size().1) / CARD_LINE
        };
        assert_eq!(lines(&card(None, 0)), 0.0);
        assert_eq!(lines(&card(None, 1)), 2.0);
        assert_eq!(lines(&card(None, 7)), 4.0);
        let note = "I could not read this calendar: work.\n\nSome events could not be read.";
        let whole = card(Some(note), 1);
        assert_eq!(lines(&whole), 4.0);
        // Review of PR 1430: the page draws these on one line each, so the card counts one.
        for one in [
            "There were more events than I saw.",
            "Había más eventos de los que he visto.",
            "I looked only at your main calendars.",
            "Solo he mirado tus calendarios principales.",
            "You have more to-dos than I saw.",
            "Tienes más tareas de las que he visto.",
            "I did not read a whole thread.",
            "No he leído un hilo entero.",
            "I cannot read attachments.",
            "No puedo leer los adjuntos.",
            "There were more mails than I saw.",
            "Había más correos de los que he visto.",
            "A mail I opened has no text I can read.",
            "Gmail held back mails I did not see.",
            "Gmail ha retenido correos que no he visto.",
        ] {
            assert_eq!(lines(&card(Some(one), 0)), 1.0, "{one}");
        }

        // A to-do has no page, and opens Home, where the list is.
        let todo = |source: &str| {
            UsedView::from(&Used {
                source: source.into(),
                page: None,
                ..lunch.clone()
            })
        };
        assert!(todo("#todos").opens && !todo("google:personal").opens);

        let json = serde_json::to_string(&whole).unwrap();
        assert!(!json.contains("https://"), "{json}");
        let super::Card::Answer(view) = whole else {
            panic!()
        };
        assert!(view.used[0].opens);
        assert_eq!((view.turn, view.added.len()), (9, 2));
        assert_eq!(view.text, "On Tuesday.");
        assert_eq!(view.used[0].when, "Fri 20 Nov, 22:00 – Sat 21 Nov, 06:00");
        assert_eq!(view.used[0].starts, "Fri 20 Nov, 22:00");
    }

    /// Spec 391, AC-13 (R-29): an answer of one line offers "Open in Chat ⌘O" as a long one
    /// does, and so does a failed one (it takes ⌘O too; review of PR 398): the page shows it on
    /// every answer, with no length test (⌘O beside it while the card holds its keys, like every
    /// other button; on the agent's card a note takes its place, spec 922 R-13a), and the card
    /// carries the thread it opens.
    #[test]
    fn every_answer_card_offers_open_in_chat() {
        use super::{AnswerState, answer_card};
        let one_line = answer_card(42, "Capital of Peru?", AnswerState::Done("Lima.".into()));
        let json = serde_json::to_value(&one_line).unwrap();
        assert_eq!(json["kind"], "answer");
        assert_eq!(json["thread"], 42);
        assert!(json.get("more").is_none(), "no length test left: {json}");
        let page = include_str!("../../web/src/pill/Card.svelte");
        assert!(!page.contains("More in Chat"));
        assert!(!page.contains("card.more"));
        let button = r#"<button class="more" onclick={() => commands.answerOpen()}>Open in Chat{#if held && !(card.by_agent && card.note)}<kbd>⌘O</kbd>{/if}</button>"#;
        let answer = page
            .split("{#if card?.kind === 'answer'}")
            .nth(1)
            .and_then(|rest| rest.split("{:else if card?.kind === 'command'}").next())
            .unwrap();
        let (failed, shown) = answer.split_once("{:else}").unwrap();
        for branch in [failed, shown] {
            let above_keys = branch.split("<div class=\"keys\">").next().unwrap();
            assert_eq!(above_keys.matches(button).count(), 1, "{branch}");
        }
        assert_eq!(page.matches(button).count(), 2, "only on answers");
    }

    /// Spec 391, AC-13 (R-29): ⌘O on a one-line answer opens Chat, through the keys the answer
    /// card already held (no new key is taken).
    #[cfg(target_os = "macos")]
    #[test]
    fn command_o_opens_chat_from_a_one_line_answer() {
        use super::{AnswerState, CardAnswer, answer_card};
        use hyperme_platform::card_keys::CardKey;
        let one_line = answer_card(42, "Capital of Peru?", AnswerState::Done("Lima.".into()));
        assert_eq!(
            one_line.answer(CardKey::CmdO, 0),
            Some(CardAnswer::OpenChat)
        );
        assert_eq!(
            one_line.keys(0),
            [
                CardKey::Return,
                CardKey::CmdReturn,
                CardKey::CmdO,
                CardKey::CmdR,
                CardKey::Escape
            ]
        );
    }

    /// Spec 922 AC-24 (R-33): the keys of the agent's card before its answer, and with it. Chat's has all
    /// of them from the start.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_agents_cards_keys_before_and_after_its_answer() {
        use super::{AnswerState, answer_card, answer_keys_change, by_agent};
        use hyperme_platform::card_keys::CardKey;
        let card = |state| answer_card(7, "Remind me of the check-up", state);
        let takes = |card: &super::Card| {
            [CardKey::Return, CardKey::CmdReturn].map(|key| card.keys(0).contains(&key))
        };
        let working = [
            AnswerState::Thinking,
            AnswerState::Working("Looking at your calendar".into()),
        ];
        let done = by_agent(card(AnswerState::Done("On Tuesday.".into())));
        for state in working {
            let chats = card(state);
            assert_eq!(takes(&chats), [true, true]);
            let agents = by_agent(chats);
            assert_eq!(takes(&agents), [false, false]);
            assert!(agents.keys(0).contains(&CardKey::Escape));
            assert!(answer_keys_change(Some(&agents), &done));
            assert!(!answer_keys_change(Some(&agents), &agents));
        }
        assert_eq!(takes(&done), [true, true]);
        assert!(!answer_keys_change(None, &done));
        let failed = by_agent(card(AnswerState::Failed("No connection".into())));
        assert_eq!(takes(&failed), [false, true]);
        let streams = card(AnswerState::Streaming("On".into()));
        let whole = card(AnswerState::Done("On Tuesday.".into()));
        assert!(!answer_keys_change(Some(&streams), &whole));
    }

    /// R-36, AC-16: an alert card has one size, and serialises with its kind for the page.
    /// Spec 151, R-4, R-10, R-16, R-21, R-22, R-24, R-26: the edit's states in the pill.
    #[test]
    fn voice_edit_states_have_their_words() {
        use hyperme_core::dictation::Status;
        let view = |s: Status| match super::change_for(&s) {
            super::Change::Show(v) => v,
            other => panic!("{other:?}"),
        };
        assert_eq!(view(Status::Editing).label, "Editing…");
        let replaced = view(Status::Replaced { via: None });
        assert_eq!(
            (replaced.kind, replaced.label.as_str()),
            ("done", "Replaced · ⌘Z to undo")
        );
        assert_eq!(
            view(Status::Replaced {
                via: Some("OpenAI".to_owned())
            })
            .label,
            "Replaced · via OpenAI · ⌘Z to undo"
        );
        assert_eq!(view(Status::SelectTextFirst).label, "Select text first");
        assert_eq!(view(Status::NotAnEdit).label, "Not an edit");
        assert_eq!(view(Status::Question).label, "Question");
        assert_eq!(view(Status::Answered).label, "Answered");
        assert_eq!(view(Status::Action).label, "Action");
        assert_eq!(
            view(Status::SelectionTooLong { limit: 2000 }).label,
            "Selection too long to edit (limit 2,000 words)"
        );
        let late = view(Status::Failed {
            message: "Edit took too long".to_owned(),
            retry: true,
        });
        assert_eq!(
            (late.label.as_str(), late.retry),
            ("Edit took too long · Retry", true)
        );
        // AC-13 (review of PR 324): the provider is named; an empty answer says so.
        let label = |message: &str| {
            view(Status::Failed {
                message: message.to_owned(),
                retry: true,
            })
            .label
        };
        assert_eq!(
            label("Edit: groq: the key was rejected. Check it in Settings"),
            "Groq key rejected · Retry"
        );
        assert_eq!(
            label("Edit: the model gave no text"),
            "No text from the model · Retry"
        );
        assert_eq!(
            label("Edit: openai: could not reach the cleanup host: timed out"),
            "Openai unreachable · Retry"
        );
        assert_eq!(
            label("Edit: groq: HTTP 500: down"),
            "Groq edit failed · Retry"
        );
        // A dictation's messages keep their words.
        assert_eq!(
            label("Speech: x: the key was rejected"),
            "Key rejected · Retry"
        );
        // R-18: the card comes from the runtime once the edit ends.
        assert_eq!(
            super::change_for(&Status::Edited {
                text: "x".to_owned()
            }),
            super::Change::Keep
        );
    }

    /// Spec 151, R-18, R-19: the card holds the edited text and copies it.
    /// Spec 151 (review of PR 324): the card grows with the edit's text, to six lines.
    #[test]
    fn the_edited_card_grows_to_six_lines() {
        let height = |text: &str| super::edited_card(text).size().1;
        assert_eq!(super::text_lines("Short."), 1);
        assert_eq!(super::text_lines("one\ntwo\nthree"), 3);
        assert_eq!(super::text_lines(&"word ".repeat(200)), super::EDIT_LINES);
        assert!(height("a\nb\nc") > height("a"));
        assert_eq!(height(&"x\n".repeat(20)), height(&"y\n".repeat(6)));
    }

    /// Spec 922 AC-25: the card of a change the agent prepared is as tall as its lines wrapped, so that
    /// all of a long title is in it; any other command's card has a line for each, as it was.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_agents_card_is_as_tall_as_its_lines() {
        use super::{CARD_LINE, Card};
        let height = |whole, lines: &[&str]| {
            let (_, card) = crate::voice_commands::put_off_card(Err("Why".to_owned()));
            let lines = lines.iter().map(|line| (*line).to_owned()).collect();
            Card::Command(super::CommandView {
                whole,
                lines,
                ..card
            })
            .size()
            .1
        };
        let title = "W".repeat(120);
        let day = "When: Mon 11 Jan";
        assert_eq!(height(true, &[day]), height(false, &[day]));
        let more = height(true, &[&title, day]) - height(true, &[day]);
        assert_eq!(more, 4.0 * CARD_LINE);
        let cut = height(false, &[&title, day]) - height(false, &[day]);
        assert_eq!(cut, CARD_LINE);
    }

    /// A command's card holds its title, its lines and its keys, between its two paddings.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_commands_card_holds_its_title_lines_and_keys() {
        use super::{CARD_KEYS, CARD_LINE, CARD_PAD, CARD_TITLE, CARD_WIDTH, Card};
        let lines = vec!["Call the dentist".to_owned(), "When: Mon 11 Jan".to_owned()];
        let card = Card::Command(crate::voice_commands::done_card("Added", lines));
        let height = 2.0 * CARD_PAD + CARD_TITLE + 2.0 * CARD_LINE + CARD_KEYS;
        assert_eq!(card.size(), (CARD_WIDTH, height));
    }

    /// Spec 27 slice 6, AC-7b, AC-11, AC-8b: each command step takes its keys, and each key
    /// leads to its action: ⌘Z undoes, ↵ saves, creates or pastes, ⌘↵ pastes a best guess, 1 to
    /// 3 pick, Esc closes. A digit past the choices does nothing.
    #[cfg(target_os = "macos")]
    #[test]
    fn command_cards_take_their_keys() {
        use super::{Card, CardAnswer, CommandStep, CommandView};
        use hyperme_platform::card_keys::CardKey;
        let card = |step, options: &[&str], second: Option<&str>| {
            Card::Command(CommandView {
                serial: 1,
                step,
                title: "Added".into(),
                lines: vec!["Call the dentist".into()],
                options: options.iter().map(|o| (*o).to_owned()).collect(),
                main: Some("Undo".into()),
                second: second.map(str::to_owned),
                third: None,
                attention: None,
                similar: Vec::new(),
                note: None,
                draft: None,
                ask: None,
                sheet_frame: false,
                working: None,
                tone: crate::pill::Tone::Plain,
                keys_until: None,
                whole: false,
                chosen: None,
                more: None,
                write: None,
                by_hand: false,
            })
        };
        let done = card(CommandStep::Done, &[], None);
        assert_eq!(done.keys(0), [CardKey::CmdZ, CardKey::Escape]);
        assert_eq!(done.answer(CardKey::CmdZ, 0), Some(CardAnswer::CommandMain));
        assert_eq!(done.answer(CardKey::Return, 0), None);
        assert_eq!(done.answer(CardKey::Escape, 0), Some(CardAnswer::Dismiss));

        let undone = card(CommandStep::Undone, &[], None);
        assert_eq!(
            undone.answer(CardKey::Return, 0),
            Some(CardAnswer::CommandMain)
        );

        let guess = card(CommandStep::Confirm, &[], Some("Paste as text"));
        assert_eq!(
            guess.keys(0),
            [CardKey::Return, CardKey::CmdReturn, CardKey::Escape]
        );
        assert_eq!(
            guess.answer(CardKey::CmdReturn, 0),
            Some(CardAnswer::CommandSecond)
        );
        let ticket = card(CommandStep::Confirm, &[], None);
        assert_eq!(ticket.keys(0), [CardKey::Return, CardKey::Escape]);
        assert_eq!(ticket.answer(CardKey::CmdReturn, 0), None);
        assert_eq!(ticket.answer(CardKey::ShiftReturn, 0), None);

        // #1567: Include the selected text has its own key and row.
        let (_, height) = ticket.size();
        let Card::Command(mut view) = ticket else {
            unreachable!()
        };
        view.third = Some("Include the selected text".into());
        let offers = Card::Command(view);
        assert_eq!(
            offers.keys(0),
            [CardKey::Return, CardKey::ShiftReturn, CardKey::Escape]
        );
        assert_eq!(
            offers.answer(CardKey::ShiftReturn, 0),
            Some(CardAnswer::CommandThird)
        );
        assert_eq!(offers.size().1, height + super::CARD_LINE);

        // An answer that leads to no card closes its own, never what took its place.
        assert!(super::command_card_left(Some(&offers), None));
        assert!(!super::command_card_left(Some(&offers), Some(2)));
        assert!(!super::command_card_left(None, None));
        let edited = super::edited_card("words");
        assert!(!super::command_card_left(Some(&edited), None));

        let choose = card(
            CommandStep::Choose,
            &["Write the report", "Send the report"],
            None,
        );
        assert_eq!(
            choose.keys(0),
            [CardKey::Digit(1), CardKey::Digit(2), CardKey::Escape]
        );
        assert_eq!(
            choose.answer(CardKey::Digit(2), 0),
            Some(CardAnswer::Pick(2))
        );
        assert_eq!(choose.answer(CardKey::Digit(3), 0), None);

        let notice = card(CommandStep::Notice, &[], None);
        assert_eq!(notice.keys(0), [CardKey::Escape]);
        // With no History entry keeping the words, a choice card and a notice take ⌘↵ for Paste
        // as text (review of PR 355).
        let unkept = card(
            CommandStep::Choose,
            &["Write the report"],
            Some("Paste as text"),
        );
        assert_eq!(
            unkept.keys(0),
            [CardKey::Digit(1), CardKey::CmdReturn, CardKey::Escape]
        );
        assert_eq!(
            unkept.answer(CardKey::CmdReturn, 0),
            Some(CardAnswer::CommandSecond)
        );
        let unkept = card(CommandStep::Notice, &[], Some("Paste as text"));
        assert_eq!(unkept.keys(0), [CardKey::CmdReturn, CardKey::Escape]);
        // A choice card is taller by a row per choice.
        assert!(choose.size().1 > done.size().1);
    }

    #[test]
    fn the_edited_card_copies_the_text() {
        let super::Card::Alert(card) = super::edited_card("  Short.\n") else {
            panic!("an alert");
        };
        assert_eq!(card.action, "Copy");
        assert_eq!(card.detail, "Short.");
        assert_eq!(card.copy.as_deref(), Some("  Short.\n"));
        assert_eq!(card.link, None);
    }

    #[test]
    fn an_alert_card_is_tagged_and_sized() {
        use super::{AlertView, Card};
        let alert = Card::Alert(AlertView {
            title: "Job failed".into(),
            detail: "Couldn't reach your calendar twice today".into(),
            action: "Fix".into(),
            link: Some("hyperme://settings/connectors/google:personal".into()),
            copy: None,
            later: None,
        });
        assert_eq!(
            alert.size(),
            (
                CARD_WIDTH,
                2.0 * CARD_PAD + CARD_TITLE + CARD_LINE + CARD_KEYS
            )
        );
        let json = serde_json::to_value(&alert).unwrap();
        assert_eq!(json["kind"], "alert");
        assert_eq!(json["action"], "Fix");
        let morning = Card::Morning(morning_view(&card()));
        assert_eq!(serde_json::to_value(&morning).unwrap()["kind"], "morning");
        assert_eq!(morning.size(), card_size(&morning_view(&card())));
    }
}

/// AC-8 (spec 27, R-13, R-16, R-19; review of PR 355): the step a command's card acts on is
/// taken once, only by the card on screen, and never after the card has gone.
#[cfg(all(test, target_os = "macos"))]
mod command_slot_tests {
    use super::CommandSlot;

    #[test]
    fn esc_drops_a_ticket() {
        let mut slot = CommandSlot::default();
        let (serial, _) = slot.arm("ticket");
        assert!(slot.take().is_some());
        assert_eq!(slot.take_for(serial), None);
    }

    #[test]
    fn enter_takes_a_ticket_once() {
        let mut slot = CommandSlot::default();
        let (serial, _) = slot.arm("ticket");
        assert_eq!(slot.take_for(serial), Some("ticket"));
        assert_eq!(slot.take_for(serial), None);
    }

    #[test]
    fn a_stale_card_cannot_make_a_ticket() {
        let mut slot = CommandSlot::default();
        let (old, _) = slot.arm("old ticket");
        let (new, replaced) = slot.arm("done card");
        assert_eq!(
            replaced,
            Some("old ticket"),
            "the replaced step comes back to be ended"
        );
        assert_ne!(old, new);
        assert_eq!(slot.take_for(old), None);
        assert_eq!(slot.current(), Some(new));
        assert_eq!(slot.take_for(new), Some("done card"));
    }

    /// Spec 1291 AC-23 (R-41): the second click of a double click on "Which task?" comes with the
    /// next card just there, and picks no time on it.
    #[test]
    fn a_double_click_answers_one_card() {
        let mut slot = CommandSlot::default();
        assert!(!slot.just_armed(std::time::Instant::now()));
        slot.arm("when");
        let now = std::time::Instant::now();
        assert!(slot.just_armed(now));
        assert!(!slot.just_armed(now + super::DOUBLE_CLICK));
    }

    #[test]
    fn a_new_dictation_disarms_the_ticket() {
        // The runtime clears the slot on key-down (`Status::Recording`) and whenever the card
        // goes (`show`, `hide`); after that no serial takes anything.
        let mut slot = CommandSlot::default();
        let (serial, _) = slot.arm("ticket");
        assert!(slot.take().is_some());
        assert_eq!(slot.current(), None);
        assert_eq!(slot.take_for(serial), None);
        assert_eq!(slot.take_for(serial + 1), None);
    }

    /// #545: Esc read from an alert, landing after a command's card took its place, leaves the
    /// command card and its command alone; Esc from the command card drops it.
    #[test]
    fn a_stale_esc_leaves_a_newer_command_alone() {
        use hyperme_platform::card_keys::{CardSlot, Sink, macos::MacCardKeyTap};
        let sink: Sink = std::sync::Arc::new(|_| {});
        let mut cards = CardSlot::new(MacCardKeyTap);
        let mut command = CommandSlot::default();
        cards.show("alert", false);
        let alert = cards.keys().next_serial();
        // No keys declared, so no tap is made.
        cards.keys().card_shown(&[], false, false, sink.clone());
        let (serial, _) = command.arm("ticket");
        cards.show("command", false);
        assert_eq!(
            super::command_dismissed(&cards, &mut command, Some(alert)),
            None
        );
        assert_eq!(command.current(), Some(serial), "the newer command is kept");
        let shown = cards.keys().next_serial();
        cards.keys().card_shown(&[], false, false, sink);
        assert_eq!(
            super::command_dismissed(&cards, &mut command, Some(shown)),
            Some("ticket")
        );
    }
}

/// Spec 381 slice 3: the morning card's mail part as the pill draws it.
#[cfg(test)]
mod mail_card_tests {
    use super::{
        CARD_KEYS, CARD_LINE, CARD_PAD, CARD_ROW, CARD_TITLE, MAIL_ROW, card_size, day_view,
        morning_view, morning_view_in,
    };
    use hyperme_core::brief::{DayCounts, MailLine, MorningCard, Part, TaskLine};
    use hyperme_core::tasks::Group;
    use time::{Date, Month, PrimitiveDateTime, Time};

    fn day(d: u8) -> Date {
        Date::from_calendar_date(2026, Month::December, d).unwrap()
    }

    fn todo(i: usize) -> TaskLine {
        TaskLine {
            id: i as i64,
            title: format!("To-do {i}"),
            group: Group::Planned,
            due: None,
            rolled: 0,
            stale: false,
            new: false,
            mirror: None,
        }
    }

    fn mail(i: usize, d: u8) -> MailLine {
        MailLine {
            account: "google:personal".into(),
            thread: format!("t{i}"),
            sender: format!("Sender {i}"),
            subject: format!("Invented subject {i}"),
            preview: format!("Invented preview {i}"),
            at: PrimitiveDateTime::new(day(d), Time::from_hms(9, 12, 0).unwrap()),
            link: Some(format!("https://mail.google.com/mail/#all/t{i}")),
        }
    }

    /// AC-4's store: two meetings are not needed here; six to-dos shown of nine, eight threads.
    fn card() -> MorningCard {
        MorningCard {
            date: day(2),
            meetings: Part::Ready(Vec::new()),
            top: (1..=6).map(todo).collect(),
            more: 3,
            waiting_on: 3,
            proposals: 1,
            mail_to_answer: Part::Ready(8),
            yesterday: Some(DayCounts {
                captured: 5,
                done: 4,
                moved: 0,
                dropped: 0,
            }),
            stale: Vec::new(),
            mail: Some(Part::Ready((0..8).map(|i| mail(i, 2)).collect())),
            mail_off: false,
        }
    }

    /// AC-4, AC-2, R-4, R-7: six to-dos then "3 more", five mail items then "3 more", each with
    /// sender, subject, preview and time, and spec 92's other lines as one foot line.
    #[test]
    fn the_three_part_card_lists_six_to_dos_and_five_mails() {
        let view = morning_view(&card());
        assert_eq!(view.tasks.len(), 6);
        assert_eq!(view.todos_more.as_deref(), Some("3 more"));
        let part = view.mail_part.as_ref().expect("a mail part");
        assert_eq!(part.title, "Mail waiting for you · 8");
        assert_eq!(part.rows.len(), 5);
        assert_eq!(part.more.as_deref(), Some("3 more"));
        assert_eq!(part.rows[0].sender, "Sender 0");
        assert_eq!(part.rows[0].subject, "Invented subject 0");
        assert_eq!(part.rows[0].preview, "Invented preview 0");
        assert_eq!(part.rows[0].time, "09:12");
        assert_eq!(
            view.footer.as_deref(),
            Some("3 waiting on blockers · 1 proposal · Yesterday: 4 done")
        );
        assert_eq!(view.mail, None, "no count line beside the mail part");
        assert_eq!(view.yesterday, None, "yesterday is in the foot line");
    }

    /// AC-4, R-7: on a short screen the card shows fewer rows and larger "n more" counts, never
    /// fewer than three to-dos and three mail items, and fits the room it was given.
    #[test]
    fn a_short_screen_drops_to_dos_first_then_mails_never_below_three() {
        let full = card_size(&morning_view(&card())).1;
        let view = morning_view_in(&card(), Some(full - 2.0 * CARD_ROW));
        assert_eq!(view.tasks.len(), 4);
        assert_eq!(view.todos_more.as_deref(), Some("5 more"));
        assert_eq!(view.mail_part.as_ref().unwrap().rows.len(), 5);
        assert!(card_size(&view).1 <= full - 2.0 * CARD_ROW);

        let tiny = morning_view_in(&card(), Some(100.0));
        assert_eq!(tiny.tasks.len(), 3);
        // Spec 1291 R-12: it is the alert of the to-dos it shows, not of the fourth, nor of one it
        // only counts.
        let key = |id| format!("task:{id}:on-time:2026-12-02T09:00");
        let waiting = [3, 4, 9].map(key).to_vec();
        assert_eq!(super::moments_shown(&card(), &tiny, waiting), [key(3)]);
        assert_eq!(tiny.todos_more.as_deref(), Some("6 more"));
        let part = tiny.mail_part.as_ref().unwrap();
        assert_eq!(part.rows.len(), 3);
        assert_eq!(part.more.as_deref(), Some("5 more"));
    }

    /// R-8: while the mail pull runs, the mail part says "Updating…"; with nothing waiting it
    /// is not shown.
    #[test]
    fn the_mail_part_updates_and_hides_when_empty() {
        let mut c = card();
        c.mail = Some(Part::Pending);
        let part = morning_view(&c).mail_part.unwrap();
        assert_eq!(part.title, "Mail waiting for you · Updating…");
        assert!(part.rows.is_empty());
        c.mail = Some(Part::Ready(Vec::new()));
        assert_eq!(morning_view(&c).mail_part, None);
    }

    /// R-4: a mail from an earlier day shows its date, not a time.
    #[test]
    fn an_older_mail_shows_its_date() {
        let mut c = card();
        c.mail = Some(Part::Ready(vec![mail(0, 1)]));
        assert_eq!(morning_view(&c).mail_part.unwrap().rows[0].time, "1 Dec");
    }

    /// The panel fits the card: the mail part's title, rows and "n more" lines are counted.
    #[test]
    fn the_panel_fits_the_mail_part() {
        let view = morning_view(&card());
        let lines = 1.0 /* todos more */ + 1.0 /* footer */ + 1.0 /* mail title */ + 1.0;
        assert_eq!(
            card_size(&view).1,
            2.0 * CARD_PAD
                + CARD_TITLE
                + lines * CARD_LINE
                + 6.0 * CARD_ROW
                + 5.0 * MAIL_ROW
                + CARD_KEYS
        );
    }

    /// AC-16 (morning-card half), R-31a: the day answer kept in Chat holds the mail count and
    /// no sender, subject or preview line.
    #[test]
    fn the_day_answer_in_chat_keeps_the_mail_count_only() {
        let text = day_view(&card()).text();
        assert!(text.contains("Mail waiting for you · 8"), "{text}");
        assert!(!text.contains("Sender"), "{text}");
        assert!(!text.contains("Invented"), "{text}");
    }

    /// AC-1, R-1: with no mail part in the model the view has none of the new fields, so the
    /// page draws 0.2's card.
    #[test]
    fn without_a_mail_part_the_view_is_0_2s() {
        let mut c = card();
        c.mail = None;
        c.top.truncate(5);
        let view = morning_view(&c);
        assert_eq!(view.mail_part, None);
        assert_eq!(view.todos_more, None);
        assert_eq!(view.yesterday.as_deref(), Some("Yesterday: 4 done"));
        assert_eq!(view.mail.as_deref(), Some("8 mails to answer"));
        assert_eq!(
            view.footer.as_deref(),
            Some("3 waiting on blockers · 3 more in Today")
        );
    }
}

/// Spec 381 AC-3, R-5: Reply on the morning card opens that row's thread in Gmail and nothing
/// else: no model, no MCP tool, only the opener.
#[cfg(test)]
mod mail_reply_tests {
    use super::{Card, CardView, MailPartView, MailRowView, open_mail_reply};

    fn card(link: &str) -> Card {
        Card::Morning(CardView {
            title: "Good morning · Wednesday 2".into(),
            yesterday: None,
            meetings: None,
            tasks: Vec::new(),
            footer: None,
            mail: None,
            stale: None,
            todos_more: None,
            mail_part: Some(MailPartView {
                title: "Mail waiting for you · 1".into(),
                rows: vec![MailRowView {
                    thread: "18c2f0".into(),
                    account: "google:personal".into(),
                    sender: "Sender".into(),
                    subject: "Invented".into(),
                    preview: "Invented preview".into(),
                    time: "09:12".into(),
                    link: Some(link.into()),
                }],
                more: None,
            }),
        })
    }

    #[test]
    fn reply_opens_the_rows_thread_and_only_that() {
        let link = "https://mail.google.com/mail/#all/18c2f0";
        let mut opened = Vec::new();
        open_mail_reply(Some(&card(link)), "18c2f0", |l| {
            opened.push(l.to_owned());
            Ok(())
        })
        .unwrap();
        assert_eq!(opened, vec![link.to_owned()]);

        // A thread not on the card (it was shown again with other rows), no card, or a link
        // that is not Gmail's opens nothing.
        let mut opened = Vec::new();
        let mut open = |l: &str| {
            opened.push(l.to_owned());
            Ok(())
        };
        assert!(open_mail_reply(Some(&card(link)), "other", &mut open).is_err());
        assert!(open_mail_reply(None, "18c2f0", &mut open).is_err());
        assert!(
            open_mail_reply(Some(&card("https://evil.example/x")), "18c2f0", &mut open).is_err()
        );
        assert!(opened.is_empty());
    }
}

/// Spec 381 slice 4: the draft's card as the pill holds it.
#[cfg(all(test, target_os = "macos"))]
mod draft_card_tests {
    use super::*;
    use hyperme_platform::card_keys::CardKey;

    fn card(ready: bool, text: &str) -> Card {
        Card::Command(CommandView {
            serial: 4,
            step: CommandStep::Confirm,
            title: "Reply to Alex Rivera".into(),
            lines: vec![],
            options: vec![],
            main: Some("Save draft".into()),
            second: None,
            third: None,
            attention: None,
            similar: Vec::new(),
            note: None,
            draft: Some(Box::new(DraftView {
                account: "Google · personal".into(),
                to: if ready {
                    "alex@example.test".into()
                } else {
                    String::new()
                },
                guesses: vec![],
                subject: "Re: Invoice 1042".into(),
                text: text.into(),
                blanks: vec![],
                marks: vec![DraftMark {
                    text: "https://x.test".into(),
                    words: "not from you or the mail".into(),
                }],
                warnings: vec![],
                notes: vec![],
                ready,
                more: false,
                editing: false,
                form: None,
                typed: false,
                restored: false,
            })),
            ask: None,
            sheet_frame: true,
            working: None,
            tone: crate::pill::Tone::Plain,
            keys_until: None,
            whole: false,
            chosen: None,
            more: None,
            write: None,
            by_hand: false,
        })
    }

    /// Issue 561, AC-18 (Q-3; second review of PR 568): a draft whose Edit form is open is parked
    /// with the form as typed beside the fields ↵ sends, which stay as they were, so Esc on the
    /// form it comes back in shows what ↵ sends; a card that is not the current command's and
    /// another card's typing are not parked or used.
    #[test]
    fn an_edited_draft_is_parked_with_its_typed_text() {
        let mut editing = card(true, "Hi Alex,");
        if let Card::Command(view) = &mut editing {
            draft_edit(view);
        }
        let typed = DraftBuffer {
            serial: 4,
            to: "sam@example.test".into(),
            subject: "Re: Invoice 1042".into(),
            text: "Hi Sam,\nThursday works.".into(),
        };
        let mut parked = parked_draft(Some(&editing), Some(4), Some(&typed)).expect("parked");
        let draft = parked.draft.as_ref().expect("draft");
        assert!(draft.editing);
        assert_eq!(draft.text, "Hi Alex,");
        let form = draft.form.as_ref().expect("form");
        assert_eq!(form.to, "sam@example.test");
        assert_eq!(form.text, "Hi Sam,\nThursday works.");
        draft_edit_cancel(&mut parked);
        let shown = parked.draft.expect("draft");
        assert_eq!((shown.text.as_str(), shown.form), ("Hi Alex,", None));
        // Another card's typing is not this draft's: the form starts from the fields.
        let other = DraftBuffer {
            serial: 9,
            ..typed.clone()
        };
        let kept = parked_draft(Some(&editing), Some(4), Some(&other)).expect("parked");
        assert_eq!(
            kept.draft.expect("draft").form.expect("form").text,
            "Hi Alex,"
        );
        assert_eq!(parked_draft(Some(&editing), Some(5), None), None);
        assert_eq!(parked_draft(None, Some(4), None), None);
    }

    /// AC-6, AC-9, R-17, R-18: ↵ saves only with someone in To; ⌘K is held on a draft's card
    /// and opens its actions; Esc always closes.
    #[test]
    fn keys_follow_to_and_k_opens_more() {
        let ready = card(true, "Hi Alex,\nYes.");
        assert_eq!(
            ready.keys(0),
            [CardKey::Return, CardKey::CmdK, CardKey::Escape]
        );
        assert_eq!(
            ready.answer(CardKey::Return, 0),
            Some(CardAnswer::CommandMain)
        );
        assert_eq!(
            ready.answer(CardKey::CmdK, 0),
            Some(CardAnswer::CommandMore)
        );
        let empty = card(false, "Hi,");
        assert_eq!(empty.keys(0), [CardKey::CmdK, CardKey::Escape]);
        assert_eq!(empty.answer(CardKey::Return, 0), None);
        assert_eq!(empty.answer(CardKey::Escape, 0), Some(CardAnswer::Dismiss));
    }

    /// Spec 507 AC-26, AC-34, AC-75 (R-24, R-27a): of the keys HyperMe takes from the app in front, a
    /// question card has Esc alone, which answers the question and never stops the run, and none once
    /// the card itself has the keyboard. Its panel may take the keyboard.
    #[test]
    fn enter_never_allows_a_call() {
        let asks = |held| {
            Card::Command(CommandView {
                working: Some(Working::Deep),
                ask: Some(Box::new(AskView {
                    id: 9,
                    held,
                    question: None,
                    call: None,
                    servers: None,
                })),
                ..crate::mail_draft::notice("The agent asks", vec![], None)
            })
        };
        let card = asks(false);
        assert_eq!(card.keys(0), [CardKey::Escape]);
        assert_eq!(card.answer(CardKey::Escape, 0), Some(CardAnswer::AskEsc(9)));
        for key in [
            CardKey::Return,
            CardKey::CmdReturn,
            CardKey::CmdK,
            CardKey::Digit(1),
        ] {
            assert_eq!(card.answer(key, 0), None);
        }
        assert!(asks(true).keys(0).is_empty());
        assert_eq!(asks(true).answer(CardKey::Escape, 0), None);
        assert!(!card.lingers() && card.sheet_frame());
        assert!(focus_after(Some(&view("card")), Some(&card)));
        assert!(!focus_after(Some(&view("recording")), Some(&card)));
        // Any other view in its place takes the keyboard from it.
        assert_eq!(KeyHolder::AskCard.after_view_change(), KeyHolder::Nobody);
        assert_eq!(
            KeyHolder::from_u8(KeyHolder::AskCard as u8),
            KeyHolder::AskCard
        );
    }

    /// R-18 as amended (owner, 4 December 2026), R-23: the Edit form holds no card key, so the
    /// tap lets go and the form types in the page; the pill may take focus only while a form
    /// is open, and never otherwise.
    #[test]
    fn the_edit_form_takes_no_card_keys_and_focus_is_off_by_default() {
        let Card::Command(mut view) = card(true, "Hi") else {
            unreachable!()
        };
        draft_edit(&mut view);
        let editing = Card::Command(view);
        assert!(editing.keys(0).is_empty());
        assert_eq!(editing.answer(CardKey::Return, 0), None);
        assert_eq!(editing.answer(CardKey::Escape, 0), None);
    }

    fn view(kind: &'static str) -> View {
        View {
            kind,
            label: String::new(),
            hide_after_ms: None,
            retry: false,
            undo: None,
        }
    }

    /// Security review of PR 470: the pill may take focus only with an open Edit form on screen.
    /// A dictation's pill (Recording), another kind of card, the card closed (Esc), and the form
    /// closed by ⌘↵ or Esc (the card rebuilt, not editing) all say no; and every view change
    /// ends the form's leave (`runtime::set_view`), so it is never left on.
    #[test]
    fn focus_only_with_an_open_edit_form() {
        let Card::Command(mut form) = card(true, "Hi") else {
            unreachable!()
        };
        let closed = Card::Command(form.clone());
        draft_edit(&mut form);
        let form = Card::Command(form);
        let card_view = view("card");
        assert!(focus_after(Some(&card_view), Some(&form)));
        assert!(!focus_after(Some(&view("recording")), Some(&form)));
        assert!(!focus_after(None, Some(&form)));
        assert!(!focus_after(Some(&card_view), Some(&closed)));
        let morning = Card::Alert(AlertView {
            title: "x".into(),
            detail: "y".into(),
            action: "Open".into(),
            link: None,
            copy: None,
            later: None,
        });
        assert!(!focus_after(Some(&card_view), Some(&morning)));
        assert!(!focus_after(Some(&card_view), None));
        // A dictation starting is a view change: it shows the recording pill.
        assert!(matches!(
            change_for(&Status::Recording),
            Change::Show(View {
                kind: "recording",
                ..
            })
        ));
        // Each view change ends the Edit form's leave.
        assert_eq!(KeyHolder::EditForm.after_view_change(), KeyHolder::Nobody);
    }

    /// PR 461 and PR 470 share the panel's one key flag (coordinator, 4 December 2026): a view
    /// change that keeps the quick sheet up never takes the ask box's cursor, and each holder
    /// lets go only of its own leave.
    #[test]
    fn the_ask_box_keeps_the_cursor_through_view_changes_and_holders_release_only_their_own() {
        assert_eq!(KeyHolder::AskBox.after_view_change(), KeyHolder::AskBox);
        assert_eq!(KeyHolder::Nobody.after_view_change(), KeyHolder::Nobody);
        assert_eq!(
            KeyHolder::AskBox.released(KeyHolder::EditForm),
            KeyHolder::AskBox
        );
        assert_eq!(
            KeyHolder::EditForm.released(KeyHolder::AskBox),
            KeyHolder::EditForm
        );
        assert_eq!(
            KeyHolder::AskBox.released(KeyHolder::AskBox),
            KeyHolder::Nobody
        );
        for holder in [KeyHolder::Nobody, KeyHolder::AskBox, KeyHolder::EditForm] {
            assert_eq!(KeyHolder::from_u8(holder as u8), holder);
        }
    }

    fn view_of(card: Card) -> CommandView {
        match card {
            Card::Command(view) => view,
            _ => unreachable!(),
        }
    }

    fn area() -> hyperme_core::geometry::Rect {
        hyperme_core::geometry::Rect {
            x: 0.0,
            y: 25.0,
            width: 1512.0,
            height: 913.0,
        }
    }

    fn ticket() -> Card {
        let mut view = view_of(card(true, "Hi"));
        view.draft = None;
        view.sheet_frame = false;
        view.title = "New issue in GitHub · demo/app".into();
        Card::Command(view)
    }

    /// A key of the card on screen answers that card's command only: with a newer one armed, its card
    /// not drawn yet, it takes nothing and the newer one stays to be read.
    #[test]
    fn a_key_never_answers_a_command_whose_card_is_not_shown() {
        let mut slot = CommandSlot::default();
        let mut view = view_of(ticket());
        view.serial = slot.arm("shown").0;
        let on_screen = Card::Command(view);
        let (newer, _) = slot.arm("not drawn yet");
        let serial = super::command_serial(&on_screen).unwrap();
        assert_eq!(slot.take_for(serial), None);
        assert_eq!(slot.current(), Some(newer));
    }

    /// Spec 577 AC-13 (R-13a, R-15c): Close on a Draft's state acts only while that state's card
    /// is on the panel: under a ticket card that took its place, another serial or an empty
    /// panel, it does nothing.
    #[test]
    fn ac13_577_close_acts_only_on_its_own_state() {
        let writing = Card::Command(crate::mail_draft::writing());
        let Card::Command(view) = &writing else {
            unreachable!()
        };
        let serial = view.serial;
        assert!(shows_command(Some(&writing), serial));
        assert!(!shows_command(Some(&writing), serial + 1));
        let mut ticket = view_of(ticket());
        ticket.serial = serial + 1;
        assert!(!shows_command(Some(&Card::Command(ticket)), serial));
        assert!(!shows_command(None, serial));
    }

    /// Spec 577 AC-1 (R-1, R-1a, R-4, R-19): a Draft at every state, "Writing…" and "Saving…"
    /// included, takes the quick sheet's frame beside Hyper, with Hyper shown or not; a ticket
    /// card keeps its own size where a card goes today.
    #[test]
    fn ac1_577_a_draft_takes_the_sheet_frame_and_a_ticket_stays_a_card() {
        use hyperme_core::geometry::Place;
        let place = Place::bottom_centre(area());
        let sheet = crate::sheet_panel::frame(place, area());
        for state in [
            card(true, "Hi"),
            Card::Command(crate::mail_draft::writing()),
            Card::Command(crate::mail_draft::saving()),
            Card::Command(crate::mail_draft::saved_view("google:personal", None)),
        ] {
            assert_eq!(card_frame(&state, Some(place), area()), sheet);
            assert_eq!(card_frame(&state, None, area()), sheet);
        }
        let ticket = ticket();
        let (width, height) = ticket.size();
        let beside = card_frame(&ticket, Some(place), area());
        assert_eq!((beside.width, beside.height), (CARD_WIDTH, height));
        assert_eq!(
            (beside.x, beside.y),
            crate::native_bubble::beside(
                crate::native_bubble::Spot {
                    place,
                    area: area()
                },
                (width, height)
            )
        );
        let alone = card_frame(&ticket, None, area());
        assert_eq!(
            (alone.x, alone.y),
            crate::geometry::bottom_centre(
                crate::geometry::Rect {
                    x: 0.0,
                    y: 25.0,
                    width: 1512.0,
                    height: 913.0
                },
                (width, height)
            )
        );
    }

    /// Spec 577 AC-10 (R-8f): a held card rises only on an empty panel or the bead, with no Draft parked:
    /// never over the card that parked a Draft, nor over the sheet or any card on the panel.
    #[test]
    fn ac10_577_held_cards_rise_only_on_a_free_panel() {
        assert!(held_may_rise(None, false));
        assert!(held_may_rise(Some("idle"), false));
        assert!(!held_may_rise(None, true));
        assert!(!held_may_rise(Some("card"), true));
        assert!(!held_may_rise(Some("card"), false));
        assert!(!held_may_rise(Some("sheet"), false));
    }

    /// Spec 577 AC-15 (R-4, R-17): after Hyper is dragged, the Draft's frame is the sheet's
    /// frame at the new place.
    #[test]
    fn ac15_577_the_draft_follows_hyper_to_its_new_place() {
        use hyperme_core::geometry::{Edge, Place, Point};
        let draft = card(true, "Hi");
        let left = Place {
            edge: Edge::Left,
            origin: Point { x: 12.0, y: 400.0 },
        };
        let moved = card_frame(&draft, Some(left), area());
        assert_eq!(moved, crate::sheet_panel::frame(left, area()));
        assert_ne!(
            moved,
            card_frame(&draft, Some(Place::bottom_centre(area())), area())
        );
    }

    /// Spec 577 AC-7 (R-8, R-8a): a Draft in its preview is parked with no form, one in its Edit
    /// form with the form refilled; both keep `typed` and come back marked restored.
    #[test]
    fn ac7_577_a_preview_or_edited_draft_is_parked_keeping_typed() {
        let mut preview = view_of(card(true, "Hi Alex,"));
        preview.draft.as_mut().unwrap().typed = true;
        let parked = parked_draft(Some(&Card::Command(preview.clone())), Some(4), None)
            .expect("a preview is parked");
        let draft = parked.draft.as_deref().unwrap();
        assert!(!draft.editing && draft.form.is_none());
        assert!(draft.typed && draft.restored);
        draft_edit(&mut preview);
        let parked = parked_draft(Some(&Card::Command(preview)), Some(4), None).expect("parked");
        let draft = parked.draft.as_deref().unwrap();
        assert_eq!(draft.form.as_ref().expect("form").text, "Hi Alex,");
        assert!(draft.typed && draft.restored);
        // Only a Draft is parked.
        assert_eq!(parked_draft(Some(&ticket()), Some(4), None), None);
    }

    /// Spec 577 AC-11 (R-12a, R-21): what is left of a key window, read on the wall clock that
    /// `Card::keys` reads, so a Mac that slept never keeps the keys past it: none before it
    /// started or once it is over, and never more than the window when the clock went back.
    #[test]
    fn ac11_577_the_key_window_left_follows_the_wall_clock() {
        let until = std::num::NonZeroU64::new(100_000);
        assert_eq!(window_left(None, 50_000), None);
        assert_eq!(window_left(until, 100_000), None);
        assert_eq!(window_left(until, 160_000), None);
        assert_eq!(window_left(until, 99_000), Some(1_000));
        assert_eq!(window_left(until, 1_000), Some(KEY_WINDOW_MS));
    }

    /// Spec 577 AC-17 (R-20): a Draft parked with what was typed keeps the words in memory only:
    /// its `Debug`, which any log or trace line would print, holds none of them.
    #[test]
    fn ac17_577_a_parked_draft_prints_none_of_its_words() {
        let mut editing = view_of(card(true, "Hi Alex, marrowlight works."));
        draft_edit(&mut editing);
        let typed = DraftBuffer {
            serial: 4,
            to: "quillfeather@example.test".into(),
            subject: "Re: saffronwick".into(),
            text: "marrowlight, Thursday".into(),
        };
        let parked =
            parked_draft(Some(&Card::Command(editing)), Some(4), Some(&typed)).expect("parked");
        assert_eq!(
            parked.draft.as_ref().unwrap().form.as_ref().unwrap().text,
            typed.text
        );
        let printed = format!("{parked:?}");
        for marker in ["marrowlight", "quillfeather", "saffronwick"] {
            assert!(!printed.contains(marker), "{printed}");
        }
    }

    /// Spec 577 AC-7 (R-8a, R-5a): a Draft armed to come back but not yet on screen, whose step
    /// a new command card replaces in that gap, is parked again from its restore, never dropped;
    /// a restore of another serial, or none, parks nothing, and a Draft on screen parks as ever.
    #[test]
    fn ac7_577_a_draft_replaced_while_it_comes_back_is_parked_again() {
        let back = view_of(card(true, "Hi Alex,"));
        let restoring = Some((4, back.clone()));
        assert_eq!(
            replaced_draft(Some(&ticket()), Some(4), None, restoring.clone()),
            Some(back.clone())
        );
        assert_eq!(
            replaced_draft(Some(&ticket()), Some(5), None, restoring),
            None
        );
        assert_eq!(replaced_draft(Some(&ticket()), Some(4), None, None), None);
        let on_screen = replaced_draft(Some(&Card::Command(back)), Some(4), None, None);
        assert!(on_screen.is_some_and(|view| view.draft.unwrap().restored));
    }

    /// Spec 1293 AC-4 (R-3): "Transcribe?" beside a dictation or right after one holds no key, so no
    /// ↵ is a yes; when it holds them ↵ is the yes to that card alone. Only the recorder closes it.
    #[test]
    fn ac4_1293_transcribe_holds_its_keys_only_when_it_may() {
        use hyperme_platform::card_keys::CardKey;
        let card = |keys| {
            Card::Meeting(super::MeetingView {
                serial: 3,
                title: "Transcribe?".into(),
                language: "Language: Spanish".into(),
                other_language: "Change to English".into(),
                who_reads: "No service gets the text unless you press Make notes.".into(),
                never: None,
                keys,
            })
        };
        assert!(card(false).keys(0).is_empty());
        assert_eq!(card(false).answer(CardKey::Return, 0), None);
        let answer = |key| card(true).answer(key, 0);
        assert_eq!(
            answer(CardKey::Return),
            Some(super::CardAnswer::Transcribe(3))
        );
        assert_eq!(
            answer(CardKey::CmdK),
            Some(super::CardAnswer::MeetingLanguage(3))
        );
        assert_eq!(answer(CardKey::Escape), Some(super::CardAnswer::Dismiss));
        assert!(!card(true).lingers());
        assert!(super::shows_meeting(Some(&card(true)), 3));
        assert!(!super::shows_meeting(Some(&card(true)), 4));
    }

    /// Spec 1293 AC-28 (R-46): the card of a call has its 20 seconds. One that rises on its own (the
    /// morning card, a connector that needs an OK) waits behind it: in its place it would be a no
    /// that nobody gave, for the whole call.
    #[test]
    fn ac28_1293_nothing_that_rises_takes_the_place_of_a_calls_card() {
        let card = Card::Meeting(super::MeetingView {
            serial: 3,
            title: "In a call in Brave. Transcribe?".into(),
            language: "Language: Spanish".into(),
            other_language: "Change to English".into(),
            who_reads: "No service gets the text unless you press Make notes.".into(),
            never: Some("Don't ask in Brave".into()),
            keys: false,
        });
        assert!(holds_rising(Some("card"), Some(&card), false));
    }

    /// Spec 1293 AC-28 (R-47): the card of a call takes the place of an alert to join, and of no
    /// other: a to-do in it would go unseen.
    #[test]
    fn ac28_1293_a_call_takes_the_place_of_a_join_alone() {
        let join = super::AlertUp {
            keys: vec!["meeting".into()],
            joins: Some(vec!["meeting".into()]),
            ..Default::default()
        };
        assert!(super::call_card_may_take(&join));
        for other in [
            super::AlertUp {
                joins: None,
                ..join.clone()
            },
            super::AlertUp {
                todos: vec![7],
                ..join.clone()
            },
            super::AlertUp {
                choosing: Some(std::time::Instant::now()),
                ..join.clone()
            },
        ] {
            assert!(!super::call_card_may_take(&other), "{other:?}");
        }
    }

    /// Spec 577 AC-9 (R-8e): a card he called parks a Draft quietly (an edit's text, a question's
    /// answer); an alert he did not call plays the moment.
    #[test]
    fn ac9_577_only_a_card_he_called_parks_quietly() {
        assert!(parks_quietly(&edited_card("Thursday works.")));
        assert!(parks_quietly(&answer_card(
            1,
            "When is it?",
            AnswerState::Thinking
        )));
        let alert = Card::Alert(AlertView {
            title: "Speech keeps failing".into(),
            detail: "Using the other provider".into(),
            action: "Fix".into(),
            link: None,
            copy: None,
            later: None,
        });
        assert!(!parks_quietly(&alert));
    }

    /// Spec 577 AC-8, AC-15, AC-16 (R-8b, R-8c, R-8d, R-9a, R-16, R-18, R-8f): a Draft whose form
    /// holds the keyboard is parked when the sheet opens, the ask box takes the cursor, the sheet
    /// closes, the Draft comes back, then ends. The holder is EditForm, Nobody, AskBox, Nobody,
    /// and Nobody after the restore until a click; what the emptied panel does next is the
    /// Draft, never the held card, and once the Draft has ended the held card, then rest.
    #[test]
    fn ac8_577_close_the_sheet_restore_the_draft_then_rise() {
        use KeyHolder::*;
        let mut holder = EditForm;
        // The sheet takes the panel: the Draft is parked, the form's leave ends.
        holder = holder.after_view_change();
        assert_eq!(holder, Nobody);
        holder = AskBox;
        // The sheet closes: the view changes and the sheet's end releases the box.
        holder = holder.after_view_change().released(AskBox);
        assert_eq!(holder, Nobody);
        let closed = |sheet_ended, parked, held| {
            panel_freed(sheet_ended, true, false, false, parked, false, false, held)
        };
        assert_eq!(
            closed(true, true, true),
            Some(Freed::Kept),
            "the Draft, not the held card"
        );
        // The Draft shows again: a view change, and nothing gives the form the keyboard.
        holder = holder.after_view_change();
        assert_eq!(holder, Nobody);
        // It ends (saved, dropped): the held card rises; with none held, rest.
        assert_eq!(closed(false, false, true), Some(Freed::Held));
        assert_eq!(closed(false, false, false), None);
        // A dictation's pill in its place (not a close) restores nothing.
        assert_eq!(
            panel_freed(false, false, false, false, true, false, false, true),
            None
        );
    }

    /// Spec 577 AC-4 (R-5a): parking into a full slot keeps the Draft already parked and hands
    /// the new one back.
    #[test]
    fn ac4_577_a_parked_draft_is_never_replaced() {
        let mut slot = None;
        assert_eq!(park_into(&mut slot, "first"), None);
        assert_eq!(park_into(&mut slot, "second"), Some("second"));
        assert_eq!(slot, Some("first"));
    }

    /// Spec 577 AC-11 (R-8c, R-10, R-11, R-12, R-12a): the keys a Draft holds, case by case.
    #[test]
    fn ac11_577_a_draft_holds_its_keys_only_in_its_first_untouched_minute() {
        use CardKey::*;
        let now = 1_000_000;
        let mut fresh = view_of(card(true, "Hi"));
        start_key_window(&mut fresh, now);
        let held = |view: &CommandView, at: u64| Card::Command(view.clone()).keys(at);
        // Preview, not typed, under 60 s: ↵ only with someone in To.
        assert_eq!(held(&fresh, now + 59_999), [Return, CmdK, Escape]);
        let mut empty = view_of(card(false, "Hi"));
        start_key_window(&mut empty, now);
        assert_eq!(held(&empty, now), [CmdK, Escape]);
        // 60 s on screen.
        assert!(held(&fresh, now + KEY_WINDOW_MS).is_empty());
        // The form open.
        let mut form = fresh.clone();
        draft_edit(&mut form);
        assert!(held(&form, now).is_empty());
        // Typed, then the form cancelled.
        form.draft.as_mut().unwrap().typed = true;
        draft_edit_cancel(&mut form);
        assert!(held(&form, now).is_empty());
        // Typed, then applied with ⌘↵: the rebuilt preview carries `typed`.
        let mut edited = fresh.clone();
        draft_edit(&mut edited);
        edited.draft.as_mut().unwrap().typed = true;
        let applied = draft_rebuilt(&edited, view_of(card(true, "Hi there")), true);
        assert!(held(&applied, now).is_empty());
        // Typed in the form (not applied): `typed` survives any rebuild.
        let rebuilt = draft_rebuilt(&edited, view_of(card(true, "Hi there")), false);
        assert!(rebuilt.draft.as_deref().unwrap().typed);
        assert!(held(&rebuilt, now).is_empty());
        // Restored after a park, untyped.
        let restored =
            parked_draft(Some(&Card::Command(fresh.clone())), Some(4), None).expect("parked");
        assert!(held(&restored, now).is_empty());
        // Restored with `typed`.
        let mut typed = fresh.clone();
        typed.draft.as_mut().unwrap().typed = true;
        let typed = parked_draft(Some(&Card::Command(typed)), Some(4), None).expect("parked");
        assert!(held(&typed, now).is_empty());
        // Restored, Edit, then ⌘↵ with no change: still none, and the window carries over.
        let mut again = restored.clone();
        draft_edit(&mut again);
        let rebuilt = draft_rebuilt(&again, view_of(card(true, "Hi")), true);
        assert!(held(&rebuilt, now).is_empty());
        assert_eq!(rebuilt.keys_until, fresh.keys_until);
        // A restore never restarts the window.
        let mut kept = restored;
        start_key_window(&mut kept, now + 30_000);
        assert_eq!(kept.keys_until, fresh.keys_until);
    }

    /// Spec 577 AC-11 (R-12a): every other draft panel state holds its keys for its first 60 s
    /// only.
    #[test]
    fn ac11_577_every_draft_panel_state_lets_go_of_its_keys_after_a_minute() {
        let now = 5_000;
        for mut view in [
            crate::mail_draft::read_first_view("google:personal"),
            crate::mail_draft::writing(),
            crate::mail_draft::saving(),
            crate::mail_draft::saved_view("google:personal", Some("https://mail.test")),
            crate::mail_draft::failed_view("No draft", "offline", true),
            crate::mail_draft::drafts_off_view("google:personal"),
        ] {
            let title = view.title.clone();
            let before = Card::Command(view.clone()).keys(now);
            assert!(!before.is_empty(), "{title}");
            start_key_window(&mut view, now);
            let card = Card::Command(view);
            assert_eq!(card.keys(now + KEY_WINDOW_MS - 1), before, "{title}");
            assert!(card.keys(now + KEY_WINDOW_MS).is_empty(), "{title}");
        }
        // A ticket card has no window.
        let mut ticket = view_of(ticket());
        start_key_window(&mut ticket, now);
        assert_eq!(ticket.keys_until, None);
    }

    /// Spec 577 AC-11 (R-8c, R-12, R-12a): a key answers only while the card holds it: after the
    /// window, or on a typed or restored Draft, ↵ and Esc do nothing, so no timer is what stops
    /// a save.
    #[test]
    fn ac11_577_a_key_the_draft_no_longer_holds_answers_nothing() {
        let now = 1_000_000;
        let mut fresh = view_of(card(true, "Hi"));
        start_key_window(&mut fresh, now);
        let answer = |view: &CommandView, key, at| Card::Command(view.clone()).answer(key, at);
        assert_eq!(
            answer(&fresh, CardKey::Return, now),
            Some(CardAnswer::CommandMain)
        );
        assert_eq!(answer(&fresh, CardKey::Return, now + KEY_WINDOW_MS), None);
        assert_eq!(answer(&fresh, CardKey::Escape, now + KEY_WINDOW_MS), None);
        let mut typed = fresh.clone();
        typed.draft.as_mut().unwrap().typed = true;
        assert_eq!(answer(&typed, CardKey::Return, now), None);
        let restored = parked_draft(Some(&Card::Command(fresh)), Some(4), None).expect("parked");
        assert_eq!(answer(&restored, CardKey::Escape, now), None);
        let mut saved = crate::mail_draft::saved_view("google:personal", Some("https://mail.test"));
        start_key_window(&mut saved, now);
        assert_eq!(answer(&saved, CardKey::Escape, now + KEY_WINDOW_MS), None);
    }

    /// Spec 577 AC-14 (R-14): a Draft's preview, its Edit form and its writing and saving states
    /// never close on a timer; its other states, and other cards, keep the linger.
    #[test]
    fn ac14_577_a_draft_never_lingers_out_but_its_other_states_do() {
        let mut form = view_of(card(true, "Hi"));
        let preview = Card::Command(form.clone());
        draft_edit(&mut form);
        for state in [
            preview,
            Card::Command(form),
            Card::Command(crate::mail_draft::writing()),
            Card::Command(crate::mail_draft::saving()),
        ] {
            assert!(!state.lingers(), "{state:?}");
        }
        for view in [
            crate::mail_draft::read_first_view("google:personal"),
            crate::mail_draft::saved_view("google:personal", None),
            crate::mail_draft::failed_view("No draft", "offline", true),
            crate::mail_draft::drafts_off_view("google:personal"),
        ] {
            assert!(Card::Command(view.clone()).lingers(), "{}", view.title);
        }
        assert!(ticket().lingers());
    }

    /// Issue 1361 AC-6 and AC-1: a done card's clock never takes another card for its own, one that
    /// rose at that moment included, and still knows its card once the command is over.
    #[test]
    fn ac6_1361_a_done_cards_clock_follows_only_its_own_card() {
        let mut view = view_of(ticket());
        view.step = CommandStep::Done;
        view.serial = 7;
        let done = Card::Command(view.clone());
        assert!(!done.lingers(), "its own time, not the linger's");
        assert_eq!(DoneCard::of(Some(&done), Some(7), 7), DoneCard::Up);
        for over in [None, Some(8)] {
            assert_eq!(DoneCard::of(Some(&done), over, 7), DoneCard::LeftBehind);
        }

        view.serial = 8;
        let next = Card::Command(view);
        let alert = Card::Alert(AlertView {
            title: "Due now".to_owned(),
            detail: "Call Ana".to_owned(),
            action: "Open Today".to_owned(),
            link: None,
            copy: None,
            later: None,
        });
        for other in [Some(&next), Some(&alert), None] {
            for current in [None, Some(7), Some(8)] {
                assert_eq!(DoneCard::of(other, current, 7), DoneCard::Gone);
            }
        }
    }

    /// Spec 577 AC-6 (R-7c, R-7d, R-7e): a Draft that finishes during a dictation, or with
    /// another card or the sheet on the panel, is parked and marked restored; over its own
    /// writing state with no dictation it shows.
    #[test]
    fn ac6_577_a_draft_finished_elsewhere_is_parked_without_keys() {
        let draft = view_of(card(true, "Hi"));
        for (busy, kind, own) in [
            (true, Some("card"), true),
            (true, None, false),
            (false, Some("card"), false),
            (false, Some("sheet"), false),
        ] {
            match on_ready(draft.clone(), busy, kind, own) {
                Ready::Park(view) => {
                    assert!(view.draft.unwrap().restored, "{busy} {kind:?} {own}")
                }
                shown => panic!("{busy} {kind:?} {own}: {shown:?}"),
            }
        }
        assert_eq!(
            on_ready(draft.clone(), false, Some("card"), true),
            Ready::Show(draft.clone())
        );
        assert_eq!(
            on_ready(draft.clone(), false, None, false),
            Ready::Show(draft)
        );
        // A failure is no Draft to park: shown as today.
        let failed = crate::mail_draft::failed_view("No draft", "offline", true);
        assert_eq!(
            on_ready(failed.clone(), true, None, false),
            Ready::Show(failed)
        );
    }

    /// Spec 577 AC-6 (R-7c, A5, W1): after the dictation, the parked Draft takes its own writing
    /// state's place, and only it; with another card on the panel nothing rises; on an empty
    /// panel the usual order holds, the Draft included.
    #[test]
    fn ac6_577_the_parked_draft_replaces_its_own_writing_state() {
        let all = |busy, kind, writing, message, parked| {
            kept_pick(busy, kind, writing, message, parked, true, true, true)
        };
        let card = Some("card");
        assert_eq!(all(false, card, true, true, true), Some(Kept::Draft));
        assert_eq!(all(true, card, true, true, true), None);
        assert_eq!(all(false, card, false, true, true), None);
        assert_eq!(all(false, Some("sheet"), false, true, true), None);
        assert_eq!(all(false, None, false, true, true), Some(Kept::Message));
        assert_eq!(all(false, None, false, false, true), Some(Kept::Draft));
        // Spec 1291 R-6: an edit's text, before a deep draft's run.
        assert_eq!(all(false, None, false, false, false), Some(Kept::Text));
        assert_eq!(
            kept_pick(false, None, false, false, false, false, false, true),
            Some(Kept::Notice)
        );
        assert_eq!(
            kept_pick(false, None, false, false, false, false, false, false),
            None
        );
        // Spec 507 AC-63 (R-45): a deep draft's running line comes back once the panel is free, after
        // a message, and never over the sheet, a card or a dictation.
        let run =
            |busy, kind, message| kept_pick(busy, kind, false, message, false, false, true, true);
        assert_eq!(run(false, None, false), Some(Kept::Run));
        assert_eq!(run(false, None, true), Some(Kept::Message));
        assert_eq!(run(false, Some("card"), false), None);
        assert_eq!(run(false, Some("sheet"), false), None);
        assert_eq!(run(true, None, false), None);
        let freed = |closed| panel_freed(false, closed, false, false, false, true, false, false);
        assert_eq!((freed(true), freed(false)), (Some(Freed::Kept), None));
    }

    /// Spec 1293: the notice that a recording stopped takes at once the place of what comes back
    /// whole, never of what would be lost or of what the user types in.
    #[test]
    fn a_stopped_recording_is_said_over_a_draft_and_a_deep_task() {
        let shows = |card: &Card, typing, parked| {
            stopped_may_show(Some(card), false, false, typing, parked, false)
        };
        let mut run = crate::mail_draft::writing();
        run.working = Some(Working::Deep);
        let run = Card::Command(run);
        let draft = card(true, "Hi");
        assert!(stopped_may_show(None, false, true, false, true, true));
        assert!(shows(&draft, false, false) && shows(&run, false, true));
        assert!(!shows(&draft, true, false) && !shows(&run, true, false));
        // Only one Draft can wait: a second would be lost.
        assert!(!shows(&draft, false, true));
        for lost in [
            crate::mail_draft::writing(),
            crate::mail_draft::saving(),
            crate::mail_draft::failed_view("No draft", "offline", true),
        ] {
            assert!(!shows(&Card::Command(lost), false, false));
        }
        let text = super::edited_card("Short.");
        assert!(stopped_may_show(
            Some(&text),
            false,
            false,
            false,
            false,
            false
        ));
        assert!(!stopped_may_show(
            Some(&text),
            false,
            false,
            false,
            false,
            true
        ));
        // One that rose on its own is held or leaves its mark; one the user asked for is not.
        let alert = Card::Alert(AlertView {
            title: "GitHub needs your OK".into(),
            detail: String::new(),
            action: "Open".into(),
            link: None,
            copy: None,
            later: None,
        });
        assert!(stopped_may_show(
            Some(&alert),
            true,
            false,
            false,
            false,
            false
        ));
        assert!(!shows(&alert, false, false));
        // Seen once, it covers nothing any more.
        for on in [&draft, &run, &text] {
            assert!(!stopped_may_show(Some(on), true, true, false, false, false));
        }
        // A pause to think is still writing; with no field open nothing waits.
        let s = std::time::Duration::from_secs;
        for holder in [KeyHolder::EditForm, KeyHolder::AskCard] {
            assert!(writes_in_a_field(holder, s(19)));
            assert!(!writes_in_a_field(holder, s(20)));
        }
        for holder in [KeyHolder::Nobody, KeyHolder::AskBox] {
            assert!(!writes_in_a_field(holder, s(0)));
        }
        let own = OwnCard::stopped();
        assert!(own.is_stopped() && own.back && !own.is_alert() && own.missed.is_some());
    }

    /// Spec 507 AC-3, spec 27 R-23: a card's second button takes its step by the command's serial,
    /// once, and only from the card on the panel.
    #[test]
    fn ac3_507_the_second_button_takes_the_step_of_its_card() {
        let mut slot = CommandSlot::default();
        let (first, _) = slot.arm("first");
        let shown = |serial| match card(true, "Hi") {
            Card::Command(view) => Card::Command(CommandView { serial, ..view }),
            card => card,
        };
        let card = shown(first);
        let taken = second_of(Some(&card), &mut slot, None, first);
        let (step, view) = taken.expect("its step");
        assert_eq!(step, "first");
        assert!(view.is_some_and(|view| view.draft.is_some_and(|draft| draft.restored)));
        assert!(second_of(Some(&card), &mut slot, None, first).is_none());
        let (second, _) = slot.arm("second");
        assert!(second_of(Some(&card), &mut slot, None, second).is_none());
        assert!(second_of(None, &mut slot, None, second).is_none());
        assert!(second_of(Some(&card), &mut slot, None, first).is_none());
        assert_eq!(slot.current(), Some(second), "it keeps its step");
    }

    /// Spec 577 AC-10 (R-8f as amended): cards that rise on their own wait while the sheet or a
    /// draft panel state shows, and while a Draft is parked, so a "Hyper, …" card that parked it
    /// is never covered; they rise once the panel is free with no Draft shown or parked.
    #[test]
    fn ac10_577_cards_that_rise_wait_while_a_draft_shows_or_is_parked() {
        let draft = card(true, "Hi");
        let writing = Card::Command(crate::mail_draft::writing());
        assert!(holds_rising(Some("sheet"), None, false));
        assert!(holds_rising(Some("card"), Some(&draft), false));
        assert!(holds_rising(Some("card"), Some(&writing), false));
        assert!(holds_rising(Some("card"), Some(&ticket()), true));
        assert!(holds_rising(None, None, true));
        assert!(!holds_rising(Some("card"), Some(&ticket()), false));
        assert!(!holds_rising(None, None, false));
    }

    /// #1583 AC-1, costly failure: with history off the words of a cancelled dictation are gone once
    /// its Undo is, so nothing that comes by itself takes the notice's place: a card that rises is
    /// held and a finished Draft parked, and each shows once the notice is over.
    #[test]
    fn ac1_1583_what_rises_waits_until_undo_is_over() {
        let Change::Show(notice) = change_for(&Status::CancelledKept { id: 7 }) else {
            panic!("the notice shows");
        };
        // What holds the alerts of to-dos and meetings (`runtime::alert_conditions`).
        assert!(notice.kind != "card" && notice.hide_after_ms.is_some());
        let kind = Some(notice.kind);
        assert!(holds_rising(kind, None, false));
        let draft = view_of(card(true, "Hi"));
        assert!(matches!(
            on_ready(draft, false, kind, false),
            Ready::Park(_)
        ));
        // Closed, or its time over: the Draft comes back, and with none the card held.
        let over =
            |busy, parked, held| panel_freed(false, true, busy, false, parked, false, false, held);
        assert_eq!(over(false, true, true), Some(Freed::Kept));
        assert_eq!(over(false, false, true), Some(Freed::Held));
        // Undone: the dictation it gives back runs, and both wait for its end. A held card that
        // tried to rise now would be refused, and lost but for its mark.
        assert_eq!(over(true, true, true), None);
        assert_eq!(over(true, false, true), None);
    }

    /// Spec 1291 AC-11 (R-6), costly failure: what gives way to an alert is an edit's text and a
    /// Draft's preview, by how long they were left alone; an Edit form, a Draft's other states and
    /// a second Draft never, and a card that goes by itself waits its time.
    #[test]
    fn what_gives_way_to_an_alert() {
        use hyperme_core::alerts::Place;
        let untouched = std::time::Duration::from_secs(150);
        let place = |card: &Card, parked| alert_place(Some(card), None, parked, false, untouched);
        let draft = |editing| Place::Draft { untouched, editing };
        assert_eq!(alert_place(None, None, true, true, untouched), Place::Free);
        let text = edited_card("Dear all");
        assert_eq!(place(&text, false), Place::Card { untouched });
        let own = OwnCard::moments(AlertUp {
            keys: vec!["task:7:on-time:2026-11-27T16:00".to_owned()],
            ..AlertUp::default()
        });
        assert_eq!(
            alert_place(Some(&text), Some(&own), false, true, untouched),
            Place::Free
        );
        assert_eq!(place(&card(true, "Hi"), false), draft(false));
        assert_eq!(place(&card(true, "Hi"), true), draft(true));
        let mut form = view_of(card(true, "Hi"));
        draft_edit(&mut form);
        assert_eq!(place(&Card::Command(form), false), draft(true));
        for state in [crate::mail_draft::writing(), crate::mail_draft::saving()] {
            assert_eq!(place(&Card::Command(state), false), draft(true));
        }
        // A deep draft's run can last 20 minutes: a meeting to join passes it (spec 507 R-45).
        let mut run = crate::mail_draft::writing();
        run.working = Some(Working::Deep);
        assert_eq!(place(&Card::Command(run.clone()), false), draft(false));
        for held in [false, true] {
            run.ask = Some(Box::new(AskView {
                id: 1,
                held,
                question: None,
                call: None,
                servers: None,
            }));
            assert_eq!(place(&Card::Command(run.clone()), false), draft(held));
        }
        // The notice that a recording stopped stays, so a meeting to join passes it (spec 1293).
        let stopped = OwnCard::stopped();
        let notice = Card::Alert(AlertView {
            title: "Recording stopped".into(),
            detail: String::new(),
            action: "Open".into(),
            link: None,
            copy: None,
            later: None,
        });
        assert_eq!(
            alert_place(Some(&notice), Some(&stopped), false, false, untouched),
            Place::Card { untouched }
        );
        let lingers = Place::Card {
            untouched: std::time::Duration::ZERO,
        };
        assert_eq!(place(&ticket(), false), lingers);
        let mut done = view_of(ticket());
        done.step = CommandStep::Done;
        assert_eq!(place(&Card::Command(done), false), lingers);
        // A second text while the first waits under the alert: it would take its place there.
        assert_eq!(
            alert_place(Some(&text), None, false, true, untouched),
            lingers
        );
        let answer = answer_card(1, "When?", AnswerState::Streaming("On".into()));
        assert_eq!(place(&answer, false), lingers);
    }

    /// Spec 577 AC-6 (R-7c): the writing state is told from the saving state by the view, never
    /// by its words.
    #[test]
    fn ac6_577_the_writing_state_is_known_by_its_view() {
        assert!(is_writing(&crate::mail_draft::writing()));
        assert!(!is_writing(&crate::mail_draft::saving()));
        assert!(!is_writing(&view_of(card(true, "Hi"))));
        let mut renamed = crate::mail_draft::saving();
        renamed.title = crate::mail_draft::writing().title;
        assert!(!is_writing(&renamed));
    }
}

#[cfg(test)]
mod own_card_tests {
    use hyperme_core::waiting_mark::WaitingKind;

    use super::OwnCard;

    /// Spec 391, AC-14, R-31, R-53: the morning card leaves a task mark, an alert that something
    /// failed none. Spec 1291: a moment leaves one for its to-do, or for its meeting.
    #[test]
    fn cards_that_rise_on_their_own_and_what_they_leave() {
        use super::alert_mark;
        assert_eq!(OwnCard::morning(Vec::new()).missed, Some(WaitingKind::Task));
        assert_eq!(OwnCard::alert("job:sync").missed, None);
        let up = super::AlertUp {
            keys: vec!["meeting:1000:join:google:work:e1".to_owned()],
            ..super::AlertUp::default()
        };
        let own = OwnCard::moments(up.clone());
        assert!(own.is_alert() && own.names_a_meeting());
        // R-61: an alert waits for a pause as its open moments, and a missing permission does not.
        assert!(!own.waits_for_the_pause());
        assert!(OwnCard::morning(Vec::new()).waits_for_the_pause());
        assert!(OwnCard::alert("job:sync").waits_for_the_pause());
        assert!(!OwnCard::alert(crate::permission_notice::CARD_KEY).waits_for_the_pause());
        assert!(!OwnCard::stopped().waits_for_the_pause());
        assert_eq!((own.missed, own.alert), (None, Some(up)));
        // R-12: the morning card is an alert only of the to-dos that wait, and never names a
        // meeting.
        assert_eq!(OwnCard::morning(Vec::new()).alert, None);
        let to_do = "task:7:on-time:2026-11-27T16:00".to_owned();
        let own = OwnCard::morning(vec![to_do.clone()]);
        assert!(!own.is_alert() && !own.names_a_meeting());
        assert_eq!(
            own.alert.map(|up| (up.keys, up.clicks)),
            Some((vec![to_do], true))
        );
        // Drawn again without a to-do, it is no longer its alert; with none left, an ordinary card.
        let key = |id, moment| format!("task:{id}:{moment}:2026-11-27T16:00");
        let mut own = OwnCard::morning(vec![key(7, "ahead"), key(8, "on-time")]);
        own.redrawn(&OwnCard::morning(vec![
            key(7, "on-time"),
            key(9, "on-time"),
        ]));
        assert_eq!(own.alert.as_ref().unwrap().keys, [key(7, "ahead")]);
        own.redrawn(&OwnCard::morning(Vec::new()));
        assert_eq!(own.alert, None);
        for moment in ["join", "calendar:30"] {
            assert_eq!(
                alert_mark(&format!("meeting:1000:{moment}:google:work:e1")),
                (
                    "card:meeting:1000:google:work:e1".to_owned(),
                    WaitingKind::Meeting
                )
            );
        }
        for moment in ["ahead", "on-time", "reminder"] {
            let key = format!("task:7:{moment}:2026-11-27T16:00");
            assert_eq!(
                alert_mark(&key),
                ("card:task:7".to_owned(), WaitingKind::Task)
            );
        }
    }

    /// Spec 391, R-53 (review of PR 535): the newest held card that still applies rises; a card
    /// whose mark a look at Today ended, and a connector's alert once the connector no longer needs
    /// its OK, do not.
    #[test]
    fn the_newest_held_card_that_still_applies_rises() {
        use super::held_rises;
        let held = |cards: &[OwnCard]| -> Vec<(usize, OwnCard)> {
            cards.iter().cloned().enumerate().collect()
        };
        let cards = [
            OwnCard::morning(Vec::new()),
            OwnCard::alert("needs-ok:google:work:gmail"),
        ];
        let all = |_: &str| true;
        let rises = held_rises(held(&cards), all, all).map(|(i, _)| i);
        assert_eq!(rises, Some(1), "the newest");
        let answered = |s: &str| s != "google:work:gmail";
        let rises = held_rises(held(&cards), all, answered).map(|(i, _)| i);
        assert_eq!(rises, Some(0), "the OK was given in the sheet");
        let seen = |_: &str| false;
        assert_eq!(held_rises(held(&cards[..1]), seen, all), None, "seen");
        assert!(held_rises::<usize>(Vec::new(), all, all).is_none());
    }

    /// Spec 1291 AC-31 (R-61): while alerts are paused only a missing permission counts as held, so
    /// it rises and nothing else keeps a dictation's message back; the others are there after.
    #[test]
    fn a_pause_keeps_the_held_cards_that_wait_for_it() {
        use super::{any_held, take_held};
        let permission = OwnCard::alert(crate::permission_notice::CARD_KEY);
        let mut held = vec![
            (0, OwnCard::morning(Vec::new())),
            (1, permission),
            (2, OwnCard::alert("job:sync")),
        ];
        let which = |cards: Vec<(usize, OwnCard)>| -> Vec<usize> {
            cards.into_iter().map(|(i, _)| i).collect()
        };
        assert!(any_held(&held, true));
        assert_eq!(which(take_held(&mut held, true)), [1]);
        assert!(!any_held(&held, true));
        assert!(any_held(&held, false));
        assert_eq!(which(take_held(&mut held, false)), [0, 2]);
        assert!(held.is_empty());
    }

    /// Spec 1291 R-10: an alert with an "Also" line is one line taller.
    #[test]
    fn an_alert_is_as_tall_as_its_lines() {
        let card = |detail: &str| {
            super::Card::Alert(super::AlertView {
                title: "Weekly planning in 2 min".into(),
                detail: detail.into(),
                action: "Join".into(),
                link: None,
                copy: None,
                later: None,
            })
            .size()
            .1
        };
        let one = card("10:00–10:30");
        assert_eq!(card("10:00–10:30\nAlso: Call Ana") - one, super::CARD_LINE);
    }

    fn alert(todos: &[i64], choices: &[u8]) -> super::AlertView {
        let choices = (choices.iter())
            .map(|key| super::RemindChoice {
                key: *key,
                label: "In 1 hour".into(),
                at: "16:50".into(),
            })
            .collect();
        super::AlertView {
            title: "Send the numbers".into(),
            detail: "Due at 16:00 · in 10 min".into(),
            action: "Open Today".into(),
            link: None,
            copy: None,
            later: (!todos.is_empty()).then(|| super::LaterView {
                todos: todos.to_vec(),
                choices,
            }),
        }
    }

    /// Spec 1291 AC-20 (R-7, R-24): ⌘K opens Later, only on an alert with to-dos; the digits are the
    /// card's only while the choices are open, those it offers and no other, and then ↵ does nothing
    /// and Esc goes back; each choice is a row.
    #[cfg(target_os = "macos")]
    #[test]
    fn later_takes_its_digits_only_while_open() {
        use super::{CARD_ROW, Card, CardAnswer};
        use hyperme_platform::card_keys::CardKey;
        let card = |todos: &[i64], choices: &[u8]| Card::Alert(alert(todos, choices));
        let meeting = card(&[], &[]);
        assert_eq!(meeting.keys(0), [CardKey::Return, CardKey::Escape]);
        let closed = card(&[7], &[]);
        assert_eq!(
            closed.keys(0),
            [CardKey::Return, CardKey::CmdK, CardKey::Escape]
        );
        assert_eq!(closed.answer(CardKey::CmdK, 0), Some(CardAnswer::Later));
        assert_eq!(closed.answer(CardKey::Escape, 0), Some(CardAnswer::Dismiss));
        assert_eq!(closed.answer(CardKey::Digit(2), 0), None);

        let open = card(&[7], &[0, 2]);
        // The user opened them: a number right after ⌘K is the card's.
        assert!(open.by_hand(None) && !closed.by_hand(None));
        // So is ↵ after Back or Esc; not after the 15 s or a click elsewhere, nor when it would do
        // something else: a meeting that joined behind the choices was never shown (R-9).
        let up = super::AlertUp {
            keys: vec!["task:7".into()],
            todos: vec![7],
            ..Default::default()
        };
        let (shut, wide) = (alert(&[7], &[]), alert(&[7], &[0, 2]));
        let joins = |view: &super::AlertView| super::AlertView {
            action: "Join".into(),
            ..view.clone()
        };
        let goes_on =
            |up: &super::AlertUp, keys: &[&str], on: &super::AlertView, new: &super::AlertView| {
                let mut want = super::AlertUp {
                    keys: keys.iter().map(|key| key.to_string()).collect(),
                    ..up.clone()
                };
                up.goes_on_as(&mut want, on, new);
                want
            };
        let pressed = |up: &super::AlertUp, open| {
            let mut up = up.clone();
            up.choose(open, std::time::Instant::now());
            up
        };
        let same = ["task:7"];
        let opened = goes_on(&pressed(&up, true), &same, &shut, &wide);
        assert!(!goes_on(&opened, &same, &wide, &shut).by_hand, "by itself");
        let back = goes_on(&pressed(&opened, false), &same, &wide, &shut);
        assert!(back.by_hand && closed.by_hand(Some(&back)));
        let both = ["task:7", "meeting:1"];
        let joined = goes_on(&opened, &both, &wide, &joins(&wide));
        let back = goes_on(
            &pressed(&joined, false),
            &both,
            &joins(&wide),
            &joins(&shut),
        );
        assert!(!back.by_hand, "behind the choices");
        let back = goes_on(&pressed(&opened, false), &both, &wide, &joins(&shut));
        assert!(!back.by_hand, "as they closed");
        assert_eq!(
            open.keys(0),
            [
                CardKey::Digit(0),
                CardKey::Digit(2),
                CardKey::Escape,
                CardKey::CmdK,
                CardKey::Click
            ]
        );
        for (key, answer) in [
            (CardKey::Digit(0), Some(CardAnswer::PutOff(0))),
            (CardKey::Digit(2), Some(CardAnswer::PutOff(2))),
            (CardKey::Escape, Some(CardAnswer::LaterBack)),
            (CardKey::Return, None),
            (CardKey::CmdK, None),
            (CardKey::Click, None),
        ] {
            assert_eq!(open.answer(key, 0), answer, "{key:?}");
        }
        assert_eq!(open.size().1 - closed.size().1, 2.0 * CARD_ROW);
    }

    /// Spec 1291 AC-20, AC-22 (R-7, R-24), and "costly failure": a click puts off only to-dos its own
    /// card named and the alert still has; the choices are open for 15 seconds.
    #[test]
    fn a_press_of_later_is_about_the_card_that_was_pressed() {
        let now = std::time::Instant::now();
        let up = super::AlertUp {
            todos: vec![7, 8],
            choosing: Some(now),
            ..super::AlertUp::default()
        };
        assert_eq!(up.later(None), [7, 8], "a key of this very card");
        assert_eq!(up.later(Some(&[8, 9])), [8]);
        assert!(up.later(Some(&[9])).is_empty());
        let left = |ms| up.choosing_left(now + std::time::Duration::from_millis(ms));
        assert_eq!(left(5_000), Some(std::time::Duration::from_secs(10)));
        assert_eq!((left(15_000), left(60_000)), (None, None));
        assert_eq!(super::AlertUp::default().choosing_left(now), None);
        let just = |ms| up.just_opened(now + std::time::Duration::from_millis(ms));
        assert!(just(0) && just(499) && !just(500), "a double click");
        assert!(!super::AlertUp::default().just_opened(now), "closed");
    }

    /// Spec 1291 AC-20 (R-9, R-24): the keys are held anew when ↵ would do something else and when
    /// the choices open; when they close, only if the user typed nothing since.
    #[test]
    fn when_an_alert_holds_its_keys_anew() {
        use super::alert_keeps_keys as keeps;
        let (closed, open) = (alert(&[7], &[]), alert(&[7], &[1, 2]));
        for holding in [true, false] {
            assert!(keeps(&closed, &closed, holding) && keeps(&open, &open, holding));
            assert!(!keeps(&closed, &open, holding), "opened");
            let join = super::AlertView {
                action: "Join".into(),
                ..closed.clone()
            };
            assert!(!keeps(&closed, &join, holding), "↵ joins now");
        }
        assert!(!keeps(&open, &closed, true), "Esc, or 15 seconds");
        assert!(keeps(&open, &closed, false), "a letter: it takes clicks");
        assert!(!keeps(&closed, &alert(&[], &[]), true), "no Later any more");
    }

    /// #707, AC-2 and AC-3: a stream closes, and its note lands on, only the card it showed last
    /// (the panel's generation then), and closes it only while it still waits for its answer:
    /// never a newer answer's card, nor a finished one.
    #[test]
    fn issue707_a_stream_acts_only_on_its_own_card() {
        use super::{AnswerState, CardAt, answer_card, own_unfinished_answer};
        let thinking = answer_card(3, "when is the dentist?", AnswerState::Thinking);
        let streaming = answer_card(
            3,
            "when is the dentist?",
            AnswerState::Streaming("Tue".into()),
        );
        let done = answer_card(
            3,
            "when is the dentist?",
            AnswerState::Done("Tuesday".into()),
        );
        let failed = answer_card(
            3,
            "when is the dentist?",
            AnswerState::Failed("No key".into()),
        );
        assert!(own_unfinished_answer(Some(&thinking), 7, CardAt::at(7)));
        assert!(own_unfinished_answer(Some(&streaming), 7, CardAt::at(7)));
        // The same words in the same thread, asked again: a newer card, not this stream's.
        assert!(!own_unfinished_answer(Some(&thinking), 8, CardAt::at(7)));
        assert!(!own_unfinished_answer(Some(&done), 7, CardAt::at(7)));
        assert!(!own_unfinished_answer(Some(&failed), 7, CardAt::at(7)));
        assert!(!own_unfinished_answer(None, 7, CardAt::at(7)));
        assert!(CardAt::at(7).on_screen(7));
        assert!(!CardAt::at(7).on_screen(8));
    }

    /// #707, AC-4: a show paints only if no later show has painted, so two shows reach the page
    /// in the order they took the panel's lock, from two threads in either order.
    #[test]
    fn issue707_shows_paint_in_the_order_they_were_made() {
        use std::sync::{Arc, Mutex};
        let painted = Mutex::new(0);
        let mut page = Vec::new();
        assert!(super::paint_in_order(&painted, 2, || page.push(2)));
        assert!(!super::paint_in_order(&painted, 1, || page.push(1)));
        // An update of the same card shown again at its own generation still paints.
        assert!(super::paint_in_order(&painted, 2, || page.push(2)));
        assert!(super::paint_in_order(&painted, 3, || page.push(3)));
        assert_eq!(page, [2, 2, 3]);
        for _ in 0..200 {
            let painted = Arc::new(Mutex::new(0));
            let page = Arc::new(Mutex::new(Vec::new()));
            let shows: Vec<_> = [1u64, 2]
                .into_iter()
                .map(|generation| {
                    let (painted, page) = (painted.clone(), page.clone());
                    std::thread::spawn(move || {
                        super::paint_in_order(&painted, generation, || {
                            page.lock().unwrap().push(generation)
                        });
                    })
                })
                .collect();
            for show in shows {
                show.join().unwrap();
            }
            let page = page.lock().unwrap();
            assert_eq!(page.last(), Some(&2), "the newer card is the last painted");
            assert!(page.windows(2).all(|w| w[0] < w[1]), "{page:?}");
        }
    }
}
