//! Spec 382 slice 3: the registry half of Linear. The 0.3 preview level and where it is asked
//! (R-1, AC-1), the discovered sign-in kind (R-3), the new ticket action and pull keys with
//! GitHub's defaults (R-14, AC-2), typed pull arguments, `unlisted = "off"` and `merge_*`
//! forbidden (R-12, AC-8), and `presets/linear.toml` from the tools recorded in slice 1
//! (`tests/fixtures/linear-tools.txt`). Team and issue names are invented.

use std::collections::BTreeMap;
use std::path::Path;

use hyperme_core::commands::ticket;
use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::config::Config;
use hyperme_core::connector_settings as cs;
use hyperme_core::preview;
use hyperme_core::registry::{Auth, Preview, Registry, ToolAccess, ToolLists};
use hyperme_core::sync;
use serde_json::json;

const DEFAULT_CONFIG: &str = include_str!("../src/config/default-config.toml");
const RECORDED: &str = include_str!("fixtures/linear-tools.txt");

const LINEAR: &str = "[[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"test\"\n\
                      features = [\"linear\", \"linear.write\"]\n";

fn config(v0_2: bool, v0_3: bool, extra: &str) -> Config {
    let text = DEFAULT_CONFIG
        .replace("v0_2 = false", &format!("v0_2 = {v0_2}"))
        .replace("v0_3 = false", &format!("v0_3 = {v0_3}"));
    Config::parse(&format!("{text}\n{extra}"), Path::new("config.toml")).unwrap()
}

/// The registry as the app builds it for tickets, jobs and close offers.
fn gated(config: &Config) -> Registry {
    preview::gate_pulls(cs::registry(None, &config.connectors).unwrap(), config)
}

fn linear() -> hyperme_core::registry::Connector {
    Registry::load(None, &[])
        .unwrap()
        .with_v0_3(true)
        .get("linear")
        .cloned()
        .expect("the Linear preset is built in")
}

/// The recorded tools/list: (name, read-only).
fn recorded() -> Vec<(&'static str, bool)> {
    RECORDED
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| {
            let (name, hint) = line.split_once(' ').unwrap();
            (name, hint == "read")
        })
        .collect()
}

/// R-1: each preset says which preview it waits for; `true` still means 0.2, and 0.3 needs
/// both switches, since it builds on 0.2.
#[test]
fn each_preset_names_its_preview() {
    let registry = Registry::load(None, &[]).unwrap().with_v0_3(true);
    let level = |id: &str| registry.get(id).unwrap().preview;
    assert_eq!(level("google"), Preview::None);
    assert_eq!(level("github"), Preview::V0_2);
    assert_eq!(level("linear"), Preview::V0_3);

    for (v0_2, v0_3) in [(false, false), (true, false), (false, true), (true, true)] {
        assert!(Preview::None.allowed(v0_2, v0_3));
        assert_eq!(Preview::V0_2.allowed(v0_2, v0_3), v0_2);
        assert_eq!(Preview::V0_3.allowed(v0_2, v0_3), v0_2 && v0_3);
    }
}

/// R-1, AC-1: a 0.3 preset is not in the registry unless the registry was told the 0.3 switch
/// is on, so a path that forgets to ask hides it rather than showing it.
#[test]
fn a_0_3_preset_is_hidden_until_the_switch_is_on() {
    let plain = Registry::load(None, &[]).unwrap();
    assert!(plain.get("linear").is_none());
    assert!(plain.connectors().iter().all(|c| c.id != "linear"));
    assert!(plain.get("github").is_some() && plain.get("google").is_some());

    for (v0_2, v0_3, shown) in [
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (true, true, true),
    ] {
        let registry = gated(&config(v0_2, v0_3, ""));
        assert_eq!(registry.get("linear").is_some(), shown, "{v0_2} {v0_3}");
        assert_eq!(
            registry.connectors().iter().any(|c| c.id == "linear"),
            shown
        );
    }
}

