//! The native quick panel's To do tab (spec 1049, sections 5.4, 5.6, 5.7 and 7.6): its rows from
//! the reads Home uses, their order and limit, the selection, the GitHub offer's rules, the undo
//! stack, and what a key or an intent does. Pure, so it builds and is tested on every platform;
//! `quick_panel::mac` reads the stores, runs the commands Home uses (R-13) and draws the result.
//!
//! These rules lived in `QuickSheet.svelte` (R-14a): selection at `:54`, `:184` and `:255`, the
//! offer's arm and held key at `:75`, `:78`, `:177` and `:247`, the undo stack at `:56` and
//! `:194`.

// Pure, and tested on every platform (R-16); outside macOS nothing but the tests calls it, since
// its callers are the `mac` glue.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::HashSet;

use crate::quick_panel::{Offer as OfferView, Remind, RemindItem, Row};

/// A task's id in the task store.
pub type TaskId = i64;

/// At most this many rows that need doing (5.7): waiting items, tasks and mail threads.
pub const LIMIT: usize = 10;
/// At most this many rows below the thin line (specs/1291-alerts, R-32).
pub const LATER_LIMIT: usize = 3;
/// ↵ answers the GitHub offer only once it has been on screen this long (5.6, `OFFER_ARM_MS`).
pub const OFFER_ARM_MS: u64 = 400;
/// A ticked row stays this long, while ⌘Z can undo it, then folds into "n done" (5.6).
pub const TICK_STAYS_MS: u64 = 600;
/// The row of the meetings' items (specs/1293-meetings, R-36).
pub const FROM_MEETINGS: &str = "waiting:meetings";
/// To do's line when it has nothing (5.7).
pub const EMPTY: &str = "Nothing to do yet. Ask \"Hyper, add a task …\"";

/// The next event today, as Home's Today lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub title: String,
    /// Its local start, `09:30`.
    pub start: String,
    /// When it starts, as Home's Schedule says it: `in 1 h 30 min`, or `now · until 10:00`.
    pub soon: Option<String>,
    /// Its meeting address, when it has one.
    pub link: Option<String>,
}

/// Where a waiting item comes from (spec 391 R-17), as its icon says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitFrom {
    Connector,
    StaleTask,
    Dictionary,
    Proposals,
}

/// One waiting item: its row id (`waiting:…`), its source and its line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wait {
    pub id: String,
    pub from: WaitFrom,
    pub summary: String,
}

/// One of today's task lines, as Home's Today labels it (#1029).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub id: TaskId,
    pub title: String,
    /// `new`, `unblocked`, `due 16:00`, `overdue`, …
    pub marks: Vec<String>,
    /// A Reply task for a mail thread waiting for the owner.
    pub reply: bool,
    /// The source tag's key: `you`, `github`, `linear`, `mail`, `calendar`, `other`.
    pub source: String,
    /// A mail thread's sender.
    pub sender: Option<String>,
    /// It was put off and is back: first in today's list (specs/1291-alerts, R-33).
    pub returned: bool,
    /// Below the thin line: when it comes back, as Home's row says it (R-31).
    pub back: Option<String>,
}

impl Line {
    /// What its row is named after and acts on, wherever in the list it is.
    fn row_id(&self) -> String {
        let kind = if self.reply && self.back.is_none() {
            "mail"
        } else {
            "task"
        };
        format!("{kind}:{}", self.id)
    }
}

/// One read of what To do shows (R-9): the next event, what waits, today's lines in Home's
/// order (not cut), and today's done count.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Source {
    pub event: Option<Event>,
    pub waiting: Vec<Wait>,
    pub lines: Vec<Line>,
    /// What is put off or planned for a later day, the next to come back first (R-30).
    pub later: Vec<Line>,
    /// How many of the user's own open items of meetings wait for an answer in Home.
    pub from_meetings: usize,
    pub done_today: usize,
}

/// What a row's actions act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// The event line, with its meeting address.
    Event(Option<String>),
    /// A waiting item, by its row id; its place stays with the caller.
    Waiting(String),
    Task(TaskId),
    Mail(TaskId),
}

/// To do as one read gives it: its rows with what each acts on, the "n more" and "n done" lines
/// and the tab's count.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct List {
    pub rows: Vec<(Row, Target)>,
    pub more: Option<String>,
    pub done_line: Option<String>,
    /// The rows that need doing, the event left out (5.7).
    pub count: u32,
    /// Today, as the header says it: `Thursday 17 December` (frames A and C); empty when the
    /// read had no day.
    pub date: String,
    /// The task store could not be read: To do says so on its red line, with Retry (7.6).
    pub unread: bool,
}

/// `YYYY-MM-DD` as the panel's header says it: `Thursday 17 December`; `None` for anything else.
pub fn long_day(iso: &str) -> Option<String> {
    let mut parts = iso.splitn(3, '-').map(str::parse::<i32>);
    let (year, month, day) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    let month = time::Month::try_from(u8::try_from(month).ok()?).ok()?;
    let day = time::Date::from_calendar_date(year, month, u8::try_from(day).ok()?).ok()?;
    Some(format!("{} {} {}", day.weekday(), day.day(), day.month()))
}

/// The offer's question in the short form the panel's note place holds beside Yes and Not now at
/// the panel's smallest width (360 pt), still naming the issue: "Close AndresHG/HyperMe#350 in
/// GitHub too?" is "Close #350 in GitHub?", "Close ENG-42 in Linear too?" is "Close ENG-42 in
/// Linear?"; with no number ("Close this issue in Linear too?") it is "Close in Linear?". A
/// question of another shape is kept as it is. The full question stays the offer's `full`.
pub fn short_question(question: &str) -> String {
    let Some((named, service)) = question
        .strip_suffix(" too?")
        .and_then(|q| q.strip_prefix("Close "))
        .and_then(|q| q.rsplit_once(" in "))
        .filter(|(_, service)| !service.is_empty())
    else {
        return question.to_owned();
    };
    let reference = match named.rsplit_once('#') {
        Some((_, number)) if !number.is_empty() => Some(format!("#{number}")),
        _ => Some(named.to_owned())
            .filter(|n| !n.contains(' ') && n.chars().any(|c| c.is_ascii_digit())),
    };
    match reference {
        Some(reference) => format!("Close {reference} in {service}?"),
        None => format!("Close in {service}?"),
    }
}

/// When To do should be read again by itself while the panel shows, after a read at `now_unix_ms`
/// (Unix ms, as `next_day_ms`; frames A and C): at the next minute when a row has a `soon` line ("in 45 min" is "in 44 min"
/// a minute on) or a mail row's age is in minutes ("12 min" is "13 min"), and when the day ends (`next_day_ms`), so the header's date is today's. `None`
/// when neither applies.
pub fn read_again_at(list: &List, now_unix_ms: u64, next_day_ms: Option<u64>) -> Option<u64> {
    let minute = list
        .rows
        .iter()
        .any(|(r, _)| {
            r.soon.is_some()
                || (r.kind == "mail"
                    && r.note
                        .as_deref()
                        .is_some_and(|n| n == "now" || n.ends_with(" min")))
        })
        .then(|| (now_unix_ms / 60_000 + 1) * 60_000);
    [minute, next_day_ms.filter(|&at| at > now_unix_ms)]
        .into_iter()
        .flatten()
        .min()
}

/// Minutes until an event as Home's Schedule says them (`format.ts`, `duration`): `45 min`,
/// `1 h 30 min`.
pub fn in_minutes(minutes: i64) -> String {
    if minutes < 60 {
        format!("in {minutes} min")
    } else {
        format!("in {} h {} min", minutes / 60, minutes % 60)
    }
}

/// A mail thread's age as the panel's mail row says it (frames A and C): `now` under a minute,
/// `12 min` under an hour, `2 h` the same day, `yesterday` the day before, else the short date
/// (`17 Dec`). `day_start_ms` is when today began as To do counts days (its day start, in the
/// local `offset`), so a 23:50 mail read at 00:10 is `yesterday`. The day before is taken as the
/// 24 hours before `day_start_ms`. All three times are Unix ms (not the panel's own clock).
pub fn mail_age(
    received_ms: i64,
    now_unix_ms: i64,
    day_start_ms: i64,
    offset: time::UtcOffset,
) -> String {
    const MINUTE: i64 = 60_000;
    const HOUR: i64 = 60 * MINUTE;
    let ago = now_unix_ms.saturating_sub(received_ms);
    if ago < MINUTE {
        "now".to_owned()
    } else if ago < HOUR && received_ms >= day_start_ms {
        format!("{} min", ago / MINUTE)
    } else if received_ms >= day_start_ms {
        format!("{} h", ago / HOUR)
    } else if received_ms >= day_start_ms - 24 * HOUR {
        "yesterday".to_owned()
    } else {
        let at =
            time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(received_ms) * 1_000_000)
                .map(|t| t.to_offset(offset));
        match at {
            Ok(at) => {
                let month = at.month().to_string();
                format!("{} {}", at.day(), month.get(..3).unwrap_or(&month))
            }
            Err(_) => String::new(),
        }
    }
}

fn row(id: String, kind: &str, icon: &str, title: &str, actions: &[&str]) -> Row {
    Row {
        id,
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

/// A task row's icon: the owner's own, GitHub, Linear, or another source.
fn task_icon(source: &str) -> &'static str {
    match source {
        "you" => "you",
        "github" => "github",
        "linear" => "linear",
        _ => "other",
    }
}

/// A task row's short note: overdue first, then its time today, then new.
fn task_note(marks: &[String]) -> Option<String> {
    marks
        .iter()
        .find(|m| *m == "overdue")
        .or_else(|| marks.iter().find(|m| m.starts_with("due ")))
        .or_else(|| marks.iter().find(|m| *m == "new"))
        .cloned()
}

/// Overdue or timed today: these come before today's other tasks (5.7).
fn pressing(line: &Line) -> bool {
    line.marks
        .iter()
        .any(|m| m == "overdue" || m.starts_with("due "))
}

/// To do from one read (5.7, R-9): the next event; the waiting items with Review; overdue and
/// timed tasks; today's other tasks; mail threads waiting for a reply, less those `hidden` by Not
/// now. At most [`LIMIT`] rows that need doing, then "n more in HyperMe"; today's done tasks fold
/// into "n done". The count is every row that needs doing, the event left out.
///
/// A to-do that is back from "Remind me later" comes first of the to-dos (specs/1291-alerts, R-33),
/// and what is put off sits last, at most [`LATER_LIMIT`] rows, each with when it returns (R-30 to
/// R-32); the count leaves those out (R-34). Not now hides a mail row until a new message, but not
/// one the user asked to be reminded of.
///
/// The items of meetings that wait are no to-dos yet (specs/1293-meetings, R-36): one row after those
/// that need doing, whose Review opens them in Home, and which is not counted.
pub fn build(src: &Source, hidden: &HashSet<TaskId>) -> List {
    let waiting = src.waiting.iter().map(|w| {
        let icon = match w.from {
            WaitFrom::Connector => "approval",
            WaitFrom::StaleTask => "rolled",
            WaitFrom::Dictionary => "dictionary",
            WaitFrom::Proposals => "proposals",
        };
        // No note: a waiting row shows Review alone on its right (frames A and C).
        let r = row(w.id.clone(), "waiting", icon, &w.summary, &["review"]);
        (r, Target::Waiting(w.id.clone()))
    });
    let task = |l: &Line| {
        let icon = if l.reply {
            "mail"
        } else {
            task_icon(&l.source)
        };
        // A row below the line has its choices on a click (R-31); the others, on their own button.
        let actions: &[&str] = match l.back {
            Some(_) => &["done"],
            None => &["done", "remind"],
        };
        let mut r = row(l.row_id(), "task", icon, &l.title, actions);
        r.sender = l.sender.clone().filter(|_| l.reply);
        r.back = l.back.clone();
        r.note = task_note(&l.marks);
        // Due today or overdue: Swift draws the note in the warning colour (frames A and C).
        r.warn = pressing(l);
        (r, Target::Task(l.id))
    };
    let mail = |l: &Line| {
        let mut r = row(
            l.row_id(),
            "mail",
            "mail",
            &l.title,
            &["reply", "draft", "more"],
        );
        r.sender = l.sender.clone();
        (r, Target::Mail(l.id))
    };
    let (returned, today): (Vec<&Line>, Vec<&Line>) = src.lines.iter().partition(|l| l.returned);
    let returned = returned
        .into_iter()
        .map(|l| if l.reply { mail(l) } else { task(l) });
    let tasks = today.iter().copied().filter(|l| !l.reply);
    let mails = today
        .iter()
        .copied()
        .filter(|l| l.reply && !hidden.contains(&l.id))
        .map(mail);
    let needs: Vec<(Row, Target)> = waiting
        .chain(returned)
        .chain(tasks.clone().filter(|l| pressing(l)).map(task))
        .chain(tasks.filter(|l| !pressing(l)).map(task))
        .chain(mails)
        .collect();
    let total = needs.len();
    let mut rows: Vec<(Row, Target)> = src
        .event
        .iter()
        .map(|e| {
            let actions: &[&str] = if e.link.is_some() { &["join"] } else { &[] };
            let mut r = row(
                "event:next".to_owned(),
                "event",
                "calendar",
                &e.title,
                actions,
            );
            r.note = Some(e.start.clone());
            r.soon = e.soon.clone();
            (r, Target::Event(e.link.clone()))
        })
        .collect();
    rows.extend(needs.into_iter().take(LIMIT));
    if src.from_meetings > 0 {
        let title = format!("From your meetings: {} to accept", src.from_meetings);
        let r = row(
            FROM_MEETINGS.to_owned(),
            "waiting",
            "proposals",
            &title,
            &["review"],
        );
        rows.push((r, Target::Waiting(FROM_MEETINGS.to_owned())));
    }
    rows.extend(src.later.iter().take(LATER_LIMIT).map(task));
    let more = total.saturating_sub(LIMIT) + src.later.len().saturating_sub(LATER_LIMIT);
    List {
        rows,
        more: (more > 0).then(|| format!("{more} more in HyperMe")),
        done_line: (src.done_today > 0).then(|| format!("{} done", src.done_today)),
        count: u32::try_from(total).unwrap_or(u32::MAX),
        date: String::new(),
        unread: false,
    }
}

/// Whether a mail thread hidden by Not now stays hidden (5.6, AC-8): until a message newer than
/// the one it was hidden at arrives. `hidden` is the thread then and `now` as cached now, each
/// its last message's time (Unix seconds) and its [`mark`]. A newer message has a later time and
/// a new mark: the cache keeps no message id, and a date HyperMe cannot read is stamped with the
/// time of each pull (`hyperme_core::sync`), so a later time alone is no new message. A hide kept
/// with no mark (`""`) compares times only. A thread no longer in the mail cache stays hidden.
pub fn still_hidden(hidden: (i64, &str), now: Option<(i64, &str)>) -> bool {
    now.is_none_or(|(at, mark)| at <= hidden.0 || (!hidden.1.is_empty() && mark == hidden.1))
}

/// A cached thread's mark for [`still_hidden`]: its last message's sender and text, which a new
/// message changes.
pub fn mark(sender: &str, snippet: &str) -> String {
    format!("{sender}\n{snippet}")
}

/// The GitHub offer under a ticked row (5.6, spec 391 R-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub task: TaskId,
    pub row_id: String,
    pub question: String,
    /// When it showed, in ms on the caller's clock.
    pub at_ms: u64,
    /// A key was pressed while the tick ran: only a click answers it (`keyedWhileActing`).
    pub keyed: bool,
}

