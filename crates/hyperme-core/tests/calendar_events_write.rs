//! Slice B2 of specs/232-calendar: the Google preset, sign-in and Settings for adding events.
//! The write scope is asked with the calendar only while the 0.3 preview is on, an account may
//! add events only with the write feature saved and the scope granted, and tools that change,
//! answer or delete events never run (also in 0.2). Tests cite `specs/232-calendar/spec.md`.

use hyperme_core::actions::{self, Gate};
use hyperme_core::commands::tools::{ListedTool, ToolRegistry};
use hyperme_core::config::Connectors;
use hyperme_core::connector_settings::{self as cs, AccountEntry};
use hyperme_core::connector_setup as setup;
use hyperme_core::registry::{Connector, Registry, ToolAccess};
use serde_json::json;

/// B1's finding: the narrowest scope Google's Calendar MCP server accepts for `create_event`
/// (docs/results/2026-12-04-calendar-create-event.md).
const WRITE: &str = "https://www.googleapis.com/auth/calendar.events";
const FULL: &str = "https://www.googleapis.com/auth/calendar";
const READ: [&str; 2] = [
    "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
    "https://www.googleapis.com/auth/calendar.events.readonly",
];

fn registry(connectors: &Connectors, v0_3: bool) -> Registry {
    cs::registry(None, connectors).unwrap().with_v0_3(v0_3)
}

