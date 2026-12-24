//! What a mail thread is (spec 12, R-72 to R-74; #1367): one answer for Today and for learning,
//! each of which decides what to do with it. From who is in it and Gmail's labels: never the
//! body, and no model.

use std::collections::{HashMap, HashSet};

use crate::people::Mailbox;

/// What is known of a thread before anybody reads it.
#[derive(Debug, Clone, Copy)]
pub struct Head<'a> {
    /// Who wrote its messages, first to last.
    pub senders: &'a [Mailbox],
    /// Everybody else in it: to and copy.
    pub others: &'a [Mailbox],
    /// The labels of all its messages.
    pub labels: &'a [String],
    /// Whether the account wrote one of them.
    pub wrote: bool,
}

/// The user's own rules, and the names no person writes from.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rules<'a> {
    /// Addresses (`sam@acme.test`) and domains (`acme.test`, with all under them).
    pub people: &'a [String],
    /// Labels, spam and the like included.
    pub labels: &'a [String],
    /// The part before the @ of senders that are no person ([`crate::registry::Pull::no_reply`]).
    pub no_reply: &'a [String],
}

/// What a thread is. The first that fits, in this order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thread {
    /// By this address, domain or label of the rules.
    Excluded(String),
    /// The account wrote in it.
    Wrote,
    /// Nobody but a no-reply address wrote in it.
    Automatic,
    /// From this address, which the account writes with.
    Known(String),
    /// From somebody the account has never written with.
    Unknown,
}

/// The addresses the account writes with: everybody in a thread it wrote in.
#[derive(Debug, Clone, Default)]
pub struct WritesWith(HashSet<String>);

fn address(mailbox: &Mailbox) -> Option<String> {
    let address = mailbox.address.as_deref()?.trim().to_lowercase();
    (!address.is_empty()).then_some(address)
}

impl WritesWith {
    pub fn add(&mut self, head: &Head<'_>) {
        if head.wrote {
            let all = head.senders.iter().chain(head.others);
            self.0.extend(all.filter_map(address));
        }
    }
}

/// Whether an address is a no-reply one (issue #653): the whole local part, `+tag` dropped, is
/// one of `names` (a pull's `no_reply`), case and the separators `-`, `_` and `.` folded on both
/// sides.
pub fn is_no_reply(names: &[String], sender: &Mailbox) -> bool {
    let fold = |text: &str| -> String {
        text.chars()
            .filter(|c| !matches!(c, '-' | '_' | '.'))
            .flat_map(char::to_lowercase)
            .collect()
    };
    let Some(address) = sender.address.as_deref() else {
        return false;
    };
    let local = address.rsplit_once('@').map_or(address, |(local, _)| local);
    let local = fold(local.split_once('+').map_or(local, |(local, _)| local));
    !local.is_empty() && names.iter().any(|name| fold(name) == local)
}

/// The rule that keeps `address` out.
fn rule<'a>(address: &str, rules: &'a [String]) -> Option<&'a String> {
    rules.iter().find(|rule| {
        let rule = rule.trim().trim_start_matches('@').to_lowercase();
        let domain = address.rsplit_once('@').map_or("", |(_, domain)| domain);
        let under = |domain: &str| domain.strip_suffix(&rule).is_some_and(|d| d.ends_with('.'));
        !rule.is_empty() && (address == rule || domain == rule || under(domain))
    })
}

/// What a thread is, and why. An excluded person anywhere in it keeps the whole thread out.
pub fn what(head: &Head<'_>, rules: &Rules<'_>, writes_with: &WritesWith) -> Thread {
    let mut all = head.senders.iter().chain(head.others).filter_map(address);
    let label = head.labels.iter().find(|l| rules.labels.contains(l));
    if let Some(rule) = all.find_map(|a| rule(&a, rules.people)).or(label) {
        return Thread::Excluded(rule.clone());
    }
    if head.wrote {
        return Thread::Wrote;
    }
    let people = head.senders.iter();
    let people: Vec<_> = people.filter(|s| !is_no_reply(rules.no_reply, s)).collect();
    if people.is_empty() && !head.senders.is_empty() {
        return Thread::Automatic;
    }
    let known = people.into_iter().filter_map(address);
    known
        .into_iter()
        .find(|a| writes_with.0.contains(a))
        .map_or(Thread::Unknown, Thread::Known)
}

/// As many words in a row as nobody writes twice by chance.
const RUN: usize = 8;

/// A line's words, without the marks of a quote.
fn words(line: &str) -> impl Iterator<Item = &str> {
    line.trim_start_matches(|c: char| c == '>' || c.is_whitespace())
        .split_whitespace()
}

/// A message without the lines that are in an earlier one of its thread (R-74). Mail programs
/// quote in their own ways and break the lines again, so it is the words that are compared. A few
/// words that were also said before stay, unless they are marked as a quote.
pub fn new_text(message: &str, earlier: &[&str]) -> String {
    let before: Vec<Vec<&str>> = earlier
        .iter()
        .map(|text| text.lines().flat_map(words).collect())
        .collect();
    let mut runs: HashMap<&[&str], Vec<&[&str]>> = HashMap::new();
    for text in &before {
        for at in 0..text.len().saturating_sub(RUN - 1) {
            runs.entry(&text[at..at + RUN])
                .or_default()
                .push(&text[at..]);
        }
    }
    let lines: Vec<Vec<&str>> = message.lines().map(|line| words(line).collect()).collect();
    let all: Vec<&str> = lines.iter().flatten().copied().collect();
    let mut old = vec![false; all.len()];
    let mut at = 0;
    while at + RUN <= all.len() {
        let same = |there: &&[&str]| {
            let pairs = all[at..].iter().zip(there.iter());
            pairs.take_while(|(a, b)| a == b).count()
        };
        let places = runs.get(&all[at..at + RUN]);
        let longest = places.and_then(|p| p.iter().map(same).max()).unwrap_or(0);
        old[at..at + longest].fill(true);
        at += longest.max(1);
    }
    let mut start = 0;
    let mut kept = Vec::new();
    for (line, words) in message.lines().zip(&lines) {
        let end = start + words.len();
        let quoted = line.trim_start().starts_with('>');
        let said = || {
            before
                .iter()
                .any(|t| t.windows(words.len()).any(|w| w == words))
        };
        let gone = old[start..end].iter().all(|o| *o) || (quoted && said());
        if words.is_empty() || !gone {
            kept.push(if words.is_empty() { "" } else { line });
        }
        start = end;
    }
    // One empty line where the quoted ones were.
    kept.dedup_by(|a, b| a.is_empty() && b.is_empty());
    kept.join("\n").trim().to_owned()
}
