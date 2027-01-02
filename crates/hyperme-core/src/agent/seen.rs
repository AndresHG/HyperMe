//! What the reads of one request found, for its answer (specs/922-hyper-agent, R-14, R-21): one
//! numbered list of marks, whatever was read, and what could not be.

use std::sync::{Mutex, PoisonError};

use time::PrimitiveDateTime;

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

/// When something is, and whether that is a day with no time.
pub(super) type Begins = (PrimitiveDateTime, bool);

/// What the reads of one request found, for the answer.
#[derive(Debug, Default)]
pub struct Seen(Mutex<Found>);

/// What the reads of mail found and did not see (R-14, R-15).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailSeen {
    pub listed: Vec<ListedMail>,
    /// There were more mails than were listed.
    pub more: bool,
    /// The service held mails back.
    pub held_back: bool,
    /// Part of an opened thread was left out.
    pub cut: bool,
    /// An opened mail had no text.
    pub no_text: bool,
    /// An opened mail had attachments, which are not read.
    pub attachments: bool,
    /// The accounts that could not be read, each once.
    pub failed: Vec<String>,
    /// Those whose server asks the user to approve it first.
    pub approval: Vec<String>,
}

/// A mail thread given to the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedMail {
    /// Of its mark, `[m2]`.
    pub number: usize,
    /// Who wrote its last message, for the step: the start of a long name.
    pub from: String,
    /// Their address, empty when the mail gives none.
    pub address: String,
    pub opened: bool,
}

#[derive(Debug, Default)]
pub(super) struct Found {
    /// Each item given to the model, once; its mark has its place here, from 1, whatever it is.
    pub(super) items: Vec<Used>,
    /// The number of each event and dated to-do given, and when it is.
    pub(super) begins: Vec<(usize, Begins)>,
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
    /// Its `failed` is worked out from `unread_mail`.
    pub(super) mail: MailSeen,
    /// The reads of mail that did not end well, as in `unread`: the account and what was asked.
    pub(super) unread_mail: Vec<(String, String)>,
}

impl Found {
    /// The listed mail whose mark has this number. One of an event or a to-do names none.
    pub(super) fn mail(&mut self, number: usize) -> Option<&mut ListedMail> {
        self.mail.listed.iter_mut().find(|m| m.number == number)
    }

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

/// What an item is, for what Chat says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Mail,
    Event(Option<Begins>),
    Todo(Option<Begins>),
}

impl Seen {
    /// What `item`, one that was given, is.
    pub(super) fn kind(&self, item: &Used) -> Option<Kind> {
        let found = self.found();
        let number = found.place(item)? + 1;
        let begins = found.begins.iter().find(|(of, _)| *of == number);
        let begins = begins.map(|(_, begins)| *begins);
        Some(if found.mail.listed.iter().any(|m| m.number == number) {
            Kind::Mail
        } else if item.source.starts_with(TODOS) {
            Kind::Todo(begins)
        } else {
            Kind::Event(begins)
        })
    }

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
        let mail = |number: usize| found.mail.listed.iter().any(|m| m.number == number);
        let mut items = found.items.iter().enumerate();
        found.answered && items.all(|(at, item)| item.source == TODOS || mail(at + 1))
    }

    /// What the reads of mail found and did not see (R-14).
    pub fn mail(&self) -> MailSeen {
        let found = self.found();
        let mut mail = found.mail.clone();
        for (account, _) in &found.unread_mail {
            if !mail.failed.contains(account) {
                mail.failed.push(account.clone());
            }
        }
        mail
    }

    /// Whether an answer that used `used` may rest on the first lines of a mail alone (R-14): it uses one
    /// that was not opened, or uses nothing and none of those listed was opened.
    pub(super) fn first_lines(&self, used: &[Used]) -> bool {
        let found = self.found();
        let listed = &found.mail.listed;
        let closed = |item: &Used| {
            let number = found.place(item).map(|at| at + 1);
            listed.iter().any(|m| Some(m.number) == number && !m.opened)
        };
        if used.is_empty() {
            !listed.is_empty() && listed.iter().all(|m| !m.opened)
        } else {
            used.iter().any(closed)
        }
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

    /// The mails given to the model, each with its item.
    pub(super) fn mails(&self) -> Vec<(Used, ListedMail)> {
        let found = self.found();
        let item = |mail: &ListedMail| found.items.get(mail.number.checked_sub(1)?).cloned();
        let listed = found.mail.listed.iter();
        listed.filter_map(|m| Some((item(m)?, m.clone()))).collect()
    }

    /// The item of one mark, `[e2]` or `e2`, and who wrote it when it is a mail that was opened.
    pub(super) fn marked(&self, mark: &str) -> Option<(Used, Option<String>)> {
        let mark = mark.trim();
        let inside = mark.strip_prefix('[').and_then(|m| m.strip_suffix(']'));
        let [number] = marks(inside.unwrap_or(mark))?[..] else {
            return None;
        };
        let found = self.found();
        let item = found.items.get(number.checked_sub(1)?)?.clone();
        let mut listed = found.mail.listed.iter();
        let mail = listed.find(|m| m.number == number && m.opened && !m.from.is_empty());
        Some((item, mail.map(|m| m.from.clone())))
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
pub(crate) fn one_line(text: &str) -> String {
    // Each word cleaned by itself, so one of hidden characters alone leaves no gap.
    let words: Vec<String> = text.split_whitespace().map(sync::shown).collect();
    let line = words.join(" ");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    cut(&line, TITLE_LIMIT)
}

/// The most of a title on a card, which is not sent.
const SHOWN: usize = 60;

/// A title of another's event, mail or to-do as a card's line has it.
pub(crate) fn shown_title(title: &str) -> String {
    cut(&one_line(title), SHOWN)
}

/// The first `most` characters of a line, with "…" when there is more.
pub(crate) fn cut(line: &str, most: usize) -> String {
    match line.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line.to_owned(),
    }
}

/// A title as the model gets it: only our marks have square brackets, so it can never hold one,
/// wide ones included.
pub(crate) fn plain_brackets(title: &str) -> String {
    title
        .replace(['[', '\u{ff3b}'], "(")
        .replace([']', '\u{ff3d}'], ")")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R-14: the calendars held nothing when all that was read is mail and to-dos, wherever each stands in the
    /// list. One event among them is something.
    #[test]
    fn mail_and_todos_are_no_event() {
        for (items, mails, nothing) in [
            (&["google:work"][..], &[1][..], true),
            (&[TODOS, "google:work"], &[2], true),
            (&["google:work", TODOS, "google:work"], &[1, 3], true),
            (&["google:personal"], &[], false),
            (
                &["google:personal", "google:work", "google:work"],
                &[2, 3],
                false,
            ),
            (&["google:work", "google:personal"], &[1], false),
        ] {
            let seen = Seen::default();
            for (at, source) in items.iter().enumerate() {
                seen.found().give(Used {
                    source: (*source).to_owned(),
                    id: at.to_string(),
                    title: "The form".to_owned(),
                    when: String::new(),
                    starts: String::new(),
                    page: None,
                });
            }
            let listed = mails.iter().map(|&number| ListedMail {
                number,
                from: "Nora Vidal".to_owned(),
                address: "nora@example.com".to_owned(),
                opened: false,
            });
            seen.found().mail.listed.extend(listed);
            assert!(!seen.nothing(), "no calendar has answered");
            seen.found().answered = true;
            assert_eq!(seen.nothing(), nothing, "{items:?}");
        }
    }
}
