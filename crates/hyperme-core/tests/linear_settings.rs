//! Spec 382 slice 4: Settings → Connectors for Linear, as the pure logic the page draws. The
//! sheet's write switch and its consent scopes (R-9, AC-6 sheet half), the teams from the
//! account's own `list_teams` with a default and the names the user says (R-15, AC-10 settings
//! half), and the 0.3 switch asked by every Settings path (R-1). Team names are invented; the
//! `list_teams` answer has the shape recorded in slice 1
//! (docs/results/2026-12-03-linear-live-check.md).

use std::path::Path;
use std::sync::Mutex;

use hyperme_core::config::{Config, Connectors};
use hyperme_core::connector_settings::{self as cs, DestinationChoice, DestinationEntry};
use hyperme_core::connector_setup as setup;
use hyperme_core::registry::{Registry, ToolAccess};
use hyperme_core::sync::{SyncError, ToolCaller};
use serde_json::{Value, json};

const DEFAULT_CONFIG: &str = include_str!("../src/config/default-config.toml");

const LINEAR: &str = "[[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"test\"\n";

fn connectors(extra: &str) -> Connectors {
    Config::parse(
        &format!("{DEFAULT_CONFIG}\n{extra}"),
        Path::new("config.toml"),
    )
    .unwrap()
    .connectors
}

fn preset(id: &str) -> hyperme_core::registry::Connector {
    Registry::load(None, &[])
        .unwrap()
        .with_v0_3(true)
        .get(id)
        .cloned()
        .unwrap()
}

/// A fake account server: answers one tool with recorded shapes, one page per call (the last
/// again after that), and counts the calls.
struct Fake {
    pages: Vec<Value>,
    calls: Mutex<Vec<(String, String, Value)>>,
}

impl Fake {
    fn new(answer: Value) -> Self {
        Fake::pages(vec![answer])
    }

    fn pages(pages: Vec<Value>) -> Self {
        Fake {
            pages,
            calls: Mutex::new(Vec::new()),
        }
    }
}

impl ToolCaller for Fake {
    async fn call(&self, server: &str, tool: &str, args: Value) -> Result<Value, SyncError> {
        let mut calls = self.calls.lock().unwrap();
        let page = self.pages[calls.len().min(self.pages.len() - 1)].clone();
        calls.push((server.to_owned(), tool.to_owned(), args));
        Ok(page)
    }
}

/// `list_teams` as slice 1 recorded its keys; the teams are invented.
fn teams_answer() -> Value {
    let team = |id: &str, key: &str, name: &str| {
        json!({ "id": id, "key": key, "name": name, "displayName": name, "icon": null,
                "visibility": "public", "parentId": null,
                "createdAt": "2026-12-01T10:00:00.000Z", "updatedAt": "2026-12-01T10:00:00.000Z" })
    };
    json!({ "teams": [team("uuid-mob", "MOB", "Mobile"), team("uuid-web", "WEB", "Web")],
            "hasNextPage": false })
}

/// AC-6 (sheet half), R-9: the sheet has the switch "Create issues, and close them when you
/// tick them done", on by default; with it off the consent asks for `read` only, with it on
/// for `read` and `write`.
#[test]
fn the_write_switch_decides_the_consent_scopes() {
    let linear = preset("linear");
    let features = setup::features(&linear);
    let write = features.iter().find(|f| f.id == "linear.write").unwrap();
    assert_eq!(
        write.label,
        "Create issues, and close them when you tick them done"
    );
    assert!(write.on_by_default);
    assert_eq!(
        setup::consent_scopes(&linear, &["linear".to_owned()]).unwrap(),
        ["read"]
    );
    assert_eq!(
        setup::consent_scopes(&linear, &["linear".to_owned(), "linear.write".to_owned()]).unwrap(),
        ["read", "write"]
    );
}

/// AC-10 (settings half), R-15: the teams come from the account's own `list_teams`, keyed by
/// the team key Linear takes as `team`, with their names; GitHub has no list (its
/// repositories are typed).
#[tokio::test]
async fn the_teams_come_from_list_teams() {
    let fake = Fake::new(teams_answer());
    let choices = cs::destination_choices(&fake, &preset("linear"))
        .await
        .unwrap();
    assert!(!choices.more);
    assert_eq!(
        choices.teams,
        [
            DestinationChoice {
                id: "MOB".to_owned(),
                name: "Mobile".to_owned()
            },
            DestinationChoice {
                id: "WEB".to_owned(),
                name: "Web".to_owned()
            },
        ]
    );
    let calls = fake.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        (calls[0].0.as_str(), calls[0].1.as_str()),
        ("linear", "list_teams")
    );

    let github = Fake::new(json!({}));
    assert!(
        cs::destination_choices(&github, &preset("github"))
            .await
            .is_err()
    );
    assert!(github.calls.lock().unwrap().is_empty());
}

