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
/// forbidden one. #667 AC-2: mail is offered as before.
#[test]
fn consent_asks_only_for_the_switched_on_scopes() {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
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

/// #667 AC-4, #675 AC-3: nothing is revoked or re-asked. An account that saved mail keeps its
/// switches, and mail and drafts are offered to it.
#[test]
fn an_account_that_saved_mail_keeps_it() {
    let connectors = connectors(
        "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\nfeatures = [\"calendar\", \"gmail\", \"gmail.drafts\"]\n",
    );
    let account = &connectors.accounts[0];
    let registry = cs::registry(None, &connectors).unwrap();
    let google = registry.get("google").unwrap();
    assert_eq!(
        setup::features_on(google, account),
        ["calendar", "gmail", "gmail.drafts"]
    );
    assert!(setup::offered(google, "gmail"));
    assert!(setup::offered(google, "gmail.drafts"));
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
    let registry = cs::registry(None, &connectors).unwrap();
    let block = setup::privacy(&registry, &connectors);
    assert_eq!(block.accounts.len(), 2);
    assert_eq!(block.accounts[0].title, "Google · personal");
    assert_eq!(
        block.accounts[0].reads,
        ["Calendar: read your events", "Mail: read your inbox"]
    );
    assert_eq!(block.accounts[1].reads, ["Calendar: read your events"]);
    // #698: the owner's wording, said plainly: only when you ask.
    assert_eq!(
        block.where_it_goes,
        "Calendar and mail content leaves this Mac only for your own language model provider, \
         under your key, and only when you ask: for a summary, a draft or an answer to your \
         question."
    );
    assert!(block.kept.contains("14 days"));
    assert!(block.kept.contains("never"), "{}", block.kept);
}

/// Spec 381 AC-18 (R-34): Privacy says in plain words that the last messages of one thread go
/// to the answers model provider only on a draft, a summary or a follow-up. #675 AC-6a: no
/// "preview" word is left in it.
#[test]
fn spec381_privacy_says_what_a_mail_request_sends() {
    let connectors = connectors(
        "[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"personal\"\nfeatures = [\"calendar\", \"gmail\"]\n",
    );
    let registry = cs::registry(None, &connectors).unwrap();
    let line = setup::privacy(&registry, &connectors).mail_requests;
    assert!(!line.to_lowercase().contains("preview"), "{line}");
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

/// #668 AC-1: a Google account whose saved switches lack mail shows "Sign in again
/// to let Hyper read your mail": one connected calendar-only in 0.2 (no scopes
/// recorded) and one re-signed calendar-only (scopes recorded). A mail-only account gets no
/// calendar line: only a server whose preset has a `missing` line is offered this way.
#[test]
fn an_account_without_mail_is_offered_mail() {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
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
    let registry = cs::registry(None, &Connectors::default()).unwrap();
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

/// #668 AC-4: the mail line's sheet opens with the saved switches and mail ticked, drafts left
/// as saved; the add-events line's sheet keeps the saved switches, never mail (the write scope
/// has no switch and comes with the calendar).
#[test]
fn only_the_mail_line_ticks_mail() {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    let google = registry.get("google").unwrap();
    let calendar_only = google_account(&["calendar"], None);
    assert_eq!(
        setup::features_for_missing(google, &calendar_only, "gmail"),
        ["calendar", "gmail"]
    );
    assert_eq!(
        setup::features_for_missing(google, &calendar_only, "calendar.events_write"),
        ["calendar"]
    );
}

const DRAFTS_LINE: &str = "Sign in again to let Hyper save drafts";
const MAIL_COMPOSE: &str = "https://www.googleapis.com/auth/gmail.compose";
const DRAFTS_LABEL: &str = "Mail: write drafts for you to send";

/// One invented account of `connector`, "work", with these saved switches and recorded scopes.
fn account_of(connector: &str, features: &[&str], granted: &[&str]) -> cs::AccountEntry {
    connectors(&format!(
        "[[connectors.accounts]]\nconnector = \"{connector}\"\nlabel = \"work\"\nfeatures = {features:?}\ngranted_scopes = {granted:?}\n"
    ))
    .accounts
    .remove(0)
}

/// #990 AC-1, AC-2: Drafts saved on but `gmail.compose` not granted (left unticked on Google's
/// consent page): the account may not draft, its page shows the drafts line, whose sheet keeps
/// Drafts ticked, and Privacy does not list drafts.
#[test]
fn issue990_drafts_not_granted_read_as_off_with_a_line() {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    let google = registry.get("google").unwrap();
    let refused = google_account(&["gmail", "gmail.drafts"], Some(&[MAIL_READ]));
    assert!(!setup::may_use(google, &refused, "gmail.drafts"));
    assert!(setup::may_use(google, &refused, "gmail"));
    assert_eq!(
        setup::missing(google, &refused),
        [pair("gmail.drafts", DRAFTS_LINE)]
    );
    assert!(
        setup::features_for_missing(google, &refused, "gmail.drafts")
            .contains(&"gmail.drafts".to_owned())
    );
    let connectors = Connectors {
        accounts: vec![refused],
        ..Connectors::default()
    };
    let reads = &setup::privacy(&registry, &connectors).accounts[0].reads;
    assert_eq!(reads, &["Mail: read your inbox"]);
}

/// #990 AC-3, AC-4: no drafts line with `gmail.compose` granted, with Drafts switched off, or
/// with no scopes recorded (an older account keeps its saved Drafts); with mail itself not
/// granted, only the mail line shows (its sheet keeps Drafts ticked).
#[test]
fn issue990_no_drafts_line_when_granted_off_or_older() {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    let google = registry.get("google").unwrap();
    let granted = google_account(&["gmail", "gmail.drafts"], Some(&[MAIL_READ, MAIL_COMPOSE]));
    let switched_off = google_account(&["gmail"], Some(&[MAIL_READ]));
    let older = google_account(&["gmail", "gmail.drafts"], None);
    for (name, account) in [
        ("granted", &granted),
        ("off", &switched_off),
        ("older", &older),
    ] {
        assert!(setup::missing(google, account).is_empty(), "{name}");
    }
    assert!(setup::may_use(google, &granted, "gmail.drafts"));
    assert!(setup::may_use(google, &older, "gmail.drafts"));
    let connectors = Connectors {
        accounts: vec![granted],
        ..Connectors::default()
    };
    assert!(
        setup::privacy(&registry, &connectors).accounts[0]
            .reads
            .contains(&DRAFTS_LABEL.to_owned())
    );
    let no_mail = google_account(&["gmail", "gmail.drafts"], Some(&CALENDAR_READ));
    assert_eq!(setup::missing(google, &no_mail), [pair("gmail", MAIL_LINE)]);
    assert!(!setup::may_use(google, &no_mail, "gmail.drafts"));
}

/// #990 AC-5: every optional switch follows what was granted once scopes are recorded: Linear's
/// write and GitHub's private repositories (`repo`, which also covers `public_repo`). Neither
/// has a line of its own.
#[test]
fn issue990_every_optional_switch_follows_the_grant() {
    let registry = cs::registry(None, &Connectors::default()).unwrap();
    let linear = registry.get("linear").unwrap();
    let github = registry.get("github").unwrap();
    let read_only = account_of("linear", &["linear", "linear.write"], &["read"]);
    let write = account_of("linear", &["linear", "linear.write"], &["read", "write"]);
    assert!(!setup::may_use(linear, &read_only, "linear.write"));
    assert!(setup::may_use(linear, &write, "linear.write"));
    assert!(setup::missing(linear, &read_only).is_empty());
    let public = account_of("github", &["issues", "issues.private"], &["public_repo"]);
    let private = account_of("github", &["issues", "issues.private"], &["repo"]);
    assert!(!setup::may_use(github, &public, "issues.private"));
    assert!(setup::may_use(github, &private, "issues.private"));
    assert!(setup::may_use(github, &private, "issues"));
}
