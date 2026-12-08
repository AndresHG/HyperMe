//! Spec 391 slice 2: the quick sheet's rules. Tests cite `specs/391-dot-quick-sheet/spec.md`:
//! AC-5 (the opening tab and the empty lines), AC-6 (waiting items from each source, each Review
//! a place, nothing that approves, sends or creates; connector waits from saved states). The
//! tabs' data are Home's own reads; their limits, timing and the no-network check (AC-7) are
//! tested in the app (`sheet.rs`, `tasks/tests.rs`).

use hyperme_core::config::Connectors;
use hyperme_core::connector_settings::{self as cs, AccountEntry};
use hyperme_core::health::{MemoryServerStatus, ServerState, ServerStatus, ServerStatusStore};
use hyperme_core::sheet::{
    ConnectorWait, LastClosed, Place, StaleWait, SuggestionWait, Tab, WaitingSource,
    needs_ok_waits, opening_tab, waiting_items,
};
use time::{Date, Month};

fn day(d: u8) -> Date {
    Date::from_calendar_date(2026, Month::December, d).unwrap()
}
const TUE: u8 = 1;
const WED: u8 = 2;

/// AC-5, R-14 (QS-9): Waiting when the ring is on and something waits; otherwise the tab last
/// closed today; Today the first time each day. A ring with nothing waiting (a new Today item)
/// does not open Waiting.
#[test]
fn the_sheet_opens_on_waiting_then_where_it_was_left_then_today() {
    let chat_today = Some(LastClosed {
        tab: Tab::Chat,
        day: day(WED),
    });
    let chat_yesterday = Some(LastClosed {
        tab: Tab::Chat,
        day: day(TUE),
    });
    assert_eq!(opening_tab(true, 1, chat_today, day(WED)), Tab::Waiting);
    assert_eq!(opening_tab(true, 0, chat_today, day(WED)), Tab::Chat);
    assert_eq!(opening_tab(false, 2, chat_today, day(WED)), Tab::Chat);
    assert_eq!(opening_tab(false, 0, chat_yesterday, day(WED)), Tab::Today);
    assert_eq!(opening_tab(true, 0, None, day(WED)), Tab::Today);
    assert_eq!(opening_tab(true, 1, None, day(WED)), Tab::Waiting);
}

/// AC-5, R-22: each tab with nothing to show says its one line.
#[test]
fn empty_tabs_say_one_line() {
    assert_eq!(
        Tab::ALL.map(Tab::empty_line),
        [
            "Nothing for today yet. Ask “Hyper, add a task …”",
            "Nothing waiting",
            "No chats yet",
            "No dictations yet",
        ]
    );
}

/// R-16, R-25: the tabs are numbered for ⌘1 to ⌘4 in the strip's order.
#[test]
fn tabs_are_numbered_in_the_strips_order() {
    assert_eq!(Tab::ALL.map(Tab::number), [1, 2, 3, 4]);
    assert_eq!(Tab::from_number(4), Some(Tab::Dictations));
    assert_eq!(Tab::from_number(0), None);
    assert_eq!(Tab::from_number(5), None);
}

/// R-27: popping out opens the matching Home page, Chat on the thread shown.
#[test]
fn popping_out_opens_the_matching_place() {
    assert_eq!(
        Tab::ALL.map(|t| t.pop_out(Some(42))),
        [
            Place::Home,
            Place::Home,
            Place::Chat { thread: Some(42) },
            Place::History
        ]
    );
    assert_eq!(Tab::Chat.pop_out(None), Place::Chat { thread: None });
}

fn fixture() -> (Vec<ConnectorWait>, Vec<StaleWait>, Vec<SuggestionWait>) {
    (
        vec![ConnectorWait {
            account: "google:personal".to_owned(),
            server: "gmail".to_owned(),
            summary: "Allow HyperMe to create a draft?".to_owned(),
            at_ms: 400,
        }],
        vec![StaleWait {
            task: 9,
            title: "Renew the passport".to_owned(),
            at_ms: 300,
        }],
        vec![
            SuggestionWait {
                written: "Kubernetes".to_owned(),
                heard: "cooper netties".to_owned(),
                at_ms: 200,
            },
            SuggestionWait {
                written: "Postgres".to_owned(),
                heard: "post grass".to_owned(),
                at_ms: 500,
            },
        ],
    )
}

