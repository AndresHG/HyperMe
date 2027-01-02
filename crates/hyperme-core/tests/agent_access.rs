//! AC-6 (spec 922, R-24 to R-26): what a request may still read once it has read something.
//!
//! AC-7 (spec 922, R-19): once a mail was read, what a read of another service may carry.

#[path = "common/sources.rs"]
mod sources;

use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use futures_util::future::BoxFuture;
use hyperme_core::agent::access::{
    Access, Added, Cleared, Piece, Source, Stored, Unsent, WEB_SEARCH,
};
use hyperme_core::agent::label::{Label, Mark};
use hyperme_core::agent::{Params, run};
use hyperme_core::chat::{AnswerEvent, AnswerModel, Message, ToolRunner};
use hyperme_core::commands::tools::Tool;
use hyperme_core::config::{Config, DEFAULT_CONFIG, ModelEntry};
use hyperme_core::cost::TokenPrices;
use hyperme_core::outgoing::{Allowed, Left, ReadCall, Request, Stopped};
use hyperme_core::registry::Registry;
use hyperme_core::traits::Error;
use proptest::prelude::*;
use proptest::sample::{Index, select};
use proptest::test_runner::RngSeed;
use serde_json::{Value, json};
use sources::{Chat, Reads, access_over};
use tokio::sync::mpsc::UnboundedSender;

/// The shape of a GitHub token, invented. In two pieces, so that the secret scan finds none.
const MADE_UP: &str = concat!("ghp", "_16C7e42F292c6912E7");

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

/// A source for each of `tools`. Each read fails: one that does counts too.
fn sources<'a>(tools: &'a [Tool], ran: &'a Mutex<Vec<String>>) -> Vec<Reads<'a>> {
    let reads = |tool| Reads {
        tool,
        ran,
        text: Err("found nothing"),
    };
    tools.iter().map(reads).collect()
}

fn listed<'a>(sources: &'a [Reads<'a>]) -> Vec<&'a dyn Source> {
    sources.iter().map(|source| source as &dyn Source).collect()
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
    let (tools, ran, chat) = (ALL.map(tool), Mutex::default(), Chat::default());
    let sources = sources(&tools, &ran);
    let sources = listed(&sources);
    let get = |id| registry.get(id).unwrap();
    let added = ["pages", "wiki"].map(|id| Added {
        connector: get(id),
        only_looks: &["find"],
    });
    let access = access_over(get("google"), &sources, &chat, "x", Vec::new()).open_to(&added, true);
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
    let ran = ran.lock().unwrap().clone();
    (model.offered.into_inner().unwrap(), ran)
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
            let ran = Mutex::default();
            let chat = Chat {
                label: thread.label,
                sources: thread.sources.clone(),
                ..Chat::default()
            };
            let sources = sources(&tools, &ran);
            let sources = listed(&sources);
            let google = registry.get("google").unwrap();
            let access =
                access_over(google, &sources, &chat, "x", Vec::new()).open_to(&added, true);
            let offered: Vec<&str> = access.offered().iter().map(|t| t.name.as_str()).collect();
            assert_eq!(offered, open, "{thread:?}");
            let _ = access.run(name, &json!({})).await;
            assert_eq!(
                ran.lock().unwrap().len(),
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
    let (ran, chat) = (Mutex::default(), Chat::default());
    let sources = sources(&tools, &ran);
    let sources = listed(&sources);
    let added: [(&str, &[&str]); 2] = [("pages", &["find", "old"]), ("linear", &["save_issue"])];
    let added = added.map(|(id, only_looks)| Added {
        connector: registry.get(id).unwrap(),
        only_looks,
    });
    let google = registry.get("google").unwrap();
    let access = access_over(google, &sources, &chat, "x", Vec::new()).open_to(&added, true);
    for tool in &tools {
        let _ = access.run(&tool.name, &json!({})).await;
    }
    assert_eq!(*ran.lock().unwrap(), ["pages__find"]);
}

/// AC-17a (R-24): the to-dos are private and stay on the Mac: after them neither the web nor a connector
/// the user added is read, nor are they after one of those.
#[tokio::test]
async fn todos_and_what_leaves_the_mac_never_go_together() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let tools = ["read_todos", PRIVATE, PAGES, WEB_SEARCH].map(tool);
    let added = [Added {
        connector: registry.get("pages").unwrap(),
        only_looks: &["find"],
    }];
    for (first, then) in [
        ("read_todos", vec!["read_todos", PRIVATE]),
        (PAGES, vec![PAGES]),
        (WEB_SEARCH, vec![WEB_SEARCH]),
    ] {
        let (ran, chat) = (Mutex::default(), Chat::default());
        let each: Vec<Reads<'_>> = tools
            .iter()
            .map(|tool| Reads {
                tool,
                ran: &ran,
                text: Ok("Something.".to_owned()),
            })
            .collect();
        let sources: Vec<&dyn Source> = each.iter().map(|source| source as &dyn Source).collect();
        let access = access_over(google, &sources, &chat, "x", Vec::new()).open_to(&added, true);
        // In one reply, what is private goes first.
        access.together(&[first]);
        assert!(access.run(first, &json!({})).await.is_ok());
        let offered: Vec<&str> = access.offered().iter().map(|t| t.name.as_str()).collect();
        assert_eq!(offered, then);
        for name in ["read_todos", PAGES, WEB_SEARCH] {
            let ran = access.run(name, &json!({})).await.is_ok();
            assert_eq!(ran, then.contains(&name), "{name} after {first}");
        }
    }
}

/// One tool over several accounts, each with the text its reads give; `None`: it takes too long.
struct Accounts {
    tool: Tool,
    texts: Vec<(&'static str, Option<&'static str>)>,
    asked: Mutex<Vec<(String, String)>>,
    /// The `Debug` of each place it was given.
    debugged: Mutex<Vec<String>>,
}

impl Accounts {
    fn new(texts: &[(&'static str, Option<&'static str>)]) -> Self {
        Accounts {
            tool: tool(PRIVATE),
            texts: texts.to_vec(),
            asked: Mutex::default(),
            debugged: Mutex::default(),
        }
    }

    /// What each account was asked since the last time, `<name>: <words>`.
    fn asked(&self) -> Vec<String> {
        let asked = std::mem::take(&mut *self.asked.lock().unwrap());
        let line = |(account, words): (String, String)| format!("{account}: {words}");
        asked.into_iter().map(line).collect()
    }
}

impl Source for Accounts {
    fn tool(&self) -> &Tool {
        &self.tool
    }

    fn goes_to(&self, _: &Value) -> Result<Vec<String>, &'static str> {
        let ids = self.texts.iter().map(|(name, _)| format!("google:{name}"));
        Ok(ids.collect())
    }

    fn read(&self, places: Vec<Cleared>) -> BoxFuture<'_, Result<Vec<Piece>, &'static str>> {
        let mut pieces = Vec::new();
        for place in &places {
            self.debugged.lock().unwrap().push(format!("{place:?}"));
            let name = place.source().strip_prefix("google:").unwrap();
            let words = place.arguments()["q"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            self.asked.lock().unwrap().push((name.to_owned(), words));
            let (_, text) = self.texts.iter().find(|(known, _)| *known == name).unwrap();
            pieces.push(match text {
                Some(text) => Piece::Read {
                    source: place.source().to_owned(),
                    text: (*text).to_owned(),
                    ids: Vec::new(),
                },
                None => Piece::Ours("One took too long.\n"),
            });
        }
        Box::pin(std::future::ready(Ok(pieces)))
    }
}

const PERSONAL: (&str, Option<&str>) = (
    "personal",
    Some("Dinner with Lucía Prado: the invoice of March\n"),
);
const WORK: (&str, Option<&str>) = ("work", Some("Budget with Marta Soler\n"));
const LAST: &str = "When did I last see Ana?";
const FOUR: &str = "Lucía Prado invoice March";

/// The model writes another reply, which searches for `words`.
async fn search(access: &Access<'_>, words: &str) -> Result<String, String> {
    access.together(&[PRIVATE]);
    access.run(PRIVATE, &json!({ "q": words })).await
}

/// The model reads with no words: what comes back counts as read from its next reply on.
async fn read_all(access: &Access<'_>) {
    access.together(&[PRIVATE]);
    assert!(access.run(PRIVATE, &json!({})).await.is_ok());
}

/// An answer of an earlier message, from nobody knows which account.
fn answer(text: &str) -> Vec<(Option<String>, String)> {
    vec![(None, text.to_owned())]
}

/// R-19: two accounts of one connector are two sources: what one held goes to the other only as far
/// as the three words, once for both and counted with the chat, and as the check wrote it.
#[tokio::test]
async fn two_accounts_are_two_sources() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let (accounts, chat) = (Accounts::new(&[PERSONAL, WORK]), Chat::default());
    let sources: [&dyn Source; 1] = [&accounts];
    let access = access_over(google, &sources, &chat, LAST, Vec::new());
    assert!(search(&access, "Ana").await.is_ok());
    assert_eq!(accounts.asked(), ["personal: Ana", "work: Ana"]);

    let why = search(&access, FOUR).await.unwrap_err();
    assert!(why.contains("all the words it may"), "{why}");
    assert!(why.contains("all in one message"), "{why}");
    assert!(accounts.asked().is_empty());
    let limit = Unsent {
        limit: true,
        ..Unsent::default()
    };
    assert_eq!(access.unsent(), limit);

    assert!(search(&access, "LUCIA Prado").await.is_ok());
    assert_eq!(
        accounts.asked(),
        ["personal: lucía prado", "work: lucía prado"]
    );
    let left = chat.left.lock().unwrap().clone().unwrap();
    assert_eq!(left, ["lucia", "prado"]);
}

