//! Spec 382 slice 5b: similar open issues on a ticket's card (L-4). The search built from the
//! preset's `[actions.similar]`, the query cleaning, the issues read from the answer, and when
//! no search is made. Tests cite spec 382's AC-n. Names are invented.

use std::path::Path;

use hyperme_core::commands::similar::{self, SimilarIssue};
use hyperme_core::commands::ticket::{self, TicketPlan};
use hyperme_core::config::Config;
use hyperme_core::connector_settings as cs;
use hyperme_core::preview;
use hyperme_core::registry::Registry;
use serde_json::{Value, json};

const DEFAULT_CONFIG: &str = include_str!("../src/config/default-config.toml");

const GITHUB: &str = "[[connectors.accounts]]\nconnector = \"github\"\nlabel = \"work\"\n\
                      default_repo = \"octo-org/rocket\"\n";

const LINEAR: &str = "[[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"test\"\n\
                      features = [\"linear\", \"linear.write\"]\ndefault_destination = \"MOB\"\n\
                      destinations = [{ id = \"MOB\", name = \"Mobile\" }]\n";

fn config(v0_3: bool, extra: &str) -> Config {
    let text = DEFAULT_CONFIG
        .replace("v0_2 = false", "v0_2 = true")
        .replace("v0_3 = false", &format!("v0_3 = {v0_3}"));
    Config::parse(&format!("{text}\n{extra}"), Path::new("config.toml")).unwrap()
}

fn registry(config: &Config) -> Registry {
    preview::gate_pulls(cs::registry(None, &config.connectors).unwrap(), config)
}

fn plan(config: &Config, args: Value) -> TicketPlan {
    ticket::plan(&args, &registry(config), &config.connectors).unwrap()
}

fn search(config: &Config, title: &str) -> Option<similar::SimilarSearch> {
    let plan = plan(config, json!({"title": title}));
    similar::search(&plan, &registry(config), preview::v0_3(config))
}

/// The answer as Linear's server gives it: JSON in the first text block (slice 1).
fn text_answer(body: Value) -> Value {
    json!({"content": [{"type": "text", "text": body.to_string()}]})
}

fn issue(id: &str, title: &str, state: &str) -> Value {
    json!({
        "id": id,
        "title": title,
        "url": format!("https://linear.app/example/issue/{id}/x"),
        "statusType": state,
    })
}

/// AC-17, R-27, R-28: Linear's search sends only the title (as `query`) and the team; of five
/// matches, one completed, the card lists three open ones with key, title and link, in the
/// server's order.
#[test]
fn linear_lists_three_open_issues() {
    let config = config(true, LINEAR);
    let search = search(&config, "Crash when the upload sheet closes").unwrap();
    assert_eq!(search.account, "linear:test");
    assert_eq!(search.server, "linear");
    assert_eq!(search.tool, "list_issues");
    assert_eq!(
        search.arguments,
        json!({
            "query": "Crash when the upload sheet closes",
            "team": "MOB",
            "limit": 10,
            "fields": ["id", "title", "url", "statusType"],
        })
    );
    let answer = text_answer(json!({
        "issues": [
            issue("MOB-31", "Upload sheet crash on close", "started"),
            issue("MOB-29", "Upload crash, fixed", "completed"),
            issue("MOB-17", "Crash after cancelling an upload", "unstarted"),
            issue("MOB-12", "Sheet closes on rotate", "backlog"),
            issue("MOB-8", "Upload slow", "triage"),
        ],
        "hasNextPage": false,
    }));
    let shown = search.issues(&answer);
    assert_eq!(
        shown,
        vec![
            SimilarIssue {
                identifier: "MOB-31".to_owned(),
                title: "Upload sheet crash on close".to_owned(),
                url: Some("https://linear.app/example/issue/MOB-31/x".to_owned()),
            },
            SimilarIssue {
                identifier: "MOB-17".to_owned(),
                title: "Crash after cancelling an upload".to_owned(),
                url: Some("https://linear.app/example/issue/MOB-17/x".to_owned()),
            },
            SimilarIssue {
                identifier: "MOB-12".to_owned(),
                title: "Sheet closes on rotate".to_owned(),
                url: Some("https://linear.app/example/issue/MOB-12/x".to_owned()),
            },
        ]
    );
    // Canceled is left out too, and a link that is not https is not offered.
    let odd = text_answer(json!({"issues": [
        issue("MOB-5", "Gone", "canceled"),
        {"id": "MOB-4", "title": "Plain link", "url": "javascript:alert(1)", "statusType": "started"},
    ]}));
    assert_eq!(
        search.issues(&odd),
        vec![SimilarIssue {
            identifier: "MOB-4".to_owned(),
            title: "Plain link".to_owned(),
            url: None,
        }]
    );
    assert!(search.issues(&json!({"content": []})).is_empty());
}