/// AC-6, R-17, R-19: waiting items come from each 0.2 source, newest first, each with its source
/// and one line, and Review opens the place where its question lives.
#[test]
fn waiting_items_come_from_each_source_newest_first() {
    let (connectors, stale, suggestions) = fixture();
    let items = waiting_items(&connectors, &stale, &suggestions, 2);
    let seen: Vec<_> = items
        .iter()
        .map(|i| (i.source, i.summary.as_str(), i.review.clone()))
        .collect();
    assert_eq!(
        seen,
        [
            (
                WaitingSource::Dictionary,
                "post grass → Postgres",
                Place::Dictionary
            ),
            (
                WaitingSource::Connector,
                "Allow HyperMe to create a draft?",
                Place::Account {
                    account: "google:personal".to_owned()
                }
            ),
            (
                WaitingSource::StaleTask,
                "Renew the passport",
                Place::Today { task: 9 }
            ),
            (
                WaitingSource::Dictionary,
                "cooper netties → Kubernetes",
                Place::Dictionary
            ),
            (WaitingSource::Proposals, "2 proposals", Place::Home),
        ]
    );
}

/// AC-6, R-17: no source, nothing waiting; proposals show only when there are some, one is
/// singular.
#[test]
fn proposals_show_only_when_there_are_some() {
    assert!(waiting_items(&[], &[], &[], 0).is_empty());
    let one = waiting_items(&[], &[], &[], 1);
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].summary, "1 proposal");
}

/// Whether opening a place approves, sends or creates anything. The match has no wildcard on
/// purpose: a new place does not compile here until someone decides.
fn approves_sends_or_creates(place: &Place) -> bool {
    match place {
        // Each only shows a page of HyperMe; the owner answers there, behind its own preview.
        Place::Home
        | Place::Today { .. }
        | Place::Account { .. }
        | Place::Dictionary
        | Place::Chat { .. }
        | Place::History => false,
    }
}

/// AC-6, R-19: a waiting item offers nothing but Review, and Review only opens a place.
#[test]
fn review_only_opens_a_place() {
    let (connectors, stale, suggestions) = fixture();
    for item in waiting_items(&connectors, &stale, &suggestions, 1) {
        assert!(!approves_sends_or_creates(&item.review), "{item:?}");
    }
}

fn account(label: &str, enabled: bool, features: &[&str]) -> AccountEntry {
    AccountEntry {
        connector: "google".to_owned(),
        label: label.to_owned(),
        enabled,
        features: features.iter().map(|f| (*f).to_owned()).collect(),
        default_repo: None,
        repos: Vec::new(),
        default_destination: None,
        destinations: Vec::new(),
        granted_scopes: None,
        default_events: false,
    }
}

fn status(state: ServerState, last_alert: Option<Date>) -> ServerStatus {
    ServerStatus {
        state: Some(state),
        last_alert,
        ..ServerStatus::default()
    }
}

/// AC-6, R-17 (spec 166, R-8): a server a background pull saved as "Needs your OK" waits, for
/// every enabled account that reads it, with Review on the account's page; "Not allowed",
/// "Blocked", a disabled account, a server switched off and a server this version does not read
/// do not. Mail is 0.3, so the switch is on (#667).
#[test]
fn connector_waits_come_from_saved_needs_your_ok_states() {
    let connectors = Connectors {
        accounts: vec![
            account("personal", true, &["calendar", "gmail"]),
            account("work", true, &["calendar"]),
            account("old", false, &["calendar", "gmail"]),
        ],
        ..Connectors::default()
    };
    let registry = cs::registry(None, &connectors).unwrap().with_v0_3(true);
    let servers = MemoryServerStatus::default();
    let save = |account: &str, server: &str, s: ServerStatus| {
        servers.save(account, server, &s).unwrap();
    };
    save(
        "google:personal",
        "gmail",
        status(ServerState::NeedsOk, Some(day(TUE))),
    );
    save(
        "google:personal",
        "calendar",
        status(ServerState::NotAllowed, None),
    );
    save(
        "google:work",
        "calendar",
        status(ServerState::Blocked, None),
    );
    save("google:work", "gmail", status(ServerState::NeedsOk, None)); // switched off
    save("google:old", "calendar", status(ServerState::NeedsOk, None)); // disabled

    let waits = needs_ok_waits(&registry, &connectors, &servers);
    let tue_ms = (day(TUE).midnight().as_utc().unix_timestamp_nanos() / 1_000_000) as i64;
    assert_eq!(
        waits,
        [ConnectorWait {
            account: "google:personal".to_owned(),
            server: "gmail".to_owned(),
            summary: "Google mail wants your OK before HyperMe reads it for personal".to_owned(),
            at_ms: tue_ms,
        }]
    );
    let items = waiting_items(&waits, &[], &[], 0);
    assert_eq!(
        items[0].review,
        Place::Account {
            account: "google:personal".to_owned()
        }
    );

    // Mail is a 0.3 read: without the 0.3 preview its pull is gated out, so it does not wait.
    let gated =
        hyperme_core::preview::gate_pulls(registry, &hyperme_core::config::Config::default());
    assert!(needs_ok_waits(&gated, &connectors, &servers).is_empty());
}
