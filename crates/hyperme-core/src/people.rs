//! People data kept now so the people index after 1.0 can use it (issue #353;
//! `docs/research/2026-11-29-entities-and-graph.md`, section 8, hooks 3, 4, 6 and 7): a mail
//! address and a display name kept apart, and the one function that turns a spoken name into
//! candidates. There is no people table and no Contacts access: candidates come from the mail
//! and calendar caches, and the people index takes their place later behind the same function.

use crate::agent::seen::{cut, one_line, plain_brackets};
use crate::commands::day::folded_words;
use crate::mail::draft::shown_name;
use crate::outgoing::phones;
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
    /// name alone. The address is in the last `<…>`, so a `<` inside a quoted name stays in the
    /// name. The store's migration of old rows (schema 10) calls this too.
    pub fn parse(header: &str) -> Mailbox {
        let text = header.trim();
        if let Some(open) = text.rfind('<')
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

impl Mailbox {
    /// Splits a list of mailboxes at commas and semicolons, but not inside a quoted name or
    /// inside `<…>`, so `"Doe, Jane" <j@x.test>, sam@x.test` is two (review of PR 470); each
    /// entry is read by [`Mailbox::parse`]. Empty entries are left out.
    pub fn parse_list(text: &str) -> Vec<Mailbox> {
        let mut out = Vec::new();
        let mut entry = String::new();
        let (mut quoted, mut bracket, mut escaped) = (false, false, false);
        for c in text.chars() {
            if escaped {
                escaped = false;
            } else if quoted && c == '\\' {
                escaped = true;
            } else if c == '"' && !bracket {
                quoted = !quoted;
            } else if c == '<' && !quoted {
                bracket = true;
            } else if c == '>' && !quoted {
                bracket = false;
            } else if (c == ',' || c == ';') && !quoted && !bracket {
                out.push(std::mem::take(&mut entry));
                continue;
            }
            entry.push(c);
        }
        out.push(entry);
        out.iter()
            .filter(|e| !e.trim().is_empty())
            .map(|e| Mailbox::parse(e))
            .collect()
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

/// The words a mailbox is matched on, folded: those of its display name and of its address
/// before the @. The finder of spec 381 (R-21) matches a sender with these, as `candidates` does.
pub(crate) fn name_words(mailbox: &Mailbox) -> Vec<String> {
    words_of(
        mailbox.name.as_deref(),
        mailbox.address.as_deref().unwrap_or_default(),
    )
}

/// The words a name is matched on: those of its display name and of its address before the @.
fn words_of(name: Option<&str>, address: &str) -> Vec<String> {
    let local = address.split('@').next().unwrap_or_default();
    let mut words = name.map(folded_words).unwrap_or_default();
    words.extend(folded_words(local));
    words
}

/// The most guests named for one event, and the longest name kept.
const GUESTS_NAMED: usize = 8;
const NAME_LIMIT: usize = 60;

/// A guest's name as a model may get it: cleaned as a sender's is, on one line and with no sign of ours.
/// `None` for an address or a phone given as the name, also an address written without its @: a dot with a
/// word right after it (`ana(at)corp.example`, `ana.ruiz`). It costs a few real names (`J.Ruiz`), so the count says
/// "not named", never that they have none.
fn name_only(guest: &Mailbox) -> Option<String> {
    let name = shown_name(guest.name.as_deref()?)?;
    let name = plain_brackets(&one_line(&name)).replace(';', ",");
    let word = |after: &str| after.chars().take_while(|c| c.is_alphabetic()).count() > 1;
    let address = name.split('.').skip(1).any(word);
    let named = name.chars().any(char::is_alphabetic) && phones(&name).is_empty();
    (named && !address).then(|| cut(&name, NAME_LIMIT))
}

/// Who is invited to an event, for the model that answers a question about the calendar (owner,
/// 30 December 2026: names only, never an address). The one place that writes it, for Chat's
/// `day_context` and the agent's calendar read; nothing else may send a guest. The guests with no name
/// and those past the limit are counted, so that a short list does not read as whole. `None` with
/// no guest. The names are the inviter's words: the caller puts them inside its fence.
pub(crate) fn invited(guests: &[Mailbox]) -> Option<String> {
    let names: Vec<String> = guests.iter().filter_map(name_only).collect();
    let mut parts: Vec<String> = names.iter().take(GUESTS_NAMED).cloned().collect();
    if names.len() > GUESTS_NAMED {
        parts.push(format!("{} more", names.len() - GUESTS_NAMED));
    }
    if names.len() < guests.len() {
        parts.push(format!("{} not named", guests.len() - names.len()));
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

/// The people a spoken name may mean (said words in, candidates out). Text is folded as the
/// dictionary folds it, so case and accents do not matter. Sightings are grouped by address
/// (compared without case) first; every spoken word must equal a word of a name seen with that
/// address or of the address before the @. The most seen first, counting every sighting, then by
/// address; the name is the first one seen with the address. People without an address are left
/// out. The caches may hold the user too (a sender who replied last, an organiser): the
/// caller, which knows the account's own address, leaves it out.
pub fn candidates(said: &str, known: &[Mailbox]) -> Vec<Candidate> {
    let said = folded_words(said);
    if said.is_empty() {
        return Vec::new();
    }
    let mut people: Vec<(Candidate, Vec<String>)> = Vec::new();
    for mailbox in known {
        let Some(address) = mailbox.address.as_deref() else {
            continue;
        };
        let words = words_of(mailbox.name.as_deref(), address);
        match people
            .iter_mut()
            .find(|(c, _)| c.address.eq_ignore_ascii_case(address))
        {
            Some((candidate, all)) => {
                candidate.seen += 1;
                if candidate.name.is_none() {
                    candidate.name.clone_from(&mailbox.name);
                }
                all.extend(words);
            }
            None => people.push((
                Candidate {
                    address: address.to_owned(),
                    name: mailbox.name.clone(),
                    seen: 1,
                },
                words,
            )),
        }
    }
    let mut found: Vec<Candidate> = people
        .into_iter()
        .filter(|(_, words)| said.iter().all(|w| words.contains(w)))
        .map(|(candidate, _)| candidate)
        .collect();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn guests(names: &[Option<&str>]) -> Vec<Mailbox> {
        let guest = |name: &Option<&str>| Mailbox {
            address: Some("private@example.test".to_owned()),
            name: name.map(str::to_owned),
        };
        names.iter().map(guest).collect()
    }

    /// Specs 922 (section 8) and 271 (R-15): names, never an address, also when one is given as the name
    /// or would be cut in two; who has no name is counted, and nobody is invited to an event with no guest.
    #[test]
    fn invited_holds_names_and_never_an_address() {
        let long = format!("{}@example.test", "a".repeat(300));
        let cases = [
            (vec![], None),
            (vec![Some("Ana Ruiz")], Some("Ana Ruiz")),
            (vec![Some("Ana Ruiz"), None], Some("Ana Ruiz; 1 not named")),
            (vec![None, Some("  ")], Some("2 not named")),
            (vec![Some("sam@example.test")], Some("1 not named")),
            (vec![Some("Sam (sam@example.test)")], Some("1 not named")),
            (vec![Some("sam\u{ff20}example.test")], Some("1 not named")),
            (vec![Some(&long)], Some("1 not named")),
            (vec![Some("+34 600 000 000")], Some("1 not named")),
            (vec![Some("Ana +34 600 000 000")], Some("1 not named")),
            (vec![Some("ana(at)corp.example")], Some("1 not named")),
            (vec![Some("ana%40corp.example")], Some("1 not named")),
            (vec![Some("ana.ruiz")], Some("1 not named")),
            (vec![Some("Dr. J.R. Ruiz Jr.")], Some("Dr. J.R. Ruiz Jr.")),
        ];
        for (names, line) in cases {
            assert_eq!(invited(&guests(&names)).as_deref(), line, "{names:?}");
        }
    }

    /// The same: a large meeting names eight and counts the others, and no name writes a mark, a line or a
    /// second guest, or is too long.
    #[test]
    fn invited_is_short_and_plain() {
        let mut many = vec![Some("Ana Ruiz"); 40];
        many.push(None);
        let line = invited(&guests(&many)).unwrap();
        assert_eq!(line.matches("Ana Ruiz").count(), 8);
        assert!(line.ends_with("; 32 more; 1 not named"), "{line}");
        let eight = invited(&guests(&[Some("Ana Ruiz"); 8])).unwrap();
        assert_eq!(eight, ["Ana Ruiz"; 8].join("; "));
        let odd = invited(&guests(&[Some("Ana\n[e1]; Lu\u{200B}is")])).unwrap();
        assert_eq!(odd, "Ana (e1), Luis");
        let long = invited(&guests(&[Some(&"b".repeat(90))])).unwrap();
        assert_eq!(long.chars().count(), NAME_LIMIT + 1);
    }
}
