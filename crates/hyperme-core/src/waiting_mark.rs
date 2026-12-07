//! The mark on the bubble when something waits (specs/391-dot-quick-sheet, slice 5; R-12, R-13,
//! D-16). Rust decides what waits and what the owner has not seen yet; the bubble only draws the
//! one kind it is sent. Pure: the app feeds it what its stores hold and sends what it returns.
//!
//! Change-only: [`Mark::update`] and [`Mark::look`] return a command only when what the bubble
//! should show changes, so the bubble is never told the same thing twice and nothing polls.

use std::collections::BTreeSet;

use crate::sheet::WaitingSource;

/// What waits, as the bubble's icon shows it (D-16). The numbers cross the C interface
/// (`hm_bubble_set_waiting`), agreed with the style side on 5 December 2026.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum WaitingKind {
    /// Nothing unseen waits: no mark.
    #[default]
    None = 0,
    /// A task: one rolled over that asks keep, pick a day or drop (spec 92, R-14), a new item in
    /// Today, or a morning card or task nudge left unanswered.
    Task = 1,
    /// A meeting: a meeting nudge left unanswered (R-31).
    Meeting = 2,
    /// A connector needs the owner's OK (spec 166).
    Connector = 3,
    /// Anything else: dictionary suggestions, proposals; mail drafts in 0.3.
    Other = 4,
}

impl WaitingKind {
    /// The number the C interface carries.
    pub fn raw(self) -> u8 {
        self as u8
    }

    /// The kind of a waiting item's source (R-17).
    pub fn of(source: WaitingSource) -> Self {
        match source {
            WaitingSource::Connector => WaitingKind::Connector,
            WaitingSource::StaleTask => WaitingKind::Task,
            WaitingSource::Dictionary | WaitingSource::Proposals => WaitingKind::Other,
        }
    }

    /// Higher is more urgent: connector, then meeting, then task, then other (D-16).
    fn urgency(self) -> u8 {
        match self {
            WaitingKind::None => 0,
            WaitingKind::Other => 1,
            WaitingKind::Task => 2,
            WaitingKind::Meeting => 3,
            WaitingKind::Connector => 4,
        }
    }
}

/// The single most urgent kind among `kinds`; none when there are none.
pub fn most_urgent(kinds: impl IntoIterator<Item = WaitingKind>) -> WaitingKind {
    kinds
        .into_iter()
        .max_by_key(|k| k.urgency())
        .unwrap_or_default()
}

/// Which look clears an item (R-13): Today's tab clears Today's part, the Waiting tab the
/// waiting part, Home's Home page both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Today,
    Waiting,
    /// A parked Draft (spec 577 R-8e): no look clears it; it goes when the Draft comes back or
    /// ends.
    Parked,
}

/// One thing that may be unseen: a stable key (the same thing keeps its key across reads), its
/// kind and the look that clears it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unseen {
    pub key: String,
    pub kind: WaitingKind,
    pub group: Group,
}

/// What to send the bubble now; each is `None` when it did not change. The waiting kind goes
/// first, so the bubble knows the icon when the ring's moment plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Sends {
    pub waiting: Option<WaitingKind>,
    /// `ring(on, breathe)` (R-47): on while anything unseen remains; breathe while something
    /// that arrived during this run is among it (R-12). A later arrival while it already
    /// breathes only changes the kind: the moment plays when breathe turns on.
    pub ring: Option<(bool, bool)>,
}

/// The mark's state across reads.
#[derive(Debug)]
pub struct Mark {
    /// Everything the last read held.
    items: Vec<Unseen>,
    /// Keys the owner has looked at; forgotten once the item goes, so it is new if it returns.
    seen: BTreeSet<String>,
    /// Whether one read has happened: what is there at the first read did not arrive now.
    started: bool,
    /// Keys that arrived after the first read and are not seen yet: while any is, the ring
    /// breathes (R-12). Forgotten when seen or gone.
    arrived: BTreeSet<String>,
    /// Keys the read that holds them takes in without breathing ([`Mark::arrive_quietly`]).
    quiet: BTreeSet<String>,
    sent_kind: WaitingKind,
    sent_ring: (bool, bool),
}

impl Default for Mark {
    fn default() -> Self {
        Self::new()
    }
}

impl Mark {
    /// Nothing read yet, nothing sent.
    pub const fn new() -> Self {
        Mark {
            items: Vec::new(),
            seen: BTreeSet::new(),
            started: false,
            arrived: BTreeSet::new(),
            quiet: BTreeSet::new(),
            sent_kind: WaitingKind::None,
            sent_ring: (false, false),
        }
    }

    /// A new read of everything that waits.
    pub fn update(&mut self, items: &[Unseen]) -> Sends {
        let before: BTreeSet<&str> = self.items.iter().map(|i| i.key.as_str()).collect();
        if self.started {
            let new: Vec<String> = items
                .iter()
                .filter(|i| {
                    !before.contains(i.key.as_str())
                        && !self.seen.contains(&i.key)
                        && !self.quiet.contains(&i.key)
                })
                .map(|i| i.key.clone())
                .collect();
            self.arrived.extend(new);
        }
        self.started = true;
        self.items = items.to_vec();
        let now: BTreeSet<&str> = self.items.iter().map(|i| i.key.as_str()).collect();
        // A quiet key goes once a read has taken it in, never to a read in flight without it.
        self.quiet.retain(|k| !now.contains(k.as_str()));
        self.seen.retain(|k| now.contains(k.as_str()));
        self.arrived.retain(|k| now.contains(k.as_str()));
        self.sends()
    }

    /// The [`Mark::update`] that first holds `key` takes it in as waiting and unseen, but not as an arrival, so
    /// the ring does not breathe and the moment does not play for it: a Draft the owner set aside
    /// himself (spec 577 R-8e, Q-5; the style coordinator's answer 5). It lasts until a read
    /// holds the key, so a read already in flight without it does not use it up.
    pub fn arrive_quietly(&mut self, key: &str) {
        self.quiet.insert(key.to_owned());
    }

    /// `key` no longer arrives quietly: the parked Draft came back or ended before a read took
    /// it in, so a later park of it is an arrival like any other.
    pub fn forget_quiet(&mut self, key: &str) {
        self.quiet.remove(key);
    }

    /// The owner looked at `group` (R-13): everything in it now is seen.
    pub fn look(&mut self, group: Group) -> Sends {
        if group == Group::Parked {
            return self.sends();
        }
        for item in self.items.iter().filter(|i| i.group == group) {
            self.seen.insert(item.key.clone());
            self.arrived.remove(&item.key);
        }
        self.sends()
    }

    /// Whether the mark is on: anything unseen remains, Today's part or the waiting part, as
    /// last sent (R-13). Home's sidebar dot shows the same state (AC-12, issue 536).
    pub fn on(&self) -> bool {
        self.sent_ring.0
    }

    /// The whole mark as last sent, for a bubble that missed the sends (#602).
    pub fn current(&self) -> Sends {
        Sends {
            waiting: Some(self.sent_kind),
            ring: Some(self.sent_ring),
        }
    }

    fn sends(&mut self) -> Sends {
        let kind = most_urgent(
            self.items
                .iter()
                .filter(|i| !self.seen.contains(&i.key))
                .map(|i| i.kind),
        );
        let on = kind != WaitingKind::None;
        let ring = (on, on && !self.arrived.is_empty());
        let sends = Sends {
            waiting: (kind != self.sent_kind).then_some(kind),
            ring: (ring != self.sent_ring).then_some(ring),
        };
        self.sent_kind = kind;
        self.sent_ring = ring;
        sends
    }
}