/// R-12, R-15: the team list is read with the user's tool switch: switched off, it is not
/// called.
#[tokio::test]
async fn a_switched_off_team_list_is_not_called() {
    let mut connectors = connectors(LINEAR);
    cs::set_tool(
        &mut connectors,
        "linear",
        "list_teams",
        ToolAccess::Off,
        true,
    )
    .unwrap();
    let linear = cs::registry(None, &connectors)
        .unwrap()
        .with_v0_3(true)
        .get("linear")
        .cloned()
        .unwrap();
    let fake = Fake::new(teams_answer());
    let error = cs::destination_choices(&fake, &linear).await.unwrap_err();
    assert!(error.contains("list_teams"), "{error}");
    assert!(fake.calls.lock().unwrap().is_empty());
}

/// AC-10 (settings half), R-15: Settings saves the default team and the name the user says;
/// a spoken name that only repeats the team's name is not kept; the default is always one of
/// the teams, the first when none is given; the result is written to the config and reads back.
#[test]
fn settings_saves_the_default_team_and_a_spoken_name() {
    let mut connectors = connectors(LINEAR);
    let picked = [
        DestinationEntry {
            id: "WEB".to_owned(),
            name: "Web".to_owned(),
            said: Some(" website ".to_owned()),
        },
        DestinationEntry {
            id: "MOB".to_owned(),
            name: "Mobile".to_owned(),
            said: Some("mobile".to_owned()),
        },
    ];
    cs::set_destinations(&mut connectors, "linear:test", "MOB", &picked).unwrap();
    let entry = &connectors.accounts[0];
    assert_eq!(entry.default_destination.as_deref(), Some("MOB"));
    assert_eq!(
        entry.destinations,
        [
            DestinationEntry {
                id: "WEB".to_owned(),
                name: "Web".to_owned(),
                said: Some("website".to_owned()),
            },
            DestinationEntry {
                id: "MOB".to_owned(),
                name: "Mobile".to_owned(),
                said: None,
            },
        ]
    );

    let text = cs::write_connectors(DEFAULT_CONFIG, &connectors).unwrap();
    assert!(text.contains("default_destination = \"MOB\""), "{text}");
    let back = Config::parse(&text, Path::new("config.toml")).unwrap();
    assert_eq!(back.connectors.accounts[0], connectors.accounts[0]);

    // No teams clears the default; a default not among the teams is refused.
    let mut other = connectors.clone();
    assert!(cs::set_destinations(&mut other, "linear:test", "OPS", &picked).is_err());
    cs::set_destinations(&mut other, "linear:test", "", &[]).unwrap();
    assert_eq!(other.accounts[0].default_destination, None);
    assert!(other.accounts[0].destinations.is_empty());
    // Teams with no default given: the first is the default, so tickets always have one.
    cs::set_destinations(&mut other, "linear:test", "", &picked).unwrap();
    assert_eq!(
        other.accounts[0].default_destination.as_deref(),
        Some("WEB")
    );
}

/// R-15: a team key or name the config cannot hold is refused before it is saved, and so is a
/// config file that names a default team it does not list.
#[test]
fn odd_teams_are_refused() {
    let mut connectors = connectors(LINEAR);
    let team = |id: &str, name: &str| DestinationEntry {
        id: id.to_owned(),
        name: name.to_owned(),
        said: None,
    };
    for bad in [
        team("", "Mobile"),
        team("MOB TEAM", "Mobile"),
        team("MOB", " "),
    ] {
        assert!(
            cs::set_destinations(
                &mut connectors,
                "linear:test",
                "",
                std::slice::from_ref(&bad)
            )
            .is_err(),
            "{bad:?}"
        );
    }
    assert!(cs::set_destinations(&mut connectors, "linear:nope", "", &[]).is_err());

    let text = format!(
        "{DEFAULT_CONFIG}\n{LINEAR}default_destination = \"OPS\"\n\
         destinations = [{{ id = \"MOB\", name = \"Mobile\" }}]\n"
    );
    assert!(Config::parse(&text, Path::new("config.toml")).is_err());
}

