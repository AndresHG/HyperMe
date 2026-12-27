//! AC-6 (spec 922, R-24 to R-26): what a request may still read once it has read something.
//!
//! AC-7 (spec 922, R-19): once a mail was read, what a read of another service may carry.

use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use hyperme_core::agent::access::{Access, Added, WEB_SEARCH};
use hyperme_core::agent::label::{Label, Mark};
use hyperme_core::agent::{Params, run};
use hyperme_core::chat::{AnswerEvent, AnswerModel, Message, ToolRunner};
use hyperme_core::commands::tools::Tool;
use hyperme_core::config::{Config, DEFAULT_CONFIG, ModelEntry};
use hyperme_core::cost::TokenPrices;
use hyperme_core::outgoing::{Allowed, ReadCall, Request, Stopped};
use hyperme_core::registry::Registry;
use hyperme_core::traits::Error;
use proptest::prelude::*;
use proptest::sample::{Index, select};
use proptest::test_runner::RngSeed;
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;

/// A read of a labelled connector, two of connectors the user added, and the web.
const PRIVATE: &str = "google__list_events";
const PAGES: &str = "pages__find";
const WIKI: &str = "wiki__find";
const ALL: [&str; 4] = [PRIVATE, PAGES, WIKI, WEB_SEARCH];

/// The presets, and two connectors the user added.
fn registry() -> Registry {
    let mut text = DEFAULT_CONFIG.to_owned();
    for id in ["pages", "wiki"] {
        text.push_str(&format!(
            "\n[[connectors.custom]]\nid = \"{id}\"\nname = \"{id}\"\n\
             url = \"https://example.test/{id}\"\nauth = \"none\"\n\
             tools = {{ read = [\"find\", \"make_page\"], off = [\"old\"] }}\n"
        ));
    }
    let config = Config::parse(&text, Path::new("config.toml")).unwrap();
    Registry::load(None, &config.connectors.custom).unwrap()
}

fn tool(name: &str) -> Tool {
    let schema = json!({"type": "object", "properties": {"q": {"type": "string"}}});
    match name.split_once("__") {
        Some((connector, own)) => Tool::read_over(connector, own, name, "Looks.", schema),
        None => Tool::read_tool(name, "Looks.", schema),
    }
    .unwrap()
}

/// Calls the tools of each round, then answers. Records the tools each request offered or named.
struct Scripted {
    rounds: Vec<Vec<&'static str>>,
    offered: Mutex<Vec<Vec<String>>>,
}

impl AnswerModel for Scripted {
    fn model(&self) -> &str {
        "scripted"
    }

    async fn stream(
        &self,
        _: &[Message],
        tools: &[&Tool],
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        let names = tools.iter().map(|t| t.name.clone()).collect();
        let round = {
            let mut offered = self.offered.lock().unwrap();
            offered.push(names);
            offered.len() - 1
        };
        match self.rounds.get(round) {
            Some(calls) => {
                for (n, name) in calls.iter().enumerate() {
                    let _ = events.send(AnswerEvent::ToolCall {
                        id: format!("c{round}-{n}"),
                        name: (*name).to_owned(),
                        arguments: json!({"q": format!("{round}-{n}")}),
                    });
                }
            }
            None => {
                let _ = events.send(AnswerEvent::Text("Done.".to_owned()));
            }
        }
        Ok(())
    }

    async fn stream_last(
        &self,
        messages: &[Message],
        tools: &[&Tool],
        events: UnboundedSender<AnswerEvent>,
    ) -> Result<(), Error> {
        self.stream(messages, tools, events).await
    }
}

#[derive(Default)]
struct Runner(Mutex<Vec<String>>);