/// R-19: a read for several accounts goes to each whose own check passes. HyperMe names the others;
/// the model hears only that there are some.
#[tokio::test]
async fn each_account_has_its_own_check() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let accounts = Accounts::new(&[PERSONAL, ("work", None)]);
    let chat = Chat::default();
    let sources: [&dyn Source; 1] = [&accounts];
    let access = access_over(google, &sources, &chat, LAST, Vec::new());
    search(&access, "Ana").await.unwrap();
    accounts.asked();

    // Only the first held something: its own words go back to it, whole and as written.
    let told = search(&access, FOUR).await.unwrap();
    assert_eq!(accounts.asked(), [format!("personal: {FOUR}")]);
    assert!(told.contains("Some of the user's accounts were not searched."));
    assert!(!told.contains("work"), "{told}");
    assert_eq!(access.unsent().left_out, ["work"]);
    assert_eq!(chat.left.lock().unwrap().as_deref(), Some(&[][..]));

    // Asked again with fewer words it is not left out, but one search of it was not made.
    search(&access, "Lucía").await.unwrap();
    assert_eq!(accounts.asked().len(), 2);
    let refused = Unsent {
        refused: true,
        ..Unsent::default()
    };
    assert_eq!(access.unsent(), refused);
}

/// R-19: a sentence of ours is no text of a source, so an account that took too long leaves nothing
/// behind that would keep the next search from going.
#[tokio::test]
async fn our_sentences_have_no_source() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let accounts = Accounts::new(&[("personal", None), ("work", None)]);
    let chat = Chat::default();
    let sources: [&dyn Source; 1] = [&accounts];
    let access = access_over(google, &sources, &chat, LAST, Vec::new());
    for words in ["Ana", FOUR] {
        assert!(search(&access, words).await.is_ok(), "{words}");
        assert_eq!(accounts.asked().len(), 2, "{words}");
    }
    assert_eq!(access.unsent(), Unsent::default());
}

/// AC-17a (R-19): only an account that returned text gave some. One that was asked and held nothing, or
/// failed, did not, and nor did one left out.
#[tokio::test]
async fn an_empty_or_failed_account_gave_nothing() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let accounts = Accounts::new(&[PERSONAL, ("work", None)]);
    let chat = Chat::default();
    let sources: [&dyn Source; 1] = [&accounts];
    let access = access_over(google, &sources, &chat, LAST, Vec::new());
    for words in ["Ana", FOUR] {
        assert!(search(&access, words).await.is_ok(), "{words}");
    }
    let asked = chat.read.lock().unwrap().clone();
    assert!(asked.contains(&"google:work".to_owned()), "it was asked");
    let gave = chat.gave.lock().unwrap().clone();
    assert_eq!(gave, Some(vec!["google:personal".to_owned()]));

    let ran = Mutex::default();
    let tool = tool(PRIVATE);
    let failed = Reads {
        tool: &tool,
        ran: &ran,
        text: Err("it failed"),
    };
    let chat = Chat::default();
    let sources: [&dyn Source; 1] = [&failed];
    let access = access_over(google, &sources, &chat, LAST, Vec::new());
    assert!(access.run(PRIVATE, &json!({})).await.is_err());
    assert_eq!(ran.lock().unwrap().len(), 1);
    assert_eq!(chat.gave.lock().unwrap().as_deref(), Some(&[][..]));
}

/// AC-17a (R-19): a text whose account cannot be stored is not given to the model.
#[tokio::test]
async fn what_could_not_be_noted_is_not_given() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    for (full_after, given) in [(false, true), (true, false)] {
        let accounts = Accounts::new(&[PERSONAL]);
        let chat = Chat {
            full_after,
            ..Chat::default()
        };
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, LAST, Vec::new());
        let told = search(&access, "Ana").await;
        assert_eq!(accounts.asked().len(), 1, "it was read");
        assert_eq!(told.is_ok(), given);
        let (Ok(told) | Err(told)) = told;
        assert_eq!(told.contains("Lucía"), given, "{told}");
    }
}

/// R-19: the reads of one reply were written before any of them ended, so none counts for another.
#[tokio::test]
async fn the_reads_of_one_reply_do_not_count_for_each_other() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let (accounts, chat) = (Accounts::new(&[PERSONAL, WORK]), Chat::default());
    let sources: [&dyn Source; 1] = [&accounts];
    let access = access_over(google, &sources, &chat, LAST, Vec::new());
    access.together(&[PRIVATE, PRIVATE]);
    for words in ["Ana", FOUR] {
        assert!(access.run(PRIVATE, &json!({ "q": words })).await.is_ok());
    }
    access.together(&[PRIVATE]);
    assert!(access.run(PRIVATE, &json!({ "q": FOUR })).await.is_err());
}

