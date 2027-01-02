//! Google accounts that may add events, with invented names, and Madrid in winter.

#![allow(dead_code)]

use hyperme_core::config::Connectors;
use hyperme_core::connector_settings::AccountEntry;
use hyperme_core::schedule::Zone;
use time::{UtcDateTime, UtcOffset};

const WRITE: &str = "https://www.googleapis.com/auth/calendar.events";
pub const READ: [&str; 2] = [
    "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
    "https://www.googleapis.com/auth/calendar.events.readonly",
];

/// Madrid in winter: one hour east of UTC (no change of hour falls in these tests' days).
pub struct Madrid;

impl Zone for Madrid {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

pub fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// A Google account with the calendar on that may add events: the write feature saved and its
/// scope granted (R-33).
pub fn allowed(label: &str) -> AccountEntry {
    AccountEntry {
        connector: "google".to_owned(),
        label: label.to_owned(),
        enabled: true,
        features: strings(&["calendar", "calendar.events_write"]),
        default_repo: None,
        repos: Vec::new(),
        default_destination: None,
        destinations: Vec::new(),
        granted_scopes: Some(strings(&[READ[0], READ[1], WRITE])),
        default_events: false,
    }
}

pub fn connectors(accounts: Vec<AccountEntry>) -> Connectors {
    Connectors {
        accounts,
        ..Connectors::default()
    }
}

/// "personal" (the default for events) and "work", both may add events.
pub fn two() -> Connectors {
    let mut personal = allowed("personal");
    personal.default_events = true;
    connectors(vec![personal, allowed("work")])
}