/// R-1, AC-1: with the 0.3 switch off, a Linear account already in the config is inert: no
/// ticket tool of its own, no plan, no job, nothing offered in Settings.
#[test]
fn a_linear_account_is_inert_with_the_switch_off() {
    let config = config(true, false, LINEAR);
    let registry = gated(&config);
    let tools = ToolRegistry::built_in().with_tickets(&registry, &config.connectors);
    assert!(tools.get(ticket::CREATE_TICKET).is_none());
    assert_eq!(
        ticket::plan(&json!({"title": "x"}), &registry, &config.connectors)
            .unwrap_err()
            .to_string(),
        "Connect GitHub in Settings → Connectors to create tickets"
    );
    assert!(sync::sync_jobs(&registry, &config.connectors).is_empty());

    let offered = |v0_2, v0_3| {
        let config = self::config(v0_2, v0_3, LINEAR);
        cs::add_choices(&gated(&config), &config.connectors, v0_2)
            .into_iter()
            .map(|c| c.id)
            .collect::<Vec<_>>()
    };
    assert!(!offered(true, false).contains(&"linear".to_owned()));
    assert!(!offered(false, true).contains(&"linear".to_owned()));
    assert!(offered(true, true).contains(&"linear".to_owned()));
    // GitHub is offered with the 0.2 switch, as before.
    assert!(!offered(false, false).contains(&"github".to_owned()));
    assert!(offered(true, false).contains(&"github".to_owned()));
}

/// R-21: the tools Linear's pull asks for are read tools a job may hold.
#[test]
fn the_linear_pull_reads_only() {
    let linear = linear();
    let pull = &linear.pulls[0];
    let tools = [
        pull.tool.clone(),
        pull.check_tool.clone().unwrap(),
        pull.me.as_ref().unwrap().tool.clone(),
    ];
    assert_eq!(linear.job_allowlist(&tools).unwrap(), tools);
}

/// R-3: Linear's sign-in pages are discovered at sign-in from a pinned issuer; the preset holds
/// no endpoints. `write` is a switch, on by default (R-9).
#[test]
fn linear_signs_in_by_discovery() {
    let linear = linear();
    assert_eq!(
        linear.auth,
        Auth::Discovered {
            issuer: "https://mcp.linear.app".to_owned()
        }
    );
    assert!(!linear.tools_verified);
    let server = linear.server("linear").unwrap();
    assert_eq!(
        server.transport,
        hyperme_core::registry::Transport::Http("https://mcp.linear.app/mcp".to_owned())
    );
    assert_eq!(server.scopes, ["read"]);
    assert_eq!(server.optional_scopes["write"], ["write"]);
    assert!(server.off_by_default.is_empty());
    assert_eq!(
        server.optional_labels["write"],
        "Create issues, and close them when you tick them done"
    );
}

/// AC-8, R-12: every tool of the recorded tools/list gets its default; every write but
/// `save_issue` and `save_comment` is off, and so is a tool the list does not name.
#[test]
fn linear_tool_defaults_follow_the_recorded_list() {
    let linear = linear();
    let read = [
        "list_issues",
        "get_issue",
        "list_teams",
        "get_team",
        "get_user",
        "list_users",
        "list_projects",
        "list_issue_labels",
        "list_issue_statuses",
    ];
    let tools = recorded();
    assert_eq!(tools.len(), 76);
    let mut defaults = BTreeMap::new();
    for (tool, read_only) in &tools {
        let access = linear.access(tool);
        defaults.insert(*tool, access);
        let want = if read.contains(tool) {
            assert!(read_only, "{tool} is a write, it cannot be read");
            ToolAccess::Read
        } else if matches!(*tool, "save_issue" | "save_comment") {
            ToolAccess::Ask
        } else {
            ToolAccess::Off
        };
        assert_eq!(access, want, "{tool}");
        if !read_only && !matches!(*tool, "save_issue" | "save_comment") {
            assert_eq!(access, ToolAccess::Off, "write {tool}");
        }
    }
    assert_eq!(
        defaults
            .values()
            .filter(|a| **a == ToolAccess::Read)
            .count(),
        9
    );
    assert_eq!(
        defaults.values().filter(|a| **a == ToolAccess::Ask).count(),
        2
    );
    for tool in ["merge_diff", "some_new_tool", "merge_everything"] {
        assert_eq!(linear.access(tool), ToolAccess::Off, "{tool}");
    }
}

