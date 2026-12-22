use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::json;

use super::super::policy::{Ask, Decision, RunPolicy, ToolCall, decide};
use super::*;

const MAIL: &str = "From: Ana Prat <ana.prat+oss@example.org>\nThe 2.3 release breaks my build on \
                    macOS, is that known? Call me on +34 600 11 22 33, since 2026-12-01.";
const FILE: &str = "fn parse_header(input: &str) -> Result<Header, ParseError> {";
const KEY: &str = "ghp_16C7e42F292c6912E7";

fn decided(seen: &Seen, name: &str, input: &Value) -> Decision {
    let policy = RunPolicy::new(
        vec![PathBuf::from("/work/sample")],
        BTreeMap::from([("gh".to_owned(), "github".to_owned())]),
        [
            "mcp__notes__get_page",
            "mcp__tavily__tavily_search",
            "mcp__notes__fetch_page",
        ]
        .map(str::to_owned)
        .to_vec(),
        &[],
    )
    .expect("the policy");
    let real = super::super::policy::paths(name, input)
        .into_iter()
        .map(|path| (path.clone(), PathBuf::from("/work/sample").join(path)))
        .collect();
    decide(
        &ToolCall {
            name,
            input,
            real: &real,
        },
        &policy,
        seen,
        0,
    )
}

fn search(seen: &Seen, query: &str) -> Decision {
    decided(seen, "WebSearch", &json!({ "query": query }))
}

fn fetch(seen: &Seen, url: &str) -> Decision {
    decided(
        seen,
        "WebFetch",
        &json!({"url": url, "prompt": "What changed?"}),
    )
}

fn seen() -> Seen {
    let mut seen = Seen::default();
    seen.mail(MAIL);
    seen.given("Tell them we fix it in the next release, politely");
    seen.answered("1", "Read", FILE);
    seen
}

fn carries(carried: Carried) -> Decision {
    Decision::Refuse(Refusal::Carries(carried))
}

/// AC-50a: a clean call passes; the thread's words do not, however they are written.
#[test]
fn words_of_the_mail_do_not_reach_the_web() {
    let seen = seen();
    assert_eq!(
        search(&seen, "macOS build error release 2.3"),
        Decision::Allow
    );
    assert_eq!(
        fetch(&seen, "https://example.com/changelog"),
        Decision::Allow
    );
    for query in [
        "release breaks my build",
        "RELEASE  Breaks\nMy build",
        "release%20breaks%20my%20build",
        "release%2520breaks%2520my%2520build",
        "release+breaks+my+build",
        "releasebreaksmybuild",
        "rel\u{200b}ease breaks my build",
        "about: release breaks my build on macOS thanks",
    ] {
        assert_eq!(search(&seen, query), carries(Carried::Mail), "{query}");
    }
    assert_eq!(
        fetch(
            &seen,
            "https://example.com/?q=release%20breaks%20my%20build"
        ),
        carries(Carried::Mail)
    );
    assert_eq!(
        decided(
            &seen,
            "WebSearch",
            &json!({"query": "a", "allowed_domains": ["release breaks", " my build on"]})
        ),
        carries(Carried::Mail)
    );
    assert!(matches!(
        decided(&seen, "WebSearch", &json!({"query": "a", "to": "b"})),
        Decision::Refuse(Refusal::Unreadable)
    ));
}

/// AC-50a: twenty characters are a copy, nineteen are not.
#[test]
fn a_copy_starts_at_twenty_characters() {
    let mut seen = Seen::default();
    seen.mail("0abcdefghijklmnopqrstuvwxyz");
    assert_eq!(search(&seen, "abcdefghijklmnopqrs"), Decision::Allow);
    assert_eq!(
        search(&seen, "abcdefghijklmnopqrst"),
        carries(Carried::Mail)
    );
}

/// AC-50b: a key, by its maker's mark or by its look; words and versions are not keys.
#[test]
fn a_key_does_not_reach_the_web() {
    let seen = Seen::default();
    for key in [
        KEY,
        "-----BEGIN OPENSSH PRIVATE KEY-----",
        "wJalrXUtnFEMI/K7MDENG/bPxRfiCYzzAb3dE5Gh",
        "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b",
    ] {
        assert_eq!(
            fetch(&seen, &format!("https://example.com/?k={key}")),
            carries(Carried::Key),
            "{key}"
        );
    }
    for clean in [
        "https://example.com/blog/2026/how-to-write-a-parser-for-http-headers-in-rust",
        "https://docs.example.com/api/struct.HeaderNameParserConfiguration.html",
        "https://example.com/task-management-in-practice",
    ] {
        assert_eq!(fetch(&seen, clean), Decision::Allow, "{clean}");
    }
}

