//! Spec 922 slice 1c (`specs/922-hyper-agent/spec.md`): the door to the agent. What the router
//! offers with it open and closed, who is never offered it, and when it may open. Fake models,
//! no network and no key.

use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use hyperme_core::agent::door::{self, WORK_IT_OUT};
use hyperme_core::commands::keywords::{Confidence, KeywordRow, KeywordTable, Stage1};
use hyperme_core::commands::route::{Route, route};
use hyperme_core::commands::stages::{
    CommandModel, Context, Joined, ModelAnswer, ReadBy, Rescue, Stages, Understood,
};
use hyperme_core::commands::tools::{Tool, ToolCall, ToolRegistry};
use hyperme_core::config::{Config, Connectors};
use hyperme_core::connector_settings::{self as cs, AccountEntry};
use hyperme_core::tasks::DayRules;
use hyperme_core::traits::{Error, ErrorKind};
use serde_json::{Value, json};
use time::macros::datetime;

/// A request to a model: its prompt and what it was offered, each tool whole.
type Request = (String, String, Vec<(String, String, Value)>);

/// A model that answers from a script and records each request.
#[derive(Default)]
struct Fake {
    row: &'static str,
    answers: Mutex<Vec<Result<ModelAnswer, Error>>>,
    asked: Mutex<Vec<Request>>,
    classified: Mutex<usize>,
}

impl Fake {
    fn answering(answers: Vec<Result<ModelAnswer, Error>>) -> Fake {
        Fake {
            row: "question",
            answers: Mutex::new(answers),
            ..Fake::default()
        }
    }

    fn asked(&self) -> Vec<Request> {
        self.asked.lock().unwrap().clone()
    }

    /// The names of the tools of each request.
    fn offered(&self) -> Vec<Vec<String>> {
        let names = |r: &Request| r.2.iter().map(|t| t.0.clone()).collect();
        self.asked.lock().unwrap().iter().map(names).collect()
    }
}

impl CommandModel for Fake {
    async fn classify(&self, _: &str, _: &str) -> Result<String, Error> {
        *self.classified.lock().unwrap() += 1;
        Ok(self.row.to_owned())
    }

    async fn call_tool(
        &self,
        system: &str,
        user: &str,
        tools: &[&Tool],
    ) -> Result<ModelAnswer, Error> {
        let tools = tools
            .iter()
            .map(|t| (t.name.clone(), t.description.clone(), t.schema.clone()))
            .collect();
        self.asked
            .lock()
            .unwrap()
            .push((system.to_owned(), user.to_owned(), tools));
        self.answers.lock().unwrap().remove(0)
    }
}

fn call(name: &str, arguments: Value) -> Result<ModelAnswer, Error> {
    Ok(ModelAnswer::Calls(vec![ToolCall {
        name: name.to_owned(),
        arguments,
    }]))
}

fn limited() -> Result<ModelAnswer, Error> {
    Err(Error {
        kind: ErrorKind::Limited,
        message: "HTTP 429".to_owned(),
    })
}

fn context() -> Context {
    Context {
        now: datetime!(2026-12-22 09:00),
        rules: DayRules::default(),
        time_zone: "Europe/Madrid".to_owned(),
        app: Some("Notes".to_owned()),
        dictionary: String::new(),
        selection: None,
    }
}

static TABLE: LazyLock<KeywordTable> =
    LazyLock::new(|| KeywordTable::new(&Config::default().commands.keywords));

/// The tools the app offers for `words` with a calendar that may be written and no tracker.
fn tools_for(words: &str) -> ToolRegistry {
    let accounts = Connectors {
        accounts: vec![AccountEntry {
            connector: "google".to_owned(),
            label: "personal".to_owned(),
            enabled: true,
            features: vec!["calendar".to_owned(), "calendar.events_write".to_owned()],
            default_repo: None,
            repos: Vec::new(),
            default_destination: None,
            destinations: Vec::new(),
            granted_scopes: Some(vec![
                "https://www.googleapis.com/auth/calendar.events".to_owned(),
            ]),
            default_events: true,
        }],
        ..Connectors::default()
    };
    let connectors = cs::registry(None, &accounts).unwrap();
    ToolRegistry::built_in()
        .with_tickets_said(&connectors, &accounts, &accounts, &TABLE.rows_said(words))
        .with_events(&connectors, &accounts)
        .with_mail()
}

