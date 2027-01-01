//! The native quick panel's Dictations tab (spec 1049, sections 5.7 and 7.6, R-12, R-13): the
//! last ten dictations from the read Home's History uses, their rows, the selection, and what a
//! key or an intent does. Pure, so it builds and is tested on every platform; `quick_panel::mac`
//! reads the history, runs the commands Home uses (`home_copy`, `home_paste`, `home_retry`) and
//! draws the result.
//!
//! These rules lived in `QuickSheet.svelte` (R-14a): copy and paste again at `:220` and `:252`,
//! Retry at `:557`.

// Pure, and tested on every platform (R-16); outside macOS nothing but the tests calls it, since
// its callers are the `mac` glue.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::HashSet;

use crate::panel_todo::Key;
use crate::quick_panel::Row;

/// A dictation's id in the history.
pub type DictationId = i64;

/// The last this many dictations (5.7).
pub const LIMIT: usize = 10;
/// Dictations' line when it has none (spec 391 R-22).
pub const EMPTY: &str = "No dictations yet";
/// The red line when the history could not be read; Retry shows beside it.
pub const READ_FAILED: &str = "Couldn't read your dictations.";
/// A failed dictation's note while its retry runs.
pub const RETRYING: &str = "Retrying…";

/// One dictation as Dictations shows it, from Home's `ItemView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dictation {
    pub id: DictationId,
    /// Its local start, `09:42` ([`clock`]).
    pub at: String,
    /// Its text, only when it is done and has some: what a click copies.
    pub text: Option<String>,
    /// It failed: its line is its message, or "Failed".
    pub failed: bool,
    pub message: Option<String>,
    /// Its audio is kept, so Retry can be offered (spec 98 R-16).
    pub has_audio: bool,
}

/// A start time, Unix ms, as the row's note says it in the local `offset`: `09:42`.
pub fn clock(started_ms: i64, offset: time::UtcOffset) -> String {
    time::OffsetDateTime::from_unix_timestamp_nanos(i128::from(started_ms) * 1_000_000)
        .map(|t| t.to_offset(offset))
        .map_or_else(
            |_| String::new(),
            |t| format!("{:02}:{:02}", t.hour(), t.minute()),
        )
}

/// What the caller does after a key or an intent: the command Home uses (R-13), or only a new
/// model to draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Nothing,
    /// The model changed: draw it.
    Draw,
    /// `home_copy`; the caller answers with [`Dictations::copied`] or [`Dictations::failed`].
    Copy(DictationId),
    /// `home_paste` into the app in front now; the caller answers with [`Dictations::pasted`].
    Paste(DictationId),
    /// Home's History at this dictation, then the panel closes (R-12).
    History(DictationId),
    /// `home_retry`; on a refusal the caller answers with [`Dictations::retry_failed`].
    Retry(DictationId),
    /// Retry on the red line: the history is read again.
    Read,
}

/// Dictations' state while the panel shows: the last read, the selection (Rust's; hover is
/// Swift's), the retries running, and the red and quiet lines.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dictations {
    items: Vec<Dictation>,
    /// An index into the rows; `None` on open (5.4).
    pub selected: Option<usize>,
    /// The dictations whose retry runs: their note says [`RETRYING`] and Retry hides.
    retrying: HashSet<DictationId>,
    /// Numbers each read; the number of the newest read taken in.
    serial: u64,
    read_n: u64,
    /// The red line: why an action failed, or [`READ_FAILED`].
    pub note: Option<String>,
    /// The note is [`READ_FAILED`]: Retry shows beside it.
    pub retry: bool,
    /// The quiet line: "Copied", "Pasted", or Paste again's notice.
    pub info: Option<String>,
}

fn row_id(id: DictationId) -> String {
    format!("dictation:{id}")
}