fn google(v0_3: bool) -> Connector {
    registry(&Connectors::default(), v0_3)
        .get("google")
        .unwrap()
        .clone()
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn account(features: &[&str], granted: Option<&[&str]>) -> AccountEntry {
    AccountEntry {
        connector: "google".to_owned(),
        label: "work".to_owned(),
        enabled: true,
        features: strings(features),
        default_repo: None,
        repos: Vec::new(),
        default_destination: None,
        destinations: Vec::new(),
        granted_scopes: granted.map(strings),
        default_events: false,
    }
}

fn listed(name: &str) -> ListedTool {
    ListedTool {
        name: name.to_owned(),
        description: format!("{name} on the calendar"),
        input_schema: json!({"type": "object"}),
    }
}

/// The calendar server's tools as `/mcp/v1self` lists them, plus `delete_event` of `/mcp/v1`.
fn calendar_tools() -> Vec<ListedTool> {
    [
        "list_events",
        "get_event",
        "create_event",
        "update_event",
        "respond_to_event",
        "delete_event",
    ]
    .into_iter()
    .map(listed)
    .collect()
}

/// AC-17, R-32: with 0.3 on, a sign-in with the calendar on asks the write scope with the read
/// scopes, never the full calendar scope, and saves the write feature explicitly. The setup
/// sheet has no switch of its own for it.
#[test]
fn with_0_3_on_the_calendar_sign_in_asks_the_write_scope() {
    let google = google(true);
    assert!(
        setup::features(&google)
            .iter()
            .all(|f| f.id != "calendar.events_write"),
        "no switch of its own"
    );
    let chosen = strings(&["calendar", "gmail"]);
    let features = setup::sign_in_features(&google, &chosen);
    assert_eq!(
        features,
        strings(&["calendar", "gmail", "calendar.events_write"])
    );
    let scopes = setup::consent_scopes(&google, &features).unwrap();
    for scope in READ {
        assert!(scopes.iter().any(|s| s == scope), "{scope}");
    }
    assert!(scopes.iter().any(|s| s == WRITE));
    assert!(!scopes.iter().any(|s| s == FULL));

    // Without the calendar, no write scope.
    let mail_only = setup::sign_in_features(&google, &strings(&["gmail"]));
    assert_eq!(mail_only, strings(&["gmail"]));
    let scopes = setup::consent_scopes(&google, &mail_only).unwrap();
    assert!(!scopes.iter().any(|s| s == WRITE));

    // The sign-in saves the feature explicitly, with the scopes Google granted.
    let mut connectors = Connectors::default();
    let granted: Vec<String> = READ
        .iter()
        .map(|s| (*s).to_owned())
        .chain([WRITE.to_owned()])
        .collect();
    setup::add_account(&mut connectors, "google", "work", &features, Some(&granted)).unwrap();
    let saved = &connectors.accounts[0];
    assert!(saved.features.contains(&"calendar.events_write".to_owned()));
    assert_eq!(saved.granted_scopes.as_deref(), Some(granted.as_slice()));
    assert!(setup::may_use(&google, saved, "calendar.events_write"));
    assert_eq!(
        actions::gate(&google, saved, "create_event"),
        Ok(Gate::Confirm)
    );
}

/// AC-17, R-36: with 0.3 off, the consent is the 0.2 one: no write scope, and nothing a page
/// sends can add it. #667: nor mail, which is 0.3 too.
#[test]
fn with_0_3_off_the_sign_in_is_the_0_2_one() {
    let google = google(false);
    let features = setup::sign_in_features(&google, &strings(&["calendar"]));
    assert_eq!(features, strings(&["calendar"]));
    let scopes = setup::consent_scopes(&google, &features).unwrap();
    assert_eq!(scopes, strings(&[READ[0], READ[1]]));
    let error = setup::consent_scopes(&google, &strings(&["calendar", "calendar.events_write"]))
        .unwrap_err();
    assert!(error.contains("events_write"), "{error}");
    // Even an account that holds the feature from a 0.3 sign-in may not add events.
    let from_0_3 = account(
        &["calendar", "calendar.events_write"],
        Some(&[READ[0], READ[1], WRITE]),
    );
    // Review of PR 450: a plain line, never a raw id or a switch that does not exist.
    let error = actions::gate(&google, &from_0_3, "create_event").unwrap_err();
    assert_eq!(error, "create_event is not available in this version");
    assert!(setup::missing(&google, &from_0_3).is_empty());
}

/// AC-17, R-32: the full calendar scope is never asked, also in 0.2.
#[test]
fn the_full_calendar_scope_is_forbidden_in_both_states() {
    for v0_3 in [false, true] {
        assert!(
            google(v0_3).forbidden_scopes.iter().any(|s| s == FULL),
            "{v0_3}"
        );
    }
}

/// AC-17, R-33: two older accounts, one with no saved switches and one whose granted scopes lack
/// the write scope, may not add events and show the sign-in line. So does one with the feature
/// saved but no granted scopes recorded.
#[test]
fn older_accounts_need_a_new_sign_in_to_add_events() {
    let google = google(true);
    let line = "Sign in again to let Hyper add events";
    let no_switches = account(&[], None);
    let read_only = account(
        &["calendar", "gmail", "calendar.events_write"],
        Some(&[READ[0], READ[1]]),
    );
    let unrecorded = account(&["calendar", "calendar.events_write"], None);
    for (name, entry) in [
        ("no saved switches", &no_switches),
        ("no write scope", &read_only),
        ("nothing recorded", &unrecorded),
    ] {
        assert!(
            !setup::may_use(&google, entry, "calendar.events_write"),
            "{name}"
        );
        // #668: accounts without mail saved or granted get the mail line too.
        let events = setup::missing(&google, entry)
            .into_iter()
            .filter(|(feature, _)| feature == "calendar.events_write")
            .map(|(_, line)| line)
            .collect::<Vec<_>>();
        assert_eq!(events, strings(&[line]), "{name}");
        let error = actions::gate(&google, entry, "create_event").unwrap_err();
        assert!(error.contains(line), "{name}: {error}");
    }

    // An account with the calendar off has no line: it reads no events either.
    let mail_only = account(
        &["gmail"],
        Some(&["https://www.googleapis.com/auth/gmail.readonly"]),
    );
    assert!(setup::missing(&google, &mail_only).is_empty());

    // With 0.3 off nothing is offered and no line is shown.
    assert!(setup::missing(&self::google(false), &no_switches).is_empty());
}

/// R-33: a scope Google says it granted covers the narrower one asked; drafts keep working for
/// accounts signed in before scopes were recorded.
#[test]
fn drafts_still_work_for_accounts_without_recorded_scopes() {
    let google = google(true);
    let old = account(&["calendar", "gmail", "gmail.drafts"], None);
    assert_eq!(
        actions::gate(&google, &old, "create_draft"),
        Ok(Gate::Confirm)
    );
}

/// AC-17, R-34: update, answer and delete are refused by the gate and never reach the router,
/// also after the user switches each to "ask" and to "read", and in 0.2 too. The refusal does
/// not mention email.
#[test]
fn changing_answering_or_deleting_events_never_runs() {
    let entry = account(
        &["calendar", "calendar.events_write"],
        Some(&[READ[0], READ[1], WRITE]),
    );
    for v0_3 in [false, true] {
        for switch in [None, Some(ToolAccess::Ask), Some(ToolAccess::Read)] {
            let mut connectors = Connectors::default();
            if let Some(access) = switch {
                for tool in ["update_event", "respond_to_event", "delete_event"] {
                    cs::set_tool(&mut connectors, "google", tool, access, v0_3).unwrap();
                }
            }
            let registry = registry(&connectors, v0_3);
            let google = registry.get("google").unwrap();
            let router = ToolRegistry::built_in().with_connector(google, &calendar_tools());
            for tool in ["update_event", "respond_to_event", "delete_event"] {
                let error = actions::gate(google, &entry, tool).unwrap_err();
                assert_eq!(error, format!("{tool} never runs with this connector"));
                assert!(!error.contains("mail"), "{error}");
                assert_eq!(google.access(tool), ToolAccess::Off);
                assert!(
                    router.get(&format!("google__{tool}")).is_none(),
                    "{tool} {switch:?} {v0_3}"
                );
            }
            // Google's own create_event, with its attendees field, never reaches the router.
            assert!(router.get("google__create_event").is_none(), "{v0_3}");
            assert!(
                router.get("create_event").is_none(),
                "no built-in tool before B3"
            );
        }
    }
}

/// AC-17, R-34: switched to "read", `create_event` would run without the card; the gate says so
/// (the event plan of slice B3 refuses anything but Confirm).
#[test]
fn create_event_switched_to_read_is_not_confirm() {
    let entry = account(
        &["calendar", "calendar.events_write"],
        Some(&[READ[0], READ[1], WRITE]),
    );
    let mut connectors = Connectors::default();
    cs::set_tool(
        &mut connectors,
        "google",
        "create_event",
        ToolAccess::Read,
        true,
    )
    .unwrap();
    let registry = registry(&connectors, true);
    let google = registry.get("google").unwrap();
    assert_ne!(
        actions::gate(google, &entry, "create_event"),
        Ok(Gate::Confirm)
    );
    let action = google
        .actions
        .iter()
        .find(|a| a.tool == "create_event")
        .unwrap();
    assert!(action.plan_only);
    assert_eq!(action.needs.as_deref(), Some("calendar.events_write"));
    assert_eq!(action.enter, "Add to calendar");
}

/// R-26, R-36: "Default for events" is offered on Google's accounts only with 0.3 on, and one
/// account at most holds it.
#[test]
fn one_account_is_the_default_for_events() {
    assert_eq!(
        setup::default_label(&google(true)).as_deref(),
        Some("Default for events")
    );
    assert_eq!(setup::default_label(&google(false)), None);

    let mut connectors = Connectors::default();
    for label in ["personal", "work"] {
        setup::add_account(
            &mut connectors,
            "google",
            label,
            &strings(&["calendar"]),
            None,
        )
        .unwrap();
    }
    cs::set_default_events(&mut connectors, "google:work", true).unwrap();
    cs::set_default_events(&mut connectors, "google:personal", true).unwrap();
    let defaults: Vec<&str> = connectors
        .accounts
        .iter()
        .filter(|a| a.default_events)
        .map(|a| a.label.as_str())
        .collect();
    assert_eq!(defaults, ["personal"]);
    cs::set_default_events(&mut connectors, "google:personal", false).unwrap();
    assert!(connectors.accounts.iter().all(|a| !a.default_events));
    assert!(cs::set_default_events(&mut connectors, "google:gym", true).is_err());
}

/// The new keys survive a save of the `[connectors]` block and read back.
#[test]
fn granted_scopes_and_the_default_are_kept_in_the_config() {
    let mut connectors = Connectors::default();
    let granted = strings(&[READ[0], WRITE]);
    setup::add_account(
        &mut connectors,
        "google",
        "work",
        &strings(&["calendar", "calendar.events_write"]),
        Some(&granted),
    )
    .unwrap();
    cs::set_default_events(&mut connectors, "google:work", true).unwrap();
    let text = cs::write_connectors(hyperme_core::config::DEFAULT_CONFIG, &connectors).unwrap();
    let config =
        hyperme_core::config::Config::parse(&text, std::path::Path::new("config.toml")).unwrap();
    assert_eq!(config.connectors.accounts, connectors.accounts);

    // A sign-in again replaces the granted scopes with what Google granted this time.
    setup::add_account(
        &mut connectors,
        "google",
        "work",
        &strings(&["calendar"]),
        None,
    )
    .unwrap();
    assert_eq!(connectors.accounts[0].granted_scopes, None);
}

/// AC-19, R-35a, R-36: with 0.3 on, the setup sheet's calendar line and the R-35a text; with it
/// off, the 0.2 words.
#[test]
fn the_setup_sheet_says_what_hyper_may_do() {
    let note = "HyperMe can read your calendar and add events to it. It adds an event only after \
                you see it on a card and press Enter. It never changes, answers or deletes your \
                events, and never invites anyone.";
    let on = google(true);
    let calendar = setup::features(&on)
        .into_iter()
        .find(|f| f.id == "calendar")
        .unwrap();
    assert_eq!(
        calendar.label,
        "Calendar: read your events and add the ones you confirm"
    );
    assert_eq!(setup::notes(&on), strings(&[note]));

    let off = google(false);
    let calendar = setup::features(&off)
        .into_iter()
        .find(|f| f.id == "calendar")
        .unwrap();
    assert_eq!(calendar.label, "Calendar: read your events");
    assert!(setup::notes(&off).is_empty());
}

/// AC-19, R-35a, R-36: the Privacy block's Google account carries the R-35a text only with 0.3
/// on.
#[test]
fn the_privacy_block_says_what_hyper_may_do() {
    let granted = strings(&[READ[0], READ[1], WRITE]);
    let mut connectors = Connectors::default();
    let adds = strings(&["calendar", "gmail", "calendar.events_write"]);
    setup::add_account(&mut connectors, "google", "work", &adds, Some(&granted)).unwrap();
    // Signed in before: it reads the calendar but may not add events yet.
    setup::add_account(
        &mut connectors,
        "google",
        "home",
        &strings(&["calendar"]),
        None,
    )
    .unwrap();
    // The calendar off: nothing about the calendar at all.
    setup::add_account(
        &mut connectors,
        "google",
        "mail",
        &strings(&["gmail"]),
        None,
    )
    .unwrap();
    let on = setup::privacy(&registry(&connectors, true), &connectors);
    let [work, home, mail] = &on.accounts[..] else {
        panic!("{:?}", on.accounts);
    };
    assert!(work.notes[0].starts_with("HyperMe can read your calendar and add events"));
    assert_eq!(
        work.reads[0],
        "Calendar: read your events and add the ones you confirm"
    );
    // Review of PR 450: the note and the "add" words only where the account may add events.
    assert!(home.notes.is_empty(), "{home:?}");
    assert_eq!(home.reads, strings(&["Calendar: read your events"]));
    assert!(mail.notes.is_empty(), "{mail:?}");
    assert_eq!(mail.reads, strings(&["Mail: read your inbox"]));

    let off = setup::privacy(&registry(&connectors, false), &connectors);
    assert!(off.accounts.iter().all(|a| a.notes.is_empty()));
    assert_eq!(off.accounts[0].reads[0], "Calendar: read your events");
}
