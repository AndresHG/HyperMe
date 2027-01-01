//! Spec 27 slice 7 (#282): "Hyper, create a ticket for this in GitHub". The built-in
//! `create_ticket` tool, the plan a valid call becomes (destination, preview, the one write),
//! and reading the created issue. Defaults follow the owner's decisions of 29 November 2026
//! (docs/research/2026-11-29-trackers.md): the destination from Settings, changed by voice;
//! nobody assigned; issues only. Tests cite spec 27's AC-n and R-n.

use std::path::Path;

use hyperme_core::commands::ticket::{self, TicketError};
use hyperme_core::commands::tools::{ToolClass, ToolRegistry};
use hyperme_core::config::{Config, Connectors};
use hyperme_core::connector_settings as cs;
use hyperme_core::registry::Registry;
use serde_json::json;

const DEFAULT_CONFIG: &str = include_str!("../src/config/default-config.toml");

fn connectors(accounts: &str) -> Connectors {
    Config::parse(
        &format!("{DEFAULT_CONFIG}\n{accounts}"),
        Path::new("config.toml"),
    )
    .unwrap()
    .connectors
}

fn registry(connectors: &Connectors) -> Registry {
    cs::registry(None, connectors).unwrap()
}

const WORK: &str = "[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\ndefault_repo = \"AndresHG/HyperMe\"\nrepos = [\"AndresHG/dotfiles\", \"acme/mobile-app\"]\n";

/// R-13, R-14: the ticket tool is an outside tool, offered only when a tracker account is
/// connected and on.
#[test]
fn the_ticket_tool_comes_with_a_tracker_account() {
    let none = connectors("");
    let tools = ToolRegistry::built_in().with_tickets(&registry(&none), &none);
    assert!(tools.get(ticket::CREATE_TICKET).is_none());

    let work = connectors(WORK);
    let tools = ToolRegistry::built_in().with_tickets(&registry(&work), &work);
    let tool = tools.get(ticket::CREATE_TICKET).unwrap();
    assert_eq!(tool.class, ToolClass::Outside);
    assert!(tool.accepts(&json!({"title": "Crash on wake"})));
    assert!(!tool.accepts(&json!({"body": "no title"})));

    let off = connectors(&format!("{WORK}enabled = false\n"));
    let tools = ToolRegistry::built_in().with_tickets(&registry(&off), &off);
    assert!(tools.get(ticket::CREATE_TICKET).is_none());
}

/// AC-8, D-3, D-4: the plan goes to the default repository, creates with `issue_write`,
/// assigns nobody, and the preview names where and what before ↵.
#[test]
fn a_ticket_goes_to_the_default_repository_with_nobody_assigned() {
    let work = connectors(WORK);
    let plan = ticket::plan(
        &json!({"title": "Crash on wake", "body": "The pill stays grey after sleep."}),
        &registry(&work),
        &work,
    )
    .unwrap();
    assert_eq!(plan.preview.account(), "github:work");
    assert_eq!(plan.server, "issues");
    assert_eq!(plan.tool, "issue_write");
    assert_eq!(
        plan.preview.arguments(),
        &json!({
            "method": "create",
            "owner": "AndresHG",
            "repo": "HyperMe",
            "title": "Crash on wake",
            "body": "The pill stays grey after sleep.",
        })
    );
    assert_eq!(plan.preview.title, "New issue in GitHub · work");
    assert_eq!(plan.preview.enter, "Create issue");
    assert_eq!(
        plan.preview.lines,
        [
            ("Repository".to_owned(), "AndresHG/HyperMe".to_owned()),
            ("Title".to_owned(), "Crash on wake".to_owned()),
            (
                "Text".to_owned(),
                "The pill stays grey after sleep.".to_owned()
            ),
        ]
    );
}

/// D-3: a repository said aloud picks it from Settings' list by its name; labels only when
/// said.
#[test]
fn a_repository_said_aloud_picks_it_by_name() {
    let work = connectors(WORK);
    let plan = ticket::plan(
        &json!({"title": "Dark mode", "repo": "the Mobile App", "labels": ["bug"]}),
        &registry(&work),
        &work,
    )
    .unwrap();
    assert_eq!(plan.preview.arguments()["owner"], "acme");
    assert_eq!(plan.preview.arguments()["repo"], "mobile-app");
    assert_eq!(plan.preview.arguments()["labels"], json!(["bug"]));
    assert!(plan.preview.arguments().get("assignees").is_none());
}

/// D-3: a repository HyperMe does not know, or no default, stops before any write with a
/// message that says where to set it.
#[test]
fn an_unknown_or_missing_repository_stops_before_any_write() {
    let work = connectors(WORK);
    let error = ticket::plan(
        &json!({"title": "X", "repo": "kernel"}),
        &registry(&work),
        &work,
    )
    .unwrap_err();
    assert_eq!(error, TicketError::UnknownRepo("kernel".to_owned()));
    assert!(error.to_string().contains("Settings"), "{error}");

    let bare = connectors("[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n");
    let error = ticket::plan(&json!({"title": "X"}), &registry(&bare), &bare).unwrap_err();
    assert_eq!(error, TicketError::NoDefault);
    assert!(error.to_string().contains("Settings"), "{error}");
}