/// AC-17, R-30: GitHub's query holds the title's words, the repository and `is:issue
/// is:open`; a title with `repo:other/x`, quotes, `OR`, `NOT` or brackets is sent without them.
#[test]
fn github_searches_the_titles_words_in_its_repository() {
    let config = config(true, GITHUB);
    let plain = search(&config, "Crash on wake").unwrap();
    assert_eq!(plain.tool, "search_issues");
    assert_eq!(
        plain.arguments,
        json!({"query": "Crash on wake repo:octo-org/rocket is:issue is:open", "perPage": 10})
    );
    let sly = search(
        &config,
        "Crash repo:other/x \"login\" OR (wake) NOT -sleep +fast in-app",
    )
    .unwrap();
    assert_eq!(
        sly.arguments["query"],
        "Crash login wake sleep fast in-app repo:octo-org/rocket is:issue is:open"
    );
    let answer = json!({"structuredContent": {"total_count": 3, "items": [
        {"number": 42, "title": "Crash on wake", "html_url": "https://github.com/octo-org/rocket/issues/42", "state": "open"},
        {"number": 40, "title": "Old crash", "html_url": "https://github.com/octo-org/rocket/issues/40", "state": "closed"},
    ]}});
    assert_eq!(
        plain.issues(&answer),
        vec![SimilarIssue {
            identifier: "#42".to_owned(),
            title: "Crash on wake".to_owned(),
            url: Some("https://github.com/octo-org/rocket/issues/42".to_owned()),
        }]
    );
}

/// R-30: the cleaning on its own.
#[test]
fn title_words_drop_operators_and_qualifiers() {
    assert_eq!(similar::title_words("Crash on wake"), "Crash on wake");
    assert_eq!(
        similar::title_words("Fallo al cerrar la hoja"),
        "Fallo al cerrar la hoja"
    );
    assert_eq!(similar::title_words("OR \"repo:x\""), "");
    assert_eq!(similar::title_words("a -- + \"\" ()"), "a");
    assert_eq!(similar::title_words("--flag- user:me AND x"), "flag x");
}

/// A title that holds a placeholder is sent as it is, never filled again.
#[test]
fn a_title_is_never_read_as_a_placeholder() {
    let config = config(true, LINEAR);
    let search = search(&config, "Broken {destination} and {title}").unwrap();
    assert_eq!(
        search.arguments["query"],
        "Broken {destination} and {title}"
    );
    assert_eq!(search.arguments["team"], "MOB");
}

/// AC-19, R-27: with the 0.3 switch off, a GitHub ticket makes no search.
#[test]
fn no_search_with_the_switch_off() {
    let config = config(false, GITHUB);
    assert!(search(&config, "Crash on wake").is_none());
}

/// AC-20, R-32, R-33: with the search tool switched to ask or off in Settings, no search is
/// made; nor with a title of no words once cleaned.
#[test]
fn no_search_unless_the_tool_reads_and_a_word_is_left() {
    for access in ["ask", "off"] {
        let linear = config(
            true,
            &format!("{LINEAR}\n[connectors.tools.linear]\n{access} = [\"list_issues\"]\n"),
        );
        assert!(search(&linear, "Crash").is_none(), "{access}");
        let github = config(
            true,
            &format!("{GITHUB}\n[connectors.tools.github]\n{access} = [\"search_issues\"]\n"),
        );
        assert!(search(&github, "Crash").is_none(), "{access}");
    }
    assert!(search(&config(true, LINEAR), "OR \"repo:x\"").is_none());
}