impl Dictations {
    /// The rows, newest first (interface.md, "The model": a dictation row).
    pub fn rows(&self) -> Vec<Row> {
        self.items
            .iter()
            .map(|d| {
                let retrying = self.retrying.contains(&d.id);
                let title = if d.failed {
                    d.message
                        .clone()
                        .filter(|m| !m.is_empty())
                        .unwrap_or_else(|| "Failed".to_owned())
                } else {
                    d.text.clone().unwrap_or_default()
                };
                Row {
                    id: row_id(d.id),
                    kind: "dictation".to_owned(),
                    icon: "dictation".to_owned(),
                    title,
                    sender: None,
                    note: Some(if retrying {
                        RETRYING.to_owned()
                    } else {
                        d.at.clone()
                    }),
                    soon: None,
                    warn: d.failed,
                    actions: if d.failed && d.has_audio && !retrying {
                        vec!["retry".to_owned()]
                    } else {
                        Vec::new()
                    },
                    done: false,
                    back: None,
                }
            })
            .collect()
    }

    /// The selected row's id, for the model.
    pub fn selected_id(&self) -> Option<String> {
        self.selected
            .and_then(|i| self.items.get(i))
            .map(|d| row_id(d.id))
    }

    /// The selected dictation, for ⌘↑ (Q-8, [`crate::quick_panel::pop_out_to`]).
    pub fn selected_dictation(&self) -> Option<DictationId> {
        self.selected.and_then(|i| self.items.get(i)).map(|d| d.id)
    }

    /// A number for the read about to start ([`Dictations::newer_read`]).
    pub fn next_read(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }

    /// Whether read `n` is newer than every read taken in so far; if so it is the newest now.
    pub fn newer_read(&mut self, n: u64) -> bool {
        if n <= self.read_n {
            return false;
        }
        self.read_n = n;
        true
    }

    /// A new read, at most [`LIMIT`], or `None` when the history could not be read: the
    /// selection stays at the same place, clamped (5.4).
    pub fn read(&mut self, items: Option<Vec<Dictation>>) {
        let Some(mut items) = items else {
            self.note = Some(READ_FAILED.to_owned());
            self.retry = true;
            return;
        };
        if self.retry {
            self.note = None;
            self.retry = false;
        }
        // A retry is forgotten once its dictation is done or gone, whether or not its end came
        // (review of PR 1143): it never says "Retrying…" for ever.
        self.retrying
            .retain(|id| items.iter().any(|d| d.id == *id && d.text.is_none()));
        items.truncate(LIMIT);
        self.items = items;
        self.selected = match (self.selected, self.items.len()) {
            (_, 0) | (None, _) => None,
            (Some(i), n) => Some(i.min(n - 1)),
        };
    }

    /// The dictations whose text `has` what was forgotten go, before the next read (spec 12 R-130).
    pub fn forget(&mut self, has: &dyn Fn(&str) -> bool) {
        let before = self.items.len();
        self.items.retain(|d| !d.text.as_deref().is_some_and(has));
        if self.items.len() < before {
            self.selected = None;
        }
    }

    /// A new opening of the panel: nothing selected, no line; the last read's rows and the
    /// retries running stay until this opening's read.
    pub fn opened(&mut self) {
        self.selected = None;
        self.note = None;
        self.retry = false;
        self.info = None;
    }

    /// The tab was switched to: nothing selected, as the web sheet's `show`.
    pub fn shown(&mut self) {
        self.selected = None;
        self.info = None;
    }

    /// The dictation at `index`'s copy (or paste), when it has text; a failed one has none.
    fn copy_at(&self, index: usize, paste: bool) -> Act {
        match self.items.get(index) {
            Some(d) if d.text.is_some() && paste => Act::Paste(d.id),
            Some(d) if d.text.is_some() => Act::Copy(d.id),
            Some(_) => Act::Draw,
            None => Act::Nothing,
        }
    }

