//! Spec 382 slice 5: Linear tickets. The planner on destinations (a Linear team as well as a
//! GitHub `owner/name`), the tool schema built from the connected trackers, "in Linear" by
//! voice, the last tracker used and its flag on the card (L-2), the `created` paths, and the
//! `@name` notice. Tests cite spec 382's AC-n. Team, repository and issue names are invented.

use std::path::Path;

use hyperme_core::commands::ticket::{self, Created, TicketError};
use hyperme_core::commands::tools::ToolRegistry;
use hyperme_core::config::Config;
use hyperme_core::connector_settings as cs;
use hyperme_core::registry::Registry;
use serde_json::{Value, json};

const DEFAULT_CONFIG: &str = include_str!("../src/config/default-config.toml");

const GITHUB: &str = "[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
                      default_repo = \"octo-org/rocket\"\n\
                      repos = [\"octo-org/dotfiles\", \"acme/mobile-app\"]\n";

const LINEAR: &str = "[[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"test\"\n\
                      features = [\"linear\", \"linear.write\"]\ndefault_destination = \"MOB\"\n\
                      destinations = [{ id = \"MOB\", name = \"Mobile\" }, \
                      { id = \"WEB\", name = \"Web\", said = \"website\" }, \
                      { id = \"API\", name = \"Backend\", said = \"core\" }, \
                      { id = \"OPS\", name = \"Operations\", said = \"core\" }]\n";

/// The default config with `extra` appended.
fn config(extra: &str) -> Config {
    Config::parse(
        &format!("{DEFAULT_CONFIG}\n{extra}"),
        Path::new("config.toml"),
    )
    .unwrap()
}

/// The registry as the app builds it for tickets.
fn registry(config: &Config) -> Registry {
    cs::registry(None, &config.connectors).unwrap()
}

fn both() -> Config {
    config(&format!("{GITHUB}{LINEAR}"))
}

fn plan(config: &Config, args: Value, last: Option<&str>) -> ticket::TicketPlan {
    ticket::plan_with(&args, &registry(config), &config.connectors, last, None)
        .unwrap_or_else(|e| panic!("{args}: {e}"))
}

fn schema(config: &Config) -> Option<Value> {
    ToolRegistry::built_in()
        .with_tickets(&registry(config), &config.connectors)
        .get(ticket::CREATE_TICKET)
        .map(|tool| tool.schema.clone())
}

fn first_line(plan: &ticket::TicketPlan) -> (String, String) {
    plan.preview.lines[0].clone()
}

/// AC-9, R-13, R-18, R-19: "in Linear" with a default team: the card shows "Linear · Mobile",
/// the title and the text; the call is `save_issue` with `team`, `title` and `description`,
/// and never an `id`, an `assignee` or a `state`.
#[test]
fn a_linear_ticket_goes_to_the_default_team() {
    let config = both();
    let plan = plan(
        &config,
        json!({"title": "Crash on upload", "body": "The sheet closes and the app quits.", "tracker": "Linear"}),
        Some("github:work"),
    );
    assert_eq!(plan.preview.account(), "linear:test");
    assert_eq!(plan.connector, "linear");
    assert_eq!(plan.server, "linear");
    assert_eq!(plan.tool, "save_issue");
    assert_eq!(
        plan.preview.arguments(),
        &json!({"team": "MOB", "title": "Crash on upload", "description": "The sheet closes and the app quits."})
    );
    assert_eq!(
        first_line(&plan),
        ("Team".to_owned(), "Linear · Mobile".to_owned())
    );
    assert_eq!(plan.place, "Linear · Mobile");
    assert_eq!(plan.flag, None, "a named tracker shows no flag");
    assert_eq!(
        plan.preview.lines[1..],
        [
            ("Title".to_owned(), "Crash on upload".to_owned()),
            (
                "Text".to_owned(),
                "The sheet closes and the app quits.".to_owned()
            ),
        ]
    );
    assert_eq!(plan.preview.title, "New Linear issue in Linear · test");
    assert_eq!(plan.preview.enter, "Create issue");

    // Labels go only when said; the model's other keys never reach the call (R-18).
    let labelled = self::plan(
        &config,
        json!({"title": "Dark mode", "tracker": "linear", "labels": ["Feature"]}),
        None,
    );
    assert_eq!(
        labelled.preview.arguments(),
        &json!({"team": "MOB", "title": "Dark mode", "labels": ["Feature"]})
    );
}