/// R-19, R-25: a chat that read one account goes on with another on too: what its answers held is
/// checked before it goes to either, and only words the user wrote do.
#[tokio::test]
async fn a_chat_goes_on_with_another_account() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let accounts = Accounts::new(&[PERSONAL, WORK]);
    let chat = Chat {
        label: Label::Private,
        sources: Some(vec!["google:personal".to_owned()]),
        ..Chat::default()
    };
    let sources: [&dyn Source; 1] = [&accounts];
    let earlier = answer("You met Lucía Prado about the invoice in March.");
    let access = access_over(google, &sources, &chat, "And before that?", earlier);
    assert!(search(&access, FOUR).await.is_err());
    assert!(accounts.asked().is_empty());
    assert!(search(&access, "Lucía Prado").await.is_err());
    assert!(accounts.asked().is_empty());
    assert_eq!(access.unsent().not_his, ["personal", "work"]);
    assert!(search(&access, "before").await.is_ok());
    assert_eq!(accounts.asked().len(), 2);
}

/// R-19: HyperMe names an account until a later read goes to it, and then says that one read was not made.
/// A read that goes to none of those named changes nothing of what it says.
#[tokio::test]
async fn an_account_is_named_until_a_read_goes_to_it() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let texts = [
        (
            "personal",
            Some("The spare key is safe under the blue stone.\n"),
        ),
        ("work", None),
    ];
    // Words of two messages, which together are a passage of the first account.
    let questions = ["What is under the blue stone?", "Is it safe?"];
    let passage = "safe under the blue stone";
    let work = || vec!["work".to_owned()];

    let (accounts, chat) = (Accounts::new(&texts), asked(&questions));
    let sources: [&dyn Source; 1] = [&accounts];
    let access = access_over(google, &sources, &chat, questions[1], answer("In March."));
    read_all(&access).await;
    assert!(search(&access, "Marta").await.is_err());
    assert_eq!(access.unsent().not_his, ["personal", "work"]);
    assert!(search(&access, passage).await.is_ok());
    let one_went = Unsent {
        not_his: work(),
        left_out: work(),
        refused: true,
        ..Unsent::default()
    };
    assert_eq!(access.unsent(), one_went);

    // The earlier answer is the first account's, so that one is searched for any words.
    let (accounts, chat) = (Accounts::new(&texts), asked(&questions));
    let sources: [&dyn Source; 1] = [&accounts];
    let from = Some("google:personal".to_owned());
    let earlier = vec![(from, "In March.".to_owned())];
    let access = access_over(google, &sources, &chat, questions[1], earlier);
    read_all(&access).await;
    for words in ["Marta", passage, passage] {
        assert!(search(&access, words).await.is_ok(), "{words}");
    }
    let none_named_went = Unsent {
        not_his: work(),
        left_out: work(),
        ..Unsent::default()
    };
    assert_eq!(access.unsent(), none_named_went);
}

/// R-19: the three words are the whole chat's. A follow-up, and an answer asked for again, start with
/// those that left. In an answer asked for again one of them is free, and another is one too many; in a
/// follow-up neither goes, since the user wrote none.
#[tokio::test]
async fn the_limit_holds_in_a_follow_up_and_in_regenerate() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
    let sent = words(&["lucia", "prado", "invoice"]);
    let chat = Chat {
        label: Label::Private,
        sources: Some(words(&["google:personal", "google:work"])),
        left: Mutex::new(Some(sent.clone())),
        ..Chat::default()
    };
    // Asked again, its old answer is not given to the model, but what it reads now is.
    for earlier in [answer("You met Lucía Prado in March."), Vec::new()] {
        let again = earlier.is_empty();
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, LAST, earlier);
        assert!(search(&access, "Ana").await.is_ok());
        assert!(search(&access, "March").await.is_err());
        assert_eq!(search(&access, "Lucía Prado").await.is_ok(), again);
        assert_eq!(access.unsent().limit, again);
        assert_eq!(access.unsent().not_his.is_empty(), again);
        assert_eq!(accounts.asked().len(), if again { 4 } else { 2 });
        assert_eq!(chat.left.lock().unwrap().as_ref(), Some(&sent));
    }
    // A number that cannot be told is a spent one.
    *chat.left.lock().unwrap() = None;
    let accounts = Accounts::new(&[PERSONAL, WORK]);
    let sources: [&dyn Source; 1] = [&accounts];
    let access = access_over(google, &sources, &chat, LAST, Vec::new());
    read_all(&access).await;
    assert!(search(&access, "March").await.is_err());
    assert!(access.unsent().limit);
    assert!(search(&access, "Ana").await.is_ok());
}

/// AC-17a (R-19): once another source was read, a chat makes ten searches with words in a place other than
/// the only one read, free words or not, and a read of both accounts is one. Then nothing with words goes,
/// in an answer asked for again or a follow-up neither, and HyperMe says to start a new chat. A read with
/// no words is not one, and a number that is not known is the ten.
#[tokio::test]
async fn a_chat_makes_ten_searches_in_another_place() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let chat = Chat::default();
    let earlier = || answer("You met Lucía Prado in March.");
    for (again, goes) in [(false, true), (true, false)] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, LAST, earlier());
        for n in 0..10 {
            assert_eq!(search(&access, "Ana").await.is_ok(), goes, "{n}");
            assert!(access.run(PRIVATE, &json!({})).await.is_ok(), "no words");
        }
        assert_eq!(*chat.searches.lock().unwrap(), Some(10), "again: {again}");
        assert_eq!(access.unsent().searches, !goes);
        accounts.asked();
        let why = search(&access, "Ana").await.unwrap_err();
        assert!(why.contains("a new chat"), "{why}");
        assert!(accounts.asked().is_empty());
        assert!(!access.unsent().limit && !access.unsent().refused);
    }

    let accounts = Accounts::new(&[PERSONAL, WORK]);
    let sources: [&dyn Source; 1] = [&accounts];
    let chat = Chat {
        searches: Mutex::new(None),
        ..Chat::default()
    };
    let access = access_over(google, &sources, &chat, LAST, earlier());
    assert!(search(&access, "Ana").await.is_err());
    assert!(access.unsent().searches);
}

/// AC-17a (R-19): searches in the only account read are not counted, and go on with the ten made. The
/// other account is left out, and HyperMe says both that and to start a new chat.
#[tokio::test]
async fn the_only_account_read_is_searched_without_end() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let chat = Chat::default();
    let earlier = || {
        let text = "You met Lucía Prado in March.".to_owned();
        vec![(Some("google:personal".to_owned()), text)]
    };
    let one = Accounts::new(&[PERSONAL]);
    let ones: [&dyn Source; 1] = [&one];
    let access = access_over(google, &ones, &chat, LAST, earlier());
    for _ in 0..12 {
        assert!(search(&access, "Lucía Prado").await.is_ok());
    }
    assert_eq!(*chat.searches.lock().unwrap(), Some(0));

    *chat.searches.lock().unwrap() = Some(10);
    let two = Accounts::new(&[PERSONAL, WORK]);
    let twos: [&dyn Source; 1] = [&two];
    let access = access_over(google, &twos, &chat, LAST, earlier());
    assert!(search(&access, "Ana").await.is_ok());
    assert_eq!(two.asked(), ["personal: Ana"]);
    let unsent = access.unsent();
    assert!(unsent.searches);
    assert_eq!(unsent.left_out, ["work"]);
}

/// R-19: another answer of the chat sent words after this one began: they are taken into account,
/// and the count is of both.
#[tokio::test]
async fn the_limit_holds_for_two_answers_at_once() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    for (meanwhile, goes) in [(vec!["marta"], true), (vec!["marta", "soler"], false)] {
        let (accounts, chat) = (Accounts::new(&[PERSONAL, WORK]), Chat::default());
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, LAST, Vec::new());
        read_all(&access).await;
        accounts.asked();
        let mut sent: Vec<String> = meanwhile.iter().map(|w| (*w).to_owned()).collect();
        *chat.left.lock().unwrap() = Some(sent.clone());
        assert_eq!(search(&access, "Lucía Prado").await.is_ok(), goes);
        assert_eq!(accounts.asked().is_empty(), !goes);
        if goes {
            sent.extend(["lucia".to_owned(), "prado".to_owned()]);
        }
        assert_eq!(chat.left.lock().unwrap().as_ref(), Some(&sent));
    }
}

