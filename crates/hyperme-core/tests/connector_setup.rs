//! Slice 6 of specs/97-google-connectors: the setup sheet's logic. Scope switches, labels,
//! several accounts, the "In production" check and the Privacy block. Tests cite
//! `specs/97-google-connectors/spec.md`.

use std::path::Path;

use hyperme_core::config::{Config, Connectors, DEFAULT_CONFIG};
use hyperme_core::connector_settings as cs;
use hyperme_core::connector_setup as setup;

fn connectors(extra: &str) -> Connectors {
    Config::parse(
        &format!("{DEFAULT_CONFIG}\n{extra}"),
        Path::new("config.toml"),
    )
    .unwrap()
    .connectors
}

fn on(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

/// R-14, AC-7: the sheet offers one switch per server and per optional scope, all on by default
/// (drafts too, per G-2). The consent asks only for the scopes switched on, and never for a
/// forbidden one. #667 AC-2: with the 0.3 switch on, mail is offered as before.
#[test]
fn consent_asks_only_for_the_switched_on_scopes() {
    let registry = cs::registry(None, &Connectors::default())
        .unwrap()
        .with_v0_3(true);
    let google = registry.get("google").unwrap();
    let features = setup::features(google);
    let shown: Vec<(&str, &str, bool)> = features
        .iter()
        .map(|f| (f.id.as_str(), f.label.as_str(), f.on_by_default))
        .collect();
    assert_eq!(
        shown,
        [
            (
                "calendar",
                "Calendar: read your events and add the ones you confirm",
                true
            ),
            ("gmail", "Mail: read your inbox", true),
            ("gmail.drafts", "Mail: write drafts for you to send", true),
        ]
    );

    let calendar_only = setup::consent_scopes(google, &on(&["calendar"])).unwrap();
    assert_eq!(
        calendar_only,
        [
            "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
            "https://www.googleapis.com/auth/calendar.events.readonly",
        ]
    );
    let mail = setup::consent_scopes(google, &on(&["gmail"])).unwrap();
    assert_eq!(mail, ["https://www.googleapis.com/auth/gmail.readonly"]);
    let all = setup::consent_scopes(google, &on(&["calendar", "gmail", "gmail.drafts"])).unwrap();
    assert!(all.contains(&"https://www.googleapis.com/auth/gmail.compose".to_owned()));
    for scopes in [&calendar_only, &mail, &all] {
        for banned in ["gmail.send", "gmail.modify", "https://mail.google.com/"] {
            assert!(scopes.iter().all(|s| !s.contains(banned)), "{banned}");
        }
    }

    assert!(
        setup::consent_scopes(google, &[]).is_err(),
        "nothing switched on"
    );
    assert!(
        setup::consent_scopes(google, &on(&["gmail.drafts"])).is_err(),
        "drafts need mail"
    );
    assert!(setup::consent_scopes(google, &on(&["photos"])).is_err());
}

/// #667 AC-1: with the 0.3 switch off (every fresh 0.2 install), Google's sign-in offers only
/// the calendar and asks only its scopes; a sign-in naming a mail switch is refused.
#[test]
fn with_0_3_off_google_sign_in_asks_only_for_the_calendar() {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    let google = registry.get("google").unwrap();
    let shown: Vec<(String, String)> = setup::features(google)
        .into_iter()
        .map(|f| (f.id, f.label))
        .collect();
    assert_eq!(
        shown,
        [(
            "calendar".to_owned(),
            "Calendar: read your events".to_owned()
        )]
    );
    let defaults = setup::sign_in_features(google, &on(&["calendar"]));
    let scopes = setup::consent_scopes(google, &defaults).unwrap();
    assert_eq!(
        scopes,
        [
            "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
            "https://www.googleapis.com/auth/calendar.events.readonly",
        ]
    );
    for mail in [
        &["gmail"][..],
        &["calendar", "gmail"],
        &["calendar", "gmail", "gmail.drafts"],
    ] {
        assert!(
            setup::consent_scopes(google, &on(mail)).is_err(),
            "{mail:?}"
        );
    }
}

/// #667 AC-4: nothing is revoked or re-asked. An account that saved mail keeps its switches with
/// 0.3 off, and with 0.3 on mail is offered to it again as before.
#[test]
fn an_account_that_saved_mail_keeps_it_across_the_0_3_switch() {
    let connectors = connectors(
        "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\nfeatures = [\"calendar\", \"gmail\", \"gmail.drafts\"]\n",
    );
    let account = &connectors.accounts[0];
    let off = cs::registry(None, &connectors).unwrap();
    let google_off = off.get("google").unwrap();
    assert_eq!(
        setup::features_on(google_off, account),
        ["calendar", "gmail", "gmail.drafts"]
    );
    assert!(!setup::offered(google_off, "gmail"));
    let on = cs::registry(None, &connectors).unwrap().with_v0_3(true);
    let google_on = on.get("google").unwrap();
    assert!(setup::offered(google_on, "gmail"));
    assert!(setup::offered(google_on, "gmail.drafts"));
}

/// R-14: a preset that would ask for a forbidden scope does not load.
#[test]
fn a_preset_cannot_ask_for_a_forbidden_scope() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("forbidden");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("bad.toml"),
        r#"
id = "bad"
name = "Bad"
kind = "oauth-mcp"
auth_url = "https://a.example/auth"
token_url = "https://a.example/token"
forbidden_scopes = ["send"]

[[servers]]
id = "mail"
url = "https://a.example/mcp"
scopes = ["read"]
optional_scopes = { more = ["send"] }
"#,
    )
    .unwrap();
    let error = cs::registry(Some(&dir), &Connectors::default())
        .unwrap_err()
        .to_string();
    assert!(error.contains("send"), "{error}");
}