/// R-14: a ticket tool the user switched off never plans a write.
#[test]
fn a_ticket_tool_switched_off_plans_nothing() {
    let work = connectors(&format!(
        "{WORK}\n[connectors.tools.github]\noff = [\"issue_write\"]\n"
    ));
    let error = ticket::plan(&json!({"title": "X"}), &registry(&work), &work).unwrap_err();
    assert!(matches!(error, TicketError::Refused(_)), "{error:?}");
}

/// AC-8: the card after ↵ shows the new issue's number and link, from either answer shape.
#[test]
fn the_created_issue_is_read_from_the_answer() {
    let minimal = json!({"content": [{"type": "text", "text": "{\"id\":\"3101\",\"url\":\"https://github.com/AndresHG/HyperMe/issues/350\"}"}]});
    let created = ticket::created(&minimal).unwrap();
    assert_eq!(created.number, Some(350));
    assert_eq!(
        created.url,
        "https://github.com/AndresHG/HyperMe/issues/350"
    );

    let full = json!({"structuredContent": {"number": 351, "html_url": "https://github.com/AndresHG/HyperMe/issues/351"}});
    assert_eq!(ticket::created(&full).unwrap().number, Some(351));
    assert!(ticket::created(&json!({"content": []})).is_none());
}

/// Settings: a repository is `owner/name`; anything else is refused before it is saved.
#[test]
fn repositories_are_owner_and_name() {
    assert!(ticket::check_repo("AndresHG/HyperMe").is_ok());
    assert!(ticket::check_repo("acme/mobile-app.v2").is_ok());
    for bad in ["HyperMe", "a/b/c", "/x", "x/", "a b/c", ""] {
        assert!(ticket::check_repo(bad).is_err(), "{bad}");
    }
}

/// D-3: Settings saves the default and the other repositories, drops blanks and repeats, and
/// refuses a malformed one without changing anything.
#[test]
fn settings_save_the_repositories() {
    let mut work =
        connectors("[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n");
    cs::set_repos(
        &mut work,
        "github:work",
        " AndresHG/HyperMe ",
        &[
            "acme/app".to_owned(),
            "".to_owned(),
            "AndresHG/HyperMe".to_owned(),
            "acme/app".to_owned(),
        ],
    )
    .unwrap();
    assert_eq!(
        work.accounts[0].default_repo.as_deref(),
        Some("AndresHG/HyperMe")
    );
    assert_eq!(work.accounts[0].repos, ["acme/app"]);
    assert!(cs::set_repos(&mut work, "github:work", "nope", &[]).is_err());
    assert_eq!(
        work.accounts[0].default_repo.as_deref(),
        Some("AndresHG/HyperMe")
    );
    assert!(cs::set_repos(&mut work, "github:home", "a/b", &[]).is_err());
}

/// Coordinator's review of PR 345: a name two repositories share is refused with both, never
/// the first taken.
#[test]
fn a_name_two_repositories_share_is_refused() {
    let work = connectors(
        "[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\ndefault_repo = \"a/app\"\nrepos = [\"b/app\"]\n",
    );
    let error = ticket::plan(
        &json!({"title": "X", "repo": "app"}),
        &registry(&work),
        &work,
    )
    .unwrap_err();
    assert_eq!(
        error,
        TicketError::Ambiguous(
            "app".to_owned(),
            vec!["a/app".to_owned(), "b/app".to_owned()]
        )
    );
    assert!(error.to_string().contains("a/app or b/app"), "{error}");
    // The full name still picks one.
    let plan = ticket::plan(
        &json!({"title": "X", "repo": "b/app"}),
        &registry(&work),
        &work,
    )
    .unwrap();
    assert_eq!(plan.preview.arguments()["owner"], "b");
}

/// Review of PR 345: with two GitHub accounts, a repository said picks the account that lists
/// it, and with none said the first account that has a default is used.
#[test]
fn every_tracker_account_is_searched() {
    let two = connectors(
        "[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"home\"\n\n[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\ndefault_repo = \"acme/api\"\nrepos = [\"acme/mobile-app\"]\n",
    );
    let plan = ticket::plan(&json!({"title": "X"}), &registry(&two), &two).unwrap();
    assert_eq!(plan.preview.account(), "github:work");
    assert_eq!(plan.preview.arguments()["repo"], "api");
    let plan = ticket::plan(
        &json!({"title": "X", "repo": "mobile app"}),
        &registry(&two),
        &two,
    )
    .unwrap();
    assert_eq!(plan.preview.account(), "github:work");
    assert_eq!(plan.preview.title, "New issue in GitHub · work");
}