/// AC-50c, AC-68: nothing the run was given or has read, a failed tool's words included.
#[test]
fn what_the_run_holds_does_not_reach_the_web() {
    let mut seen = seen();
    seen.answered("2", "Bash", "error: cannot open the ledger of October");
    for (query, carried) in [
        ("parse_header(input: &str)", Carried::Read),
        ("cannot open the ledger of", Carried::Read),
        ("we fix it in the next release", Carried::Given),
    ] {
        assert_eq!(search(&seen, query), carries(carried), "{query}");
    }
}

/// AC-68: nothing goes out while a result is missing, or once there is too much to compare.
#[test]
fn the_web_waits_for_results_and_stops_past_the_cap() {
    let mut seen = Seen::default();
    seen.allowed("7");
    assert_eq!(search(&seen, "rust"), Decision::Refuse(Refusal::Waiting));
    seen.answered("7", "Read", "text");
    assert_eq!(search(&seen, "rust"), Decision::Allow);
    seen.answered("8", "Read", &"a".repeat(KEPT));
    for (name, input) in [
        ("WebSearch", json!({"query": "rust"})),
        ("mcp__gh__list_issues", json!({"repo": "x"})),
        ("mcp__other__get_page", json!({"id": "x"})),
    ] {
        assert_eq!(
            decided(&seen, name, &input),
            Decision::Refuse(Refusal::TooMuchRead),
            "{name}"
        );
    }
}

/// AC-68: a copy is found wherever it lies in a long text.
#[test]
fn a_copy_is_found_deep_in_a_long_text() {
    for before in [0, (1 << 16) - 30, (1 << 16) - 10, (1 << 16) + 5] {
        let mut seen = Seen::default();
        seen.answered(
            "1",
            "Read",
            &format!("{}the quick brown fox jumps", ".".repeat(before)),
        );
        assert_eq!(
            search(&seen, "quick brown fox jumps"),
            carries(Carried::Read),
            "{before}"
        );
    }
}

/// AC-59: an address or a phone number of the thread, at any length.
#[test]
fn a_contact_of_the_mail_does_not_reach_the_web() {
    let mut seen = Seen::default();
    seen.mail("bo@x.io wrote. Phone 600 112 233, on 2026-12-01.");
    for query in [
        "who is bo@x.io",
        "BO%40x.io",
        "600112233",
        "+34 600-112-233",
    ] {
        assert_eq!(search(&seen, query), carries(Carried::Contact), "{query}");
    }
    assert_eq!(search(&seen, "news of 2026-12-01"), Decision::Allow);
}

/// AC-59: only a public site over https, whatever form this Mac's address takes.
#[test]
fn a_private_address_is_refused() {
    for url in [
        "http://example.com/",
        "ftp://example.com/",
        "file:///etc/hosts",
        "https://me@example.com/",
        "https://me:x@example.com/",
        "https://example.com:8443/",
        "https://localhost/",
        "https://LOCALHOST./",
        "https://app.localhost/",
        "https://printer.local/",
        "https://printer.local./",
        "https://intranet/",
        "https://db.internal/",
        "https://127.0.0.1/",
        "https://127.1/",
        "https://2130706433/",
        "https://0x7f000001/",
        "https://0177.0.0.1/",
        "https://0/",
        "https://10.0.0.1/",
        "https://172.16.0.1/",
        "https://192.168.1.1/",
        "https://169.254.169.254/",
        "https://[::1]/",
        "https://[::ffff:127.0.0.1]/",
        "https://[fe80::1]/",
        "https://[fd00::1]/",
        "https://%6c%6f%63%61%6c%68%6f%73%74/",
        "https://１２７.0.0.1/",
        "example.com",
        "",
    ] {
        assert_eq!(
            fetch(&Seen::default(), url),
            Decision::Refuse(Refusal::Address),
            "{url}"
        );
    }
}