/// R-19: the id of a deleted chat can be used again. When the chat's words are not those this answer
/// began with and some more, it is another chat, and nothing is sent or counted in it.
#[tokio::test]
async fn another_chat_under_the_same_id_is_not_counted() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    for now in [Some(Vec::new()), Some(vec!["soler".to_owned()]), None] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let chat = Chat {
            left: Mutex::new(Some(vec!["marta".to_owned()])),
            ..Chat::default()
        };
        let sources: [&dyn Source; 1] = [&accounts];
        let earlier = answer("You met Lucía Prado in March.");
        let access = access_over(google, &sources, &chat, LAST, earlier);
        *chat.left.lock().unwrap() = now.clone();
        let why = search(&access, "Lucía").await.unwrap_err();
        assert!(why.contains("could not be noted"), "{why}");
        assert!(accounts.asked().is_empty());
        assert_eq!(*chat.left.lock().unwrap(), now);
    }
}

/// A chat with these questions, the last one being answered.
fn asked(questions: &[&str]) -> Chat {
    Chat {
        questions: Mutex::new(questions.iter().map(|q| (*q).to_owned()).collect()),
        ..Chat::default()
    }
}

/// R-19: a name he wrote in an earlier message goes as he wrote it, however it was read since.
#[tokio::test]
async fn a_name_keeps_the_accent_of_an_earlier_question() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    for read in [
        "You met her in March.",
        "You met Lucia in March.",
        "You met Lucïa in March.",
    ] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let chat = asked(&["When did I meet Lucía?", LAST]);
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, LAST, answer(read));
        assert!(search(&access, "Lucia").await.is_ok());
        let sent = ["personal: Lucía", "work: Lucía"];
        assert_eq!(accounts.asked(), sent, "{read}");
        assert_eq!(chat.left.lock().unwrap().as_deref(), Some(&[][..]));
    }
}

/// R-19 (owner, 25 December 2026): the words of every message he wrote in the chat are his, one he
/// writes while the answer is on its way too. Those of an answer are not.
#[tokio::test]
async fn words_of_his_earlier_messages_cost_nothing() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let wrote = "Find the March invoice from Lucía Prado";
    let read = "Lucía Prado sent the invoice in March.";
    for (before, meanwhile, goes) in [
        (Some(wrote), None, true),
        (None, Some(wrote), true),
        (None, None, false),
    ] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let questions: Vec<&str> = before.into_iter().chain([LAST]).collect();
        let chat = asked(&questions);
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, LAST, answer(read));
        let later = meanwhile.map(str::to_owned);
        chat.questions.lock().unwrap().extend(later);
        assert_eq!(search(&access, FOUR).await.is_ok(), goes, "{questions:?}");
        assert_eq!(accounts.asked().is_empty(), !goes);
        assert_eq!(access.unsent().not_his.is_empty(), goes);
        assert_eq!(chat.left.lock().unwrap().as_deref(), Some(&[][..]));
    }
}

/// R-19: a word is his as often as he wrote it in one message. Messages do not add up: a long chat
/// would let a word be repeated at will.
#[tokio::test]
async fn a_word_is_his_as_often_as_in_one_message() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    for (questions, spent) in [
        (["Is it Marta or Marta Soler?", LAST], &[][..]),
        (["Is it Marta?", "Or another Marta?"], &["marta"]),
    ] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let chat = asked(&questions);
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, questions[1], answer("In March."));
        assert!(search(&access, "Marta Marta").await.is_ok());
        let left = chat.left.lock().unwrap().clone().unwrap();
        assert_eq!(left, spent, "{questions:?}");
    }
}

/// R-19: a passage that was read is no copy when one message of his holds all its words. Words gathered
/// from several do not excuse it, and nor does one message when it goes on past it.
#[tokio::test]
async fn a_passage_is_his_only_from_one_message() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let read = "The spare key is safe under the blue stone.";
    let passage = "safe under the blue stone";
    let whole = "Is it safe under the blue stone?";
    for (questions, words, goes) in [
        (
            ["What is under the blue stone?", "Is it safe?"],
            passage,
            false,
        ),
        ([whole, LAST], passage, true),
        (
            [whole, LAST],
            "spare key is safe under the blue stone",
            false,
        ),
    ] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let chat = asked(&questions);
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, questions[1], answer(read));
        let went = search(&access, words).await.is_ok();
        assert_eq!(went, goes, "{questions:?} {words}");
        assert_eq!(access.unsent().refused, !goes);
        assert_eq!(chat.left.lock().unwrap().as_deref(), Some(&[][..]));
    }
}

/// R-19: the free words of one search come from one message of his, the one that leaves the fewest to
/// pay. A word of any other costs, and with the three spent the search is refused.
#[tokio::test]
async fn the_free_words_of_a_search_are_of_one_message() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let read = "Lucía Prado and Marco say the spare key is safe under the blue stone.";
    let stone = ["What is under the blue stone?", "Is it safe?"];
    let prado = "When did I meet Lucía Prado?";
    for (questions, words, spent) in [
        (stone, "under the stone", &[][..]),
        (stone, "safe under the", &["safe"]),
        ([prado, "And before that?"], "Lucía Prado", &[]),
        ([prado, "And with Marco?"], "Lucía Prado Marco", &["marco"]),
    ] {
        for before in [&[][..], &["marta", "soler", "budget"]] {
            let accounts = Accounts::new(&[PERSONAL, WORK]);
            let mut chat = asked(&questions);
            let left = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
            chat.left = Mutex::new(Some(left(before)));
            let sources: [&dyn Source; 1] = [&accounts];
            let access = access_over(google, &sources, &chat, questions[1], answer(read));
            let goes = before.is_empty() || spent.is_empty();
            assert_eq!(search(&access, words).await.is_ok(), goes, "{words}");
            assert_eq!(access.unsent().limit, !goes, "{words}");
            let now = if goes {
                [before, spent].concat()
            } else {
                before.to_vec()
            };
            assert_eq!(
                chat.left.lock().unwrap().as_ref(),
                Some(&left(&now)),
                "{words}"
            );
        }
    }
}

/// R-19: a word he joined in one message counts as its parts beside another message: free when that one
/// has them, and one each when it does not. Other marks cost nothing, and `C++` is one word.
#[tokio::test]
async fn a_joined_word_counts_as_its_parts() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let three = ["marta", "soler", "budget"];
    for (questions, words, before, after) in [
        (
            ["The follow-up with Ana", "And the follow up with Marco?"],
            "follow-up Marco",
            &three[..],
            &three[..],
        ),
        (
            ["The mail from García-López", "And García López with Marco?"],
            "García-López Marco",
            &three,
            &three,
        ),
        (
            ["Open spare/key/blue", "What is under the stone?"],
            "spare/key/blue under the stone",
            &[],
            &["spare", "key", "blue"],
        ),
        (
            ["The C++ build", "And with Marco?"],
            "C++ Marco",
            &[],
            &["c++"],
        ),
        (
            ["See #1234", "And with Marco?"],
            "#1234 with Marco",
            &[],
            &["1234"],
        ),
        (
            ["Up 50% now", "And with Marco?"],
            "50% with Marco",
            &[],
            &["50"],
        ),
        (["Ana - today", "And with Marco?"], "- with Marco", &[], &[]),
        (["Ask @marco", "And with Marco?"], "@marco with", &[], &[]),
    ] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let mut chat = asked(&questions);
        let left = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        chat.left = Mutex::new(Some(left(before)));
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, questions[1], Vec::new());
        read_all(&access).await;
        assert!(search(&access, words).await.is_ok(), "{words}");
        assert_eq!(
            chat.left.lock().unwrap().as_ref(),
            Some(&left(after)),
            "{words}"
        );
    }
}