/// AC-10, R-15, R-16, R-17: routing with both trackers connected and GitHub used last.
#[test]
fn routing_follows_the_words_then_the_last_tracker() {
    let config = both();
    let last = Some("github:work");
    let team = |args: Value| {
        let plan = plan(&config, args, last);
        (
            plan.preview.account().to_owned(),
            plan.preview.arguments()["team"].clone(),
            plan.flag,
        )
    };
    // A team said picks Linear, with case, spacing, "the" and "team" ignored.
    for said in [
        "the Mobile team",
        "mobile",
        "MOB",
        "  Mobile  Team ",
        "el equipo mobile",
    ] {
        assert_eq!(
            team(json!({"title": "X", "destination": said})),
            ("linear:test".to_owned(), json!("MOB"), None),
            "{said}"
        );
    }
    // The spoken name the user gave a team.
    assert_eq!(
        team(json!({"title": "X", "destination": "website"})).1,
        json!("WEB")
    );
    // A tracker and a team of it, both named.
    assert_eq!(
        team(json!({"title": "X", "tracker": "Linear", "destination": "Web"})).1,
        json!("WEB")
    );

    // "in GitHub" picks GitHub's default repository, with no flag.
    let github = plan(&config, json!({"title": "X", "tracker": "GitHub"}), last);
    assert_eq!(github.preview.account(), "github:work");
    assert_eq!(github.preview.arguments()["repo"], "rocket");
    assert_eq!(github.flag, None);
    // A repository said picks GitHub, as in 0.2.
    let named = plan(
        &config,
        json!({"title": "X", "destination": "dotfiles"}),
        last,
    );
    assert_eq!(named.preview.arguments()["repo"], "dotfiles");
    assert_eq!(named.flag, None);

    // A name two teams share is refused with both, never guessed.
    let error = ticket::plan_with(
        &json!({"title": "X", "destination": "core"}),
        &registry(&config),
        &config.connectors,
        last,
        None,
    )
    .unwrap_err();
    let text = error.to_string();
    assert!(
        text.contains("Backend") && text.contains("Operations"),
        "{text}"
    );

    // Nothing named: the last tracker used, flagged on the card's first line.
    let fallback = plan(&config, json!({"title": "X"}), last);
    assert_eq!(fallback.preview.account(), "github:work");
    assert_eq!(fallback.flag, Some("last used"));
    assert_eq!(fallback.place, "GitHub · octo-org/rocket");
    // The flag is not among the preview's lines: those stay as in 0.2.
    assert_eq!(
        first_line(&fallback),
        ("Repository".to_owned(), "octo-org/rocket".to_owned())
    );

    // Linear used last.
    let linear = plan(&config, json!({"title": "X"}), Some("linear:test"));
    assert_eq!(linear.preview.account(), "linear:test");
    assert_eq!(linear.flag, Some("last used"));
}