/// R-11, AC-5: several accounts per connector, each with a label the user can say; "in my
/// work calendar" picks the work account, and with no label named the first account on.
#[test]
fn labels_pick_the_account() {
    let mut connectors = Connectors::default();
    setup::add_account(
        &mut connectors,
        "google",
        "personal",
        &on(&["calendar", "gmail"]),
        None,
    )
    .unwrap();
    setup::add_account(&mut connectors, "google", "Work", &on(&["calendar"]), None).unwrap();
    assert_eq!(
        connectors.accounts[1].label, "work",
        "labels are lowercased"
    );
    assert_eq!(connectors.accounts[1].features, ["calendar"]);

    let pick = |connectors: &Connectors, text: &str| {
        setup::account_for(text, "google", connectors).map(|a| a.label.clone())
    };
    assert_eq!(
        pick(&connectors, "what's in my work calendar today").as_deref(),
        Some("work")
    );
    assert_eq!(
        pick(&connectors, "Hyper, read my Personal inbox").as_deref(),
        Some("personal")
    );
    assert_eq!(
        pick(&connectors, "what's next").as_deref(),
        Some("personal")
    );
    assert_eq!(
        pick(&connectors, "networking event").as_deref(),
        Some("personal"),
        "whole words only"
    );

    connectors.accounts[0].enabled = false;
    assert_eq!(pick(&connectors, "what's next").as_deref(), Some("work"));
    assert_eq!(
        pick(&connectors, "my personal calendar"),
        None,
        "an account switched off is not used"
    );
}

/// R-11: a label is a short name, one per account; signing in again with the same label
/// replaces that account's switches.
#[test]
fn labels_are_checked() {
    let mut connectors = Connectors::default();
    for bad in ["", "two words", "😀", "a-very-long-label-that-nobody-says"] {
        assert!(
            setup::add_account(&mut connectors, "google", bad, &on(&["calendar"]), None).is_err(),
            "{bad:?}"
        );
    }
    setup::add_account(&mut connectors, "google", "home", &on(&["calendar"]), None).unwrap();
    setup::add_account(&mut connectors, "google", "home", &on(&["gmail"]), None).unwrap();
    assert_eq!(connectors.accounts.len(), 1);
    assert_eq!(connectors.accounts[0].features, ["gmail"]);
}

/// R-12: disconnecting removes the account from the config, and its tool switches stay with
/// the connector.
#[test]
fn removing_an_account_leaves_the_others() {
    let mut connectors = connectors(
        "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\n\n[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"work\"\n",
    );
    setup::remove_account(&mut connectors, "google:work").unwrap();
    assert_eq!(connectors.accounts.len(), 1);
    assert!(setup::remove_account(&mut connectors, "google:work").is_err());
    let text = cs::write_connectors(DEFAULT_CONFIG, &connectors).unwrap();
    assert!(!text.contains("label = \"work\""));
    assert!(text.contains("label = \"personal\""));
}

/// R-10a, AC-4a (fake part): a client whose refresh tokens expire within a week is a project
/// left in "Testing"; one with no expiry, or a long one, is not.
#[test]
fn a_week_long_refresh_token_means_testing() {
    assert!(setup::in_testing(Some(604_799)));
    assert!(setup::in_testing(Some(3_600)));
    assert!(!setup::in_testing(None));
    assert!(!setup::in_testing(Some(180 * 86_400)));
}