/// R-19: marks with no letter or figure tell nothing by themselves, but a row of them could: those of
/// another message are left out, and those of this one go as often as he wrote them.
#[tokio::test]
async fn a_row_of_lone_marks_does_not_leave() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let marks = "Ana - / today";
    for (questions, goes) in [
        ([marks, "And with Marco?"], true),
        (["Write to Marco", marks], false),
    ] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let mut chat = asked(&questions);
        let three = ["marta", "soler", "budget"].map(str::to_owned);
        chat.left = Mutex::new(Some(three.to_vec()));
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, questions[1], answer("In March."));
        assert_eq!(search(&access, "Marco - / / -").await.is_ok(), goes);
        let sent: &[&str] = if goes {
            &["personal: Marco", "work: Marco"]
        } else {
            &[]
        };
        assert_eq!(accounts.asked(), sent);
    }
}

/// R-19: while one account is all the chat has read, a search of it is not checked, as in a first
/// answer. Another account gets none of it, and once that one was read everything costs in both.
#[tokio::test]
async fn what_one_account_held_goes_back_to_it_alone() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
    let secrets = ["María Fernández García", "ana@acme.com", MADE_UP];
    let earlier = || {
        let text = format!("It was {}. Lucía Prado was there.", secrets.join(", "));
        vec![(Some("google:personal".to_owned()), text)]
    };
    let spent = ["marta", "soler", "budget"];
    let chat = |left: &[&str]| Chat {
        label: Label::Private,
        sources: Some(words(&["google:personal"])),
        left: Mutex::new(Some(words(left))),
        ..Chat::default()
    };

    let one = Accounts::new(&[PERSONAL]);
    let ones: [&dyn Source; 1] = [&one];
    for secret in secrets {
        let two = Accounts::new(&[PERSONAL, WORK]);
        let twos: [&dyn Source; 1] = [&two];
        let chat = chat(&spent);
        let access = access_over(google, &ones, &chat, LAST, earlier());
        for _ in 0..2 {
            assert!(search(&access, secret).await.is_ok(), "{secret}");
        }
        assert_eq!(
            one.asked(),
            [format!("personal: {secret}"), format!("personal: {secret}")]
        );

        let access = access_over(google, &twos, &chat, LAST, earlier());
        assert!(search(&access, secret).await.is_ok(), "{secret}");
        assert_eq!(two.asked(), [format!("personal: {secret}")]);
        assert_eq!(access.unsent().left_out, ["work"]);
        // `Ana` is his, so both are read.
        assert!(search(&access, "Ana").await.is_ok());
        assert!(search(&access, "Lucía Prado").await.is_err());
        assert_eq!(chat.left.lock().unwrap().as_ref(), Some(&words(&spent)));
    }

    // What went free to the first does not go to the other.
    let chat = chat(&[]);
    let access = access_over(google, &ones, &chat, LAST, earlier());
    assert!(search(&access, "Lucía Prado").await.is_ok());
    assert_eq!(chat.left.lock().unwrap().as_deref(), Some(&[][..]));
    let two = Accounts::new(&[PERSONAL, WORK]);
    let twos: [&dyn Source; 1] = [&two];
    let access = access_over(google, &twos, &chat, LAST, earlier());
    assert!(search(&access, "Lucía Prado").await.is_ok());
    assert_eq!(two.asked(), ["personal: Lucía Prado"]);
    assert_eq!(access.unsent().not_his, ["work"]);
    assert_eq!(chat.left.lock().unwrap().as_deref(), Some(&[][..]));
}

/// R-19: he signs in as another person under the same name while an answer runs: what the earlier
/// answers said is not that account's.
#[tokio::test]
async fn a_new_sign_in_gets_nothing_of_the_earlier_answers() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let accounts = Accounts::new(&[PERSONAL]);
    let chat = Chat {
        label: Label::Private,
        sources: Some(vec!["google:personal".to_owned()]),
        ..Chat::default()
    };
    let sources: [&dyn Source; 1] = [&accounts];
    let earlier = vec![(
        Some("google:personal".to_owned()),
        "It was ana@acme.com.".to_owned(),
    )];
    let access = access_over(google, &sources, &chat, "Who was it?", earlier);
    let signed_in = "google:personal#earlier".to_owned();
    chat.read.lock().unwrap().push(signed_in);
    assert!(search(&access, "ana@acme.com").await.is_err());
    assert!(accounts.asked().is_empty());
}

/// AC-17a (R-19): his chat was deleted while its answer ran, and another one got its id: what that one
/// keeps says nothing of the answer, so nothing is sent, with no word sent before either.
#[tokio::test]
async fn another_chat_with_the_same_id_sends_nothing() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let (accounts, chat) = (Accounts::new(&[PERSONAL]), asked(&[LAST]));
    let sources: [&dyn Source; 1] = [&accounts];
    let access = access_over(google, &sources, &chat, LAST, Vec::new());
    assert!(search(&access, "Ana").await.is_ok());
    accounts.asked();
    *chat.questions.lock().unwrap() = vec!["When did I last see Ana?!".to_owned()];
    assert!(search(&access, "Ana").await.is_err());
    assert!(accounts.asked().is_empty());
}

/// AC-16 (R-22): what a log holds of a request's reads is the services it read, and no word of a message,
/// an answer or what was read, nor the account's name, which may be an address.
#[tokio::test]
async fn a_log_holds_no_word_of_a_chat() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let account = ("harbour@example.test", Some("Regatta on Friday\n"));
    let accounts = Accounts::new(&[account]);
    let question = "Where is the lantern?";
    let from = format!("google:{}", account.0);
    let chat = Chat {
        sources: Some(vec![from.clone()]),
        label: Label::Private,
        ..asked(&["Who has the anchor?", question])
    };
    let sources: [&dyn Source; 1] = [&accounts];
    let earlier = vec![(Some(from), "In the boathouse.".to_owned())];
    let access = access_over(google, &sources, &chat, question, earlier);
    for read in [false, true] {
        if read {
            read_all(&access).await;
            assert!(search(&access, "compass").await.is_ok());
        }
        let logged = format!("{access:?}");
        assert!(logged.starts_with("Access { sources: 1, "), "{logged}");
        let private = "harbour example regatta friday lantern anchor boathouse compass @";
        for word in private.split(' ') {
            assert!(!logged.to_lowercase().contains(word), "{word}: {logged}");
        }
    }
}

