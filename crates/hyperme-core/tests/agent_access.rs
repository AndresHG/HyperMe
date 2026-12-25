//! AC-6 (spec 922, R-24 to R-26): what a request may still read once it has read something.

use std::path::Path;
use std::sync::Mutex;

use hyperme_core::agent::access::{Access, Added, WEB_SEARCH};
use hyperme_core::agent::label::{Label, Mark};
use hyperme_core::agent::{Params, run};
use hyperme_core::chat::{AnswerEvent, AnswerModel, Message, ToolRunner};
use hyperme_core::commands::tools::Tool;
use hyperme_core::config::{Config, DEFAULT_CONFIG, ModelEntry};
use hyperme_core::cost::TokenPrices;
use hyperme_core::registry::Registry;
use hyperme_core::traits::Error;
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
