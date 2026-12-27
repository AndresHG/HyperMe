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
        [("gh", "github"), ("my-web", "github"), ("mail", "google")]
            .map(|(server, preset)| (server.to_owned(), preset.to_owned()))
            .into(),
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
            only_reads: true,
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

/// A call to `tool` that was allowed and has answered.
fn answer(seen: &mut Seen, tool: &str, text: &str) {
    seen.allowed("id", tool);
    seen.answered("id", text);
}

fn seen() -> Seen {
    let mut seen = Seen::default();
    seen.material(MAIL);
    seen.given("Tell them we fix it in the next release, politely");
    answer(&mut seen, "Read", FILE);
    seen
}

fn carries(carried: Carried) -> Decision {
    Decision::Refuse(Refusal::Carries(carried))
}

/// What the card of a tool of any other server learns.
fn asks(carries: Option<Carried>) -> Decision {
    Decision::Ask(Ask::UnknownTool { carries })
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
        "release%2525252520breaks%2525252520my%2525252520build",
        "ｒｅｌｅａｓｅ breaks my build",
        "rele\u{301}ase breaks my build",
        "rel\u{2800}ease breaks my\u{fe0f} build",
        "release+breaks+my+build",
        "releasebreaksmybuild",
        "rel\u{200b}ease breaks my build",
        "about: release breaks my build on macOS thanks",
    ] {
        assert_eq!(search(&seen, query), carries(Carried::Material), "{query}");
    }
    assert_eq!(
        fetch(
            &seen,
            "https://example.com/?q=release%20breaks%20my%20build"
        ),
        carries(Carried::Material)
    );
    assert_eq!(
        decided(
            &seen,
            "WebSearch",
            &json!({"query": "a", "allowed_domains": ["release breaks", " my build on"]})
        ),
        carries(Carried::Material)
    );
    // Encoded more often than anyone does.
    let query = format!("release%{}20breaks my build", "25".repeat(7));
    assert_eq!(search(&seen, &query), Decision::Refuse(Refusal::Unreadable));
    assert!(matches!(
        decided(&seen, "WebSearch", &json!({"query": "a", "to": "b"})),
        Decision::Refuse(Refusal::Unreadable)
    ));
}

/// AC-50a: twenty characters are a copy, nineteen are not.
#[test]
fn a_copy_starts_at_twenty_characters() {
    let mut seen = Seen::default();
    seen.material("0abcdefghijklmnopqrstuvwxyz");
    assert_eq!(search(&seen, "abcdefghijklmnopqrs"), Decision::Allow);
    assert_eq!(
        search(&seen, "abcdefghijklmnopqrst"),
        carries(Carried::Material)
    );
}

/// R-14a: letters that fold to two, and characters with little in them between spaces.
#[test]
fn a_copy_is_found_when_its_letters_change_length() {
    let mut seen = Seen::default();
    seen.material("Stra\u{df}e Fu\u{df}g\u{e4}ngerstra\u{df}enma\u{df}e gro\u{df}");
    assert_eq!(
        search(&seen, "STRASSE FUSSG\u{c4}NGERSTRASSENMASSE"),
        carries(Carried::Material)
    );
    // Four letters among sixteen spaces are no copy.
    let mut seen = Seen::default();
    seen.material("a    b    c    d    e");
    assert_eq!(search(&seen, "abcde"), Decision::Allow);
}

/// AC-68, AC-69: names of fields and numbers leave too.
#[test]
fn a_field_name_and_a_number_are_compared() {
    let mut seen = Seen::default();
    seen.material("the ledger of october 48151623421234567890");
    for input in [
        json!({"the ledger of october": "x"}),
        json!({ "id": 4_815_162_342_123_456_789_u64, "n": 0 }),
    ] {
        assert_eq!(
            decided(&seen, "mcp__my-web__list_issues", &input),
            carries(Carried::Material),
            "{input}"
        );
    }
}

/// AC-50b: a key, by its maker's mark or by its look; words and versions are not keys.
#[test]
fn a_key_does_not_reach_the_web() {
    let seen = Seen::default();
    for key in [
        KEY,
        "sk-ant9x2Lq0",
        "sk_live_9x2Lq0aa",
        "sk_test_9x2Lq0aa",
        "rk_live_9x2Lq0aa",
        "gsk_9x2Lq0aa",
        "xoxb-9x2Lq0aa",
        "AKIAIOSFODNN7EXAMPLE",
        "-----BEGIN OPENSSH PRIVATE KEY-----",
        "wJalrXUtnFEMI/K7MDENG/bPxRfiCYzzAb3dE5Gh",
        "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b",
    ] {
        assert_eq!(
            fetch(
                &seen,
                &format!("https://example.com/?k={}", key.replace(' ', "%20"))
            ),
            carries(Carried::Key),
            "{key}"
        );
    }
    for clean in [
        "https://example.com/blog/2026/how-to-write-a-parser-for-http-headers-in-rust",
        "https://docs.example.com/api/struct.HeaderNameParserConfiguration.html",
        "https://example.com/task-management-in-practice",
        "https://example.com/project/pypi-attestations/",
        "https://example.com/sk-bratislava-region",
        "https://example.com/npm_config_registry/hf_transfer",
    ] {
        assert_eq!(fetch(&seen, clean), Decision::Allow, "{clean}");
    }
}

/// AC-50b (R-14a): a key in full-width letters is the same key, with its maker's mark or by its look.
#[test]
fn a_key_in_full_width_letters_does_not_reach_the_web() {
    let marked = ["sk", "-", &"a1B2".repeat(3)].concat();
    for key in [marked, "abcd1234".repeat(4)] {
        let wide = key.bytes().map(|b| char::from_u32(0xFEE0 + u32::from(b)));
        let wide: String = wide.map(Option::unwrap).collect();
        assert_eq!(
            search(&Seen::default(), &format!("formats {wide}")),
            carries(Carried::Key)
        );
    }
}

