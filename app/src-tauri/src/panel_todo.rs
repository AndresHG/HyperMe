//! The native quick panel's To do tab (spec 1049, sections 5.4, 5.6, 5.7 and 7.6): its rows from
//! the reads Home uses, their order and limit, the selection, the GitHub offer's rules, the undo
//! stack, and what a key or an intent does. Pure, so it builds and is tested on every platform;
//! `quick_panel::mac` reads the stores, runs the commands Home uses (R-13) and draws the result.
//!
//! These rules lived in `QuickSheet.svelte` (R-14a): selection at `:54`, `:184` and `:255`, the
//! offer's arm and held key at `:75`, `:78`, `:177` and `:247`, the undo stack at `:56` and
//! `:194`.

use std::collections::HashSet;

use crate::quick_panel::{Offer as OfferView, Row};

/// A task's id in the task store.
pub type TaskId = i64;

/// At most this many rows that need doing (5.7): waiting items, tasks and mail threads.
pub const LIMIT: usize = 10;
/// ↵ answers the GitHub offer only once it has been on screen this long (5.6, `OFFER_ARM_MS`).
pub const OFFER_ARM_MS: u64 = 400;
/// A ticked row stays this long, while ⌘Z can undo it, then folds into "n done" (5.6).
pub const TICK_STAYS_MS: u64 = 600;
/// To do's line when it has nothing (5.7).
pub const EMPTY: &str = "Nothing to do yet. Ask \"Hyper, add a task …\"";

/// The next event today, as Home's Today lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub title: String,
    /// Its local start, `09:30`.
    pub start: String,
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
}

/// One read of what To do shows (R-9): the next event, what waits, today's lines in Home's
/// order (not cut), and today's done count.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Source {
    pub event: Option<Event>,
    pub waiting: Vec<Wait>,
    pub lines: Vec<Line>,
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
}

fn row(id: String, kind: &str, icon: &str, title: &str, actions: &[&str]) -> Row {
    Row {
        id,
        kind: kind.to_owned(),
        icon: icon.to_owned(),
        title: title.to_owned(),
        sender: None,
        note: None,
        actions: actions.iter().map(|a| (*a).to_owned()).collect(),
        done: false,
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
pub fn build(src: &Source, hidden: &HashSet<TaskId>) -> List {
    let waiting = src.waiting.iter().map(|w| {
        let icon = match w.from {
            WaitFrom::Connector => "approval",
            WaitFrom::StaleTask => "rolled",
            WaitFrom::Dictionary => "dictionary",
            WaitFrom::Proposals => "proposals",
        };
        let mut r = row(w.id.clone(), "waiting", icon, &w.summary, &["review"]);
        if w.from == WaitFrom::Connector {
            r.note = Some("Needs your OK".to_owned());
        }
        (r, Target::Waiting(w.id.clone()))
    });
    let task = |l: &Line| {
        let mut r = row(
            format!("task:{}", l.id),
            "task",
            task_icon(&l.source),
            &l.title,
            &["done"],
        );
        r.note = task_note(&l.marks);
        (r, Target::Task(l.id))
    };
    let tasks = src.lines.iter().filter(|l| !l.reply);
    let mail = src
        .lines
        .iter()
        .filter(|l| l.reply && !hidden.contains(&l.id))
        .map(|l| {
            let mut r = row(
                format!("mail:{}", l.id),
                "mail",
                "mail",
                &l.title,
                &["reply", "draft", "more"],
            );
            r.sender = l.sender.clone();
            (r, Target::Mail(l.id))
        });
    let needs: Vec<(Row, Target)> = waiting
        .chain(tasks.clone().filter(|l| pressing(l)).map(task))
        .chain(tasks.filter(|l| !pressing(l)).map(task))
        .chain(mail)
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
            (r, Target::Event(e.link.clone()))
        })
        .collect();
    rows.extend(needs.into_iter().take(LIMIT));
    List {
        rows,
        more: (total > LIMIT).then(|| format!("{} more in HyperMe", total - LIMIT)),
        done_line: (src.done_today > 0).then(|| format!("{} done", src.done_today)),
        count: u32::try_from(total).unwrap_or(u32::MAX),
    }
}