/// Security review of PR 437: titles from the server lose control and format characters, and
/// a saved destination that could add a qualifier makes no search.
#[test]
fn shown_titles_are_plain_and_destinations_cannot_widen() {
    let config = config(true, LINEAR);
    let search = search(&config, "Crash").unwrap();
    let answer = text_answer(json!({"issues": [
        issue("MOB-9", "Pay\u{202E}lacol\u{200B} now\u{0007}", "started"),
    ]}));
    assert_eq!(search.issues(&answer)[0].title, "Paylacol now");

    let wide = self::config(true, GITHUB);
    let plan = ticket::TicketPlan {
        destination: "a/b repo:c/d".to_owned(),
        ..plan(&wide, json!({"title": "Crash"}))
    };
    assert!(similar::search(&plan, &registry(&wide), true).is_none());
}

/// Review of PR 437: a link is offered only on the tracker's own host (`linear.app`,
/// `github.com`), never with a user part; long titles are capped, and the GitHub query keeps
/// whole words up to 200 characters.
#[test]
fn links_stay_on_the_trackers_host_and_text_is_capped() {
    let config = config(true, LINEAR);
    let search = search(&config, "Crash").unwrap();
    let with_url = |url: &str| {
        let answer = text_answer(json!({"issues": [
            {"id": "MOB-7", "title": "X", "url": url, "statusType": "started"},
        ]}));
        search.issues(&answer)[0].url.clone()
    };
    assert!(with_url("https://linear.app/example/issue/MOB-7/x").is_some());
    assert!(with_url("https://evil.example/linear.app/MOB-7").is_none());
    assert!(with_url("https://linear.app@evil.example/x").is_none());
    assert!(with_url("https://linear.app.evil.example/x").is_none());
    assert!(with_url("http://linear.app/x").is_none());

    let long = "word ".repeat(100);
    let answer = text_answer(json!({"issues": [issue("MOB-8", &long, "started")]}));
    let title = &search.issues(&answer)[0].title;
    assert!(
        title.chars().count() <= 120 && title.ends_with('…'),
        "{title}"
    );

    let words = similar::title_words(&"overflow ".repeat(60));
    assert!(words.chars().count() <= 200, "{}", words.len());
    assert!(words.split(' ').all(|w| w == "overflow"));
}

/// #476 (owner, 4 December 2026: connect early only to the tracker the user names, or the
/// default): the account a ticket's search session opens for before the ticket is planned.
/// The tracker named in the words; else a team or repository named; else the default, or the
/// last used with two trackers (R-16a, R-16b); never both. On the server its plan uses.
#[test]
fn the_likely_account_is_the_one_named_or_the_default() {
    let both = config(true, &format!("{GITHUB}{LINEAR}"));
    let reg = registry(&both);
    let likely = |words: &str, last: Option<&str>| {
        similar::likely_target(&reg, &both.connectors, words, last, true).map(|t| t.account)
    };
    assert_eq!(
        likely("a Linear ticket for the crash", None).as_deref(),
        Some("linear:test")
    );
    assert_eq!(
        likely("a ticket in GitHub for the crash", None).as_deref(),
        Some("github:work")
    );
    assert_eq!(
        likely("ticket for Mobile: the crash", None).as_deref(),
        Some("linear:test")
    );
    assert_eq!(
        likely("ticket in rocket for the crash", None).as_deref(),
        Some("github:work")
    );
    // Nothing named: the first connected, or the last used.
    assert_eq!(
        likely("ticket for the crash", None).as_deref(),
        Some("github:work")
    );
    assert_eq!(
        likely("ticket for the crash", Some("linear:test")).as_deref(),
        Some("linear:test")
    );
    // On the server the plan, and so the search, uses.
    let target =
        similar::likely_target(&reg, &both.connectors, "a Linear ticket", None, true).unwrap();
    let plan = plan(&both, json!({"title": "Crash", "tracker": "linear"}));
    assert_eq!((target.account, target.server), (plan.account, plan.server));

    let off = config(false, &format!("{GITHUB}{LINEAR}"));
    assert!(
        similar::likely_target(
            &registry(&off),
            &off.connectors,
            "a Linear ticket",
            None,
            false
        )
        .is_none()
    );
}