/// What `text` comes to on a Commands model with a measured score (`measured`) or none.
async fn understand<'a>(
    registry: &'a ToolRegistry,
    text: &str,
    (cleanup, commands): (&'a Fake, &'a Fake),
    measured: bool,
) -> Understood<'a> {
    let stages = Stages {
        registry,
        table: &TABLE,
        classifier: cleanup,
        fields: commands,
        fallback: Some(cleanup),
        joined: measured.then_some(Joined {
            rescue: Some(Rescue {
                model: cleanup,
                by: ReadBy::Fallback,
            }),
        }),
        deadline: Duration::from_secs(4),
    };
    stages.understand(text, &context()).await
}

const QUESTION: &str = "¿cuándo fue la última vez que comí con Alex?";
const MISS: &str = "find my last lunch with Alex";

/// The tools of a keyword row, as offered.
fn of_row(row: &str) -> Vec<&'static str> {
    match row {
        "tasks" => vec!["add_tasks", "update_task", "finish_task", "just_dictation"],
        "ticket" => vec!["create_ticket", "just_dictation"],
        "event" => vec!["create_event", "just_dictation"],
        "mail" => vec!["summarize_mail", "just_dictation"],
        "question" => vec!["answer", "today", "just_dictation"],
        other => panic!("no row {other}"),
    }
}

/// Every row's tools, as a request with no keyword of its own is offered them.
fn of_all(ticket_said: bool) -> Vec<&'static str> {
    let mut tools = vec!["add_tasks", "update_task", "finish_task"];
    tools.extend(ticket_said.then_some("create_ticket"));
    tools.extend(["create_event", "summarize_mail", "answer", "today"]);
    tools.push("just_dictation");
    tools
}

/// AC-9 (R-2 to R-6): for every command case and every request, stage 1 gives the row written in
/// the table, and the one request to the Commands model holds the tools written for it; with the
/// door open it holds `work_it_out` after them, and nothing else changes.
#[tokio::test]
async fn stage1_table() {
    let set = include_str!("../../hyperme-quality/sets/commands/commands.json");
    let requests = include_str!("../../../specs/922-hyper-agent/requests.json");
    let cases: Vec<Value> = [set, requests]
        .into_iter()
        .flat_map(|text| serde_json::from_str::<Vec<Value>>(text).unwrap())
        .filter(|case| case["route"] != "dictation")
        .collect();
    let written: Vec<&str> = include_str!("fixtures/agent-stage1.txt")
        .lines()
        .filter(|line| !line.starts_with('#'))
        .collect();

    let mut found = Vec::new();
    for case in &cases {
        let text = case["text"].as_str().unwrap();
        let Route::Command { text } = route(text, false, false) else {
            panic!("not a command: {text}");
        };
        let registry = tools_for(&text);
        let (row, how, tools) = match TABLE.stage1(&registry, &text) {
            Stage1::Hit {
                command,
                confidence,
                ..
            } => {
                let how = match confidence {
                    Confidence::High => "opens",
                    Confidence::Low => "inside",
                };
                let tools = of_row(&command);
                (command, how.to_owned(), tools)
            }
            Stage1::Miss { rows } => {
                let tools = of_all(rows.iter().any(|r| r == "ticket"));
                let how = if rows.is_empty() {
                    "none".to_owned()
                } else {
                    rows.join("+")
                };
                ("-".to_owned(), how, tools)
            }
        };
        found.push(format!("{} {row} {how}", case["id"].as_str().unwrap()));

        let ask = async |registry: &ToolRegistry| {
            let commands = Fake::answering(vec![call("just_dictation", json!({}))]);
            let cleanup = Fake::default();
            understand(registry, &text, (&cleanup, &commands), true).await;
            assert!(cleanup.asked().is_empty(), "{text}");
            commands.asked()
        };
        let closed = ask(&registry).await;
        assert_eq!(closed.len(), 1, "{text}");
        let names: Vec<&str> = closed[0].2.iter().map(|t| t.0.as_str()).collect();
        assert_eq!(names, tools, "{text}");

        let mut open = ask(&door::offer(tools_for(&text))).await;
        assert_eq!(open.len(), 1, "{text}");
        let last = open[0].2.pop().unwrap();
        assert_eq!(last.0, WORK_IT_OUT, "{text}");
        assert_eq!(open, closed, "only the door is new: {text}");
    }
    assert_eq!(found, written);
}