/// Whether a mail thread hidden by Not now stays hidden (5.6, AC-8): until a message newer than
/// the one it was hidden at (`hidden_at`, the thread's last message then, Unix seconds) arrives.
/// A thread no longer in the mail cache stays hidden.
pub fn still_hidden(hidden_at: i64, received_now: Option<i64>) -> bool {
    received_now.is_none_or(|now| now <= hidden_at)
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
}

/// A row ticked done that stays on screen for [`TICK_STAYS_MS`], or while its offer shows.
#[derive(Debug, Clone, PartialEq)]
struct Ticked {
    row: Row,
    target: Target,
    index: usize,
    at_ms: u64,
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
    /// ⇧↵: a mail row's ⋯ menu.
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
    /// `tasks_act done`; the caller answers with [`Todo::ticked`] or [`Todo::failed`].
    Tick(TaskId),
    /// `tasks_act undone`; the caller answers with [`Todo::undone`] on success.
    Untick(TaskId),
    /// `tasks_open_meeting` with the event's address.
    Join(String),
    /// `sheet_review` on the waiting item with this row id.
    Review(String),
    /// `tasks_draft` (R-11).
    Draft(TaskId),
    /// `tasks_reply`.
    Reply(TaskId),
    /// Summarise in Chat (⋯).
    Summarise(TaskId),
    /// Open in HyperMe at this task (⋯).
    Open(TaskId),
    /// "n more in HyperMe": Home at To do's place (`sheet_pop_out`).
    PopOut,
    /// Not now (⋯): the thread is hidden until a new message; the caller answers with
    /// [`Todo::hid`] on success.
    NotNow(TaskId),
    /// ⌘Z on a Not now: the row shows again; [`Todo::undone`] on success.
    Unhide(TaskId),
    /// The offer's answer: `tasks_close_at_source(task, close)`.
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
    pub undo: Vec<Undo>,
    ticked: Vec<Ticked>,
    /// A tick runs: ↵ waits, and a key now makes its offer click-only.
    acting: bool,
    keyed_while_acting: bool,
    /// The red line under the rows: why an action failed.
    pub note: Option<String>,
}

impl Todo {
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

    /// A new read: the selection stays at the same place in the list, clamped to its last row
    /// (5.4, `QuickSheet.svelte:184`); a ⋯ menu whose row left closes; ticked rows that folded
    /// are forgotten.
    pub fn read(&mut self, list: List, now_ms: u64) {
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
        if let Some(menu) = &self.menu
            && !rows.iter().any(|(r, _)| &r.id == menu)
        {
            self.menu = None;
        }
    }

    /// The selected row's id, for the model.
    pub fn selected_id(&self, now_ms: u64) -> Option<String> {
        let rows = self.rows(now_ms);
        self.selected
            .and_then(|i| rows.get(i))
            .map(|(r, _)| r.id.clone())
    }