impl Offer {
    /// Whether ↵ answers it now: on screen [`OFFER_ARM_MS`] and no key pressed while the tick
    /// ran (5.6; review of PR 446).
    pub fn keys(&self, now_ms: u64) -> bool {
        !self.keyed && now_ms.saturating_sub(self.at_ms) >= OFFER_ARM_MS
    }
}

/// What ⌘Z takes back, newest last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Undo {
    /// A tick: `tasks_act undone`.
    Tick(TaskId),
    /// A mail row's Not now: the row shows again.
    NotNow(TaskId),
    /// "Remind me later" or Bring back now: `tasks_act put_back`.
    PutOff(TaskId),
}

/// "6 Pick a day and time" of "Remind me later" (specs/1291-alerts, R-21): the ask box is its field
/// until the to-do is put off, Esc, a click elsewhere or another tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    /// One, or the several an alert showed, which are put off together (R-25).
    pub tasks: Vec<TaskId>,
    pub row_id: String,
    /// What the box says it asks.
    pub line: String,
    /// The box's own text and caret, put back when the field goes.
    pub kept: (String, u32),
    /// Why the last words were refused.
    pub refused: Option<String>,
    /// The words or the day are on their way: another ↵ waits.
    sending: bool,
}

/// What the box says while it asks when one to-do comes back.
fn when_line(title: &str) -> String {
    format!("When to remind you of {title}")
}

/// The line under the rows after ⌘Z took back a tick whose GitHub issue the offer's Yes closed:
/// the task is open again here, and nothing is written outside (owner, 19 December 2026).
pub const STILL_CLOSED: &str = "The GitHub issue is still closed.";

/// The red line when To do could not be read; only this note has Retry (7.6,
/// `QuickSheet.svelte:504`).
pub const READ_FAILED: &str = "Couldn't read your to-do list.";

/// A row ticked done that stays on screen for [`TICK_STAYS_MS`], or while its offer shows.
#[derive(Debug, Clone, PartialEq)]
struct Ticked {
    row: Row,
    target: Target,
    index: usize,
    at_ms: u64,
}

/// The action running now: a tick (with its row as it was when ticked, its target and its place,
/// so it stays on screen even if a read removed it before the tick's answer), a Draft or a Reply.
#[derive(Debug, Clone, PartialEq)]
struct Acting {
    /// Its number ([`Do::Tick`]'s `n`): an answer for another number is not this action's.
    n: u64,
    task: TaskId,
    tick: Option<(Row, Target, usize)>,
}

/// The panel's keys on To do (5.4, 5.6), after the card-key holder took them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    /// ↵: the selected row's main action, or the offer's Yes.
    Enter,
    /// ⌘↵: a mail row's Reply.
    CmdEnter,
    /// ⇧↵: a mail row's ⋯ menu, a to-do's "Remind me later".
    ShiftEnter,
    /// ⌘Z.
    Undo,
}

/// What the caller does after a key or an intent: the command Home uses (R-13), or only a new
/// model to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Do {
    Nothing,
    /// The model changed: draw it.
    Draw,
    /// `tasks_act done` on `task`, as action `n`; the caller answers with [`Todo::ticked`] or
    /// [`Todo::tick_failed`] with that `n`.
    Tick {
        task: TaskId,
        n: u64,
    },
    /// `tasks_act undone`; the caller answers with [`Todo::undone`] or [`Todo::undo_failed`].
    Untick(TaskId),
    /// `tasks_open_meeting` with the event's address.
    Join(String),
    /// `sheet_review` on the waiting item with this row id.
    Review(String),
    /// `tasks_draft` (R-11); the caller answers with [`Todo::settled`].
    Draft(TaskId),
    /// `tasks_reply`; the caller answers with [`Todo::settled`].
    Reply(TaskId),
    /// Summarise in Chat (⋯).
    Summarise(TaskId),
    /// Open in HyperMe at this task (⋯).
    Open(TaskId),
    /// ⌘↑ on a selected waiting item (Q-8, 4.3): its own place, as Review, then the panel closes.
    /// `place` is looked up from the caller's places while To do's state is still held (the
    /// runtime's `key`), so no later read can drop it; with none found the panel opens To do's
    /// page instead, and still closes.
    OpenWaiting {
        row: String,
        place: Option<hyperme_core::sheet::Place>,
    },
    /// "n more in HyperMe" or the header's "Open in HyperMe": Home at To do's place
    /// (`sheet_pop_out`), as ⌘↑.
    PopOut,
    /// Retry on the red line: To do is read again; the note is cleared already.
    Retry,
    /// Not now (⋯): the thread is hidden until a new message; the caller answers with
    /// [`Todo::hid`] on success.
    NotNow(TaskId),
    /// "Remind me later" on a row: `tasks_act` with `remind`, `remind_words`, `remind_day` or
    /// `bring_back`; the caller answers with [`Todo::put_off`] or [`Todo::not_put_off`].
    Remind {
        tasks: Vec<TaskId>,
        action: &'static str,
        value: Option<String>,
    },
    /// "6 Pick a day and time": the box becomes its field ([`Todo::pick_on`]).
    Pick(TaskId),
    /// ⌘Z on a [`Do::Remind`]: `tasks_act put_back`; [`Todo::undone`] or [`Todo::undo_failed`].
    PutBack(TaskId),
    /// ⌘Z on a Not now: the row shows again; [`Todo::undone`] or [`Todo::undo_failed`].
    Unhide(TaskId),
    /// The offer's answer: `tasks_close_at_source(task, close)`; on a Yes that went through the
    /// caller answers with [`Todo::closed_at_source`].
    Answer {
        task: TaskId,
        close: bool,
    },
}

/// To do's state while the panel shows: the last read, the selection (Rust's; hover is Swift's),
/// the offer, the ⋯ menu shown, the undo stack and the rows ticked a moment ago.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Todo {
    pub list: List,
    /// An index into [`Todo::rows`]; `None` on open (5.4).
    pub selected: Option<usize>,
    pub offer: Option<Offer>,
    /// The mail row whose ⋯ Swift shows now.
    pub menu: Option<String>,
    /// The row whose "Remind me later" choices Swift shows now (specs/1291-alerts, R-20).
    pub remind: Option<String>,
    /// Those choices with their times, read by the caller before each key and intent.
    pub choices: Vec<RemindItem>,
    pub pick: Option<Pick>,
    pub undo: Vec<Undo>,
    ticked: Vec<Ticked>,
    /// A tick, a Draft or a Reply runs: ↵ waits, and a key now makes a tick's offer click-only.
    acting: Option<Acting>,
    keyed_while_acting: bool,
    /// The ⌘Z running now: another ⌘Z waits for its answer.
    undoing: Option<Undo>,
    /// The ticks whose GitHub issue the offer's Yes closed at its source.
    closed: HashSet<TaskId>,
    /// Numbers each action and read, across openings.
    serial: u64,
    /// The number of the newest read taken in.
    read_n: u64,
    /// The red line under the rows: why an action failed, or [`READ_FAILED`].
    pub note: Option<String>,
    /// The note is [`READ_FAILED`]: Retry shows beside it, and reads To do again. A failed
    /// action's note has no Retry.
    pub retry: bool,
    /// The quiet line under the rows: [`STILL_CLOSED`].
    pub info: Option<String>,
}

impl Todo {
    /// The to-dos whose title `has` what was forgotten go, before the next read (spec 12 R-130).
    pub fn forget(&mut self, has: &dyn Fn(&str) -> bool) {
        let before = self.list.rows.len();
        self.list.rows.retain(|(row, _)| !has(&row.title));
        self.ticked.retain(|ticked| !has(&ticked.row.title));
        if self.list.rows.len() < before {
            self.selected = None;
        }
    }

    /// The rows as shown at `now_ms`: the last read, with each row ticked a moment ago kept at
    /// its place, drawn done, while it stays (5.6).
    pub fn rows(&self, now_ms: u64) -> Vec<(Row, Target)> {
        let mut rows = self.list.rows.clone();
        for t in self.ticked.iter().filter(|t| self.stays(t, now_ms)) {
            match rows.iter_mut().find(|(r, _)| r.id == t.row.id) {
                Some((r, _)) => r.done = true,
                None => {
                    let at = t.index.min(rows.len());
                    rows.insert(at, (t.row.clone(), t.target.clone()));
                }
            }
        }
        rows
    }

    fn stays(&self, t: &Ticked, now_ms: u64) -> bool {
        now_ms.saturating_sub(t.at_ms) < TICK_STAYS_MS
            || self.offer.as_ref().is_some_and(|o| o.row_id == t.row.id)
    }

    /// When the next ticked row folds, if one stays now: the caller draws again then.
    pub fn folds_at(&self, now_ms: u64) -> Option<u64> {
        self.ticked
            .iter()
            .map(|t| t.at_ms + TICK_STAYS_MS)
            .filter(|at| *at > now_ms)
            .min()
    }