    /// A key on Dictations (5.4, 5.7): ↑ ↓ select as To do's; ↵ copies the selected one, as a
    /// click does; ⌘↵ pastes it again. ⇧↵ and ⌘Z do nothing here.
    pub fn key(&mut self, key: Key) -> Act {
        let n = self.items.len();
        match key {
            Key::Up | Key::Down => {
                let down = key == Key::Down;
                self.selected = match (n, self.selected, down) {
                    (0, _, _) => None,
                    (_, None, true) => Some(0),
                    (_, None, false) => Some(n - 1),
                    (_, Some(i), true) => Some((i + 1).min(n - 1)),
                    (_, Some(i), false) => Some(i.saturating_sub(1)),
                };
                Act::Draw
            }
            Key::Enter | Key::CmdEnter => match self.selected {
                Some(i) => self.copy_at(i, key == Key::CmdEnter),
                None => Act::Nothing,
            },
            Key::ShiftEnter | Key::Undo => Act::Nothing,
        }
    }

    /// An intent from Swift (interface.md, "Intents"): `copy` (a click on a row's body, R-12),
    /// `history` (its double-click, after the first click's `copy`), `retry` (a failed row's
    /// Retry), and `retry` on the note while the history could not be read. A click selects
    /// its row.
    pub fn intent(&mut self, row_id: &str, action: &str) -> Act {
        if row_id == "note" {
            return if action == "retry" && self.retry {
                self.note = None;
                self.retry = false;
                Act::Read
            } else {
                Act::Nothing
            };
        }
        let Some((index, d)) = self
            .items
            .iter()
            .enumerate()
            .find(|(_, d)| self::row_id(d.id) == row_id)
        else {
            return Act::Nothing;
        };
        let (id, retryable) = (d.id, d.failed && d.has_audio);
        match action {
            "copy" => {
                self.selected = Some(index);
                self.copy_at(index, false)
            }
            "history" => {
                self.selected = Some(index);
                Act::History(id)
            }
            "retry" if retryable && !self.retrying.contains(&id) => {
                self.retrying.insert(id);
                self.note = None;
                self.info = None;
                Act::Retry(id)
            }
            _ => Act::Nothing,
        }
    }

    /// The copy went through: the quiet line says so.
    pub fn copied(&mut self) {
        self.note = None;
        self.retry = false;
        self.info = Some("Copied".to_owned());
    }

    /// Paste again went through: "Pasted", or its notice when it only copied.
    pub fn pasted(&mut self, pasted: bool, notice: Option<String>) {
        self.note = None;
        self.retry = false;
        self.info = Some(match (pasted, notice) {
            (true, _) => "Pasted".to_owned(),
            (false, Some(notice)) => notice,
            (false, None) => "Copied".to_owned(),
        });
    }

    /// An action failed: its reason is the red line.
    pub fn failed(&mut self, why: String) {
        self.note = Some(why);
        self.retry = false;
        self.info = None;
    }

    /// The retry of `id` was refused (a dictation runs): Retry shows again, and why is the red
    /// line.
    pub fn retry_failed(&mut self, id: DictationId, why: String) {
        self.retrying.remove(&id);
        self.failed(why);
    }