/// AC-11 (R-4, R-7): a Commands model with no measured score sends today's request, whatever the
/// registry holds: after a keyword hit, and after the classifier.
#[tokio::test]
async fn a_model_with_no_score_is_never_offered_the_door() {
    let registry = door::offer(ToolRegistry::built_in());
    for text in [QUESTION, MISS] {
        let commands = Fake::answering(vec![call("answer", json!({"question": "x"}))]);
        let cleanup = Fake::answering(vec![]);
        understand(&registry, text, (&cleanup, &commands), false).await;
        assert_eq!(
            commands.offered(),
            [["answer", "today", "just_dictation"]],
            "{text}"
        );
    }
}

/// R-4: when the Commands model fails, the one that answers for it is offered today's tools: the
/// fallback after a keyword hit, and the rescue after a miss. Neither may call the door.
#[tokio::test]
async fn the_models_that_stand_in_are_never_offered_the_door() {
    let registry = door::offer(ToolRegistry::built_in());
    for (text, classified) in [(QUESTION, 0), (MISS, 1)] {
        let commands = Fake::answering(vec![limited()]);
        let cleanup = Fake::answering(vec![
            call(WORK_IT_OUT, json!({})),
            call("answer", json!({"question": "x"})),
        ]);
        let understood = understand(&registry, text, (&cleanup, &commands), true).await;
        assert!(
            matches!(&understood, Understood::Call { call, .. } if call.tool.name == "answer"),
            "{text}: {understood:?}"
        );
        assert_eq!(commands.offered()[0].last().unwrap(), WORK_IT_OUT, "{text}");
        let today = ["answer", "today", "just_dictation"];
        assert_eq!(cleanup.offered(), [today, today], "{text}");
        assert_eq!(*cleanup.classified.lock().unwrap(), classified, "{text}");
    }
}

/// Calls of these tools in one answer.
fn calls(names: [&str; 2]) -> Result<ModelAnswer, Error> {
    let calls = names.map(|name| ToolCall {
        name: name.to_owned(),
        arguments: json!({"question": "x"}),
    });
    Ok(ModelAnswer::Calls(calls.to_vec()))
}

/// AC-27 (R-5; slice 7, decision 11): different commands in one answer are the agent's, with nothing asked again.
#[tokio::test]
async fn different_commands_go_to_the_agent() {
    let registry = door::offer(ToolRegistry::built_in());
    let commands = Fake::answering(vec![calls(["answer", "today"])]);
    let cleanup = Fake::default();
    let understood = understand(&registry, QUESTION, (&cleanup, &commands), true).await;
    assert!(
        matches!(&understood, Understood::Call { call, .. }
            if call.tool.name == WORK_IT_OUT && call.arguments == json!({})),
        "{understood:?}"
    );
    assert_eq!(commands.asked().len(), 1);
}

/// The agent cannot keep a fact (spec 12, R-24): with the knowledge base on, what may be one is asked without
/// its door, and what is to do with it.
#[tokio::test]
async fn a_fact_to_remember_is_not_offered_to_the_agent() {
    use hyperme_core::knowledge::remember::{NAME, keywords};
    let registry = door::offer(ToolRegistry::built_in().with_remember());
    let table = KeywordTable::new(&[keywords()]);
    for (said, fact) in [
        ("remember that Alex likes tea", true),
        ("remember to buy tea", false),
    ] {
        let commands = Fake::answering(vec![call(
            "add_tasks",
            json!({"tasks": [{"title": "Tea"}]}),
        )]);
        let cleanup = Fake::default();
        let stages = Stages {
            registry: &registry,
            table: &table,
            classifier: &cleanup,
            fields: &commands,
            fallback: None,
            joined: Some(Joined { rescue: None }),
            deadline: Duration::from_secs(4),
        };
        let _ = stages.understand(said, &context()).await;
        let offered = commands.offered().remove(0);
        let has = |name: &str| offered.iter().any(|tool| tool == name);
        assert_eq!((has(NAME), has(WORK_IT_OUT)), (fact, !fact), "{said}");
    }
}