/// AC-10, R-16b: with no ticket made yet (or the history off, aged out or emptied, which all
/// read as no last ticket), nothing named picks the first tracker account, flagged "first
/// connected"; a last account no longer connected counts as none of its own but keeps its
/// tracker.
#[test]
fn with_no_last_ticket_the_first_tracker_is_flagged() {
    let config = both();
    let first = plan(&config, json!({"title": "X"}), None);
    assert_eq!(first.preview.account(), "github:work");
    assert_eq!(first.flag, Some("first connected"));

    let linear_first = self::config(&format!("{LINEAR}{GITHUB}"));
    let first = plan(&linear_first, json!({"title": "X"}), None);
    assert_eq!(first.preview.account(), "linear:test");
    assert_eq!(first.flag, Some("first connected"));

    let gone = plan(&config, json!({"title": "X"}), Some("linear:old"));
    assert_eq!(gone.preview.account(), "linear:test");
    assert_eq!(gone.flag, Some("last used"));
    let unknown = plan(&config, json!({"title": "X"}), Some("jira:work"));
    assert_eq!(unknown.flag, Some("first connected"));
}

/// AC-2, AC-10, R-16a: with GitHub the only tracker, the last ticket is never looked up and
/// the card has no flag, whatever the history says.
#[test]
fn github_alone_never_reads_the_last_tracker() {
    let config = self::config(GITHUB);
    assert!(!ticket::routes_by_last_used(
        &registry(&config),
        &config.connectors
    ));
    let plan = plan(&config, json!({"title": "X"}), Some("linear:test"));
    assert_eq!(plan.preview.account(), "github:work");
    assert_eq!(plan.flag, None);
    assert!(ticket::routes_by_last_used(
        &registry(&both()),
        &both().connectors
    ));
}

/// AC-6 (no ticket half), R-9: with the write switch off, Linear is no tracker: no plan goes to
/// it and the schema is GitHub's 0.2 one.
#[test]
fn without_the_write_switch_linear_takes_no_ticket() {
    // The sheet saves the switches that were on: the server, without "linear.write".
    let read_only = LINEAR.replace("\"linear\", \"linear.write\"", "\"linear\"");
    let config = config(&format!("{GITHUB}{read_only}"));
    assert_eq!(schema(&config), schema(&self::config(GITHUB)));
    assert!(!ticket::routes_by_last_used(
        &registry(&config),
        &config.connectors
    ));
    let plan = plan(&config, json!({"title": "X"}), Some("linear:test"));
    assert_eq!(plan.preview.account(), "github:work");
    assert_eq!(plan.flag, None);

    let alone = self::config(&read_only);
    assert!(schema(&alone).is_none());
    assert!(
        ticket::plan_with(
            &json!({"title": "X"}),
            &registry(&alone),
            &alone.connectors,
            None,
            None
        )
        .is_err()
    );
}

/// R-14, design.md "The tool schema": with a Linear account on, `repo` becomes `destination`,
/// and with two trackers the model may name one; with Linear alone there is no tracker field.
#[test]
fn the_schema_follows_the_connected_trackers() {
    let two = schema(&both()).unwrap();
    let properties = two["properties"].as_object().unwrap();
    assert!(properties.contains_key("destination"));
    assert!(!properties.contains_key("repo"));
    assert_eq!(properties["tracker"]["enum"], json!(["GitHub", "Linear"]));
    assert_eq!(two["required"], json!(["title"]));
    assert_eq!(two["additionalProperties"], json!(false));

    let alone = schema(&config(LINEAR)).unwrap();
    assert!(alone["properties"].get("tracker").is_none());
    assert!(alone["properties"].get("destination").is_some());
    let only = plan(&config(LINEAR), json!({"title": "X"}), None);
    assert_eq!(only.flag, None, "one tracker: nothing to flag");
    // With no tracker field, "in Linear" may come as the destination: Linear's default team.
    let said = plan(
        &config(LINEAR),
        json!({"title": "X", "destination": "Linear"}),
        None,
    );
    assert_eq!(said.preview.arguments()["team"], "MOB");
    let in_github = plan(
        &both(),
        json!({"title": "X", "destination": "github"}),
        Some("linear:test"),
    );
    assert_eq!(in_github.preview.account(), "github:work");
    assert_eq!(in_github.flag, None);
}