    /// A retry moved on (`home://retry`, from the panel or from Home): while it works its row
    /// says [`RETRYING`]; once it ended the row is as the next read finds it.
    pub fn retry_moved(&mut self, id: DictationId, working: bool) {
        if working {
            self.retrying.insert(id);
        } else {
            self.retrying.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn done(id: DictationId, text: &str) -> Dictation {
        Dictation {
            id,
            at: "09:42".to_owned(),
            text: Some(text.to_owned()),
            failed: false,
            message: None,
            has_audio: true,
        }
    }

    fn failed(id: DictationId, message: Option<&str>) -> Dictation {
        Dictation {
            id,
            at: "09:40".to_owned(),
            text: None,
            failed: true,
            message: message.map(str::to_owned),
            has_audio: true,
        }
    }

    fn with(items: Vec<Dictation>) -> Dictations {
        let mut d = Dictations::default();
        d.read(Some(items));
        d
    }

    /// Spec 1049 5.7, AC-7: the last ten, each one line with its time; a failed one says its
    /// message (or "Failed") as a warning with Retry, which hides while its retry runs, from the
    /// panel or from Home.
    #[test]
    fn the_last_ten_each_with_its_time_and_a_failed_one_with_retry() {
        let mut d = with((1..=12).map(|i| done(i, "hello")).collect());
        assert_eq!(d.rows().len(), LIMIT);
        d.read(Some(vec![
            done(41, "Lunch at noon"),
            failed(40, Some("No connection")),
            failed(39, None),
        ]));
        let rows = d.rows();
        assert_eq!(
            (
                rows[0].id.as_str(),
                rows[0].kind.as_str(),
                rows[0].icon.as_str()
            ),
            ("dictation:41", "dictation", "dictation")
        );
        assert_eq!(rows[0].title, "Lunch at noon");
        assert_eq!(rows[0].note.as_deref(), Some("09:42"));
        assert!(!rows[0].warn && rows[0].actions.is_empty());
        assert_eq!(rows[1].title, "No connection");
        assert_eq!(rows[2].title, "Failed");
        assert!(rows[1].warn);
        assert_eq!(rows[1].actions, ["retry"]);
        assert_eq!(d.intent("dictation:40", "retry"), Act::Retry(40));
        let rows = d.rows();
        assert_eq!(rows[1].note.as_deref(), Some(RETRYING));
        assert!(rows[1].actions.is_empty());
        // A second Retry while it runs does nothing; when it ends Retry is back.
        assert_eq!(d.intent("dictation:40", "retry"), Act::Nothing);
        d.retry_moved(40, false);
        assert_eq!(d.rows()[1].actions, ["retry"]);
        d.retry_moved(39, true);
        assert_eq!(d.rows()[2].note.as_deref(), Some(RETRYING));
    }

    /// Spec 1049 R-12, AC-7: a click copies at once and selects its row; a double-click (the
    /// first click's `copy`, then `history`) also opens History at it; a click on a failed one
    /// only selects it, since it has no text.
    #[test]
    fn a_click_copies_and_a_double_click_opens_history() {
        let mut d = with(vec![done(41, "a"), done(42, "b"), failed(40, None)]);
        assert_eq!(d.intent("dictation:42", "copy"), Act::Copy(42));
        assert_eq!(d.selected_id().as_deref(), Some("dictation:42"));
        assert_eq!(d.intent("dictation:42", "history"), Act::History(42));
        assert_eq!(d.intent("dictation:40", "copy"), Act::Draw);
        assert_eq!(d.selected, Some(2));
        assert_eq!(d.intent("dictation:99", "copy"), Act::Nothing);
        assert_eq!(d.intent("dictation:41", "retry"), Act::Nothing);
    }

    /// Spec 1049 5.7, AC-7: ↓ ↑ select as To do's (none on open, ↓ the first, ↑ the last,
    /// clamped); ↵ copies the selected one and ⌘↵ pastes it again; with nothing selected
    /// nothing happens; ⇧↵ and ⌘Z do nothing on Dictations.
    #[test]
    fn keys_select_copy_and_paste_again() {
        let mut d = with(vec![done(41, "a"), done(42, "b")]);
        assert_eq!(d.key(Key::Enter), Act::Nothing);
        assert_eq!(d.key(Key::Up), Act::Draw);
        assert_eq!(d.selected, Some(1));
        d.selected = None;
        d.key(Key::Down);
        d.key(Key::Up);
        assert_eq!(d.selected, Some(0));
        assert_eq!(d.key(Key::Enter), Act::Copy(41));
        d.key(Key::Down);
        d.key(Key::Down);
        assert_eq!(d.selected, Some(1));
        assert_eq!(d.key(Key::CmdEnter), Act::Paste(42));
        assert_eq!(d.key(Key::ShiftEnter), Act::Nothing);
        assert_eq!(d.key(Key::Undo), Act::Nothing);
        // A new read keeps the place, clamped.
        d.read(Some(vec![done(43, "c")]));
        assert_eq!(d.selected, Some(0));
        d.opened();
        assert_eq!(d.selected, None);
    }

    /// Spec 1049 5.7 (the web sheet's `say`): the quiet line says "Copied", "Pasted", or Paste
    /// again's own notice; a failure is the red line instead.
    #[test]
    fn the_quiet_line_says_what_happened() {
        let mut d = with(vec![done(41, "a")]);
        d.copied();
        assert_eq!(d.info.as_deref(), Some("Copied"));
        d.pasted(true, None);
        assert_eq!(d.info.as_deref(), Some("Pasted"));
        let notice = "Copied: there was no app to paste into";
        d.pasted(false, Some(notice.to_owned()));
        assert_eq!(d.info.as_deref(), Some(notice));
        d.failed("This dictation is gone".to_owned());
        assert_eq!(
            (d.info.as_deref(), d.note.as_deref()),
            (None, Some("This dictation is gone"))
        );
    }

    /// Spec 1049 7.6 (`QuickSheet.svelte:561`): a history that could not be read says so with
    /// Retry, which reads it again; the next read that works takes the line away. A refused
    /// retry of a dictation says why and offers Retry again.
    #[test]
    fn a_failed_read_says_so_with_retry() {
        let mut d = with(vec![done(41, "a"), failed(40, None)]);
        d.read(None);
        assert_eq!((d.note.as_deref(), d.retry), (Some(READ_FAILED), true));
        assert_eq!(d.rows().len(), 2);
        assert_eq!(d.intent("note", "retry"), Act::Read);
        assert_eq!(d.intent("note", "retry"), Act::Nothing);
        d.read(None);
        d.read(Some(vec![failed(40, None)]));
        assert_eq!((d.note.as_deref(), d.retry), (None, false));
        d.intent("dictation:40", "retry");
        d.retry_failed(40, "A dictation is running".to_owned());
        assert_eq!(d.rows()[0].actions, ["retry"]);
        assert_eq!(d.note.as_deref(), Some("A dictation is running"));
    }

    /// Spec 1049 interface.md (Swift never formats a time): the note is the local `HH:MM`.
    #[test]
    fn the_time_is_local_hours_and_minutes() {
        // 2026-12-17 08:42:10 UTC.
        let at = 1_797_496_930_000;
        let plus_one = time::UtcOffset::from_hms(1, 0, 0).unwrap();
        assert_eq!(clock(at, plus_one), "09:42");
        assert_eq!(clock(at, time::UtcOffset::UTC), "08:42");
    }

    /// Spec 1049 5.7, AC-7 (review of PR 1143): a retry whose end never came (its events out of
    /// order, or no end event) never keeps "Retrying…" for ever: a read that finds the
    /// dictation done, or gone, forgets the retry; one still failed keeps it.
    #[test]
    fn a_read_forgets_the_retries_of_dictations_done_or_gone() {
        let mut d = with(vec![failed(41, None), failed(40, None), failed(39, None)]);
        for id in [41, 40, 39] {
            d.retry_moved(id, true);
        }
        d.read(Some(vec![done(41, "Lunch at noon"), failed(40, None)]));
        // 39 is gone; were it back failed, its row would offer Retry again.
        d.read(Some(vec![
            done(41, "Lunch at noon"),
            failed(40, None),
            failed(39, None),
        ]));
        let rows = d.rows();
        assert_eq!(rows[0].note.as_deref(), Some("09:42"));
        assert_eq!(rows[1].note.as_deref(), Some(RETRYING));
        assert_eq!(rows[2].actions, ["retry"]);
    }

    /// Spec 1049 R-9 (review of slice 3): a read that started earlier but ended later is
    /// dropped.
    #[test]
    fn only_the_newest_read_is_taken() {
        let mut d = Dictations::default();
        let first = d.next_read();
        let second = d.next_read();
        assert!(second > first, "each read gets a newer number");
        assert!(d.newer_read(second));
        assert!(!d.newer_read(first));
    }
}