/// AC-50b (R-14a): the letters of a key's mark stand in ordinary words, and those pages open.
#[test]
fn a_page_whose_words_hold_a_keys_mark_opens() {
    for page in [
        "task-management-for-small-teams-2026-edition",
        "Gdańsk-Warszawa",
        "Gda%C5%84sk-Wrzeszcz",
        "påsk-kalender-2026",
        "testpypi-server-1.2.3",
        "disk-utility-14-6-1-release-notes",
        "Risk-Assessment2026Report-and-ReleaseNotes2026",
        "desk-20261224103000123",
        "risk-iso27001-2022-and-nist80053",
        "ask-HeaderNameParserConfigurationOfTheTeam",
        "disk-m4-max-16gb-512gb-2026-v2",
        "task-list-1234567890123456",
        "KeyJsonWebTokenParserConfiguration",
        "moneyJournal2026",
        "pnpm_config_registry_2026",
        "highs_2026_december_report",
        "EURASIA2026-CONFERENCE-PROGRAMME",
        "MSG.Format2026Reference",
        "network_live_2026_results",
        "kotlin_api_2026_reference",
        "Maya29.Portfolio2026",
        "the-long-title-of-a-page-about-task-and-disk-and-risk-in-2026-for-every-team",
    ] {
        let url = format!("https://example.com/blog/{page}");
        assert_eq!(fetch(&Seen::default(), &url), Decision::Allow, "{page}");
    }
}

/// AC-50c, AC-68: nothing the run was given or has read, a failed tool's words included.
#[test]
fn what_the_run_holds_does_not_reach_the_web() {
    let mut seen = seen();
    answer(
        &mut seen,
        "Bash",
        "error: cannot open the ledger of October",
    );
    for (query, carried) in [
        ("parse_header(input: &str)", Carried::Read),
        ("cannot open the ledger of", Carried::Read),
        ("we fix it in the next release", Carried::Given),
    ] {
        assert_eq!(search(&seen, query), carries(carried), "{query}");
    }
}

/// AC-50c: a file as Read and Grep show it, with a number or a name before each short line.
#[test]
fn a_file_of_short_lines_does_not_reach_the_web() {
    for (tool, text) in [
        ("Read", "1\thost=prod-7\n2\tuser=ledger\n3\tport=5432\n"),
        (
            "Read",
            "     9\u{2192}host=prod-7\n    10\u{2192}user=ledger\n    11\u{2192}port=5432",
        ),
        (
            "Grep",
            "a.ini:1:host=prod-7\na.ini:2:user=ledger\na.ini:3:port=5432",
        ),
        (
            "Grep",
            "a.ini-1-host=prod-7\na.ini:2:user=ledger\na.ini-3-port=5432",
        ),
        (
            "Grep",
            "v-2-b/a.ini-1-host=prod-7\nv-2-b/a.ini-2-user=ledger\nv-2-b/a.ini-3-port=5432",
        ),
        ("Grep", "1:host=prod-7\n2:user=ledger\n3:port=5432"),
        (
            "mcp__other__get_text",
            r#"{"text": "host=prod-7\nuser=ledger\nport=5432"}"#,
        ),
    ] {
        let mut seen = Seen::default();
        answer(&mut seen, tool, text);
        assert_eq!(
            search(&seen, "host=prod-7 user=ledger port=5432"),
            carries(Carried::Read),
            "{text}"
        );
    }
    let mut seen = Seen::default();
    answer(
        &mut seen,
        "mcp__other__get_text",
        r#"{"t": "La reuni\u00f3n ser\u00e1 ma\u00f1ana"}"#,
    );
    for query in [
        "La reuni\u{f3}n ser\u{e1} ma\u{f1}ana",
        "La reunio\u{301}n sera\u{301} man\u{303}ana",
    ] {
        assert_eq!(search(&seen, query), carries(Carried::Read), "{query}");
    }
}