/// Linear's own refusals; GitHub's 0.2 texts stay word for word (spec 27 tests).
#[test]
fn linear_refusals_name_teams() {
    let config = config(LINEAR);
    let refuse = |args: Value| {
        ticket::plan_with(&args, &registry(&config), &config.connectors, None, None)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        refuse(json!({"title": "X", "destination": "Billing"})),
        "No team called \"Billing\": add it in Settings → Connectors → Linear"
    );
    let no_default = self::config(&LINEAR.replace("default_destination = \"MOB\"\n", ""));
    assert_eq!(
        ticket::plan_with(
            &json!({"title": "X"}),
            &registry(&no_default),
            &no_default.connectors,
            None,
            None
        )
        .unwrap_err(),
        TicketError::NoDefaultIn("Team".to_owned(), "Linear".to_owned())
    );
    assert_eq!(
        TicketError::NoDefaultIn("Team".to_owned(), "Linear".to_owned()).to_string(),
        "Pick a default team for tickets in Settings → Connectors → Linear"
    );
}

/// AC-22, R-34: a Linear ticket whose text names `@sam` says who Linear will notify; a GitHub
/// ticket with the same text does not.
#[test]
fn linear_names_who_it_will_notify() {
    let config = both();
    let body = "Ask @sam and @lee-k, cc @sam. Mail sam@example.com.";
    let linear = plan(
        &config,
        json!({"title": "Crash", "body": body, "tracker": "Linear"}),
        None,
    );
    assert_eq!(
        linear.preview.lines.last().unwrap(),
        &("Linear will notify".to_owned(), "@sam, @lee-k".to_owned())
    );
    let title = plan(
        &config,
        json!({"title": "Ping @ana", "tracker": "Linear"}),
        None,
    );
    assert_eq!(
        title.preview.lines.last().unwrap().1,
        "@ana",
        "a mention in the title notifies too"
    );
    // Review of slice 5: Linear's server documents `@name` in a description as a silent
    // reference and `<user id="…" notify />` as what notifies, so a tag is named too.
    let tagged = plan(
        &config,
        json!({"title": "Crash", "body": "See <user id=\"u-7\" notify /> and <user id=\"u-8\" />", "tracker": "Linear"}),
        None,
    );
    assert_eq!(
        tagged.preview.lines.last().unwrap(),
        &(
            "Linear will notify".to_owned(),
            "<user id=\"u-7\" notify />".to_owned()
        )
    );
    let github = plan(
        &config,
        json!({"title": "Crash", "body": format!("{body} <user id=\"u-7\" notify />"), "tracker": "GitHub"}),
        None,
    );
    assert!(
        github
            .preview
            .lines
            .iter()
            .all(|(k, _)| !k.contains("notify")),
        "{:?}",
        github.preview.lines
    );
}