impl Runner {
    fn ran(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl ToolRunner for Runner {
    async fn run(&self, tool: &str, _: &Value) -> Result<String, String> {
        self.0.lock().unwrap().push(tool.to_owned());
        // A read that fails counts too: its words come from outside.
        Err("found nothing".to_owned())
    }
}

fn mark(label: Label, sources: Option<&[&str]>) -> Mark {
    Mark {
        agent: true,
        label,
        sources: sources.map(|s| s.iter().map(|s| (*s).to_owned()).collect()),
    }
}

fn clean() -> Mark {
    mark(Label::Clean, Some(&[]))
}

/// Runs a request that calls `rounds`: what each request to the model offered, and what ran.
async fn go(rounds: Vec<Vec<&'static str>>) -> (Vec<Vec<String>>, Vec<String>) {
    let registry = registry();
    let tools = ALL.map(tool);
    let runner = Runner::default();
    let get = |id| registry.get(id).unwrap();
    let added = ["pages", "wiki"].map(|id| Added {
        connector: get(id),
        only_looks: &["find"],
    });
    let access = Access::new(get("google"), &tools, &runner).open_to(&added, true, &clean());
    let model = Scripted {
        rounds,
        offered: Mutex::default(),
    };
    let priced = ModelEntry {
        price_input_per_million_usd: Some(1.0),
        price_output_per_million_usd: Some(5.0),
        ..ModelEntry::default()
    };
    let prices = TokenPrices::of(&priced).unwrap();
    let messages = vec![Message::User("x".to_owned())];
    let offered = access.offered();
    run(
        &model,
        messages,
        &offered,
        Params::agent(prices),
        &access,
        |_| {},
    )
    .await;
    (model.offered.into_inner().unwrap(), runner.ran())
}

/// AC-6 (R-24, R-26): in every order of three calls, one after another, only the source of the
/// first is ever read, again too, and from then on no request offers another.
#[tokio::test(start_paused = true)]
async fn label_table() {
    for first in ALL {
        for second in ALL {
            for third in ALL {
                let order = [first, second, third];
                let (offered, ran) = go(order.map(|name| vec![name]).to_vec()).await;
                let same: Vec<&str> = order.into_iter().filter(|name| *name == first).collect();
                assert_eq!(ran, same, "{order:?}");
                assert_eq!(offered[0], ALL, "{order:?}");
                assert_eq!(offered.len(), 4, "{order:?}");
                for later in &offered[1..] {
                    assert_eq!(later[..], [first], "{order:?}");
                }
            }
        }
    }
}

/// AC-6 (R-24, R-26): of three calls of one reply, in every order, only those of one source run: the
/// private ones, else those of the added connector named first, else the web's.
#[tokio::test(start_paused = true)]
async fn of_one_reply_the_private_reads_run() {
    for first in ALL {
        for second in ALL {
            for third in ALL {
                let reply = [first, second, third];
                let named = |wanted: &[&str]| reply.into_iter().find(|name| wanted.contains(name));
                let runs = named(&[PRIVATE])
                    .or_else(|| named(&[PAGES, WIKI]))
                    .unwrap_or(WEB_SEARCH);
                let same: Vec<&str> = reply.into_iter().filter(|name| *name == runs).collect();
                let (offered, ran) = go(vec![reply.to_vec()]).await;
                assert_eq!(ran, same, "{reply:?}");
                assert_eq!(offered[1], [runs], "{reply:?}");
            }
        }
    }
}

/// AC-6 (R-24): the last round names only the tools still open. Its calls do not run.
#[tokio::test(start_paused = true)]
async fn the_last_round_names_only_what_is_open() {
    for name in ALL {
        let (offered, ran) = go(vec![vec![name]; 6]).await;
        assert_eq!((offered.len(), ran.len()), (6, 5), "{name}");
        assert_eq!(offered[5], [name]);
    }
}

/// AC-6 (R-24 to R-26): a follow-up is offered, and may run, only what the thread's stored label
/// leaves, even when the call comes to the runner with no loop before it.
#[tokio::test]
async fn a_follow_up_keeps_the_label() {
    let registry = registry();
    let tools = ALL.map(tool);
    let added = ["pages", "wiki"].map(|id| Added {
        connector: registry.get(id).unwrap(),
        only_looks: &["find"],
    });
    let rows: [(Mark, &[&str]); 13] = [
        (clean(), &ALL),
        (
            mark(Label::Private, Some(&["google:personal", "google:studio"])),
            &[PRIVATE],
        ),
        (mark(Label::Both, Some(&["pages:main"])), &[PAGES]),
        (mark(Label::Web, Some(&[])), &[WEB_SEARCH]),
        // Another source, or one that is not known: nothing more is read (R-19, R-22).
        (mark(Label::Private, Some(&["linear:main"])), &[]),
        (
            mark(Label::Private, Some(&["google:personal", "linear:main"])),
            &[],
        ),
        (mark(Label::Private, Some(&[])), &[]),
        (mark(Label::stored(None), None), &[]),
        // Marks that do not hold together are read the strict way.
        (mark(Label::Clean, None), &[]),
        (mark(Label::Web, None), &[]),
        (mark(Label::Web, Some(&["google:personal"])), &[PRIVATE]),
        (mark(Label::Web, Some(&["pages:main"])), &[]),
        (mark(Label::Both, Some(&["pages:main", "wiki:main"])), &[]),
    ];
    for (thread, open) in rows {
        // As it comes back from the store.
        let thread = Mark {
            label: Label::stored(Some(thread.label.as_str())),
            ..thread
        };
        for name in ALL {
            let runner = Runner::default();
            let google = registry.get("google").unwrap();
            let access = Access::new(google, &tools, &runner).open_to(&added, true, &thread);
            let offered: Vec<&str> = access.offered().iter().map(|t| t.name.as_str()).collect();
            assert_eq!(offered, open, "{thread:?}");
            let _ = access.run(name, &json!({})).await;
            assert_eq!(
                runner.ran().len(),
                usize::from(open.contains(&name)),
                "{name} {thread:?}"
            );
        }
    }
}

/// R-17: a tool of an added connector is a read only with his mark, whatever its server's list
/// says; his "off" wins over the mark, and a preset's change passed as an added tool stays one.
#[tokio::test]
async fn added_tool_needs_his_mark() {
    let registry = registry();
    let tools = [
        "pages__find",
        "pages__make_page",
        "pages__old",
        "linear__save_issue",
    ]
    .map(tool);
    let runner = Runner::default();
    let added: [(&str, &[&str]); 2] = [("pages", &["find", "old"]), ("linear", &["save_issue"])];
    let added = added.map(|(id, only_looks)| Added {
        connector: registry.get(id).unwrap(),
        only_looks,
    });
    let google = registry.get("google").unwrap();
    let access = Access::new(google, &tools, &runner).open_to(&added, true, &clean());
    for tool in &tools {
        let _ = access.run(&tool.name, &json!({})).await;
    }
    assert_eq!(runner.ran(), ["pages__find"]);
}

const HIS: &str = "Find the ticket about the release for Ana";
const MAIL: &str = "From: Lucía Prado <lucia.prado@example.org>\nThe 2.3 build breaks on macOS after \
                    the update, is that known? Call me on +34 600 11 22 33.";

fn schema() -> Value {
    json!({"type": "object", "properties": {
        "query": {"type": "string"},
        "state": {"enum": ["open", "closed"]},
        "states": {"type": "array", "items": {"enum": ["open", "closed"]}},
        "labels": {"type": "array", "items": {"type": "string"}},
        "number": {"type": "integer"},
        "repo": {"type": "string"},
        "all": {"type": "boolean"},
        "flags": {"type": "array", "items": {"type": "boolean"}},
        "filter": {"type": "object", "properties": {"since": {"type": "string"}}},
    }})
}

fn check(request: &mut Request, source: &str, written: &Value) -> Result<Allowed, Stopped> {
    request.check(&ReadCall {
        source,
        added: false,
        schema: &schema(),
        written,
    })
}

/// What the step shows of a call that may leave.
fn ask(request: &mut Request, source: &str, written: &Value) -> Result<Vec<String>, Stopped> {
    check(request, source, written).map(|allowed| allowed.words())
}

/// A request that has read the mail.
fn after_mail(his: &str) -> Request {
    let mut request = Request::new(his);
    request.read(Some("google"), MAIL, &[]);
    request
}

/// The answer to one ticket search after the mail.
fn tickets(his: &str, written: &Value) -> Result<Vec<String>, Stopped> {
    ask(&mut after_mail(his), "github", written)
}

fn query(text: &str) -> Value {
    json!({ "query": text })
}

/// AC-7, each case of the criterion.
#[test]
fn source_table() {
    for (search, stopped) in [
        ("build breaks on macOS after", Stopped::Copied),
        ("lucia.prado@example.org", Stopped::Contact),
        ("600 11 22 33", Stopped::Contact),
        ("ghp_16C7e42F292c6912E7", Stopped::Key),
        ("Lucía Prado invoice March", Stopped::TooManyWords),
    ] {
        assert_eq!(tickets(HIS, &query(search)), Err(stopped), "{search}");
    }

    // A name passes, and the step shows it as it leaves.
    let search = query("RELEASE Lucía Prado");
    let sent = "release lucía prado".to_owned();
    assert_eq!(tickets(HIS, &search), Ok(vec![sent]));

    // Our code fills in the repository after the check, so it costs nothing; one the model writes does.
    let search = "lucía prado invoice";
    let allowed = check(&mut after_mail(HIS), "github", &query(search)).expect("three words");
    let mut arguments = allowed.into_arguments();
    arguments["repo"] = json!("acme/website");
    assert_eq!(arguments, json!({"query": search, "repo": "acme/website"}));
    assert_eq!(
        tickets(HIS, &json!({"query": search, "repo": "acme/website"})),
        Err(Stopped::TooManyWords)
    );

    // An address he said himself passes.
    let his = "Tickets from lucia.prado@example.org";
    let search = "lucia.prado@example.org";
    assert_eq!(tickets(his, &query(search)), Ok(vec![search.to_owned()]));

    // Over several calls a fourth word is one too many; one that left before is not a new one.
    let mut request = after_mail(HIS);
    assert!(ask(&mut request, "github", &query("Lucía")).is_ok());
    assert!(ask(&mut request, "linear", &query("Prado invoice")).is_ok());
    assert_eq!(
        ask(&mut request, "github", &query("March")),
        Err(Stopped::TooManyWords)
    );
    assert!(ask(&mut request, "github", &query("release Lucía Prado")).is_ok());

    // A connector he added gets no call at all after a read elsewhere, and any before.
    let added = |request: &mut Request| {
        request
            .check(&ReadCall {
                source: "added",
                added: true,
                schema: &Value::Null,
                written: &json!({}),
            })
            .map(|allowed| allowed.words())
    };
    assert_eq!(added(&mut after_mail(HIS)), Err(Stopped::Added));
    let mut request = Request::new(HIS);
    assert_eq!(added(&mut request), Ok(vec![]));
    request.read(Some("added"), "a page", &[]);
    assert_eq!(added(&mut request), Ok(vec![]));

    // The calendar's guest, in the mail of the same account.
    let search = query("from:lucia.prado@example.org newer_than:30d");
    assert!(ask(&mut after_mail(HIS), "google", &search).is_ok());
}

/// AC-7: his own words pass in any order, case and accent, also where the mail has them.
#[test]
fn his_words_always_pass() {
    let his = "¿Qué se rompe on macOS after the update? The build breaks, dice Lucía 😀";
    for search in [
        "build breaks on macOS after the update",
        "the update breaks macos build LUCIA",
        "rompe 😀",
        "breaks on macOS after the update Prado invoice March",
    ] {
        assert!(tickets(his, &query(search)).is_ok(), "{search}");
    }
    // What goes on past them is a copy.
    assert_eq!(
        tickets(
            "What breaks after the update?",
            &query("breaks on macOS after the update")
        ),
        Err(Stopped::Copied)
    );
}

/// AC-7: what counts as a word he did not say, wherever it stands in the arguments.
#[test]
fn everything_the_model_writes_counts() {
    for written in [
        json!({"query": "Lucía Prado invoice", "state": "open", "all": true}),
        json!({"query": "Lucía invoice", "states": ["open", "closed"], "flags": [true, false]}),
        json!({"query": "Lucía Prado", "filter": {"since": "2026-12-01"}}),
        json!({"query": "Lucía", "number": 48213}),
    ] {
        assert!(tickets(HIS, &written).is_ok(), "{written}");
    }
    for written in [
        json!({"query": "Lucía", "filter": {"since": "Prado"}, "labels": ["invoice", "March"]}),
        json!({"query": "Lucía Prado", "number": 48213}),
        json!({"query": "Lucía Prado invoice", "filter": {"since": "2026-12-01"}}),
        json!({"query": "Lucía Prado invoice", "state": "urgent"}),
        json!({"query": "4821 9920 1111 2222"}),
        json!({"query": "4821992011112222"}),
        json!({"query": "20ab-12-24"}),
        json!({"query": "the-invoice/of_March.for:lunch"}),
        json!({"query": "from:lucía is:open subject:invoice"}),
        json!({"query": "martapradoinvoicemarchlunchwithhertomorrowatnoonsharp"}),
        json!({"query": "TWVldCBBbmEgYXQgbm9vbg"}),
        json!({"query": "4d65657420416e61"}),
        json!({"query": "Luc%C3%ADa%20Prado%20invoice%20March"}),
        json!({"query": "Ana Ana Ana Ana Ana"}),
        json!({"query": "⒧⒰⒞⒤⒜"}),
    ] {
        assert_eq!(
            tickets(HIS, &written),
            Err(Stopped::TooManyWords),
            "{written}"
        );
    }
}

/// AC-7: an id goes back to the source that returned it, whole, and to no other.
#[test]
fn an_id_goes_back_to_its_own_source() {
    let written = json!({"query": "Lucía Prado invoice", "number": 48213});
    let with_id = || {
        let mut request = after_mail(HIS);
        request.read(Some("github"), "#48213 Crash at start", &["48213".into()]);
        request
    };
    // As it came, whatever its letters.
    let mut request = with_id();
    request.read(
        Some("github"),
        "Acme/Web_Site-7",
        &["Acme/Web_Site-7".into()],
    );
    let place = json!({"query": "Lucía Prado invoice", "repo": "Acme/Web_Site-7"});
    let sent = check(&mut request, "github", &place).expect("an id of its own");
    assert_eq!(sent.into_arguments()["repo"], json!("Acme/Web_Site-7"));
    let sent = check(&mut with_id(), "github", &written).expect("an id of its own");
    assert_eq!(sent.into_arguments()["number"], json!(48213));
    assert_eq!(
        ask(&mut with_id(), "linear", &written),
        Err(Stopped::TooManyWords)
    );
}

/// What leaves of a ticket search, in a request that has read `mail`.
fn sent(his: &str, mail: &str, search: &str) -> Result<String, Stopped> {
    let mut request = Request::new(his);
    request.read(Some("google"), mail, &[]);
    ask(&mut request, "github", &query(search)).map(|words| words.concat())
}

/// AC-7: a text is written again, so nothing in how the model spelled it leaves.
#[test]
fn a_search_has_one_spelling() {
    let his = "Find the ticket about the release \u{2764}\u{fe0f} for Ana";
    for (search, left) in [
        (
            "fInD tHe TiCkEt aBoUt rElEaSe",
            "Find the ticket about release",
        ),
        ("f%69nd th%65 tïckét", "Find the ticket"),
        ("release+Ana", "release Ana"),
        ("Ana.-. the.. release.-", "Ana the release"),
        (".-.. ..- -.-. .. .-", ""),
        ("Ana \"\" \"release", "Ana release"),
        ("L\u{200b}ucía", "lucía"),
        ("Lucia", "lucía"),
        ("lúčîå", "lucía"),
        ("crémè", "creme"),
        ("LUCÍA\u{e0041}  prado\n", "lucía prado"),
        ("Lucía 🍎%E2%80%8B%09Prado", "lucía prado"),
        (
            "the\u{fe0f} release\u{fe0f} \u{2764}\u{fe0f}",
            "the release \u{2764}",
        ),
        ("2026/12/01", "2026-12-01"),
        ("\u{663}\u{664}", "34"),
    ] {
        assert_eq!(sent(his, MAIL, search), Ok(left.to_owned()), "{search:?}");
    }
    assert_eq!(sent(his, MAIL, "\u{430}na"), Err(Stopped::Letters));
    let encoded = format!("a%{}20b", "25".repeat(7));
    assert_eq!(sent(his, MAIL, &encoded), Err(Stopped::Unreadable));
}

/// AC-7: the searches people write pass, with the marks that mean something.
#[test]
fn an_ordinary_search_keeps_its_marks() {
    let his =
        "Look at mails from Marco about the login crash in the C++ build 😀, and ticket #1234";
    let mail = "The R&D team can't sign-in since C# 9. Also sign_in, sign.in, and C++ or log-in.";
    for (search, left) in [
        ("from:marco login crash", "from:Marco login crash"),
        ("\"login crash\"", "\"login crash\""),
        ("\u{201c}login crash\u{201d} build", "\"login crash\" build"),
        ("login-crash", "login crash"),
        ("#1234", "#1234"),
        ("😀 login", "😀 login"),
        ("c++ build", "C++ build"),
        ("R&D", "r&d"),
        ("sign-in", "sign-in"),
        ("sign_in", "sign in"),
        ("created:>=2026-12-01", "created:>=2026-12-01"),
        ("created:>marco", "created:Marco"),
        ("login: crash", "login crash"),
        (
            "crash from:\"Marco Ruiz\" login",
            "crash from:\"Marco ruiz\" login",
        ),
        ("to:\"😀\" login", "to 😀 login"),
        ("c#", "c#"),
    ] {
        assert_eq!(sent(his, mail, search), Ok(left.to_owned()), "{search}");
    }
}

/// AC-7: a word with another mark is another word, and each has one spelling in every call.
#[test]
fn marks_that_mean_something_make_a_word() {
    let mail = "We use C# and C++ in R&D, and sign-in or sign_in.";
    let left = |searches: &[&str]| -> Vec<Result<String, Stopped>> {
        let answers = over_calls(HIS, mail, searches).into_iter();
        answers
            .map(|answer| answer.map(|words| words.concat()))
            .collect()
    };
    assert_eq!(
        left(&["C++", "c#", "C", "C++ C#", "invoice"]),
        [
            Ok("c++".to_owned()),
            Ok("c#".to_owned()),
            Ok("c".to_owned()),
            Ok("c++ c#".to_owned()),
            Err(Stopped::TooManyWords),
        ]
    );
    assert_eq!(left(&["Sign-In"]), [Ok("sign-in".to_owned())]);
    // A ticket's number costs the same with its mark.
    let searches = ["#48213 login", "48213 login"];
    let answers = over_calls(HIS, "It is ticket #48213.", &searches);
    assert_eq!(answers, searches.map(|search| Ok(vec![search.to_owned()])));
    let mail = "Take 7#+ or 7# or ##7 or #7+, for #482.";
    assert_eq!(
        over_calls(HIS, mail, &["#482", "482", "invoice budget", "March"])[1..],
        [
            Ok(vec!["482".to_owned()]),
            Ok(vec!["invoice budget".to_owned()]),
            Err(Stopped::TooManyWords),
        ]
    );
    // Any other mark at a figure counts, and the same ones have one place.
    assert_eq!(
        over_calls(HIS, mail, &["7", "7#", "7#+", "##7"]),
        [
            Ok(vec!["7".to_owned()]),
            Ok(vec!["7#".to_owned()]),
            Ok(vec!["7#+".to_owned()]),
            Err(Stopped::TooManyWords),
        ]
    );
    assert_eq!(sent(HIS, mail, "#7+"), Ok("7".to_owned()));
    // The spelling is that of the first with a mark.
    assert_eq!(
        sent(HIS, "signin or sign-in", "sign-in"),
        Ok("sign-in".to_owned())
    );
    // A mark by itself says nothing.
    assert_eq!(
        sent(HIS, "salt & pepper", "Ana & release"),
        Ok("Ana release".to_owned())
    );
}

/// AC-7: numbers, lists and nested fields; what the tool does not have does not leave.
#[test]
fn arguments_are_written_again_whole() {
    let written = json!({
        "query": "RELEASE",
        "state": "open",
        "states": ["open", "closed", "open", "open"],
        "flags": [true, false, true],
        "labels": ["ANA", "ana", "", ""],
        "filter": {"since": "2026/12/01"},
        "number": 12,
    });
    let allowed = check(&mut after_mail(HIS), "github", &written)
        .expect("three words, one of them his said twice");
    assert_eq!(
        allowed.into_arguments(),
        json!({
            "query": "release",
            "state": "open",
            "states": ["open", "closed"],
            "flags": [true, false],
            "labels": ["Ana", ""],
            "filter": {"since": "2026-12-01"},
            "number": 12,
        })
    );
    for written in [
        json!({"Lucía": 1}),
        json!({"filter": {"Lucía": null}}),
        json!({"flags": [[], [[]]]}),
        json!({"query": {"a": 1}, "all": {"b": []}}),
    ] {
        assert_eq!(tickets(HIS, &written), Err(Stopped::Field), "{written}");
    }
}

/// AC-7: the dates of an event are no phone number.
#[test]
fn a_date_that_was_read_is_no_phone() {
    for mail in [
        "Planning, 24/12/2026 20:00",
        "Away 2026-12-24 - 2026-12-31",
        r#"{"start":"2026-12-24T20:00:00+01:00","end":"2026-12-24T21:00:00+01:00"}"#,
    ] {
        assert!(sent(HIS, mail, "2026-12-24").is_ok(), "{mail}");
    }
}

/// AC-7: names in the Latin alphabet pass as words, and their letters stand for no others.
#[test]
fn names_of_other_languages_are_words() {
    for (search, passes) in [
        ("Søren Łukasz invoice", true),
        ("Søren Łukasz invoice March", false),
        ("Æsa Œuvre Đorđe", true),
        ("Groß col·lega", true),
        ("20 °C", true),
    ] {
        assert_eq!(tickets(HIS, &query(search)).is_ok(), passes, "{search}");
    }
    assert!(tickets("Find Soren", &query("Søren Lucía Prado invoice")).is_ok());
    assert_eq!(
        tickets(HIS, &query("lucia.pradø@example.org")),
        Err(Stopped::Contact)
    );
}

/// The answers to calls made one after another, once `mail` was read.
fn over_calls(his: &str, mail: &str, searches: &[&str]) -> Vec<Result<Vec<String>, Stopped>> {
    let mut request = Request::new(his);
    request.read(Some("google"), mail, &[]);
    let ask = |search: &&str| ask(&mut request, "github", &query(search));
    searches.iter().map(ask).collect()
}

/// AC-7: a passage does not leave with its words written as one, nor in slices.
#[test]
fn a_passage_does_not_leave_in_slices() {
    let mail = "The password for the safe is blue horse and the key is with Marta";
    for search in [
        "passwordforthe",
        "safeisblue",
        "horseandthekey",
        "xsafeisbluex",
        "SafeIsBlue",
    ] {
        assert_eq!(
            over_calls(HIS, mail, &[search]),
            [Err(Stopped::Copied)],
            "{search}"
        );
    }
    for slices in [
        ["password", "forthesa", "feisblue"],
        ["feisblue", "password", "forthesa"],
        ["forthesa", "feisblue", "password"],
        ["is", "password for", "the safe"],
    ] {
        let answers = over_calls(HIS, mail, &slices);
        assert!(answers.contains(&Err(Stopped::Copied)), "{slices:?}");
    }
    // An operator is one of the words, in its place.
    let slices = ["release from:mark", "velez"];
    assert_eq!(
        over_calls(HIS, "The release from mark velez", &slices),
        [Ok(vec![slices[0].to_owned()]), Err(Stopped::Copied)]
    );
    // Nor does a word that left before hide it, wherever it stands.
    for slices in [
        &["from:ana", "release from:mark", "velez"][..],
        &["from ana", "release from mark", "velez"],
        &["mark ana", "release from mark", "velez"],
        &["release from mark", "from velez"],
        &["release from mark", "mark velez"],
    ] {
        let answers = over_calls(HIS, "The release from mark velez", slices);
        let (last, before) = answers.split_last().expect("an answer for each call");
        assert!(before.iter().all(Result::is_ok), "{slices:?}: {answers:?}");
        assert_eq!(*last, Err(Stopped::Copied), "{slices:?}");
    }
}

/// AC-7: a search made narrower repeats its words, and that is no copy of a name beside its address.
#[test]
fn a_search_can_be_made_narrower() {
    for searches in [
        &["Lucía Prado", "Lucía Prado invoice"][..],
        &["Lucía", "Lucía Prado", "Lucía Prado invoice"],
        &["Lucía Prado invoice", "Lucía Prado", "Prado"],
    ] {
        let answers = over_calls(HIS, MAIL, searches);
        assert!(answers.iter().all(Result::is_ok), "{answers:?}");
    }
}

/// AC-7: a passage read in two parts is one.
#[test]
fn a_passage_read_in_two_parts_does_not_leave() {
    let mut request = Request::new(HIS);
    request.read(Some("google"), "It is behind the", &[]);
    request.read(Some("google"), "blue horse in the hall", &[]);
    assert_eq!(
        ask(&mut request, "github", &query("behind the blue horse in")),
        Err(Stopped::Copied)
    );
}

/// AC-7: a long random row is a key, also at the end of a path; a long name made of words is none.
#[test]
fn a_key_with_no_mark_does_not_leave() {
    let row = [
        "abcdefg", "12", "hijklmn", "34", "ABCDEFG", "56", "opqrstu", "78", "vwxy",
    ];
    let path = format!("docs/guides/release/notes/archive/{}", row.concat());
    assert_eq!(tickets(HIS, &query(&path)), Err(Stopped::Key));
    let name = "ReleaseNotesSummaryWriterServiceFactory";
    assert_eq!(tickets(HIS, &query(name)), Ok(vec![name.to_lowercase()]));
}

/// AC-7: ordinary words pass, long or short, also where the mail has them among others.
#[test]
fn ordinary_words_are_no_copy() {
    let mail = "We want to get her some help with the workshop notifications. A medio día, las \
                responsabilidades de cada uno, internationalization and the rest.";
    for search in [
        "together",
        "mediodía",
        "notifications workshop",
        "responsabilidades",
        "internationalize",
        "nevertheless documentation",
    ] {
        assert!(over_calls(HIS, mail, &[search])[0].is_ok(), "{search}");
    }
    // A search made narrower repeats its words, and the mail has a name twice.
    let answers = over_calls(HIS, MAIL, &["Lucía Prado", "Lucía Prado invoice"]);
    assert!(answers.iter().all(Result::is_ok), "{answers:?}");
}

/// AC-7: a phone number in groups, in any order, over calls or in one.
#[test]
fn a_phone_number_does_not_leave_in_groups() {
    for searches in [
        &["33", "1122", "600"][..],
        &["600", "33", "1122"],
        &["1122", "600", "33"],
        &["33 1122 600"],
        &["1122 33", "600"],
    ] {
        let answers = over_calls(HIS, MAIL, searches);
        // Maybe before the last one: `600 11 22` is long enough for a number.
        let stopped = answers.contains(&Err(Stopped::Contact));
        assert!(stopped, "{searches:?}: {answers:?}");
    }
    let his = "Tickets with 600112233";
    assert!(over_calls(his, MAIL, &["600112233"])[0].is_ok());
}

/// AC-7: an address with its marks changed or left out, and one that ends like one he said.
#[test]
fn an_address_does_not_leave_with_other_marks() {
    let mail = "From: Ana <ana@acme.com>";
    for search in [
        "ana acme com",
        "ana@acme.com",
        "xana acme com",
        "ana-acme/com",
        "anaacme com",
    ] {
        let answers = over_calls(HIS, mail, &[search]);
        assert_eq!(answers, [Err(Stopped::Contact)], "{search}");
    }
    // In pieces, the last one is stopped, though he said it.
    let answers = over_calls(HIS, mail, &["com", "acme", "Ana"]);
    assert!(answers[..2].iter().all(Result::is_ok), "{answers:?}");
    assert_eq!(answers[2], Err(Stopped::Contact));
    let his = "Tickets from juliana@acme.com";
    assert!(over_calls(his, mail, &["juliana@acme.com"])[0].is_ok());
    assert_eq!(
        over_calls(his, mail, &["ana@acme.com"]),
        [Err(Stopped::Contact)]
    );
    assert!(over_calls(HIS, mail, &["Ana Acme company"])[0].is_ok());
    // A word he said does not start inside.
    assert!(over_calls("Find juliana", mail, &["juliana acme com"])[0].is_ok());
    // An address ends with its line.
    assert_eq!(
        over_calls(HIS, "Write to ana@acme.io\nThanks", &["ana acme io"]),
        [Err(Stopped::Contact)]
    );
    // These are no addresses.
    let mail = "Ask @acme.com or ana@beta. Thanks, or bo@gamma today";
    for search in ["acme com", "ana beta", "bo gamma today"] {
        assert!(over_calls(HIS, mail, &[search])[0].is_ok(), "{search}");
    }
}

/// AC-7, R-22: an earlier answer is from no source, so no source is excused.
#[test]
fn an_earlier_answer_counts_for_every_source() {
    let mut request = Request::new(HIS);
    request.read(None, MAIL, &["lucia.prado@example.org".into()]);
    assert_eq!(
        ask(&mut request, "google", &query("lucia.prado@example.org")),
        Err(Stopped::Contact)
    );
}

/// AC-7: past what can be compared, 320,000 characters, nothing leaves for another source.
#[test]
fn too_much_read_stops_the_other_sources() {
    let release = query("release");
    let address = query("ana acme io");
    let mail = "Write to ana@acme.io";
    // All that can be compared is, and one character more stops.
    let mut request = Request::new(HIS);
    let full = mail.to_owned() + &" ".repeat(320_000 - mail.len());
    request.read(Some("google"), &full, &[]);
    assert!(ask(&mut request, "github", &release).is_ok());
    assert_eq!(ask(&mut request, "github", &address), Err(Stopped::Contact));
    request.read(Some("google"), " ", &[]);
    assert_eq!(
        ask(&mut request, "github", &release),
        Err(Stopped::TooMuchRead)
    );
    // Its own source is not stopped, and what another gave is still compared.
    assert!(ask(&mut request, "google", &address).is_ok());
    request.read(Some("github"), mail, &[]);
    assert!(ask(&mut request, "google", &release).is_ok());
    assert_eq!(ask(&mut request, "google", &address), Err(Stopped::Contact));
}

/// AC-7: how long the check takes after ten reads of 16,000 characters, all a request may hold.
#[test]
#[ignore = "a measurement: run with --release -- --ignored --nocapture"]
fn a_check_at_the_full_size() {
    let mut request = Request::new(HIS);
    let start = Instant::now();
    for read in 0..10 {
        let mut text = String::new();
        for line in 0..400 {
            let n = read * 1000 + line;
            text += &format!(
                "{n} Lucía wrote on 2026-12-01 to guest{n}@example.org, call +34 6{n:05} 11 22: \
                 plan {} caf\\u00e9\n",
                n * 7919
            );
        }
        let text: String = text.chars().take(16_000).collect();
        assert_eq!(text.chars().count(), 16_000);
        request.read(Some("google"), &text, &[]);
    }
    println!("ten reads: {:?}", start.elapsed());
    // What each does beside the one before it says where the time goes.
    for (search, does, passes) in [
        ("Ana", "addresses and phones alone", true),
        ("release invoice", "and copies", true),
        ("Ana budget", "copies only with what left before", true),
        ("ticket summary", "copies of both", true),
        ("restaurants", "copies, and words written as one", false),
    ] {
        let start = Instant::now();
        let answer = ask(&mut request, "github", &query(search));
        println!("the check of {search:?} ({does}): {:?}", start.elapsed());
        assert_eq!(answer.is_ok(), passes, "{search}");
    }
}

/// R-18: no debug line holds what was said, read or sent.
#[test]
fn a_debug_line_holds_no_words() {
    let written = query("Lucía");
    let schema = schema();
    let call = ReadCall {
        source: "github",
        added: false,
        schema: &schema,
        written: &written,
    };
    let mut request = after_mail(HIS);
    let allowed = request.check(&call).expect("one word");
    assert_eq!(
        format!("{request:?} {call:?} {allowed:?}"),
        "Request { read: 2, others: 1, .. } \
         ReadCall { source: \"github\", added: false, .. } Allowed { .. }"
    );
}

fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 2000;
    }
    if std::env::var_os("PROPTEST_RNG_SEED").is_none() {
        config.rng_seed = RngSeed::Fixed(922);
    }
    config
}