    /// A number for the read about to start ([`Todo::newer_read`]).
    pub fn next_read(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    /// Whether read `n` is newer than every read taken in so far; if so it is the newest now.
    /// A read that started earlier but ended later is dropped, never drawn over a newer one.
    pub fn newer_read(&mut self, n: u64) -> bool {
        if n <= self.read_n {
            return false;
        }
        self.read_n = n;
        true
    }

    /// A new read: the selection stays at the same place in the list, clamped to its last row
    /// (5.4, `QuickSheet.svelte:184`); a ⋯ menu whose row left closes; ticked rows that folded
    /// are forgotten.
    pub fn read(&mut self, list: List, now_ms: u64) {
        if list.unread {
            self.note = Some(READ_FAILED.to_owned());
            self.retry = true;
        } else if self.retry {
            self.note = None;
            self.retry = false;
        }
        self.list = list;
        let ticked = std::mem::take(&mut self.ticked);
        self.ticked = ticked
            .into_iter()
            .filter(|t| self.stays(t, now_ms))
            .collect();
        self.clamp(now_ms);
    }

    fn clamp(&mut self, now_ms: u64) {
        let rows = self.rows(now_ms);
        self.selected = match (self.selected, rows.len()) {
            (_, 0) | (None, _) => None,
            (Some(i), n) => Some(i.min(n - 1)),
        };
        for shown in [&mut self.menu, &mut self.remind] {
            if shown
                .as_ref()
                .is_some_and(|menu| !rows.iter().any(|(r, _)| r.id == *menu))
            {
                *shown = None;
            }
        }
    }

    /// A menu of a row shows: the panel keys are the menu's.
    pub fn menu_shown(&self) -> bool {
        self.menu.is_some() || self.remind.is_some()
    }

    /// The choices Swift shows now, for the model.
    pub fn remind_view(&self, now_ms: u64) -> Option<Remind> {
        let row_id = self.remind.clone()?;
        let rows = self.rows(now_ms);
        let (row, _) = rows.iter().find(|(r, _)| r.id == row_id)?;
        Some(Remind {
            bring_back: row.back.is_some(),
            row_id,
            choices: self.choices.clone(),
        })
    }

    /// The box becomes the field that asks when `task` comes back; `kept` is what it held. A field
    /// already open passes its own on.
    pub fn pick_on(&mut self, task: TaskId, kept: (String, u32), now_ms: u64) -> bool {
        let rows = self.rows(now_ms);
        let Some((row, _)) = rows
            .iter()
            .find(|(_, t)| matches!(t, Target::Task(id) | Target::Mail(id) if *id == task))
        else {
            return false;
        };
        let kept = self.pick.take().map_or(kept, |p| p.kept);
        self.pick = Some(Pick {
            tasks: vec![task],
            row_id: row.id.clone(),
            line: when_line(&row.title),
            kept,
            refused: None,
            sending: false,
        });
        true
    }

    /// The panel opens to ask when `about`, the to-dos of an alert, come back (R-25). Their rows
    /// need not be drawn.
    pub fn asks_when(&mut self, about: &[(TaskId, String)], now_ms: u64) {
        let Some((first, title)) = about.first() else {
            return;
        };
        let rows = self.rows(now_ms);
        let row = (rows.iter())
            .find(|(_, t)| matches!(t, Target::Task(id) | Target::Mail(id) if id == first));
        self.pick = Some(Pick {
            tasks: about.iter().map(|(id, _)| *id).collect(),
            row_id: row.map_or_else(|| format!("task:{first}"), |(row, _)| row.id.clone()),
            line: match about.len() {
                1 => when_line(title),
                n => format!("Put off {n} to-dos"),
            },
            kept: (String::new(), 0),
            refused: None,
            sending: false,
        });
    }

    /// ↵ in the field: its words, once while they are on their way.
    pub fn pick_words(&mut self, words: &str) -> Do {
        match self.pick.as_mut().filter(|p| !p.sending) {
            Some(p) => {
                p.sending = true;
                Do::Remind {
                    tasks: p.tasks.clone(),
                    action: "remind_words",
                    value: Some(words.to_owned()),
                }
            }
            None => Do::Nothing,
        }
    }

    /// `task` was put off or brought back: ⌘Z can take it back.
    pub fn put_off(&mut self, task: TaskId) {
        self.undo.push(Undo::PutOff(task));
        self.note = None;
        self.info = None;
    }

    /// `tasks` were not put off: their field says why and keeps its words; without one the red line
    /// does.
    pub fn not_put_off(&mut self, tasks: &[TaskId], why: String) {
        match self.pick.as_mut().filter(|p| p.tasks == tasks) {
            Some(p) => {
                p.sending = false;
                p.refused = Some(why);
            }
            None => self.failed(why),
        }
    }

    /// The selected row's id, for the model.
    pub fn selected_id(&self, now_ms: u64) -> Option<String> {
        let rows = self.rows(now_ms);
        self.selected
            .and_then(|i| rows.get(i))
            .map(|(r, _)| r.id.clone())
    }

    /// What the selected row acts on at `now_ms`, for ⌘↑ (Q-8, [`crate::quick_panel::pop_out_to`]).
    pub fn selected_target(&self, now_ms: u64) -> Option<Target> {
        let rows = self.rows(now_ms);
        self.selected
            .and_then(|i| rows.into_iter().nth(i))
            .map(|(_, t)| t)
    }

    /// A mail row or an open to-do is selected at `now_ms`: only then is ⇧↵ the panel's (its menu);
    /// otherwise it reaches the app in front.
    pub fn menu_selected(&self, now_ms: u64) -> bool {
        let rows = self.rows(now_ms);
        self.selected
            .and_then(|i| rows.get(i))
            .is_some_and(|(r, t)| match t {
                Target::Mail(_) => true,
                Target::Task(_) => !r.done,
                Target::Event(_) | Target::Waiting(_) => false,
            })
    }

    /// The offer, while its row is among the rows shown: an offer is never answered, by ↵ or
    /// drawn, under a row that is not on screen.
    fn offer_shown(&self, now_ms: u64) -> Option<&Offer> {
        self.offer
            .as_ref()
            .filter(|o| self.rows(now_ms).iter().any(|(r, _)| r.id == o.row_id))
    }

    /// The offer as the model carries it, with whether ↵ answers it now.
    pub fn offer_view(&self, now_ms: u64) -> Option<OfferView> {
        self.offer_shown(now_ms).map(|o| OfferView {
            row_id: o.row_id.clone(),
            question: short_question(&o.question),
            full: o.question.clone(),
            keys: o.keys(now_ms),
        })
    }

    /// When the offer arms, if it is not armed yet: the caller draws again then, so Swift shows
    /// the ⏎ hint.
    pub fn arms_at(&self, now_ms: u64) -> Option<u64> {
        self.offer
            .as_ref()
            .filter(|o| !o.keyed && !o.keys(now_ms))
            .map(|o| o.at_ms + OFFER_ARM_MS)
    }

    /// A new opening of the panel: nothing selected, no offer, menu, undo, ticked row or action
    /// running (an answer for an earlier opening's action changes nothing); the last read's rows
    /// stay until this opening's read replaces them.
    pub fn opened(&mut self) {
        *self = Todo {
            list: std::mem::take(&mut self.list),
            serial: self.serial,
            read_n: self.read_n,
            ..Todo::default()
        };
    }

    /// The tab was switched or the panel opened: nothing selected, no offer, no menu (as the web
    /// sheet's `show`). The offer is left unanswered, so the issue stays open.
    pub fn shown(&mut self) {
        self.selected = None;
        self.offer = None;
        self.menu = None;
        self.remind = None;
    }

    /// ↑ or ↓ (5.4): with nothing selected ↓ selects the first row and ↑ the last; then each
    /// moves one row, clamped at the ends.
    fn step(&mut self, down: bool, now_ms: u64) {
        let n = self.rows(now_ms).len();
        if n == 0 {
            self.selected = None;
            return;
        }
        self.selected = Some(match (self.selected, down) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1).min(n - 1),
            (Some(i), false) => i.saturating_sub(1),
        });
    }

    /// Row `index` (`row`, `target`)'s main action.
    fn main_action(&mut self, index: usize, row: &Row, target: &Target) -> Do {
        match target {
            Target::Event(Some(link)) => Do::Join(link.clone()),
            Target::Event(None) => Do::Nothing,
            Target::Waiting(id) => Do::Review(id.clone()),
            Target::Task(id) if !row.done => {
                match self.start(*id, Some((row.clone(), target.clone(), index))) {
                    Some(n) => Do::Tick { task: *id, n },
                    None => Do::Nothing,
                }
            }
            Target::Task(_) => Do::Nothing,
            Target::Mail(id) => self.mail_action(Do::Draft(*id), *id),
        }
    }

    /// Starts an action on `task` unless one runs (a double ↵ starts it once); its number.
    fn start(&mut self, task: TaskId, tick: Option<(Row, Target, usize)>) -> Option<u64> {
        if self.acting.is_some() {
            return None;
        }
        self.serial += 1;
        self.acting = Some(Acting {
            n: self.serial,
            task,
            tick,
        });
        self.keyed_while_acting = false;
        Some(self.serial)
    }

    /// A mail row's Draft or Reply, once while it runs.
    fn mail_action(&mut self, done: Do, task: TaskId) -> Do {
        match self.start(task, None) {
            Some(_) => done,
            None => Do::Nothing,
        }
    }

    /// A key on To do at `now_ms` (5.4, 5.6, 7.6). While the offer shows, ↵ answers it only when
    /// armed and an early ↵ is swallowed; any other key leaves it unanswered and does its own job.
    /// While the ⋯ menu is set (from ⇧↵ or a click on ⋯ until it closes) the row keys are
    /// swallowed: a key the holder took before it let go neither moves the selection nor acts.
    pub fn key(&mut self, key: Key, now_ms: u64) -> Do {
        if self.acting.is_some() {
            self.keyed_while_acting = true;
        }
        if self.menu_shown() && key != Key::Undo {
            return Do::Nothing;
        }
        if self.offer.is_some() && self.offer_shown(now_ms).is_none() {
            self.offer = None;
        }
        if let Some(offer) = &self.offer {
            if key == Key::Enter {
                if !offer.keys(now_ms) {
                    return Do::Nothing;
                }
                let task = offer.task;
                self.offer = None;
                return Do::Answer { task, close: true };
            }
            self.offer = None;
        }
        let rows = self.rows(now_ms);
        let selected = self
            .selected
            .and_then(|i| rows.get(i).map(|r| (i, r.clone())));
        match (key, selected) {
            (Key::Up | Key::Down, _) => {
                self.step(key == Key::Down, now_ms);
                Do::Draw
            }
            (Key::Undo, _) => self.undo_last(),
            (Key::Enter, Some(_)) if self.acting.is_some() => Do::Nothing,
            // Below the line ↵ does what a click does (specs/1291-alerts, R-31).
            (Key::Enter, Some((_, (row, _)))) if row.back.is_some() && !row.done => {
                self.remind = Some(row.id);
                Do::Draw
            }
            (Key::Enter, Some((i, (row, target)))) => self.main_action(i, &row, &target),
            (Key::CmdEnter, Some((_, (_, Target::Mail(id))))) => {
                self.mail_action(Do::Reply(id), id)
            }
            (Key::ShiftEnter, Some((_, (row, Target::Mail(_))))) => {
                self.menu = Some(row.id);
                Do::Draw
            }
            (Key::ShiftEnter, Some((_, (row, Target::Task(_))))) if !row.done => {
                self.remind = Some(row.id);
                Do::Draw
            }
            _ => Do::Draw,
        }
    }

    /// ⌘Z: the newest entry, unless an undo runs (two fast ⌘Z take back one entry).
    fn undo_last(&mut self) -> Do {
        if self.undoing.is_some() {
            return Do::Nothing;
        }
        let Some(&last) = self.undo.last() else {
            return Do::Draw;
        };
        self.undoing = Some(last);
        match last {
            Undo::Tick(id) => Do::Untick(id),
            Undo::NotNow(id) => Do::Unhide(id),
            Undo::PutOff(id) => Do::PutBack(id),
        }
    }

    /// An intent from Swift at `now_ms` (interface.md, "Intents"): a click on a row's control, the
    /// "n more" line, the offer's buttons, or the ⋯ menu's items. Any intent but the offer's own
    /// leaves the offer unanswered.
    pub fn intent(&mut self, row_id: &str, action: &str, now_ms: u64) -> Do {
        match action {
            "offer_yes" | "offer_no" => {
                let Some(offer) = self.offer.take_if(|o| o.row_id == row_id) else {
                    return Do::Nothing;
                };
                return Do::Answer {
                    task: offer.task,
                    close: action == "offer_yes",
                };
            }
            "menu_closed" => {
                self.menu = None;
                self.remind = None;
                return Do::Draw;
            }
            _ => {}
        }
        if row_id == "note" {
            return if action == "retry" && self.retry {
                self.note = None;
                self.retry = false;
                Do::Retry
            } else {
                Do::Nothing
            };
        }
        if row_id == "more" || row_id == "home" {
            return if action == "open" {
                Do::PopOut
            } else {
                Do::Nothing
            };
        }
        // A day of the calendar is for what the field asks about, its row drawn or not.
        if let Some(day) = action.strip_prefix("day:")
            && let Some(pick) = self.pick.as_ref().filter(|p| p.row_id == row_id)
        {
            return Do::Remind {
                tasks: pick.tasks.clone(),
                action: "remind_day",
                value: Some(day.to_owned()),
            };
        }
        let rows = self.rows(now_ms);
        let Some((index, (row, target))) = rows
            .into_iter()
            .enumerate()
            .find(|(_, (r, _))| r.id == row_id)
        else {
            return Do::Nothing;
        };
        self.offer = None;
        self.menu = None;
        self.remind = None;
        if let Target::Task(id) | Target::Mail(id) = target
            && !row.done
            && let Some(done) = self.remind_intent(id, &row.id, action)
        {
            return done;
        }
        match (action, &target) {
            ("done", Target::Task(_))
            | ("join", Target::Event(_))
            | ("review", Target::Waiting(_)) => self.main_action(index, &row, &target),
            ("draft", Target::Mail(id)) => self.mail_action(Do::Draft(*id), *id),
            ("reply", Target::Mail(id)) => self.mail_action(Do::Reply(*id), *id),
            ("summarise", Target::Mail(id)) => Do::Summarise(*id),
            ("open", Target::Mail(id)) => Do::Open(*id),
            ("not_now", Target::Mail(id)) => Do::NotNow(*id),
            // `menu_opened`: Swift showed the ⋯ menu itself, on a click of ⋯ (5.6), so the panel
            // keys let go while it shows (5.4).
            ("more" | "menu_opened", Target::Mail(_)) => {
                self.menu = Some(row.id);
                Do::Draw
            }
            _ => Do::Draw,
        }
    }

    /// "Remind me later" on the row `row_id` of `task`, if `action` is of it: `remind` shows its
    /// choices, `remind:1` to `remind:5` picks one, `remind:6` opens the field, `day:YYYY-MM-DD` is
    /// a day of its calendar, and `bring_back` is Bring back now.
    fn remind_intent(&mut self, task: TaskId, row_id: &str, action: &str) -> Option<Do> {
        let remind = |action, value| Do::Remind {
            tasks: vec![task],
            action,
            value,
        };
        Some(match action {
            "remind" => {
                self.remind = Some(row_id.to_owned());
                Do::Draw
            }
            "remind:6" => Do::Pick(task),
            "bring_back" => remind("bring_back", None),
            _ => {
                if let Some(choice) = action.strip_prefix("remind:") {
                    remind("remind", Some(choice.to_owned()))
                } else {
                    remind("remind_day", Some(action.strip_prefix("day:")?.to_owned()))
                }
            }
        })
    }

    /// Tick `n` went through at `now_ms`, with the offer to close it at its source if it has one:
    /// the row stays drawn done at the place it was ticked (5.6), even if a read removed it
    /// meanwhile, ⌘Z can take it back, and the offer is click-only when a key came while the tick
    /// ran. An answer for any other action (an earlier opening's) changes nothing.
    pub fn ticked(&mut self, n: u64, question: Option<String>, now_ms: u64) {
        let Some(Acting {
            task,
            tick: Some((mut row, target, index)),
            ..
        }) = self.acting.take_if(|a| a.n == n && a.tick.is_some())
        else {
            return;
        };
        row.done = true;
        let id = row.id.clone();
        self.ticked.retain(|t| t.row.id != id);
        self.ticked.push(Ticked {
            row,
            target,
            index,
            at_ms: now_ms,
        });
        self.undo.push(Undo::Tick(task));
        self.offer = question.map(|question| Offer {
            task,
            row_id: id,
            question,
            at_ms: now_ms,
            keyed: self.keyed_while_acting,
        });
        self.keyed_while_acting = false;
        self.note = None;
        self.info = None;
    }

    /// Tick `n` failed: its reason is the red line, and ↵ works again. Nothing for another
    /// action's number.
    pub fn tick_failed(&mut self, n: u64, why: String) {
        if self.acting.take_if(|a| a.n == n).is_some() {
            self.keyed_while_acting = false;
            self.note = Some(why);
            self.retry = false;
        }
    }

    /// The Draft or Reply of `task` ended, done or not: ↵ works again.
    pub fn settled(&mut self, task: TaskId) {
        self.acting.take_if(|a| a.task == task && a.tick.is_none());
    }

    /// An action failed: its reason is the red line.
    pub fn failed(&mut self, why: String) {
        self.note = Some(why);
        self.retry = false;
    }

    /// The offer's Yes on `task` went through: its issue is closed at its source, which ⌘Z on
    /// the tick does not undo ([`STILL_CLOSED`]).
    pub fn closed_at_source(&mut self, task: TaskId) {
        self.closed.insert(task);
    }

    /// Undo `entry` went through: that entry leaves the stack (whatever came since); an untick
    /// also drops its row's stay and offer (the task is open again, so a late yes cannot close
    /// it), and says the GitHub issue is still closed when the offer's Yes closed it.
    pub fn undone(&mut self, entry: Undo) {
        if self.undoing == Some(entry) {
            self.undoing = None;
        }
        if let Some(i) = self.undo.iter().rposition(|u| *u == entry) {
            self.undo.remove(i);
        }
        self.info = None;
        if let Undo::Tick(task) = entry {
            let id = format!("task:{task}");
            self.ticked.retain(|t| t.row.id != id);
            if self.offer.as_ref().is_some_and(|o| o.task == task) {
                self.offer = None;
            }
            if self.closed.remove(&task) {
                self.info = Some(STILL_CLOSED.to_owned());
            }
        }
        self.note = None;
    }

    /// Undo `entry` failed with `why`: ⌘Z works again; when the entry can never be undone (the
    /// task is no longer done: `gone`), it leaves the stack, so the entries under it can be.
    pub fn undo_failed(&mut self, entry: Undo, why: String, gone: bool) {
        if self.undoing == Some(entry) {
            self.undoing = None;
        }
        if gone && let Some(i) = self.undo.iter().rposition(|u| *u == entry) {
            self.undo.remove(i);
        }
        self.note = Some(why);
        self.retry = false;
    }

    /// Not now on `task` went through: ⌘Z can bring the row back.
    pub fn hid(&mut self, task: TaskId) {
        self.undo.push(Undo::NotNow(task));
        self.note = None;
        self.info = None;
    }
}