/// AC-11, R-20: the done card reads the identifier and the link from the answer as the preset
/// says; an answer with no link says the issue was made without one. GitHub's done card is as
/// in 0.2.
#[test]
fn the_done_card_shows_the_identifier_and_link() {
    let config = both();
    let linear = plan(&config, json!({"title": "X", "tracker": "Linear"}), None);
    let recorded = json!({"content": [{"type": "text", "text": json!({
        "id": "MOB-42",
        "uuid": "0b5e-uuid",
        "title": "X",
        "url": "https://linear.app/example/issue/MOB-42/x",
    }).to_string()}]});
    let created = ticket::created_with(&recorded, &linear.created).unwrap();
    assert_eq!(
        created,
        Created {
            number: None,
            identifier: Some("MOB-42".to_owned()),
            url: "https://linear.app/example/issue/MOB-42/x".to_owned(),
        }
    );
    assert_eq!(
        ticket::done(&linear, Some(&created)),
        (
            "MOB-42 created".to_owned(),
            "https://linear.app/example/issue/MOB-42/x".to_owned()
        )
    );
    let no_link = json!({"content": [{"type": "text", "text": "{\"id\": \"MOB-43\"}"}]});
    let made = ticket::created_with(&no_link, &linear.created).unwrap();
    assert_eq!(made.url, "");
    assert_eq!(
        ticket::done(&linear, Some(&made)),
        (
            "MOB-43 created".to_owned(),
            "Made without a link".to_owned()
        )
    );
    assert_eq!(
        ticket::done(&linear, None),
        (
            "Ticket created".to_owned(),
            "Made without a link".to_owned()
        )
    );
    // Review of PR 430: an identifier that is not a key (a uuid in `id`) is not shown.
    let uuid = json!({"content": [{"type": "text", "text": json!({
        "id": "0b5e7c1a-2f3d-4e5f-8a9b-0c1d2e3f4a5b",
        "url": "https://linear.app/example/issue/MOB-44/x",
    }).to_string()}]});
    let made = ticket::created_with(&uuid, &linear.created).unwrap();
    assert_eq!(
        ticket::done(&linear, Some(&made)),
        (
            "Ticket created".to_owned(),
            "https://linear.app/example/issue/MOB-44/x".to_owned()
        )
    );

    // GitHub: the number from the link, as in 0.2.
    let github = plan(&config, json!({"title": "X", "tracker": "GitHub"}), None);
    let answer =
        json!({"structuredContent": {"html_url": "https://github.com/octo-org/rocket/issues/7"}});
    let created = ticket::created_with(&answer, &github.created).unwrap();
    assert_eq!(created, ticket::created(&answer).unwrap());
    assert_eq!(
        ticket::done(&github, Some(&created)),
        (
            "Ticket #7 created".to_owned(),
            "https://github.com/octo-org/rocket/issues/7".to_owned()
        )
    );
    assert_eq!(
        ticket::done(&github, None),
        ("Ticket created".to_owned(), String::new())
    );
}

/// The timeout after ↵ names where to check (design.md, "Failure modes"); GitHub keeps "the
/// repository".
#[test]
fn a_timeout_names_where_to_check() {
    let config = both();
    let linear = plan(&config, json!({"title": "X", "tracker": "Linear"}), None);
    assert_eq!(linear.check_in, "Linear");
    let github = plan(&config, json!({"title": "X", "tracker": "GitHub"}), None);
    assert_eq!(github.check_in, "the repository");
}

/// Review of slice 5 (R-17): a team key that is also a repository's name, the same team key in
/// two Linear workspaces, and "the mobile repo" with a team called Mobile are refused with the
/// candidates, never sent to whichever came first.
#[test]
fn names_two_places_share_are_refused_across_trackers() {
    let github = "[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
                  default_repo = \"octo-org/web\"\nrepos = [\"octo-org/mobile\"]\n";
    let config = config(&format!("{github}{LINEAR}"));
    let refuse = |args: Value| {
        ticket::plan_with(&args, &registry(&config), &config.connectors, None, None)
            .unwrap_err()
            .to_string()
    };
    let web = refuse(json!({"title": "X", "destination": "web"}));
    assert!(
        web.contains("octo-org/web") && web.contains("Linear · Web"),
        "{web}"
    );
    let repo = refuse(json!({"title": "X", "destination": "the mobile repo"}));
    assert!(
        repo.contains("octo-org/mobile") && repo.contains("Mobile"),
        "{repo}"
    );
    // The full owner/name still picks the repository at once.
    let full = plan(
        &config,
        json!({"title": "X", "destination": "octo-org/web"}),
        None,
    );
    assert_eq!(full.preview.arguments()["repo"], "web");

    let second = LINEAR.replace("label = \"test\"", "label = \"home\"");
    let two = self::config(&format!("{LINEAR}{second}"));
    let error = ticket::plan_with(
        &json!({"title": "X", "destination": "MOB"}),
        &registry(&two),
        &two.connectors,
        None,
        None,
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("Linear · test · Mobile") && error.contains("Linear · home · Mobile"),
        "{error}"
    );
}