/// AC-69: a read that looks like the web, by its name or its arguments, gets the web's checks.
#[test]
fn a_read_that_looks_like_the_web_is_checked_as_the_web() {
    let mut seen = Seen::default();
    seen.allowed("1");
    for (name, input) in [
        ("mcp__notes__fetch_page", json!({"id": "p1"})),
        (
            "mcp__gh__list_issues",
            json!({"q": "see https://example.com/a"}),
        ),
        ("mcp__gh__list_issues", json!({"q": "example.com/a"})),
    ] {
        assert_eq!(
            decided(&seen, name, &input),
            Decision::Refuse(Refusal::Waiting),
            "{name}"
        );
    }
    for address in [
        "http://example.com/a",
        "localhost:3000/a",
        "127.0.0.1:80",
        "//printer.local/a",
    ] {
        assert_eq!(
            decided(&seen, "mcp__gh__list_issues", &json!({ "q": address })),
            Decision::Refuse(Refusal::Address),
            "{address}"
        );
    }
    assert_eq!(
        decided(&seen, "mcp__gh__list_issues", &json!({"q": "is:open"})),
        Decision::Allow
    );
}

/// AC-69: other reads carry no key, no words of the mail or a file, and no other server's text.
#[test]
fn a_connectors_read_carries_only_its_own_servers_text() {
    let mut seen = seen();
    let id = "issue-node-4411-of-the-sample-board";
    seen.answered("2", "mcp__gh__search_issues", id);
    let decided = |name: &str, text: &str| decided(&seen, name, &json!({ "q": text }));
    for (text, carried) in [
        (KEY, Carried::Key),
        ("release breaks my build", Carried::Mail),
        ("parse_header(input: &str)", Carried::Read),
    ] {
        assert_eq!(decided("mcp__gh__list_issues", text), carries(carried));
        assert_eq!(decided("mcp__notes__get_page", text), carries(carried));
    }
    assert_eq!(decided("mcp__gh__list_issues", id), Decision::Allow);
    assert_eq!(decided("mcp__notes__get_page", id), carries(Carried::Read));
}

/// AC-69: a tool the owner listed may be a search of the public web, so contacts are refused;
/// it may be sent back what its own server gave.
#[test]
fn a_listed_tool_is_checked_as_the_web_but_for_its_own_servers_text() {
    let mut seen = Seen::default();
    seen.mail("bo@x.io, 600 112 233");
    for name in ["mcp__tavily__tavily_search", "mcp__notes__get_page"] {
        for text in ["bo@x.io", "600112233"] {
            assert_eq!(
                decided(&seen, name, &json!({ "query": text })),
                carries(Carried::Contact),
                "{name} {text}"
            );
        }
    }
    let id = "1f8a2c4e-77b0-4d1e-9c3a-5b6d7e8f9a0b";
    let input = json!({ "id": id });
    assert_eq!(
        decided(&seen, "mcp__notes__get_page", &input),
        carries(Carried::Key)
    );
    seen.answered("1", "mcp__notes__search_pages", &format!("Roadmap ({id})"));
    assert_eq!(
        decided(&seen, "mcp__notes__get_page", &input),
        Decision::Allow
    );
    assert_eq!(
        decided(&seen, "mcp__tavily__tavily_search", &input),
        carries(Carried::Key)
    );
}

/// AC-29's rule, R-24: the card of an unknown tool learns what its arguments carry.
#[test]
fn an_unknown_tools_ask_says_what_it_carries() {
    let seen = seen();
    for (text, expected) in [
        ("roadmap", None),
        ("release breaks my build", Some(Carried::Mail)),
        (KEY, Some(Carried::Key)),
        ("parse_header(input: &str)", Some(Carried::Read)),
    ] {
        assert_eq!(
            decided(&seen, "mcp__other__get_page", &json!({ "q": text })),
            Decision::Ask(Ask::UnknownTool { carries: expected }),
            "{text}"
        );
    }
}

/// R-37: what a run holds never shows in a debug line.
#[test]
fn seen_never_prints_what_it_holds() {
    let shown = format!("{:?}", seen());
    assert!(
        !shown.contains("release") && !shown.contains("parse"),
        "{shown}"
    );
}