/// AC-8: `merge_*` stays off whatever the user switches; an unlisted read tool is off by
/// default but the user may switch it on.
#[test]
fn merge_tools_stay_off_whatever_the_user_switches() {
    let switches: BTreeMap<String, ToolLists> = [(
        "linear".to_owned(),
        ToolLists {
            read: vec!["merge_diff".to_owned(), "list_comments".to_owned()],
            ask: vec!["merge_pull".to_owned()],
            off: Vec::new(),
        },
    )]
    .into();
    let registry = Registry::load(None, &[])
        .unwrap()
        .with_v0_3(true)
        .with_user_tools(&switches);
    let linear = registry.get("linear").unwrap();
    assert_eq!(linear.access("merge_diff"), ToolAccess::Off);
    assert_eq!(linear.access("merge_pull"), ToolAccess::Off);
    assert_eq!(linear.access("list_comments"), ToolAccess::Read);
}

/// AC-8, R-12: presets without `unlisted` keep today's rule: a tool no list names asks.
#[test]
fn github_and_google_still_ask_for_unlisted_tools() {
    let registry = Registry::load(None, &[]).unwrap();
    for id in ["github", "google"] {
        let connector = registry.get(id).unwrap();
        assert_eq!(
            connector.default_access("some_new_tool"),
            ToolAccess::Ask,
            "{id}"
        );
        assert_eq!(connector.access("some_new_tool"), ToolAccess::Ask, "{id}");
    }
}

/// R-13, #390: Linear's ticket action is `save_issue`, which only the built-in plan calls; it
/// asks before it runs and needs the write switch.
#[test]
fn linear_tickets_use_save_issue_only_through_the_plan() {
    let linear = linear();
    let action = linear.actions.iter().find(|a| a.ticket).unwrap();
    assert_eq!(action.tool, "save_issue");
    assert!(action.plan_only);
    assert_eq!(action.needs.as_deref(), Some("linear.write"));
    assert_eq!(action.server.as_deref(), Some("linear"));
    assert!(action.fixed.is_empty(), "no id, ever (R-13)");
    assert_eq!(linear.access("save_issue"), ToolAccess::Ask);
}

/// R-9: an action's `needs` names one of the connector's switches as the setup sheet saves it
/// (`server.feature`, such as `linear.write`), so a real account can have it on. Review of the
/// slice 6 PR: `needs = "write"` matched no account, so Linear's close offer never showed.
/// An implied feature counts: the sign-in saves it with its server (spec 232 R-32).
#[test]
fn every_needs_names_a_switch() {
    let registry = Registry::load(None, &[]).unwrap().with_v0_3(true);
    for connector in registry.connectors() {
        let switches: Vec<String> = hyperme_core::connector_setup::features(connector)
            .into_iter()
            .map(|f| f.id)
            .collect();
        let switches = hyperme_core::connector_setup::sign_in_features(connector, &switches);
        for action in &connector.actions {
            if let Some(needs) = &action.needs {
                assert!(
                    switches.contains(needs),
                    "{}: {needs} in {switches:?}",
                    connector.id
                );
            }
        }
    }
}

/// R-14, AC-2: the new action keys default to what GitHub's planner does today; Linear sets its
/// own. `created.identifier` for Linear is unconfirmed until slice 7's live ticket.
#[test]
fn action_keys_default_to_github() {
    let registry = Registry::load(None, &[]).unwrap().with_v0_3(true);
    let github = registry.get("github").unwrap();
    let action = github.actions.iter().find(|a| a.ticket).unwrap();
    assert_eq!(action.destination.label, "Repository");
    assert_eq!(action.destination.args, ["owner", "repo"]);
    assert_eq!(action.text_arg, "body");
    assert_eq!(action.created.url, "html_url|url");
    assert_eq!(action.created.identifier, None);

    let linear = registry.get("linear").unwrap();
    let action = linear.actions.iter().find(|a| a.ticket).unwrap();
    assert_eq!(action.destination.label, "Team");
    assert_eq!(action.destination.args, ["team"]);
    assert_eq!(action.text_arg, "description");
    assert_eq!(action.created.url, "url");
    assert_eq!(action.created.identifier.as_deref(), Some("id"));
}