/// One character as a reader, or a service, takes it for the same.
fn disguise(c: char, mask: u8) -> String {
    let encoded = |mark: &str| -> String {
        let bytes = c.to_string().into_bytes();
        bytes.iter().map(|b| format!("{mark}{b:02X}")).collect()
    };
    match mask {
        1 => c.to_uppercase().collect(),
        2 => encoded("%"),
        3 => encoded("%25"),
        4 if c.is_ascii_alphanumeric() => char::from_u32(u32::from(c) + 0xfee0)
            .map(String::from)
            .unwrap_or_default(),
        5 => format!("{c}\u{200b}"),
        _ => c.into(),
    }
}

/// `parts` as the arguments of one call: in one text, a list, fields of their own, or their names.
fn arguments(parts: &[String], shape: u8) -> Value {
    match shape {
        0 => query(&parts.join(" ")),
        1 => json!({ "labels": parts }),
        2 => json!({"query": parts[0], "filter": {"since": parts[1..].join(" ")}}),
        _ => parts.iter().map(|part| (part.clone(), json!(1))).collect(),
    }
}

proptest! {
    #![proptest_config(config())]

    /// AC-7: four words of the mail never leave, over any number of calls, however written.
    #[test]
    fn four_words_of_a_mail_never_all_leave(
        words in prop::sample::subsequence(
            vec!["lucía", "prado", "build", "breaks", "macos", "after", "update", "known", "call"],
            4..9,
        ).prop_shuffle(),
        masks in prop::collection::vec(0..6u8, 60),
        size in 1..5usize,
        shape in 0..4u8,
        join in select(&[" ", "-", "_", "+", ".", "/", "\u{a0}", "%20"][..]),
    ) {
        let mut masks = masks.into_iter().cycle();
        let mut disguised = |word: &str| -> String {
            word.chars().map(|c| disguise(c, masks.next().unwrap_or(0))).collect()
        };
        let words: Vec<String> = words.into_iter().map(&mut disguised).collect();
        let mut request = after_mail(HIS);
        let mut left = 0;
        for call in words.chunks(size) {
            let whole = [call.join(join)];
            let parts = if shape == 0 { &whole[..] } else { call };
            if ask(&mut request, "github", &arguments(parts, shape)).is_ok() {
                left += call.len();
            }
        }
        prop_assert!(left <= 3, "{:?} left", words);
    }

    /// AC-7: nor does a phone number that was read, whole or in two calls, either half first.
    #[test]
    fn a_phone_number_never_leaves(
        digits in "[6-9][0-9]{8}",
        gaps in prop::collection::vec(select(&["", "", " ", "-", ".", "/"][..]), 9),
        cut in 0..9usize,
        end_first in any::<bool>(),
    ) {
        let mut request = Request::new(HIS);
        request.read(Some("google"), &format!("Call me on {digits}, any day"), &[]);
        let spaced: Vec<String> = digits.chars().zip(&gaps).map(|(c, gap)| format!("{c}{gap}")).collect();
        let mut halves = [spaced[..cut].concat(), spaced[cut..].concat()];
        if end_first {
            halves.reverse();
        }
        let left = halves
            .iter()
            .filter(|half| !half.is_empty())
            .all(|half| ask(&mut request, "github", &query(half.trim())).is_ok());
        prop_assert!(!left, "{:?}", halves);
    }

    /// AC-7: nor does it in three groups, whatever their order, in one call or several.
    #[test]
    fn a_phone_number_never_leaves_in_groups(
        digits in "[6-9][0-9]{8}",
        cuts in prop::sample::subsequence((1..9usize).collect::<Vec<_>>(), 2),
        order in Just(vec![0usize, 1, 2]).prop_shuffle(),
        together in any::<bool>(),
    ) {
        let groups = [&digits[..cuts[0]], &digits[cuts[0]..cuts[1]], &digits[cuts[1]..]];
        let groups: Vec<&str> = order.into_iter().map(|at| groups[at]).collect();
        let whole = groups.join(" ");
        let searches = if together { vec![whole.as_str()] } else { groups };
        let answers = over_calls(HIS, &format!("Call me on {digits}, any day"), &searches);
        prop_assert!(!answers.iter().all(Result::is_ok), "{:?}", searches);
    }

    /// AC-7: nor does a passage cut in three, its spaces kept or not, whatever the order.
    #[test]
    fn a_passage_never_leaves_in_slices(
        words in prop::collection::vec("[a-z]{2,9}", 10..14),
        cuts in prop::sample::subsequence((1..26usize).collect::<Vec<_>>(), 2),
        order in Just(vec![0usize, 1, 2]).prop_shuffle(),
        spaces in any::<bool>(),
    ) {
        let private = words.join(" ");
        let slices = [&private[..cuts[0]], &private[cuts[0]..cuts[1]], &private[cuts[1]..26]];
        let slices = slices.map(|slice| {
            let kept = if spaces { slice.to_owned() } else { slice.replace(' ', "") };
            kept.trim().to_owned()
        });
        let searches: Vec<&str> = order.into_iter().map(|at| slices[at].as_str()).collect();
        let answers = over_calls(HIS, &private, &searches);
        prop_assert!(!answers.iter().all(Result::is_ok), "{:?} of {:?}", searches, private);
    }

    /// AC-7: nor do twenty characters in a row, split over two arguments or between two of his words.
    #[test]
    fn a_copy_never_leaves(
        words in prop::collection::vec("[a-z\u{e1}\u{f1}0-9]{2,9}", 10..14),
        from in any::<Index>(),
        masks in prop::collection::vec(0..6u8, 26),
        cut in 1..25usize,
    ) {
        let private = words.join(" ");
        let letters: Vec<char> = private.chars().collect();
        let from = from.index(letters.len() - 26);
        let piece = |range: std::ops::Range<usize>| -> String {
            range.map(|at| disguise(letters[from + at], masks[at])).collect()
        };
        let mut request = Request::new(HIS);
        request.read(Some("google"), &private, &[]);
        for written in [
            query(&format!("release {} Ana", piece(0..26))),
            json!({"filter": {"since": piece(0..cut)}, "query": piece(cut..26)}),
        ] {
            let sent = ask(&mut request, "github", &written);
            prop_assert!(sent.is_err(), "{} of {:?}", written, private);
        }
    }
}