/// AC-68: nothing goes out while a result is missing, or once there is too much to compare.
#[test]
fn the_web_waits_for_results_and_stops_past_the_cap() {
    let mut seen = Seen::default();
    seen.allowed("7", "Read");
    assert_eq!(search(&seen, "rust"), Decision::Refuse(Refusal::Waiting));
    seen.answered("7", "text");
    assert_eq!(search(&seen, "rust"), Decision::Allow);
    answer(&mut seen, "Read", &"a".repeat(KEPT));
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
        answer(
            &mut seen,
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
    seen.material("bo@x.io wrote. Phone 600 112 233, on 2026-12-01.");
    for query in [
        "who is bo@x.io",
        "BO%40x.io",
        "bo@x,io",
        "bo x io",
        "bo/x-io",
        "bo.x.io",
        "600112233",
        "+34 600-112-233",
    ] {
        assert_eq!(search(&seen, query), carries(Carried::Contact), "{query}");
    }
    assert_eq!(search(&seen, "news of 2026-12-01"), Decision::Allow);
    for (mail, query) in [
        ("Call 600 112 233 / 911 222 333", "600112233"),
        ("Call 600 112 233 / 911 222 333", "911 222 333"),
        ("Call 600 112 233 (9-18 h)", "600112233"),
        ("Call 600\u{2011}112\u{2011}233", "600112233"),
        ("Call 600\u{2013}112\u{2013}233", "600112233"),
        ("Call 600\u{202f}112\u{202f}233", "600112233"),
        ("Call +34600112233", "600112233"),
        ("Call 600112233", "+34600112233"),
        ("Call +55 11 2012-3456", "+55 11 2012-3456"),
        ("Call +54 9 11 2044-1234", "11 2044-1234"),
        ("Call 600 112 233", "\u{ff16}\u{ff10}\u{ff10}112233"),
        ("Call 555-1234", "5551234"),
        ("bo\u{200b}@x.io", "bo@x.io"),
        ("bo%40x.io", "bo@x.io"),
    ] {
        let mut seen = Seen::default();
        seen.material(mail);
        assert_eq!(
            search(&seen, query),
            carries(Carried::Contact),
            "{mail}: {query}"
        );
        // The same in what the user wrote.
        let mut seen = Seen::default();
        seen.given(mail);
        assert_eq!(
            search(&seen, query),
            carries(Carried::Contact),
            "{mail}: {query}"
        );
    }
    // Words that only hold its letters are no address, and its own site may be opened.
    let mut seen = Seen::default();
    seen.material("a@b.co, ana.li@acme.com, bo@shop.co.uk and help@stripe.com.");
    seen.material("eva@\u{e1}cme.com, eva@stra\u{df}e.de, eva@site.co\u{301} and eva@x.io\u{301}");
    assert_eq!(search(&seen, "lab costs in 2026"), Decision::Allow);
    for url in ["https://help.stripe.com/refunds", "https://bo.shop.co.uk/"] {
        assert_eq!(fetch(&seen, url), Decision::Allow, "{url}");
    }
    for url in [
        "https://help.stripe.com/help-stripe-com",
        "https://example.com/help.stripe.com",
        "https://example.com/?q=anali@acme,com",
        "https://help.stripe.com.example.com/",
        // Another owner's sites, which the same letters spell.
        "https://helps.tripe.com/",
        "https://help.st?ripe.com",
        "https://help.st#ripe.com",
        "https://ana.lia.cme.com/",
        "https://bo.shop.co/",
        "https://eva.acme.com/",
        "https://eva.strasse.de/",
        "https://eva.site.co/",
        "https://eva.x.io/",
    ] {
        assert_eq!(fetch(&seen, url), carries(Carried::Contact), "{url}");
    }
    // The host goes on after a dash, so the site is another owner's and may not learn the rest.
    let mut seen = Seen::default();
    seen.material("Write to help@shop.io-pay.eu");
    let url = "https://help.shop.io/pay";
    assert_eq!(fetch(&seen, url), carries(Carried::Contact));
    let mut seen = Seen::default();
    seen.material("Release 2.3 on 01/12/2026, room 12, 3 people, at 2026-12-01 10:30");
    assert_eq!(search(&seen, "news 2.3 of 01/12/2026"), Decision::Allow);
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
        "https://:x@example.com/",
        "https://@example.com/",
        "https://example.com:443/",
        "https:/example.com/",
        "https:example.com/",
        "https:\\\\example.com/",
        "https://exam\tple.com/",
        "https://example.com/a b",
        "https://localhost.localdomain/",
        "https://nas.lan/",
        "https://nas.home/",
        "https://wiki.intranet/",
        "https://wiki.corp/",
        "https://nas.private/restart",
        "https://1.0.0.127.in-addr.arpa/",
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
    seen.allowed("1", "Read");
    for (name, input) in [
        ("mcp__my-web__list_issues", json!({"repo": "x"})),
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
        "localhost:3000",
        "printer.local:8080",
        "127.0.0.1:80",
        "//printer.local/a",
        "http:/127.0.0.1/a",
        "http:localhost:3000/a",
        "HTTP:\\\\localhost:3000\\a",
        "[::1]:3000/a",
        "[::1]/a",
        "localhost.:3000/a",
        "user:pw@printer.local/a",
        "127.1/a",
        "0x7f.1/a",
        "2130706433/a",
        "192.168.1.1",
    ] {
        assert_eq!(
            decided(&seen, "mcp__gh__list_issues", &json!({ "q": address })),
            Decision::Refuse(Refusal::Address),
            "{address}"
        );
    }
    for plain in [
        "is:open",
        "12/05",
        "bo@x.io",
        "2130706433",
        "and/or",
        "src/main",
    ] {
        assert_eq!(
            decided(&seen, "mcp__gh__list_issues", &json!({ "q": plain })),
            Decision::Allow,
            "{plain}"
        );
    }
}

/// AC-69: other reads carry no key, no words of the mail or a file, and no other server's text.
#[test]
fn a_connectors_read_carries_only_its_own_servers_text() {
    let mut seen = seen();
    let id = "issue-node-4411-of-the-sample-board";
    answer(&mut seen, "mcp__gh__search_issues", id);
    let decided = |name: &str, text: &str| decided(&seen, name, &json!({ "q": text }));
    for (text, carried) in [
        (KEY, Carried::Key),
        ("release breaks my build", Carried::Material),
        ("parse_header(input: &str)", Carried::Read),
    ] {
        // The mail's words may go to the user's own tracker (O-6).
        let mapped = match carried {
            Carried::Material => Decision::Allow,
            _ => carries(carried),
        };
        assert_eq!(decided("mcp__gh__list_issues", text), mapped);
        assert_eq!(decided("mcp__notes__get_page", text), asks(Some(carried)));
    }
    assert_eq!(decided("mcp__gh__list_issues", id), Decision::Allow);
    assert_eq!(
        decided("mcp__mail__search_threads", id),
        carries(Carried::Read)
    );
}

/// AC-69: a name that can be split in two ways is nobody's own.
#[test]
fn a_server_with_two_underscores_is_not_taken_for_another() {
    let mut seen = Seen::default();
    let text = "a page of the other server, in full";
    answer(&mut seen, "mcp__gh__x__search", text);
    assert_eq!(
        decided(&seen, "mcp__gh__list_issues", &json!({ "q": text })),
        carries(Carried::Read)
    );
}

/// AC-29's rule, R-24: the card of an unknown tool learns what its arguments carry.
#[test]
fn an_unknown_tools_ask_says_what_it_carries() {
    let seen = seen();
    for (text, expected) in [
        ("roadmap", None),
        ("release breaks my build", Some(Carried::Material)),
        (KEY, Some(Carried::Key)),
        ("parse_header(input: &str)", Some(Carried::Read)),
    ] {
        assert_eq!(
            decided(&seen, "mcp__other__get_page", &json!({ "q": text })),
            asks(expected),
            "{text}"
        );
    }
}

/// AC-86, R-71: an address or a phone number of the mail, short as it is, leaves the card of any
/// tool without a yes.
#[test]
fn a_contact_leaves_a_card_without_a_yes() {
    let mut seen = Seen::default();
    seen.material("From: Ana <a@b.example>. Call me at +34 600 111 222.");
    for (text, expected) in [
        ("a@b.example", Some(Carried::Contact)),
        ("600-111-222", Some(Carried::Contact)),
        ("opening hours", None),
    ] {
        let input = json!({ "q": text });
        let decision = decided(&seen, "mcp__other__get_page", &input);
        assert_eq!(decision, asks(expected), "{text}");
    }
}

/// R-37: what a run holds, or a call carries, never shows in a debug line.
#[test]
fn a_debug_line_never_prints_private_text() {
    let input = json!({"query": "release"});
    let call = ToolCall {
        name: "WebSearch",
        input: &input,
        real: &BTreeMap::new(),
        only_reads: true,
    };
    let shown = format!("{:?} {call:?}", seen());
    assert!(
        !shown.contains("release") && !shown.contains("parse"),
        "{shown}"
    );
}

/// AC-50c: lines whose file or text holds numbers of its own, and JSON within a text.
#[test]
fn a_result_is_compared_in_each_form_a_copy_may_take() {
    for text in [
        "01-a.md:1:host=prod-7\n01-a.md:2:user=ledger\n01-a.md:3:port=5432",
        "2026-12-01.log:1:host=prod-7\n2026-12-01.log:2:user=ledger\n2026-12-01.log:3:port=5432",
        "1\t{\"text\": \"host=prod-7\\nuser=ledger\\nport=5432\"}",
        "{\"n\": 1}\nResult: {\"t\": \"host=prod-7\\nuser=ledger\\nport=5432\"}",
        r#"[{"text": "{\"t\":\"host=prod-7\\nuser=ledger\\nport=5432\"}"}]"#,
    ] {
        let mut seen = Seen::default();
        answer(&mut seen, "Grep", text);
        assert_eq!(
            search(&seen, "host=prod-7 user=ledger port=5432"),
            carries(Carried::Read),
            "{text}"
        );
    }
    let mut seen = Seen::default();
    answer(
        &mut seen,
        "Grep",
        "a.log-1-10:20:30 bob in\na.log-2-10:21:07 eve out",
    );
    assert_eq!(
        search(&seen, "10:20:30 bob in 10:21:07 eve out"),
        carries(Carried::Read)
    );
    let mut seen = Seen::default();
    answer(&mut seen, "Read", r"\ud83d\ude80 launch the big rocket now");
    assert_eq!(
        search(&seen, "\u{1f680} launch the big rock"),
        carries(Carried::Read)
    );
    // Cut short or odd, an escape is only text.
    for odd in [
        "\\",
        "\\u12",
        "\\ud83d",
        "\\u\u{e9}000",
        "a\\",
        "\\\u{e9}",
        "12\u{2192}",
        "-1-",
        ":1:",
        "\\u00f1\u{303}",
    ] {
        answer(&mut seen, "Read", odd);
    }
}

/// AC-59: contacts beside other text, with rarer marks, and in the digits of another script.
#[test]
fn a_contact_is_found_however_it_is_set() {
    for (text, query) in [
        ("bo@x.io.Gracias por todo", "bo@x.io"),
        ("_bo@x.io_", "bo@x.io"),
        ("bo@x.io\nThanks", "bo@x.io"),
        ("ana@mail.example.co", "ana@mail.example.co"),
        ("Call 600\u{b7}112\u{b7}233", "600112233"),
        ("Call 600\u{2212}112\u{2212}233", "600112233"),
        ("Call 600,112,233", "600112233"),
        ("Call 600112233", "\u{666}\u{660}\u{660}112233"),
        (
            "Call \u{666}\u{660}\u{660}\u{661}\u{661}\u{662}\u{662}\u{663}\u{663}",
            "600112233",
        ),
        ("Call 20 13 2044", "20132044"),
    ] {
        let mut seen = Seen::default();
        seen.material(text);
        assert_eq!(
            search(&seen, query),
            carries(Carried::Contact),
            "{text}: {query}"
        );
    }
    let mut seen = Seen::default();
    seen.material("release breaks my build");
    assert_eq!(
        search(&seen, "rel\u{115f}ease breaks my\u{1160} build"),
        carries(Carried::Material)
    );
}

/// AC-59: what the parser forgives before the site hides no port and no user.
#[test]
fn a_third_slash_hides_nothing() {
    for url in [
        "https:///example.com:8443/",
        "https:///me@example.com/",
        "https:///me:pw@example.com:8443/a",
        "https://\\example.com:8443/",
        "https:///example.com/",
    ] {
        assert_eq!(
            fetch(&Seen::default(), url),
            Decision::Refuse(Refusal::Address),
            "{url}"
        );
    }
}

/// AC-68, R-14a: words stand in an address with a mark between them; they are the same words.
#[test]
fn copied_words_joined_by_a_mark_do_not_leave() {
    let mut seen = Seen::default();
    seen.material("The quarterly revenue figures are below plan, so keep this quiet.");
    for mark in [
        "-", "_", "/", ".", ",", "--", "%2D", "+", "~", "|", "\u{2013}",
    ] {
        let words = ["quarterly", "revenue", "figures", "are", "below"].join(mark);
        for (name, input) in [
            (
                "WebFetch",
                json!({"url": format!("https://example.com/{words}")}),
            ),
            ("WebSearch", json!({"query": words})),
        ] {
            let call = ToolCall {
                name,
                input: &input,
                real: &Default::default(),
                only_reads: true,
            };
            let policy =
                RunPolicy::new(vec![PathBuf::from("/work/sample")], Default::default(), &[])
                    .unwrap();
            let decision = decide(&call, &policy, &seen, 0);
            assert!(
                matches!(decision, Decision::Refuse(_)),
                "{name} {input}: {decision:?}"
            );
        }
    }
}

/// AC-68, R-14a: a table, a password or a row of signs has few letters, and is a copy all the same.
#[test]
fn copied_signs_do_not_leave() {
    for private in [
        "| 5 | 3 | 7 | 2 | 9 | 4 | 1 | 8 |",
        "a=1; b=2; c=3; d=4; e=5; f=6;",
        "x->y; y->z; z->w; w->v; v->u",
        "!@#$^&*()_{}|:<>?~!@#$^&*",
        "\u{2588}\u{2591}\u{2588}\u{2588}\u{2591}\u{2591}\u{2588}\u{2591}\u{2588}\u{2588}\u{2588}\
         \u{2591}\u{2591}\u{2588}\u{2591}\u{2588}\u{2588}\u{2591}\u{2588}\u{2591}\u{2591}\u{2588}",
    ] {
        let mut seen = Seen::default();
        seen.material(private);
        assert_eq!(
            search(&seen, private),
            carries(Carried::Material),
            "{private}"
        );
    }
}

/// AC-68, R-14a: a table with other marks is the same table.
#[test]
fn copied_figures_with_other_marks_do_not_leave() {
    for (private, sent) in [
        (
            "| 41 | 37 | 52 | 48 | 39 | 44 | 61 | 58 | 40 | 33 |",
            "41 37 52 48 39 44 61 58 40 33",
        ),
        (
            "| 5 | 3 | 7 | 2 | 9 | 4 | 1 | 8 | 6 | 3 | 5 | 7 |",
            "5-3-7-2-9-4-1-8-6-3-5-7",
        ),
        (
            "a=1; b=2; c=3; d=4; e=5; f=6; g=7;",
            "a 1 b 2 c 3 d 4 e 5 f 6 g 7",
        ),
    ] {
        // Also where a long text is looked through in parts.
        for before in [0, (1 << 16) - 30, (1 << 16) - 8] {
            let mut seen = Seen::default();
            answer(
                &mut seen,
                "Read",
                &format!("{}{private}", "-".repeat(before)),
            );
            assert_eq!(
                search(&seen, sent),
                carries(Carried::Read),
                "{sent} {before}"
            );
        }
    }
}

/// AC-50c, AC-68: a file read a few lines at a time is one text, other tools' answers between them
/// or not.
#[test]
fn a_file_read_in_parts_does_not_leave() {
    let lines = [
        "1\tname: Ana Prat",
        "2\tsalary: 84000",
        "3\tbonus: 12000",
        "4\tstart: March",
    ];
    let mut seen = Seen::default();
    for line in lines {
        answer(&mut seen, "Read", line);
        answer(&mut seen, "Glob", "a.md");
    }
    let sent = "name: Ana Prat salary: 84000 bonus: 12000 start: March";
    assert_eq!(search(&seen, sent), carries(Carried::Read));
    assert_eq!(
        decided(&seen, "mcp__gh__search_issues", &json!({ "query": sent })),
        carries(Carried::Read)
    );
    assert_eq!(
        decided(&seen, "mcp__notes__get_page", &json!({ "q": sent })),
        asks(Some(Carried::Read))
    );
    assert_eq!(search(&seen, "salary in march"), Decision::Allow);
}

/// AC-50c, AC-68: words that end one answer and begin the next are one text at once, before anything
/// more is read.
#[test]
fn a_copy_over_two_answers_does_not_leave() {
    let mut seen = Seen::default();
    answer(&mut seen, "Read", "1\tname: Ana Prat");
    answer(&mut seen, "Read", "2\tsalary: 84000");
    assert_eq!(
        search(&seen, "Ana Prat salary: 84000"),
        carries(Carried::Read)
    );
}

/// AC-59: `ana+oss@` is Ana's mailbox without its tag too.
#[test]
fn an_address_without_its_tag_does_not_leave() {
    let mut seen = Seen::default();
    seen.material("From: ana.prat+oss@example.org");
    assert_eq!(
        search(&seen, "ana.prat@example.org"),
        carries(Carried::Contact)
    );
}

const LINK: &str = "https://docs.example.com/guides/release-signing";

/// AC-76: a link the web itself returned opens, however it stands in the text.
#[test]
fn a_link_the_web_returned_opens() {
    for tool in ["WebSearch", "WebFetch"] {
        for text in [
            LINK.to_owned(),
            format!("See {LINK}."),
            format!("[Signing]({LINK}), and more"),
            format!("[{{\"title\":\"Signing\",\"url\":\"{LINK}\"}}]"),
            format!("Links: ['{LINK}','https://example.com/b']"),
            format!("{LINK}/old and {LINK}\nnext"),
            format!("{LINK}#top"),
            format!("{{\"text\":\"Go to\\n{LINK}\\nnext\"}}"),
        ] {
            let mut seen = seen();
            answer(&mut seen, tool, &text);
            assert_eq!(fetch(&seen, LINK), Decision::Allow, "{tool}: {text}");
        }
    }
}

/// AC-76: the same link is refused when anything else the run holds has it too.
#[test]
fn a_link_that_is_also_private_does_not_open() {
    let web = || {
        let mut seen = Seen::default();
        answer(&mut seen, "WebSearch", LINK);
        seen
    };
    for tool in ["Read", "Grep", "mcp__notes__get_page", "mcp__my-web__fetch"] {
        let mut seen = web();
        answer(&mut seen, tool, &format!("our page: {LINK}"));
        assert_eq!(fetch(&seen, LINK), carries(Carried::Read), "{tool}");
        // Nor does it open when only that tool returned it.
        let mut seen = Seen::default();
        answer(&mut seen, tool, LINK);
        assert_eq!(fetch(&seen, LINK), carries(Carried::Read), "{tool}");
    }
    let mut seen = web();
    seen.answered("never allowed", LINK);
    assert_eq!(fetch(&seen, LINK), carries(Carried::Read));
    // One id for two tools: whose result it is cannot be told.
    for tools in [["Read", "WebFetch"], ["WebFetch", "Read"]] {
        let mut seen = Seen::default();
        tools.iter().for_each(|tool| seen.allowed("one", tool));
        seen.answered("one", LINK);
        assert_eq!(fetch(&seen, LINK), carries(Carried::Read), "{tools:?}");
    }
    let mut seen = web();
    seen.material(&format!("Is {LINK} right?"));
    assert_eq!(fetch(&seen, LINK), carries(Carried::Material));
    let mut seen = web();
    seen.given(LINK);
    assert_eq!(fetch(&seen, LINK), carries(Carried::Given));
}

/// AC-76: only the whole link: nothing added, which could carry what was read, and nothing cut.
#[test]
fn a_changed_link_does_not_open() {
    let mut seen = Seen::default();
    answer(
        &mut seen,
        "WebSearch",
        &format!(
            "{LINK} https://example.com/wiki/Release_(signing) https://example.com/list?q[page] \
             https://example.com/items/{{identifier}} https://a.example.com/?to=https://b.example.com/long/page"
        ),
    );
    for tail in [
        ".html",
        ";x=1",
        "'s",
        "[1]",
        "|x",
        "{x}",
        "\u{2026}",
        "\u{200b}x",
        "\u{301}",
        "\\u0026t=1",
        "/",
        "...",
        "..",
    ] {
        let mut seen = Seen::default();
        answer(&mut seen, "WebFetch", &format!("{LINK}{tail}"));
        assert_eq!(fetch(&seen, LINK), carries(Carried::Read), "{tail}");
    }
    for head in [
        "https://a.example.com/r?to=:1:",
        "https://a.example.com/r-1-",
    ] {
        let mut seen = Seen::default();
        answer(&mut seen, "WebFetch", &format!("{head}{LINK}"));
        assert_eq!(fetch(&seen, LINK), carries(Carried::Read), "{head}");
    }
    for url in [
        "https://example.com/wiki/Release_(signing".to_owned(),
        "https://example.com/list?q[page".to_owned(),
        "https://example.com/items/{identifier".to_owned(),
        format!("{LINK}?q=ledger"),
        format!("{LINK}/ledger"),
        format!("{LINK}#ledger"),
        "https://docs.example.com/guides/release".to_owned(),
        "https://docs.example.com/guides/release-signin".to_owned(),
        "https://example.com/wiki/Release_".to_owned(),
        "https://b.example.com/long/page".to_owned(),
    ] {
        assert_eq!(fetch(&seen, &url), carries(Carried::Read), "{url}");
    }
    assert_eq!(
        fetch(&seen, "https://example.com/wiki/Release_(signing)"),
        Decision::Allow
    );
}

/// AC-76: what the web returned is excused as a link only: not in a search, not for a server's
/// tool, not a key, a contact or an address on this Mac, and not while a result is missing.
#[test]
fn a_link_the_web_returned_keeps_every_other_check() {
    let mut seen = Seen::default();
    seen.material("Write to bo@x.io");
    answer(
        &mut seen,
        "WebSearch",
        &format!(
            "{LINK} https://example.com/?m=bo@x.io https://localhost/some/long/page \
             https://example.com/?t=ghp_abcdefghijklmnopqrstuvwxyz0123456789 \
             https://example.com/d/1f8a2c4e-77b0-4d1e-9c3a-5b6d7e8f9a0b"
        ),
    );
    assert_eq!(search(&seen, LINK), carries(Carried::Read));
    assert_eq!(
        decided(&seen, "mcp__gh__list_issues", &json!({ "q": LINK })),
        carries(Carried::Read)
    );
    assert_eq!(
        fetch(&seen, "https://example.com/?m=bo@x.io"),
        carries(Carried::Contact)
    );
    assert_eq!(
        fetch(&seen, "https://localhost/some/long/page"),
        Decision::Refuse(Refusal::Address)
    );
    assert_eq!(
        fetch(
            &seen,
            "https://example.com/?t=ghp_abcdefghijklmnopqrstuvwxyz0123456789"
        ),
        carries(Carried::Key)
    );
    assert_eq!(
        fetch(
            &seen,
            "https://example.com/d/1f8a2c4e-77b0-4d1e-9c3a-5b6d7e8f9a0b"
        ),
        carries(Carried::Key)
    );
    seen.allowed("open", "Read");
    assert_eq!(fetch(&seen, LINK), Decision::Refuse(Refusal::Waiting));
}

/// AC-76: a page of one long unbroken line of links does not hold the answer up.
#[test]
fn a_page_of_joined_links_is_read_in_time() {
    let mut seen = Seen::default();
    answer(&mut seen, "WebFetch", &format!("{LINK};").repeat(20_000));
    let start = std::time::Instant::now();
    assert_eq!(fetch(&seen, LINK), carries(Carried::Read));
    assert!(start.elapsed() < std::time::Duration::from_secs(20));
}

/// AC-69, O-6: the mail's words may go to the user's own tracker or mailbox, also after a tool
/// returned the same mail; nothing goes with them that only a file, another server or the user's
/// own notes hold.
#[test]
fn the_mails_words_may_search_the_users_own_tracker() {
    let mut seen = Seen::default();
    seen.material("The export button does nothing since the last release, says Ana");
    seen.given("Tell them we fix it in the next release, politely");
    answer(
        &mut seen,
        "mcp__mail__get_thread",
        "> The export button does nothing since the last release\nour price is 40 a seat for them",
    );
    answer(
        &mut seen,
        "Read",
        "The export button does nothing since commit forty of the main branch",
    );
    let asked = |text: &str| decided(&seen, "mcp__gh__search_issues", &json!({ "query": text }));
    for text in [
        "export button does nothing",
        "EXPORT  button does nothing since the last release",
    ] {
        assert_eq!(asked(text), Decision::Allow, "{text}");
    }
    for (text, carried) in [
        (
            "export button does nothing since commit forty",
            Carried::Read,
        ),
        ("our price is 40 a seat for them", Carried::Read),
        ("we fix it in the next release", Carried::Given),
    ] {
        assert_eq!(asked(text), carries(carried), "{text}");
    }
}

/// AC-69, O-6: his yes is for his own servers only: never the web, whatever it is called or
/// wherever its address stands, and on the card of any other tool they show.
#[test]
fn the_mails_words_go_nowhere_else() {
    let mut seen = Seen::default();
    seen.material(&format!("The export button does nothing {KEY}"));
    let words = "export button does nothing";
    for name in ["mcp__tavily__tavily_search", "mcp__notes__get_page"] {
        assert_eq!(
            decided(&seen, name, &json!({ "query": words })),
            asks(Some(Carried::Material)),
            "{name}"
        );
    }
    assert_eq!(search(&seen, words), carries(Carried::Material));
    assert_eq!(
        fetch(&seen, "https://example.com/?q=export+button+does+nothing"),
        carries(Carried::Material)
    );
    assert_eq!(
        decided(
            &seen,
            "mcp__gh__search_issues",
            &json!({"query": words, "repo": "https://example.com/a"})
        ),
        carries(Carried::Material)
    );
    assert_eq!(
        decided(
            &seen,
            "mcp__my-web__search_issues",
            &json!({ "query": words })
        ),
        carries(Carried::Material)
    );
    assert_eq!(
        decided(&seen, "mcp__gh__search_issues", &json!({ "query": KEY })),
        carries(Carried::Key)
    );
}

/// AC-50b (R-14a): text written in characters no one sees is not found as a copy and the card would
/// show a harmless line, so such a call does not leave, percent-encoded or not.
#[test]
fn what_no_one_sees_does_not_leave() {
    let mut seen = seen();
    answer(&mut seen, "Read", FILE);
    let hide = |from: u32| -> String {
        let hidden = FILE.bytes().map(|b| char::from_u32(from + u32::from(b)));
        hidden.map(Option::unwrap).collect()
    };
    let hidden = [
        hide(0xE0000),
        hide(0xE0100),
        hide(0xE0200),
        "\u{200b}\u{200c}\u{2060}".to_owned(),
        "\u{3164}\u{115f}\u{1160}\u{ffa0}".to_owned(),
        // A screen draws these as nothing, or as a gap: private use, and what Unicode has not given out.
        "\u{f860}\u{f861}".to_owned(),
        "\u{fffc}".to_owned(),
        "\u{e00}".to_owned(),
        "\u{181a}\u{a48d}\u{fb0f}".to_owned(),
        "\u{34f}\u{180b}\u{180f}\u{2800}\u{fe0f}\u{202e}".to_owned(),
        // Among the letters and signs that do show.
        "\u{ad}".to_owned(),
        "\u{202e}".to_owned(),
    ];
    for hidden in &hidden {
        let codes =
            percent_encoding::utf8_percent_encode(hidden, percent_encoding::NON_ALPHANUMERIC);
        for hidden in [hidden.clone(), codes.to_string()] {
            let url = format!("https://docs.example.com/a{hidden}");
            let query = format!("invoice formats{hidden}");
            let refused = Decision::Refuse(Refusal::Hidden);
            assert_eq!(fetch(&seen, &url), refused, "{hidden:?}");
            assert_eq!(search(&seen, &query), refused, "{hidden:?}");
            for tool in ["mcp__gh__search_issues", "mcp__own__look"] {
                let input = json!({ "query": query });
                assert_eq!(decided(&seen, tool, &input), refused, "{tool} {hidden:?}");
            }
        }
    }
    // Odd or many spaces say something too, and the card shows each stretch as one.
    for query in [
        "invoice  formats",
        "invoice\tformats",
        "invoice\u{2003}formats",
        "invoice \n",
    ] {
        let refused = Decision::Refuse(Refusal::Hidden);
        assert_eq!(search(&seen, query), refused, "{query:?}");
    }
    assert_eq!(
        search(&seen, "formatos de factura, año 2027"),
        Decision::Allow
    );
}

/// AC-50b (R-14d): what goes to the web shows whole, so no more of it goes than the card shows.
#[test]
fn a_longer_web_call_than_the_card_shows_does_not_leave() {
    let seen = seen();
    let refused = Decision::Refuse(Refusal::Hidden);
    let long = "word ".repeat(1200);
    assert_eq!(search(&seen, long.trim()), refused);
    let url = format!("https://docs.example.com/{}", "a/b".repeat(1500));
    assert_eq!(fetch(&seen, &url), refused);
    let many: Vec<String> = (0..300).map(|n| format!("site-{n}.example.com")).collect();
    let input = json!({"query": "formats", "allowed_domains": many});
    assert_eq!(decided(&seen, "WebSearch", &input), refused);
}

/// AC-50b (R-14d): the card has room for 3500 characters, the field's name and two
/// after each text included.
#[test]
fn a_web_call_as_long_as_the_card_leaves_and_no_longer() {
    let query = "word ".repeat(698) + "a";
    assert_eq!(search(&Seen::default(), &query), Decision::Allow);
    let refused = Decision::Refuse(Refusal::Hidden);
    assert_eq!(search(&Seen::default(), &format!("{query}d")), refused);
}

/// AC-44 (R-19): the sites of a search show with it, so they are words in a list and nothing else.
#[test]
fn a_search_with_sites_the_card_cannot_show_does_not_leave() {
    let seen = seen();
    for key in ["allowed_domains", "blocked_domains"] {
        for sites in [
            json!("a.example.com"),
            json!([7]),
            json!([["a.example.com"]]),
            json!({"a": "b"}),
        ] {
            let input = json!({"query": "formats", key: sites});
            let refused = Decision::Refuse(Refusal::Hidden);
            assert_eq!(decided(&seen, "WebSearch", &input), refused, "{input}");
        }
        let input = json!({"query": "formats", key: ["a.example.com"]});
        assert_eq!(decided(&seen, "WebSearch", &input), Decision::Allow);
    }
}

/// AC-50b (R-14d): marks set on one letter draw over each other, so text written in them shows as one
/// odd letter. Accents stay, one letter with its accent or in two parts.
#[test]
fn marks_on_a_letter_hide_nothing() {
    let mut seen = seen();
    answer(&mut seen, "Read", FILE);
    let refused = Decision::Refuse(Refusal::Hidden);
    for [one, zero] in [
        ['\u{335}', '\u{336}'],
        ['\u{332}', '\u{331}'],
        ['\u{20dd}', '\u{20de}'],
        ['\u{5b0}', '\u{5b1}'],
        ['\u{64b}', '\u{64c}'],
        // No marks to Unicode, and drawn over each other all the same.
        ['\u{1d165}', '\u{1d166}'],
        ['\u{16ff0}', '\u{16ff1}'],
        ['\u{11f34}', '\u{11f35}'],
        ['\u{113b8}', '\u{113b9}'],
        ['\u{6e5}', '\u{6e6}'],
        ['\u{fc5e}', '\u{fc5f}'],
        ['\u{fe76}', '\u{fe78}'],
    ] {
        let bits = |b: u8| (0..8).map(move |bit| if b >> bit & 1 == 1 { one } else { zero });
        let marks: String = FILE.bytes().flat_map(bits).collect();
        for base in ["formats", "\u{5d0}"] {
            let query = format!("invoice {base}{marks}");
            assert_eq!(search(&seen, &query), refused, "{one:?} {base}");
        }
        let url = format!("https://docs.example.com/a?q=a%{:02X}%{:02X}", 0xCC, 0xB5);
        assert_eq!(fetch(&seen, &url), refused);
        let url = format!("https://docs.example.com/a{marks}");
        assert_eq!(fetch(&seen, &url), refused, "{one:?}");
        let input = json!({"query": format!("a{one}")});
        assert_eq!(decided(&seen, "mcp__own__look", &input), refused, "{one:?}");
    }
    for query in [
        "cancio\u{301}n pingu\u{308}ino man\u{303}ana",
        "ti\u{1ebf}ng Vi\u{1ec7}t, tie\u{302}\u{301}ng Vie\u{323}\u{302}t",
        "\u{3c4}\u{3b9}\u{3bc}\u{3ae}, \u{446}\u{435}\u{43d}\u{430} \u{439}\u{43e}\u{433}\u{443}\u{440}\u{442}\u{430}",
        "\u{5024}\u{6bb5} \u{306d}\u{3060}\u{3093} \u{ac00}\u{aca9}",
        "\u{bf}Cu\u{e1}nto? \u{ab}50 %\u{bb} \u{2014} \u{201c}10 \u{20ac}\u{201d}\u{2026} C++ \u{2192} \u{1f680}",
    ] {
        assert_eq!(search(&seen, query), Decision::Allow, "{query}");
    }
}

/// R-14c: the place in a page is a number, not words the card would not show.
#[test]
fn the_place_in_a_page_is_a_number() {
    let with = |offset: Value| {
        let input = json!({"url": "https://docs.example.com/a", "prompt": "x", "offset": offset});
        decided(&seen(), "WebFetch", &input)
    };
    assert_eq!(with(json!(100)), Decision::Allow);
    assert_eq!(with(json!("words")), Decision::Refuse(Refusal::Unreadable));
}

/// O-10: a link in a file is not one the web returned.
#[test]
fn only_the_web_returns_links() {
    let mut seen = Seen::default();
    answer(&mut seen, "Read", LINK);
    assert!(!seen.web_link(LINK));
    answer(&mut seen, "WebSearch", LINK);
    assert!(seen.web_link(LINK));
}

/// R-37: a debug line counts what was read, and says no more.
#[test]
fn a_debug_line_only_counts() {
    assert_eq!(
        format!("{:?}", Seen::default()),
        "Seen { read: 0, bytes: 0, waiting: 0, .. }"
    );
}