/// The tab the panel opens on (5.7, spec 391 R-14): To do while the ring is on, otherwise the tab
/// it was last closed on today, and To do the first time each day. `last` is that tab (0 to 2)
/// with its day.
pub fn opening_tab<D: PartialEq>(ring_on: bool, last: Option<(u8, D)>, today: D) -> u8 {
    match last {
        Some((tab, day)) if !ring_on && day == today => tab,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Item 7 of the design pass, round 2 (frames A and C): a mail row's age in each form, with
    /// To do's day start as the day boundary.
    #[test]
    fn a_mail_age_is_written_as_the_mockups_write_it() {
        const MIN: i64 = 60_000;
        const HOUR: i64 = 60 * MIN;
        // 17 December 2026, 00:00 at UTC+1 is 16 December, 23:00 UTC.
        let offset = time::UtcOffset::from_hms(1, 0, 0).unwrap();
        let day_start = time::macros::datetime!(2026-12-16 23:00 UTC).unix_timestamp() * 1000;
        let at = |h: i64, m: i64| day_start + h * HOUR + m * MIN;
        let now = at(14, 0);
        assert_eq!(mail_age(now - 30_000, now, day_start, offset), "now");
        assert_eq!(
            mail_age(now + 5_000, now, day_start, offset),
            "now",
            "a clock ahead"
        );
        assert_eq!(mail_age(now - 12 * MIN, now, day_start, offset), "12 min");
        // The edges: a minute is "1 min", an hour "1 h".
        assert_eq!(mail_age(now - MIN, now, day_start, offset), "1 min");
        assert_eq!(mail_age(now - HOUR, now, day_start, offset), "1 h");
        assert_eq!(
            mail_age(now - 2 * HOUR - 10 * MIN, now, day_start, offset),
            "2 h"
        );
        assert_eq!(mail_age(at(-2, 0), now, day_start, offset), "yesterday");
        assert_eq!(mail_age(at(-24, 0), now, day_start, offset), "yesterday");
        assert_eq!(mail_age(at(-24, 0) - MIN, now, day_start, offset), "15 Dec");
        assert_eq!(mail_age(at(-24 * 30, 0), now, day_start, offset), "17 Nov");
        // Midnight: a 23:50 mail read at 00:10 is yesterday's, not "20 min".
        assert_eq!(
            mail_age(at(0, -10), at(0, 10), day_start, offset),
            "yesterday"
        );
        assert_eq!(mail_age(at(0, 5), at(0, 10), day_start, offset), "5 min");
    }

    fn line(id: TaskId, marks: &[&str]) -> Line {
        Line {
            id,
            title: format!("Task {id}"),
            marks: marks.iter().map(|m| (*m).to_owned()).collect(),
            reply: false,
            source: "you".to_owned(),
            sender: None,
            returned: false,
            back: None,
        }
    }

    fn mail(id: TaskId) -> Line {
        Line {
            reply: true,
            source: "mail".to_owned(),
            sender: Some("Sam Rivera".to_owned()),
            title: "Lunch on Thursday?".to_owned(),
            ..line(id, &[])
        }
    }

    fn wait(id: &str, from: WaitFrom) -> Wait {
        Wait {
            id: id.to_owned(),
            from,
            summary: format!("{id} summary"),
        }
    }

    fn event(link: Option<&str>) -> Event {
        Event {
            title: "Standup".to_owned(),
            start: "09:30".to_owned(),
            soon: Some("in 1 h 30 min".to_owned()),
            link: link.map(str::to_owned),
        }
    }

    fn ids(list: &List) -> Vec<&str> {
        list.rows.iter().map(|(r, _)| r.id.as_str()).collect()
    }

    fn lines(lines: Vec<Line>) -> Source {
        Source {
            lines,
            ..Source::default()
        }
    }

    /// Spec 1049 5.7, AC-7: To do lists the event, then what waits, then overdue and timed
    /// tasks, then today's other tasks, then mail threads; its count is the rows that need
    /// doing, the event left out.
    #[test]
    fn to_do_is_in_section_5_7_order() {
        let src = Source {
            event: Some(event(Some("https://meet.example/abc"))),
            waiting: vec![wait(
                "waiting:connector:google:personal",
                WaitFrom::Connector,
            )],
            lines: vec![
                mail(14),
                line(13, &["new"]),
                line(12, &["overdue"]),
                line(15, &["due 16:00"]),
            ],
            later: Vec::new(),
            from_meetings: 0,
            done_today: 3,
        };
        let list = build(&src, &HashSet::new());
        assert_eq!(
            ids(&list),
            [
                "event:next",
                "waiting:connector:google:personal",
                "task:12",
                "task:15",
                "task:13",
                "mail:14"
            ]
        );
        assert_eq!(list.count, 5);
        assert_eq!(list.done_line.as_deref(), Some("3 done"));
        assert_eq!(list.more, None);
        // Frames A and C: an overdue task and one due today (`due 16:00`) are warnings; a new
        // task, a mail thread, the event and a waiting item are not.
        let warn: Vec<_> = list.rows.iter().map(|(r, _)| r.warn).collect();
        assert_eq!(warn, [false, false, true, true, false, false]);
    }

    /// Spec 1049 5.6, 5.7, AC-7: each kind of row carries its icon, note and buttons: Join only
    /// with a link, Review alone on a waiting item (no note, frames A and C), the circle on a task, Reply, Draft and ⋯ (5.6's order) on a mail row
    /// with its sender.
    #[test]
    fn each_row_carries_its_icon_note_and_actions() {
        let mut gh = line(13, &["new"]);
        gh.source = "github".to_owned();
        let mut linear = line(16, &["unblocked"]);
        linear.source = "linear".to_owned();
        let mut gone = line(17, &[]);
        gone.source = "other".to_owned();
        let src = Source {
            event: Some(event(None)),
            waiting: vec![
                wait("waiting:connector:x", WaitFrom::Connector),
                wait("waiting:stale_task:9", WaitFrom::StaleTask),
                wait("waiting:dictionary", WaitFrom::Dictionary),
                wait("waiting:proposals", WaitFrom::Proposals),
            ],
            lines: vec![line(12, &["new", "overdue"]), gh, linear, gone, mail(14)],
            later: Vec::new(),
            from_meetings: 0,
            done_today: 0,
        };
        let list = build(&src, &HashSet::new());
        let r: Vec<_> = list
            .rows
            .iter()
            .map(|(r, _)| {
                (
                    r.kind.as_str(),
                    r.icon.as_str(),
                    r.note.as_deref(),
                    r.actions.join(","),
                    r.sender.as_deref(),
                )
            })
            .collect();
        let review = || "review".to_owned();
        let done = || "done,remind".to_owned();
        assert_eq!(
            r,
            [
                ("event", "calendar", Some("09:30"), String::new(), None),
                // Frames A and C: a waiting row has Review alone, no note.
                ("waiting", "approval", None, review(), None),
                ("waiting", "rolled", None, review(), None),
                ("waiting", "dictionary", None, review(), None),
                ("waiting", "proposals", None, review(), None),
                ("task", "you", Some("overdue"), done(), None),
                ("task", "github", Some("new"), done(), None),
                ("task", "linear", None, done(), None),
                ("task", "other", None, done(), None),
                (
                    "mail",
                    "mail",
                    None,
                    "reply,draft,more".to_owned(),
                    Some("Sam Rivera")
                ),
            ]
        );
        assert_eq!(list.done_line, None);
        let joined = build(
            &Source {
                event: Some(event(Some("https://meet.example/abc"))),
                ..Source::default()
            },
            &HashSet::new(),
        );
        assert_eq!(joined.rows[0].0.actions, ["join"]);
        assert_eq!(joined.count, 0);
    }

    /// Spec 1049 5.7, AC-7: with twelve rows that need doing To do shows ten of them, the event
    /// line on top, and "2 more in HyperMe"; the count is all twelve. With exactly ten there is
    /// no "more" line.
    #[test]
    fn ten_rows_then_n_more() {
        let src = Source {
            event: Some(event(None)),
            waiting: vec![wait("waiting:dictionary", WaitFrom::Dictionary)],
            lines: (1..=11).map(|i| line(i, &[])).collect(),
            later: Vec::new(),
            from_meetings: 0,
            done_today: 0,
        };
        let list = build(&src, &HashSet::new());
        assert_eq!(list.rows.len(), 11);
        assert_eq!(list.rows[0].0.kind, "event");
        assert_eq!(list.more.as_deref(), Some("2 more in HyperMe"));
        assert_eq!(list.count, 12);
        let ten = build(
            &lines((1..=10).map(|i| line(i, &[])).collect()),
            &HashSet::new(),
        );
        assert_eq!((ten.rows.len(), ten.more), (10, None));
    }

    /// Spec 1049 5.6, AC-8: a mail row hidden by Not now is not shown nor counted, and stays
    /// hidden until a newer message than the one it was hidden at arrives.
    #[test]
    fn not_now_hides_until_a_new_message() {
        let list = build(&lines(vec![mail(14), mail(15)]), &HashSet::from([14]));
        assert_eq!(ids(&list), ["mail:15"]);
        assert_eq!(list.count, 1);
        let was = mark("sam@example.com", "Lunch on Thursday?");
        let new = mark("sam@example.com", "Thursday works, see you");
        assert!(still_hidden((100, &was), Some((100, &new))));
        assert!(still_hidden((100, &was), Some((99, &new))));
        assert!(still_hidden((100, &was), None));
        assert!(!still_hidden((100, &was), Some((101, &new))));
        // A hide kept before marks were kept compares times only.
        assert!(!still_hidden((100, ""), Some((101, &was))));
    }

    fn todo_with(rows: Vec<Line>) -> Todo {
        let mut todo = Todo::default();
        todo.read(build(&lines(rows), &HashSet::new()), 0);
        todo
    }

    /// Spec 1049 5.4, R-14a (`QuickSheet.svelte:54`, `:255`): nothing is selected on open; the
    /// first ↓ selects the first row and the first ↑ the last; then ↑ and ↓ stop at the ends;
    /// ↵ with nothing selected does nothing.
    #[test]
    fn selection_starts_empty_and_clamps() {
        let mut todo = todo_with(vec![line(1, &[]), line(2, &[]), line(3, &[])]);
        assert_eq!(todo.selected_id(0), None);
        assert_eq!(todo.key(Key::Enter, 0), Do::Draw);
        assert_eq!(todo.key(Key::Down, 0), Do::Draw);
        assert_eq!(todo.selected_id(0).as_deref(), Some("task:1"));
        todo.key(Key::Down, 0);
        assert_eq!(todo.selected_id(0).as_deref(), Some("task:2"));
        todo.key(Key::Up, 0);
        todo.key(Key::Up, 0);
        assert_eq!(todo.selected_id(0).as_deref(), Some("task:1"));
        todo.shown();
        todo.key(Key::Up, 0);
        assert_eq!(todo.selected_id(0).as_deref(), Some("task:3"));
        todo.key(Key::Down, 0);
        assert_eq!(todo.selected_id(0).as_deref(), Some("task:3"));
        let mut empty = todo_with(Vec::new());
        empty.key(Key::Down, 0);
        assert_eq!(empty.selected, None);
    }

    /// Spec 1049 5.4, R-14a (`QuickSheet.svelte:184`): when a row leaves, the selection stays at
    /// the same place in the list, clamped to its last row; with no rows nothing is selected.
    #[test]
    fn selection_keeps_its_place_when_rows_leave() {
        let mut todo = todo_with(vec![line(1, &[]), line(2, &[]), line(3, &[])]);
        todo.selected = Some(1);
        todo.read(
            build(&lines(vec![line(1, &[]), line(3, &[])]), &HashSet::new()),
            0,
        );
        assert_eq!(todo.selected_id(0).as_deref(), Some("task:3"));
        todo.read(build(&lines(vec![line(1, &[])]), &HashSet::new()), 0);
        assert_eq!(todo.selected_id(0).as_deref(), Some("task:1"));
        todo.read(build(&lines(Vec::new()), &HashSet::new()), 0);
        assert_eq!(todo.selected, None);
    }

    /// Spec 1049 5.4, 5.6 (Q-5): ↵ does the selected row's main action (Join, Review, the tick,
    /// Draft); ⌘↵ is a mail row's Reply, nothing on a task, and ⇧↵ opens its ⋯ menu.
    #[test]
    fn enter_does_each_rows_main_action() {
        let src = Source {
            event: Some(event(Some("https://meet.example/abc"))),
            waiting: vec![wait("waiting:dictionary", WaitFrom::Dictionary)],
            lines: vec![line(12, &[]), mail(14)],
            later: Vec::new(),
            from_meetings: 0,
            done_today: 0,
        };
        let mut todo = Todo::default();
        todo.read(build(&src, &HashSet::new()), 0);
        todo.selected = Some(0);
        assert_eq!(
            todo.key(Key::Enter, 0),
            Do::Join("https://meet.example/abc".to_owned())
        );
        todo.selected = Some(1);
        assert_eq!(
            todo.key(Key::Enter, 0),
            Do::Review("waiting:dictionary".to_owned())
        );
        todo.selected = Some(3);
        assert_eq!(todo.key(Key::Enter, 0), Do::Draft(14));
        todo.settled(14);
        assert_eq!(todo.key(Key::CmdEnter, 0), Do::Reply(14));
        todo.settled(14);
        assert_eq!(todo.key(Key::ShiftEnter, 0), Do::Draw);
        assert_eq!(todo.menu.as_deref(), Some("mail:14"));
        todo.intent("mail:14", "menu_closed", 0);
        todo.selected = Some(2);
        assert_eq!(todo.key(Key::CmdEnter, 0), Do::Draw);
        assert_eq!(todo.key(Key::Enter, 0), Do::Tick { task: 12, n: 3 });
        // ↵ again while the tick runs does nothing.
        assert_eq!(todo.key(Key::Enter, 0), Do::Nothing);
        // An event with no address has nothing to join.
        let mut no_link = Todo::default();
        no_link.read(
            build(
                &Source {
                    event: Some(event(None)),
                    ..Source::default()
                },
                &HashSet::new(),
            ),
            0,
        );
        no_link.selected = Some(0);
        assert_eq!(no_link.key(Key::Enter, 0), Do::Nothing);
    }

    /// Spec 1049 5.6, AC-8 (`QuickSheet.svelte:56`, `:194`): a ticked row stays drawn done for
    /// 600 ms at its place, then folds; ⌘Z takes back the newest tick, and it leaves the stack only
    /// once undone.
    #[test]
    fn a_tick_stays_600_ms_and_undoes() {
        let mut todo = todo_with(vec![line(1, &[]), line(2, &[])]);
        todo.selected = Some(0);
        assert_eq!(todo.key(Key::Enter, 0), Do::Tick { task: 1, n: 1 });
        todo.ticked(1, None, 1000);
        // The read after the tick no longer has the task: it stays at its place, done.
        todo.read(build(&lines(vec![line(2, &[])]), &HashSet::new()), 1100);
        let rows = todo.rows(1100);
        assert_eq!(rows[0].0.id, "task:1");
        assert!(rows[0].0.done);
        assert!(!rows[1].0.done);
        // A ticked row is not ticked again.
        todo.selected = Some(0);
        assert_eq!(todo.key(Key::Enter, 1100), Do::Nothing);
        assert_eq!(todo.folds_at(1100), Some(1600));
        assert_eq!(todo.rows(1599).len(), 2);
        assert_eq!(todo.rows(1600).len(), 1);
        assert_eq!(todo.folds_at(1600), None);
        assert_eq!(todo.key(Key::Undo, 1700), Do::Untick(1));
        assert_eq!(todo.undo, [Undo::Tick(1)]);
        todo.undone(Undo::Tick(1));
        assert!(todo.undo.is_empty());
        assert_eq!(todo.key(Key::Undo, 1700), Do::Draw);
    }

    /// Spec 1049 5.6: a tick that failed shows why in the red line and lets ↵ act again.
    #[test]
    fn a_failed_tick_says_why() {
        let mut todo = todo_with(vec![line(1, &[])]);
        todo.selected = Some(0);
        assert_eq!(todo.key(Key::Enter, 0), Do::Tick { task: 1, n: 1 });
        todo.tick_failed(1, "This task is already done or dropped".to_owned());
        assert_eq!(
            todo.note.as_deref(),
            Some("This task is already done or dropped")
        );
        assert!(todo.undo.is_empty());
        assert_eq!(todo.key(Key::Enter, 0), Do::Tick { task: 1, n: 2 });
    }

    /// Spec 1049 5.6, AC-8: the ⋯ menu's items act on the mail row (Summarise in Chat, Open in
    /// HyperMe, Not now), Not now is undone by ⌘Z, and the "n more" line opens Home.
    #[test]
    fn the_more_menu_and_not_now() {
        let mut todo = todo_with(vec![mail(14)]);
        assert_eq!(todo.intent("mail:14", "more", 0), Do::Draw);
        assert_eq!(todo.menu.as_deref(), Some("mail:14"));
        assert_eq!(todo.intent("mail:14", "summarise", 0), Do::Summarise(14));
        assert_eq!(todo.menu, None);
        assert_eq!(todo.intent("mail:14", "open", 0), Do::Open(14));
        assert_eq!(todo.intent("mail:14", "not_now", 0), Do::NotNow(14));
        todo.hid(14);
        assert_eq!(todo.key(Key::Undo, 0), Do::Unhide(14));
        todo.undone(Undo::NotNow(14));
        assert!(todo.undo.is_empty());
        todo.menu = Some("mail:14".to_owned());
        assert_eq!(todo.intent("mail:14", "menu_closed", 0), Do::Draw);
        assert_eq!(todo.menu, None);
        assert_eq!(todo.intent("more", "open", 0), Do::PopOut);
        assert_eq!(todo.intent("more", "done", 0), Do::Nothing);
        // The header's "Open in HyperMe" does what ⌘↑ does (frames A and C).
        assert_eq!(todo.intent("home", "open", 0), Do::PopOut);
        assert_eq!(todo.intent("task:99", "done", 0), Do::Nothing);
        // A menu whose row left closes with the read.
        todo.menu = Some("mail:14".to_owned());
        todo.read(build(&lines(Vec::new()), &HashSet::new()), 0);
        assert_eq!(todo.menu, None);
    }

    /// Spec 1049 5.4, 5.6 (AC-8): Swift reports the ⋯ menu a click on ⋯ opened (`menu_opened`),
    /// so `menu` names that mail row while it shows; on a row that is not mail, or a row that
    /// left, nothing opens.
    #[test]
    fn a_menu_opened_by_a_click_is_the_models() {
        let mut todo = todo_with(vec![mail(14), line(12, &[])]);
        assert_eq!(todo.intent("mail:14", "menu_opened", 0), Do::Draw);
        assert_eq!(todo.menu.as_deref(), Some("mail:14"));
        assert_eq!(todo.intent("mail:14", "menu_closed", 0), Do::Draw);
        assert_eq!(todo.menu, None);
        assert_eq!(todo.intent("task:12", "menu_opened", 0), Do::Draw);
        assert_eq!(todo.menu, None);
        assert_eq!(todo.intent("mail:99", "menu_opened", 0), Do::Nothing);
        assert_eq!(todo.menu, None);
    }

    /// Spec 1049 5.6 (R-13): a click on a row's control does that row's action: the circle
    /// ticks, Join, Review, Draft and Reply; an action the row does not have only draws.
    #[test]
    fn a_click_does_the_rows_action() {
        let src = Source {
            event: Some(event(Some("https://meet.example/abc"))),
            waiting: vec![wait("waiting:dictionary", WaitFrom::Dictionary)],
            lines: vec![line(12, &[]), mail(14)],
            later: Vec::new(),
            from_meetings: 0,
            done_today: 0,
        };
        let mut todo = Todo::default();
        todo.read(build(&src, &HashSet::new()), 0);
        assert_eq!(
            todo.intent("event:next", "join", 0),
            Do::Join("https://meet.example/abc".to_owned())
        );
        assert_eq!(
            todo.intent("waiting:dictionary", "review", 0),
            Do::Review("waiting:dictionary".to_owned())
        );
        assert_eq!(todo.intent("mail:14", "draft", 0), Do::Draft(14));
        todo.settled(14);
        assert_eq!(todo.intent("mail:14", "reply", 0), Do::Reply(14));
        todo.settled(14);
        assert_eq!(todo.intent("task:12", "draft", 0), Do::Draw);
        assert_eq!(
            todo.intent("task:12", "done", 0),
            Do::Tick { task: 12, n: 3 }
        );
    }

    /// Spec 1049 5.7 (spec 391 R-14): the panel opens on To do while the ring is on and the first
    /// time each day, otherwise on the tab it was last closed on.
    #[test]
    fn the_opening_tab() {
        assert_eq!(opening_tab(false, Some((2, 5)), 5), 2);
        assert_eq!(opening_tab(true, Some((2, 5)), 5), 0);
        assert_eq!(opening_tab(false, Some((2, 4)), 5), 0);
        assert_eq!(opening_tab(false, None, 5), 0);
    }

    fn github(id: TaskId) -> Line {
        Line {
            source: "github".to_owned(),
            ..line(id, &[])
        }
    }

    /// Spec 1049 5.6, AC-8 (review of slice 3, critic 1): a To do read without the task can land
    /// between the tick's store write and its answer. The ticked row still stays drawn done, with
    /// its offer under it, so the offer is never on a row the model does not show, and ↵ answers
    /// only an offer that is on screen.
    #[test]
    fn a_read_before_the_ticks_answer_keeps_the_row_and_its_offer() {
        let mut todo = todo_with(vec![github(1), line(2, &[])]);
        todo.selected = Some(0);
        let Do::Tick { task: 1, n } = todo.key(Key::Enter, 0) else {
            panic!("a tick");
        };
        todo.read(build(&lines(vec![line(2, &[])]), &HashSet::new()), 50);
        todo.ticked(n, Some("Close it in GitHub too?".to_owned()), 100);
        let rows = todo.rows(100);
        assert_eq!(rows[0].0.id, "task:1");
        assert!(rows[0].0.done);
        let offer = todo.offer_view(100).expect("the offer shows");
        assert!(rows.iter().any(|(r, _)| r.id == offer.row_id));
        assert_eq!(
            todo.key(Key::Enter, 600),
            Do::Answer {
                task: 1,
                close: true
            }
        );
        // An offer whose row is not on screen is never answered by ↵, nor drawn.
        let mut todo = todo_with(vec![line(2, &[])]);
        todo.offer = Some(Offer {
            task: 1,
            row_id: "task:1".to_owned(),
            question: "Close it in GitHub too?".to_owned(),
            at_ms: 0,
            keyed: false,
        });
        assert_eq!(todo.offer_view(600), None);
        assert_ne!(
            todo.key(Key::Enter, 600),
            Do::Answer {
                task: 1,
                close: true
            }
        );
        assert_eq!(todo.offer, None);
    }

    /// Spec 1049 5.6, AC-8 (review of slice 3, critic 1): a tick's answer that comes after the
    /// panel closed and opened again belongs to the earlier opening: it changes nothing, so no
    /// offer ↵ could answer shows in the new opening.
    #[test]
    fn a_ticks_answer_for_an_earlier_opening_changes_nothing() {
        let mut todo = todo_with(vec![github(1)]);
        todo.selected = Some(0);
        let Do::Tick { n, .. } = todo.key(Key::Enter, 0) else {
            panic!("a tick");
        };
        todo.opened();
        todo.read(build(&lines(Vec::new()), &HashSet::new()), 10);
        let before = todo.clone();
        todo.ticked(n, Some("Close it in GitHub too?".to_owned()), 100);
        assert_eq!(todo, before);
        assert_eq!(todo.key(Key::Enter, 600), Do::Draw);
        // Nor does an earlier action's failure.
        todo.tick_failed(n, "late".to_owned());
        assert_eq!(todo.note, None);
        // The same task ticked again in the new opening is its own action.
        let mut todo = todo_with(vec![github(1)]);
        todo.selected = Some(0);
        let Do::Tick { n: old, .. } = todo.key(Key::Enter, 0) else {
            panic!("a tick");
        };
        todo.opened();
        todo.read(build(&lines(vec![github(1)]), &HashSet::new()), 10);
        todo.selected = Some(0);
        let Do::Tick { n: new, .. } = todo.key(Key::Enter, 20) else {
            panic!("a tick");
        };
        todo.ticked(old, Some("Close it in GitHub too?".to_owned()), 30);
        assert_eq!(todo.offer, None);
        todo.ticked(new, Some("Close it in GitHub too?".to_owned()), 40);
        assert!(todo.offer.is_some());
    }

    /// Spec 1049 5.6, AC-8 (review of slice 3, both critics): two fast ⌘Z take back one entry;
    /// the answer removes the entry it was for even if a Not now landed on the stack meanwhile;
    /// an untick refused because the task is no longer done drops its entry, so the ones under it
    /// can still be undone, and any other failure keeps it.
    #[test]
    fn undo_takes_back_one_entry_at_a_time() {
        let mut todo = todo_with(vec![line(1, &[]), mail(14)]);
        todo.undo = vec![Undo::Tick(1)];
        assert_eq!(todo.key(Key::Undo, 0), Do::Untick(1));
        assert_eq!(todo.key(Key::Undo, 10), Do::Nothing);
        // A Not now ends while the untick runs.
        todo.hid(14);
        todo.undone(Undo::Tick(1));
        assert_eq!(todo.undo, [Undo::NotNow(14)]);
        assert_eq!(todo.key(Key::Undo, 20), Do::Unhide(14));
        todo.undone(Undo::NotNow(14));
        assert!(todo.undo.is_empty());

        todo.undo = vec![Undo::NotNow(14), Undo::Tick(1)];
        assert_eq!(todo.key(Key::Undo, 30), Do::Untick(1));
        todo.undo_failed(Undo::Tick(1), "offline".to_owned(), false);
        assert_eq!(todo.undo, [Undo::NotNow(14), Undo::Tick(1)]);
        assert_eq!(todo.note.as_deref(), Some("offline"));
        assert_eq!(todo.key(Key::Undo, 40), Do::Untick(1));
        todo.undo_failed(
            Undo::Tick(1),
            "Only a done task can be undone".to_owned(),
            true,
        );
        assert_eq!(todo.undo, [Undo::NotNow(14)]);
        assert_eq!(todo.key(Key::Undo, 50), Do::Unhide(14));
    }

    /// Spec 1049 5.6 (owner, 19 December 2026): ⌘Z after the offer's Yes brings the task back
    /// and says the GitHub issue is still closed; after a No, or with no offer, it says nothing.
    #[test]
    fn undo_after_yes_says_the_issue_is_still_closed() {
        let mut todo = todo_with(vec![github(1), github(2)]);
        todo.selected = Some(0);
        let Do::Tick { n, .. } = todo.key(Key::Enter, 0) else {
            panic!("a tick");
        };
        todo.ticked(n, Some("Close it in GitHub too?".to_owned()), 100);
        assert_eq!(
            todo.intent("task:1", "offer_yes", 200),
            Do::Answer {
                task: 1,
                close: true
            }
        );
        todo.closed_at_source(1);
        assert_eq!(todo.key(Key::Undo, 300), Do::Untick(1));
        todo.undone(Undo::Tick(1));
        assert_eq!(todo.info.as_deref(), Some(STILL_CLOSED));
        assert_eq!(todo.note, None);

        todo.selected = Some(1);
        let Do::Tick { n, .. } = todo.key(Key::Enter, 400) else {
            panic!("a tick");
        };
        todo.ticked(n, Some("Close it in GitHub too?".to_owned()), 500);
        assert_eq!(todo.info, None);
        todo.intent("task:2", "offer_no", 600);
        assert_eq!(todo.key(Key::Undo, 700), Do::Untick(2));
        todo.undone(Undo::Tick(2));
        assert_eq!(todo.info, None);
    }

    /// Spec 1049 R-9 (review of slice 3, critic 2): reads are numbered when they start; one that
    /// started before the newest taken in is dropped, so a late, older read never replaces it.
    #[test]
    fn only_the_newest_read_is_taken() {
        let mut todo = Todo::default();
        let older = todo.next_read();
        let newer = todo.next_read();
        assert!(todo.newer_read(newer));
        assert!(!todo.newer_read(older));
        assert!(!todo.newer_read(newer));
        todo.opened();
        let after = todo.next_read();
        assert!(after > newer);
        assert!(todo.newer_read(after));
    }

    /// Spec 1049 5.6, R-11 (review of slice 3, critic 1): a double ↵ (or ↵ then a click) on a
    /// mail row starts one Draft, and ⌘↵ one Reply, until it ends.
    #[test]
    fn a_double_enter_on_mail_drafts_once() {
        let mut todo = todo_with(vec![mail(14)]);
        todo.selected = Some(0);
        assert_eq!(todo.key(Key::Enter, 0), Do::Draft(14));
        assert_eq!(todo.key(Key::Enter, 5), Do::Nothing);
        assert_eq!(todo.intent("mail:14", "draft", 6), Do::Nothing);
        assert_eq!(todo.key(Key::CmdEnter, 7), Do::Nothing);
        todo.settled(14);
        assert_eq!(todo.key(Key::CmdEnter, 8), Do::Reply(14));
        assert_eq!(todo.key(Key::CmdEnter, 9), Do::Nothing);
        todo.settled(14);
        assert_eq!(todo.key(Key::Enter, 10), Do::Draft(14));
    }

    /// Spec 1049 5.4, 5.6 (coordinator, 19 December 2026): ⇧↵ is the panel's only while a mail
    /// row is selected, or a to-do, whose menu is "Remind me later" (specs/1291-alerts, AC-14).
    #[test]
    fn shift_return_is_wanted_only_on_a_row_with_a_menu() {
        let mut todo = todo_with(vec![line(1, &[]), mail(14)]);
        assert!(!todo.menu_selected(0), "nothing selected");
        todo.selected = Some(0);
        assert!(todo.menu_selected(0));
        todo.selected = Some(1);
        assert!(todo.menu_selected(0));
    }

    /// Spec 1049 5.4, 5.6 (coordinator, 19 December 2026): from ⇧↵ (or a click's `menu_opened`)
    /// until the menu closes, a ↑ ↓ ↵ ⌘↵ ⇧↵ the holder took before it let go neither moves the
    /// selection nor acts on a row.
    #[test]
    fn the_selection_holds_while_the_menu_opens() {
        // Tasks come before mail: the mail row is the second.
        let mut todo = todo_with(vec![mail(14), line(1, &[])]);
        todo.selected = Some(1);
        assert_eq!(todo.key(Key::ShiftEnter, 0), Do::Draw);
        for key in [
            Key::Down,
            Key::Up,
            Key::Enter,
            Key::CmdEnter,
            Key::ShiftEnter,
        ] {
            assert_eq!(todo.key(key, 1), Do::Nothing);
            assert_eq!(todo.selected_id(1).as_deref(), Some("mail:14"));
        }
        assert_eq!(todo.menu.as_deref(), Some("mail:14"));
        todo.intent("mail:14", "menu_closed", 2);
        assert_eq!(todo.key(Key::Up, 3), Do::Draw);
        assert_eq!(todo.selected_id(3).as_deref(), Some("task:1"));
        // The same after a click on ⋯.
        todo.selected = Some(1);
        todo.intent("mail:14", "menu_opened", 4);
        assert_eq!(todo.key(Key::Enter, 5), Do::Nothing);
        assert_eq!(todo.selected_id(5).as_deref(), Some("mail:14"));
    }

    /// Spec 1049 7.6, frame C ("Retry"), AC-7: a read that could not reach the task store puts
    /// [`READ_FAILED`] on the red line with Retry; Retry clears it and reads To do again; the
    /// next good read takes the line away.
    #[test]
    fn a_failed_read_says_so_with_retry() {
        let mut todo = todo_with(vec![mail(14)]);
        let unread = List {
            unread: true,
            ..List::default()
        };
        todo.read(unread.clone(), 1);
        assert_eq!(todo.note.as_deref(), Some(READ_FAILED));
        assert!(todo.retry);
        assert_eq!(todo.intent("note", "open", 2), Do::Nothing);
        assert!(todo.note.is_some());
        assert_eq!(todo.intent("note", "retry", 2), Do::Retry);
        assert_eq!((todo.note.as_deref(), todo.retry), (None, false));
        // Retry's read failed again, then a later one went through.
        todo.read(unread, 3);
        assert!(todo.retry);
        todo.read(build(&lines(vec![mail(14)]), &HashSet::new()), 4);
        assert_eq!((todo.note.as_deref(), todo.retry), (None, false));
        assert_eq!(todo.rows(4).len(), 1);
    }

    /// Spec 1049 7.6, AC-7: a failed action (a tick, Not now, an undo, the offer's close, Join,
    /// Draft) keeps its red line without Retry, and Retry on it does nothing; a good read does not
    /// take an action's line away.
    #[test]
    fn a_failed_action_has_no_retry() {
        let mut todo = todo_with(vec![mail(14)]);
        todo.read(
            List {
                unread: true,
                ..List::default()
            },
            1,
        );
        todo.failed("Couldn't reach Gmail.".to_owned());
        assert!(!todo.retry);
        assert_eq!(todo.intent("note", "retry", 2), Do::Nothing);
        assert_eq!(todo.note.as_deref(), Some("Couldn't reach Gmail."));
        todo.read(build(&lines(vec![mail(14)]), &HashSet::new()), 3);
        assert_eq!(todo.note.as_deref(), Some("Couldn't reach Gmail."));
        todo.undo_failed(Undo::NotNow(14), "Couldn't undo that.".to_owned(), false);
        assert!(!todo.retry);
    }

    /// Spec 1049 frames A and C: the header says today's date in full, and the event card says
    /// when it starts as Home's Schedule does.
    #[test]
    fn the_header_date_and_the_event_start() {
        assert_eq!(
            long_day("2026-12-17").as_deref(),
            Some("Thursday 17 December")
        );
        assert_eq!(long_day("2026-02-30"), None);
        assert_eq!(long_day("today"), None);
        assert_eq!(in_minutes(45), "in 45 min");
        assert_eq!(in_minutes(90), "in 1 h 30 min");
        assert_eq!(
            in_minutes(60),
            "in 1 h 0 min",
            "an hour, as Home's duration says it"
        );
        let list = build(
            &Source {
                event: Some(event(None)),
                ..Source::default()
            },
            &HashSet::new(),
        );
        assert_eq!(list.rows[0].0.soon.as_deref(), Some("in 1 h 30 min"));
    }

    /// Spec 1049 frames A and C, AC-7: an event's "in 45 min" and the header's date never go
    /// stale: with an event To do reads again at the next minute, and at the day's end either
    /// way, whichever comes first; with neither, never by itself.
    #[test]
    fn to_do_reads_again_at_the_next_minute_and_at_the_day_s_end() {
        let at = 1_766_000_000_000; // 13:33:20 UTC; the next minute starts 40 s on.
        let next_minute = 1_766_000_040_000;
        let with_event = build(
            &Source {
                event: Some(event(None)),
                ..lines(vec![])
            },
            &HashSet::new(),
        );
        assert!(with_event.rows[0].0.soon.is_some());
        let tasks_only = build(&lines(vec![line(1, &[])]), &HashSet::new());
        let midnight = at + 10 * 3_600_000;
        assert_eq!(
            read_again_at(&with_event, at, Some(midnight)),
            Some(next_minute)
        );
        assert_eq!(read_again_at(&with_event, at, None), Some(next_minute));
        assert_eq!(
            read_again_at(&tasks_only, at, Some(midnight)),
            Some(midnight)
        );
        // A day ending sooner than the minute wins; one already past is not a time to read.
        assert_eq!(
            read_again_at(&with_event, at, Some(at + 5_000)),
            Some(at + 5_000)
        );
        assert_eq!(read_again_at(&tasks_only, at, Some(at)), None);
        assert_eq!(read_again_at(&tasks_only, at, None), None);
        // A mail row's age in minutes reads again at the next minute; one in hours does not.
        let mut mail_only = build(&lines(vec![mail(2)]), &HashSet::new());
        mail_only.rows[0].0.note = Some("12 min".to_owned());
        assert_eq!(read_again_at(&mail_only, at, None), Some(next_minute));
        mail_only.rows[0].0.note = Some("2 h".to_owned());
        assert_eq!(read_again_at(&mail_only, at, None), None);
        // Read on a minute's first millisecond: the next one, never now.
        assert_eq!(
            read_again_at(&with_event, next_minute, None),
            Some(next_minute + 60_000)
        );
    }

    /// Spec 1049 5.6 (design gate, review), AC-7: the offer's question fits at 360 pt and still
    /// names the issue: Rust sends "Close #350 in GitHub?", "Close ENG-42 in Linear?", "Close in
    /// Linear?" with no number, and the full question beside it for VoiceOver and the tooltip.
    #[test]
    fn the_offer_question_is_short() {
        assert_eq!(
            short_question("Close AndresHG/HyperMe#350 in GitHub too?"),
            "Close #350 in GitHub?"
        );
        assert_eq!(
            short_question("Close ENG-42 in Linear too?"),
            "Close ENG-42 in Linear?"
        );
        assert_eq!(
            short_question("Close this issue in Linear too?"),
            "Close in Linear?"
        );
        assert_eq!(short_question("Close it?"), "Close it?");
        // No number after '#', and a name with a space, are not references: no name is shown.
        assert_eq!(
            short_question("Close repo# in GitHub too?"),
            "Close in GitHub?"
        );
        assert_eq!(
            short_question("Close bug 7 in Linear too?"),
            "Close in Linear?"
        );
        let mut todo = todo_with(vec![line(1, &[])]);
        todo.offer = Some(Offer {
            task: 1,
            row_id: "task:1".to_owned(),
            question: "Close AndresHG/HyperMe#350 in GitHub too?".to_owned(),
            at_ms: 0,
            keyed: false,
        });
        let view = todo.offer_view(0).unwrap();
        assert_eq!(view.question, "Close #350 in GitHub?");
        assert_eq!(view.full, "Close AndresHG/HyperMe#350 in GitHub too?");
    }

    /// Spec 1049 5.6, AC-8: a later pull that stamps the same last message with a new time (a
    /// date HyperMe cannot read) is no new message: the thread hidden by Not now stays hidden.
    #[test]
    fn a_restamped_message_keeps_the_thread_hidden() {
        let was = mark("sam@example.com", "Lunch on Thursday?");
        let again = mark("sam@example.com", "Lunch on Thursday?");
        assert!(still_hidden((100, &was), Some((160, &again))));
    }

    /// Spec 1049 5.6, AC-8: a ticked GitHub row stays drawn done past its 600 ms while its offer
    /// shows, even when a read no longer has the task, so the offer is never under a folded row.
    #[test]
    fn a_ticked_row_stays_while_its_offer_shows() {
        let mut todo = todo_with(vec![github(1), line(2, &[])]);
        todo.selected = Some(0);
        let Do::Tick { n, .. } = todo.key(Key::Enter, 0) else {
            panic!("a tick");
        };
        todo.ticked(n, Some("Close it in GitHub too?".to_owned()), 100);
        let later = 100 + TICK_STAYS_MS + 1000;
        todo.read(build(&lines(vec![line(2, &[])]), &HashSet::new()), later);
        let rows = todo.rows(later);
        assert_eq!((rows[0].0.id.as_str(), rows[0].0.done), ("task:1", true));
        assert!(todo.offer_view(later).is_some());
    }

    /// Spec 1049 5.6, AC-8: a ⋯ menu whose mail row left with a read closes, though other rows
    /// stay.
    #[test]
    fn a_menu_closes_when_its_row_leaves_among_others() {
        let mut todo = todo_with(vec![mail(14), mail(15)]);
        assert_eq!(todo.intent("mail:14", "more", 0), Do::Draw);
        todo.read(build(&lines(vec![mail(15)]), &HashSet::new()), 10);
        assert_eq!(todo.menu, None);
    }

    /// Spec 1049 R-9 (review of slice 3, critic 2): a read that started before the newest read
    /// taken in, and ends after the panel opened again, is still dropped.
    #[test]
    fn an_older_read_ending_after_a_reopen_is_dropped() {
        let mut todo = Todo::default();
        let older = todo.next_read();
        let newer = todo.next_read();
        assert!(todo.newer_read(newer));
        todo.opened();
        assert!(!todo.newer_read(older));
    }

    /// Spec 1049 5.6, AC-8: while a Draft runs, ↵ waits on every row, Join included.
    #[test]
    fn enter_waits_on_any_row_while_a_draft_runs() {
        let mut todo = Todo::default();
        todo.read(
            build(
                &Source {
                    event: Some(event(Some("https://meet.example/abc"))),
                    lines: vec![mail(14)],
                    ..Source::default()
                },
                &HashSet::new(),
            ),
            0,
        );
        assert_eq!(todo.intent("mail:14", "draft", 0), Do::Draft(14));
        todo.selected = Some(0);
        assert_eq!(todo.key(Key::Enter, 10), Do::Nothing);
    }

    /// Spec 1049 5.6, AC-8: two rows ticked a moment apart both stay drawn done at their places,
    /// though the read after them has neither.
    #[test]
    fn two_ticks_both_stay_drawn_done() {
        let mut todo = todo_with(vec![line(1, &[]), line(2, &[]), line(3, &[])]);
        todo.selected = Some(0);
        let Do::Tick { n, .. } = todo.key(Key::Enter, 0) else {
            panic!("a tick");
        };
        todo.ticked(n, None, 0);
        todo.selected = Some(1);
        let Do::Tick { n, .. } = todo.key(Key::Enter, 50) else {
            panic!("a tick");
        };
        todo.ticked(n, None, 100);
        todo.read(build(&lines(vec![line(3, &[])]), &HashSet::new()), 150);
        let rows: Vec<_> = todo
            .rows(150)
            .into_iter()
            .map(|(r, _)| (r.id, r.done))
            .collect();
        assert_eq!(
            rows,
            [
                ("task:1".to_owned(), true),
                ("task:2".to_owned(), true),
                ("task:3".to_owned(), false)
            ]
        );
    }

    /// Spec 1049 5.6, R-11: the end of another task's Draft or Reply does not end the one that
    /// runs: ↵ and a click still wait.
    #[test]
    fn another_tasks_end_leaves_the_running_draft() {
        let mut todo = todo_with(vec![mail(14), mail(15)]);
        assert_eq!(todo.intent("mail:14", "draft", 0), Do::Draft(14));
        todo.settled(15);
        assert_eq!(todo.intent("mail:14", "draft", 10), Do::Nothing);
    }

    /// Spec 1049 5.6, AC-8: ⌘Z on one of two ticks takes back only that one; the other stays
    /// drawn done.
    #[test]
    fn undoing_one_tick_leaves_the_other_done() {
        let mut todo = todo_with(vec![line(1, &[]), line(2, &[])]);
        todo.selected = Some(0);
        let Do::Tick { n, .. } = todo.key(Key::Enter, 0) else {
            panic!("a tick");
        };
        todo.ticked(n, None, 0);
        todo.selected = Some(1);
        let Do::Tick { n, .. } = todo.key(Key::Enter, 50) else {
            panic!("a tick");
        };
        todo.ticked(n, None, 100);
        todo.undone(Undo::Tick(1));
        let done: Vec<_> = todo.rows(150).into_iter().map(|(r, _)| r.done).collect();
        assert_eq!(done, [false, true]);
    }

    /// Spec 1049 5.6, AC-8: ⌘Z on a tick takes its offer away with it, so a late Yes cannot close
    /// the issue of a task that is open again.
    #[test]
    fn an_untick_takes_its_offer_away() {
        let mut todo = todo_with(vec![github(1)]);
        todo.selected = Some(0);
        let Do::Tick { n, .. } = todo.key(Key::Enter, 0) else {
            panic!("a tick");
        };
        todo.ticked(n, Some("Close it in GitHub too?".to_owned()), 100);
        todo.undone(Undo::Tick(1));
        assert_eq!(todo.offer_view(200), None);
    }

    /// Spec 1049 5.6, AC-8: a tick's offer that came while the ⋯ menu showed is still there once
    /// the menu closes with no choice: closing the menu is no answer to the offer.
    #[test]
    fn closing_the_menu_keeps_an_offer_that_came_meanwhile() {
        let mut todo = todo_with(vec![github(1), mail(14)]);
        todo.selected = Some(0);
        let Do::Tick { n, .. } = todo.key(Key::Enter, 0) else {
            panic!("a tick");
        };
        assert_eq!(todo.intent("mail:14", "more", 10), Do::Draw);
        todo.ticked(n, Some("Close it in GitHub too?".to_owned()), 100);
        assert_eq!(todo.intent("mail:14", "menu_closed", 200), Do::Draw);
        assert!(todo.offer_view(200).is_some());
    }

    fn later(id: TaskId, back: &str) -> Line {
        Line {
            back: Some(back.to_owned()),
            ..line(id, &[])
        }
    }

    /// Specs/1293-meetings AC-25 (R-36): the items of meetings are one row apart, after what needs
    /// doing however much that is, and the count and "n more" leave them out.
    #[test]
    fn items_of_meetings_are_one_row_that_is_not_counted() {
        let mut src = Source {
            lines: (1..=12).map(|id| line(id, &[])).collect(),
            later: vec![later(21, "15:30")],
            ..Source::default()
        };
        let without = build(&src, &HashSet::new());
        src.from_meetings = 3;
        let list = build(&src, &HashSet::new());
        assert_eq!(ids(&list)[LIMIT..], [FROM_MEETINGS, "task:21"]);
        let row = &list.rows[LIMIT].0;
        assert_eq!(row.title, "From your meetings: 3 to accept");
        assert_eq!(row.actions, ["review"]);
        assert_eq!((list.count, list.more), (without.count, without.more));
        src.lines.clear();
        assert_eq!(build(&src, &HashSet::new()).count, 0);
    }

    /// Specs/1291-alerts AC-15 (R-30, R-32, R-34): what is put off sits last, in the order given,
    /// three rows with when each returns; the rest joins "n more in HyperMe", and the count leaves
    /// them all out. A put-off mail thread is a to-do there, so it can be ticked.
    #[test]
    fn put_off_to_dos_sit_last_and_are_not_counted() {
        let put_off_mail = Line {
            back: Some("Monday".to_owned()),
            ..mail(23)
        };
        let src = Source {
            lines: vec![mail(14), line(12, &[])],
            later: vec![
                later(21, "15:30"),
                later(22, "Thu 24, 09:00"),
                put_off_mail,
                later(24, "Mon 11 Jan"),
            ],
            ..Source::default()
        };
        // Not now on a thread does not hide the reminder the user asked for.
        let list = build(&src, &HashSet::from([23]));
        assert_eq!(
            ids(&list),
            ["task:12", "mail:14", "task:21", "task:22", "task:23"]
        );
        let back: Vec<_> = list.rows.iter().map(|(r, _)| r.back.as_deref()).collect();
        assert_eq!(
            back,
            [
                None,
                None,
                Some("15:30"),
                Some("Thu 24, 09:00"),
                Some("Monday")
            ]
        );
        assert_eq!(list.rows[4].0.sender.as_deref(), Some("Sam Rivera"));
        assert_eq!(list.rows[4].1, Target::Task(23));
        assert_eq!(list.count, 2);
        assert_eq!(list.more.as_deref(), Some("1 more in HyperMe"));
        // Both lists cut: one number for what HyperMe has more of.
        let many = Source {
            lines: (1..=12).map(|i| line(i, &[])).collect(),
            ..src
        };
        let list = build(&many, &HashSet::new());
        assert_eq!(list.rows.len(), LIMIT + LATER_LIMIT);
        assert_eq!(list.more.as_deref(), Some("3 more in HyperMe"));
    }

    /// Specs/1291-alerts AC-16 (R-33): one that is back is the first to-do, a mail thread too, even
    /// before an overdue one and after a Not now.
    #[test]
    fn a_to_do_that_is_back_is_the_first() {
        let returned = |l: Line| Line {
            returned: true,
            ..l
        };
        let src = Source {
            waiting: vec![wait("waiting:dictionary", WaitFrom::Dictionary)],
            lines: vec![
                returned(mail(14)),
                returned(line(13, &[])),
                line(12, &["overdue"]),
            ],
            ..Source::default()
        };
        assert_eq!(
            ids(&build(&src, &HashSet::from([14]))),
            ["waiting:dictionary", "mail:14", "task:13", "task:12"]
        );
    }

    /// Specs/1291-alerts AC-14 (R-20, R-31): "Remind me later" with the keys alone: ⇧↵ on a to-do,
    /// ⋯ on a mail thread and ↵ on a row below the line show the choices, with Bring back now only
    /// there; a choice puts the to-do off and ⌘Z takes it back.
    #[test]
    fn the_choices_open_by_key_and_undo() {
        let src = Source {
            lines: vec![line(12, &[]), mail(14)],
            later: vec![later(21, "15:30")],
            ..Source::default()
        };
        let mut todo = Todo::default();
        todo.read(build(&src, &HashSet::new()), 0);
        todo.selected = Some(0);
        assert_eq!(todo.key(Key::ShiftEnter, 0), Do::Draw);
        assert!(todo.menu_shown());
        let shown = todo.remind_view(0).unwrap();
        assert_eq!(
            (shown.row_id.as_str(), shown.bring_back),
            ("task:12", false)
        );
        // The menu has the keys: ↵ here never ticks the row.
        assert_eq!(todo.key(Key::Enter, 0), Do::Nothing);
        let remind = |task, action, value: Option<&str>| Do::Remind {
            tasks: vec![task],
            action,
            value: value.map(str::to_owned),
        };
        assert_eq!(
            todo.intent("task:12", "remind:2", 0),
            remind(12, "remind", Some("2"))
        );
        assert!(!todo.menu_shown());
        todo.put_off(12);
        assert_eq!(todo.key(Key::Undo, 0), Do::PutBack(12));
        todo.undone(Undo::PutOff(12));
        assert!(todo.undo.is_empty());

        assert_eq!(todo.intent("mail:14", "more", 0), Do::Draw);
        assert_eq!(todo.intent("mail:14", "remind", 0), Do::Draw);
        assert_eq!(
            (todo.menu.as_deref(), todo.remind.as_deref()),
            (None, Some("mail:14"))
        );
        assert_eq!(todo.intent("mail:14", "menu_closed", 0), Do::Draw);
        assert!(!todo.menu_shown());

        todo.selected = Some(2);
        assert_eq!(todo.key(Key::Enter, 0), Do::Draw);
        assert!(todo.remind_view(0).unwrap().bring_back);
        assert_eq!(
            todo.intent("task:21", "bring_back", 0),
            remind(21, "bring_back", None)
        );
        // Its circle still ticks it.
        assert!(matches!(
            todo.intent("task:21", "done", 0),
            Do::Tick { task: 21, .. }
        ));
    }

    /// Specs/1291-alerts AC-13, AC-14 (R-21): 6 asks for the field; its words go once while they are
    /// on their way, a refusal is said there and the field stays, and a day of the calendar goes as
    /// that day. Without the field a failure is the red line.
    #[test]
    fn the_field_takes_words_or_a_day() {
        let mut todo = todo_with(vec![line(12, &[])]);
        assert_eq!(todo.intent("task:12", "remind:6", 0), Do::Pick(12));
        assert!(!todo.pick_on(99, (String::new(), 0), 0), "a row that left");
        assert!(todo.pick_on(12, ("half a question".to_owned(), 4), 0));
        let Do::Remind { action, value, .. } = todo.pick_words("today at 1") else {
            panic!("put off");
        };
        assert_eq!(
            (action, value.as_deref()),
            ("remind_words", Some("today at 1"))
        );
        assert_eq!(todo.pick_words("today at 1"), Do::Nothing);
        todo.not_put_off(&[12], "That time has already passed".to_owned());
        let pick = todo.pick.clone().unwrap();
        assert_eq!(
            pick.refused.as_deref(),
            Some("That time has already passed")
        );
        assert_eq!(pick.kept, ("half a question".to_owned(), 4));
        assert_eq!(todo.note, None);
        assert_eq!(
            todo.intent("task:12", "day:2026-12-24", 0),
            Do::Remind {
                tasks: vec![12],
                action: "remind_day",
                value: Some("2026-12-24".to_owned())
            }
        );
        todo.pick = None;
        todo.not_put_off(&[12], "This task is already done or dropped".to_owned());
        assert!(todo.note.is_some());
    }

    /// Specs/1291-alerts AC-20, AC-22 (R-25): the panel opened from an alert asks for all its to-dos
    /// together, a row not drawn among them; the words and a day of the calendar are for all, a
    /// refusal stays in the field, and a row's own choice is for that row alone.
    #[test]
    fn the_field_takes_the_to_dos_of_an_alert() {
        let mut todo = todo_with(vec![line(12, &[])]);
        todo.asks_when(&[], 0);
        assert_eq!(todo.pick, None);
        todo.asks_when(&[(12, "Call Ana".to_owned())], 0);
        let pick = todo.pick.clone().unwrap();
        assert_eq!(pick.line, "When to remind you of Call Ana");
        assert_eq!((pick.row_id.as_str(), pick.tasks), ("task:12", vec![12]));

        let three = [(31, "One"), (12, "Two"), (32, "Three")].map(|(id, t)| (id, t.to_owned()));
        todo.asks_when(&three, 0);
        let pick = todo.pick.clone().unwrap();
        assert_eq!(
            (pick.line.as_str(), pick.row_id.as_str()),
            ("Put off 3 to-dos", "task:31")
        );
        let remind = |tasks, action, value: &str| Do::Remind {
            tasks,
            action,
            value: Some(value.to_owned()),
        };
        let all = vec![31, 12, 32];
        assert_eq!(
            todo.intent("task:31", "day:2026-12-24", 0),
            remind(all.clone(), "remind_day", "2026-12-24")
        );
        assert_eq!(
            todo.intent("task:12", "remind:2", 0),
            remind(vec![12], "remind", "2")
        );
        assert_eq!(
            todo.pick_words("jueves"),
            remind(all.clone(), "remind_words", "jueves")
        );
        todo.not_put_off(&all, "That time has already passed".to_owned());
        assert!(todo.pick.unwrap().refused.is_some());
    }
}