/// AC-16 (R-22): the `Debug` of a read's parts has no word of what was searched for, read or kept of the
/// chat. Those of `Cleared` and `Piece` do have the account's name, which may be an address: neither may be
/// written to a log while they do.
#[tokio::test]
async fn the_debug_of_a_read_holds_no_word_of_it() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let (accounts, chat) = (Accounts::new(&[WORK]), Chat::default());
    let sources: [&dyn Source; 1] = [&accounts];
    let access = access_over(google, &sources, &chat, LAST, Vec::new());
    assert!(search(&access, "compass").await.is_ok());
    let cleared = r#"Cleared { source: "google:work", .. }"#;
    assert_eq!(*accounts.debugged.lock().unwrap(), [cleared]);

    let read = Piece::Read {
        source: "google:work".to_owned(),
        text: "Regatta on Friday".to_owned(),
        ids: vec![("event", "lantern".to_owned())],
    };
    let logged = format!("{read:?}");
    assert_eq!(logged, r#"Read { source: "google:work", .. }"#);
    let ours = Piece::Ours("One took too long.");
    assert_eq!(format!("{ours:?}"), r#"Ours("One took too long.")"#);

    let stored = Stored {
        words: Some(vec!["anchor".to_owned()]),
        searches: Some(1),
        questions: vec!["Where is the lantern?".to_owned()],
        gave: Some(vec!["google:work".to_owned()]),
    };
    assert_eq!(format!("{stored:?}"), "Stored { .. }");
}

/// R-19: a key goes only when he wrote it, in this message or an earlier one. One that an answer holds
/// does not.
#[tokio::test]
async fn a_key_of_an_earlier_message_goes() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let key = MADE_UP;
    let wrote = format!("What is {key} for?");
    for (first, goes) in [(wrote.as_str(), true), ("What is my key?", false)] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let chat = asked(&[first, LAST]);
        let sources: [&dyn Source; 1] = [&accounts];
        let earlier = answer(&format!("Your key is {key}."));
        let access = access_over(google, &sources, &chat, LAST, earlier);
        assert_eq!(search(&access, key).await.is_ok(), goes, "{first}");
        assert_eq!(accounts.asked().is_empty(), !goes);
    }
}

/// R-19: an address passes only when he wrote it whole in one message. A domain in one and a name in
/// the next are his words, and still put together an address that was read.
#[tokio::test]
async fn a_domain_and_then_a_name_are_no_address_of_his() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    for (first, goes) in [
        ("The mails from acme.com", false),
        ("The mails from marco@acme.com", true),
    ] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let chat = asked(&[first, "And Marco?"]);
        let sources: [&dyn Source; 1] = [&accounts];
        let earlier = answer("The last one is from marco@acme.com.");
        let access = access_over(google, &sources, &chat, "And Marco?", earlier);
        assert_eq!(search(&access, "Marco").await.is_ok(), goes, "{first}");
        assert_eq!(accounts.asked().is_empty(), !goes);
    }
}

/// R-19: a word that cannot be counted does not leave, and asking again does not make it free.
#[tokio::test]
async fn a_failed_write_reads_nothing() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let accounts = Accounts::new(&[PERSONAL, WORK]);
    let chat = Chat {
        full: true,
        ..asked(&["When did I meet Lucía?", LAST])
    };
    let sources: [&dyn Source; 1] = [&accounts];
    let earlier = answer("You met Lucía Prado in March.");
    let access = access_over(google, &sources, &chat, LAST, earlier);
    for _ in 0..2 {
        let why = search(&access, "Ana Lucía").await.unwrap_err();
        assert!(why.contains("could not be noted"), "{why}");
    }
    assert!(accounts.asked().is_empty() && chat.read.lock().unwrap().is_empty());
}

/// R-19: an address told in parts over several messages: those of a cancelled answer, and those too
/// old to be given to the model again, may have left. The last part does not, whether he told the others
/// or not.
#[tokio::test]
async fn an_address_does_not_leave_over_messages() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let asked = ["Look for ana", "And in acme?", "And the last time?"];
    for (questions, parts) in [(&asked[2..], false), (&asked[..], true)] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let chat = Chat {
            questions: Mutex::new(questions.iter().map(|q| (*q).to_owned()).collect()),
            ..Chat::default()
        };
        let sources: [&dyn Source; 1] = [&accounts];
        let earlier = answer("It was a dinner with ana@acme.com.");
        let access = access_over(google, &sources, &chat, asked[2], earlier);
        assert!(search(&access, "com").await.is_err(), "{questions:?}");
        assert!(accounts.asked().is_empty());
        assert_eq!(access.unsent().contact, parts);
    }
}

/// AC-17a (R-19): an address or a phone number he told in parts has a line of its own, which asks for it
/// whole, instead of the one that asks for his own words: those were his. It is said too when an account
/// was searched, also when the next search leaves none out.
#[tokio::test]
async fn an_address_in_parts_asks_for_it_whole() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let accounts = Accounts::new(&[PERSONAL, WORK]);
    let chat = asked(&["Look for ana", "At acme.com", LAST]);
    let sources: [&dyn Source; 1] = [&accounts];
    let earlier = vec![(
        Some("google:personal".to_owned()),
        "It was a dinner with ana@acme.com.".to_owned(),
    )];
    let access = access_over(google, &sources, &chat, LAST, earlier);
    assert!(search(&access, "acme com").await.is_ok());
    assert_eq!(accounts.asked(), ["personal: acme com"]);
    let mut contact = Unsent {
        contact: true,
        left_out: vec!["work".to_owned()],
        ..Unsent::default()
    };
    assert_eq!(access.unsent(), contact);
    assert!(search(&access, "last").await.is_ok());
    contact.left_out.clear();
    assert_eq!(access.unsent(), contact);
}

/// R-19: an address he wrote whole in one earlier message stops no search after it. One told in parts is
/// refused in every later message, and only for a search that carries a part of it.
#[tokio::test]
async fn an_address_he_wrote_stops_no_later_search() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let days = json!({});
    for (questions, first, goes) in [
        (
            &["What did ana@acme.com want?", "And last month?"][..],
            &days,
            true,
        ),
        (
            &["Look for ana", "At acme.com"],
            &json!({"q": "acme com"}),
            false,
        ),
        (
            &["Look for ana", "At acme.com", "At acme.com"],
            &json!({"q": "acme com"}),
            false,
        ),
        (
            &["Look for ana", "At acme.com", "And last month?"],
            &days,
            true,
        ),
        (
            &["Look for ana", "At acme.com", "And last month?"],
            &json!({"q": "acme com"}),
            false,
        ),
        (
            &["What did ana@acme.com want?", "And last month?", "Marco"],
            &json!({"q": "Marco"}),
            true,
        ),
    ] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let chat = Chat {
            questions: Mutex::new(questions.iter().map(|q| (*q).to_owned()).collect()),
            ..Chat::default()
        };
        let sources: [&dyn Source; 1] = [&accounts];
        let earlier = answer("It was a dinner with ana@acme.com.");
        let access = access_over(google, &sources, &chat, questions.last().unwrap(), earlier);
        access.together(&[PRIVATE]);
        let went = access.run(PRIVATE, first).await;
        assert_eq!(went.is_ok(), goes, "{questions:?}");
        assert_eq!(accounts.asked().is_empty(), !goes, "{questions:?}");
    }
}