/// R-22, R-23, R-24: the pull keys Linear needs, and none of them on GitHub's pull, whose path
/// stays as in 0.2 (golden files).
#[test]
fn pull_keys_default_to_github() {
    let registry = Registry::load(None, &[]).unwrap().with_v0_3(true);
    let github = &registry.get("github").unwrap().pulls[0];
    assert!(github.over.is_none() && github.cursor.is_none() && github.done.is_none());
    assert!(github.check_id.is_none() && github.close_id.is_none() && github.me.is_none());
    assert_eq!(
        github.args["query"],
        json!("is:open is:issue assignee:@me archived:false")
    );

    let pull = &registry.get("linear").unwrap().pulls[0];
    assert_eq!(pull.tool, "list_issues");
    assert_eq!(pull.into, "issues");
    assert!(pull.mirror && pull.untrusted);
    assert_eq!(pull.list, "issues");
    let over = pull.over.as_ref().unwrap();
    assert_eq!(over.arg, "state");
    assert_eq!(over.values, ["unstarted", "started"]);
    let cursor = pull.cursor.as_ref().unwrap();
    assert_eq!(
        (
            cursor.arg.as_str(),
            cursor.next.as_str(),
            cursor.more.as_str()
        ),
        ("cursor", "cursor", "hasNextPage")
    );
    assert_eq!(pull.fields["id"], "uuid");
    assert_eq!(pull.fields["identifier"], "id");
    assert_eq!(pull.check_tool.as_deref(), Some("get_issue"));
    assert_eq!(pull.check_id.as_deref(), Some("id"));
    assert_eq!(pull.close_tool.as_deref(), Some("save_issue"));
    assert_eq!(pull.close_id.as_deref(), Some("id"));
    assert_eq!(pull.close_args["state"], "completed");
    let done = pull.done.as_ref().unwrap();
    assert_eq!(done.field, "statusType");
    assert_eq!(done.done, ["completed"]);
    assert_eq!(done.dropped, ["canceled", "backlog", "triage"]);
    let me = pull.me.as_ref().unwrap();
    assert_eq!(me.tool, "get_user");
    assert_eq!(me.args["query"], json!("me"));
    assert_eq!(me.path, "id");
}

/// Typed pull arguments: numbers, booleans and lists reach the tool as such.
#[test]
fn pull_arguments_keep_their_types() {
    let pull = &linear().pulls[0];
    assert_eq!(pull.args["limit"], json!(100));
    assert_eq!(pull.args["includeArchived"], json!(false));
    assert_eq!(pull.args["assignee"], json!("me"));
    assert!(
        pull.args["fields"]
            .as_array()
            .unwrap()
            .contains(&json!("uuid"))
    );
    assert!(
        pull.check_args["fields"]
            .as_array()
            .unwrap()
            .contains(&json!("statusType"))
    );
}

const CUSTOM_LINEAR: &str = "[[connectors.custom]]\nid = \"linear\"\nname = \"Linear\"\n\
                             url = \"https://mcp.example.com/mcp\"\nauth = \"bearer\"\n";

/// Review of PR 423: a custom server the user named "Linear" before this preset existed keeps
/// working, and Google and GitHub with it, whatever the 0.3 switch says. The user's entry wins
/// over the built-in 0.3 preset of the same id.
#[test]
fn a_custom_server_called_linear_wins_over_the_preset() {
    for (v0_2, v0_3) in [(true, false), (true, true), (false, false)] {
        let config = config(v0_2, v0_3, CUSTOM_LINEAR);
        let registry = gated(&config);
        let linear = registry.get("linear").expect("the custom server");
        assert!(!linear.builtin, "{v0_2} {v0_3}");
        assert_eq!(linear.auth, Auth::Bearer);
        assert!(registry.get("google").is_some() && registry.get("github").is_some());
    }
}

