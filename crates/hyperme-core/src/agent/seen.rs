//! What the reads of one request found, for its answer (specs/922-hyper-agent, R-14, R-21): one
//! numbered list of marks, whatever was read, and what could not be.

use std::sync::{Mutex, PoisonError};

use super::calendar::Unread;
use super::label::Used;
use super::todos::TODOS;
use crate::sync;

/// Left of a read's characters for what is said around the list.
pub(super) const AROUND: usize = 600;

/// The longest title kept and sent, so one never takes the place of the items after it.
const TITLE_LIMIT: usize = 200;

/// The letters of the marks: an event, a mail, a to-do.
const LETTERS: [char; 3] = ['e', 'm', 't'];

/// What the reads of one request found, for the answer.
#[derive(Debug, Default)]
pub struct Seen(Mutex<Found>);

#[derive(Debug, Default)]
pub(super) struct Found {
    /// Each item given to the model, once; its mark has its place here, from 1, whatever it is.
    pub(super) items: Vec<Used>,
    /// A calendar answered.
    pub(super) answered: bool,
    /// The reads of each account that did not end well. One starts here and leaves when
    /// it succeeds, or another for the same words that covers its days.
    pub(super) unread: Vec<Unread>,
    /// An event came without what an event needs.
    pub(super) unreadable: bool,
    /// A list was longer than what was read or sent.
    pub(super) part: bool,
    /// There were more to-dos than were sent.
    pub(super) more_todos: bool,
}

impl Found {
    fn place(&self, item: &Used) -> Option<usize> {
        let same = |known: &Used| (&known.source, &known.id) == (&item.source, &item.id);
        self.items.iter().position(same)
    }

    /// The number of the mark of `item`, the one it has when it was given before.
    pub(super) fn number(&self, item: &Used) -> usize {
        self.place(item).unwrap_or(self.items.len()) + 1
    }

    /// The model gets `item`, under its [`number`](Self::number).
    pub(super) fn give(&mut self, item: Used) {
        if self.place(&item).is_none() {
            self.items.push(item);
        }
    }
}

impl Seen {
    pub(super) fn found(&self) -> std::sync::MutexGuard<'_, Found> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The accounts that could not be read, or whose read was cut short, each once.
    pub fn failed(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for unread in &self.found().unread {
            if !names.contains(&unread.account) {
                names.push(unread.account.clone());
            }
        }
        names
    }

    /// Whether the calendars were read and held no event.
    pub fn nothing(&self) -> bool {
        let found = self.found();
        found.answered && found.items.iter().all(|item| item.source == TODOS)
    }

    /// Whether some event could not be read (R-14).
    pub fn unreadable(&self) -> bool {
        self.found().unreadable
    }

    /// Whether a read gave only part of a list (R-14).
    pub fn part(&self) -> bool {
        self.found().part
    }

    /// Whether a read gave only part of the to-dos (R-14).
    pub fn more_todos(&self) -> bool {
        self.found().more_todos
    }

    /// `text` without the marks the model wrote (`[e2]`, `[t3]`), and the items they name, each once and
    /// in the order of the text. A mark that names nothing read goes too.
    pub fn used(&self, text: &str) -> (String, Vec<Used>) {
        let found = self.found();
        let mut out = String::with_capacity(text.len());
        let mut used: Vec<Used> = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find('[') {
            let marks = rest[at + 1..]
                .split_once(']')
                .and_then(|(inside, after)| marks(inside).map(|marks| (marks, after)));
            let Some((marks, after)) = marks else {
                out.push_str(&rest[..=at]);
                rest = &rest[at + 1..];
                continue;
            };
            out.push_str(rest[..at].trim_end_matches(' '));
            for item in marks
                .into_iter()
                .filter_map(|n| found.items.get(n.checked_sub(1)?))
            {
                if !used.contains(item) {
                    used.push(item.clone());
                }
            }
            rest = after;
        }
        out.push_str(rest);
        (out.trim().to_owned(), used)
    }
}

/// `text`, an answer cut anywhere, without the mark it was cut in: `[`, `[e1` or `[e1, e`.
pub(super) fn without_cut_mark(text: &str) -> &str {
    let cut = |mark: &str| {
        let mark = mark.trim();
        mark.is_empty()
            || mark
                .strip_prefix(LETTERS)
                .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
    };
    match text.rsplit_once('[') {
        Some((before, inside)) if inside.split(',').all(cut) => before,
        _ => text,
    }
}

/// The numbers of `e1, t2`, when that is all `inside` holds.
fn marks(inside: &str) -> Option<Vec<usize>> {
    inside
        .split(',')
        .map(|mark| mark.trim().strip_prefix(LETTERS)?.parse().ok())
        .collect()
}

/// Text HyperMe did not write, such as an event's title or a model's words, as it shows: hidden
/// characters dropped, on one line and never too long.
pub(super) fn one_line(text: &str) -> String {
    // Each word cleaned by itself, so one of hidden characters alone leaves no gap.
    let words: Vec<String> = text.split_whitespace().map(sync::shown).collect();
    let line = words.join(" ");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(TITLE_LIMIT) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
    }
}

/// A title as the model gets it: only our marks have square brackets, so it can never hold one.
pub(super) fn plain_brackets(title: &str) -> String {
    title.replace('[', "(").replace(']', ")")
}