/// R-24: the Privacy block names each connected account, what is read, where it goes and
/// how long it is kept.
#[test]
fn privacy_names_each_account_and_what_is_read() {
    let connectors = connectors(
        "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\nfeatures = [\"calendar\", \"gmail\"]\n\n[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"work\"\nfeatures = [\"calendar\"]\n",
    );
    let registry = cs::registry(None, &connectors).unwrap().with_v0_3(true);
    let block = setup::privacy(&registry, &connectors);
    assert_eq!(block.accounts.len(), 2);
    assert_eq!(block.accounts[0].title, "Google · personal");
    assert_eq!(
        block.accounts[0].reads,
        ["Calendar: read your events", "Mail: read your inbox"]
    );
    assert_eq!(block.accounts[1].reads, ["Calendar: read your events"]);
    assert!(block.where_it_goes.contains("language model provider"));
    assert!(block.kept.contains("14 days"));
    assert!(block.kept.contains("never"), "{}", block.kept);
}

/// #667 AC-3: with the 0.3 switch off, Privacy says nothing about mail, even for an account
/// that saved mail: HyperMe reads none of it.
#[test]
fn with_0_3_off_privacy_names_only_the_calendar() {
    let connectors = connectors(
        "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\nfeatures = [\"calendar\", \"gmail\"]\n",
    );
    let registry = cs::registry(None, &connectors).unwrap();
    let block = setup::privacy(&registry, &connectors);
    assert_eq!(block.accounts[0].reads, ["Calendar: read your events"]);
    for text in [&block.where_it_goes, &block.kept] {
        assert!(!text.to_lowercase().contains("mail"), "{text}");
    }
    assert!(block.where_it_goes.contains("language model provider"));
    assert!(block.kept.contains("7 days ahead"), "{}", block.kept);
}

/// Spec 381 AC-18 (R-34): with the 0.3 preview on, Privacy says in plain words that the last
/// messages of one thread go to the answers model provider only on a draft, a summary or a
/// follow-up; with it off, the line is not there.
#[test]
fn spec381_privacy_says_what_a_mail_request_sends_only_with_0_3_on() {
    let connectors = connectors(
        "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\nfeatures = [\"calendar\", \"gmail\"]\n",
    );
    let off = cs::registry(None, &connectors).unwrap();
    assert_eq!(setup::privacy(&off, &connectors).mail_requests, None);
    let on = cs::registry(None, &connectors).unwrap().with_v0_3(true);
    let line = setup::privacy(&on, &connectors).mail_requests.unwrap();
    for words in [
        "last messages of one",
        "answers model provider",
        "only when you ask for a draft, a summary or",
        "follow-up",
    ] {
        assert!(line.contains(words), "{words}: {line}");
    }
}

/// #216: an empty Label (its "personal" is placeholder text) becomes "personal", and a label that
/// can't be used is refused, both before the browser opens, so no unlabelled sign-in is stored.
#[test]
fn an_empty_label_becomes_personal_before_sign_in() {
    use hyperme_core::connector_setup::account_label;
    assert_eq!(account_label("").unwrap(), "personal");
    assert_eq!(account_label("   ").unwrap(), "personal");
    assert_eq!(account_label(" Work ").unwrap(), "work");
    assert!(account_label("my work").is_err());
    assert!(account_label("1st").is_err());
}

const MAIL_LINE: &str = "Sign in again to let Hyper read your mail";
const EVENTS_LINE: &str = "Sign in again to let Hyper add events";
const CALENDAR_READ: [&str; 2] = [
    "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
    "https://www.googleapis.com/auth/calendar.events.readonly",
];
const CALENDAR_WRITE: &str = "https://www.googleapis.com/auth/calendar.events";
const MAIL_READ: &str = "https://www.googleapis.com/auth/gmail.readonly";

/// One invented Google account, "work", with these saved switches and recorded scopes.
fn google_account(features: &[&str], granted: Option<&[&str]>) -> cs::AccountEntry {
    let granted = granted.map_or(String::new(), |scopes| {
        format!("granted_scopes = {scopes:?}\n")
    });
    connectors(&format!(
        "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"work\"\nfeatures = {features:?}\n{granted}"
    ))
    .accounts
    .remove(0)
}

fn pair(feature: &str, line: &str) -> (String, String) {
    (feature.to_owned(), line.to_owned())
}