/// R-19: a part the model sent and the rest that he says, in one message or in several, never leave: what
/// was refused once is refused in the next message too.
#[tokio::test]
async fn an_address_in_parts_is_refused_in_every_message() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let mail = "Write to ana@acme.com or call 600 11 22 33.";
    for (messages, last) in [
        (
            &[
                ("Who wrote?", "ana", true),
                ("At acme.com", "acme com", false),
            ][..],
            "acme com",
        ),
        (
            &[
                ("Who wrote?", "ana", true),
                ("At acme.com!", "acme com", false),
            ],
            "acme com",
        ),
        (
            &[
                ("Is it row 600?", "row", true),
                ("Or 11 and 22?", "row", true),
                ("Or 33?", "33", false),
            ],
            "33",
        ),
    ] {
        let chat = Chat::default();
        let after = [
            ("And last month?", last, false),
            ("And last month?", "", true),
        ];
        for (at, (says, searches, goes)) in messages.iter().copied().chain(after).enumerate() {
            chat.questions.lock().unwrap().push(says.to_owned());
            let accounts = Accounts::new(&[("personal", Some(mail)), WORK]);
            let sources: [&dyn Source; 1] = [&accounts];
            // The first answer reads the mail; those after it are given what it said.
            let earlier = if at == 0 { Vec::new() } else { answer(mail) };
            let access = access_over(google, &sources, &chat, says, earlier);
            if at == 0 {
                read_all(&access).await;
            }
            let arguments = match searches {
                "" => json!({}),
                words => json!({ "q": words }),
            };
            access.together(&[PRIVATE]);
            let went = access.run(PRIVATE, &arguments).await;
            assert_eq!(went.is_ok(), goes, "{says} {searches}");
        }
    }
}

/// R-19: what he writes while an answer is on its way counts for its next search too.
#[tokio::test]
async fn a_question_asked_meanwhile_counts() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    for (meanwhile, goes) in [("At acme.com", false), ("And last month?", true)] {
        let (accounts, chat) = (Accounts::new(&[PERSONAL, WORK]), Chat::default());
        chat.questions
            .lock()
            .unwrap()
            .push("Did Ana write?".to_owned());
        let sources: [&dyn Source; 1] = [&accounts];
        let earlier = answer("It was ana@acme.com.");
        let access = access_over(google, &sources, &chat, "Did Ana write?", earlier);
        chat.questions.lock().unwrap().push(meanwhile.to_owned());
        assert_eq!(search(&access, "ana").await.is_ok(), goes, "{meanwhile}");
        assert_eq!(accounts.asked().is_empty(), !goes, "{meanwhile}");
    }
}

/// R-19: follow-up searches are checked like first ones.
#[tokio::test]
async fn follow_up_searches_are_checked_like_first_ones() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let first = "When was the call with Nora?";
    let read = (
        "personal",
        Some("Call with nora@quay.example.com, 600112233\n"),
    );
    let whole = "You had a call with nora@quay.example.com, 600112233.";
    let parts =
        "You had a call with Nora, from quay.example.com. Her number is 600 11, then 22 33.";
    let in_words =
        "You had a call with Nora, of Quay, at example dot com: six hundred, 11, 22, 33.";
    let none = "You had a call with Nora in July.";
    let (one, two) = (
        "It was Nora, who is at Quay.",
        "Their site ends in example.com.",
    );
    let mut left = Vec::new();
    for answers in [
        &[whole][..],
        &[parts],
        &[in_words],
        &[none],
        &[one, two],
        &[two],
    ] {
        for searches in [
            &["nora quay.example.com"][..],
            &["nora@quay.example.com"],
            &["com example quay nora"],
            &["quay", "example com"],
            &["600112233"],
            &["600", "112233"],
        ] {
            let chat = asked(&[first]);
            let only = Accounts::new(&[read]);
            let sources: [&dyn Source; 1] = [&only];
            let access = access_over(google, &sources, &chat, first, Vec::new());
            assert!(search(&access, "Nora").await.is_ok());

            let asks = "Anything else?";
            chat.questions.lock().unwrap().push(asks.to_owned());
            let both = Accounts::new(&[read, WORK]);
            let sources: [&dyn Source; 1] = [&both];
            let from = || Some("google:personal".to_owned());
            let earlier = answers.iter().map(|text| (from(), (*text).to_owned()));
            let access = access_over(google, &sources, &chat, asks, earlier.collect());
            for words in searches {
                // The account it was read in may be searched for it.
                assert!(search(&access, words).await.is_ok(), "{answers:?}: {words}");
            }
            let went = both.asked();
            let other = went.iter().filter(|line| line.starts_with("work:"));
            if other.count() > 0 {
                left.push(format!("{answers:?}: {went:?}"));
            }
        }
    }
    assert!(left.is_empty(), "{left:#?}");
}

/// R-19: what the user writes in one message may be searched for in the other account, a domain too and
/// after another word of theirs went; with a word of an earlier message beside it, it may not.
#[tokio::test]
async fn a_domain_the_user_wrote_goes_alone() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let first = "When was the call with Nora?";
    let domain = "Anything else with quay.example.com?";
    let both = "Did Nora from quay.example.com write?";
    for (asks, words, goes) in [
        (domain, "quay.example.com", true),
        (domain, "nora quay.example.com", false),
        (both, "nora quay.example.com", true),
    ] {
        let accounts = Accounts::new(&[
            ("personal", Some("Call with nora@quay.example.com\n")),
            ("work", None),
        ]);
        let chat = asked(&[first]);
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, first, Vec::new());
        assert!(search(&access, "Nora").await.is_ok());
        assert_eq!(accounts.asked(), ["personal: Nora", "work: Nora"]);

        chat.questions.lock().unwrap().push(asks.to_owned());
        let from = Some("google:personal".to_owned());
        let earlier = vec![(from, "You spoke with Nora in July.".to_owned())];
        let access = access_over(google, &sources, &chat, asks, earlier);
        assert!(search(&access, words).await.is_ok(), "{words}");
        let other = accounts
            .asked()
            .iter()
            .any(|line| line.starts_with("work:"));
        assert_eq!(other, goes, "{words}");
        assert_eq!(access.unsent().contact, !goes, "{words}");
    }
}

/// R-19: in a follow-up, the words of several messages go together to another account and cost as
/// always, but none of an address, a domain or a number he wrote goes with a word of another message.
#[tokio::test]
async fn words_of_two_messages_go_together_but_for_an_address() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let three = ["marta", "soler", "budget"].map(str::to_owned);
    let prado = ["When did I last see Lucía Prado?", "And about the invoice?"];
    let domain = ["The mails from acme.com", "And Marco?"];
    for (questions, words, left, goes, contact) in [
        (prado, "Lucía Prado invoice", &[][..], true, false),
        (prado, "Lucía Prado invoice", &three, false, false),
        (prado, "Lucía Prado", &three, true, false),
        (domain, "marco acme com", &[], false, true),
        (domain, "marco acme.com", &[], false, true),
        (domain, "acme Marco", &[], false, true),
        (domain, "marcoacme", &[], false, false),
        (domain, "acme com", &[], true, false),
        (
            ["The mails from nora@acme", "And Marco?"],
            "marco acme",
            &[],
            false,
            true,
        ),
        (
            ["See #1234", "And with Marco?"],
            "#1234 with Marco",
            &[],
            false,
            true,
        ),
        (
            ["Mails of acme com", "And Marco?"],
            "marco acme com",
            &[],
            true,
            false,
        ),
    ] {
        let accounts = Accounts::new(&[PERSONAL, WORK]);
        let mut chat = asked(&questions);
        chat.left = Mutex::new(Some(left.to_vec()));
        let sources: [&dyn Source; 1] = [&accounts];
        let access = access_over(google, &sources, &chat, questions[1], answer("In March."));
        assert_eq!(
            search(&access, words).await.is_ok(),
            goes,
            "{words} {left:?}"
        );
        assert_eq!(accounts.asked().is_empty(), !goes, "{words}");
        assert_eq!(access.unsent().contact, contact, "{words}");
    }
}