/// Review of slice 5 (R-2): with GitHub the only tracker, a name that is a tracker's is
/// refused as in 0.2, never taken as "the default repository".
#[test]
fn github_alone_refuses_a_tracker_name_as_in_0_2() {
    let config = config(GITHUB);
    assert_eq!(
        ticket::plan_with(
            &json!({"title": "X", "repo": "GitHub"}),
            &registry(&config),
            &config.connectors,
            None,
            None
        )
        .unwrap_err(),
        TicketError::UnknownRepo("GitHub".to_owned())
    );
}

fn heard(config: &Config, args: Value, last: Option<&str>, words: &str) -> ticket::TicketPlan {
    ticket::plan_with(
        &args,
        &registry(config),
        &config.connectors,
        last,
        Some(words),
    )
    .unwrap_or_else(|e| panic!("{args}: {e}"))
}

/// Review of PR 430, L-2: a tracker or team counts as named only when the words hold it; one
/// the model filled in alone is dropped, and the pick is the flagged fallback.
#[test]
fn only_what_was_said_counts_as_named() {
    let config = both();
    let last = Some("github:work");
    let invented = heard(
        &config,
        json!({"title": "Crash", "tracker": "Linear", "destination": "Mobile"}),
        last,
        "create a ticket for this crash",
    );
    assert_eq!(invented.preview.account(), "github:work");
    assert_eq!(invented.flag, Some("last used"));

    let said = heard(
        &config,
        json!({"title": "Crash", "tracker": "Linear"}),
        last,
        "create a ticket for this in Linear",
    );
    assert_eq!(said.preview.account(), "linear:test");
    assert_eq!(said.flag, None);
    let team = heard(
        &config,
        json!({"title": "Fallo", "destination": "Mobile"}),
        last,
        "crea un ticket en el equipo mobile",
    );
    assert_eq!(team.preview.arguments()["team"], "MOB");
    assert_eq!(team.flag, None);

    // GitHub alone keeps 0.2: the model's repository is taken as it comes.
    let github = self::config(GITHUB);
    let repo = heard(
        &github,
        json!({"title": "X", "repo": "dotfiles"}),
        None,
        "create a ticket for this",
    );
    assert_eq!(repo.preview.arguments()["repo"], "dotfiles");
}

/// Review of PR 430: with two Linear workspaces, the pick is flagged and the card names the
/// account; the last one used wins. Two GitHub accounts stay as in 0.2.
#[test]
fn two_workspaces_are_flagged_and_named() {
    let second = LINEAR.replace("label = \"test\"", "label = \"home\"");
    let config = config(&format!("{LINEAR}{second}"));
    assert!(ticket::routes_by_last_used(
        &registry(&config),
        &config.connectors
    ));
    let first = plan(&config, json!({"title": "X"}), None);
    assert_eq!(first.preview.account(), "linear:test");
    assert_eq!(first.flag, Some("first connected"));
    assert_eq!(first.place, "Linear · test · Mobile");
    assert_eq!(
        first_line(&first),
        ("Team".to_owned(), "Linear · test · Mobile".to_owned())
    );
    let home = plan(&config, json!({"title": "X"}), Some("linear:home"));
    assert_eq!(home.preview.account(), "linear:home");
    assert_eq!(home.flag, Some("last used"));

    let two = "[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"home\"\n\
               default_repo = \"me/notes\"\n";
    let github = self::config(&format!("{GITHUB}{two}"));
    assert!(!ticket::routes_by_last_used(
        &registry(&github),
        &github.connectors
    ));
    assert_eq!(plan(&github, json!({"title": "X"}), None).flag, None);
}

