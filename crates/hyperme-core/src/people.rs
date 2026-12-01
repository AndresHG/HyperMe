//! People data kept now so the people index after 1.0 can use it (issue #353;
//! `docs/research/2026-11-29-entities-and-graph.md`, section 8, hooks 3, 4, 6 and 7): a mail
//! address and a display name kept apart, and the one function that turns a spoken name into
//! candidates. There is no people table and no Contacts access: candidates come from the mail
//! and calendar caches, and the people index takes their place later behind the same function.

use crate::commands::day::folded_words;
use crate::sync::{Event, MailMeta};

/// A mail address and the display name given with it, as given. Either may be missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mailbox {
    pub address: Option<String>,
    pub name: Option<String>,
}

fn non_empty(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// A display name without its surrounding double quotes and their backslash escapes.
fn unquote(name: &str) -> String {
    let Some(inner) = name
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    else {
        return name.to_owned();
    };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next()),
            c => out.push(c),
        }
    }
    out
}

impl Mailbox {
    /// Splits a sender header: `Name <a@b>`, `"Last, First" <a@b>`, `<a@b>`, a bare `a@b`, or a
    /// name alone. The store's migration of old rows (schema 10) follows the same rules.
    pub fn parse(header: &str) -> Mailbox {
        let text = header.trim();
        if let Some(open) = text.find('<')
            && let Some(inside) = text[open + 1..].strip_suffix('>')
        {
            return Mailbox {
                address: non_empty(inside),
                name: non_empty(&unquote(text[..open].trim())),
            };
        }
        if text.contains('@') && !text.contains(char::is_whitespace) {
            return Mailbox {
                address: non_empty(text),
                name: None,
            };
        }
        Mailbox {
            address: None,
            name: non_empty(text),
        }
    }
}

/// Someone a spoken name may mean: an address, the first display name seen with it, and how
/// many times the caches hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub address: String,
    pub name: Option<String>,
    pub seen: usize,
}

/// The words a name is matched on: those of its display name and of its address before the @.
fn words_of(mailbox: &Mailbox, address: &str) -> Vec<String> {
    let local = address.split('@').next().unwrap_or_default();
    let mut words = mailbox
        .name
        .as_deref()
        .map(folded_words)
        .unwrap_or_default();
    words.extend(folded_words(local));
    words
}

/// The people a spoken name may mean (said words in, candidates out). Text is folded as the
/// dictionary folds it, so case and accents do not matter; every spoken word must equal a word
/// of the name or of the address before the @. One candidate per address (compared without
/// case), the most seen first, then by address. People without an address are left out.
pub fn candidates(said: &str, known: &[Mailbox]) -> Vec<Candidate> {
    let said = folded_words(said);
    if said.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<Candidate> = Vec::new();
    for mailbox in known {
        let Some(address) = mailbox.address.as_deref() else {
            continue;
        };
        let words = words_of(mailbox, address);
        if !said.iter().all(|w| words.contains(w)) {
            continue;
        }
        match found
            .iter_mut()
            .find(|c| c.address.eq_ignore_ascii_case(address))
        {
            Some(candidate) => {
                candidate.seen += 1;
                if candidate.name.is_none() {
                    candidate.name.clone_from(&mailbox.name);
                }
            }
            None => found.push(Candidate {
                address: address.to_owned(),
                name: mailbox.name.clone(),
                seen: 1,
            }),
        }
    }
    found.sort_by(|a, b| b.seen.cmp(&a.seen).then_with(|| a.address.cmp(&b.address)));
    found
}

/// The people the caches hold: each thread's sender, then each event's organiser and attendees,
/// one entry per sighting.
pub fn known(mail: &[MailMeta], events: &[Event]) -> Vec<Mailbox> {
    mail.iter()
        .map(|thread| thread.sender.clone())
        .chain(
            events
                .iter()
                .flat_map(|event| event.organizer.iter().chain(&event.attendees).cloned()),
        )
        .collect()
}