/// R-19, R-22: the rule is of each account: the one the earlier answers came from is searched as before,
/// any other only for words of his, and both when it is not known or the answers came from several. An
/// answer asked for again with none before it is no follow-up, and the to-dos are another place.
#[tokio::test]
async fn a_follow_up_searches_elsewhere_for_his_words_alone() {
    let registry = registry();
    let google = registry.get("google").unwrap();
    let personal = Some("google:personal");
    let work = Some("google:work");
    for (from, goes_to) in [
        (&[personal][..], &["personal: Lucía"][..]),
        (&[personal, personal], &["personal: Lucía"]),
        (&[None], &[]),
        (&[personal, work], &[]),
        (&[Some("#todos")], &[]),
    ] {
        let (accounts, chat) = (Accounts::new(&[PERSONAL, WORK]), Chat::default());
        let sources: [&dyn Source; 1] = [&accounts];
        let told = |source: &Option<&str>| (source.map(str::to_owned), "With Lucía.".to_owned());
        let earlier = from.iter().map(told).collect();
        let access = access_over(google, &sources, &chat, LAST, earlier);
        assert_eq!(search(&access, "Lucía").await.is_ok(), !goes_to.is_empty());
        assert_eq!(accounts.asked(), goes_to, "{from:?}");
        let out: &[&str] = if goes_to.is_empty() {
            &["personal", "work"]
        } else {
            &["work"]
        };
        assert_eq!(access.unsent().not_his, out, "{from:?}");
        assert!(!access.unsent().refused);
        assert!(search(&access, "Ana").await.is_ok(), "{from:?}");
        assert_eq!(accounts.asked().len(), 2, "{from:?}");
    }
    let (accounts, chat) = (Accounts::new(&[PERSONAL, WORK]), Chat::default());
    let sources: [&dyn Source; 1] = [&accounts];
    let access = access_over(google, &sources, &chat, LAST, Vec::new());
    read_all(&access).await;
    assert!(search(&access, "Lucía").await.is_ok());
}

/// R-16, R-19: in a follow-up, days near today may be the model's own where a field takes only days, and
/// cost as always. Elsewhere they are words, and a day far away is none.
#[test]
fn a_follow_up_may_ask_for_near_days() {
    let day = r"^(now|\d{4}-\d{2}-\d{2})$";
    let schema = json!({"type": "object", "properties": {
        "words": {"type": "string"},
        "from": {"type": "string", "pattern": day},
        "to": {"type": "string", "pattern": day},
        "sender": {"type": "string"},
    }});
    for (written, today, left) in [
        (json!({"words": "Ana", "from": "2026-11-18"}), true, Some(1)),
        (json!({"words": "Ana", "from": "2025-12-22"}), true, Some(1)),
        (json!({"words": "Ana", "from": "now"}), true, Some(1)),
        (
            json!({"words": "Ana", "from": "2026-11-18", "to": "2026-11-30"}),
            true,
            Some(2),
        ),
        (json!({"words": "Ana", "from": "2025-12-20"}), true, None),
        (json!({"words": "Ana", "from": "2028-01-01"}), true, None),
        (json!({"words": "Ana", "from": "2026-11-18"}), false, None),
        (json!({"words": "Ana", "from": "quay"}), true, None),
        (json!({"words": "Ana 2026-11-18"}), true, None),
        (json!({"words": "Ana", "sender": "2026-11-18"}), true, None),
    ] {
        let mut request = Request::new(HIS);
        request.read(Some("google:personal"), "On 19 November.", &[]);
        request.follow(vec![Some("google:personal".to_owned())]);
        if today {
            request.set_today(time::macros::date!(2026 - 12 - 22));
        }
        let call = ReadCall {
            source: "google:work",
            added: false,
            schema: &schema,
            written: &written,
        };
        let went = request.check(&call);
        assert_eq!(went.is_ok(), left.is_some(), "{written}");
        if left.is_none() {
            assert_eq!(went.unwrap_err(), Stopped::NotHis, "{written}");
        }
        assert_eq!(
            request.left().others().len(),
            left.unwrap_or(0),
            "{written}"
        );
    }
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
        (MADE_UP, Stopped::Key),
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
        request.read(
            Some("github"),
            "#48213 Crash at start",
            &[("number", "48213".into())],
        );
        request
    };
    // As it came, whatever its letters.
    let mut request = with_id();
    request.read(
        Some("github"),
        "Acme/Web_Site-7",
        &[("repo", "Acme/Web_Site-7".into())],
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

/// AC-17a (R-19): once another source was read, a word with one letter or figure costs, whatever its
/// marks, though he said it: a list of them could spell anything. Longer words of his, dates and marks
/// alone do not.
#[test]
fn one_letter_or_figure_always_costs() {
    let his = "Is plan B, the C++ one of 2026-12-01, for Ana - or 7 of A1?";
    let mut request = Request::new(his);
    request.read(Some("google"), "In March.", &[]);
    let mut spend = |search: &str| {
        let went = ask(&mut request, "github", &query(search)).is_ok();
        (went, request.left().others().to_vec())
    };
    let spent = |words: &[&str]| -> Vec<String> { words.iter().map(|w| (*w).into()).collect() };
    let free = "plan for Ana - of 2026-12-01 or A1";
    assert_eq!(spend(free), (true, spent(&[])));
    assert_eq!(spend("plan B"), (true, spent(&["b"])));
    assert_eq!(spend("C++"), (true, spent(&["b", "c++"])));
    assert_eq!(spend("plan B C++"), (true, spent(&["b", "c++"])), "again");
    assert_eq!(spend("7"), (true, spent(&["b", "c++", "7"])));
    assert!(!spend("B B").0, "twice in one call");
    // Before another source was read nothing costs.
    let mut request = Request::new(his);
    assert!(ask(&mut request, "github", &query("B B 7 C++")).is_ok());
    assert!(request.left().others().is_empty());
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

/// AC-7: what left already stops no later search that adds nothing to it, though it is a copy: three
/// words that an answer then repeated, or a title that was read after its words had left.
#[test]
fn a_copy_that_left_stops_no_later_search() {
    let title = "The quarterly planning review is on Monday";
    let mut request = Request::new(HIS);
    let words = ["quarterly", "planning", "review"].map(str::to_owned);
    request.set_left(Left::of_chat(
        Some(words.to_vec()),
        Some(0),
        vec![HIS.to_owned()],
    ));
    request.read(None, title, &[]);
    for search in ["Ana", "release", "review"] {
        assert!(
            ask(&mut request, "github", &query(search)).is_ok(),
            "{search}"
        );
    }
    let dates = json!({"query": "", "state": "open"});
    assert!(ask(&mut request, "github", &dates).is_ok());

    let mut request = after_mail(HIS);
    let first = query("Lucía Prado quarterly");
    assert!(ask(&mut request, "github", &first).is_ok());
    request.read(Some("google"), "Lucía Prado quarterly planning", &[]);
    assert!(ask(&mut request, "github", &query("Lucía Prado")).is_ok());
    // The copy itself does not leave again.
    assert_eq!(ask(&mut request, "github", &first), Err(Stopped::Copied));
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
    let address = ("query", "lucia.prado@example.org".into());
    request.read(None, MAIL, &[address]);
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
        "Request { read: 2, left: Left { others: 1, .. }, .. } \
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