/// #668 AC-1: with 0.3 on, a Google account whose saved switches lack mail shows "Sign in again
/// to let Hyper read your mail": one connected calendar-only while 0.3 was off (no scopes
/// recorded) and one re-signed calendar-only (scopes recorded). A mail-only account gets no
/// calendar line: only a server whose preset has a `missing` line is offered this way.
#[test]
fn an_account_without_mail_is_offered_mail_with_0_3_on() {
    let registry = cs::registry(None, &Connectors::default())
        .unwrap()
        .with_v0_3(true);
    let google = registry.get("google").unwrap();
    let calendar_only = google_account(&["calendar"], None);
    let re_signed = google_account(
        &["calendar", "calendar.events_write"],
        Some(&[CALENDAR_READ[0], CALENDAR_READ[1], CALENDAR_WRITE]),
    );
    assert_eq!(
        setup::missing(google, &calendar_only),
        [
            pair("calendar.events_write", EVENTS_LINE),
            pair("gmail", MAIL_LINE)
        ]
    );
    assert_eq!(
        setup::missing(google, &re_signed),
        [pair("gmail", MAIL_LINE)]
    );
    let mail_only = google_account(&["gmail"], Some(&[MAIL_READ]));
    assert!(setup::missing(google, &mail_only).is_empty());
}

/// #668 AC-2: no mail line for an account that may read mail: a 0.1 account with mail saved
/// and no scopes recorded, a 0.3 account with mail saved and granted, and an account with no
/// saved switches (it has the defaults, mail among them). An account that saved mail but whose
/// recorded scopes lack it (Google's consent screen left it unticked) gets the line.
#[test]
fn an_account_that_may_read_mail_gets_no_mail_line() {
    let registry = cs::registry(None, &Connectors::default())
        .unwrap()
        .with_v0_3(true);
    let google = registry.get("google").unwrap();
    let from_0_1 = google_account(&["calendar", "gmail", "gmail.drafts"], None);
    let granted = google_account(
        &["calendar", "calendar.events_write", "gmail"],
        Some(&[
            CALENDAR_READ[0],
            CALENDAR_READ[1],
            CALENDAR_WRITE,
            MAIL_READ,
        ]),
    );
    let defaults = google_account(&[], None);
    for (name, account) in [
        ("0.1", &from_0_1),
        ("granted", &granted),
        ("defaults", &defaults),
    ] {
        let missing = setup::missing(google, account);
        assert!(
            missing.iter().all(|(feature, _)| feature != "gmail"),
            "{name}: {missing:?}"
        );
    }
    let unticked = google_account(
        &["calendar", "calendar.events_write", "gmail"],
        Some(&[CALENDAR_READ[0], CALENDAR_READ[1], CALENDAR_WRITE]),
    );
    assert_eq!(
        setup::missing(google, &unticked),
        [pair("gmail", MAIL_LINE)]
    );
}

/// #668 AC-3: with 0.3 off, mail is not offered, so no account shows the mail line, and the
/// line's sheet would keep the saved switches.
#[test]
fn with_0_3_off_no_account_is_offered_mail() {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    let google = registry.get("google").unwrap();
    for account in [
        google_account(&["calendar"], None),
        google_account(&["calendar"], Some(&CALENDAR_READ)),
        google_account(&["calendar", "gmail"], Some(&CALENDAR_READ)),
    ] {
        assert!(
            setup::missing(google, &account).is_empty(),
            "{:?}",
            account.features
        );
        assert_eq!(setup::sign_in_again(google, &account), account.features);
    }
}

/// #668 AC-4: the line's sheet opens with the saved switches and mail ticked; a 0.1 account
/// that may read mail keeps its switches, plus only adding events (its own line, R-33).
#[test]
fn signing_in_from_the_mail_line_ticks_mail() {
    let registry = cs::registry(None, &Connectors::default())
        .unwrap()
        .with_v0_3(true);
    let google = registry.get("google").unwrap();
    let calendar_only = google_account(
        &["calendar", "calendar.events_write"],
        Some(&[CALENDAR_READ[0], CALENDAR_READ[1], CALENDAR_WRITE]),
    );
    assert_eq!(
        setup::sign_in_again(google, &calendar_only),
        ["calendar", "calendar.events_write", "gmail"]
    );
    let from_0_1 = google_account(&["calendar", "gmail"], None);
    assert_eq!(
        setup::sign_in_again(google, &from_0_1),
        ["calendar", "gmail", "calendar.events_write"]
    );
}