/// Review of PR 423: "Add a server" named "Linear" never takes the built-in preset's id, even
/// while the 0.3 switch hides the preset.
#[test]
fn a_new_server_called_linear_gets_another_id() {
    let mut config = config(true, false, "");
    let registry = cs::registry(None, &config.connectors).unwrap();
    assert!(registry.get("linear").is_none());
    assert!(registry.id_taken("linear"));
    let form = cs::CustomForm {
        name: "Linear".to_owned(),
        url: "https://mcp.example.com/mcp".to_owned(),
        command: String::new(),
        auth: "none".to_owned(),
    };
    let id = cs::add_custom(&mut config.connectors, &registry, &form).unwrap();
    assert_eq!(id, "linear-2");
    assert!(cs::registry(None, &config.connectors).is_ok());
}

/// Review of PR 423: slice 5 reads the ticket keys, so with the 0.3 switch on a Linear account
/// with its write switch is a tracker (it has no default team here, so a plan says to pick
/// one), and slice 6 gives it its mirror job.
#[test]
fn a_linear_account_is_a_tracker_with_the_switch_on() {
    let config = config(true, true, LINEAR);
    let registry = gated(&config);
    assert!(registry.get("linear").is_some());
    let tools = ToolRegistry::built_in().with_tickets(&registry, &config.connectors);
    assert!(tools.get(ticket::CREATE_TICKET).is_some());
    assert_eq!(
        ticket::plan(&json!({"title": "x"}), &registry, &config.connectors)
            .unwrap_err()
            .to_string(),
        "Pick a default team for tickets in Settings → Connectors → Linear"
    );
    let jobs = sync::sync_jobs(&registry, &config.connectors);
    assert_eq!(
        jobs.iter().map(|j| j.name.as_str()).collect::<Vec<_>>(),
        ["sync:linear-linear"]
    );
    let linear = registry.get("linear").unwrap();
    assert_eq!(ticket::tracker_action(linear).unwrap().tool, "save_issue");
    let github = registry.get("github").unwrap();
    assert_eq!(ticket::tracker_action(github).unwrap().tool, "issue_write");
}

fn linear_mirror() -> hyperme_core::tasks::Task {
    use hyperme_core::tasks::{Source, Task};
    let day = time::Date::from_calendar_date(2026, time::Month::December, 3).unwrap();
    let mut task = Task::new(1, "Crash on upload", 0, day);
    task.notes = Some("MOB-42".to_owned());
    task.source = Source::Mirror {
        name: "linear".to_owned(),
        account: Some("linear:test".to_owned()),
        reference: "0b5e-uuid".to_owned(),
        url: Some("https://linear.app/example/issue/MOB-42/crash-on-upload".to_owned()),
        untrusted: true,
    };
    task
}

/// AC-1, AC-13, R-24: a stored Linear mirror gets no close offer with the switch off, and the
/// offer of slice 6 with it on.
#[test]
fn a_stored_linear_mirror_gets_a_close_offer_only_with_the_switch_on() {
    for v0_3 in [false, true] {
        let config = config(true, v0_3, LINEAR);
        let offer = sync::close_offer(&linear_mirror(), &gated(&config), &config.connectors);
        assert_eq!(
            offer.map(|o| o.question),
            v0_3.then(|| "Close MOB-42 in Linear too?".to_owned()),
            "v0_3 = {v0_3}"
        );
    }
}

/// Typed pull arguments reach the tool as such, with placeholders filled in nested strings.
#[test]
fn typed_arguments_are_filled_only_in_strings() {
    use hyperme_core::schedule::Zone;
    use time::{Date, Month, Time, UtcDateTime, UtcOffset};
    struct Utc;
    impl Zone for Utc {
        fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
            UtcOffset::UTC
        }
    }
    let now = UtcDateTime::new(
        Date::from_calendar_date(2026, Month::December, 3).unwrap(),
        Time::from_hms(9, 0, 0).unwrap(),
    );
    let args: BTreeMap<String, serde_json::Value> = [
        ("limit".to_owned(), json!(100)),
        ("archived".to_owned(), json!(false)),
        ("when".to_owned(), json!(["{now}", 3])),
        ("nested".to_owned(), json!({"from": "{today_start}"})),
    ]
    .into();
    assert_eq!(
        sync::expand_args(&args, now, &Utc),
        json!({
            "limit": 100,
            "archived": false,
            "when": ["2026-12-03T09:00:00Z", 3],
            "nested": {"from": "2026-12-03T00:00:00Z"},
        })
    );
}