    /// The offer as the model carries it, with whether ↵ answers it now.
    pub fn offer_view(&self, now_ms: u64) -> Option<OfferView> {
        self.offer.as_ref().map(|o| OfferView {
            row_id: o.row_id.clone(),
            question: o.question.clone(),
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

    /// A new opening of the panel: nothing selected, no offer, menu, undo or ticked row; the last
    /// read's rows stay until this opening's read replaces them.
    pub fn opened(&mut self) {
        *self = Todo {
            list: std::mem::take(&mut self.list),
            ..Todo::default()
        };
    }

    /// The tab was switched or the panel opened: nothing selected, no offer, no menu (as the web
    /// sheet's `show`). The offer is left unanswered, so the issue stays open.
    pub fn shown(&mut self) {
        self.selected = None;
        self.offer = None;
        self.menu = None;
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

    fn main_action(&mut self, row: &Row, target: &Target) -> Do {
        match target {
            Target::Event(Some(link)) => Do::Join(link.clone()),
            Target::Event(None) => Do::Nothing,
            Target::Waiting(id) => Do::Review(id.clone()),
            Target::Task(id) if !row.done => self.tick(*id),
            Target::Task(_) => Do::Nothing,
            Target::Mail(id) => Do::Draft(*id),
        }
    }

    fn tick(&mut self, id: TaskId) -> Do {
        if self.acting {
            return Do::Nothing;
        }
        self.acting = true;
        self.keyed_while_acting = false;
        Do::Tick(id)
    }

    /// A key on To do at `now_ms` (5.4, 5.6, 7.6). While the offer shows, ↵ answers it only when
    /// armed and an early ↵ is swallowed; any other key leaves it unanswered and does its own job.
    pub fn key(&mut self, key: Key, now_ms: u64) -> Do {
        if self.acting {
            self.keyed_while_acting = true;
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
        let selected = self.selected.and_then(|i| rows.get(i)).cloned();
        match (key, selected) {
            (Key::Up | Key::Down, _) => {
                self.step(key == Key::Down, now_ms);
                Do::Draw
            }
            (Key::Undo, _) => self.undo_last(),
            (Key::Enter, Some(_)) if self.acting => Do::Nothing,
            (Key::Enter, Some((row, target))) => self.main_action(&row, &target),
            (Key::CmdEnter, Some((_, Target::Mail(id)))) => Do::Reply(id),
            (Key::ShiftEnter, Some((row, Target::Mail(_)))) => {
                self.menu = Some(row.id);
                Do::Draw
            }
            _ => Do::Draw,
        }
    }

    fn undo_last(&self) -> Do {
        match self.undo.last() {
            Some(Undo::Tick(id)) => Do::Untick(*id),
            Some(Undo::NotNow(id)) => Do::Unhide(*id),
            None => Do::Draw,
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
                return Do::Draw;
            }
            _ => {}
        }
        if row_id == "more" {
            return if action == "open" {
                Do::PopOut
            } else {
                Do::Nothing
            };
        }
        let rows = self.rows(now_ms);
        let Some((row, target)) = rows.into_iter().find(|(r, _)| r.id == row_id) else {
            return Do::Nothing;
        };
        self.offer = None;
        self.menu = None;
        match (action, &target) {
            ("done", Target::Task(_))
            | ("join", Target::Event(_))
            | ("review", Target::Waiting(_)) => self.main_action(&row, &target),
            ("draft", Target::Mail(id)) => Do::Draft(*id),
            ("reply", Target::Mail(id)) => Do::Reply(*id),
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

    /// The tick of `task` went through at `now_ms`, with the offer to close it at its source if
    /// it has one: the row stays drawn done (5.6), ⌘Z can take it back, and the offer is
    /// click-only when a key came while the tick ran.
    pub fn ticked(&mut self, task: TaskId, question: Option<String>, now_ms: u64) {
        let rows = self.rows(now_ms);
        let id = format!("task:{task}");
        if let Some(index) = rows.iter().position(|(r, _)| r.id == id) {
            let (mut row, target) = rows[index].clone();
            row.done = true;
            self.ticked.retain(|t| t.row.id != id);
            self.ticked.push(Ticked {
                row,
                target,
                index,
                at_ms: now_ms,
            });
        }
        self.undo.push(Undo::Tick(task));
        self.offer = question.map(|question| Offer {
            task,
            row_id: id,
            question,
            at_ms: now_ms,
            keyed: self.keyed_while_acting,
        });
        self.acting = false;
        self.keyed_while_acting = false;
        self.note = None;
    }

    /// An action failed: its reason is the red line, and ↵ works again.
    pub fn failed(&mut self, why: String) {
        self.acting = false;
        self.keyed_while_acting = false;
        self.note = Some(why);
    }

    /// The newest undo went through: it leaves the stack; an untick also drops its row's stay
    /// and offer (the task is open again, so a late yes cannot close it).
    pub fn undone(&mut self) {
        if let Some(Undo::Tick(task)) = self.undo.pop() {
            let id = format!("task:{task}");
            self.ticked.retain(|t| t.row.id != id);
            if self.offer.as_ref().is_some_and(|o| o.task == task) {
                self.offer = None;
            }
        }
        self.note = None;
    }

    /// Not now on `task` went through: ⌘Z can bring the row back.
    pub fn hid(&mut self, task: TaskId) {
        self.undo.push(Undo::NotNow(task));
        self.note = None;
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

    fn line(id: TaskId, marks: &[&str]) -> Line {
        Line {
            id,
            title: format!("Task {id}"),
            marks: marks.iter().map(|m| (*m).to_owned()).collect(),
            reply: false,
            source: "you".to_owned(),
            sender: None,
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
    }

    /// Spec 1049 5.6, 5.7: each kind of row carries its icon, note and buttons: Join only with a
    /// link, Review on a waiting item, the circle on a task, Reply, Draft and ⋯ (5.6's order) on a mail row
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
        let done = || "done".to_owned();
        assert_eq!(
            r,
            [
                ("event", "calendar", Some("09:30"), String::new(), None),
                ("waiting", "approval", Some("Needs your OK"), review(), None),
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
        assert!(still_hidden(100, Some(100)));
        assert!(still_hidden(100, Some(99)));
        assert!(still_hidden(100, None));
        assert!(!still_hidden(100, Some(101)));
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
    /// Draft); ⌘↵ is a mail row's Reply and ⇧↵ opens its ⋯ menu; neither does anything on a task.
    #[test]
    fn enter_does_each_rows_main_action() {
        let src = Source {
            event: Some(event(Some("https://meet.example/abc"))),
            waiting: vec![wait("waiting:dictionary", WaitFrom::Dictionary)],
            lines: vec![line(12, &[]), mail(14)],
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
        assert_eq!(todo.key(Key::CmdEnter, 0), Do::Reply(14));
        assert_eq!(todo.key(Key::ShiftEnter, 0), Do::Draw);
        assert_eq!(todo.menu.as_deref(), Some("mail:14"));
        todo.selected = Some(2);
        assert_eq!(todo.key(Key::CmdEnter, 0), Do::Draw);
        assert_eq!(todo.key(Key::ShiftEnter, 0), Do::Draw);
        assert_eq!(todo.key(Key::Enter, 0), Do::Tick(12));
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
        assert_eq!(todo.key(Key::Enter, 0), Do::Tick(1));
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
        todo.undone();
        assert!(todo.undo.is_empty());
        assert_eq!(todo.key(Key::Undo, 1700), Do::Draw);
    }

    /// Spec 1049 5.6: a tick that failed shows why in the red line and lets ↵ act again.
    #[test]
    fn a_failed_tick_says_why() {
        let mut todo = todo_with(vec![line(1, &[])]);
        todo.selected = Some(0);
        assert_eq!(todo.key(Key::Enter, 0), Do::Tick(1));
        todo.failed("This task is already done or dropped".to_owned());
        assert_eq!(
            todo.note.as_deref(),
            Some("This task is already done or dropped")
        );
        assert!(todo.undo.is_empty());
        assert_eq!(todo.key(Key::Enter, 0), Do::Tick(1));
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
        todo.undone();
        assert!(todo.undo.is_empty());
        todo.menu = Some("mail:14".to_owned());
        assert_eq!(todo.intent("mail:14", "menu_closed", 0), Do::Draw);
        assert_eq!(todo.menu, None);
        assert_eq!(todo.intent("more", "open", 0), Do::PopOut);
        assert_eq!(todo.intent("more", "done", 0), Do::Nothing);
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
        assert_eq!(todo.intent("mail:14", "reply", 0), Do::Reply(14));
        assert_eq!(todo.intent("task:12", "draft", 0), Do::Draw);
        assert_eq!(todo.intent("task:12", "done", 0), Do::Tick(12));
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
}