/// AC-27, AC-11 (R-5): the same command twice, one beside plain words, and different ones with the door
/// closed or from the fallback are asked again once, as today.
#[tokio::test]
async fn the_same_command_twice_is_asked_again() {
    let (open, closed) = (
        door::offer(ToolRegistry::built_in()),
        ToolRegistry::built_in(),
    );
    let answer = || call("answer", json!({"question": "x"}));
    for (registry, both) in [
        (&open, ["answer", "answer"]),
        (&open, ["answer", "just_dictation"]),
        (&closed, ["answer", "today"]),
    ] {
        let commands = Fake::answering(vec![calls(both), answer()]);
        let cleanup = Fake::default();
        let understood = understand(registry, QUESTION, (&cleanup, &commands), true).await;
        assert!(
            matches!(&understood, Understood::Call { call, .. } if call.tool.name == "answer"),
            "{both:?}: {understood:?}"
        );
        let asked = commands.asked();
        assert_eq!(asked.len(), 2, "{both:?}");
        assert_eq!(asked[0], asked[1]);
    }
    let commands = Fake::answering(vec![limited()]);
    let cleanup = Fake::answering(vec![calls(["answer", "today"]), answer()]);
    let understood = understand(&open, QUESTION, (&cleanup, &commands), true).await;
    assert!(
        matches!(&understood, Understood::Call { call, .. } if call.tool.name == "answer"),
        "{understood:?}"
    );
}

/// R-2: a keyword row of the user's own that names the tool does not open the door by itself.
#[tokio::test]
async fn a_keyword_row_cannot_open_the_door() {
    let registry = door::offer(ToolRegistry::built_in());
    let table = KeywordTable::new(&[KeywordRow {
        command: "mine".to_owned(),
        description: "mine".to_owned(),
        words: vec!["find".to_owned()],
        tools: vec![WORK_IT_OUT.to_owned(), "answer".to_owned()],
        opens: false,
    }]);
    let commands = Fake::answering(vec![call("answer", json!({"question": "x"}))]);
    let stages = Stages::<Fake, Fake> {
        registry: &registry,
        table: &table,
        classifier: &commands,
        fields: &commands,
        fallback: None,
        joined: None,
        deadline: Duration::from_secs(4),
    };
    stages.understand(MISS, &context()).await;
    assert_eq!(commands.offered(), [["answer", "just_dictation"]]);
}

/// R-45 (spec 560, R-22): `[models.agent]` is a section HyperMe knows, though it is not among the
/// tasks that take the default model; a misspelt one is told as unknown.
#[test]
fn a_misspelt_agent_section_is_unknown() {
    const NAMED: &str = "provider = \"example\"\nmodel = \"m\"";
    let config = config(true, "", "", &format!("{NAMED}\n\n[models.agnet]\n{NAMED}"));
    let keys = config.unknown_keys().iter().map(|u| u.key.as_str());
    let of_models: Vec<&str> = keys.filter(|k| k.starts_with("models")).collect();
    assert_eq!(of_models, ["models.agnet"]);
}

/// A config with the switch as `on` says, a catalogue model with `fit` and `prices`, and `named`
/// as `[models.agent]`.
fn config(on: bool, fit: &str, prices: &str, named: &str) -> Config {
    let base = hyperme_core::config::DEFAULT_CONFIG
        .replace("# work_it_out = true", &format!("work_it_out = {on}"));
    let text = format!(
        "{base}\n[models.agent]\n{named}\n\n[providers.example]\nname = \"Example\"\n\
         protocol = \"openai-chat\"\nendpoint = \"https://example.test/v1\"\n\
         roles = [\"tasks\"]\n\n[[providers.example.models]]\nid = \"m\"\ntools = true\n\
         reasoning = [\"low\", \"high\"]\n{prices}\n{fit}\n"
    );
    Config::parse(&text, Path::new("config.toml")).unwrap_or_else(|e| panic!("{e}\n{text}"))
}