/// R-1: Settings asks the 0.3 switch. A Linear tool switch is refused with it off (Linear is
/// not a connector this version shows) and saved with it on; GitHub's switches work either way.
#[test]
fn tool_switches_ask_the_0_3_switch() {
    for v0_3 in [false, true] {
        let mut connectors = connectors(LINEAR);
        let linear = cs::set_tool(
            &mut connectors,
            "linear",
            "list_teams",
            ToolAccess::Off,
            v0_3,
        );
        assert_eq!(linear.is_ok(), v0_3, "0.3 {v0_3}");
        cs::set_tool(&mut connectors, "github", "get_me", ToolAccess::Off, v0_3).unwrap();
    }
}

/// R-1, R-3: the Add connector sheet offers "Sign in with Linear" only with the 0.3 switch on,
/// ready to use; GitHub's and Google's choices are unchanged.
#[test]
fn add_offers_linear_only_with_0_3() {
    let connectors = connectors("");
    let registry = cs::registry(None, &connectors).unwrap();
    let off = cs::add_choices(&registry.clone().with_v0_3(false), &connectors, true);
    assert!(!off.iter().any(|c| c.id == "linear"));
    let on = cs::add_choices(&registry.with_v0_3(true), &connectors, true);
    let linear = on.iter().find(|c| c.id == "linear").unwrap();
    assert!(linear.ready);
    assert_eq!(linear.note, "Sign in in your browser");
    let names = |choices: &[cs::Choice]| -> Vec<(String, bool, String)> {
        choices
            .iter()
            .filter(|c| c.id != "linear")
            .map(|c| (c.id.clone(), c.ready, c.note.clone()))
            .collect()
    };
    assert_eq!(names(&off), names(&on));
}

/// R-11, R-15: where the team list comes from is preset data; GitHub has none.
#[test]
fn the_team_list_is_preset_data() {
    let linear = preset("linear");
    let action = linear.actions.iter().find(|a| a.ticket).unwrap();
    let list = action.destination.list.as_ref().unwrap();
    assert_eq!(
        (
            list.tool.as_str(),
            list.list.as_str(),
            list.id.as_str(),
            list.name.as_str()
        ),
        ("list_teams", "teams", "key", "name")
    );
    let github = preset("github");
    assert!(github.actions.iter().all(|a| a.destination.list.is_none()));
}

/// Spec 382 design, "Settings → Connectors" 3: the account row says where tickets go once a
/// default team is picked; GitHub's rows are unchanged.
#[test]
fn the_account_row_shows_the_default_team() {
    let connectors = connectors(&format!(
        "{LINEAR}default_destination = \"MOB\"\n\
         destinations = [{{ id = \"MOB\", name = \"Mobile\" }}]\n\n\
         [[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
         default_repo = \"octo/app\"\n"
    ));
    let registry = cs::registry(None, &connectors).unwrap().with_v0_3(true);
    let works = |_: &str, _: &str| cs::AccountHealth::Works { synced: None };
    let rows = cs::list_rows(&registry, &connectors, &works, time::UtcDateTime::now());
    let state = |id: &str| rows.iter().find(|r| r.id == id).unwrap().state.clone();
    assert_eq!(
        state("linear:test"),
        "Works · not synced yet · tickets to Mobile"
    );
    assert_eq!(state("github:work"), "Works · not synced yet");
    let again = |_: &str, _: &str| cs::AccountHealth::SignInAgain;
    let rows = cs::list_rows(&registry, &connectors, &again, time::UtcDateTime::now());
    assert_eq!(
        rows.iter().find(|r| r.id == "linear:test").unwrap().state,
        "Sign in again"
    );
}