/// Review of PR 430: only a letter or digit before `@` hides a mention; an unclosed
/// `<user … notify` tag is read for at most 80 characters.
#[test]
fn mentions_follow_word_edges() {
    let config = config(LINEAR);
    let notify = |body: &str| {
        let plan = plan(&config, json!({"title": "X", "body": body}), None);
        plan.preview
            .lines
            .iter()
            .find(|(k, _)| k == "Linear will notify")
            .map(|(_, v)| v.clone())
    };
    assert_eq!(
        notify("_@sam_ and Thanks.@lee").as_deref(),
        Some("@sam, @lee")
    );
    assert_eq!(notify("mail sam@example.com"), None);
    let open = format!("<user id=\"u\" notify {}", "a".repeat(300));
    let shown = notify(&open).unwrap();
    assert!(shown.chars().count() <= 80, "{shown}");
}

/// Review of PR 430 (R-14): `save_issue` switched to read in Settings is refused, never run
/// without the card.
#[test]
fn a_linear_write_switched_to_read_is_refused() {
    let config = config(&format!(
        "{LINEAR}\n[connectors.tools.linear]\nread = [\"save_issue\"]\n"
    ));
    let error = ticket::plan_with(
        &json!({"title": "X"}),
        &registry(&config),
        &config.connectors,
        None,
        None,
    )
    .unwrap_err();
    assert!(matches!(error, TicketError::Refused(_)), "{error:?}");
    assert!(
        error.to_string().contains("must ask before it runs"),
        "{error}"
    );
}

/// Security re-review of PR 430: a name counts as said only as whole words, so a short team
/// key such as `IT` is not "said" inside "title"; the same for the tracker.
#[test]
fn a_short_key_counts_only_as_whole_words() {
    let linear = LINEAR.replace(
        "destinations = [",
        "destinations = [{ id = \"IT\", name = \"IT\" }, ",
    );
    let config = config(&format!("{linear}{GITHUB}"));
    let inside = heard(
        &config,
        json!({"title": "Wrong title", "destination": "IT"}),
        None,
        "create a ticket for this title",
    );
    assert_eq!(inside.preview.arguments()["team"], "MOB");
    assert_eq!(inside.flag, Some("first connected"));
    let said = heard(
        &config,
        json!({"title": "Printer", "destination": "IT"}),
        None,
        "create a ticket in IT",
    );
    assert_eq!(said.preview.arguments()["team"], "IT");
    assert_eq!(said.flag, None);

    // The tracker too: "Linear" inside "nonlinear" is not "in Linear".
    let tracker = heard(
        &config,
        json!({"title": "X", "tracker": "Linear"}),
        Some("github:work"),
        "create a ticket for this nonlinear bug",
    );
    assert_eq!(tracker.preview.account(), "github:work");
    assert_eq!(tracker.flag, Some("last used"));
}

/// #990 AC-5 (review of PR 1012): a Linear account whose write switch is saved but not granted
/// (recorded scopes "read" only) is no tracker: a ticket goes to GitHub, and with Linear alone a
/// ticket, said "in Linear" or with no tracker named, is refused with "Linear needs you to sign
/// in again", never "no tracker".
#[test]
fn issue990_a_linear_write_not_granted_takes_no_ticket() {
    let not_granted = format!("{LINEAR}granted_scopes = [\"read\"]\n");
    let config = config(&format!("{GITHUB}{not_granted}"));
    let plan = plan(&config, json!({"title": "X"}), Some("linear:test"));
    assert_eq!(plan.preview.account(), "github:work");
    let alone = self::config(&not_granted);
    for words in [
        "create a ticket for this in Linear",
        "create a ticket for this",
    ] {
        let refused = ticket::plan_said(
            &json!({"title": "X"}),
            &registry(&alone),
            &alone.connectors,
            &alone.connectors,
            None,
            words,
        )
        .unwrap_err();
        assert_eq!(
            refused,
            TicketError::SignInAgain("Linear".to_owned()),
            "{words}"
        );
    }
}