/// AC-13 (R-4, R-7, R-18, R-48): Settings names who gets what Hyper reads, switch on or off, and
/// says why it would do nothing: no fit model, or no key for its provider. With a Commands model
/// that has no score only new requests stop, and with the switch on it says that a chat already
/// started still sends, and to whom, so Privacy lists it (review of PR 1430). The switch is saved over the shipped file's commented line, and off again.
#[test]
fn settings_say_who_gets_it_and_why_not() {
    const FIT: &str = "[[providers.example.models.agent]]\nreasoning = \"low\"\nmeasured = \"2026-12-24\"\n\
                       source = \"docs/results/example.md\"";
    const PRICES: &str = "price_input_per_million_usd = 1.0\nprice_output_per_million_usd = 5.0";
    const NAMED: &str = "provider = \"example\"\nmodel = \"m\"\nreasoning = \"low\"";
    for on in [true, false] {
        let fit = config(on, FIT, PRICES, NAMED);
        let ready = fit.agent_view(true, |id| id == "example");
        assert_eq!(
            (ready.provider_name.as_str(), ready.model.as_str()),
            ("Example", "m")
        );
        assert_eq!((ready.on_this_mac, ready.why_not), (false, None));
        let unscored = fit.agent_view(false, |_| true);
        assert_eq!(unscored.model, "m", "a chat of its own still reaches it");
        let why = unscored.why_not.expect("no score");
        assert!(why.starts_with("New requests do not reach it: "), "{why}");
        assert!(why.contains("not measured your voice commands model"));
        let chats = why.contains("Chats it already started still use Example.");
        assert_eq!(
            chats, on,
            "with the switch off a follow-up is refused: {why}"
        );
        let keyless = fit.agent_view(true, |_| false);
        assert_eq!(keyless.model, "", "nothing can go to it");
        let why = keyless.why_not.expect("no key");
        assert_eq!(why, "It does nothing yet: HyperMe has no key for Example.");
        let unfit = config(on, "", PRICES, NAMED).agent_view(true, |_| true);
        assert_eq!(unfit.model, "", "never names a model that cannot run it");
        assert!(unfit.why_not.expect("no model").contains("no model"));
    }

    let set = |text: &str, on: &str| {
        hyperme_core::config::set_value(text, "commands", "work_it_out", on).unwrap()
    };
    let on = set(hyperme_core::config::DEFAULT_CONFIG, "true");
    let read = |text: &str| Config::parse(text, Path::new("config.toml")).unwrap();
    assert!(read(&on).commands.work_it_out);
    assert!(!read(&set(&on, "false")).commands.work_it_out);
}

/// AC-11, AC-13 (R-7, R-45, R-47, R-48): the agent has a model only with the switch on, a model
/// of its own named, and that model marked fit at that level, with a price to stop it by.
#[test]
fn the_agent_needs_the_switch_and_a_fit_model() {
    const FIT: &str = "[[providers.example.models.agent]]\nreasoning = \"low\"\nmeasured = \"2026-12-24\"\n\
                       source = \"docs/results/example.md\"";
    const PRICES: &str = "price_input_per_million_usd = 1.0\nprice_output_per_million_usd = 5.0";
    const NAMED: &str = "provider = \"example\"\nmodel = \"m\"\nreasoning = \"low\"";

    let agent = config(true, FIT, PRICES, NAMED).agent().expect("fit");
    assert_eq!(
        (agent.task.provider.as_str(), agent.task.model.as_str()),
        ("example", "m")
    );
    assert_eq!(agent.task.reasoning.as_deref(), Some("low"));

    let high = NAMED.replace("low", "high");
    for (why, config) in [
        ("switched off", config(false, FIT, PRICES, NAMED)),
        ("not measured", config(true, "", PRICES, NAMED)),
        ("another level", config(true, FIT, PRICES, &high)),
        ("no price", config(true, FIT, "", NAMED)),
    ] {
        assert!(config.agent().is_none(), "{why}");
        // AC-13 (R-7): the card names the setting only when it is on.
        assert_eq!(config.agent_needs_model(), why != "switched off", "{why}");
    }
    assert!(!config(true, FIT, PRICES, NAMED).agent_needs_model());
    let shipped = Config::default();
    assert!(!shipped.agent_needs_model());
    assert!(!shipped.commands.work_it_out);
    assert!(shipped.agent().is_none());
}