/// R-15 (review of PR 433): every page of `list_teams` is read, each asking for the cursor the
/// page before gave; a list longer than the bound says more teams were not shown.
#[tokio::test]
async fn the_teams_come_from_every_page() {
    let team =
        |key: &str, name: &str| json!({ "id": format!("uuid-{key}"), "key": key, "name": name });
    let fake = Fake::pages(vec![
        json!({ "teams": [team("MOB", "Mobile")], "cursor": "page-2", "hasNextPage": true }),
        json!({ "teams": [team("WEB", "Web")], "hasNextPage": false }),
    ]);
    let choices = cs::destination_choices(&fake, &preset("linear"))
        .await
        .unwrap();
    let ids: Vec<&str> = choices.teams.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["MOB", "WEB"]);
    assert!(!choices.more);
    let calls = fake.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].2, json!({}));
    assert_eq!(calls[1].2, json!({ "cursor": "page-2" }));

    // A server that never stops: the bound holds and the page says more were not shown.
    let endless = Fake::new(
        json!({ "teams": [team("MOB", "Mobile")], "cursor": "again", "hasNextPage": true }),
    );
    let choices = cs::destination_choices(&endless, &preset("linear"))
        .await
        .unwrap();
    assert!(choices.more);
    assert_eq!(choices.teams.len(), 1, "a team seen twice is listed once");
    assert_eq!(
        endless.calls.lock().unwrap().len(),
        cs::MAX_DESTINATION_PAGES
    );

    // More pages but no cursor to ask with: what came is kept, marked as cut short.
    let stuck = Fake::new(json!({ "teams": [team("MOB", "Mobile")], "hasNextPage": true }));
    let choices = cs::destination_choices(&stuck, &preset("linear"))
        .await
        .unwrap();
    assert!(choices.more);
    assert_eq!(stuck.calls.lock().unwrap().len(), 1);
}

/// R-15 (review of PR 433): a team name longer than the config keeps is cut, not refused, so
/// one long name never stops the list or the save.
#[tokio::test]
async fn a_long_team_name_is_cut() {
    let long = "Ñ".repeat(120);
    let fake =
        Fake::new(json!({ "teams": [{ "key": "MOB", "name": long }], "hasNextPage": false }));
    let choices = cs::destination_choices(&fake, &preset("linear"))
        .await
        .unwrap();
    let name = &choices.teams[0].name;
    assert_eq!(name.chars().count(), 80);
    let mut connectors = connectors(LINEAR);
    let picked = [DestinationEntry {
        id: "MOB".to_owned(),
        name: name.clone(),
        said: None,
    }];
    cs::set_destinations(&mut connectors, "linear:test", "MOB", &picked).unwrap();
    // A name sent longer than that is cut on save too.
    let picked = [DestinationEntry {
        id: "MOB".to_owned(),
        name: long.clone(),
        said: None,
    }];
    cs::set_destinations(&mut connectors, "linear:test", "MOB", &picked).unwrap();
    assert_eq!(
        connectors.accounts[0].destinations[0].name.chars().count(),
        80
    );
}

/// R-15, R-17 (review of PR 433): spoken names compare as routing does, case and accents
/// folded. One that only repeats its own team's name is dropped; one two teams share, or one
/// that is another team's name, is refused, so a spoken name never fits two teams.
#[test]
fn spoken_names_never_fit_two_teams() {
    let team = |id: &str, name: &str, said: Option<&str>| DestinationEntry {
        id: id.to_owned(),
        name: name.to_owned(),
        said: said.map(str::to_owned),
    };
    let mut connectors = connectors(LINEAR);
    cs::set_destinations(
        &mut connectors,
        "linear:test",
        "DIS",
        &[
            team("DIS", "Diseño", Some("DISEÑO")),
            team("WEB", "Web", Some("página")),
            team("OPS", "Operación", Some("OPERACION")),
        ],
    )
    .unwrap();
    assert_eq!(connectors.accounts[0].destinations[0].said, None);
    assert_eq!(
        connectors.accounts[0].destinations[1].said.as_deref(),
        Some("página")
    );
    // Accents fold: "OPERACION" only repeats "Operación".
    assert_eq!(connectors.accounts[0].destinations[2].said, None);

    let shared = [
        team("MOB", "Mobile", Some("Apps")),
        team("WEB", "Web", Some("apps")),
    ];
    let error = cs::set_destinations(&mut connectors, "linear:test", "MOB", &shared).unwrap_err();
    assert!(error.contains("\"Apps\" would fit two teams"), "{error}");
    let other = [team("MOB", "Mobile", Some("Wéb")), team("WEB", "Web", None)];
    assert!(cs::set_destinations(&mut connectors, "linear:test", "MOB", &other).is_err());
    // The refused saves left the account as it was.
    assert_eq!(
        connectors.accounts[0].default_destination.as_deref(),
        Some("DIS")
    );
}
